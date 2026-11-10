//! The one check every generated benchmark's end-to-end test calls: a
//! benchmark generated into a cache directory is run through the binary on
//! every valid (structure, algorithm) cell under every optimiser, and every
//! query must return the count the generator recorded as `expected`.
//!
//! It goes through the binary (`bench probe -i all -a all`), not in-process,
//! because `Execution` is a binary-only module: an in-process test could only
//! list the cells by hand, as the tests this replaces did. A cell added to
//! `Execution`, like an optimiser added to `Optimiser`, reaches every
//! generator's test with no edit. It runs default Layouts only and no
//! engine: Layouts are the join suite's job, engines `engine_oracle.rs`'s.

use {
    super::cli::{kermit_bin, reports_of},
    clap::ValueEnum,
    kermit_algos::Optimiser,
    kermit_bench::BenchmarkDefinition,
    std::{
        collections::BTreeSet,
        fs,
        path::{Path, PathBuf},
        process::Command,
    },
    tempfile::NamedTempFile,
};

/// Kermit's valid (structure, algorithm) cells at default Layouts: `TreeTrie`
/// and `ColumnTrie` under LFTJ, `HashTrie` under Hash Triejoin and `HashIndex`
/// under the binary hash join. A sweep that reports fewer has silently lost a
/// cell, which is the vacuity this hook exists to rule out.
const MIN_CELLS: usize = 4;

/// Where a generator writes benchmark `bench` when `XDG_CACHE_HOME` is
/// `cache_home`: `<cache_home>/kermit/benchmarks/<bench>`, the directory
/// `kermit bench run` reads a cached benchmark from.
pub fn bench_dir(cache_home: &Path, bench: &str) -> PathBuf {
    cache_home.join("kermit").join("benchmarks").join(bench)
}

/// Runs `bench probe <bench> -i all -a all --optimiser <o>` for every
/// optimiser over a generated cache under `cache_home`, and asserts every
/// (query, cell) row was verified against its `expected`.
///
/// Panics, naming the query, when a query of `<cache_home>/kermit/benchmarks/
/// <bench>/benchmark.yml` lacks `expected` (`bench probe` skips verification
/// for it), when the binary fails (a count that differs from `expected`
/// aborts it), and when a report row is unverified or a query lacks a row
/// under some cell. Like the other tests that set `XDG_CACHE_HOME` it runs on
/// Linux only (`dirs` honours the variable only there); elsewhere it checks
/// the YAML and skips the probe with a stderr line.
pub fn assert_every_cell_answers_expected(cache_home: &Path, bench: &str) {
    let yml = bench_dir(cache_home, bench).join("benchmark.yml");
    let text = fs::read_to_string(&yml).unwrap_or_else(|e| panic!("{}: {e}", yml.display()));
    let definition: BenchmarkDefinition =
        serde_yaml::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", yml.display()));
    assert!(!definition.queries.is_empty(), "{bench} has no queries");
    for query in &definition.queries {
        assert!(
            query.expected.is_some(),
            "{bench}: query {} has no `expected`, so `bench probe` would skip verifying it",
            query.name
        );
    }

    if cfg!(not(target_os = "linux")) {
        eprintln!("skipping the bench probe of {bench}: XDG_CACHE_HOME needs Linux");
        return;
    }

    // An empty workspace, so nothing but the cache names a benchmark.
    let workspace = tempfile::tempdir().expect("create the empty workspace");
    fs::create_dir(workspace.path().join("benchmarks")).expect("create benchmarks/");
    let criterion = tempfile::tempdir().expect("create CRITERION_HOME");

    for &optimiser in Optimiser::value_variants() {
        let label = optimiser.axis_value();
        let report = NamedTempFile::new().expect("create the report file");
        let output = Command::new(kermit_bin())
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .env("XDG_CACHE_HOME", cache_home)
            .env("KERMIT_WORKSPACE", workspace.path())
            .env("CRITERION_HOME", criterion.path())
            .arg("bench")
            .arg("--report-json")
            .arg(report.path())
            .args([
                "probe",
                bench,
                "-i",
                "all",
                "-a",
                "all",
                "--optimiser",
                label,
            ])
            .output()
            .expect("failed to execute the kermit binary");
        assert!(
            output.status.success(),
            "{bench} / {label}: bench probe exited with {}:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );

        let mut cells: BTreeSet<(String, String)> = BTreeSet::new();
        let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();
        for row in reports_of(&report) {
            let axes = &row["axes"];
            let field = |key: &str| {
                axes[key]
                    .as_str()
                    .unwrap_or_else(|| panic!("{bench} / {label}: a report row has no `{key}`"))
                    .to_string()
            };
            let (query, data_structure, algorithm) =
                (field("query"), field("data_structure"), field("algorithm"));
            assert_eq!(axes["benchmark"], bench, "{bench} / {label}: {query}");
            assert_eq!(axes["optimiser"], label, "{bench} / {label}: {query}");
            assert!(
                axes["verified"] == true,
                "{bench} / {label}: {query} on {data_structure}/{algorithm} was not verified \
                 against its `expected`"
            );
            cells.insert((data_structure.clone(), algorithm.clone()));
            seen.insert((query, data_structure, algorithm));
        }
        assert!(
            cells.len() >= MIN_CELLS,
            "{bench} / {label}: the probe reported {} (structure, algorithm) cells, fewer than \
             {MIN_CELLS}: {cells:?}",
            cells.len()
        );
        for query in &definition.queries {
            for (data_structure, algorithm) in &cells {
                assert!(
                    seen.contains(&(
                        query.name.clone(),
                        data_structure.clone(),
                        algorithm.clone()
                    )),
                    "{bench} / {label}: no verified row for {} on {data_structure}/{algorithm}",
                    query.name
                );
            }
        }
    }
}
