//! The probe keys of a left-deep join order.
//!
//! A join order ([`JoinOrder`]) is turned into each atom's key, its variables
//! bound before it joins, and the reordered plan `V′`:
//!
//! ```text
//! V′ ← for each atom in order, its variables not bound before it joined,
//!      each group in V order
//! ```
//!
//! In `V′` every key variable precedes the atom's new variables, so an index
//! whose columns follow `V′` has its key first. The first atom's key is
//! empty, and so is the key of an atom joined across a cross product: both
//! are an empty key, which selects every row.
//!
//! The order itself comes from a [`JoinOrderOptimiser`]
//! ([`DerivedJoinOrder`] is the rule the binary hash join has always read
//! off the variable order). [`probe_plan`] reads only the atoms' variables
//! and the plan, never data, and belongs to no iterator family: index
//! planning applies it under `TrieLevels::ProbeKeys`
//! ([`crate::plan_indexes_with_join_order`]).
//!
//! [`JoinOrderOptimiser`]: crate::JoinOrderOptimiser
//! [`DerivedJoinOrder`]: crate::DerivedJoinOrder

use {
    crate::{
        analysis::{analyse, QueryAnalysis},
        optimiser::{JoinOrder, QueryPlan},
    },
    kermit_parser::JoinQuery,
};

/// The probe keys of a left-deep join order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProbePlan {
    /// Indices into `query.body`, in join order.
    pub(crate) atoms: Vec<usize>,
    /// `key_lens[i]`: how many variables `atoms[i]` shares with `atoms[..i]`.
    pub(crate) key_lens: Vec<usize>,
    /// V′: the plan, over `query`'s canonical numbering, with every atom's
    /// key variables before its new ones.
    pub(crate) plan: QueryPlan,
}

/// The probe keys of `query` joined in `order` under the variable order
/// `plan`, by the rule in the module documentation.
///
/// `order` is not validated: callers validate it
/// ([`crate::plan_indexes_with_join_order`]) or build a permutation by
/// construction.
///
/// # Panics
///
/// Panics if `plan` is not a plan of `query`: a variable of the plan that no
/// atom carries, or one it does not name.
pub(crate) fn probe_plan(query: &JoinQuery, plan: &QueryPlan, order: &JoinOrder) -> ProbePlan {
    let analysis = analyse(query);
    let mut joiner = Joiner::new(&plan.variable_ordering, &analysis);
    for &atom in order.atoms() {
        joiner.join(atom);
    }
    joiner.finish()
}

/// The joins made so far: the atoms in join order with their key lengths,
/// and the variables they bound, in the order they bound them (`V′`).
pub(crate) struct Joiner<'a> {
    /// The plan `V`, in descent order.
    plan: &'a [usize],
    /// The canonical variables of each atom.
    atom_vars: &'a [Vec<usize>],
    /// `bound[v]`: whether a joined atom carries variable `v`.
    bound: Vec<bool>,
    /// `joined[a]`: whether atom `a` is in `atoms`.
    joined: Vec<bool>,
    atoms: Vec<usize>,
    key_lens: Vec<usize>,
    ordering: Vec<usize>,
}

impl<'a> Joiner<'a> {
    /// A joiner with no atom joined, over the plan `V` and `analysis`.
    pub(crate) fn new(plan: &'a [usize], analysis: &'a QueryAnalysis) -> Joiner<'a> {
        let atom_vars = &analysis.predicate_variables;
        let atom_count = atom_vars.len();
        Joiner {
            plan,
            atom_vars,
            bound: vec![false; analysis.num_vars],
            joined: vec![false; atom_count],
            atoms: Vec::with_capacity(atom_count),
            key_lens: Vec::with_capacity(atom_count),
            ordering: Vec::with_capacity(analysis.num_vars),
        }
    }

    /// How many variables of `atom` are bound.
    pub(crate) fn bound_in(&self, atom: usize) -> usize {
        self.atom_vars[atom]
            .iter()
            .filter(|&&v| self.bound[v])
            .count()
    }

    /// Whether a joined atom carries `variable`.
    pub(crate) fn is_bound(&self, variable: usize) -> bool { self.bound[variable] }

    /// Whether `atom` has been joined.
    pub(crate) fn is_joined(&self, atom: usize) -> bool { self.joined[atom] }

    /// How many atoms have been joined.
    pub(crate) fn joined_count(&self) -> usize { self.atoms.len() }

    /// The atoms joined so far, in join order.
    pub(crate) fn atoms(&self) -> &[usize] { &self.atoms }

    /// Joins `atom`: its key is the variables already bound, and it binds
    /// the rest, in the order of `V`.
    pub(crate) fn join(&mut self, atom: usize) {
        let vars = &self.atom_vars[atom];
        let key_len = self.bound_in(atom);
        self.key_lens.push(key_len);
        for &v in self.plan {
            if vars.contains(&v) && !self.bound[v] {
                self.bound[v] = true;
                self.ordering.push(v);
            }
        }
        self.atoms.push(atom);
        self.joined[atom] = true;
    }

    /// The probe plan of the joins made.
    ///
    /// # Panics
    ///
    /// Panics if the plan names a variable that no joined atom carries.
    pub(crate) fn finish(self) -> ProbePlan {
        assert_eq!(
            self.ordering.len(),
            self.plan.len(),
            "probe_plan: the plan names a variable that no atom carries"
        );
        ProbePlan {
            atoms: self.atoms,
            key_lens: self.key_lens,
            plan: QueryPlan {
                variable_ordering: self.ordering,
            },
        }
    }
}

/// The 16 standard join patterns' queries and the variable orders to run
/// them under, shared by the tests of `probe_plan`, of `derived` and of
/// `index_plan`.
#[cfg(test)]
pub(crate) mod suite {
    use {
        crate::{extract_accesses, rewrite_placeholders, AccessQuery},
        kermit_parser::JoinQuery,
    };

    /// `(name, query)` of the 16 standard patterns, as in
    /// `kermit/tests/all_orders.rs`.
    pub(crate) const QUERIES: [(&str, &str); 16] = [
        ("unary", "Q(V0) :- r0(V0)."),
        (
            "triangle",
            "Q(V0, V1, V2) :- r0(V0, V1), r1(V1, V2), r2(V0, V2).",
        ),
        (
            "chain",
            "Q(V0, V1, V2, V3) :- r0(V0, V1), r1(V1, V2), r2(V2, V3).",
        ),
        ("star", "Q(V0, V1, V2) :- r0(V0, V1), r1(V0, V2)."),
        ("selfjoin", "Q(V0, V1, V2) :- r0(V0, V1), r0(V1, V2)."),
        ("existential", "Q(V0) :- r0(V0), r1(V0)."),
        ("empty-result", "Q(V0, V1, V2) :- r0(V0, V1), r1(V1, V2)."),
        ("single-relation", "Q(V0, V1) :- r0(V0, V1)."),
        (
            "four-way-chain",
            "Q(V0, V1, V2, V3, V4) :- r0(V0, V1), r1(V1, V2), r2(V2, V3), r3(V3, V4).",
        ),
        ("wide-fanout", "Q(V0, V1, V2) :- r0(V0, V1), r1(V0, V2)."),
        ("dead-end", "Q(V0, V1, V2) :- r0(V0, V1), r1(V1, V2)."),
        (
            "deep-dead-end",
            "Q(V0, V1, V2, V3) :- r0(V0, V1), r1(V1, V2), r2(V2, V3).",
        ),
        ("diagonal", "Q(V0) :- r0(V0, V0)."),
        (
            "repeated-nonadjacent",
            "Q(V0, V1) :- r0(V0, V1, V0), r1(V1).",
        ),
        ("trailing-placeholder", "Q(V0) :- r0(V0, _), r1(V0)."),
        ("middle-placeholder", "Q(V0, V2) :- r0(V0, _, V2), r1(V2)."),
    ];

    /// `text` as the access query `kermit::db::prepare` plans over: the
    /// placeholders rewritten, then the accesses extracted.
    pub(crate) fn accesses_of(text: &str) -> AccessQuery {
        let query: JoinQuery = text.parse().expect("parse");
        extract_accesses(&rewrite_placeholders(query)).expect("extract")
    }

    /// Every permutation of `0..n`: the variable orders a plan can take.
    pub(crate) fn permutations(n: usize) -> Vec<Vec<usize>> {
        fn extend(prefix: &mut Vec<usize>, left: &[usize], out: &mut Vec<Vec<usize>>) {
            if left.is_empty() {
                out.push(prefix.clone());
                return;
            }
            for (at, &variable) in left.iter().enumerate() {
                let mut rest = left.to_vec();
                rest.remove(at);
                prefix.push(variable);
                extend(prefix, &rest, out);
                prefix.pop();
            }
        }
        let mut out = Vec::new();
        extend(&mut Vec::new(), &(0..n).collect::<Vec<_>>(), &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use {
        super::{suite::accesses_of, *},
        crate::canonical_names,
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

    /// The probe plan of `text` under the variable order `order`, joined in
    /// `atoms`.
    fn replayed(text: &str, order: &[&str], atoms: &[usize]) -> ProbePlan {
        let accesses = accesses_of(text);
        let plan = plan_of(&accesses.query, order);
        probe_plan(&accesses.query, &plan, &JoinOrder::new(atoms.to_vec()))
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

    /// `T` binds `A` then `C`, `R` has `A` bound and binds `B`, `S` has both
    /// bound.
    #[test]
    fn an_explicit_order_is_replayed_with_growing_keys() {
        let got = replayed(
            "Q(A, B, C) :- R(A, B), S(B, C), T(A, C).",
            &["A", "B", "C"],
            &[2, 0, 1],
        );
        assert_eq!(got, expected(&[2, 0, 1], &[0, 1, 2], &[0, 2, 1]));
    }

    #[test]
    fn a_cross_product_order_has_empty_keys() {
        let got = replayed(
            "Q(A, B, C, D) :- R(A, B), S(C, D).",
            &["A", "B", "C", "D"],
            &[1, 0],
        );
        assert_eq!(got, expected(&[1, 0], &[0, 0], &[2, 3, 0, 1]));
    }

    #[test]
    fn a_shared_variable_moves_ahead_in_the_reordered_plan() {
        let got = replayed("Q(X, Y, Z) :- P(X, Z), S(Y, Z).", &["X", "Y", "Z"], &[1, 0]);
        assert_eq!(got, expected(&[1, 0], &[0, 1], &[1, 2, 0]));
    }

    #[test]
    fn an_empty_body_gives_the_empty_probe_plan() {
        let mut query: JoinQuery = "Q(c9) :- r0(c1, c2), s(c3).".parse().expect("parse");
        query.head.terms.clear();
        let accesses =
            crate::extract_accesses(&crate::rewrite_placeholders(query)).expect("extract");
        assert!(accesses.accesses.is_empty());
        let plan = QueryPlan {
            variable_ordering: vec![],
        };
        assert_eq!(
            probe_plan(&accesses.query, &plan, &JoinOrder::new(vec![])),
            expected(&[], &[], &[])
        );
    }

    #[test]
    #[should_panic(expected = "the plan names a variable that no atom carries")]
    fn a_plan_variable_no_atom_carries_panics() {
        let accesses = accesses_of("Q(A, B) :- R(A, B).");
        let plan = QueryPlan {
            variable_ordering: vec![0, 1, 2],
        };
        probe_plan(&accesses.query, &plan, &JoinOrder::new(vec![0]));
    }
}
