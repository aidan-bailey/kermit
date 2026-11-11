//! What the graph benchmarks share: the `edge` relation, the four queries over
//! it and the oracle that counts their answers.
//!
//! SNAP's benchmarks (#96) are the first user, and R-MAT's are the second:
//! both write one symmetric, self-loop-free, duplicate-free `edge(src, dst)`
//! relation and carry the same four queries, so the query texts and the
//! count oracle live here once. [`expected_counts`] reads only the edge batch
//! and shares no code with the joins.

mod counts;

pub use counts::expected_counts;
use {kermit_bench::SnapQuery, kermit_ds::RelationHeader};

/// The one relation every graph benchmark (SNAP, R-MAT) has.
pub const EDGE: &str = "edge";

/// `edge(src, dst)`.
pub fn edge_header() -> RelationHeader {
    RelationHeader::new(EDGE, vec!["src".to_string(), "dst".to_string()])
}

/// The Datalog rule for `query` (the spec's § Workload, verbatim).
///
/// `cycle4` closes with `edge(A, D)`, not `edge(D, A)`. Both run, and on a
/// symmetric relation the two hold the same tuples, but when the plan puts
/// `A` before `D`, `edge(D, A)` needs a second, reordered index of `edge`.
pub fn rule(query: SnapQuery) -> &'static str {
    match query {
        | SnapQuery::Triangle => "T(A, B, C) :- edge(A, B), edge(B, C), edge(A, C).",
        | SnapQuery::Path3 => "P(A, B, C, D) :- edge(A, B), edge(B, C), edge(C, D).",
        | SnapQuery::Cycle4 => "C(A, B, C, D) :- edge(A, B), edge(B, C), edge(C, D), edge(A, D).",
        | SnapQuery::Clique4 => {
            "K(A, B, C, D) :- edge(A, B), edge(A, C), edge(A, D), edge(B, C), edge(B, D), edge(C, \
             D)."
        },
    }
}

/// What a query's `expected` counts, for `benchmark.yml`.
pub(crate) fn query_description(query: SnapQuery) -> &'static str {
    match query {
        | SnapQuery::Triangle => "6 × triangles",
        | SnapQuery::Path3 => "3-step walks (vertices may repeat)",
        | SnapQuery::Cycle4 => "closed 4-step walks, tr(A⁴): not 8 × 4-cycles",
        | SnapQuery::Clique4 => "24 × 4-cliques",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_descriptions_say_what_each_expected_counts() {
        let got: Vec<(&str, &str)> = SnapQuery::ALL
            .iter()
            .map(|&query| (query.name(), query_description(query)))
            .collect();
        assert_eq!(got, [
            ("triangle", "6 × triangles"),
            ("path3", "3-step walks (vertices may repeat)"),
            ("cycle4", "closed 4-step walks, tr(A⁴): not 8 × 4-cycles"),
            ("clique4", "24 × 4-cliques"),
        ]);
    }
}
