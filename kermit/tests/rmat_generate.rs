//! End-to-end R-MAT check (D2, D4): the reference plan goes through
//! `kermit_generate::run` into a cache directory under each of three skews
//! (and, for Graph500's, both row orders), then the shared hook
//! (`common/generated.rs`) runs `bench probe -i all -a all` over it under every
//! optimiser, and every query on every cell must return the count the
//! generator recorded as `expected`.
//!
//! It lives in the `kermit` crate for the reason `h2o_generate.rs` does: only
//! this crate has both the generator and the binary the hook runs. R-MAT has
//! no floor on `scale` (H2O's 1e7 stops any small `bench gen h2o`), so the data
//! could come from `bench gen rmat`; `kermit_generate::run` is called directly
//! so that the test names the plan, the seed and the order it generates.
//!
//! # The reference plan
//!
//! Scale 8, edge factor 4, seed 1: n = 256 vertices, m = 1,024 distinct
//! undirected edges, so 2,048 `edge` rows under every skew (D2). The expected
//! counts are the generator's (`graph::expected_counts`, SNAP's oracle), and
//! `kermit-generate/tests/rmat.rs` pins them against a dense-matrix count that
//! shares no code with it. This file checks what the oracle cannot: that the
//! joins on every cell agree with it, and that the relation the joins read has
//! the shape the generator promises.

mod common;

use {
    common::generated::{assert_every_cell_answers_expected, bench_dir},
    kermit_bench::{
        discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec, Probability, RmatOrder,
        RmatSpec, SnapQuery, DEFAULT_RMAT_A, DEFAULT_RMAT_B, DEFAULT_RMAT_C,
        DEFAULT_RMAT_EDGE_FACTOR, DEFAULT_RMAT_SEED,
    },
    kermit_ds::read_parquet,
    kermit_generate::{
        rmat::{RmatExtras, RmatGenerator, RmatPlan},
        GeneratedMeta,
    },
    kermit_rdf::generator::Target,
    std::{
        collections::{HashMap, HashSet},
        fs,
        path::{Path, PathBuf},
    },
};

/// The reference plan: 2^8 vertices, 4 × 2^8 distinct undirected edges.
const SCALE: u32 = 8;
const EDGE_FACTOR: u32 = 4;
const SEED: u32 = 1;
const VERTICES: usize = 1 << SCALE;
/// Rows of `edge`: both directions of each of the m = 1,024 edges.
const ROWS: usize = 2 * (EDGE_FACTOR as usize) * VERTICES;

/// The three skews of spec § Grid, as `(name, a, b, c)` in parts per million;
/// `d` is the rest.
const SKEWS: [(&str, u32, u32, u32); 3] = [
    ("uniform", 250_000, 250_000, 250_000),
    ("mild", 450_000, 220_000, 220_000),
    ("graph500", 570_000, 190_000, 190_000),
];

/// The fixtures: each skew shuffled, and Graph500's skew sorted. The index is
/// into [`SKEWS`].
const FIXTURES: [(usize, RmatOrder); 4] = [
    (0, RmatOrder::Shuffled),
    (1, RmatOrder::Shuffled),
    (2, RmatOrder::Shuffled),
    (2, RmatOrder::Sorted),
];

fn ppm(value: u32) -> Probability { Probability::from_ppm(value).expect("a probability in [0, 1]") }

/// The reference plan's spec under `skew`, in `order`, with every query.
fn spec(skew: usize, order: RmatOrder) -> RmatSpec {
    let (_, a, b, c) = SKEWS[skew];
    RmatSpec {
        scale: SCALE,
        edge_factor: EDGE_FACTOR,
        a: ppm(a),
        b: ppm(b),
        c: ppm(c),
        seed: SEED,
        order,
        queries: None,
    }
}

/// A generation of one fixture into `<root>/kermit/benchmarks/<name>`, where
/// a `bench` command run with `XDG_CACHE_HOME=<root>` finds it.
struct Generation {
    /// The cache home: a temp dir standing in for `XDG_CACHE_HOME`.
    root: tempfile::TempDir,
    /// The benchmark's name, which `kermit_generate::run` requires to be its
    /// directory's last component.
    name: String,
    /// The benchmark's directory in it.
    dir: PathBuf,
    /// Which skew and order this is.
    skew: usize,
    order: RmatOrder,
    /// What `run` returned.
    meta: GeneratedMeta<RmatExtras>,
}

/// Runs the generator on the reference plan under `skew` in `order`.
fn generate(skew: usize, order: RmatOrder) -> Generation {
    let spec = spec(skew, order);
    let root = tempfile::tempdir().expect("create temp dir");
    let name = format!("rmat-test-{}-{}", SKEWS[skew].0, order.name());
    let dir = bench_dir(root.path(), &name);
    let plan = RmatPlan::from_spec(&spec).expect("the reference plan is valid");
    let meta = {
        let generator = RmatGenerator::new(
            Target {
                out_dir: &dir,
                bench_name: &name,
                tag: "test",
                spec_hash: None,
            },
            plan,
            spec.seed,
            spec.order,
            spec.queries.as_deref(),
        );
        kermit_generate::run(&generator).expect("the reference plan must generate")
    };
    Generation {
        root,
        name,
        dir,
        skew,
        order,
        meta,
    }
}

/// Every fixture, generated.
fn generate_all() -> Vec<Generation> {
    FIXTURES
        .iter()
        .map(|&(skew, order)| generate(skew, order))
        .collect()
}

/// Parses the `benchmark.yml` a generation emitted into `dir`.
fn emitted_benchmark(dir: &Path) -> BenchmarkDefinition {
    let yaml =
        fs::read_to_string(dir.join("benchmark.yml")).expect("emitted benchmark.yml missing");
    serde_yaml::from_str(&yaml).expect("benchmark.yml malformed")
}

/// Each emitted query's name and `expected`, in order.
fn emitted_counts(bench: &BenchmarkDefinition) -> Vec<(String, u64)> {
    bench
        .queries
        .iter()
        .map(|q| {
            let expected = q
                .expected
                .unwrap_or_else(|| panic!("query {} has no expected count", q.name));
            (q.name.clone(), expected)
        })
        .collect()
}

/// The committed example declares what its name and description say: scale 10,
/// every other field at its default, the triangle and clique4 queries.
/// (`load_benchmark` validates.)
#[test]
fn the_committed_example_declares_rmat_at_scale_10() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("kermit is inside the workspace");
    let def = load_benchmark(root, "rmat-example").unwrap_or_else(|e| panic!("rmat-example: {e}"));
    assert_eq!(
        def.generator,
        Some(GeneratorSpec::Rmat(RmatSpec {
            scale: 10,
            edge_factor: DEFAULT_RMAT_EDGE_FACTOR,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed: DEFAULT_RMAT_SEED,
            order: RmatOrder::Shuffled,
            queries: Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]),
        }))
    );
    for words in ["scale 10", "32,768", "Graph500", "shuffled"] {
        assert!(
            def.description.contains(words),
            "description {:?} should say {words:?}",
            def.description
        );
    }
    assert!(def.relations.is_empty() && def.queries.is_empty());
}

/// The relation the joins read is what the generator promises, under every
/// skew and order: exactly 2m rows (D2), no self-loop, no repeated row, every
/// row's reverse present, ids inside `0..n` (D8), the rows in the order asked
/// for (D7); and `meta.json` records the spec and a draw whose degree counts
/// match a fresh reading of the rows.
#[test]
fn the_edge_relation_is_symmetric_loop_free_and_exactly_2m_rows() {
    for generation in generate_all() {
        let label = format!("{} / {}", SKEWS[generation.skew].0, generation.order.name());
        let meta = &generation.meta;
        assert_eq!(meta.kind, "rmat", "{label}");
        assert_eq!(meta.relations.len(), 1, "{label}");
        let edge = &meta.relations[0];
        assert_eq!(edge.name, "edge", "{label}");
        assert_eq!(edge.columns, ["src", "dst"], "{label}");
        assert_eq!(edge.rows, ROWS as u64, "{label}");

        let (_, tuples) =
            read_parquet(generation.dir.join("edge.parquet")).expect("edge.parquet reads back");
        assert_eq!(tuples.len(), ROWS, "{label}");
        let rows: Vec<(usize, usize)> = tuples
            .rows()
            .map(|row| {
                assert_eq!(row.len(), 2, "{label}");
                (row[0], row[1])
            })
            .collect();
        let set: HashSet<(usize, usize)> = rows.iter().copied().collect();
        assert_eq!(set.len(), ROWS, "{label}: a row is repeated");
        for &(u, v) in &rows {
            assert_ne!(u, v, "{label}: a self-loop ({u}, {v})");
            assert!(
                u < VERTICES && v < VERTICES,
                "{label}: ({u}, {v}) is not in 0..{VERTICES}"
            );
            assert!(
                set.contains(&(v, u)),
                "{label}: ({u}, {v}) has no reverse row"
            );
        }

        let ascending = rows.windows(2).all(|pair| pair[0] <= pair[1]);
        match generation.order {
            | RmatOrder::Sorted => assert!(ascending, "{label}: the rows are not sorted"),
            | RmatOrder::Shuffled => {
                assert!(!ascending, "{label}: shuffled rows came out sorted");
                // Before the shuffle every row (u, v) at an even index is
                // followed by its mirror (v, u) (spec § Rows), and the ids are
                // relabelled, so sorting alone cannot tell a missing shuffle.
                let mirrors_adjacent = rows
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .all(|pair| pair[1] == (pair[0].1, pair[0].0));
                assert!(
                    !mirrors_adjacent,
                    "{label}: every mirrored pair is adjacent, so the rows were not shuffled"
                );
            },
        }

        // The extras record the spec and the draw.
        let extras = &meta.extras;
        let (_, a, b, c) = SKEWS[generation.skew];
        assert_eq!(extras.scale, SCALE, "{label}");
        assert_eq!(extras.edge_factor, EDGE_FACTOR, "{label}");
        assert_eq!(extras.a, ppm(a), "{label}");
        assert_eq!(extras.b, ppm(b), "{label}");
        assert_eq!(extras.c, ppm(c), "{label}");
        assert_eq!(extras.d, ppm(1_000_000 - a - b - c), "{label}");
        assert_eq!(extras.seed, SEED, "{label}");
        assert_eq!(extras.order, generation.order, "{label}");
        assert!(
            extras.draws >= (ROWS / 2) as u64,
            "{label}: {} draws for {} edges",
            extras.draws,
            ROWS / 2
        );
        let mut degree: HashMap<usize, u64> = HashMap::new();
        for &(u, _) in &rows {
            *degree.entry(u).or_default() += 1;
        }
        assert_eq!(extras.vertices_with_edges, degree.len() as u64, "{label}");
        assert_eq!(
            extras.max_degree,
            degree.values().copied().max().unwrap(),
            "{label}"
        );
    }
}

/// The emitted counts come in `SnapQuery::ALL` order, and each is a walk count
/// with its factor: triangles count 6 times each, 4-cliques 24 times each, so
/// `triangle` is a multiple of 6 and `clique4` of 24. The other three are
/// non-zero (a zero count would make the verification of a cell vacuous),
/// under every skew. (`clique4` may legitimately be 0 on a sparse uniform
/// graph, which a cell must also answer.)
#[test]
fn the_emitted_counts_are_in_query_order_and_have_their_walk_factors() {
    for generation in generate_all() {
        let label = format!("{} / {}", SKEWS[generation.skew].0, generation.order.name());
        let counts = emitted_counts(&emitted_benchmark(&generation.dir));
        let names: Vec<&str> = counts.iter().map(|(name, _)| name.as_str()).collect();
        let want: Vec<&str> = SnapQuery::ALL.iter().map(|q| q.name()).collect();
        assert_eq!(names, want, "{label}");
        let count = |name: &str| counts.iter().find(|(n, _)| n == name).unwrap().1;
        for name in ["triangle", "path3", "cycle4"] {
            assert!(count(name) > 0, "{label}: {name} counts 0: {counts:?}");
        }
        assert_eq!(count("triangle") % 6, 0, "{label}: {counts:?}");
        assert_eq!(count("clique4") % 24, 0, "{label}: {counts:?}");
        assert_eq!(generation.meta.query_count, 4, "{label}");
    }
}

/// Skew changes the graph and not its size (D2): every fixture has the same
/// 2,048 rows, no two fixtures hold the same bytes (the skew and the order both
/// reach the output), and Graph500's hub is heavier than uniform's.
#[test]
fn skew_and_order_reach_the_data_at_matched_size() {
    let generations = generate_all();
    let digests: HashSet<&str> = generations
        .iter()
        .map(|g| g.meta.relations[0].sha256.as_str())
        .collect();
    assert_eq!(
        digests.len(),
        generations.len(),
        "two fixtures wrote the same edge.parquet"
    );
    for generation in &generations {
        assert_eq!(generation.meta.relations[0].rows, ROWS as u64);
    }
    let uniform = generations[0].meta.extras.max_degree;
    let graph500 = generations[2].meta.extras.max_degree;
    assert!(
        graph500 > uniform,
        "Graph500's maximum degree {graph500} should exceed uniform's {uniform}"
    );
}

/// Every query returns its `expected` count on every cell, under every
/// optimiser, for every skew and both orders.
///
/// The hook (`common/generated.rs`) runs `bench probe -i all -a all` over the
/// generated cache once per optimiser, so a cell or an optimiser added later
/// reaches this test with no edit here. The plan an optimiser picks changes
/// the join's descent order and so the columns each index lists first, never
/// the answer.
#[test]
fn every_cell_answers_the_generated_counts() {
    for generation in generate_all() {
        let bench = emitted_benchmark(&generation.dir);
        assert_eq!(bench.queries.len(), SnapQuery::ALL.len());
        assert!(
            bench.queries.iter().all(|q| q.expected.is_some()),
            "a query without `expected` would not be verified: {:?}",
            emitted_counts(&bench)
        );
        // The harness shows this line only for a failure, naming the fixture.
        eprintln!(
            "rmat {} / {} rows:",
            SKEWS[generation.skew].0,
            generation.order.name()
        );
        assert_every_cell_answers_expected(generation.root.path(), &generation.name);
    }
}
