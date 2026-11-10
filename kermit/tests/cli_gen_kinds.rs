//! Decision 9 of the generated-benchmark recipe: `materialize` runs a kind's
//! `preflight` before `--force` removes a drifted cache, so a missing tool
//! leaves the cache as it was. A workspace YAML declares the benchmark, and a
//! cache under `XDG_CACHE_HOME` holds a `meta.json` whose `spec_hash` is not
//! the YAML's. `bench run --force` with `KERMIT_LUBM_JAR` (then
//! `KERMIT_WATDIV_BIN`) set to a path that does not exist fails in
//! `preflight`; neither test needs Java or the WatDiv binary.
//!
//! Linux only, as the other tests that set `XDG_CACHE_HOME`.

mod common;

use {
    common::cli::kermit_bin,
    std::{
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
        process::{Command, Output},
    },
    tempfile::TempDir,
};

fn skip_unsupported() -> bool {
    if cfg!(not(target_os = "linux")) {
        eprintln!("skipping cli_gen_kinds test: XDG_CACHE_HOME needs Linux");
        return true;
    }
    false
}

/// A directory's files by path relative to it (`Some(bytes)`), and its
/// subdirectories (`None`).
type Snapshot = BTreeMap<PathBuf, Option<Vec<u8>>>;

fn snapshot(root: &Path) -> Snapshot {
    fn walk(root: &Path, dir: &Path, out: &mut Snapshot) {
        let entries = fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{} is gone or unreadable: {e}", dir.display()));
        for entry in entries {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if path.is_dir() {
                out.insert(relative, None);
                walk(root, &path, out);
            } else {
                out.insert(relative, Some(fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Snapshot::new();
    walk(root, root, &mut out);
    out
}

/// A workspace with `benchmarks/<name>.yml` (a `kind: <kind>` generator at
/// scale 1) and a cache for `<name>` that records a spec hash the YAML does
/// not have.
struct Sandbox {
    workspace: TempDir,
    cache_home: TempDir,
    name: String,
    kind: String,
}

impl Sandbox {
    fn new(name: &str, kind: &str) -> Self {
        let workspace = TempDir::new().unwrap();
        let cache_home = TempDir::new().unwrap();
        let benchmarks = workspace.path().join("benchmarks");
        fs::create_dir_all(&benchmarks).unwrap();
        fs::write(
            benchmarks.join(format!("{name}.yml")),
            format!(
                "name: {name}\ndescription: a drifted generated cache\ngenerator:\n  kind: \
                 {kind}\n  scale: 1\n"
            ),
        )
        .unwrap();
        let sandbox = Self {
            workspace,
            cache_home,
            name: name.to_string(),
            kind: kind.to_string(),
        };
        let cache = sandbox.cache();
        fs::create_dir_all(cache.join("partitions")).unwrap();
        fs::write(
            cache.join("meta.json"),
            format!(
                "{{\"schema_version\": 4, \"kind\": \"{kind}\", \"spec_hash\": \
                 \"a-hash-the-yaml-does-not-have\"}}"
            ),
        )
        .unwrap();
        fs::write(cache.join("dict.parquet"), b"stand-in dictionary bytes").unwrap();
        fs::write(
            cache.join("partitions/p0.parquet"),
            b"\x00\x01\x02 stand-in partition",
        )
        .unwrap();
        sandbox
    }

    /// `<XDG_CACHE_HOME>/kermit/benchmarks/<name>`, where `bench run` looks.
    fn cache(&self) -> PathBuf { common::generated::bench_dir(self.cache_home.path(), &self.name) }

    /// `bench run <name> -i tree-trie -a leapfrog-triejoin <extra>` with the
    /// tool variable `tool_variable` set to a path that does not exist.
    fn bench_run(&self, tool_variable: &str, extra: &[&str]) -> Output {
        let work = self.workspace.path();
        Command::new(kermit_bin())
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .env("KERMIT_WORKSPACE", work)
            .env("XDG_CACHE_HOME", self.cache_home.path())
            .env("CRITERION_HOME", work.join("criterion"))
            .env_remove("KERMIT_LUBM_JAR")
            .env_remove("KERMIT_WATDIV_BIN")
            .env_remove("KERMIT_NO_BWRAP")
            .env(tool_variable, "/nonexistent")
            .current_dir(work)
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
            .arg(work.join("report.json"))
            .args([
                "run",
                &self.name,
                "-i",
                "tree-trie",
                "-a",
                "leapfrog-triejoin",
            ])
            .args(extra)
            .output()
            .unwrap()
    }

    /// Without `--force` the run refuses the cache as drifted; with it and a
    /// tool that is missing the run fails in `preflight`. Both leave the
    /// cache byte-identical, and the second's message names each of
    /// `mentions`.
    fn assert_force_keeps_the_drifted_cache(&self, tool_variable: &str, mentions: &[&str]) {
        let before = snapshot(&self.cache());
        assert!(
            before.len() >= 4,
            "the fixture cache is meant to hold meta.json, dict.parquet, partitions/ and its \
             file: {before:?}"
        );

        let plain = self.bench_run(tool_variable, &[]);
        let stderr = String::from_utf8_lossy(&plain.stderr).into_owned();
        assert_eq!(plain.status.code(), Some(1), "stderr: {stderr}");
        assert!(
            stderr.contains(&format!("spec drift for benchmark '{}'", self.name)),
            "the fixture cache must read as drift, or the --force run below proves nothing: \
             {stderr}"
        );
        assert_eq!(
            snapshot(&self.cache()),
            before,
            "a refused run changed the cache"
        );

        let forced = self.bench_run(tool_variable, &["--force"]);
        let stderr = String::from_utf8_lossy(&forced.stderr).into_owned();
        assert_eq!(forced.status.code(), Some(1), "stderr: {stderr}");
        assert!(
            stderr.contains("/nonexistent"),
            "the {} preflight error should name the path `{tool_variable}` set, or `materialize` \
             ignored the variable: {stderr}",
            self.kind
        );
        for mention in mentions {
            assert!(
                stderr.contains(mention),
                "the {} preflight error should name `{mention}`: {stderr}",
                self.kind
            );
        }
        assert_eq!(
            snapshot(&self.cache()),
            before,
            "`--force` with a missing tool must keep the drifted cache (stderr: {stderr})"
        );
    }
}

#[test]
fn force_with_a_missing_lubm_jar_keeps_the_drifted_cache() {
    if skip_unsupported() {
        return;
    }
    Sandbox::new("lubm-drifted", "lubm")
        .assert_force_keeps_the_drifted_cache("KERMIT_LUBM_JAR", &["KERMIT_LUBM_JAR"]);
}

#[test]
fn force_with_a_missing_watdiv_binary_keeps_the_drifted_cache() {
    if skip_unsupported() {
        return;
    }
    Sandbox::new("watdiv-drifted", "watdiv").assert_force_keeps_the_drifted_cache(
        "KERMIT_WATDIV_BIN",
        &["--watdiv-bin", "KERMIT_WATDIV_BIN"],
    );
}
