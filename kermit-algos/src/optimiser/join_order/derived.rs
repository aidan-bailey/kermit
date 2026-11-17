//! The join order a variable order implies: the binary hash join's rule.
//!
//! A variable order is a sequence of binding events: read left to right, each
//! variable not yet bound is bound by joining an atom that carries it.
//! [`derived_order`] reads that as a left-deep join order over the atoms of an
//! access query ([`crate::extract_accesses`]). It reads only the atoms'
//! variables and the plan, never data.
//!
//! ```text
//! bound ← ∅;  order ← []
//! while some atom is unjoined:
//!     u ← the first variable of V not in bound
//!     a ← among the unjoined atoms containing u, the one with the most
//!         variables in bound (ties: the earliest in the body)
//!     join a;  bound ← bound ∪ vars(a)
//!     join, in body order, every unjoined atom whose variables are all in
//!         bound (pure filters, probed as soon as their key is complete)
//! ```
//!
//! The rule cannot reach every join order: a `q2`-shaped query (a cycle
//! through a shared comment atom) gets the same tie-break pick of the comment
//! atom under every variable order, so some of its orders are reachable only
//! through an explicit [`JoinOrder`] (spec decision 2).

use {
    super::{JoinOrder, JoinOrderOptimiser},
    crate::{
        analysis::analyse,
        optimiser::{CatalogStats, QueryPlan},
        probe_plan::Joiner,
    },
    kermit_parser::JoinQuery,
    std::cmp::Reverse,
};

/// The join order of `query` under the variable order `plan`, by the rule in
/// the module documentation.
///
/// # Panics
///
/// Panics if `plan` is not a plan of `query`: it names no unbound variable
/// for an unjoined atom.
pub(crate) fn derived_order(query: &JoinQuery, plan: &QueryPlan) -> JoinOrder {
    let analysis = analyse(query);
    let atom_count = analysis.predicate_variables.len();
    let mut joiner = Joiner::new(&plan.variable_ordering, &analysis);
    while joiner.joined_count() < atom_count {
        // Every unjoined atom has an unbound variable (one with none was
        // joined as a filter), so the plan names one.
        let u = plan
            .variable_ordering
            .iter()
            .copied()
            .find(|&v| !joiner.is_bound(v))
            .expect("derived_order: an unjoined atom has an unbound variable of the plan");
        let driver = (0..atom_count)
            .filter(|&a| !joiner.is_joined(a) && analysis.predicate_variables[a].contains(&u))
            .min_by_key(|&a| (Reverse(joiner.bound_in(a)), a))
            .expect("derived_order: some unjoined atom carries the plan's next variable");
        joiner.join(driver);
        for (a, vars) in analysis.predicate_variables.iter().enumerate() {
            if !joiner.is_joined(a) && vars.iter().all(|&v| joiner.is_bound(v)) {
                joiner.join(a);
            }
        }
    }
    JoinOrder::new(joiner.atoms().to_vec())
}

/// The derived rule: the join order the binary hash join has always read off
/// the variable order (`derived_order`). It ignores statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DerivedJoinOrder;

impl JoinOrderOptimiser for DerivedJoinOrder {
    fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, _stats: &CatalogStats) -> JoinOrder {
        derived_order(query, plan)
    }
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::{
            analyse, canonical_names,
            optimiser::{CatalogStats, RelationStats, StatisticsLevel},
            probe_plan::{
                probe_plan,
                suite::{accesses_of, permutations, QUERIES},
                ProbePlan,
            },
        },
        std::collections::HashSet,
    };

    /// `order` (variable names) as a plan of `query`.
    fn plan_of(query: &JoinQuery, order: &[&str]) -> QueryPlan {
        let names = canonical_names(query);
        QueryPlan {
            variable_ordering: order
                .iter()
                .map(|name| {
                    names
                        .iter()
                        .position(|n| n == name)
                        .expect("a query variable")
                })
                .collect(),
        }
    }

    /// The probe plan of the derived join order of `text` under the variable
    /// order `order`.
    fn joined(text: &str, order: &[&str]) -> ProbePlan {
        let accesses = accesses_of(text);
        let plan = plan_of(&accesses.query, order);
        probe_plan(
            &accesses.query,
            &plan,
            &derived_order(&accesses.query, &plan),
        )
    }

    fn expected(atoms: &[usize], key_lens: &[usize], ordering: &[usize]) -> ProbePlan {
        ProbePlan {
            atoms: atoms.to_vec(),
            key_lens: key_lens.to_vec(),
            plan: QueryPlan {
                variable_ordering: ordering.to_vec(),
            },
        }
    }

    /// The spec's worked example 1, renamed: a tie between `R` and `T` goes to
    /// the earlier atom, and `T` is probed on both its variables once `S` has
    /// bound `C`.
    #[test]
    fn a_triangle_joins_in_body_order_with_growing_keys() {
        let got = joined("Q(A, B, C) :- R(A, B), S(B, C), T(A, C).", &["A", "B", "C"]);
        assert_eq!(got, expected(&[0, 1, 2], &[0, 1, 2], &[0, 1, 2]));
    }

    /// The spec's worked example 2, renamed: `S(Y, Z)` is probed on `Z`, which
    /// `P(X, Z)` bound before `Y`, so `Z` moves ahead of `Y` in `V′`.
    #[test]
    fn a_shared_variable_is_bound_before_the_variable_that_precedes_it() {
        let got = joined("Q(X, Y, Z) :- P(X, Z), S(Y, Z).", &["X", "Y", "Z"]);
        // X = 0, Y = 1, Z = 2; V′ = [X, Z, Y].
        assert_eq!(got, expected(&[0, 1], &[0, 1], &[0, 2, 1]));
    }

    /// Worked example 3: atoms that share nothing join as a cross product,
    /// each with an empty key, and `V′` groups each atom's variables.
    #[test]
    fn atoms_that_share_nothing_join_as_a_cross_product() {
        let got = joined("Q(A, B, C, D) :- R(A, B), S(C, D).", &["A", "C", "B", "D"]);
        assert_eq!(got, expected(&[0, 1], &[0, 0], &[0, 1, 2, 3]));
    }

    /// The rule follows `V`: with `D` first among the unbound variables, `T`
    /// (which carries it, and shares nothing bound) beats `S` (which shares
    /// `B` but does not carry `D`), so `V` forces a cross product, as it does
    /// for LFTJ. `S` is then probed as a filter on both its variables.
    #[test]
    fn a_connected_atom_without_the_next_variable_loses_to_an_unconnected_one_with_it() {
        let got = joined("Q(A, B, C, D) :- R(A, B), S(B, C), T(D, C).", &[
            "A", "D", "B", "C",
        ]);
        // A = 0, B = 1, C = 2, D = 3; V′ = [A, B, D, C].
        assert_eq!(got, expected(&[0, 2, 1], &[0, 0, 2], &[0, 1, 3, 2]));
    }

    /// Among the atoms that carry the next variable, the one with the most
    /// bound variables wins over an earlier one with fewer.
    #[test]
    fn the_atom_with_the_most_bound_variables_wins_over_an_earlier_one() {
        let got = joined("Q(A, B, C, D) :- R(A, B), S(C, D), T(C, B, D).", &[
            "A", "B", "C", "D",
        ]);
        // After R, C is next: S has no bound variable, T has B.
        assert_eq!(got, expected(&[0, 2, 1], &[0, 1, 2], &[0, 1, 2, 3]));
    }

    /// An atom whose variables are all bound is probed at once, in body
    /// order, before the next unbound variable picks its atom.
    #[test]
    fn a_complete_atom_is_probed_as_soon_as_its_key_is_bound() {
        let got = joined("Q(X, Y, Z) :- R(X, Y), S(Z), T(X), U(Y, Z).", &[
            "X", "Y", "Z",
        ]);
        // R drives and binds X, Y, so T is probed at once; Z then goes to U
        // (Y is bound) rather than S, and S is probed last.
        assert_eq!(got, expected(&[0, 2, 3, 1], &[0, 1, 1, 1], &[0, 1, 2]));
    }

    #[test]
    fn a_query_with_no_accesses_has_the_empty_order() {
        let mut query: JoinQuery = "Q(c9) :- r0(c1, c2), s(c3).".parse().expect("parse");
        query.head.terms.clear();
        let accesses =
            crate::extract_accesses(&crate::rewrite_placeholders(query)).expect("extract");
        assert!(accesses.accesses.is_empty());
        let plan = QueryPlan {
            variable_ordering: vec![],
        };
        assert_eq!(
            probe_plan(
                &accesses.query,
                &plan,
                &derived_order(&accesses.query, &plan)
            ),
            expected(&[], &[], &[])
        );
    }

    /// Checks the properties of the rule on one result, without re-running
    /// the rule: it reads `ordered` back against `query` and `order`.
    fn check(context: &str, query: &JoinQuery, order: &[usize], ordered: &ProbePlan) {
        let vars = analyse(query).predicate_variables;
        let prime = &ordered.plan.variable_ordering;

        // V′ is a permutation, and each atom joins once.
        let mut sorted = prime.clone();
        sorted.sort_unstable();
        assert_eq!(
            sorted,
            (0..order.len()).collect::<Vec<_>>(),
            "{context}: V′ is a permutation"
        );
        let mut once = ordered.atoms.clone();
        once.sort_unstable();
        assert_eq!(
            once,
            (0..vars.len()).collect::<Vec<_>>(),
            "{context}: each atom joins once"
        );
        assert_eq!(ordered.key_lens.len(), ordered.atoms.len(), "{context}");

        let position_in = |ordering: &[usize]| -> Vec<usize> {
            let mut position = vec![0; ordering.len()];
            for (at, &variable) in ordering.iter().enumerate() {
                position[variable] = at;
            }
            position
        };
        let in_prime = position_in(prime);
        let in_order = position_in(order);

        let mut bound: HashSet<usize> = HashSet::new();
        let mut rebuilt: Vec<usize> = Vec::new();
        let mut previous_filter: Option<usize> = None;
        for (rank, &atom) in ordered.atoms.iter().enumerate() {
            // The key is a prefix of the atom's V′-ordered variables, and it
            // is exactly the variables an earlier atom bound.
            let mut by_prime = vars[atom].clone();
            by_prime.sort_by_key(|&v| in_prime[v]);
            let key: Vec<usize> = by_prime
                .iter()
                .copied()
                .filter(|v| bound.contains(v))
                .collect();
            assert_eq!(
                key.len(),
                ordered.key_lens[rank],
                "{context}: the key length of atom {atom}"
            );
            assert_eq!(
                by_prime[..key.len()],
                key[..],
                "{context}: the key of atom {atom} leads its columns"
            );
            let fresh = &by_prime[key.len()..];
            assert!(
                fresh
                    .windows(2)
                    .all(|pair| in_order[pair[0]] < in_order[pair[1]]),
                "{context}: the new variables of atom {atom} are in V order"
            );
            rebuilt.extend_from_slice(fresh);

            if fresh.is_empty() {
                // A pure filter: filters that follow one another are in body
                // order.
                if let Some(previous) = previous_filter {
                    assert!(previous < atom, "{context}: filters are in body order");
                }
                previous_filter = Some(atom);
            } else {
                previous_filter = None;
                // A driving join: it carries the first unbound variable of
                // V, no unjoined atom is complete (it would have been probed
                // already), and no unjoined atom that carries that variable
                // has more bound variables, or as many and an earlier place
                // in the body.
                let u = order
                    .iter()
                    .copied()
                    .find(|v| !bound.contains(v))
                    .expect("an unbound variable");
                assert!(
                    vars[atom].contains(&u),
                    "{context}: atom {atom} carries {u}"
                );
                let bound_in = |a: usize| vars[a].iter().filter(|v| bound.contains(v)).count();
                for &other in &ordered.atoms[rank + 1..] {
                    assert!(
                        !vars[other].iter().all(|v| bound.contains(v)),
                        "{context}: atom {other} was complete before atom {atom} joined"
                    );
                    if vars[other].contains(&u) {
                        let (mine, theirs) = (bound_in(atom), bound_in(other));
                        assert!(
                            theirs < mine || (theirs == mine && atom < other),
                            "{context}: atom {other} beats atom {atom} on variable {u}"
                        );
                    }
                }
            }
            bound.extend(vars[atom].iter().copied());
        }
        assert_eq!(
            &rebuilt, prime,
            "{context}: V′ is each atom's new variables, in join order"
        );
    }

    /// The properties on the 16 suite shapes under every variable order
    /// (the number of orders is the sum of `n!` over their variable counts:
    /// 1 + 6 + 24 + 6 + 6 + 1 + 6 + 2 + 120 + 6 + 6 + 24 + 1 + 2 + 2 + 6).
    #[test]
    fn the_properties_hold_on_every_suite_shape_under_every_order() {
        let mut checked = 0usize;
        for (name, text) in QUERIES {
            let accesses = accesses_of(text);
            let query = &accesses.query;
            for order in permutations(analyse(query).num_vars) {
                let plan = QueryPlan {
                    variable_ordering: order.clone(),
                };
                let ordered = probe_plan(query, &plan, &derived_order(query, &plan));
                check(&format!("{name} under {order:?}"), query, &order, &ordered);
                checked += 1;
            }
        }
        assert_eq!(checked, 219);
    }

    /// The derived order names every atom once, on the 16 suite shapes under
    /// every variable order.
    #[test]
    fn derived_order_is_a_permutation_on_every_suite_shape_under_every_order() {
        let mut checked = 0usize;
        for (name, text) in QUERIES {
            let accesses = accesses_of(text);
            let query = &accesses.query;
            for order in permutations(analyse(query).num_vars) {
                let plan = QueryPlan {
                    variable_ordering: order.clone(),
                };
                assert_eq!(
                    derived_order(query, &plan).validate(query),
                    Ok(()),
                    "{name} under {order:?}"
                );
                checked += 1;
            }
        }
        assert_eq!(checked, 219);
    }

    #[test]
    fn the_derived_join_order_ignores_statistics() {
        let accesses = accesses_of("Q(A, B, C) :- R(A, B), S(B, C), T(A, C).");
        let query = &accesses.query;
        let plan = plan_of(query, &["A", "B", "C"]);
        let mut skewed = CatalogStats::default();
        skewed.insert("@0", RelationStats::new(1_000_000, 2));
        skewed.insert("@1", RelationStats::new(1, 2));
        skewed.insert("@2", RelationStats::new(50, 2));
        for stats in [CatalogStats::default(), skewed] {
            assert_eq!(
                DerivedJoinOrder.join_order(query, &plan, &stats),
                derived_order(query, &plan)
            );
        }
        assert_eq!(
            DerivedJoinOrder.required_statistics(),
            StatisticsLevel::TupleCounts
        );
    }
}
