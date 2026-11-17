//! The join-order seam: how a binary join orders a query's atoms.
//!
//! A [`JoinOrderOptimiser`] chooses the left-deep order in which a binary
//! join joins the atoms of an access query, given the variable order a
//! [`QueryOptimiser`](super::QueryOptimiser) chose and the catalog
//! statistics. The order is a [`JoinOrder`]; [`JoinOrder::validate`] checks
//! that it names every atom exactly once.

mod cost_based;
mod derived;

pub(crate) use derived::derived_order;
use {
    super::{CatalogStats, QueryPlan, StatisticsLevel},
    kermit_parser::JoinQuery,
    std::fmt,
};
pub use {cost_based::CostBasedJoinOrder, derived::DerivedJoinOrder};

/// A join-order optimiser chooses the left-deep order in which a binary
/// join joins a query's atoms.
///
/// `query` is the access query, as [`QueryOptimiser::plan`] receives it
/// (its atoms `@0`, `@1`, …, one per access), and `plan` is its variable
/// order. Object safe: the planner holds `Box<dyn JoinOrderOptimiser>`.
///
/// [`QueryOptimiser::plan`]: super::QueryOptimiser::plan
pub trait JoinOrderOptimiser {
    /// The join order of `query` under the variable order `plan`, given
    /// per-relation `stats`.
    fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder;

    /// The statistics [`join_order`](Self::join_order) reads; the default,
    /// tuple counts, costs nothing.
    fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::TupleCounts }
}

/// The body atoms of a query (indices into `query.body`) in the order a
/// left-deep binary join joins them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinOrder {
    atoms: Vec<usize>,
}

impl JoinOrder {
    /// A join order of `atoms`, indices into `query.body`, in join order.
    pub fn new(atoms: Vec<usize>) -> JoinOrder {
        JoinOrder {
            atoms,
        }
    }

    /// The atoms, in join order.
    pub fn atoms(&self) -> &[usize] { &self.atoms }

    /// Checks that this order is a permutation of `0..query.body.len()`.
    ///
    /// # Errors
    ///
    /// Reports the first violation: the length, then the first atom out of
    /// range, then the first atom that occurred earlier.
    pub fn validate(&self, query: &JoinQuery) -> Result<(), JoinOrderError> {
        let body = query.body.len();
        if self.atoms.len() != body {
            return Err(JoinOrderError::Length {
                atoms: self.atoms.len(),
                body,
            });
        }
        if let Some(&atom) = self.atoms.iter().find(|&&atom| atom >= body) {
            return Err(JoinOrderError::OutOfRange {
                atom,
                body,
            });
        }
        let mut seen = vec![false; body];
        for &atom in &self.atoms {
            if std::mem::replace(&mut seen[atom], true) {
                return Err(JoinOrderError::Repeated {
                    atom,
                });
            }
        }
        Ok(())
    }
}

/// Why a [`JoinOrder`] is not an order of a query's atoms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinOrderError {
    /// The order lists a different number of atoms than the body has.
    Length {
        /// How many atoms the order lists.
        atoms: usize,
        /// How many atoms the body has.
        body: usize,
    },
    /// The order names an atom the body does not have.
    OutOfRange {
        /// The first atom that is not below `body`.
        atom: usize,
        /// How many atoms the body has.
        body: usize,
    },
    /// The order lists an atom twice.
    Repeated {
        /// The atom that occurs again.
        atom: usize,
    },
}

impl fmt::Display for JoinOrderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            | JoinOrderError::Length {
                atoms,
                body,
            } => write!(f, "the join order lists {atoms} atoms for a body of {body}"),
            | JoinOrderError::OutOfRange {
                atom,
                body,
            } => write!(
                f,
                "the join order names atom {atom}, but the body has {body}"
            ),
            | JoinOrderError::Repeated {
                atom,
            } => write!(f, "the join order lists atom {atom} twice"),
        }
    }
}

impl std::error::Error for JoinOrderError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> JoinQuery {
        "Q(X, Y, Z) :- R(X, Y), S(Y, Z), T(X, Z)."
            .parse()
            .expect("parse")
    }

    #[test]
    fn a_permutation_validates() {
        let query = triangle();
        assert_eq!(JoinOrder::new(vec![0, 1, 2]).validate(&query), Ok(()));
        assert_eq!(JoinOrder::new(vec![2, 0, 1]).validate(&query), Ok(()));
    }

    #[test]
    fn a_short_or_long_order_is_refused_by_length() {
        let query = triangle();
        let short = JoinOrder::new(vec![0, 1]).validate(&query);
        assert_eq!(
            short,
            Err(JoinOrderError::Length {
                atoms: 2,
                body: 3
            })
        );
        assert_eq!(
            short.unwrap_err().to_string(),
            "the join order lists 2 atoms for a body of 3"
        );
        assert_eq!(
            JoinOrder::new(vec![0, 1, 2, 0]).validate(&query),
            Err(JoinOrderError::Length {
                atoms: 4,
                body: 3
            })
        );
    }

    #[test]
    fn an_out_of_range_atom_is_refused() {
        let query = triangle();
        let error = JoinOrder::new(vec![0, 1, 3]).validate(&query);
        assert_eq!(
            error,
            Err(JoinOrderError::OutOfRange {
                atom: 3,
                body: 3
            })
        );
        assert_eq!(
            error.unwrap_err().to_string(),
            "the join order names atom 3, but the body has 3"
        );
        assert_eq!(
            JoinOrder::new(vec![0, 0, 5]).validate(&query),
            Err(JoinOrderError::OutOfRange {
                atom: 5,
                body: 3
            })
        );
    }

    #[test]
    fn a_repeated_atom_is_refused() {
        let query = triangle();
        let error = JoinOrder::new(vec![0, 1, 1]).validate(&query);
        assert_eq!(
            error,
            Err(JoinOrderError::Repeated {
                atom: 1
            })
        );
        assert_eq!(
            error.unwrap_err().to_string(),
            "the join order lists atom 1 twice"
        );
        assert_eq!(
            JoinOrder::new(vec![2, 2, 0]).validate(&query),
            Err(JoinOrderError::Repeated {
                atom: 2
            })
        );
    }

    #[test]
    fn the_error_is_a_std_error() {
        fn is_error(_: &dyn std::error::Error) {}
        is_error(&JoinOrderError::Repeated {
            atom: 0,
        });
    }

    #[test]
    fn required_statistics_defaults_to_tuple_counts() {
        struct Identity;
        impl JoinOrderOptimiser for Identity {
            fn join_order(&self, query: &JoinQuery, _: &QueryPlan, _: &CatalogStats) -> JoinOrder {
                JoinOrder::new((0..query.body.len()).collect())
            }
        }
        let optimiser: &dyn JoinOrderOptimiser = &Identity;
        assert_eq!(
            optimiser.required_statistics(),
            StatisticsLevel::TupleCounts
        );
    }
}
