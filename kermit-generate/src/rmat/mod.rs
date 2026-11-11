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

// Story 4's `RmatGenerator` is the first caller of everything in `draw`; it
// removes this allow.
#[allow(dead_code)]
mod draw;
mod plan;

pub use plan::RmatPlan;
