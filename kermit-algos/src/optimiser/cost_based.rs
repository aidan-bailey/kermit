//! Cost-based ordering policy: the plan with the lowest estimated cost.

use {
    crate::{
        analysis::analyse,
        optimiser::{
            estimate::{containment_divisor, AtomStats},
            CardinalityOptimiser, CatalogStats, JoinOrdering, QueryOptimiser, QueryPlan,
            StatisticsLevel,
        },
    },
    kermit_parser::JoinQuery,
    std::{
        cmp::Ordering,
        collections::{hash_map::Entry, HashMap},
    },
};

/// Plans the global attribute order with the lowest estimated cost.
///
/// At depth k, Leapfrog Triejoin binds one key per tuple of the join of
/// every atom projected onto the plan's first k variables, `S_k`. That
/// number depends only on the set `S_k`, not on its order, so a plan's cost
/// is `Σ_k est(S_k)`, where `est` is the System R estimate of the join's
/// size: the product of the atoms' projection sizes, divided, per variable,
/// by every column's distinct count except the smallest. The cheapest plan
/// is then a shortest path over sets of bound variables, found by dynamic
/// programming in the style of Selinger et al. (1979). No column order
/// constrains the plan, since a query builds each index with its columns in
/// plan order.
///
/// The search orders the join keys only, the variables two or more atoms
/// carry, and the payload follows them in canonical order (#116). Every key
/// order ends with every key bound, so the payload's estimates are the same
/// after each and cannot change which key order is cheapest. Every subset
/// of the k join keys is a state: 2ᵏ − 1 of them, which fits the default
/// budget up to 14 join keys, however many variables are payload.
///
/// Ties break towards the lexicographically smaller order, so plans are
/// deterministic. A query with more than 64 join keys, or whose search
/// would reach more than [`state_budget`](Self::state_budget) sets, gets
/// [`CardinalityOptimiser`]'s plan, which is payload last too.
///
/// Reads per-column distinct counts, so it declares
/// [`StatisticsLevel::ColumnDistinct`]. See `docs/optimisers/cost-based.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostBasedOptimiser {
    /// The most variable sets the search may reach before it falls back to
    /// [`CardinalityOptimiser`].
    pub state_budget: usize,
}

impl CostBasedOptimiser {
    /// The default [`state_budget`](Self::state_budget): 2¹⁴ = 16,384 sets,
    /// every subset of 14 join keys. The search orders the join keys only
    /// (#116), so a query of up to 14 join keys is always searched in full
    /// however many variables are payload, since its 2ᵏ − 1 sets fit the
    /// budget; the budget only bounds the planning time of a query of more.
    /// The largest committed query, WatDiv's q0034, has 12 variables but three
    /// join keys, so it reaches 7 sets.
    pub const DEFAULT_STATE_BUDGET: usize = 1 << 14;
}

impl Default for CostBasedOptimiser {
    fn default() -> Self {
        Self {
            state_budget: Self::DEFAULT_STATE_BUDGET,
        }
    }
}

impl QueryOptimiser for CostBasedOptimiser {
    fn plan(&self, query: &JoinQuery, stats: &CatalogStats) -> QueryPlan {
        let analysis = analyse(query);
        let keys: Vec<usize> = (0..analysis.num_vars)
            .filter(|&v| analysis.join_keys[v])
            .collect();
        let model = CostModel::new(
            query,
            &analysis.predicate_variables,
            key_bits(&keys, analysis.num_vars),
            stats,
        );
        let Some(mut variable_ordering) = cheapest_order(&model, &keys, self.state_budget) else {
            return CardinalityOptimiser.plan(query, stats);
        };
        variable_ordering.extend((0..analysis.num_vars).filter(|&v| !analysis.join_keys[v]));
        QueryPlan {
            variable_ordering,
        }
    }

    fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::ColumnDistinct }

    fn default_join_ordering(&self) -> JoinOrdering { JoinOrdering::CostBased }
}

/// The one-variable set `{b}`, `b` a variable's bit (see [`key_bits`]). Sets
/// of variables are `u64` bitmasks.
/// The join-order search (`join_order/cost_based.rs`) uses it for sets of
/// atoms.
pub(super) fn bit(b: usize) -> u64 { 1 << b }

/// Whether `set` holds the variable whose bit is `b`.
pub(super) fn contains(set: u64, b: usize) -> bool { set & bit(b) != 0 }

/// The bits the search gives the join keys: `keys[b]` (a canonical variable)
/// is bit `b`, in canonical order, and every other variable has none. So a
/// set of bound keys fits a `u64` whenever there are at most 64 join keys,
/// however many variables are payload, and comparing orders bit by bit
/// compares them canonically, which keeps the tie-break.
fn key_bits(keys: &[usize], num_vars: usize) -> Vec<Option<usize>> {
    let mut bits = vec![None; num_vars];
    for (b, &v) in keys.iter().enumerate() {
        bits[v] = Some(b);
    }
    bits
}

/// `est(S)`: the System R estimate of how many keys LFTJ binds at the depth
/// where the bound variables are `S`.
struct CostModel<'q> {
    atoms: Vec<AtomStats>,
    /// Each atom's variables in column order, as `analyse` numbers them.
    predicate_variables: &'q [Vec<usize>],
    /// `bits[v]`: variable `v`'s bit in a set of bound variables, or `None`
    /// for a variable the search never binds (a payload variable).
    bits: Vec<Option<usize>>,
}

impl<'q> CostModel<'q> {
    /// The model of `query`, which must be the query of accesses (as
    /// [`QueryOptimiser::plan`] receives it): one variable per column, so
    /// `predicate_variables[i][c]` is the variable in atom `i`'s column `c`.
    fn new(
        query: &JoinQuery, predicate_variables: &'q [Vec<usize>], bits: Vec<Option<usize>>,
        stats: &CatalogStats,
    ) -> Self {
        debug_assert!(
            query
                .body
                .iter()
                .zip(predicate_variables)
                .all(|(atom, vars)| vars.len() == atom.terms.len()),
            "the cost model reads the query of accesses: one variable per column"
        );
        let atoms = query
            .body
            .iter()
            .map(|atom| AtomStats::of(&atom.name, atom.terms.len(), stats))
            .collect();
        Self {
            atoms,
            predicate_variables,
            bits,
        }
    }

    /// `est(bound)`: over the atoms with a bound column, the product of
    /// their projections' sizes onto those columns, divided, for each bound
    /// variable, by the distinct counts of every column it occupies except
    /// the smallest (the containment-of-value-sets assumption).
    ///
    /// `bound` is any set of variables, so an atom's bound columns are any
    /// subset of its columns.
    fn estimate(&self, bound: u64) -> f64 {
        if bound == 0 {
            return 1.0;
        }
        let mut numerator = 1.0;
        // Each bound variable's column distinct counts, and the order the
        // variables were first met in: atoms in body order, an atom's
        // variables in canonical order. Any fixed order gives the same value
        // up to rounding; this one follows the #68 prototype
        // (`planners.py`), which the parity check compares against.
        let mut distinct_of: Vec<Vec<f64>> = vec![Vec::new(); self.bits.len()];
        let mut met: Vec<usize> = Vec::new();
        for (atom, vars) in self.atoms.iter().zip(self.predicate_variables) {
            let bound_columns: Vec<usize> = (0..vars.len())
                .filter(|&c| self.bits[vars[c]].is_some_and(|b| contains(bound, b)))
                .collect();
            if bound_columns.is_empty() {
                continue;
            }
            numerator *= atom.projection_size(&bound_columns);
            let mut columns = bound_columns;
            columns.sort_by_key(|&column| vars[column]);
            for column in columns {
                let v = vars[column];
                if distinct_of[v].is_empty() {
                    met.push(v);
                }
                distinct_of[v].push(atom.distinct[column]);
            }
        }
        numerator / containment_divisor(&mut distinct_of, &met)
    }
}

/// The cheapest known way to bind one set of variables.
struct Partial {
    cost: f64,
    order: Vec<usize>,
}

impl Partial {
    /// Whether `self` is preferred to `other`: the lower cost, ties to the
    /// lexicographically smaller order, so the search is deterministic.
    fn beats(&self, other: &Partial) -> bool {
        match self.cost.total_cmp(&other.cost) {
            | Ordering::Less => true,
            | Ordering::Greater => false,
            | Ordering::Equal => self.order < other.order,
        }
    }
}

/// The cheapest order of the join keys `keys` (canonical variables, in
/// canonical order, `keys[b]` having bit `b` in `model`), by a forward
/// dynamic programme over the sets of bound keys. Layer k holds the k-key
/// sets, each with its cheapest order; a set grows by any key not yet in it.
/// The order holds canonical variables.
///
/// `None` past 64 join keys, which a `u64` set cannot index, and once more
/// than `budget` sets have been reached.
fn cheapest_order(model: &CostModel<'_>, keys: &[usize], budget: usize) -> Option<Vec<usize>> {
    if keys.len() > 64 {
        return None;
    }
    layered_search(
        keys.len(),
        budget,
        move |bound| {
            (0..keys.len())
                .filter(move |&b| !contains(bound, b))
                .map(move |b| (b, keys[b]))
        },
        |bound| model.estimate(bound),
    )
}

/// The cheapest order through `layers` layers of sets, by the forward dynamic
/// programme of `cheapest_order` (over sets of join keys) and of
/// `CostBasedJoinOrder::search` (`join_order/cost_based.rs`, over sets of
/// atoms), which share this loop and so `Partial`'s tie-break. Layer k holds
/// the k-element sets reached, each with its cheapest order. `extensions(set)`
/// lists the ways `set` grows as `(bit, item)`: the bit the new element has in
/// a set, and the item the order records for it. `estimate_of(set)` is est of
/// a set, one term of the cost of every order through it. Ties go to the
/// lexicographically smaller order.
///
/// `None` once more than `budget` sets have been reached, and when a layer
/// has no extension (no order completes).
pub(super) fn layered_search<I: Iterator<Item = (usize, usize)>>(
    layers: usize, budget: usize, extensions: impl Fn(u64) -> I, estimate_of: impl Fn(u64) -> f64,
) -> Option<Vec<usize>> {
    let mut layer = HashMap::from([(0u64, Partial {
        cost: 0.0,
        order: Vec::new(),
    })]);
    let mut reached = 0usize;
    for _ in 0..layers {
        let mut next: HashMap<u64, Partial> = HashMap::new();
        let mut estimates: HashMap<u64, f64> = HashMap::new();
        for (&set, partial) in &layer {
            for (b, item) in extensions(set) {
                let extended = set | bit(b);
                let estimate = *estimates
                    .entry(extended)
                    .or_insert_with(|| estimate_of(extended));
                let mut order = partial.order.clone();
                order.push(item);
                let candidate = Partial {
                    cost: partial.cost + estimate,
                    order,
                };
                match next.entry(extended) {
                    | Entry::Vacant(slot) => {
                        reached += 1;
                        if reached > budget {
                            return None;
                        }
                        slot.insert(candidate);
                    },
                    | Entry::Occupied(mut slot) => {
                        if candidate.beats(slot.get()) {
                            slot.insert(candidate);
                        }
                    },
                }
            }
        }
        layer = next;
    }
    layer.into_values().next().map(|partial| partial.order)
}

#[cfg(test)]
pub(in crate::optimiser) mod tests {
    use {
        super::*,
        crate::optimiser::{LexicographicOptimiser, RelationStats},
        kermit_parser::JoinQuery,
    };

    /// Statistics for `q`'s relations: `(name, tuples, per-column distinct
    /// counts)`.
    pub(in crate::optimiser) fn stats_for(
        q: &JoinQuery, relations: &[(&str, usize, &[usize])],
    ) -> CatalogStats {
        CatalogStats::for_query(q, |name| {
            let &(_, tuples, distinct) = relations.iter().find(|(n, ..)| *n == name)?;
            Some(RelationStats::new(tuples, distinct.len()).with_column_distinct(distinct.to_vec()))
        })
    }

    /// Every variable boundable, at its own bit: the model the estimate
    /// tables are written against.
    fn identity_bits(num_vars: usize) -> Vec<Option<usize>> { (0..num_vars).map(Some).collect() }

    /// `est` of the set of canonical variable indices `vars`.
    fn estimate(q: &JoinQuery, stats: &CatalogStats, vars: &[usize]) -> f64 {
        let analysis = analyse(q);
        let model = CostModel::new(
            q,
            &analysis.predicate_variables,
            identity_bits(analysis.num_vars),
            stats,
        );
        model.estimate(vars.iter().fold(0, |set, &v| set | bit(v)))
    }

    #[test]
    fn a_join_on_one_variable_divides_by_the_larger_distinct_count() {
        // |R ⋈ S| on Y = |R| · |S| / max(V(R, Y), V(S, Y)) = 100 · 60 / 40.
        let q: JoinQuery = "Q(X, Y, Z) :- R(X, Y), S(Z, Y).".parse().unwrap();
        let stats = stats_for(&q, &[("R", 100, &[10, 20]), ("S", 60, &[30, 40])]);
        assert_eq!(estimate(&q, &stats, &[0, 1, 2]), 150.0);
    }

    #[test]
    fn a_partly_bound_atom_contributes_its_first_columns_distinct_count() {
        let q: JoinQuery = "Q(X, Y) :- R(X, Y).".parse().unwrap();
        let stats = stats_for(&q, &[("R", 100, &[10, 20])]);
        assert_eq!(estimate(&q, &stats, &[0]), 10.0);
        assert_eq!(estimate(&q, &stats, &[]), 1.0);
    }

    #[test]
    fn a_longer_prefix_assumes_independent_columns_capped_by_the_tuples() {
        let q: JoinQuery = "Q(X, Y, Z) :- T(X, Y, Z).".parse().unwrap();
        let stats = stats_for(&q, &[("T", 1000, &[10, 5, 7])]);
        assert_eq!(estimate(&q, &stats, &[0, 1]), 50.0);
        let stats = stats_for(&q, &[("T", 1000, &[100, 50, 7])]);
        assert_eq!(estimate(&q, &stats, &[0, 1]), 1000.0);
    }

    #[test]
    fn empty_relations_estimate_zero_not_nan() {
        let q: JoinQuery = "Q(X) :- R(X), S(X).".parse().unwrap();
        let stats = stats_for(&q, &[("R", 0, &[0]), ("S", 0, &[0])]);
        assert_eq!(estimate(&q, &stats, &[0]), 0.0);
    }

    /// The worked micro-example of `docs/optimisers/cost-based.md`, planned
    /// as `prepare` plans it: over the accesses of
    /// `Q(A, B, Y) :- small(A, Y), link(c7, B), owns(B, Y).`, whose
    /// statistics are keyed by access id. `@1` is `link` filtered to
    /// `col0=7`: the 12 rows that match, and B's 12 distinct values.
    /// Canonical indices: A = 0, B = 1, Y = 2.
    fn worked_example() -> (JoinQuery, CatalogStats) {
        let text = "Q(A, B, Y) :- small(A, Y), link(c7, B), owns(B, Y).";
        let accesses = crate::extract_accesses(&text.parse().unwrap()).unwrap();
        assert_eq!(accesses.accesses.len(), 3, "one access per atom");
        let stats = stats_for(&accesses.query, &[
            ("@0", 100, &[100, 10]),
            ("@1", 12, &[12]),
            ("@2", 40_000, &[20_000, 10]),
        ]);
        (accesses.query, stats)
    }

    /// The estimate table of the worked example.
    #[test]
    fn worked_example_estimates() {
        let (q, stats) = worked_example();
        for (vars, want) in [
            (&[0][..], 100.0),
            (&[1][..], 12.0),
            (&[2][..], 10.0),
            (&[0, 1][..], 1_200.0),
            (&[0, 2][..], 100.0),
            (&[1, 2][..], 24.0),
            (&[0, 1, 2][..], 240.0),
        ] {
            assert_eq!(estimate(&q, &stats, vars), want, "est({vars:?})");
        }
    }

    /// The plans table of the worked example: each order's cost, the sum of
    /// the estimates of its prefixes, then the plans each optimiser picks.
    #[test]
    fn worked_example_plans() {
        let (q, stats) = worked_example();
        let cost = |order: &[usize]| -> f64 {
            (1..=order.len())
                .map(|k| estimate(&q, &stats, &order[..k]))
                .sum()
        };
        for (order, want) in [
            (&[2, 1, 0][..], 274.0),
            (&[1, 2, 0][..], 276.0),
            (&[2, 0, 1][..], 350.0),
            (&[1, 0, 2][..], 1_452.0),
            (&[0, 1, 2][..], 1_540.0),
        ] {
            assert_eq!(cost(order), want, "cost({order:?})");
        }
        let plan = CostBasedOptimiser::default().plan(&q, &stats);
        assert_eq!(plan.variable_ordering, vec![2, 1, 0], "cost-based");
        let cardinality = CardinalityOptimiser.plan(&q, &stats);
        // Payload last (#116): B and Y are join keys, ranked 12 and 100, and A
        // is payload.
        assert_eq!(cardinality.variable_ordering, vec![1, 2, 0], "cardinality");
    }

    #[test]
    fn equal_costs_take_the_lexicographically_smaller_order() {
        // X and Y are interchangeable, so both orders cost 10 + 100. The
        // search meets tied candidates in `HashMap` order, which changes
        // from map to map, so a lucky order could hide a missing tie-break:
        // each plan is repeated, every time with fresh maps.
        // Both are join keys (#116), so the search orders them: each costs
        // est = 10 · 10 / 10 alone, and both together 100.
        let q: JoinQuery = "Q(X, Y) :- R(X), R(Y), S(X), S(Y).".parse().unwrap();
        let stats = stats_for(&q, &[("R", 10, &[10]), ("S", 10, &[10])]);
        // Swapping the head swaps the canonical indices; the smaller still
        // comes first.
        let swapped: JoinQuery = "Q(Y, X) :- R(X), R(Y), S(X), S(Y).".parse().unwrap();
        for _ in 0..64 {
            let plan = CostBasedOptimiser::default().plan(&q, &stats);
            assert_eq!(plan.variable_ordering, vec![0, 1]);
            let plan = CostBasedOptimiser::default().plan(&swapped, &stats);
            assert_eq!(plan.variable_ordering, vec![0, 1]);
        }
    }

    #[test]
    fn a_fully_bound_atom_counts_its_tuples_not_its_first_column() {
        // A multiset (the hash trie) can hold more tuples than distinct
        // values; a fully bound unary atom still contributes its tuples.
        let q: JoinQuery = "Q(X) :- R(X).".parse().unwrap();
        let stats = stats_for(&q, &[("R", 10, &[4])]);
        assert_eq!(estimate(&q, &stats, &[0]), 10.0);
    }

    #[test]
    fn an_empty_relation_the_set_does_not_touch_leaves_the_estimate_alone() {
        // At the depth that binds only X, LFTJ enumerates R's keys whatever
        // S holds.
        let q: JoinQuery = "Q(X, Y) :- R(X), S(Y).".parse().unwrap();
        let stats = stats_for(&q, &[("R", 10, &[10]), ("S", 0, &[0])]);
        assert_eq!(estimate(&q, &stats, &[0]), 10.0);
    }

    #[test]
    fn a_relation_without_statistics_is_assumed_large() {
        // Each atom twice, so X and Y are join keys and the search orders
        // them (#116).
        let q: JoinQuery = "Q(X, Y) :- Known(X), Known(X), Unknown(Y), Unknown(Y)."
            .parse()
            .unwrap();
        let stats = stats_for(&q, &[("Known", 10, &[10])]);
        let plan = CostBasedOptimiser::default().plan(&q, &stats);
        assert_eq!(plan.variable_ordering, vec![0, 1]);
        let q: JoinQuery = "Q(Y, X) :- Known(X), Known(X), Unknown(Y), Unknown(Y)."
            .parse()
            .unwrap();
        let plan = CostBasedOptimiser::default().plan(&q, &stats);
        assert_eq!(plan.variable_ordering, vec![1, 0]);
    }

    #[test]
    fn a_column_without_a_distinct_count_is_assumed_a_key() {
        let q: JoinQuery = "Q(X, Y) :- R(X, Y).".parse().unwrap();
        let stats = CatalogStats::for_query(&q, |_| Some(RelationStats::new(100, 2)));
        assert_eq!(estimate(&q, &stats, &[0]), 100.0);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "the cost model reads the query of accesses")]
    fn a_query_with_a_constant_term_is_refused() {
        let q: JoinQuery = "Q(X) :- R(c5, X).".parse().unwrap();
        let stats = stats_for(&q, &[("R", 10, &[10, 10])]);
        CostBasedOptimiser::default().plan(&q, &stats);
    }

    #[test]
    fn the_budget_counts_every_set_reached() {
        // Only B and Y are join keys (A is payload, #116), so the search
        // reaches the 2 + 1 = 3 non-empty sets of them.
        let (q, stats) = worked_example();
        let fits = CostBasedOptimiser {
            state_budget: 3,
        }
        .plan(&q, &stats);
        assert_eq!(fits.variable_ordering, vec![2, 1, 0]);
        let cardinality = CardinalityOptimiser.plan(&q, &stats);
        assert_eq!(
            CostBasedOptimiser {
                state_budget: 2
            }
            .plan(&q, &stats),
            cardinality
        );
        assert_eq!(
            CostBasedOptimiser {
                state_budget: 0
            }
            .plan(&q, &stats),
            cardinality
        );
    }

    /// The guard counts join keys: every variable sits in two atoms here.
    #[test]
    fn more_than_64_join_keys_get_cardinalitys_plan() {
        let body: Vec<String> = (0..65).map(|v| format!("R(V{v}), S(V{v})")).collect();
        let q: JoinQuery = format!("Q(V0) :- {}.", body.join(", ")).parse().unwrap();
        let stats = stats_for(&q, &[("R", 10, &[10]), ("S", 10, &[10])]);
        assert_eq!(
            CostBasedOptimiser::default().plan(&q, &stats),
            CardinalityOptimiser.plan(&q, &stats)
        );
    }

    /// The worked example with 64 payload atoms added: 67 variables, but two
    /// join keys, so the search runs and binds Y before B (cost 10 + 24
    /// against 12 + 24), where Cardinality binds B, the smaller, first.
    #[test]
    fn many_payload_variables_leave_the_search_to_the_join_keys() {
        let payload: Vec<String> = (0..64).map(|v| format!("p(V{v})")).collect();
        let text = format!(
            "Q(A, B, Y) :- small(A, Y), link(c7, B), owns(B, Y), {}.",
            payload.join(", ")
        );
        let accesses = crate::extract_accesses(&text.parse().unwrap()).unwrap();
        let mut relations: Vec<(String, usize, Vec<usize>)> = vec![
            ("@0".into(), 100, vec![100, 10]),
            ("@1".into(), 12, vec![12]),
            ("@2".into(), 40_000, vec![20_000, 10]),
        ];
        relations.extend((3..67).map(|k| (format!("@{k}"), 5, vec![5])));
        let borrowed: Vec<(&str, usize, &[usize])> = relations
            .iter()
            .map(|(name, tuples, distinct)| (name.as_str(), *tuples, distinct.as_slice()))
            .collect();
        let stats = stats_for(&accesses.query, &borrowed);
        let plan = CostBasedOptimiser::default()
            .plan(&accesses.query, &stats)
            .variable_ordering;
        assert_eq!(
            &plan[..2],
            &[2, 1],
            "the search's key order, not Cardinality's"
        );
        // Then the payload in canonical order: A, then V0 to V63.
        let payload: Vec<usize> = std::iter::once(0).chain(3..67).collect();
        assert_eq!(&plan[2..], payload.as_slice());
        assert_eq!(
            &CardinalityOptimiser
                .plan(&accesses.query, &stats)
                .variable_ordering[..2],
            &[1, 2]
        );
    }

    #[test]
    fn it_reads_column_distinct_counts() {
        assert_eq!(
            CostBasedOptimiser::default().required_statistics(),
            StatisticsLevel::ColumnDistinct
        );
    }

    /// An atom's bound columns need not be a stored-order prefix: `{Y}`
    /// binds `R`'s second column alone, and the estimate reads that
    /// column's distinct count.
    #[test]
    fn the_bound_columns_need_not_be_a_prefix() {
        let q: JoinQuery = "Q(X, Y) :- R(X, Y).".parse().unwrap();
        let stats = stats_for(&q, &[("R", 100, &[10, 20])]);
        assert_eq!(estimate(&q, &stats, &[1]), 20.0);
        assert_eq!(estimate(&q, &stats, &[0]), 10.0);
        assert_eq!(estimate(&q, &stats, &[0, 1]), 100.0);
    }

    /// A non-prefix pair of a ternary atom multiplies those columns'
    /// distinct counts, capped at the tuples, like a prefix does.
    #[test]
    fn a_column_pair_assumes_independent_columns_capped_by_the_tuples() {
        let q: JoinQuery = "Q(X, Y, Z) :- T(X, Y, Z).".parse().unwrap();
        let stats = stats_for(&q, &[("T", 1000, &[10, 5, 7])]);
        assert_eq!(estimate(&q, &stats, &[0, 2]), 70.0);
        let stats = stats_for(&q, &[("T", 1000, &[100, 50, 70])]);
        assert_eq!(estimate(&q, &stats, &[1, 2]), 1000.0);
    }

    /// `S` is tiny, although `R(X, Y)` lists `X` first: no column order
    /// constrains the plan, so the cheap side goes first.
    #[test]
    fn the_cheap_side_goes_first() {
        // U(X) makes X a join key too (#116), so the cost alone decides:
        // est({Y}) = 1 against est({X}) = 1000.
        let q: JoinQuery = "Q(X, Y) :- R(X, Y), S(Y), U(X).".parse().unwrap();
        let stats = stats_for(&q, &[
            ("R", 1000, &[1000, 1000]),
            ("S", 1, &[1]),
            ("U", 1000, &[1000]),
        ]);
        assert_eq!(
            CostBasedOptimiser::default()
                .plan(&q, &stats)
                .variable_ordering,
            vec![1, 0]
        );
    }

    /// A ternary atom joined with itself, so every variable is a join key
    /// (#116): the search binds its most selective column first, whatever
    /// its position.
    #[test]
    fn the_most_selective_column_goes_first() {
        let q: JoinQuery = "Q(X, Y, Z) :- T(X, Y, Z), T(X, Y, Z).".parse().unwrap();
        let stats = stats_for(&q, &[("T", 1000, &[10, 5, 7])]);
        // est({Y}) = 5 is the cheapest first step; then est({Y, Z}) = 35
        // beats est({X, Y}) = 50, and every order ends at est({X, Y, Z}) =
        // 1000² / 350: Y, Z, X costs 2 below the next best, Z, Y, X.
        assert_eq!(
            CostBasedOptimiser::default()
                .plan(&q, &stats)
                .variable_ordering,
            vec![1, 2, 0]
        );
    }

    /// A 64-bit linear congruential generator (Knuth's MMIX constants), as
    /// `kermit/tests/common/oracle.rs` has: seeded, so a failing case
    /// reproduces, with no new dependency.
    pub(in crate::optimiser) struct Lcg(pub(in crate::optimiser) u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.0 >> 33
        }

        /// A value in `0..n`.
        pub(in crate::optimiser) fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// Relations as `(name, tuples, per-column distinct counts)`.
    pub(in crate::optimiser) type Relations = Vec<(String, usize, Vec<usize>)>;

    /// How [`random_case`] draws a relation's counts.
    #[derive(Debug, Clone, Copy)]
    pub(in crate::optimiser) enum Counts {
        /// Zero or a power of two up to 8. Every estimate is then a power
        /// of two (or zero) in a range `f64` sums exactly, so plans that tie
        /// mathematically tie in floating point too, and ties are common.
        SmallPowersOfTwo,
        /// Tuples and distinct counts spread log-uniformly up to millions,
        /// so plans' costs differ by orders of magnitude, as real
        /// statistics' do.
        Wide,
    }

    /// A count spread log-uniformly over 1 to 9,000,000.
    fn log_uniform(rng: &mut Lcg) -> usize { (1 + rng.below(9)) * 10usize.pow(rng.below(7) as u32) }

    /// A random query as the planner receives it, and its statistics: two
    /// to four atoms over three relations of arity 1–3, each atom's columns
    /// distinct variables (an access repeats none) drawn from four, and the
    /// head every variable used. Four, not more, so that most variables are
    /// carried by two atoms: the search orders only the join keys (#116), and
    /// a case with one join key would test nothing.
    pub(in crate::optimiser) fn random_case(rng: &mut Lcg, counts: Counts) -> (String, Relations) {
        let relations: Relations = (0..3)
            .map(|i| {
                let arity = 1 + rng.below(3);
                let (tuples, distinct) = match counts {
                    | Counts::SmallPowersOfTwo => {
                        let tuples: usize = match rng.below(5) {
                            | 0 => 0,
                            | k => 1 << (k - 1),
                        };
                        let distinct = (0..arity)
                            .map(|_| {
                                if tuples == 0 {
                                    0
                                } else {
                                    1 << rng.below(tuples.trailing_zeros() as usize + 1)
                                }
                            })
                            .collect();
                        (tuples, distinct)
                    },
                    | Counts::Wide => {
                        let tuples = log_uniform(rng);
                        let distinct = (0..arity).map(|_| log_uniform(rng).min(tuples)).collect();
                        (tuples, distinct)
                    },
                };
                (format!("r{i}"), tuples, distinct)
            })
            .collect();
        let mut used: Vec<String> = Vec::new();
        let atoms: Vec<String> = (0..2 + rng.below(3))
            .map(|_| {
                let (name, _, distinct) = &relations[rng.below(relations.len())];
                let mut pool: Vec<usize> = (0..4).collect();
                let terms: Vec<String> = (0..distinct.len())
                    .map(|_| {
                        let v = format!("V{}", pool.remove(rng.below(pool.len())));
                        if !used.contains(&v) {
                            used.push(v.clone());
                        }
                        v
                    })
                    .collect();
                format!("{name}({})", terms.join(", "))
            })
            .collect();
        let text = format!("Q({}) :- {}.", used.join(", "), atoms.join(", "));
        (text, relations)
    }

    /// Every order of `num_vars` variables, in lexicographic order.
    pub(in crate::optimiser) fn every_order(num_vars: usize) -> Vec<Vec<usize>> {
        fn extend(num_vars: usize, order: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            if order.len() == num_vars {
                out.push(order.clone());
                return;
            }
            for v in 0..num_vars {
                if !order.contains(&v) {
                    order.push(v);
                    extend(num_vars, order, out);
                    order.pop();
                }
            }
        }
        let mut out = Vec::new();
        extend(num_vars, &mut Vec::new(), &mut out);
        out
    }

    /// `Σ_k est(S_k)` for `order`, summed in the order the search sums it.
    fn cost_of(model: &CostModel<'_>, order: &[usize]) -> f64 {
        let mut bound = 0;
        order.iter().fold(0.0, |cost, &v| {
            bound |= bit(v);
            cost + model.estimate(bound)
        })
    }

    /// The statistics of `relations` for `q`: `stats_for` over the borrowed
    /// slice it takes.
    pub(in crate::optimiser) fn stats_of(q: &JoinQuery, relations: &Relations) -> CatalogStats {
        let borrowed: Vec<(&str, usize, &[usize])> = relations
            .iter()
            .map(|(name, tuples, distinct)| (name.as_str(), *tuples, distinct.as_slice()))
            .collect();
        stats_for(q, &borrowed)
    }

    /// The search's plan for one random case and what brute force finds.
    struct Searched {
        plan: Vec<usize>,
        plan_cost: f64,
        /// The cheapest valid order, ties to the lexicographically smaller.
        cheapest: Vec<usize>,
        least: f64,
    }

    /// Plans `q` and enumerates every order of its variables.
    fn search_and_enumerate(q: &JoinQuery, relations: &Relations) -> Searched {
        let stats = stats_of(q, relations);
        let analysis = analyse(q);
        let model = CostModel::new(
            q,
            &analysis.predicate_variables,
            identity_bits(analysis.num_vars),
            &stats,
        );
        // The orders the search can return (#116): each order of the join
        // keys, then the payload in canonical order.
        let keys: Vec<usize> = (0..analysis.num_vars)
            .filter(|&v| analysis.join_keys[v])
            .collect();
        let payload: Vec<usize> = (0..analysis.num_vars)
            .filter(|&v| !analysis.join_keys[v])
            .collect();
        let mut best: Option<(f64, Vec<usize>)> = None;
        for key_order in every_order(keys.len()) {
            let order: Vec<usize> = key_order
                .iter()
                .map(|&k| keys[k])
                .chain(payload.iter().copied())
                .collect();
            let cost = cost_of(&model, &order);
            if best.as_ref().is_none_or(|(least, _)| cost < *least) {
                best = Some((cost, order));
            }
        }
        let (least, cheapest) = best.expect("every query has an order");
        let plan = CostBasedOptimiser::default()
            .plan(q, &stats)
            .variable_ordering;
        Searched {
            plan_cost: cost_of(&model, &plan),
            plan,
            cheapest,
            least,
        }
    }

    /// The seeds each random-query test plans.
    const SEARCH_SEEDS: u64 = 300;

    /// The search is exact for its cost model: on random queries whose
    /// statistics span orders of magnitude, its plan costs what the
    /// cheapest order does, as brute force over every order finds it.
    /// Exactly, although `f64` rounds: the search sums each order's
    /// estimates in the order `cost_of` does, and rounding is monotonic, so
    /// no order can come out cheaper than the plan.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "enumerates every order, minutes under Miri; the tests above run the search there"
    )]
    fn the_search_finds_the_cheapest_order() {
        let mut nontrivial = 0;
        for seed in 0..SEARCH_SEEDS {
            let (text, relations) = random_case(&mut Lcg(seed), Counts::Wide);
            let q: JoinQuery = text.parse().unwrap();
            let searched = search_and_enumerate(&q, &relations);
            assert_eq!(
                searched.plan_cost, searched.least,
                "seed {seed}: {text}: planned {:?}, cheapest {:?}",
                searched.plan, searched.cheapest
            );
            // Lexicographic's plan: the join keys, then the payload, each in
            // canonical order (#116).
            let canonical = LexicographicOptimiser.plan(&q, &CatalogStats::default());
            if searched.plan != canonical.variable_ordering {
                nontrivial += 1;
            }
        }
        // Observed: 84 of the 300 seeds, against Lexicographic's payload-last
        // plan (#116). Before #116 the search ordered the payload too and 215
        // planned off the identity order; with only the join keys to order,
        // a pool of six variables gave 64. The floor fails the test if
        // `random_case` degenerates into queries the search plans trivially.
        assert!(
            nontrivial >= 63,
            "only {nontrivial} of {SEARCH_SEEDS} random cases plan off the canonical order"
        );
    }

    /// Among plans of equal cost the search takes the lexicographically
    /// smallest order, as brute force does, on random queries whose
    /// statistics make ties common and exact.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "enumerates every order, minutes under Miri; the tests above run the search there"
    )]
    fn random_ties_take_the_lexicographically_smaller_order() {
        for seed in 0..SEARCH_SEEDS {
            let (text, relations) = random_case(&mut Lcg(seed), Counts::SmallPowersOfTwo);
            let q: JoinQuery = text.parse().unwrap();
            let searched = search_and_enumerate(&q, &relations);
            assert_eq!(searched.plan, searched.cheapest, "seed {seed}: {text}");
        }
    }
}
