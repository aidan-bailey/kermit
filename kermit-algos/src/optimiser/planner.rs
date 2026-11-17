//! The planner: the optimisers a query is planned with.

use {
    super::{
        CatalogStats, JoinOrder, JoinOrderOptimiser, QueryOptimiser, QueryPlan, StatisticsLevel,
    },
    kermit_parser::JoinQuery,
    std::fmt,
};

/// What plans a join: a [`QueryOptimiser`] for the variable order and a
/// [`JoinOrderOptimiser`] for the binary hash join's atom order.
///
/// The join entry points (`kermit::db`), the CLI's families and the test
/// harness all pass one of these where they used to pass a bare
/// `&dyn QueryOptimiser`. `kermit::db::prepare` plans a query once, before
/// anything is timed, and asks the join-order optimiser only under
/// `TrieLevels::ProbeKeys`. No column order constrains the plan, since an
/// index is built with its columns in plan order.
pub struct Planner {
    optimiser: Box<dyn QueryOptimiser>,
    join_order: Box<dyn JoinOrderOptimiser>,
}

impl Planner {
    /// A planner running `optimiser`, paired with the join-order optimiser
    /// it names ([`QueryOptimiser::default_join_ordering`]).
    pub fn new(optimiser: Box<dyn QueryOptimiser>) -> Self {
        let join_order = optimiser.default_join_ordering().instantiate();
        Self {
            optimiser,
            join_order,
        }
    }

    /// A planner running `optimiser` and `join_order`, as given.
    pub fn with_join_order(
        optimiser: Box<dyn QueryOptimiser>, join_order: Box<dyn JoinOrderOptimiser>,
    ) -> Self {
        Self {
            optimiser,
            join_order,
        }
    }

    /// The statistics the planner reads: the larger of its optimiser's
    /// ([`QueryOptimiser::required_statistics`]) and its join-order
    /// optimiser's ([`JoinOrderOptimiser::required_statistics`]).
    pub fn required_statistics(&self) -> StatisticsLevel {
        self.optimiser
            .required_statistics()
            .max(self.join_order.required_statistics())
    }

    /// Plans `query` from `stats` ([`QueryOptimiser::plan`]).
    pub fn plan(&self, query: &JoinQuery, stats: &CatalogStats) -> QueryPlan {
        self.optimiser.plan(query, stats)
    }

    /// Orders `query`'s atoms for the binary hash join under the variable
    /// order `plan` ([`JoinOrderOptimiser::join_order`]).
    pub fn join_order(
        &self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats,
    ) -> JoinOrder {
        self.join_order.join_order(query, plan, stats)
    }
}

impl fmt::Debug for Planner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Planner")
            .field("required_statistics", &self.required_statistics())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::optimiser::{
            CardinalityOptimiser, CostBasedJoinOrder, CostBasedOptimiser, DerivedJoinOrder,
            LexicographicOptimiser, RelationStats,
        },
    };

    /// The pairing scenario's query: atoms `tiny(C)`, `mid(B, C)`, `big(A, B)`.
    fn pairing_query() -> JoinQuery {
        "Q(A, B, C) :- tiny(C), mid(B, C), big(A, B)."
            .parse()
            .unwrap()
    }

    fn pairing_stats(query: &JoinQuery) -> CatalogStats {
        CatalogStats::for_query(query, |name| match name {
            | "tiny" => Some(RelationStats::new(1, 1).with_column_distinct(vec![1])),
            | "mid" => Some(RelationStats::new(8, 2).with_column_distinct(vec![8, 4])),
            | "big" => Some(RelationStats::new(40, 2).with_column_distinct(vec![5, 8])),
            | _ => None,
        })
    }

    fn pairing_plan() -> QueryPlan {
        QueryPlan {
            variable_ordering: vec![1, 2, 0],
        }
    }

    /// Plans like `lexicographic` but declares that it reads per-column
    /// distinct counts.
    struct NeedsColumns;

    impl QueryOptimiser for NeedsColumns {
        fn plan(&self, query: &JoinQuery, stats: &CatalogStats) -> QueryPlan {
            LexicographicOptimiser.plan(query, stats)
        }

        fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::ColumnDistinct }
    }

    #[test]
    fn the_planner_forwards_its_optimisers_required_statistics() {
        let planner = Planner::new(Box::new(NeedsColumns));
        assert_eq!(
            planner.required_statistics(),
            StatisticsLevel::ColumnDistinct
        );
    }

    #[test]
    fn the_planner_plans_with_its_optimiser() {
        let q: JoinQuery = "Q(A, B, C) :- R(A, B), S(A, C).".parse().unwrap();
        let stats = CatalogStats::for_query(&q, |name| {
            let tuples = if name == "R" {
                1000
            } else {
                3
            };
            Some(RelationStats::new(tuples, 2))
        });
        let planner = Planner::new(Box::new(CardinalityOptimiser));
        assert_eq!(
            planner.plan(&q, &stats),
            CardinalityOptimiser.plan(&q, &stats)
        );
        assert_eq!(planner.plan(&q, &stats).variable_ordering, vec![0, 2, 1]);
    }

    #[test]
    fn the_planner_pairs_each_optimiser_with_its_join_ordering() {
        let query = pairing_query();
        let stats = pairing_stats(&query);
        let plan = pairing_plan();
        let searched = CostBasedJoinOrder::default().join_order(&query, &plan, &stats);
        let derived = DerivedJoinOrder.join_order(&query, &plan, &stats);
        assert_ne!(searched, derived);

        let cost_based = Planner::new(Box::new(CostBasedOptimiser::default()));
        assert_eq!(
            cost_based.required_statistics(),
            StatisticsLevel::ColumnDistinct
        );
        let order = cost_based.join_order(&query, &plan, &stats);
        assert_eq!(order, searched);
        assert_eq!(order.atoms(), [0, 1, 2]);

        let lexicographic = Planner::new(Box::new(LexicographicOptimiser));
        assert_eq!(
            lexicographic.required_statistics(),
            StatisticsLevel::TupleCounts
        );
        let order = lexicographic.join_order(&query, &plan, &stats);
        assert_eq!(order, derived);
        assert_eq!(order.atoms(), [1, 0, 2]);

        let cardinality = Planner::new(Box::new(CardinalityOptimiser));
        assert_eq!(
            cardinality.required_statistics(),
            StatisticsLevel::TupleCounts
        );
        let order = cardinality.join_order(&query, &plan, &stats);
        assert_eq!(order, derived);
        assert_eq!(order.atoms(), [1, 0, 2]);
    }

    #[test]
    fn with_join_order_overrides_the_default() {
        let query = pairing_query();
        let stats = pairing_stats(&query);
        let plan = pairing_plan();

        let cost_based_derived = Planner::with_join_order(
            Box::new(CostBasedOptimiser::default()),
            Box::new(DerivedJoinOrder),
        );
        assert_eq!(
            cost_based_derived.join_order(&query, &plan, &stats).atoms(),
            [1, 0, 2]
        );
        assert_eq!(
            cost_based_derived.plan(&query, &stats),
            CostBasedOptimiser::default().plan(&query, &stats)
        );
        assert_eq!(
            cost_based_derived.plan(&query, &stats).variable_ordering,
            vec![2, 1, 0]
        );

        let lexicographic_searched = Planner::with_join_order(
            Box::new(LexicographicOptimiser),
            Box::new(CostBasedJoinOrder::default()),
        );
        assert_eq!(
            lexicographic_searched
                .join_order(&query, &plan, &stats)
                .atoms(),
            [0, 1, 2]
        );
        assert_eq!(
            lexicographic_searched.plan(&query, &stats),
            LexicographicOptimiser.plan(&query, &stats)
        );
        assert_eq!(
            lexicographic_searched
                .plan(&query, &stats)
                .variable_ordering,
            vec![1, 2, 0]
        );
    }

    #[test]
    fn the_planner_requires_the_larger_statistics_level() {
        let planner = |optimiser: Box<dyn QueryOptimiser>,
                       join_order: Box<dyn JoinOrderOptimiser>| {
            Planner::with_join_order(optimiser, join_order).required_statistics()
        };
        assert_eq!(
            planner(Box::new(NeedsColumns), Box::new(DerivedJoinOrder)),
            StatisticsLevel::ColumnDistinct
        );
        assert_eq!(
            planner(
                Box::new(LexicographicOptimiser),
                Box::new(CostBasedJoinOrder::default())
            ),
            StatisticsLevel::ColumnDistinct
        );
        assert_eq!(
            planner(Box::new(LexicographicOptimiser), Box::new(DerivedJoinOrder)),
            StatisticsLevel::TupleCounts
        );
    }

    #[test]
    fn debug_names_the_statistics() {
        let shown = format!("{:?}", Planner::new(Box::new(NeedsColumns)));
        assert!(shown.contains("ColumnDistinct"), "{shown}");
        assert!(!shown.contains("column_orders"), "{shown}");
    }
}
