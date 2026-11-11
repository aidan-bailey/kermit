//! The R-MAT draw: its random streams, one edge by the quadrant rule, and the
//! vertex permutation. Everything here is integer arithmetic, so a spec's
//! output is the same on every host and compiler.

use {
    super::plan::RmatPlan,
    crate::rng::{mix, SplitMix64},
    anyhow::bail,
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

/// The draw budget: a spec that needs more than this many draws per wanted
/// edge is an error naming what it drew, not a hang. The reference skews need
/// well under 2 per edge at the grid's sizes.
pub(crate) const DRAW_BUDGET_PER_EDGE: u64 = 100;

/// What [`draw_edges`] kept and what it dropped on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Drawn {
    /// The m distinct undirected edges over the raw ids, each
    /// `min << 32 | max`, sorted ascending.
    pub(crate) keys: Vec<u64>,
    /// Every edge drawn, kept or not.
    pub(crate) draws: u64,
    /// Draws with `u == v`, dropped.
    pub(crate) self_loops: u64,
    /// Draws of an edge already drawn (in this round or an earlier one),
    /// dropped.
    pub(crate) duplicates: u64,
    /// The rounds it took.
    pub(crate) rounds: u32,
}

/// The key of the undirected edge `{u, v}`: `min << 32 | max`. Raw ids fit 32
/// bits, since `scale <= 26`.
fn key(u: u64, v: u64) -> u64 { (u.min(v) << 32) | u.max(v) }

/// Exactly m distinct non-loop undirected edges, redrawn until reached.
///
/// Round by round: draw exactly the deficit `m - kept` edges from the `Edges`
/// stream, dropping self-loops; sort the new keys, merge them into the kept
/// ones and drop repeats. A round never overshoots, since it draws only the
/// deficit, and the loop ends only when a round's every draw was new, so the
/// m-th distinct edge is the last one drawn. The kept set is therefore exactly
/// the first m distinct non-loop edges of the stream, which a
/// one-edge-at-a-time `HashSet` loop would also keep: the batching is
/// unobservable.
///
/// # Cost
///
/// A round that adds no key costs O(round · log m): its keys are looked up in
/// the kept set by binary search, never merged. Each round that adds a key
/// still costs one O(m) merge. Under the spec's validation (m ≤ n(n−1)/4,
/// every quadrant at least 1 ppm) and the grid's skews the deficit shrinks
/// geometrically, so the rounds are few. The draw budget bounds the draws, not
/// the work: a tail of rounds that each add one key (a deficit of 1 with a
/// duplicate probability near 1) would cost one O(m) merge per round, up to
/// O(budget · m) in the worst case, which no validated spec reaches.
///
/// # Errors
///
/// When `100 × m` draws have not found m distinct edges.
pub(crate) fn draw_edges(plan: &RmatPlan, seed: u32) -> anyhow::Result<Drawn> {
    let m = plan.edges();
    let budget = DRAW_BUDGET_PER_EDGE * m;
    let mut rng = stream(seed, RmatStep::Edges);
    let mut kept: Vec<u64> = Vec::with_capacity(usize::try_from(m)?);
    let (mut draws, mut self_loops, mut duplicates, mut rounds) = (0u64, 0u64, 0u64, 0u32);
    while (kept.len() as u64) < m {
        if draws >= budget {
            bail!(
                "the rmat draw made {draws} draws for {} of {m} distinct edges, over its budget \
                 of {DRAW_BUDGET_PER_EDGE} × m; lower edge_factor or the skew",
                kept.len()
            );
        }
        let deficit = m - kept.len() as u64;
        // The last round before the budget runs out may draw less than the
        // deficit; the next pass then reports the error.
        let round = deficit.min(budget - draws);
        rounds += 1;
        let mut fresh: Vec<u64> = Vec::with_capacity(usize::try_from(round)?);
        for _ in 0..round {
            let (u, v) = draw_edge(&mut rng, plan);
            if u == v {
                self_loops += 1;
            } else {
                fresh.push(key(u, v));
            }
        }
        draws += round;
        let arrived = fresh.len();

        // Drop the round's repeats, then every key `kept` already holds, by
        // binary search: a round that adds nothing costs O(round · log m), not
        // O(m).
        fresh.sort_unstable();
        fresh.dedup();
        fresh.retain(|k| kept.binary_search(k).is_err());
        duplicates += (arrived - fresh.len()) as u64;
        if !fresh.is_empty() {
            // Two sorted runs, `kept` and `fresh`: the stable sort finds both
            // and merges them in linear time. `kept` has room for `fresh`,
            // since `kept.len() + round <= m`.
            kept.append(&mut fresh);
            kept.sort();
        }
    }
    Ok(Drawn {
        keys: kept,
        draws,
        self_loops,
        duplicates,
        rounds,
    })
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::{
            rmat::plan::fixtures::{plan_for, GRAPH500, SKEWS, UNIFORM},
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
        // u: levels 1 and 3 set bits 2 and 0.
        // v: levels 0 and 3 set bits 3 and 0.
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
        // Quadrants in order: top-left, top-right, bottom-left, bottom-right.
        let mut seen = [0usize; 4];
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

    /// The sequential loop `draw_edges` must equal: draw one edge at a time
    /// from the `Edges` stream, drop self-loops, and stop at the m-th distinct
    /// key. Returns the sorted keys and the counts a `Drawn` records.
    fn sequential(plan: &RmatPlan, seed: u32) -> (Vec<u64>, u64, u64, u64) {
        let mut rng = stream(seed, RmatStep::Edges);
        let mut seen = HashSet::new();
        let (mut draws, mut self_loops, mut duplicates) = (0, 0, 0);
        while (seen.len() as u64) < plan.edges() {
            draws += 1;
            let (u, v) = draw_edge(&mut rng, plan);
            if u == v {
                self_loops += 1;
            } else if !seen.insert((u.min(v) << 32) | u.max(v)) {
                duplicates += 1;
            }
        }
        let mut keys: Vec<u64> = seen.into_iter().collect();
        keys.sort_unstable();
        (keys, draws, self_loops, duplicates)
    }

    /// The degree of every raw vertex over `keys`.
    fn degrees(keys: &[u64], vertices: u64) -> Vec<u64> {
        let mut degree = vec![0u64; vertices as usize];
        for key in keys {
            degree[(key >> 32) as usize] += 1;
            degree[(key & 0xffff_ffff) as usize] += 1;
        }
        degree
    }

    #[test]
    fn the_batched_rounds_equal_a_sequential_loop() {
        for (name, abc) in SKEWS {
            let plan = plan_for(8, 4, abc);
            let drawn = draw_edges(&plan, 1).unwrap();
            let (keys, draws, self_loops, duplicates) = sequential(&plan, 1);
            assert_eq!(drawn.keys, keys, "{name}: keys");
            assert_eq!(drawn.draws, draws, "{name}: draws");
            assert_eq!(drawn.self_loops, self_loops, "{name}: self-loops");
            assert_eq!(drawn.duplicates, duplicates, "{name}: duplicates");
        }
    }

    #[test]
    fn it_keeps_exactly_m_distinct_edges_and_no_self_loop() {
        for (name, abc) in SKEWS {
            let plan = plan_for(8, 4, abc);
            let drawn = draw_edges(&plan, 5).unwrap();
            assert_eq!(drawn.keys.len() as u64, plan.edges(), "{name}");
            assert!(
                drawn.keys.windows(2).all(|pair| pair[0] < pair[1]),
                "{name}: keys are strictly ascending, so distinct"
            );
            for key in &drawn.keys {
                let (lo, hi) = (key >> 32, key & 0xffff_ffff);
                assert!(
                    lo < hi,
                    "{name}: {lo} and {hi} are not an edge's ends, smaller first"
                );
                assert!(
                    hi < plan.vertices(),
                    "{name}: {hi} is outside the vertex set"
                );
            }
        }
    }

    #[test]
    fn every_draw_is_accounted_for() {
        for (name, abc) in SKEWS {
            let plan = plan_for(8, 4, abc);
            let drawn = draw_edges(&plan, 1).unwrap();
            assert_eq!(
                drawn.keys.len() as u64 + drawn.self_loops + drawn.duplicates,
                drawn.draws,
                "{name}"
            );
        }
    }

    #[test]
    fn a_skewed_first_round_leaves_a_deficit_for_a_later_one() {
        let drawn = draw_edges(&plan_for(8, 4, GRAPH500), 1).unwrap();
        assert!(drawn.rounds >= 2, "{} round(s)", drawn.rounds);
        assert!(drawn.duplicates > 0 && drawn.self_loops > 0);
    }

    #[test]
    fn the_same_plan_and_seed_draw_the_same_edges() {
        let plan = plan_for(8, 4, GRAPH500);
        assert_eq!(draw_edges(&plan, 1).unwrap(), draw_edges(&plan, 1).unwrap());
        assert_ne!(
            draw_edges(&plan, 1).unwrap().keys,
            draw_edges(&plan, 2).unwrap().keys
        );
    }

    #[test]
    fn a_pathological_skew_exhausts_the_budget() {
        // Valid (m = 1024 is far below half of 523,776 pairs), but almost every
        // edge is the self-loop (0, 0): about 3 draws in 100,000 leave it.
        let plan = plan_for(10, 1, [999_997, 1, 1]);
        let err = draw_edges(&plan, 1).unwrap_err().to_string();
        assert!(
            err.starts_with("the rmat draw made 102400 draws for "),
            "{err}"
        );
        assert!(
            err.ends_with(
                " of 1024 distinct edges, over its budget of 100 × m; lower edge_factor or the \
                 skew"
            ),
            "{err}"
        );
    }

    #[test]
    fn uniform_degrees_average_two_m_over_n_and_graph500_has_a_hub() {
        let uniform = plan_for(10, 8, UNIFORM);
        let uniform_degrees = degrees(&draw_edges(&uniform, 1).unwrap().keys, uniform.vertices());
        // Every edge adds one to two vertices: the mean is 2m / n = 16 exactly.
        assert_eq!(uniform_degrees.iter().sum::<u64>(), 2 * uniform.edges());
        assert_eq!(2 * uniform.edges() / uniform.vertices(), 16);
        let uniform_max = *uniform_degrees.iter().max().unwrap();
        assert!(uniform_max < 64, "uniform maximum degree {uniform_max}");

        let skewed = plan_for(10, 8, GRAPH500);
        let skewed_degrees = degrees(&draw_edges(&skewed, 1).unwrap().keys, skewed.vertices());
        let skewed_max = *skewed_degrees.iter().max().unwrap();
        assert!(
            skewed_max > 2 * uniform_max,
            "Graph500 maximum degree {skewed_max}, uniform {uniform_max}"
        );
    }
}
