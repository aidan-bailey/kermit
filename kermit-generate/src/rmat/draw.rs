//! The R-MAT draw: its random streams, one edge by the quadrant rule, and the
//! vertex permutation. Everything here is integer arithmetic, so a spec's
//! output is the same on every host and compiler.

use {
    super::plan::RmatPlan,
    crate::rng::{mix, SplitMix64},
    kermit_bench::Probability,
};

/// The steps of an R-MAT generation that draw random numbers, numbered as the
/// streams number them. Renumbering one changes every graph the generator
/// writes. `Shuffle` is used only under `order: shuffled`, so the two orders
/// share their edges and their permutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RmatStep {
    /// Drawing the edges.
    Edges = 0,
    /// Shuffling the vertex ids into the permutation.
    Permute = 1,
    /// Shuffling the written rows.
    Shuffle = 2,
}

/// The generator of one step under `seed`. Its state is
/// `mix(seed << 32 | step)`. That input is injective in (seed, step) and `mix`
/// is a bijection, so every stream starts at its own point on the 2⁶⁴ cycle,
/// and no step's numbers depend on whether the others ran.
pub(crate) fn stream(seed: u32, step: RmatStep) -> SplitMix64 {
    SplitMix64::new(mix((u64::from(seed) << 32) | step as u64))
}

/// `a`, `a + b` and `a + b + c` in parts per million: the quadrant rule's
/// cumulative thresholds.
fn thresholds(plan: &RmatPlan) -> [u64; 3] {
    let a = u64::from(plan.a().ppm());
    let ab = a + u64::from(plan.b().ppm());
    [a, ab, ab + u64::from(plan.c().ppm())]
}

/// The quadrant of one level for the draw `r` in `0..1_000_000`, as
/// `(set u's bit, set v's bit)`: `r < a` is top-left (neither), `r < a + b`
/// top-right (`v`), `r < a + b + c` bottom-left (`u`), else bottom-right
/// (both).
fn quadrant(r: u64, [a, ab, abc]: [u64; 3]) -> (bool, bool) {
    if r < a {
        (false, false)
    } else if r < ab {
        (false, true)
    } else if r < abc {
        (true, false)
    } else {
        (true, true)
    }
}

/// One edge `(u, v)` from `scale` per-level draws, each in `0..1_000_000`,
/// taken from `level_draw` in level order. Level `i` sets bit `scale - 1 - i`,
/// so the first level decides the top bit.
fn edge_from_levels(plan: &RmatPlan, mut level_draw: impl FnMut() -> u64) -> (u64, u64) {
    let thresholds = thresholds(plan);
    let (mut u, mut v) = (0u64, 0u64);
    for level in 0..plan.scale() {
        let bit = plan.scale() - 1 - level;
        let (set_u, set_v) = quadrant(level_draw(), thresholds);
        u |= u64::from(set_u) << bit;
        v |= u64::from(set_v) << bit;
    }
    (u, v)
}

/// One edge `(u, v)` of the R-MAT matrix by the quadrant rule: for each of the
/// `scale` levels, one `bounded(1_000_000)` draw picks the quadrant. The ids
/// are raw: no permutation, and `u` may equal `v`.
pub(crate) fn draw_edge(rng: &mut SplitMix64, plan: &RmatPlan) -> (u64, u64) {
    edge_from_levels(plan, || rng.bounded(u64::from(Probability::PPM_PER_ONE)))
}

/// The vertex permutation: `0..vertices` shuffled by the `Permute` stream.
/// Vertex `v` of the raw draw becomes `permutation[v]`.
pub(crate) fn permutation(vertices: usize, seed: u32) -> Vec<usize> {
    let mut ids: Vec<usize> = (0..vertices).collect();
    stream(seed, RmatStep::Permute).shuffle(&mut ids);
    ids
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::{
            rmat::plan::fixtures::{plan_for, GRAPH500},
            rng::{mix, SplitMix64},
        },
        std::collections::HashSet,
    };

    /// `a`, `a + b` and `a + b + c` of the Graph500 skew, in ppm.
    const THRESHOLDS: [u64; 3] = [570_000, 760_000, 950_000];

    #[test]
    fn the_quadrant_rule_switches_at_its_thresholds() {
        // (set u's bit, set v's bit): top-left sets neither, top-right v's,
        // bottom-left u's, bottom-right both.
        assert_eq!(quadrant(0, THRESHOLDS), (false, false));
        assert_eq!(quadrant(569_999, THRESHOLDS), (false, false));
        assert_eq!(quadrant(570_000, THRESHOLDS), (false, true));
        assert_eq!(quadrant(759_999, THRESHOLDS), (false, true));
        assert_eq!(quadrant(760_000, THRESHOLDS), (true, false));
        assert_eq!(quadrant(949_999, THRESHOLDS), (true, false));
        assert_eq!(quadrant(950_000, THRESHOLDS), (true, true));
        assert_eq!(quadrant(999_999, THRESHOLDS), (true, true));
    }

    #[test]
    fn level_i_sets_bit_scale_minus_one_minus_i() {
        // Four levels: top-right, bottom-left, top-left, bottom-right.
        let plan = plan_for(4, 1, GRAPH500);
        let mut script = [570_000u64, 760_000, 569_999, 950_000].into_iter();
        let edge = edge_from_levels(&plan, || script.next().expect("one draw per level"));
        // u: levels 1 and 3 set bits 2 and 0; v: levels 0 and 3 set bits 3 and
        // 0.
        assert_eq!(edge, (0b0101, 0b1001));
        assert!(script.next().is_none(), "one draw per level, no more");
    }

    #[test]
    fn a_dominant_top_left_draws_the_origin() {
        // a = 1 - 3 ppm: an edge leaves (0, 0) with probability about 2.4e-5.
        let plan = plan_for(8, 4, [999_997, 1, 1]);
        let mut rng = stream(1, RmatStep::Edges);
        let away = (0..2_000)
            .filter(|_| draw_edge(&mut rng, &plan) != (0, 0))
            .count();
        assert!(away <= 2, "{away} of 2000 edges left the origin");
    }

    #[test]
    fn the_first_level_follows_the_probabilities() {
        // a, b, c, d = 0.5, 0.3, 0.1, 0.1: b sets v's top bit, c sets u's.
        let plan = plan_for(8, 4, [500_000, 300_000, 100_000]);
        let mut rng = stream(1, RmatStep::Edges);
        let draws = 20_000usize;
        let mut seen = [0usize; 4]; // top-left, top-right, bottom-left,
                                    // bottom-right
        for _ in 0..draws {
            let (u, v) = draw_edge(&mut rng, &plan);
            seen[usize::from(u >> 7 == 1) * 2 + usize::from(v >> 7 == 1)] += 1;
        }
        for (count, want) in seen.into_iter().zip([0.5, 0.3, 0.1, 0.1]) {
            let share = count as f64 / draws as f64;
            assert!(
                (share - want).abs() < 0.02,
                "share {share}, expected {want}"
            );
        }
    }

    #[test]
    fn an_edge_stays_inside_the_vertex_set() {
        let plan = plan_for(8, 4, GRAPH500);
        let mut rng = stream(1, RmatStep::Edges);
        for _ in 0..1_000 {
            let (u, v) = draw_edge(&mut rng, &plan);
            assert!(u < plan.vertices() && v < plan.vertices());
        }
    }

    #[test]
    fn the_step_numbers_are_pinned() {
        assert_eq!(RmatStep::Edges as u64, 0);
        assert_eq!(RmatStep::Permute as u64, 1);
        assert_eq!(RmatStep::Shuffle as u64, 2);
    }

    #[test]
    fn a_stream_starts_at_mix_of_seed_and_step() {
        let mut got = stream(7, RmatStep::Permute);
        let mut want = SplitMix64::new(mix((7u64 << 32) | 1));
        assert_eq!(got.next_u64(), want.next_u64());
    }

    #[test]
    fn the_three_streams_and_two_seeds_start_apart() {
        let mut firsts = HashSet::new();
        for seed in [1, 2] {
            for step in [RmatStep::Edges, RmatStep::Permute, RmatStep::Shuffle] {
                assert!(
                    firsts.insert(stream(seed, step).next_u64()),
                    "seed {seed}, {step:?} repeats another stream's first output"
                );
            }
        }
    }

    #[test]
    fn the_permutation_is_a_bijection() {
        let p = permutation(256, 1);
        let mut sorted = p.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..256).collect::<Vec<usize>>());
        assert_ne!(
            p,
            (0..256).collect::<Vec<usize>>(),
            "a shuffle of 256 is not the identity"
        );
    }

    #[test]
    fn the_permutation_is_deterministic_and_seeded() {
        assert_eq!(permutation(256, 1), permutation(256, 1));
        assert_ne!(permutation(256, 1), permutation(256, 2));
    }

    #[test]
    fn the_permutation_is_the_permute_streams_shuffle() {
        let mut expected: Vec<usize> = (0..64).collect();
        stream(3, RmatStep::Permute).shuffle(&mut expected);
        assert_eq!(permutation(64, 3), expected);

        let mut other: Vec<usize> = (0..64).collect();
        stream(3, RmatStep::Edges).shuffle(&mut other);
        assert_ne!(
            permutation(64, 3),
            other,
            "the Permute and Edges streams differ"
        );
    }
}
