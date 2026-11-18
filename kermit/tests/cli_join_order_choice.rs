//! CLI tests for `--join-order`: the binary hash join's join order. It is
//! a usage error wherever no hash-index cell runs (as a `--ds-*` flag whose
//! structure `-i` does not select is, #86), it lands in the `join_order`
//! report axis and the `join order` metadata line of the hash-index row only
//! (a report must not name a join order that did not run, #56), and it
//! leads that cell's Criterion group, so two runs that differ only in it do
//! not overwrite each other. Every run is on the committed `triangle`
//! benchmark or the fixtures: no generator, no network.

mod common;

use {
    common::cli::{bench_run, kermit_bin, reports_of},
    std::{
        collections::BTreeSet,
        fs,
        path::PathBuf,
        process::{Command, Output},
    },
    tempfile::{NamedTempFile, TempDir},
};

const NO_HASH_INDEX: &str = "--join-order is only valid with --indexstructure hash-index (or all)";

fn fixtures_dir() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures") }

/// `bench run triangle -m space` plus `extra`: a refusal and an axis need no
/// timing.
fn run_triangle(extra: &[&str]) -> (Output, NamedTempFile) {
    let mut args = vec!["-m", "space"];
    args.extend_from_slice(extra);
    bench_run("triangle", &args)
}

fn stderr_of(output: &Output) -> String { String::from_utf8_lossy(&output.stderr).into_owned() }

/// The one report whose `data_structure` axis is `HashIndex`.
fn hash_index_row(reports: &[serde_json::Value]) -> &serde_json::Value {
    let mut rows = reports
        .iter()
        .filter(|report| report["axes"]["data_structure"] == "HashIndex");
    let row = rows.next().expect("a HashIndex report");
    assert!(rows.next().is_none(), "exactly one HashIndex report");
    row
}

/// The `value` of the report's `metadata` entry labelled `label`.
fn metadata_value<'a>(report: &'a serde_json::Value, label: &str) -> Option<&'a str> {
    report["metadata"]
        .as_array()
        .expect("metadata is an array")
        .iter()
        .find(|entry| entry["label"] == label)
        .map(|entry| entry["value"].as_str().expect("a string value"))
}

/// Runs `bench run triangle -i hash-index -a binary-hash-join -m build` plus
/// `extra` with Criterion and the cache redirected into `tmp`, and returns
/// the parsed report array.
fn timed(tmp: &TempDir, name: &str, extra: &[&str]) -> Vec<serde_json::Value> {
    let report = tmp.path().join(format!("report-{}.json", extra.join("-")));
    let output = Command::new(kermit_bin())
        .env("RUST_BACKTRACE", "0")
        .env("CRITERION_HOME", tmp.path().join("criterion"))
        .env("XDG_CACHE_HOME", tmp.path().join("cache"))
        .args([
            "bench",
            "--name",
            name,
            "--sample-size",
            "10",
            "--measurement-time",
            "1",
            "--warm-up-time",
            "1",
            "--report-json",
        ])
        .arg(&report)
        .args([
            "run",
            "triangle",
            "-i",
            "hash-index",
            "-a",
            "binary-hash-join",
            "-m",
            "build",
        ])
        .args(extra)
        .output()
        .expect("failed to spawn kermit");
    assert!(output.status.success(), "{}", stderr_of(&output));
    serde_json::from_str(&fs::read_to_string(&report).unwrap()).expect("a JSON array")
}

#[test]
fn join_order_is_accepted_with_the_hash_index() {
    let (output, report) = run_triangle(&[
        "-i",
        "hash-index",
        "-a",
        "binary-hash-join",
        "--join-order",
        "cost-based",
    ]);
    assert!(output.status.success(), "{}", stderr_of(&output));
    let reports = reports_of(&report);
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0]["axes"]["data_structure"], "HashIndex");
    assert_eq!(reports[0]["axes"]["join_order"], "cost-based");
    // The axis extends the map.
    assert_eq!(reports[0]["axes"]["algorithm"], "BinaryHashJoin");
}

#[test]
fn join_order_is_refused_without_a_hash_index_cell() {
    for (structure, algorithm) in [
        ("tree-trie", "leapfrog-triejoin"),
        ("column-trie", "leapfrog-triejoin"),
        ("hash-trie", "hash-triejoin"),
    ] {
        let (output, report) =
            run_triangle(&["-i", structure, "-a", algorithm, "--join-order", "derived"]);
        let stderr = stderr_of(&output);
        assert!(!output.status.success(), "{structure}: {stderr}");
        assert!(stderr.contains(NO_HASH_INDEX), "{structure}: {stderr}");
        let text = fs::read_to_string(report.path()).unwrap();
        assert!(text.trim().is_empty(), "{structure}: no report: {text}");
    }
}

#[test]
fn join_order_is_refused_when_the_algorithm_leaves_no_hash_index_cell() {
    for (algorithm, name, order) in [
        ("leapfrog-triejoin", "LeapfrogTriejoin", "derived"),
        ("hash-triejoin", "HashTriejoin", "cost-based"),
    ] {
        let (output, report) = run_triangle(&["-i", "all", "-a", algorithm, "--join-order", order]);
        let stderr = stderr_of(&output);
        assert!(!output.status.success(), "{algorithm}: {stderr}");
        assert!(
            stderr.contains("--join-order applies only to hash-index"),
            "{stderr}"
        );
        assert!(stderr.contains(name), "{stderr}");
        let text = fs::read_to_string(report.path()).unwrap();
        assert!(text.trim().is_empty(), "{algorithm}: no report: {text}");
    }
}

/// In a default build `--engine` fails first with the missing-feature error,
/// and `sweep_cells_refuses_join_order_on_an_engine_only_run` carries the
/// check.
#[cfg(feature = "engine-duckdb")]
#[test]
fn join_order_is_refused_on_an_engine_only_run() {
    let (output, _report) = run_triangle(&["--engine", "duckdb", "--join-order", "derived"]);
    let stderr = stderr_of(&output);
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains("--engine cells take no --ds-* flags or --join-order"),
        "{stderr}"
    );
}

#[test]
fn the_axis_follows_the_optimiser_when_unset() {
    for (optimiser, expected) in [
        ("lexicographic", "derived"),
        ("cardinality", "derived"),
        ("cost-based", "cost-based"),
    ] {
        let (output, report) = run_triangle(&[
            "-i",
            "hash-index",
            "-a",
            "binary-hash-join",
            "--optimiser",
            optimiser,
        ]);
        assert!(output.status.success(), "{}", stderr_of(&output));
        let reports = reports_of(&report);
        let row = hash_index_row(&reports);
        assert_eq!(row["axes"]["join_order"], expected, "{optimiser}");
        assert_eq!(
            metadata_value(row, "join order"),
            Some(expected),
            "{optimiser}"
        );
    }
}

#[test]
fn the_flag_overrides_the_optimisers_default() {
    for (optimiser, order) in [("cost-based", "derived"), ("lexicographic", "cost-based")] {
        let (output, report) = run_triangle(&[
            "-i",
            "hash-index",
            "-a",
            "binary-hash-join",
            "--optimiser",
            optimiser,
            "--join-order",
            order,
        ]);
        assert!(output.status.success(), "{}", stderr_of(&output));
        let reports = reports_of(&report);
        let row = hash_index_row(&reports);
        assert_eq!(row["axes"]["join_order"], order, "{optimiser}");
        assert_eq!(
            metadata_value(row, "join order"),
            Some(order),
            "{optimiser}"
        );
        // The join order changes no other axis.
        assert!(row["axes"].get("plan").is_some(), "{optimiser}");
    }
}

/// The spec's `q2` shape over generated relations (the worked example's
/// sizes of `docs/optimisers/cost-based-join-order.md`: 100 persons, 10,000
/// comments each with one creator, 2,000 of them replying to one of 500
/// posts, 1,000 posts each with one creator), written into `dir`. Under the
/// lexicographic and cost-based variable orders, the derived order starts at
/// `person_knows_person` and the cost-based one at `post_hascreator_person`.
fn q2_fixture(dir: &TempDir) -> (Vec<PathBuf>, PathBuf) {
    let write = |name: &str, header: &str, rows: Vec<(usize, usize)>| -> PathBuf {
        let path = dir.path().join(format!("{name}.csv"));
        let mut text = format!("{header}\n");
        for (a, b) in rows {
            text.push_str(&format!("{a},{b}\n"));
        }
        fs::write(&path, text).unwrap();
        path
    };
    let relations = vec![
        write(
            "person_knows_person",
            "p1,p2",
            (0..1000)
                .map(|i| (i % 100, (i / 100 + 1 + i % 100) % 100))
                .collect(),
        ),
        write(
            "comment_hascreator_person",
            "cm,p",
            (0..10_000).map(|c| (c, c % 100)).collect(),
        ),
        write(
            "comment_replyof_post",
            "cm,po",
            (0..2000).map(|c| (c, c % 500)).collect(),
        ),
        write(
            "post_hascreator_person",
            "po,p",
            (0..1000).map(|po| (po, po % 100)).collect(),
        ),
    ];
    let query = dir.path().join("q2.dl");
    fs::write(
        &query,
        "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), \
         comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).\n",
    )
    .unwrap();
    (relations, query)
}

/// The relations of `report`'s `index` metadata lines, in index (join) order:
/// `#0` is the driver, so this is the join order the query was prepared with.
fn join_order_of(report: &serde_json::Value) -> Vec<&str> {
    report["metadata"]
        .as_array()
        .expect("metadata is an array")
        .iter()
        .filter(|entry| entry["label"] == "index")
        .map(|entry| {
            entry["value"]
                .as_str()
                .and_then(|line| line.split_whitespace().nth(1))
                .expect("an index line names its relation")
        })
        .collect()
}

/// `--join-order` chooses the order the query is prepared with, whatever the
/// optimiser: on `q2`, where the two orders differ, `--optimiser cost-based
/// --join-order derived` prepares the derived order and `--optimiser
/// lexicographic --join-order cost-based` the cost-based one, so the flag is
/// shown to reach `prepare` and not only the axis.
#[test]
fn the_flag_chooses_the_prepared_join_order() {
    // The derived rule reads the variable order: the lexicographic one binds
    // P1, P2, Cm, Po, the cost-based one P2, P1, Po, Cm.
    const DERIVED_LEXICOGRAPHIC: [&str; 4] = [
        "person_knows_person",
        "comment_hascreator_person",
        "comment_replyof_post",
        "post_hascreator_person",
    ];
    const DERIVED_COST_BASED: [&str; 4] = [
        "person_knows_person",
        "post_hascreator_person",
        "comment_hascreator_person",
        "comment_replyof_post",
    ];
    const SEARCHED: [&str; 4] = [
        "post_hascreator_person",
        "comment_replyof_post",
        "comment_hascreator_person",
        "person_knows_person",
    ];
    let tmp = TempDir::new().unwrap();
    let (relations, query) = q2_fixture(&tmp);
    let order_under = |extra: &[&str]| -> Vec<String> {
        let report = NamedTempFile::new().unwrap();
        let output = Command::new(kermit_bin())
            .env("RUST_BACKTRACE", "0")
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
            .arg(report.path())
            .args(["join", "--relations"])
            .args(&relations)
            .arg("--query")
            .arg(&query)
            .args(["-a", "binary-hash-join", "-i", "hash-index", "-m", "space"])
            .args(extra)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", stderr_of(&output));
        let reports = reports_of(&report);
        join_order_of(hash_index_row(&reports))
            .into_iter()
            .map(str::to_string)
            .collect()
    };
    for (extra, want) in [
        (
            vec!["--optimiser", "cost-based", "--join-order", "derived"],
            DERIVED_COST_BASED,
        ),
        (vec!["--optimiser", "cost-based"], SEARCHED),
        (
            vec!["--optimiser", "cost-based", "--join-order", "cost-based"],
            SEARCHED,
        ),
        (vec!["--optimiser", "lexicographic"], DERIVED_LEXICOGRAPHIC),
        (
            vec!["--optimiser", "lexicographic", "--join-order", "cost-based"],
            SEARCHED,
        ),
    ] {
        assert_eq!(order_under(&extra), want, "{extra:?}");
    }
}

#[test]
fn only_hash_index_rows_carry_the_axis() {
    let (output, report) = run_triangle(&["-i", "all", "-a", "all", "--optimiser", "cost-based"]);
    assert!(output.status.success(), "{}", stderr_of(&output));
    let reports = reports_of(&report);
    assert_eq!(reports.len(), 4);
    let row = hash_index_row(&reports);
    assert_eq!(row["axes"]["join_order"], "cost-based");
    assert_eq!(metadata_value(row, "join order"), Some("cost-based"));
    let others: Vec<_> = reports
        .iter()
        .filter(|report| report["axes"]["data_structure"] != "HashIndex")
        .collect();
    let structures: BTreeSet<_> = others
        .iter()
        .map(|report| report["axes"]["data_structure"].as_str().unwrap())
        .collect();
    assert_eq!(
        structures,
        BTreeSet::from(["TreeTrie", "ColumnTrie", "HashTrie"])
    );
    for report in others {
        assert!(report["axes"].get("join_order").is_none(), "{report}");
        assert_eq!(metadata_value(report, "join order"), None, "{report}");
    }
}

/// The cells themselves are told apart here (`order-groups/triangle/triangle/`
/// is 30 bytes, under 64), so Criterion's 64-byte truncation of the on-disk
/// directory keeps the join order; a `--name` that pushes that prefix to 64
/// bytes or more makes every cell of one query share a directory, which the
/// sweep's clash check refuses, join order or not.
#[test]
fn the_join_order_separates_criterion_groups() {
    let tmp = TempDir::new().unwrap();
    let groups = |reports: &[serde_json::Value]| -> BTreeSet<String> {
        let row = hash_index_row(reports);
        let groups: BTreeSet<String> = row["criterion_groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|group| group["group"].as_str().unwrap().to_string())
            .collect();
        assert!(!groups.is_empty());
        groups
    };
    let derived = groups(&timed(&tmp, "order-groups", &["--join-order", "derived"]));
    let cost_based = groups(&timed(&tmp, "order-groups", &[
        "--join-order",
        "cost-based",
    ]));
    assert!(
        derived
            .iter()
            .all(|group| group.ends_with("/derived/HashIndex/BinaryHashJoin")),
        "{derived:?}"
    );
    assert!(
        cost_based
            .iter()
            .all(|group| group.ends_with("/cost-based/HashIndex/BinaryHashJoin")),
        "{cost_based:?}"
    );
    assert!(derived.is_disjoint(&cost_based));
}

/// `kermit join` and `bench join` on the edge fixture's path query.
fn join_command(bench: bool, extra: &[&str]) -> (Command, Option<NamedTempFile>) {
    let report = bench.then(|| NamedTempFile::new().unwrap());
    let mut command = Command::new(kermit_bin());
    command.env("RUST_BACKTRACE", "0");
    if let Some(report) = &report {
        command.args([
            "bench",
            "--sample-size",
            "10",
            "--measurement-time",
            "1",
            "--warm-up-time",
            "1",
            "--report-json",
        ]);
        command.arg(report.path());
    }
    command
        .args(["join", "--relations"])
        .arg(fixtures_dir().join("edge.csv"))
        .arg("--query")
        .arg(fixtures_dir().join("path_query.dl"))
        .args(extra);
    (command, report)
}

#[test]
fn join_order_is_checked_on_kermit_join_and_bench_join() {
    for bench in [false, true] {
        let (mut command, _report) = join_command(bench, &[
            "-a",
            "leapfrog-triejoin",
            "-i",
            "tree-trie",
            "--join-order",
            "derived",
        ]);
        let output = command.output().unwrap();
        let stderr = stderr_of(&output);
        assert!(!output.status.success(), "bench={bench}: {stderr}");
        assert!(
            stderr.contains("--join-order is only valid with --indexstructure hash-index"),
            "bench={bench}: {stderr}"
        );
        assert!(output.stdout.is_empty(), "bench={bench}: no CSV rows");
    }

    let rows = |order: &str| -> Vec<String> {
        let (mut command, _) = join_command(false, &[
            "-a",
            "binary-hash-join",
            "-i",
            "hash-index",
            "--join-order",
            order,
        ]);
        let output = command.output().unwrap();
        assert!(output.status.success(), "{}", stderr_of(&output));
        let mut lines: Vec<String> = String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect();
        lines.sort();
        lines
    };
    let derived = rows("derived");
    assert!(derived.len() > 1, "the fixture query must return rows");
    assert_eq!(rows("cost-based"), derived);

    let (mut command, report) = join_command(true, &[
        "-a",
        "binary-hash-join",
        "-i",
        "hash-index",
        "--join-order",
        "cost-based",
    ]);
    let output = command.output().unwrap();
    assert!(output.status.success(), "{}", stderr_of(&output));
    let reports = reports_of(&report.unwrap());
    assert_eq!(reports[0]["axes"]["join_order"], "cost-based");
}
