//! Test-only optimisers that force the variable order and the join order, so
//! a test can run one query under every order its variables, or its atoms,
//! admit.

use kermit_algos::{
    canonical_names, CatalogStats, JoinOrder, JoinOrderOptimiser, JoinQuery, QueryOptimiser,
    QueryPlan,
};

/// Plans the order it holds: the listed variables first, in that order,
/// then any variable it does not list in canonical order. A test lists every
/// variable, the `K<n>` of each rewritten `_` included (see
/// [`rewrite_placeholders`](kermit_algos::rewrite_placeholders)), so a `_`
/// column is read before a join column in some order. It reads no statistics,
/// so it needs only the default
/// [`StatisticsLevel`](kermit_algos::StatisticsLevel).
///
/// `plan` is handed the query the optimiser plans, which `prepare` builds
/// from the accesses, and finds each name through [`canonical_names`] of
/// that query. It panics on a name the query lacks, or lists twice: a
/// test that forces an order must name real variables.
#[derive(Clone, Debug)]
pub struct FixedOrder(pub Vec<String>);

impl QueryOptimiser for FixedOrder {
    fn plan(&self, query: &JoinQuery, _stats: &CatalogStats) -> QueryPlan {
        let names = canonical_names(query);
        let mut ordering: Vec<usize> = Vec::with_capacity(names.len());
        for wanted in &self.0 {
            let index = names
                .iter()
                .position(|name| name == wanted)
                .unwrap_or_else(|| panic!("FixedOrder: variable {wanted} is not in the query"));
            assert!(
                !ordering.contains(&index),
                "FixedOrder: variable {wanted} is listed twice"
            );
            ordering.push(index);
        }
        let unlisted: Vec<usize> = (0..names.len())
            .filter(|index| !ordering.contains(index))
            .collect();
        ordering.extend(unlisted);
        QueryPlan {
            variable_ordering: ordering,
        }
    }
}

/// Joins the atoms in the order it holds, whatever the query and the plan:
/// the binary hash join's driver is `self.0[0]`, then each next atom. It
/// reads no statistics, so it needs only the default
/// [`StatisticsLevel`](kermit_algos::StatisticsLevel). It does not validate:
/// `plan_indexes_with_join_order` does, so a test that passes anything but a
/// permutation of the access query's atoms panics there.
#[derive(Clone, Debug)]
pub struct FixedJoinOrder(pub Vec<usize>);

impl JoinOrderOptimiser for FixedJoinOrder {
    fn join_order(
        &self, _query: &JoinQuery, _plan: &QueryPlan, _stats: &CatalogStats,
    ) -> JoinOrder {
        JoinOrder::new(self.0.clone())
    }
}

/// Every permutation of `variables`, each exactly once (`n!` of them; the
/// empty slice has one, the empty order).
pub fn every_order(variables: &[String]) -> Vec<Vec<String>> {
    if variables.is_empty() {
        return vec![Vec::new()];
    }
    let mut orders = Vec::new();
    for (i, first) in variables.iter().enumerate() {
        let mut rest = variables.to_vec();
        rest.remove(i);
        for tail in every_order(&rest) {
            let mut order = vec![first.clone()];
            order.extend(tail);
            orders.push(order);
        }
    }
    orders
}
