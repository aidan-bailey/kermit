//! End-to-end H2O check (#95): the reference plan goes through
//! `kermit_generate::run` in both row orders into a cache directory, then the
//! shared hook (`common/generated.rs`) runs `bench probe -i all -a all` over it
//! under every optimiser, and every query on every cell must return the count
//! the generator recorded as `expected`.
//!
//! It lives in the `kermit` crate for the reason `snap_generate.rs` does: only
//! this crate has both the generator and the binary the hook runs. The 1e7
//! floor stops any small `bench gen h2o`, so the data comes from
//! `kermit_generate::run` directly; the hook's `bench probe` then takes
//! `bench run`'s loading path over it at 2,000 rows, and the manual `--verify`
//! acceptance at 1e7 covers the full scale.
//!
//! # The reference plan
//!
//! `KeyPlan::new(2000, 20, 200)` with seed 108: N = 2,000 rows of `x`, `small`
//! with 20 keys and `medium` with 200. `REFERENCE_COUNTS` pins the counts
//! against a Python model written from the spec alone, which shares no code
//! with the generator: q5 is N - N / 10 = 1800 by construction (`x_id3` is a
//! permutation, so the share of its keys that `big` holds does not depend on
//! the draws), and q1 and q2 (1812 and 1814) depend on every draw. The joins
//! and the generator's own bitmap count both read the generated data, so only
//! a pin like this fails when the data and its count drift together.

mod common;

use {
    common::generated::{assert_every_cell_answers_expected, bench_dir},
    kermit_bench::{
        discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec,
    },
    kermit_generate::h2o::{H2oGenerator, KeyPlan},
    kermit_rdf::generator::Target,
    std::{
        fs,
        path::{Path, PathBuf},
    },
};

/// The benchmark name every generation here uses. `kermit_generate::run`
/// requires the output directory's last component to equal it.
const BENCH_NAME: &str = "h2o-test";

/// Upstream's seed (`set.seed(108)`), which the committed YAMLs default to.
const SEED: u32 = 108;

/// The reference plan's answer counts, in query order, from the independent
/// model (see the module doc).
const REFERENCE_COUNTS: [(&str, u64); 3] = [("q1", 1812), ("q2", 1814), ("q5", 1800)];

/// The relations of the emitted `benchmark.yml`, in write order.
const RELATIONS: [&str; 6] = ["x_id3", "big", "x_id1", "small", "x_id2", "medium"];

/// A generation of the reference plan into `<root>/kermit/benchmarks/h2o-test`,
/// where a `bench` command run with `XDG_CACHE_HOME=<root>` finds it.
struct Generation {
    /// The cache home: a temp dir standing in for `XDG_CACHE_HOME`.
    root: tempfile::TempDir,
    /// The benchmark's directory in it.
    dir: PathBuf,
}

/// Runs the generator on the reference plan in `order`.
fn generate_reference(order: H2oOrder) -> Generation {
    let root = tempfile::tempdir().expect("create temp dir");
    let dir = bench_dir(root.path(), BENCH_NAME);
    let plan = KeyPlan::new(2000, 20, 200).expect("the reference plan is valid");
    {
        let generator = H2oGenerator::new(
            Target {
                out_dir: &dir,
                bench_name: BENCH_NAME,
                tag: "test",
                spec_hash: None,
            },
            plan,
            SEED,
            order,
        );
        kermit_generate::run(&generator).expect("the reference plan must generate");
    }
    Generation {
        root,
        dir,
    }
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

/// The committed YAMLs declare what their names say, at the floor, and
/// validate (`load_benchmark` validates).
#[test]
fn committed_yamls_declare_h2o_at_the_floor() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("kermit is inside the workspace");
    for (name, order) in [
        ("h2o", H2oOrder::Shuffled),
        ("h2o-sorted", H2oOrder::Sorted),
    ] {
        let def = load_benchmark(root, name).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            def.generator,
            Some(GeneratorSpec::H2o(H2oSpec {
                scale: 10_000_000,
                seed: 108,
                order,
            })),
            "{name}"
        );
        assert!(
            def.description.contains(order.name()),
            "{name}: description {:?} should say its rows are {}",
            def.description,
            order.name()
        );
        assert!(def.relations.is_empty() && def.queries.is_empty(), "{name}");
    }
}

/// The emitted `expected` values are the independent model's, in both
/// orders, and the relations are the six the queries need, in write order.
#[test]
fn the_emitted_counts_are_the_reference_models() {
    let want: Vec<(String, u64)> = REFERENCE_COUNTS
        .iter()
        .map(|&(name, count)| (name.to_string(), count))
        .collect();
    for order in H2oOrder::ALL {
        let generation = generate_reference(order);
        let bench = emitted_benchmark(&generation.dir);
        assert_eq!(emitted_counts(&bench), want, "{} rows", order.name());
        let relations: Vec<&str> = bench.relations.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(relations, RELATIONS, "{} rows", order.name());
    }
}

/// Every query returns its `expected` count on every cell, under every
/// optimiser, in both row orders.
///
/// The hook (`common/generated.rs`) runs `bench probe -i all -a all` over the
/// generated cache once per optimiser, so a cell or an optimiser added later
/// reaches this test with no edit here. The plan an optimiser picks changes
/// the join's descent order and so the columns each index lists first, never
/// the answer.
#[test]
fn every_cell_and_optimiser_returns_the_expected_counts() {
    for order in H2oOrder::ALL {
        let generation = generate_reference(order);
        let bench = emitted_benchmark(&generation.dir);
        assert_eq!(bench.queries.len(), REFERENCE_COUNTS.len());
        assert!(
            bench
                .queries
                .iter()
                .all(|q| q.expected.is_some_and(|count| count > 0)),
            "a zero expected count would make the comparison vacuous: {:?}",
            emitted_counts(&bench)
        );
        // The harness shows this line only for a failure, naming the order.
        eprintln!("h2o {} rows:", order.name());
        assert_every_cell_answers_expected(generation.root.path(), BENCH_NAME);
    }
}
