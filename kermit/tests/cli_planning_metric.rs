//! The opt-in `planning` metric on kermit's own cells: the query parsed from
//! its text and planned again (`kermit::db::plan_query`), with no build and no
//! join. `bench run` and `bench join` take `--metrics planning`; `bench probe`
//! records one planning as a single-run value; `bench ds` has no query and
//! refuses it. A run that does not ask for it reports as before, so `build`,
//! `iteration` and `end_to_end` hold no planning.
//!
//! The workspace's benchmark `plans` reads `e` (a path of four edges) with a
//! constant filter, a join and a query that needs both.

mod common;

use {
    common::cli::{edge_fixture, kermit_bin},
    std::{
        fs,
        process::{Command, Output},
    },
    tempfile::TempDir,
};

/// The workspace and an empty cache directory.
fn workspace() -> (TempDir, TempDir) {
    let workspace = TempDir::new().unwrap();
    let cache = TempDir::new().unwrap();
    let data = workspace.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("e.csv"), "src,dst\n1,2\n2,3\n3,4\n4,5\n").unwrap();
    let benchmarks = workspace.path().join("benchmarks");
    fs::create_dir_all(&benchmarks).unwrap();
    fs::write(
        benchmarks.join("plans.yml"),
        r#"name: plans
description: "the planning metric"
relations:
  - name: e
    path: "data/e.csv"
queries:
  - name: hop
    description: "two hops"
    query: "Q(X, Y, Z) :- e(X, Y), e(Y, Z)."
    expected: 3
  - name: from2
    description: "two hops from a constant"
    query: "Q(Y, Z) :- e(c2, Y), e(Y, Z)."
    expected: 1
"#,
    )
    .unwrap();
    (workspace, cache)
}

/// `kermit bench <Criterion settings> --report-json <report> <args>` in
/// `workspace`. Returns the output and the parsed report array (empty when
/// none was written).
fn kermit(workspace: &TempDir, cache: &TempDir, args: &[&str]) -> (Output, Vec<serde_json::Value>) {
    let report = workspace.path().join("report.json");
    let output = Command::new(kermit_bin())
        .env("RUST_BACKTRACE", "0")
        .env("RUST_LIB_BACKTRACE", "0")
        .env("KERMIT_WORKSPACE", workspace.path())
        .env("XDG_CACHE_HOME", cache.path())
        .env("CRITERION_HOME", workspace.path().join("criterion"))
        .current_dir(workspace.path())
        .args([
            "bench",
            "--sample-size",
            "10",
            "--measurement-time",
            "1",
            "--warm-up-time",
            "1",
            "--report-json",
        ])
        .arg(&report)
        .args(args)
        .output()
        .unwrap();
    let reports = fs::read_to_string(&report)
        .ok()
        .map(|text| serde_json::from_str(&text).unwrap())
        .unwrap_or_default();
    (output, reports)
}

fn stderr(output: &Output) -> String { String::from_utf8_lossy(&output.stderr).into_owned() }

/// The Criterion function ids of `report`, in order.
fn functions(report: &serde_json::Value) -> Vec<String> {
    report["criterion_groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|group| group["function"].as_str().unwrap().to_string())
        .collect()
}

/// The `values` entry of `report` named `function`, if any.
fn value<'r>(report: &'r serde_json::Value, function: &str) -> Option<&'r serde_json::Value> {
    report["values"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["function"] == function)
}

/// Every cell plans every query, under its own trie-level policy and, for the
/// hash index, its join order: one `planning` function per report, after the
/// metrics that build.
#[test]
fn bench_run_times_planning_on_every_cell() {
    let (workspace, cache) = workspace();
    let (output, reports) = kermit(&workspace, &cache, &[
        "run",
        "plans",
        "-i",
        "all",
        "-a",
        "all",
        "--optimiser",
        "cost-based",
        "-m",
        "build",
        "planning",
        "--verify",
    ]);
    let err = stderr(&output);
    assert!(output.status.success(), "{err}");
    assert_eq!(reports.len(), 8, "two queries on four cells");
    for report in &reports {
        assert_eq!(functions(report), ["build", "planning"], "{report}");
        assert_eq!(report["axes"]["verified"], true, "{report}");
        let planning = &report["criterion_groups"][1];
        assert_eq!(planning["metric"], "time");
        assert_eq!(planning["group"], report["criterion_groups"][0]["group"]);
    }
}

/// Without the metric nothing is planned again: the default metrics report as
/// they always did.
#[test]
fn the_default_metrics_time_no_planning() {
    let (workspace, cache) = workspace();
    let (output, reports) = kermit(&workspace, &cache, &[
        "run",
        "plans",
        "-q",
        "hop",
        "-i",
        "tree-trie",
        "-a",
        "leapfrog-triejoin",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(functions(&reports[0]), ["iteration", "build"]);
    assert!(value(&reports[0], "planning").is_none());
}

/// A probe plans each query once, outside Criterion, on every cell.
#[test]
fn a_probe_records_one_planning_as_a_single_run_value() {
    let (workspace, cache) = workspace();
    let (output, reports) = kermit(&workspace, &cache, &[
        "probe", "plans", "-i", "all", "-a", "all",
    ]);
    let err = stderr(&output);
    assert!(output.status.success(), "{err}");
    assert_eq!(reports.len(), 8);
    for report in &reports {
        assert!(functions(report).is_empty(), "{report}");
        let planning = value(report, "planning").expect("a planning value");
        assert_eq!(planning["metric"], "time");
        assert_eq!(planning["estimator"], "single");
        assert!(planning["value"].is_u64(), "{planning}");
    }
    assert!(
        err.lines()
            .any(|line| line.trim_start().starts_with("single run:") && line.contains("planning ")),
        "{err}"
    );
}

#[test]
fn bench_ds_refuses_planning() {
    let output = Command::new(kermit_bin())
        .env("RUST_BACKTRACE", "0")
        .args(["bench", "ds", "--relation"])
        .arg(edge_fixture())
        .args(["--indexstructure", "tree-trie", "-m", "planning"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("bench ds has no query, so it cannot measure planning"),
        "{}",
        stderr(&output)
    );
}
