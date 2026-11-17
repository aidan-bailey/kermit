//! End-to-end LSQB check: the vendored `example` archive goes through
//! `kermit_generate::run` into a cache directory, then the shared hook
//! (`common/generated.rs`) runs `bench probe -i all -a all` over it under every
//! optimiser, and every query on every cell must return the count the
//! generator recorded as `expected`.
//!
//! It lives in the `kermit` crate because only this crate has both the
//! generator and the binary the hook runs.
//!
//! The four counts are pinned here to the published values for the example
//! (LSQB's `expected-output.csv`: 8, 3, 6, 8), so a generator that recorded
//! the joins' own answers as `expected` would still fail the first assertion.

mod common;

use {
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        lsqb::EXAMPLE_COUNTS,
    },
    kermit_algos::{
        extract_accesses, rewrite_placeholders, CatalogStats, CostBasedJoinOrder,
        LexicographicOptimiser, QueryOptimiser,
    },
    kermit_bench::{BenchmarkDefinition, LsqbScale},
    kermit_generate::{
        lsqb::{LsqbGenerator, LsqbSource},
        run,
    },
    kermit_parser::JoinQuery,
    kermit_rdf::generator::Target,
    std::{fs, path::Path},
};

/// The benchmark name the generation uses; `kermit_generate::run` requires the
/// output directory's last component to equal it.
const BENCH_NAME: &str = "lsqb-sfexample-test";

/// Generates the vendored example into the cache `root` and returns its
/// `benchmark.yml`, parsed: 17 relations and 4 queries.
fn generate_example(root: &Path) -> BenchmarkDefinition {
    let dir = bench_dir(root, BENCH_NAME);
    let generator = LsqbGenerator::new(
        Target {
            out_dir: &dir,
            bench_name: BENCH_NAME,
            tag: "test",
            spec_hash: None,
        },
        LsqbScale::Example,
        LsqbSource::Vendored,
        None,
    );
    let meta = run(&generator).expect("the vendored example must generate");
    assert_eq!(meta.relation_count, 17);
    assert_eq!(meta.query_count, 4);

    let yaml = fs::read_to_string(dir.join("benchmark.yml")).expect("benchmark.yml is written");
    serde_yaml::from_str(&yaml).expect("benchmark.yml parses")
}

/// Every query returns its `expected` count on every cell, under every
/// optimiser, over all 17 relations of the example.
///
/// The hook runs `bench probe -i all -a all` over the generated cache once per
/// optimiser, so a cell or an optimiser added later reaches this test with no
/// edit here.
#[test]
fn every_cell_answers_the_example_counts() {
    let root = tempfile::tempdir().expect("create the cache home");
    let bench = generate_example(root.path());
    let emitted: Vec<(String, Option<u64>)> = bench
        .queries
        .iter()
        .map(|q| (q.name.clone(), q.expected))
        .collect();
    let published: Vec<(String, Option<u64>)> = EXAMPLE_COUNTS
        .iter()
        .map(|&(name, count)| (name.to_string(), Some(count)))
        .collect();
    assert_eq!(emitted, published);

    assert_every_cell_answers_expected(root.path(), BENCH_NAME);
}

/// Every rule of the example is joined by `CostBasedJoinOrder`'s search, not
/// its derived fallback: `search` returns `Some` at the default budget (LSQB's
/// largest, `q3`, reaches 284 sets). Read as `prepare` reads a rule, over no
/// statistics, since the reached sets depend on which atoms share a variable.
/// LSQB is committed as a `generator:` block without query text, so the
/// committed-YAML pin (`kermit-algos/tests/cost_based_watdiv_plans.rs`) cannot
/// see it.
#[test]
fn every_lsqb_query_fits_the_join_order_budget() {
    let root = tempfile::tempdir().expect("create the cache home");
    let bench = generate_example(root.path());
    assert_eq!(bench.queries.len(), 4);
    let search = CostBasedJoinOrder::default();
    for query in &bench.queries {
        let parsed: JoinQuery = query
            .query
            .parse()
            .unwrap_or_else(|error| panic!("{}: `{}`: {error}", query.name, query.query));
        let accesses = extract_accesses(&rewrite_placeholders(parsed))
            .unwrap_or_else(|error| panic!("{}: {error:?}", query.name));
        let stats = CatalogStats::default();
        let plan = LexicographicOptimiser.plan(&accesses.query, &stats);
        assert!(
            search.search(&accesses.query, &plan, &stats).is_some(),
            "{}: the join-order search falls back",
            query.name
        );
    }
}
