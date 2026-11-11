//! CLI end-to-end for R-MAT: `bench gen rmat` through the binary, and the
//! declarative `kind: rmat` YAML through `bench run`. It needs no network and
//! no external tool: the data is drawn in-repo.
//!
//! `XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME` point at temp
//! dirs, so the shared cache, the real `benchmarks/` and the workspace's
//! `target/criterion/` are never touched. Linux only, as the other CLI tests
//! that set `XDG_CACHE_HOME` (`dirs` honours it nowhere else).

mod common;

use {
    common::{cli::kermit_bin, generated::assert_every_cell_answers_expected},
    kermit_bench::{cache::sha256_hex, BenchmarkDefinition},
    kermit_ds::read_parquet,
    std::{
        fs,
        path::{Path, PathBuf},
        process::{Command, Output},
    },
    tempfile::TempDir,
};

fn skip_unsupported() -> bool {
    if cfg!(not(target_os = "linux")) {
        eprintln!("skipping cli_rmat_gen test: XDG_CACHE_HOME needs Linux");
        return true;
    }
    false
}

/// Three temp dirs: the cache root, the workspace (with an empty
/// `benchmarks/`) and Criterion's home.
struct Sandbox {
    cache: TempDir,
    workspace: TempDir,
    criterion: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self {
            cache: tempfile::tempdir().unwrap(),
            workspace: tempfile::tempdir().unwrap(),
            criterion: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(sandbox.workspace.path().join("benchmarks")).unwrap();
        sandbox
    }

    /// `<cache>/kermit/benchmarks/<name>`, where the binary keeps a benchmark.
    fn cache_subdir(&self, name: &str) -> PathBuf {
        self.cache.path().join("kermit/benchmarks").join(name)
    }

    /// A `kermit` command inside the sandbox.
    fn kermit(&self) -> Command {
        let mut command = Command::new(kermit_bin());
        command
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .env("XDG_CACHE_HOME", self.cache.path())
            .env("KERMIT_WORKSPACE", self.workspace.path())
            .env("CRITERION_HOME", self.criterion.path())
            .current_dir(self.workspace.path());
        command
    }

    /// `bench gen rmat <args>`; the caller's arguments carry `--tag`.
    fn gen_rmat(&self, args: &[&str]) -> Output {
        self.kermit()
            .args(["bench", "gen", "rmat"])
            .args(args)
            .output()
            .unwrap()
    }

    /// Writes the workspace YAML `benchmarks/<name>.yml`: a `kind: rmat`
    /// generator whose block is `generator_lines` (already indented).
    fn write_spec(&self, name: &str, generator_lines: &str) {
        let yaml = format!(
            "name: {name}\ndescription: declarative R-MAT smoke test\ngenerator:\n  kind: \
             rmat\n{generator_lines}"
        );
        fs::write(
            self.workspace.path().join(format!("benchmarks/{name}.yml")),
            yaml,
        )
        .unwrap();
    }

    /// `bench run <name> -i tree-trie -a leapfrog-triejoin --metrics space
    /// --verify`: generates the cache of a workspace YAML (a miss), then
    /// checks every query's count against its `expected`.
    fn bench_run_verified(&self, name: &str) -> Output {
        self.kermit()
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
            .arg(self.workspace.path().join("report.json"))
            .args(["run", name])
            .args(["-i", "tree-trie", "-a", "leapfrog-triejoin"])
            .args(["--metrics", "space", "--verify"])
            .output()
            .unwrap()
    }
}

/// Everything a process printed.
fn combined(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The `benchmark.yml` a cache subdir holds.
fn cached_definition(dir: &Path) -> BenchmarkDefinition {
    let yaml = fs::read_to_string(dir.join("benchmark.yml")).unwrap();
    serde_yaml::from_str(&yaml).unwrap()
}

/// The queries of `bench`, each with its `expected` (which R-MAT always
/// writes), in file order.
fn queries_with_counts(bench: &BenchmarkDefinition) -> Vec<(String, u64)> {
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

/// The names in `dir`, sorted; empty when it does not exist.
fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// `bench gen rmat --scale 6 --edge-factor 2 --seed 3 --order sorted
/// --queries triangle,path3 --tag t` writes `rmat-6-t`: `benchmark.yml` with
/// the `edge` relation (a `file://` URL and its digest) and the two queries
/// with their counts, `edge.parquet` with 2m rows, and `meta.json` with the
/// spec and the draw. `bench probe` then verifies every cell against it.
#[test]
fn bench_gen_rmat_writes_a_cache() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();
    let generated = sandbox.gen_rmat(&[
        "--scale",
        "6",
        "--edge-factor",
        "2",
        "--seed",
        "3",
        "--order",
        "sorted",
        "--queries",
        "triangle,path3",
        "--tag",
        "t",
    ]);
    let text = combined(&generated);
    assert!(generated.status.success(), "{text}");
    assert!(text.contains("[gen rmat] wrote"), "{text}");
    assert!(text.contains("rmat-6-t"), "{text}");
    assert!(text.contains("relations=1, queries=2"), "{text}");

    let dir = sandbox.cache_subdir("rmat-6-t");
    assert_eq!(file_names(&dir), [
        "benchmark.yml",
        "edge.parquet",
        "meta.json"
    ]);

    let meta = read_json(&dir.join("meta.json"));
    assert_eq!(meta["kind"], "rmat");
    assert_eq!(meta["tag"], "t");
    assert!(
        meta.get("spec_hash").is_none(),
        "an imperative run records no spec hash: {meta}"
    );
    assert_eq!(meta["scale"], 6);
    assert_eq!(meta["edge_factor"], 2);
    assert_eq!(meta["seed"], 3);
    assert_eq!(meta["order"], "sorted");
    assert_eq!(meta["query_count"], 2);
    // The default Graph500 skew, written as the decimals the YAML uses.
    assert_eq!(meta["a"].as_f64(), Some(0.57), "{meta}");
    assert_eq!(meta["b"].as_f64(), Some(0.19), "{meta}");
    assert_eq!(meta["c"].as_f64(), Some(0.19), "{meta}");
    assert_eq!(meta["d"].as_f64(), Some(0.05), "{meta}");

    let bench = cached_definition(&dir);
    let mut names: Vec<String> = queries_with_counts(&bench)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["path3", "triangle"]);
    assert_eq!(bench.relations.len(), 1);
    let edge = &bench.relations[0];
    assert_eq!(edge.name, "edge");
    assert!(
        edge.url
            .as_deref()
            .is_some_and(|url| url.starts_with("file://")),
        "{:?}",
        edge.url
    );
    let parquet = dir.join("edge.parquet");
    assert_eq!(
        edge.sha256.as_deref(),
        Some(sha256_hex(&parquet).unwrap().as_str())
    );
    let (_, tuples) = read_parquet(&parquet).expect("edge.parquet reads back");
    assert_eq!(
        tuples.len(),
        2 * 2 * 64,
        "2m rows at scale 6, edge factor 2"
    );

    assert_every_cell_answers_expected(sandbox.cache.path(), "rmat-6-t");
}

/// A command line with only `--scale` and a YAML with only `scale` make the
/// same benchmark: the flags' defaults are the YAML's, shown by one `meta.json`
/// record and one `edge.parquet` digest, and the YAML's cache (generated by
/// `bench run`, which verifies it) answers its counts. A flag that is given
/// (`--seed 2`) moves the data, so the equality is not vacuous.
#[test]
fn flags_default_to_the_yaml_defaults() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();
    let by_flags = sandbox.gen_rmat(&["--scale", "8", "--tag", "flags"]);
    assert!(by_flags.status.success(), "{}", combined(&by_flags));

    sandbox.write_spec("rmat-yaml", "  scale: 8\n");
    let by_yaml = sandbox.bench_run_verified("rmat-yaml");
    assert!(by_yaml.status.success(), "{}", combined(&by_yaml));

    let flags_dir = sandbox.cache_subdir("rmat-8-flags");
    let yaml_dir = sandbox.cache_subdir("rmat-yaml");
    let flags_meta = read_json(&flags_dir.join("meta.json"));
    let yaml_meta = read_json(&yaml_dir.join("meta.json"));
    assert_eq!(yaml_meta["kind"], "rmat");
    assert!(
        yaml_meta.get("spec_hash").is_some(),
        "a YAML run records its spec hash: {yaml_meta}"
    );
    for key in [
        "scale",
        "edge_factor",
        "a",
        "b",
        "c",
        "d",
        "seed",
        "order",
        "draws",
        "self_loops",
        "duplicates",
        "rounds",
        "vertices_with_edges",
        "max_degree",
        "query_count",
        "relations",
    ] {
        assert!(flags_meta.get(key).is_some(), "meta.json has no `{key}`");
        assert_eq!(flags_meta[key], yaml_meta[key], "meta.json `{key}`");
    }

    // The documented defaults themselves.
    assert_eq!(flags_meta["edge_factor"], 16);
    assert_eq!(flags_meta["seed"], 1);
    assert_eq!(flags_meta["order"], "shuffled");
    assert_eq!(flags_meta["a"].as_f64(), Some(0.57));
    assert_eq!(flags_meta["b"].as_f64(), Some(0.19));
    assert_eq!(flags_meta["c"].as_f64(), Some(0.19));
    assert_eq!(flags_meta["d"].as_f64(), Some(0.05));

    // Both caches hold the four queries, in `SnapQuery::ALL` order, with the
    // same counts.
    let flags_counts = queries_with_counts(&cached_definition(&flags_dir));
    let yaml_counts = queries_with_counts(&cached_definition(&yaml_dir));
    let names: Vec<&str> = flags_counts.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["triangle", "path3", "cycle4", "clique4"]);
    assert_eq!(flags_counts, yaml_counts);

    // A flag that is given reaches the data.
    let other = sandbox.gen_rmat(&["--scale", "8", "--seed", "2", "--tag", "other"]);
    assert!(other.status.success(), "{}", combined(&other));
    let other_meta = read_json(&sandbox.cache_subdir("rmat-8-other").join("meta.json"));
    assert_eq!(other_meta["seed"], 2);
    assert_ne!(other_meta["relations"], flags_meta["relations"]);
}

/// A spec that parses but is invalid is refused by `RmatSpec::validate`
/// before anything is written: exit 1, the message on stderr, no cache
/// directory. Probabilities summing above 1 leave `d` negative; a probability
/// of 0 is below the 0.000001 floor; and an edge factor of 8 at scale 4 wants
/// 128 of the 120 vertex pairs' half.
#[test]
fn an_invalid_spec_exits_1_before_writing() {
    if skip_unsupported() {
        return;
    }
    const FLOOR: &str = "must each be at least 0.000001";
    let cases: [(&[&str], &str, &[&str]); 3] = [
        (
            &[
                "--scale", "8", "--a", "0.5", "--b", "0.3", "--c", "0.3", "--tag", "t",
            ],
            "rmat-8-t",
            &["rmat generator d = ", FLOOR],
        ),
        (&["--scale", "8", "--c", "0", "--tag", "t"], "rmat-8-t", &[
            "rmat generator c = ",
            FLOOR,
        ]),
        (
            &["--scale", "4", "--edge-factor", "8", "--tag", "t"],
            "rmat-4-t",
            &["rmat generator wants 128 edges, more than half of the 120 vertex pairs at scale 4"],
        ),
    ];
    for (args, name, messages) in cases {
        let sandbox = Sandbox::new();
        let output = sandbox.gen_rmat(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
        for message in messages {
            assert!(stderr.contains(message), "{args:?}: {stderr}");
        }
        assert!(
            !sandbox.cache_subdir(name).exists(),
            "{args:?}: a refused spec created its cache directory"
        );
    }
}

/// A probability clap's value parser refuses (more than six decimals, outside
/// [0, 1], not a number) is a usage error, exit 2, naming the flag and the
/// value, before the handler creates anything.
#[test]
fn a_malformed_probability_is_a_usage_error() {
    if skip_unsupported() {
        return;
    }
    let cases: [(&[&str], &str, &str); 3] = [
        (
            &["--a", "0.1234567"],
            "0.1234567",
            "whole number of millionths",
        ),
        (&["--a", "1.5"], "1.5", "outside [0, 1]"),
        (&["--b", "lots"], "lots", "is not a number"),
    ];
    for (flag_and_value, value, message) in cases {
        let sandbox = Sandbox::new();
        let mut args = vec!["--scale", "8", "--tag", "t"];
        args.extend_from_slice(flag_and_value);
        let output = sandbox.gen_rmat(&args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{flag_and_value:?}: {stderr}"
        );
        assert!(
            stderr.contains(flag_and_value[0]) && stderr.contains(value),
            "the error must name the flag and the value: {stderr}"
        );
        assert!(stderr.contains(message), "{flag_and_value:?}: {stderr}");
        assert_eq!(
            fs::read_dir(sandbox.cache.path()).unwrap().count(),
            0,
            "nothing may be written before the flag is validated"
        );
    }
}

/// `--scale` is required and capped at 26, and `--edge-factor` is at least 1:
/// each is a usage error, as `--scale 0` is for the other kinds.
#[test]
fn an_out_of_range_scale_or_edge_factor_is_a_usage_error() {
    if skip_unsupported() {
        return;
    }
    let cases: [(&[&str], &str); 4] = [
        (
            &["--scale", "27", "--tag", "t"],
            "invalid value '27' for '--scale",
        ),
        (
            &["--scale", "0", "--tag", "t"],
            "invalid value '0' for '--scale",
        ),
        (&["--tag", "t"], "--scale"),
        (
            &["--scale", "8", "--edge-factor", "0", "--tag", "t"],
            "--edge-factor",
        ),
    ];
    for (args, flag) in cases {
        let sandbox = Sandbox::new();
        let output = sandbox.gen_rmat(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains(flag), "{args:?}: {stderr}");
        assert_eq!(
            fs::read_dir(sandbox.cache.path()).unwrap().count(),
            0,
            "{args:?}: nothing may be written before the flag is validated"
        );
    }
}
