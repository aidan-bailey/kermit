//! R-MAT graphs: Chakrabarti, Zhan & Faloutsos, "R-MAT: A Recursive Model for
//! Graph Mining" (SDM 2004), in its classic form (no per-level noise).
//!
//! Each edge descends `scale` levels of the 2ˢᶜᵃˡᵉ × 2ˢᶜᵃˡᵉ adjacency matrix,
//! choosing one quadrant per level with probabilities `a`, `b`, `c` and
//! `d = 1 - a - b - c`; the draw is integer-only (see `draw`). This module
//! keeps exactly m = `edge_factor` × 2ˢᶜᵃˡᵉ distinct undirected edges by
//! redrawing, and permutes the vertex ids.
//!
//! - [`RmatPlan`]: the validated numbers of a spec.
//! - `draw`: the streams, the one-edge draw, the redraw rounds and the
//!   permutation.

mod draw;
mod plan;

pub use plan::RmatPlan;
use {
    crate::{
        generator::{Generated, Generator},
        graph::{edge_header, expected_counts, query_description, rule},
        sink::RelationSink,
    },
    kermit_bench::{Probability, QueryDefinition, RmatOrder, SnapQuery},
    kermit_ds::Tuples,
    kermit_rdf::generator::Target,
    serde::{Deserialize, Serialize},
};

/// R-MAT's own `meta.json` fields, flattened beside the common ones: the
/// spec's numbers, then what the draw did and what the written graph holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RmatExtras {
    /// The graph has 2^`scale` vertex ids.
    pub scale: u32,
    /// m = `edge_factor` × 2^`scale` distinct undirected edges.
    pub edge_factor: u32,
    /// The top-left quadrant's probability.
    pub a: Probability,
    /// The top-right quadrant's probability.
    pub b: Probability,
    /// The bottom-left quadrant's probability.
    pub c: Probability,
    /// The bottom-right quadrant's probability, 1 − a − b − c.
    pub d: Probability,
    /// The seed every stream was drawn from.
    pub seed: u32,
    /// The row order of `edge`.
    pub order: RmatOrder,
    /// Edges drawn in all, self-loops and repeats included.
    pub draws: u64,
    /// Draws with both ends equal, dropped.
    pub self_loops: u64,
    /// Draws of an edge already kept, in either direction, dropped.
    pub duplicates: u64,
    /// Redraw rounds the draw took to keep m edges.
    pub rounds: u32,
    /// Vertex ids with at least one edge (the id space keeps isolated ones).
    pub vertices_with_edges: u64,
    /// The largest degree in the written graph.
    pub max_degree: u64,
}

/// Generates an R-MAT benchmark: one symmetric `edge` relation of exactly 2m
/// rows and up to four queries, each with the exact count the oracle
/// computed.
#[derive(Debug)]
pub struct RmatGenerator<'a> {
    target: Target<'a>,
    plan: RmatPlan,
    seed: u32,
    order: RmatOrder,
    /// Already defaulted to all four when the caller gave none.
    queries: Vec<SnapQuery>,
}

impl<'a> RmatGenerator<'a> {
    /// A generator of `plan`'s graph into `target`, drawn from `seed` and
    /// written in `order`. `queries: None` means [`SnapQuery::ALL`].
    pub fn new(
        target: Target<'a>, plan: RmatPlan, seed: u32, order: RmatOrder,
        queries: Option<&[SnapQuery]>,
    ) -> Self {
        Self {
            target,
            plan,
            seed,
            order,
            queries: queries.map_or_else(|| SnapQuery::ALL.to_vec(), <[SnapQuery]>::to_vec),
        }
    }
}

impl Generator for RmatGenerator<'_> {
    type Extras = RmatExtras;

    const KIND: &'static str = "rmat";

    fn target(&self) -> Target<'_> { self.target }

    /// Writes `edge` and returns the requested queries with their counts.
    ///
    /// Deduplication is done over raw ids, before the permutation (a
    /// bijection keeps distinct pairs distinct), so the draw's keys are
    /// dropped as soon as the rows exist. The rows are made in key order,
    /// each key forwards then backwards; `shuffled` then permutes all 2m of
    /// them with the `Shuffle` stream and `sorted` sorts them, so the two
    /// orders hold the same rows.
    fn generate(&self, sink: &mut RelationSink) -> anyhow::Result<Generated<RmatExtras>> {
        let plan = self.plan;
        let draw::Drawn {
            keys,
            draws,
            self_loops,
            duplicates,
            rounds,
        } = draw::draw_edges(&plan, self.seed)?;
        let vertices = plan.vertices() as usize;
        let permutation = draw::permutation(vertices, self.seed);
        let rows = symmetric_rows(&keys, &permutation);
        drop(keys);
        drop(permutation);
        let edges = ordered(rows, self.order, self.seed);
        sink.write(&edge_header(), &edges)?;

        let counts = expected_counts(&edges, &self.queries)?;
        let queries = self
            .queries
            .iter()
            .zip(counts)
            .map(|(&query, count)| QueryDefinition {
                name: query.name().to_string(),
                description: query_description(query).to_string(),
                query: rule(query).to_string(),
                expected: Some(count),
            })
            .collect();
        let (vertices_with_edges, max_degree) = degree_record(&edges, vertices);

        let (a, b, c, d) = (plan.a(), plan.b(), plan.c(), plan.d());
        Ok(Generated {
            description: format!(
                "R-MAT scale {}, edge factor {}, a/b/c/d = {a}/{b}/{c}/{d}, seed {}, {} rows: one \
                 symmetric `edge` relation; queries count walks, not simple paths or cycles",
                plan.scale(),
                plan.edge_factor(),
                self.seed,
                self.order.name()
            ),
            queries,
            extras: RmatExtras {
                scale: plan.scale(),
                edge_factor: plan.edge_factor(),
                a,
                b,
                c,
                d,
                seed: self.seed,
                order: self.order,
                draws,
                self_loops,
                duplicates,
                rounds,
                vertices_with_edges,
                max_degree,
            },
        })
    }
}

/// The 2m rows of the symmetric graph: each key `min << 32 | max`, over raw
/// ids, as `(perm[min], perm[max])` then `(perm[max], perm[min])`, in key
/// order.
fn symmetric_rows(keys: &[u64], permutation: &[usize]) -> Vec<[usize; 2]> {
    let mut rows = Vec::with_capacity(2 * keys.len());
    for &key in keys {
        let u = permutation[(key >> 32) as usize];
        let v = permutation[(key & 0xffff_ffff) as usize];
        rows.push([u, v]);
        rows.push([v, u]);
    }
    rows
}

/// `rows` as a batch in `order`: shuffled by the `Shuffle` stream
/// (Fisher-Yates over whole rows), or sorted by `Tuples::sort`.
fn ordered(mut rows: Vec<[usize; 2]>, order: RmatOrder, seed: u32) -> Tuples {
    if order == RmatOrder::Shuffled {
        draw::stream(seed, draw::RmatStep::Shuffle).shuffle(&mut rows);
    }
    let len = rows.len();
    let mut edges = Tuples::from_flat(2, len, rows.into_flattened());
    if order == RmatOrder::Sorted {
        edges.sort();
    }
    edges
}

/// How many of the `vertices` ids have an edge, and the largest degree. The
/// rows are symmetric, so a vertex's degree is how often it is a row's first
/// value.
fn degree_record(edges: &Tuples, vertices: usize) -> (u64, u64) {
    let mut degrees = vec![0u32; vertices];
    for row in edges.rows() {
        degrees[row[0]] += 1;
    }
    let with_edges = degrees.iter().filter(|&&degree| degree > 0).count();
    let largest = degrees.iter().copied().max().unwrap_or(0);
    (with_edges as u64, u64::from(largest))
}

#[cfg(test)]
mod generate_tests {
    use super::*;

    #[test]
    fn symmetric_rows_emit_each_key_forwards_then_backwards_through_the_permutation() {
        // Keys are `min << 32 | max` over raw ids: (0, 2) and (1, 3).
        let keys = [2, (1 << 32) | 3];
        let permutation = [2, 0, 3, 1];
        // perm[0] = 2, perm[2] = 3: rows (2, 3), (3, 2); perm[1] = 0, perm[3] =
        // 1: (0, 1), (1, 0).
        assert_eq!(symmetric_rows(&keys, &permutation), [
            [2, 3],
            [3, 2],
            [0, 1],
            [1, 0]
        ]);
    }

    #[test]
    fn degree_record_counts_vertices_with_edges_and_the_largest_degree() {
        // The path 0 - 1 - 2 over five vertex ids: 3 and 4 are isolated.
        let edges = Tuples::from_flat(2, 4, vec![0, 1, 1, 0, 1, 2, 2, 1]);
        assert_eq!(degree_record(&edges, 5), (3, 2));
    }
}
