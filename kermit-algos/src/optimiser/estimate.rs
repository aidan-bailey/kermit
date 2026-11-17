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

/// The divisor of the System R join-size estimate: for each variable in
/// `met`, the product of the distinct counts of every column it occupies
/// except the smallest (containment of value sets), each clamped to at least
/// one. `distinct_of[v]` holds variable `v`'s column counts and is sorted in
/// place. `met` lists each variable once, and each has at least one count.
pub(super) fn containment_divisor(distinct_of: &mut [Vec<f64>], met: &[usize]) -> f64 {
    let mut denominator = 1.0;
    for &v in met {
        let counts = &mut distinct_of[v];
        counts.sort_by(f64::total_cmp);
        for &count in &counts[1..] {
            // Clamped, so an empty relation cannot divide by zero.
            denominator *= count.max(1.0);
        }
    }
    denominator
}

/// [`containment_divisor`]'s log: the sum of `ln` of the distinct counts the
/// divisor multiplies, so a long query's estimate can be formed in log space
/// without the product overflowing. For each variable in `met`, in that order,
/// the counts are sorted with `f64::total_cmp` and `ln` of every count but the
/// smallest is added, each clamped to at least 1 first: the result is finite
/// and at least 0, and an empty relation cannot make it `-inf`.
///
/// `met` lists each variable once, and each has at least one count.
pub(super) fn ln_containment_divisor(distinct_of: &mut [Vec<f64>], met: &[usize]) -> f64 {
    let mut ln_denominator = 0.0;
    for &v in met {
        let counts = &mut distinct_of[v];
        counts.sort_by(f64::total_cmp);
        for &count in &counts[1..] {
            ln_denominator += count.max(1.0).ln();
        }
    }
    ln_denominator
}

#[cfg(test)]
mod tests {
    use super::{containment_divisor, ln_containment_divisor};

    /// A variable in `met` contributes every column's distinct count except
    /// its smallest; a variable not in `met` contributes nothing.
    #[test]
    fn the_divisor_skips_each_variables_smallest_count() {
        let mut distinct_of = vec![vec![40.0, 10.0], vec![30.0], vec![5.0, 0.0]];
        // Variable 0: 40 (10 is its smallest). Variable 2: 5 (0 is its
        // smallest).
        assert_eq!(containment_divisor(&mut distinct_of, &[0, 2]), 40.0 * 5.0);
    }

    /// An empty column's count of 0 is clamped to 1, not divided by.
    #[test]
    fn an_empty_columns_count_is_clamped_to_one() {
        let mut distinct_of = vec![vec![0.0, 0.0]];
        assert_eq!(containment_divisor(&mut distinct_of, &[0]), 1.0);
    }

    /// The log form is the log of the product form: on the data of
    /// `the_divisor_skips_each_variables_smallest_count`, `ln 200`.
    #[test]
    fn the_log_divisor_is_the_log_of_the_divisor() {
        let data = || vec![vec![40.0, 10.0], vec![30.0], vec![5.0, 0.0]];
        let ln = ln_containment_divisor(&mut data(), &[0, 2]);
        let product = containment_divisor(&mut data(), &[0, 2]);
        assert!(
            (ln - product.ln()).abs() < 1e-12,
            "{ln} against ln {product}"
        );
    }

    /// An empty column's count is 0, and `ln 0` is `-inf`: each count is
    /// clamped to 1 first, so the divisor is finite and at least 0 (`ln 1`).
    #[test]
    fn the_log_divisor_clamps_each_count_to_one() {
        let mut distinct_of = vec![vec![0.0, 0.0]];
        assert_eq!(ln_containment_divisor(&mut distinct_of, &[0]), 0.0);
    }
}
