//! The System R estimate's inputs, shared by the variable search
//! ([`CostBasedOptimiser`](crate::CostBasedOptimiser)) and the join-order
//! search: one body atom's statistics, and the containment divisor of a
//! join's size.

use crate::optimiser::CatalogStats;

/// One body atom's statistics, as the estimate reads them.
pub(super) struct AtomStats {
    pub(super) tuples: f64,
    /// Distinct values per column.
    pub(super) distinct: Vec<f64>,
}

impl AtomStats {
    /// The statistics of relation `name`, with `arity` columns. Missing
    /// statistics mean "assume large", as for
    /// [`CardinalityOptimiser`](crate::CardinalityOptimiser); a
    /// missing distinct count assumes the column is a key.
    pub(super) fn of(name: &str, arity: usize, stats: &CatalogStats) -> Self {
        let tuples = stats.tuples(name).unwrap_or(usize::MAX) as f64;
        let distinct = (0..arity)
            .map(|column| stats.distinct(name, column).map_or(tuples, |d| d as f64))
            .collect();
        Self {
            tuples,
            distinct,
        }
    }

    /// The size of the atom's projection onto `columns` (ascending,
    /// non-empty): its tuples when they are all its columns, one column's
    /// distinct count on its own, and otherwise the product of the
    /// columns' distinct counts capped at the tuples, since no statistic
    /// covers a multi-column projection (independent columns assumed). The
    /// bound columns are any subset of the atom's columns.
    pub(super) fn projection_size(&self, columns: &[usize]) -> f64 {
        if columns.len() == self.distinct.len() {
            self.tuples
        } else if let [column] = columns {
            self.distinct[*column]
        } else {
            columns
                .iter()
                .map(|&column| self.distinct[column])
                .product::<f64>()
                .min(self.tuples)
        }
    }
}
