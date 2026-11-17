//! The cost-based join order: the cheapest left-deep order of a query's atoms,
//! by dynamic programming over sets of atoms.
//!
//! A binary hash join joins one atom at a time, probing each against a hash
//! index of the atoms before it, so its work is the sum of the sizes of the
//! intermediate results: the `C_out` cost (Leis et al., "How Good Are Query
//! Optimizers, Really?", PVLDB 2015, §5.4), here with unit weights. The size
//! of the intermediate result after a set of atoms S depends only on S, not
//! on the order that joined them, so the cheapest order is a shortest path
//! over sets of atoms: the dynamic programme of Selinger et al., "Access Path
//! Selection in a Relational Database Management System" (SIGMOD 1979),
//! restricted as there to left-deep orders, with Cartesian products postponed
//! until no unjoined atom shares a variable with the joined ones.
//!
//! est(S), the size of the full join of the atoms in S, is System R's:
//! the product of their tuple counts, divided, for each variable, by the
//! distinct counts of every column it occupies in S except the smallest (the
//! containment-of-value-sets assumption). It is formed in log space,
//! `exp(Σ ln tᵢ − Σ ln d)`, because the product of whole relation sizes
//! overflows `f64` on a query of a few dozen atoms.
//!
//! One limit remains. The cost of an order is the sum of est over every
//! prefix, the full set included, and log space protects only the numerator:
//! `exp` of a log above `ln f64::MAX` (about 709.78) is `inf`. Once est of the
//! whole body itself passes about 1.8e308, every complete order costs `inf`,
//! `f64::total_cmp` ties them all, and the lexicographically smallest order
//! wins whatever the statistics say. That needs a join estimated beyond 10³⁰⁸
//! tuples, and no committed query is near it.

use {
    super::{derived_order, JoinOrder, JoinOrderOptimiser},
    crate::{
        analysis::analyse,
        optimiser::{
            cost_based::{bit, contains, layered_search},
            estimate::{ln_containment_divisor, AtomStats},
            CatalogStats, QueryPlan, StatisticsLevel,
        },
    },
    kermit_parser::JoinQuery,
};

/// Chooses the left-deep join order with the lowest estimated work: the sum,
/// over the order's prefixes, of the estimated size of the join of the atoms
/// so far (`C_out`), found by dynamic programming over sets of atoms. See the
/// module documentation and `docs/optimisers/cost-based-join-order.md`.
///
/// A set of atoms extends by an atom that shares a variable with the joined
/// ones; when none does, by any atom, so a disconnected query joins each
/// component whole before it crosses to the next. Ties break towards the
/// lexicographically smaller sequence of body indices, so orders are
/// deterministic.
///
/// A query of more than 64 atoms, or whose search would reach more than
/// [`state_budget`](Self::state_budget) sets of atoms, gets
/// [`DerivedJoinOrder`](crate::DerivedJoinOrder)'s order, and nothing records
/// that it did; [`search`](Self::search) returns `None` there.
///
/// Reads per-column distinct counts, so it declares
/// [`StatisticsLevel::ColumnDistinct`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostBasedJoinOrder {
    /// The most sets of atoms the search may reach before it falls back to
    /// [`DerivedJoinOrder`](crate::DerivedJoinOrder)'s order.
    pub state_budget: usize,
}

impl CostBasedJoinOrder {
    /// The default [`state_budget`](Self::state_budget): 2¹⁴ = 16,384 sets of
    /// atoms, the variable search's default. The largest committed query,
    /// JOB's template 29 (17 atoms), reaches 13,248 of them; a query that
    /// reaches more is joined in the derived order.
    pub const DEFAULT_STATE_BUDGET: usize = 1 << 14;

    /// The cheapest left-deep order of `query`'s atoms, or `None` when the
    /// body has more than 64 atoms or the search reaches more than
    /// [`state_budget`](Self::state_budget) sets of atoms. `query` is the
    /// query of accesses (as `QueryOptimiser::plan` receives it): one
    /// variable per column. `plan` is the variable order, which the fallback
    /// reads and the search does not.
    ///
    /// The programme is `cost_based::layered_search`, the variable search's:
    /// layer k holds every reached k-atom set with its cheapest order and that
    /// order's cost, and a set grows by each atom `JoinModel::extensions`
    /// allows. Because est(S) depends only on S, the programme is exact for
    /// the model.
    pub fn search(
        &self, query: &JoinQuery, _plan: &QueryPlan, stats: &CatalogStats,
    ) -> Option<JoinOrder> {
        let atoms = query.body.len();
        if atoms > 64 {
            return None;
        }
        let model = &JoinModel::new(query, stats);
        layered_search(
            atoms,
            self.state_budget,
            move |joined| model.extensions(joined).map(|atom| (atom, atom)),
            move |joined| model.estimate(joined),
        )
        .map(JoinOrder::new)
    }
}

impl Default for CostBasedJoinOrder {
    fn default() -> Self {
        Self {
            state_budget: Self::DEFAULT_STATE_BUDGET,
        }
    }
}

impl JoinOrderOptimiser for CostBasedJoinOrder {
    fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder {
        self.search(query, plan, stats)
            .unwrap_or_else(|| derived_order(query, plan))
    }

    fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::ColumnDistinct }
}

/// `est(S)` for sets `S` of a query's atoms, and which atoms may follow a set.
/// Sets of atoms are `u64` bitmasks, atom `a` being bit `a`.
struct JoinModel {
    atoms: Vec<AtomStats>,
    /// Each atom's variables in column order, as `analyse` numbers them.
    atom_vars: Vec<Vec<usize>>,
    num_vars: usize,
    /// `neighbours[a]`: the atoms that share a variable with atom `a`.
    neighbours: Vec<u64>,
}

impl JoinModel {
    /// The model of `query`, which must be the query of accesses: one variable
    /// per column, so `atom_vars[a][c]` is the variable in atom `a`'s column
    /// `c`, and at most 64 atoms.
    fn new(query: &JoinQuery, stats: &CatalogStats) -> Self {
        let analysis = analyse(query);
        debug_assert!(
            query
                .body
                .iter()
                .zip(&analysis.predicate_variables)
                .all(|(atom, vars)| vars.len() == atom.terms.len()),
            "the join-order model reads the query of accesses: one variable per column"
        );
        let atoms = query
            .body
            .iter()
            .map(|atom| AtomStats::of(&atom.name, atom.terms.len(), stats))
            .collect();
        let mut carriers = vec![0u64; analysis.num_vars];
        for (a, vars) in analysis.predicate_variables.iter().enumerate() {
            for &v in vars {
                carriers[v] |= bit(a);
            }
        }
        let neighbours = analysis
            .predicate_variables
            .iter()
            .enumerate()
            .map(|(a, vars)| vars.iter().fold(0, |set, &v| set | carriers[v]) & !bit(a))
            .collect();
        Self {
            atoms,
            atom_vars: analysis.predicate_variables,
            num_vars: analysis.num_vars,
            neighbours,
        }
    }

    /// `est(joined)`: the System R estimate of the size of the full join of
    /// the atoms in `joined` (non-empty): the product of their tuple counts
    /// over [`ln_containment_divisor`]'s denominator, in log space. It is 0
    /// when an atom of the set has no tuples (`ln 0` is `-inf`, and the
    /// divisor is finite).
    fn estimate(&self, joined: u64) -> f64 {
        let mut ln_numerator = 0.0;
        // Each variable's column distinct counts within the set, and the order
        // the variables were first met in: atoms in body order, an atom's
        // columns in order.
        let mut distinct_of: Vec<Vec<f64>> = vec![Vec::new(); self.num_vars];
        let mut met: Vec<usize> = Vec::new();
        for a in (0..self.atoms.len()).filter(|&a| contains(joined, a)) {
            let atom = &self.atoms[a];
            ln_numerator += atom.tuples.ln();
            for (column, &v) in self.atom_vars[a].iter().enumerate() {
                if distinct_of[v].is_empty() {
                    met.push(v);
                }
                distinct_of[v].push(atom.distinct[column]);
            }
        }
        (ln_numerator - ln_containment_divisor(&mut distinct_of, &met)).exp()
    }

    /// The atoms that may follow the set `joined`: any atom from the empty
    /// set; otherwise the unjoined atoms that share a variable with a joined
    /// one (one whose variables are all bound joins as a filter), and when
    /// none does, any unjoined atom (a Cartesian product, only across
    /// components).
    fn extensions(&self, joined: u64) -> impl Iterator<Item = usize> + '_ {
        let n = self.atoms.len();
        let everything = if n == 64 {
            u64::MAX
        } else {
            (1u64 << n) - 1
        };
        let touching = (0..n)
            .filter(|&a| contains(joined, a))
            .fold(0, |set, a| set | self.neighbours[a])
            & !joined;
        let candidates = if joined == 0 || touching == 0 {
            everything & !joined
        } else {
            touching
        };
        (0..n).filter(move |&a| contains(candidates, a))
    }
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::{
            optimiser::{
                cost_based::tests::{every_order, random_case, stats_for, stats_of, Counts, Lcg},
                estimate::containment_divisor,
                LexicographicOptimiser, QueryOptimiser,
            },
            probe_plan::probe_plan,
        },
    };

    /// `a` and `b` agree to a relative 1e-9 (est goes through `ln` and `exp`).
    fn close(a: f64, b: f64) -> bool { (a - b).abs() <= 1e-9 * a.abs().max(b.abs()) }

    /// The set of atoms `atoms`, as the search's bitmask.
    fn mask(atoms: &[usize]) -> u64 { atoms.iter().fold(0, |set, &a| set | bit(a)) }

    /// A valid plan of `q`, on no statistics: the search ignores it, and the
    /// derived fallback and `probe_plan` only read it.
    fn plan_of(q: &JoinQuery) -> QueryPlan {
        LexicographicOptimiser.plan(q, &CatalogStats::default())
    }

    /// `Σ est(S_k)` over the prefixes of `order`, summed in the order the
    /// search sums it, so equal orders give bit-equal costs.
    fn cost_of(model: &JoinModel, order: &[usize]) -> f64 {
        let mut joined = 0;
        order.iter().fold(0.0, |cost, &a| {
            joined |= bit(a);
            cost + model.estimate(joined)
        })
    }

    /// LSQB `q2`: a 4-cycle of two persons, a comment and a post. Canonical
    /// variables: P1 = 0, P2 = 1, Cm = 2, Po = 3. Atoms: 0
    /// `person_knows_person`, 1 `comment_hascreator_person`, 2
    /// `comment_replyof_post`, 3 `post_hascreator_person`.
    const Q2: &str = "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), \
                      comment_hascreator_person(Cm, P1), comment_replyof_post(Cm, Po), \
                      post_hascreator_person(Po, P2).";

    /// The statistics of the worked example: 100 persons, 10,000 comments each
    /// with one creator, 2,000 of them replying to one of 500 posts, and
    /// 1,000 posts each with one creator.
    fn q2_stats(q: &JoinQuery) -> CatalogStats {
        stats_for(q, &[
            ("person_knows_person", 1_000, &[100, 100]),
            ("comment_hascreator_person", 10_000, &[10_000, 100]),
            ("comment_replyof_post", 2_000, &[2_000, 500]),
            ("post_hascreator_person", 1_000, &[1_000, 100]),
        ])
    }

    /// The worked micro-example of `docs/optimisers/cost-based-join-order.md`.
    ///
    /// est(S) is the full join of the atoms in S: the product of their tuple
    /// counts, divided, for each variable, by the distinct counts of every
    /// column it occupies in S except the smallest. Atoms as above, with
    /// sizes `t`: 0 is 1,000, 1 is 10,000, 2 is 2,000, 3 is 1,000.
    ///
    /// | S | est(S) | working |
    /// |---|---|---|
    /// | {0}, {1}, {2}, {3} | 1,000; 10,000; 2,000; 1,000 | the tuple counts |
    /// | {0,1} | 100,000 | 1,000 · 10,000 / 100 (P1) |
    /// | {0,3} | 10,000 | 1,000 · 1,000 / 100 (P2) |
    /// | {1,2} | 2,000 | 10,000 · 2,000 / 10,000 (Cm) |
    /// | {2,3} | 2,000 | 2,000 · 1,000 / 1,000 (Po) |
    /// | {0,1,3} | 1,000,000 | 1,000 · 10,000 · 1,000 / (100 · 100) |
    /// | {0,1,2} | 20,000 | 1,000 · 10,000 · 2,000 / (100 · 10,000) |
    /// | {0,2,3} | 20,000 | 1,000 · 2,000 · 1,000 / (100 · 1,000) |
    /// | {1,2,3} | 2,000 | 10,000 · 2,000 · 1,000 / (10,000 · 1,000) |
    /// | {0,1,2,3} | 200 | 2e13 / (100 · 100 · 10,000 · 1,000) |
    ///
    /// The derived order, `[0, 1, 2, 3]` under the variable order P1, P2, Cm,
    /// Po, probes `comment_hascreator_person` by person (P1) and costs
    /// 1,000 + 100,000 + 20,000 + 200 = 121,200. The search's order,
    /// `[3, 2, 1, 0]`, drives from the posts, probes `comment_replyof_post` by
    /// post (Po) and costs 1,000 + 2,000 + 2,000 + 200 = 5,200: the cheapest
    /// order without a Cartesian product.
    #[test]
    fn worked_example_join_orders() {
        let q: JoinQuery = Q2.parse().unwrap();
        let stats = q2_stats(&q);
        let model = JoinModel::new(&q, &stats);
        for (atoms, want) in [
            (&[0][..], 1_000.0),
            (&[1][..], 10_000.0),
            (&[2][..], 2_000.0),
            (&[3][..], 1_000.0),
            (&[0, 1][..], 100_000.0),
            (&[0, 3][..], 10_000.0),
            (&[1, 2][..], 2_000.0),
            (&[2, 3][..], 2_000.0),
            (&[0, 1, 3][..], 1_000_000.0),
            (&[0, 1, 2][..], 20_000.0),
            (&[0, 2, 3][..], 20_000.0),
            (&[1, 2, 3][..], 2_000.0),
            (&[0, 1, 2, 3][..], 200.0),
        ] {
            let est = model.estimate(mask(atoms));
            assert!(close(est, want), "est({atoms:?}) = {est}, want {want}");
        }

        let plan = plan_of(&q);
        let derived = derived_order(&q, &plan);
        assert_eq!(derived.atoms(), &[0, 1, 2, 3][..], "derived");
        assert!(close(cost_of(&model, derived.atoms()), 121_200.0));
        // chc (atom 1) is probed second, by its person (P1): the plan V′ binds
        // P1, P2, then chc's new Cm, then crp's new Po.
        let probed = probe_plan(&q, &plan, &derived);
        assert_eq!(probed.key_lens, [0, 1, 1, 2]);
        assert_eq!(probed.plan.variable_ordering, [0, 1, 2, 3]);

        let searched = CostBasedJoinOrder::default()
            .search(&q, &plan, &stats)
            .expect("four atoms fit the budget");
        assert_eq!(searched.atoms(), &[3, 2, 1, 0][..], "search");
        assert!(close(cost_of(&model, searched.atoms()), 5_200.0));
        // crp (atom 2) is probed second, by its post (Po): V′ binds phc's P2
        // and Po, then crp's new Cm, then chc's new P1.
        let probed = probe_plan(&q, &plan, &searched);
        assert_eq!(probed.key_lens, [0, 1, 1, 2]);
        assert_eq!(probed.plan.variable_ordering, [1, 3, 2, 0]);
        assert_eq!(
            CostBasedJoinOrder::default().join_order(&q, &plan, &stats),
            searched
        );
    }

    /// An atom with no tuples makes every set it is in estimate 0, not NaN:
    /// `ln 0` is `-inf` and `exp(-inf)` is 0, as long as the divisor stays
    /// finite.
    #[test]
    fn an_empty_access_estimates_zero() {
        let q: JoinQuery = "Q(X) :- r(X), s(X).".parse().unwrap();
        let plan = plan_of(&q);
        // Both empty: the divisor sees two counts of 0.
        let stats = stats_for(&q, &[("r", 0, &[0]), ("s", 0, &[0])]);
        let model = JoinModel::new(&q, &stats);
        assert_eq!(model.estimate(mask(&[0])), 0.0);
        assert_eq!(model.estimate(mask(&[0, 1])), 0.0);
        // Every cost is 0, so the tie goes to the smaller order.
        let order = CostBasedJoinOrder::default()
            .search(&q, &plan, &stats)
            .expect("two atoms fit the budget");
        assert_eq!(order.atoms(), &[0, 1][..]);
        // One empty: every set with it is empty, the other alone is not.
        let stats = stats_for(&q, &[("r", 0, &[0]), ("s", 10, &[10])]);
        let model = JoinModel::new(&q, &stats);
        assert_eq!(model.estimate(mask(&[0, 1])), 0.0);
        assert!(close(model.estimate(mask(&[1])), 10.0));
        // `[r, s]` costs 0 + 0, `[s, r]` costs 10 + 0.
        let order = CostBasedJoinOrder::default()
            .search(&q, &plan, &stats)
            .expect("two atoms fit the budget");
        assert_eq!(order.atoms(), &[0, 1][..]);
    }

    /// Three interchangeable atoms: all six orders cost the same, bit for
    /// bit, so only the tie-break decides. The search meets tied candidates
    /// in `HashMap` order, which differs from map to map, so a lucky order
    /// could hide a missing tie-break: the search is repeated, each time with
    /// fresh maps.
    #[test]
    fn ties_go_to_the_smaller_order() {
        let q: JoinQuery = "Q(X) :- r(X), s(X), t(X).".parse().unwrap();
        let stats = stats_for(&q, &[("r", 10, &[10]), ("s", 10, &[10]), ("t", 10, &[10])]);
        let plan = plan_of(&q);
        for _ in 0..32 {
            let order = CostBasedJoinOrder::default()
                .search(&q, &plan, &stats)
                .expect("three atoms fit the budget");
            assert_eq!(order.atoms(), &[0, 1, 2][..]);
        }
    }

    /// Two components, `{r, s}` over A and B and `{u}` over D: the search
    /// joins one whole before it starts the other, since a Cartesian product
    /// is allowed only when no unjoined atom shares a variable with the joined
    /// ones. The statistics: `r` has 1 tuple, `s` 1,000 with 10 distinct
    /// values of A, `u` 50. So est({r}) = 1, est({u}) = 50, est({s}) = 1,000,
    /// est({r, s}) = 1 · 1,000 / 10 = 100, est({r, u}) = 50 (a product),
    /// est({s, u}) = 50,000 and est({r, s, u}) = 5,000. The cheapest order
    /// over every permutation, `[r, u, s]`, costs 1 + 50 + 5,000 = 5,051: it
    /// crosses to `u` while `s`, which shares A with `r`, is unjoined, so the
    /// search may not take it. The cheapest order it may take, `[u, r, s]`,
    /// costs 50 + 50 + 5,000 = 5,100 (from `{u}` no atom shares a variable, so
    /// `r` is a product, and `s` then joins on A); the others cost 5,101
    /// (`[r, s, u]`), 6,100 (`[s, r, u]`), 55,050 (`[u, s, r]`) and 56,000
    /// (`[s, u, r]`).
    #[test]
    fn a_disconnected_query_joins_each_component_whole() {
        let q: JoinQuery = "Q(A, B, D) :- r(A), s(A, B), u(D).".parse().unwrap();
        let stats = stats_for(&q, &[
            ("r", 1, &[1]),
            ("s", 1_000, &[10, 1_000]),
            ("u", 50, &[50]),
        ]);
        let plan = plan_of(&q);
        let model = JoinModel::new(&q, &stats);
        // The interleaved order is cheaper than any the search may take: the
        // test is not vacuous.
        assert!(close(cost_of(&model, &[0, 2, 1]), 5_051.0));
        let order = CostBasedJoinOrder::default()
            .search(&q, &plan, &stats)
            .expect("three atoms fit the budget");
        assert_eq!(order.atoms(), &[2, 0, 1][..]);
        assert!(close(cost_of(&model, order.atoms()), 5_100.0));
        // `r` follows `u` across a product, so it is probed whole; `s` joins
        // on A.
        assert_eq!(probe_plan(&q, &plan, &order).key_lens, [0, 0, 1]);
    }

    /// The seeds each random-query test plans.
    const JOIN_ORDER_SEEDS: u64 = 300;

    /// est(S) in the product form: the tuple counts' product over
    /// [`containment_divisor`], as the variable search's `CostModel::estimate`
    /// forms it, with no log. Valid only where the product does not overflow.
    fn product_estimate(q: &JoinQuery, stats: &CatalogStats, joined: u64) -> f64 {
        let analysis = analyse(q);
        let mut numerator = 1.0;
        let mut distinct_of: Vec<Vec<f64>> = vec![Vec::new(); analysis.num_vars];
        let mut met: Vec<usize> = Vec::new();
        for (a, atom) in q
            .body
            .iter()
            .enumerate()
            .filter(|&(a, _)| contains(joined, a))
        {
            let atom_stats = AtomStats::of(&atom.name, atom.terms.len(), stats);
            numerator *= atom_stats.tuples;
            for (column, &v) in analysis.predicate_variables[a].iter().enumerate() {
                if distinct_of[v].is_empty() {
                    met.push(v);
                }
                distinct_of[v].push(atom_stats.distinct[column]);
            }
        }
        numerator / containment_divisor(&mut distinct_of, &met)
    }

    /// The log form is the product form: for every non-empty set of atoms of
    /// 300 random queries whose counts span orders of magnitude (small enough
    /// that the product does not overflow), est(S) agrees with the tuple
    /// counts' product over `containment_divisor` to a relative 1e-9.
    #[test]
    fn the_log_estimate_matches_the_product() {
        for seed in 0..JOIN_ORDER_SEEDS {
            let (text, relations) = random_case(&mut Lcg(seed), Counts::Wide);
            let q: JoinQuery = text.parse().unwrap();
            let stats = stats_of(&q, &relations);
            let model = JoinModel::new(&q, &stats);
            for joined in 1..(1u64 << q.body.len()) {
                let log = model.estimate(joined);
                let product = product_estimate(&q, &stats, joined);
                assert!(
                    close(log, product),
                    "seed {seed}: {text}: est({joined:#b}) = {log}, the product form {product}"
                );
            }
        }
    }

    /// A 45-atom chain of 10⁷-row atoms, each column with 10⁷ distinct values:
    /// the product of the tuple counts alone is 10³¹⁵, past `f64`'s 10³⁰⁸, so
    /// a product-form estimate is infinite for every long prefix and every
    /// such prefix costs the same. In log space every interval of the chain
    /// (the sets the search reaches) estimates 10⁷, and the search returns a
    /// permutation.
    #[test]
    fn a_long_chain_does_not_overflow() {
        let body: Vec<String> = (0..45).map(|i| format!("r(V{i}, V{})", i + 1)).collect();
        let q: JoinQuery = format!("Q(V0) :- {}.", body.join(", ")).parse().unwrap();
        let stats = stats_for(&q, &[("r", 10_000_000, &[10_000_000, 10_000_000])]);
        assert!(
            (0..45).map(|_| 1e7_f64).product::<f64>().is_infinite(),
            "the product form would overflow"
        );
        let model = JoinModel::new(&q, &stats);
        for first in 0..45 {
            for last in first..45 {
                let atoms: Vec<usize> = (first..=last).collect();
                let est = model.estimate(mask(&atoms));
                assert!(
                    est.is_finite() && close(est, 1e7),
                    "est({first}..={last}) = {est}, want 1e7"
                );
            }
        }
        let order = CostBasedJoinOrder::default()
            .search(&q, &plan_of(&q), &stats)
            .expect("a 45-atom chain reaches 1,035 sets");
        assert_eq!(order.validate(&q), Ok(()));
    }

    /// Whether `order` is a left-deep order without a needless Cartesian
    /// product: each atom shares a variable with an earlier one, or no unjoined
    /// atom does. Read from the atoms' variables, independently of the model's
    /// bitmasks.
    fn cross_product_free(atom_vars: &[Vec<usize>], order: &[usize]) -> bool {
        let shares = |a: usize, joined: &[usize]| {
            joined
                .iter()
                .any(|&b| atom_vars[a].iter().any(|v| atom_vars[b].contains(v)))
        };
        (1..order.len()).all(|i| {
            let joined = &order[..i];
            shares(order[i], joined) || !order[i..].iter().any(|&a| shares(a, joined))
        })
    }

    /// The search is exact for its cost model: on 300 random queries whose
    /// statistics span orders of magnitude, its order is cross-product-free
    /// and costs what the cheapest such order does, as brute force over every
    /// permutation of the atoms finds it. Exactly, although `f64` rounds: the
    /// search and `cost_of` sum an order's estimates in the same order, and
    /// rounding is monotonic, so no order can come out cheaper than the
    /// search's. (Equal-cost orders may differ in their last bit, so the test
    /// compares costs, not orders; `ties_go_to_the_smaller_order` pins the
    /// tie-break where the costs are bit-equal.)
    #[test]
    #[cfg_attr(
        miri,
        ignore = "enumerates every order, minutes under Miri; the tests above run the search there"
    )]
    fn the_search_finds_the_cheapest_join_order() {
        let mut nontrivial = 0;
        for seed in 0..JOIN_ORDER_SEEDS {
            let (text, relations) = random_case(&mut Lcg(seed), Counts::Wide);
            let q: JoinQuery = text.parse().unwrap();
            let stats = stats_of(&q, &relations);
            let model = JoinModel::new(&q, &stats);
            let atom_vars = analyse(&q).predicate_variables;
            let costs: Vec<f64> = every_order(q.body.len())
                .iter()
                .filter(|order| cross_product_free(&atom_vars, order))
                .map(|order| cost_of(&model, order))
                .collect();
            let least = costs
                .iter()
                .copied()
                .min_by(f64::total_cmp)
                .expect("an order");
            let most = costs
                .iter()
                .copied()
                .max_by(f64::total_cmp)
                .expect("an order");
            let order = CostBasedJoinOrder::default()
                .search(&q, &plan_of(&q), &stats)
                .expect("four atoms fit the budget");
            assert!(
                cross_product_free(&atom_vars, order.atoms()),
                "seed {seed}: {text}: {:?} joins across a product",
                order.atoms()
            );
            assert_eq!(
                cost_of(&model, order.atoms()),
                least,
                "seed {seed}: {text}: searched {:?}",
                order.atoms()
            );
            if most > least {
                nontrivial += 1;
            }
        }
        // A case whose valid orders all cost the same tests nothing. Two atoms
        // of different relations already differ, so most seeds count; the
        // floor fails the test if `random_case` degenerates into queries the
        // search plans trivially.
        assert!(
            nontrivial >= 150,
            "only {nontrivial} of {JOIN_ORDER_SEEDS} random cases have orders of different cost"
        );
    }

    /// A chain `r(A, B), s(B, C), t(C, D)` whose tiny `t` makes the search
    /// start at the far end: it costs 1 + 1 + 1 = 3 against the derived
    /// order's 1,000 + 1,000 + 1 = 2,001.
    fn chain_with_a_tiny_end() -> (JoinQuery, CatalogStats) {
        let q: JoinQuery = "Q(A, B, C, D) :- r(A, B), s(B, C), t(C, D)."
            .parse()
            .unwrap();
        let stats = stats_for(&q, &[
            ("r", 1_000, &[1_000, 1_000]),
            ("s", 1_000, &[1_000, 1_000]),
            ("t", 1, &[1, 1]),
        ]);
        (q, stats)
    }

    /// The budget counts every set reached: the chain's search reaches three
    /// singletons, then `{r, s}` and `{s, t}`, then the whole, 6 in all. At 6
    /// it searches; at 5 (and at 1 and 0) it gives the derived order.
    #[test]
    fn past_the_budget_the_order_is_derived() {
        let (q, stats) = chain_with_a_tiny_end();
        let plan = plan_of(&q);
        let derived = derived_order(&q, &plan);
        assert_eq!(derived.atoms(), &[0, 1, 2][..], "derived");
        let search = |state_budget| {
            CostBasedJoinOrder {
                state_budget,
            }
            .search(&q, &plan, &stats)
        };
        assert_eq!(search(6).expect("6 sets fit").atoms(), &[2, 1, 0][..]);
        for state_budget in [5, 1, 0] {
            assert_eq!(search(state_budget), None, "budget {state_budget}");
            assert_eq!(
                CostBasedJoinOrder {
                    state_budget
                }
                .join_order(&q, &plan, &stats),
                derived,
                "budget {state_budget}"
            );
        }
        assert_eq!(
            CostBasedJoinOrder::default()
                .join_order(&q, &plan, &stats)
                .atoms(),
            &[2, 1, 0][..]
        );
    }

    /// A chain of `atoms` atoms `r(V0, V1), r(V1, V2), …`.
    fn chain_of(atoms: usize) -> (JoinQuery, CatalogStats) {
        let body: Vec<String> = (0..atoms).map(|i| format!("r(V{i}, V{})", i + 1)).collect();
        let q: JoinQuery = format!("Q(V0) :- {}.", body.join(", ")).parse().unwrap();
        let stats = stats_for(&q, &[("r", 10, &[10, 10])]);
        (q, stats)
    }

    /// Past 64 atoms a `u64` cannot index the sets: `search` gives `None`
    /// and `join_order` the derived order. At exactly 64 it searches (a chain
    /// of 64 reaches 2,080 sets).
    #[test]
    fn more_than_64_atoms_get_the_derived_order() {
        let (q, stats) = chain_of(65);
        let plan = plan_of(&q);
        let search = CostBasedJoinOrder::default();
        assert_eq!(search.search(&q, &plan, &stats), None);
        assert_eq!(
            search.join_order(&q, &plan, &stats),
            derived_order(&q, &plan)
        );

        let (q, stats) = chain_of(64);
        let order = search
            .search(&q, &plan_of(&q), &stats)
            .expect("64 atoms are searched");
        assert_eq!(order.validate(&q), Ok(()));
    }

    /// A star of 17 atoms: `c(V1, …, V16)` and a leaf `l(Vi)` on each of its
    /// variables. The leaves meet only through `c`, so the search reaches
    /// every subset that holds `c` (2¹⁶ = 65,536) and each leaf alone (16):
    /// 65,552 sets, past the default budget of 16,384. At exactly 65,552 it
    /// searches, at 65,551 it gives the derived order.
    #[test]
    #[cfg_attr(miri, ignore = "reaches 65,552 sets, minutes under Miri")]
    fn a_seventeen_atom_star_falls_back() {
        let centre: Vec<String> = (1..=16).map(|i| format!("V{i}")).collect();
        let leaves: Vec<String> = (1..=16).map(|i| format!("l(V{i})")).collect();
        let text = format!("Q(V1) :- c({}), {}.", centre.join(", "), leaves.join(", "));
        let q: JoinQuery = text.parse().unwrap();
        let stats = stats_for(&q, &[
            ("c", 10, &[10usize; 16][..]),
            ("l", 10, &[10usize][..]),
        ]);
        let plan = plan_of(&q);
        let derived = derived_order(&q, &plan);

        let default = CostBasedJoinOrder::default();
        assert_eq!(default.search(&q, &plan, &stats), None);
        assert_eq!(default.join_order(&q, &plan, &stats), derived);

        let search = |state_budget| {
            CostBasedJoinOrder {
                state_budget,
            }
            .search(&q, &plan, &stats)
        };
        assert_eq!(search(65_551), None, "one set short");
        let order = search(65_552).expect("65,552 sets fit exactly");
        assert_eq!(order.validate(&q), Ok(()));
    }
}
