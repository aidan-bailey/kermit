//! Materialization layer for declarative `generator:` benchmark YAMLs.
//!
//! When `bench run <name>` resolves a [`BenchmarkDefinition`] whose
//! `generator` field is `Some`, the binary is responsible for producing the
//! relation parquets and Datalog queries on demand. The static YAMLs already
//! work end-to-end; the generator-driven path threads through here.
//!
//! Cache layout (per benchmark `<name>`):
//!
//! ```text
//! ~/.cache/kermit/benchmarks/<name>/
//!   meta.json        # PipelineMeta, LubmMeta or GeneratedMeta, with spec_hash field
//!   benchmark.yml    # BenchmarkDefinition with file:// URLs
//!   <pred>.parquet × N
//!   ...
//! ```
//!
//! On a cache hit (matching `spec_hash`), [`materialize`] loads the
//! cache-side `benchmark.yml` and returns it. On drift it errors with
//! [`BenchError::SpecDrift`] unless `force` is set, in which case the
//! cache subdir is wiped (through the kind's `clear`, after its preflight has
//! passed) and the pipeline re-runs. A cache whose spec matches
//! but whose pipeline has since changed its output for that spec
//! ([`MetaHeader::outdated_reason`], e.g. LUBM before issue #74) is handled
//! the same way, with [`BenchError::OutdatedCache`].

use {
    crate::kinds::{tools_from_env, BenchmarkKind, H2o},
    anyhow::Context,
    kermit_bench::{
        BenchError, BenchmarkDefinition, GeneratorSpec, JobSpec, LubmSpec, SnapGraph, SnapQuery,
        SnapSpec, WatdivBasicSpec, WatdivSpec, WatdivStressSpec,
    },
    kermit_generate::{
        job::{duckdb::Duckdb, raw, JobGenerator},
        snap::{SnapGenerator, SnapSource},
    },
    kermit_rdf::generator::{MetaHeader, Target},
    std::{
        fs,
        path::{Path, PathBuf},
        sync::OnceLock,
    },
};

/// Sentinel placeholder used in [`BenchError::SpecDrift::actual_hash`] when
/// a legacy `meta.json` (schema_version=1) has no `spec_hash` field.
const MISSING_SPEC_HASH: &str = "<missing>";

/// How to get past a drifted or outdated cache.
const REGENERATE_HINT: &str =
    "re-run with `bench run --force <name>` to regenerate, or delete the cache subdir manually";

/// How to get past an outdated cache that no workspace spec can rebuild.
const REGENERATE_BY_HAND_HINT: &str =
    "no workspace YAML declares its generator, so `--force` cannot rebuild it: re-run the `bench \
     gen` command that made it (its parameters are in meta.json), restore the YAML that declared \
     it and use `bench run --force <name>`, or delete the cache subdir";

/// Classification of a cache subdir's `meta.json` against the
/// freshly-computed `spec_hash`.
enum CacheState {
    /// `meta.json` exists and its `spec_hash` matches — reuse the cache.
    Hit,
    /// `meta.json` exists but its `spec_hash` does not match (or is
    /// missing, which we treat as legacy drift). Carries the cached value
    /// for diagnostic reporting.
    Drift(Option<String>),
    /// The `spec_hash` matches, but the cache was written by a pipeline that
    /// encoded this spec differently. Carries the reason.
    Outdated(&'static str),
    /// No `meta.json` — first generation, or the cache was cleaned.
    Miss,
}

/// Reads the cached `meta.json` (if any) and classifies it relative to the
/// expected `spec_hash` for the current `GeneratorSpec`.
fn classify_cache(meta_path: &Path, expected_hash: &str) -> Result<CacheState, BenchError> {
    if !meta_path.exists() {
        return Ok(CacheState::Miss);
    }
    let header = read_meta_header(meta_path)?;
    if header.spec_hash.as_deref() != Some(expected_hash) {
        return Ok(CacheState::Drift(header.spec_hash));
    }
    match header.outdated_reason() {
        | Some(reason) => Ok(CacheState::Outdated(reason)),
        | None => Ok(CacheState::Hit),
    }
}

/// Environment variable that pins the workspace root, bypassing the
/// walk-up. Useful for tests and for running an installed binary against a
/// checkout that is not the current directory.
const WORKSPACE_ENV: &str = "KERMIT_WORKSPACE";

/// Resolves the workspace root at runtime.
///
/// Order: the [`WORKSPACE_ENV`] override if set and non-empty; otherwise
/// the nearest ancestor of the current directory (inclusive) whose
/// `Cargo.toml` declares a `[workspace]` table; otherwise the compile-time
/// parent of `CARGO_MANIFEST_DIR`, announced on stderr because it means the
/// binary is reading `benchmarks/` from the tree it was built in rather
/// than the one it is running in. Resolved once per process and cached, so
/// the fallback note prints at most once.
pub(crate) fn workspace_root() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let compile_time = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("kermit crate must be inside workspace")
            .to_path_buf();
        let cwd = std::env::current_dir().unwrap_or_else(|_| compile_time.clone());
        let env_override = std::env::var(WORKSPACE_ENV).ok();
        let (resolved, source) =
            resolve_workspace_root(env_override.as_deref(), &cwd, &compile_time);
        if source == RootSource::CompileTime {
            eprintln!(
                "kermit: no workspace Cargo.toml above {}; using compile-time root {}",
                cwd.display(),
                compile_time.display()
            );
        }
        resolved
    })
    .clone()
}

/// Which rule of [`resolve_workspace_root`] produced the root. Reported so
/// [`workspace_root`] can warn only when the compile-time path was used.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum RootSource {
    /// [`WORKSPACE_ENV`] was set and non-empty.
    Env,
    /// A `Cargo.toml` with a `[workspace]` table was found above `cwd`.
    WalkUp,
    /// Neither applied; the compile-time parent of `CARGO_MANIFEST_DIR`.
    CompileTime,
}

/// Pure resolution used by [`workspace_root`]: `env_override` is the raw
/// [`WORKSPACE_ENV`] value, `cwd` the directory to walk up from, and
/// `fallback` the compile-time root. Takes its inputs as arguments so it
/// can be tested without touching the process environment or directory.
fn resolve_workspace_root(
    env_override: Option<&str>, cwd: &Path, fallback: &Path,
) -> (PathBuf, RootSource) {
    if let Some(explicit) = env_override.filter(|s| !s.is_empty()) {
        return (PathBuf::from(explicit), RootSource::Env);
    }
    match find_workspace_manifest(cwd) {
        | Some(root) => (root, RootSource::WalkUp),
        | None => (fallback.to_path_buf(), RootSource::CompileTime),
    }
}

/// Walks up from `start` (inclusive) and returns the first directory whose
/// `Cargo.toml` contains a `[workspace]` table header. A substring test is
/// enough here: a member crate's manifest has no such header, and a
/// manifest that only mentions `[workspace]` in a comment is not worth a
/// TOML dependency.
fn find_workspace_manifest(start: &Path) -> Option<PathBuf> {
    start.ancestors().find_map(|dir| {
        let manifest = dir.join("Cargo.toml");
        // An unreadable Cargo.toml (missing, permissions, non-UTF8) is
        // deliberately treated as "no match, keep walking" via `.ok()?`.
        let text = fs::read_to_string(&manifest).ok()?;
        text.contains("[workspace]").then(|| dir.to_path_buf())
    })
}

/// Path to the vendored watdiv source root
/// (`kermit-rdf/vendor/watdiv`). The binary lives at
/// `bin/Release/watdiv` underneath; vendor data files live in `files/`.
pub(crate) fn vendored_watdiv_root() -> PathBuf {
    workspace_root().join("kermit-rdf/vendor/watdiv")
}

/// Path to the vendored LUBM-UBA jar.
pub(crate) fn vendored_lubm_jar() -> PathBuf {
    workspace_root().join("kermit-rdf/vendor/lubm-uba/lubm-uba.jar")
}

/// Resolves the cache subdir for a generator-driven benchmark and either
/// re-uses it (cache hit), errors with [`BenchError::SpecDrift`] (drift,
/// `!force`), or regenerates it under `force`: the kind's `clear` removes the
/// drifted or outdated cache, after the kind's preflight has passed.
///
/// For a static benchmark (`def.generator.is_none()`), returns `def`
/// unchanged so the caller's existing fetch path takes over — unless it is a
/// generated cache with no workspace spec (an imperative `bench gen` output)
/// whose encoding is outdated, which errors whatever `force` says, since there
/// is no spec to regenerate it from.
pub fn materialize(
    def: BenchmarkDefinition, cache_root: &Path, force: bool,
) -> Result<BenchmarkDefinition, BenchError> {
    let cache_subdir = cache_root.join(&def.name);
    let meta_path = cache_subdir.join("meta.json");
    let Some(spec) = def.generator.as_ref() else {
        // Discovery treats a cache-side `meta.json` only as a marker, so one
        // that is not a generator header is not this check's business.
        let header = MetaHeader::read(&cache_subdir).ok();
        if let Some(reason) = header.and_then(|h| h.outdated_reason()) {
            return Err(BenchError::OutdatedCache {
                name: def.name.clone(),
                reason: reason.to_string(),
                hint: REGENERATE_BY_HAND_HINT.to_string(),
            });
        }
        return Ok(def);
    };
    let yml_path = cache_subdir.join("benchmark.yml");
    let expected_hash = spec.spec_hash();

    let remove_first = match classify_cache(&meta_path, &expected_hash)? {
        | CacheState::Hit => return load_cached_yaml(&yml_path),
        | CacheState::Drift(actual) if !force => {
            return Err(BenchError::SpecDrift {
                name: def.name.clone(),
                expected_hash,
                actual_hash: actual.unwrap_or_else(|| MISSING_SPEC_HASH.to_string()),
                hint: REGENERATE_HINT.to_string(),
            });
        },
        | CacheState::Outdated(reason) if !force => {
            return Err(BenchError::OutdatedCache {
                name: def.name.clone(),
                reason: reason.to_string(),
                hint: REGENERATE_HINT.to_string(),
            });
        },
        | CacheState::Drift(_) | CacheState::Outdated(_) => true,
        | CacheState::Miss => false,
    };

    // The drifted or outdated cache is removed by `clear`, which every kind
    // calls only after its `preflight` has passed, so a host that cannot run
    // the generator (no jar, no binary) keeps the cache it had.
    let clear = || -> std::io::Result<()> {
        if remove_first && cache_subdir.exists() {
            fs::remove_dir_all(&cache_subdir)?;
        }
        fs::create_dir_all(&cache_subdir)
    };
    dispatch(spec, &clear, &def.name, &cache_subdir, &expected_hash).map_err(|e| {
        generator_failed(
            &def.name,
            &e.context(format!("the {} generator", kind_name(spec))),
        )
    })?;
    load_cached_yaml(&yml_path)
}

/// The error for a generator that failed while materializing `name`.
///
/// The reason formats `err` with the alternate flag, which prints the whole
/// `anyhow` context chain (`outer: inner`); the plain format would print only
/// the outermost layer, and the `kermit-generate` arms put "what failed" in
/// the layers beneath it.
fn generator_failed(name: &str, err: &anyhow::Error) -> BenchError {
    BenchError::Invalid {
        name: name.to_string(),
        reason: format!("generator pipeline failed: {err:#}"),
    }
}

/// Loads a `benchmark.yml` from a cache subdir and validates it.
fn load_cached_yaml(yml_path: &Path) -> Result<BenchmarkDefinition, BenchError> {
    let contents = fs::read_to_string(yml_path)?;
    let def: BenchmarkDefinition =
        serde_yaml::from_str(&contents).map_err(|source| BenchError::Yaml {
            path: yml_path.to_path_buf(),
            source,
        })?;
    def.validate()?;
    Ok(def)
}

/// Reads the kind-agnostic header of a `meta.json` produced by any
/// `kermit-rdf` generator. Its `spec_hash` is `None` for legacy
/// (schema_version=1) meta files that pre-date the field.
fn read_meta_header(meta_path: &Path) -> Result<MetaHeader, BenchError> {
    let out_dir = meta_path.parent().unwrap_or(meta_path);
    MetaHeader::read(out_dir).map_err(|e| BenchError::Invalid {
        name: meta_path.display().to_string(),
        reason: format!("failed to parse meta.json: {e}"),
    })
}

/// Routes a `GeneratorSpec` to its kind, passing `spec_hash` through so it
/// lands in the produced `meta.json`. `clear` removes a drifted or outdated
/// cache when `materialize` decided to regenerate one (if it exists), then
/// creates `out_dir`; a kind on the kind layer calls it after its
/// `preflight`, an arm not yet moved calls it first and then its old
/// `run_<kind>`.
fn dispatch(
    spec: &GeneratorSpec, clear: &dyn Fn() -> std::io::Result<()>, bench_name: &str,
    out_dir: &Path, spec_hash: &str,
) -> anyhow::Result<()> {
    match spec {
        | GeneratorSpec::Watdiv(WatdivSpec {
            scale,
            stress,
        }) => {
            clear()?;
            run_watdiv(*scale, stress, bench_name, out_dir, spec_hash)
        },
        | GeneratorSpec::WatdivBasic(WatdivBasicSpec {
            scale,
        }) => {
            clear()?;
            run_watdiv_basic(*scale, bench_name, out_dir, spec_hash)
        },
        | GeneratorSpec::Lubm(LubmSpec {
            scale,
            seed,
            threads,
            start_index,
            ontology,
            queries,
        }) => {
            clear()?;
            run_lubm(
                *scale,
                *seed,
                *threads,
                *start_index,
                ontology,
                queries.as_deref(),
                bench_name,
                out_dir,
                spec_hash,
            )
        },
        | GeneratorSpec::Snap(SnapSpec {
            graph,
            url,
            sha256,
            queries,
        }) => {
            clear()?;
            run_snap(
                *graph,
                url.as_deref(),
                sha256.as_deref(),
                queries.as_deref(),
                bench_name,
                out_dir,
                spec_hash,
            )
        },
        | GeneratorSpec::H2o(spec) => {
            regenerate::<H2o>(spec, clear, bench_name, out_dir, spec_hash)
        },
        | GeneratorSpec::Job(JobSpec {
            template,
        }) => {
            clear()?;
            run_job(*template, bench_name, out_dir, spec_hash)
        },
    }
}

/// Regenerates one kind's cache into `out_dir` for a workspace YAML's spec:
/// reads the kind's tools from the environment, runs its `preflight`, then
/// `clear` (which removes a drifted or outdated cache and creates `out_dir`),
/// then generates with the spec hash and the benchmark's name as the tag. A
/// preflight failure leaves whatever cache there was.
fn regenerate<K: BenchmarkKind>(
    spec: &K::Spec, clear: &dyn Fn() -> std::io::Result<()>, bench_name: &str, out_dir: &Path,
    spec_hash: &str,
) -> anyhow::Result<()> {
    let ready = K::preflight(spec, tools_from_env::<K::Tools>()?)?;
    clear().context("failed to prepare the cache directory")?;
    K::generate(spec, &ready, Target {
        out_dir,
        bench_name,
        tag: bench_name,
        spec_hash: Some(spec_hash),
    })?;
    Ok(())
}

/// The YAML `kind` of a spec: the `KIND` of the kind that generates it. Every
/// arm is named, so a new `GeneratorSpec` variant fails to compile here.
pub(crate) fn kind_name(spec: &GeneratorSpec) -> &'static str {
    match spec {
        | GeneratorSpec::Watdiv {
            ..
        } => "watdiv",
        | GeneratorSpec::WatdivBasic {
            ..
        } => "watdiv-basic",
        | GeneratorSpec::Lubm {
            ..
        } => "lubm",
        | GeneratorSpec::Snap {
            ..
        } => "snap",
        | GeneratorSpec::H2o(_) => H2o::KIND,
        | GeneratorSpec::Job {
            ..
        } => "job",
    }
}

fn run_watdiv(
    scale: u32, stress: &WatdivStressSpec, bench_name: &str, out_dir: &Path, spec_hash: &str,
) -> anyhow::Result<()> {
    let vendor = vendored_watdiv_root();
    let bin = std::env::var_os("KERMIT_WATDIV_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| vendor.join("bin/Release/watdiv"));
    if !bin.exists() {
        anyhow::bail!("watdiv binary not found at {bin:?}");
    }
    let driver_stress = kermit_rdf::driver::StressParams {
        max_query_size: stress.max_query_size,
        query_count: stress.query_count,
        constants_per_query: stress.constants_per_query,
        allow_join_vertex: stress.allow_join_vertex,
    };
    let inputs = kermit_rdf::pipeline::PipelineInputs {
        driver: kermit_rdf::driver::DriverInputs {
            watdiv_bin: &bin,
            vendor_files: &vendor.join("files"),
            model_file: &vendor.join("MODEL.txt"),
            scale,
            stress: driver_stress,
            query_count_per_template: stress.query_count,
            use_bwrap: std::env::var_os("KERMIT_NO_BWRAP").is_none(),
        },
        out_dir,
        bench_name,
        tag: bench_name,
        spec_hash: Some(spec_hash),
    };
    kermit_rdf::pipeline::run_pipeline(&inputs)
        .map_err(|e| anyhow::anyhow!("watdiv pipeline failed: {e}"))?;
    Ok(())
}

fn run_watdiv_basic(
    scale: u32, bench_name: &str, out_dir: &Path, spec_hash: &str,
) -> anyhow::Result<()> {
    let vendor = vendored_watdiv_root();
    let bin = std::env::var_os("KERMIT_WATDIV_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| vendor.join("bin/Release/watdiv"));
    if !bin.exists() {
        anyhow::bail!("watdiv binary not found at {bin:?}");
    }
    let testsuite = vendor.join("testsuite");
    let inputs = kermit_rdf::pipeline::PipelineInputs {
        driver: kermit_rdf::driver::DriverInputs {
            watdiv_bin: &bin,
            vendor_files: &vendor.join("files"),
            model_file: &vendor.join("MODEL.txt"),
            scale,
            // Basic templates ignore stress params; defaults are recorded in
            // meta.json only for provenance.
            stress: kermit_rdf::driver::StressParams::default(),
            // One concrete query per template -> the 20 canonical L/S/F/C
            // queries.
            query_count_per_template: 1,
            use_bwrap: std::env::var_os("KERMIT_NO_BWRAP").is_none(),
        },
        out_dir,
        bench_name,
        tag: bench_name,
        spec_hash: Some(spec_hash),
    };
    kermit_rdf::pipeline::run_basic_pipeline(&inputs, &testsuite)
        .map_err(|e| anyhow::anyhow!("watdiv basic pipeline failed: {e}"))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_lubm(
    scale: u32, seed: u32, threads: u32, start_index: u32, ontology: &str,
    query_subset: Option<&[String]>, bench_name: &str, out_dir: &Path, spec_hash: &str,
) -> anyhow::Result<()> {
    let jar = std::env::var_os("KERMIT_LUBM_JAR")
        .map(PathBuf::from)
        .unwrap_or_else(vendored_lubm_jar);
    if !jar.exists() {
        anyhow::bail!(
            "LUBM-UBA jar not found at {jar:?}; build with `mvn package` in lubm-uba-rs and copy \
             to kermit-rdf/vendor/lubm-uba/, or override with KERMIT_LUBM_JAR"
        );
    }
    let all_queries = kermit_rdf::lubm::queries::lubm_query_specs(
        kermit_rdf::lubm::queries::lubm_reference_applies(scale, seed, start_index),
    );
    let queries: Vec<kermit_rdf::lubm::pipeline::LubmQuerySpec> = match query_subset {
        | Some(names) => {
            let mut selected = Vec::with_capacity(names.len());
            for name in names {
                let q = all_queries
                    .iter()
                    .find(|q| q.name == *name)
                    .ok_or_else(|| anyhow::anyhow!("unknown LUBM query: {name}"))?;
                selected.push(q.clone());
            }
            selected
        },
        | None => all_queries,
    };
    let inputs = kermit_rdf::lubm::pipeline::LubmPipelineInputs {
        driver: kermit_rdf::lubm::driver::LubmDriverInputs {
            jar_path: &jar,
            scale,
            seed,
            start_index,
            threads,
            ontology_iri: ontology,
        },
        out_dir,
        bench_name,
        tag: bench_name,
        queries: &queries,
        spec_hash: Some(spec_hash),
    };
    kermit_rdf::lubm::pipeline::run_lubm_pipeline(&inputs)
        .map_err(|e| anyhow::anyhow!("lubm pipeline failed: {e}"))?;
    Ok(())
}

/// Runs the SNAP generator for a `kind: snap` spec into `out_dir`, passing
/// `spec_hash` through so it lands in the produced `meta.json`. A named
/// `graph` fetches its pinned download; otherwise `url` and `sha256` name it.
/// Validation guarantees one of the two, so the `bail!` below is unreachable
/// from a validated spec.
fn run_snap(
    graph: Option<SnapGraph>, url: Option<&str>, sha256: Option<&str>,
    queries: Option<&[SnapQuery]>, bench_name: &str, out_dir: &Path, spec_hash: &str,
) -> anyhow::Result<()> {
    let source = match (graph, url, sha256) {
        | (Some(graph), ..) => SnapSource::named(graph),
        | (None, Some(url), Some(sha256)) => SnapSource::Remote {
            url: url.to_string(),
            sha256: sha256.to_string(),
        },
        | (None, ..) => anyhow::bail!("a snap spec needs a graph, or a url with a sha256"),
    };
    let target = Target {
        out_dir,
        bench_name,
        tag: bench_name,
        spec_hash: Some(spec_hash),
    };
    kermit_generate::run(&SnapGenerator::new(target, graph, source, queries))?;
    Ok(())
}

/// Generates one JOB template (`kind: job`) into `out_dir` through the shared
/// layer. DuckDB and the IMDb raw cache are found here, on a cache miss, so a
/// cache hit needs neither. On first use `raw::ensure` downloads the ~1.26 GB
/// IMDb dump (and the pinned queries) and builds the cache.
fn run_job(template: u8, bench_name: &str, out_dir: &Path, spec_hash: &str) -> anyhow::Result<()> {
    let duckdb = Duckdb::locate()?;
    let cache = raw::ensure(&duckdb, &raw::default_raw_dir()?)?;
    let generator = JobGenerator {
        template,
        raw: &cache,
        duckdb: &duckdb,
        target: Target {
            out_dir,
            bench_name,
            tag: bench_name,
            spec_hash: Some(spec_hash),
        },
    };
    kermit_generate::run(&generator)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::kinds::testing::{self, Probe},
        kermit_bench::{H2oOrder, H2oSpec, QueryDefinition, RelationSource},
    };

    fn static_def() -> BenchmarkDefinition {
        BenchmarkDefinition {
            name: "static-bench".to_string(),
            description: "static".to_string(),
            relations: vec![RelationSource {
                name: "edge".to_string(),
                url: Some("https://example.invalid/x.parquet".to_string()),
                path: None,
                sha256: None,
            }],
            queries: vec![QueryDefinition {
                name: "q".to_string(),
                description: "q".to_string(),
                query: "Q(X) :- edge(X, Y).".to_string(),
                expected: None,
            }],
            generator: None,
        }
    }

    fn write_meta_and_yaml(subdir: &Path, spec_hash_in_meta: Option<&str>) {
        fs::create_dir_all(subdir).unwrap();
        let meta = match spec_hash_in_meta {
            | Some(h) => serde_json::json!({
                "schema_version": kermit_rdf::generator::META_SCHEMA_VERSION,
                "kind": "watdiv-onthefly",
                "spec_hash": h,
            }),
            | None => serde_json::json!({
                "schema_version": 1,
                "kind": "watdiv-onthefly",
            }),
        };
        fs::write(
            subdir.join("meta.json"),
            serde_json::to_string_pretty(&meta).unwrap(),
        )
        .unwrap();
        let yaml = r#"
name: cached-bench
description: "cached benchmark"
relations:
  - name: edge
    url: "file:///tmp/edge.parquet"
queries:
  - name: q
    description: "default"
    query: "Q(X) :- edge(X, Y)."
"#;
        fs::write(subdir.join("benchmark.yml"), yaml).unwrap();
    }

    #[test]
    fn static_benchmarks_pass_through_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let def = static_def();
        let original_name = def.name.clone();
        let out = materialize(def, dir.path(), false).unwrap();
        assert_eq!(out.name, original_name);
        assert!(out.generator.is_none());
        // No cache subdir created for static benchmarks
        assert!(!dir.path().join(original_name).exists());
    }

    #[test]
    fn cache_hit_loads_cached_yaml() {
        let dir = tempfile::tempdir().unwrap();
        let spec = GeneratorSpec::Watdiv(WatdivSpec {
            scale: 5,
            stress: WatdivStressSpec::default(),
        });
        let hash = spec.spec_hash();
        let subdir = dir.path().join("cached-bench");
        write_meta_and_yaml(&subdir, Some(&hash));

        let def = BenchmarkDefinition {
            name: "cached-bench".to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(spec),
        };
        let out = materialize(def, dir.path(), false).unwrap();
        assert_eq!(out.name, "cached-bench");
        assert!(
            out.generator.is_none(),
            "cached YAML is post-materialization"
        );
        assert_eq!(out.relations.len(), 1);
        assert_eq!(out.queries.len(), 1);
    }

    #[test]
    fn drift_without_force_errors_with_specdrift() {
        let dir = tempfile::tempdir().unwrap();
        let subdir = dir.path().join("drifted-bench");
        write_meta_and_yaml(&subdir, Some("stale-hash"));

        let def = BenchmarkDefinition {
            name: "drifted-bench".to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(GeneratorSpec::Watdiv(WatdivSpec {
                scale: 5,
                stress: WatdivStressSpec::default(),
            })),
        };
        let err = materialize(def, dir.path(), false).unwrap_err();
        match err {
            | BenchError::SpecDrift {
                name,
                actual_hash,
                ..
            } => {
                assert_eq!(name, "drifted-bench");
                assert_eq!(actual_hash, "stale-hash");
            },
            | other => panic!("expected SpecDrift, got {other:?}"),
        }
        // Cache subdir must still exist — drift must NOT delete data without
        // explicit consent.
        assert!(subdir.exists());
    }

    #[test]
    fn legacy_meta_without_spec_hash_treated_as_drift() {
        let dir = tempfile::tempdir().unwrap();
        let subdir = dir.path().join("legacy-bench");
        write_meta_and_yaml(&subdir, None);

        let def = BenchmarkDefinition {
            name: "legacy-bench".to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(GeneratorSpec::Watdiv(WatdivSpec {
                scale: 5,
                stress: WatdivStressSpec::default(),
            })),
        };
        let err = materialize(def, dir.path(), false).unwrap_err();
        assert!(matches!(err, BenchError::SpecDrift { .. }));
    }

    fn lubm_spec() -> GeneratorSpec {
        GeneratorSpec::Lubm(LubmSpec {
            scale: 1,
            seed: 0,
            threads: 1,
            start_index: 0,
            ontology: kermit_rdf::lubm::driver::DEFAULT_ONTOLOGY_IRI.to_string(),
            queries: None,
        })
    }

    /// A LUBM cache whose `meta.json` matches [`lubm_spec`] and was written
    /// at `schema_version`; below 3 it predates reproducible entailment
    /// (issue #74), as every pre-fix cache does.
    fn write_lubm_cache(subdir: &Path, schema_version: u32) -> BenchmarkDefinition {
        write_meta_and_yaml(subdir, None);
        let meta = serde_json::json!({
            "schema_version": schema_version,
            "kind": "lubm-onthefly",
            "spec_hash": lubm_spec().spec_hash(),
        });
        fs::write(subdir.join("meta.json"), meta.to_string()).unwrap();
        BenchmarkDefinition {
            name: subdir.file_name().unwrap().to_str().unwrap().to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(lubm_spec()),
        }
    }

    #[test]
    fn lubm_cache_with_matching_spec_but_old_encoding_is_refused_without_force() {
        let dir = tempfile::tempdir().unwrap();
        let subdir = dir.path().join("lubm-old");
        let def = write_lubm_cache(&subdir, 2);

        let err = materialize(def, dir.path(), false).unwrap_err();
        match err {
            | BenchError::OutdatedCache {
                name,
                reason,
                ..
            } => {
                assert_eq!(name, "lubm-old");
                assert!(reason.contains("#74"), "{reason}");
            },
            | other => panic!("expected OutdatedCache, got {other:?}"),
        }
        assert!(
            subdir.exists(),
            "an outdated cache must not be deleted without --force"
        );
    }

    /// Issue #75: a schema-3 cache carries uppercased query variables, so
    /// a matching spec is not enough; `bench run` refuses it until
    /// `--force` regenerates it.
    #[test]
    fn lubm_cache_before_the_injective_variable_mapping_is_refused_without_force() {
        let dir = tempfile::tempdir().unwrap();
        let subdir = dir.path().join("lubm-schema-3");
        let def = write_lubm_cache(&subdir, 3);

        match materialize(def, dir.path(), false).unwrap_err() {
            | BenchError::OutdatedCache {
                reason, ..
            } => assert!(reason.contains("#75"), "{reason}"),
            | other => panic!("expected OutdatedCache, got {other:?}"),
        }
        assert!(
            subdir.exists(),
            "an outdated cache must not be deleted without --force"
        );
    }

    #[test]
    fn current_lubm_cache_with_matching_spec_is_a_hit() {
        let dir = tempfile::tempdir().unwrap();
        let def = write_lubm_cache(
            &dir.path().join("lubm-new"),
            kermit_rdf::generator::META_SCHEMA_VERSION,
        );
        let out = materialize(def, dir.path(), false).unwrap();
        assert_eq!(out.relations.len(), 1);
    }

    /// A generated cache with no workspace spec (imperative `bench gen`, or
    /// a YAML since removed) loads like a static benchmark, but its encoding
    /// can predate reproducible entailment all the same. With no spec to
    /// rebuild from, `--force` cannot help either.
    #[test]
    fn cache_only_lubm_cache_with_old_encoding_is_refused_even_with_force() {
        let dir = tempfile::tempdir().unwrap();
        let subdir = dir.path().join("lubm-1-old");
        let mut def = write_lubm_cache(&subdir, 2);
        def.generator = None;
        for force in [false, true] {
            let err = materialize(def.clone(), dir.path(), force).unwrap_err();
            match err {
                | BenchError::OutdatedCache {
                    hint, ..
                } => assert!(hint.contains("bench gen"), "{hint}"),
                | other => panic!("force={force}: expected OutdatedCache, got {other:?}"),
            }
        }
        assert!(subdir.exists(), "an outdated cache must not be deleted");
    }

    #[test]
    fn cache_only_current_lubm_cache_passes_through() {
        let dir = tempfile::tempdir().unwrap();
        let mut def = write_lubm_cache(
            &dir.path().join("lubm-1-new"),
            kermit_rdf::generator::META_SCHEMA_VERSION,
        );
        def.generator = None;
        let out = materialize(def, dir.path(), false).unwrap();
        assert_eq!(out.name, "lubm-1-new");
    }

    fn job_def(name: &str, template: u8) -> BenchmarkDefinition {
        BenchmarkDefinition {
            name: name.to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(GeneratorSpec::Job(JobSpec {
                template,
            })),
        }
    }

    /// A JOB cache is judged like any generator's: `meta.json` carries the
    /// spec hash `kermit_generate::run` writes, so the same template is a hit
    /// and another is drift (never a silent reuse, never a silent rebuild),
    /// and `kind: job` has no outdated-encoding floor.
    #[test]
    fn a_job_cache_is_a_hit_for_its_template_and_drift_for_another() {
        let dir = tempfile::tempdir().unwrap();
        let subdir = dir.path().join("job-6");
        write_meta_and_yaml(&subdir, None);
        let meta = serde_json::json!({
            "schema_version": kermit_rdf::generator::META_SCHEMA_VERSION,
            "kind": "job",
            "spec_hash": GeneratorSpec::Job(JobSpec { template: 6 }).spec_hash(),
        });
        fs::write(subdir.join("meta.json"), meta.to_string()).unwrap();

        let hit = materialize(job_def("job-6", 6), dir.path(), false).unwrap();
        assert!(
            hit.generator.is_none(),
            "the cached YAML is post-materialization"
        );
        assert_eq!(hit.relations.len(), 1);

        match materialize(job_def("job-6", 7), dir.path(), false).unwrap_err() {
            | BenchError::SpecDrift {
                name, ..
            } => assert_eq!(name, "job-6"),
            | other => panic!("expected SpecDrift, got {other:?}"),
        }
        assert!(subdir.exists(), "drift must not delete the cache");
    }

    /// kermit-bench validates a template against its own copy of the range
    /// (it cannot name `kermit_generate::job::TEMPLATES`); the two must agree
    /// on every byte.
    #[test]
    fn the_spec_and_the_generator_agree_on_the_template_range() {
        for template in 0..=u8::MAX {
            let valid = job_def(&format!("job-{template}"), template)
                .validate()
                .is_ok();
            assert_eq!(
                valid,
                kermit_generate::job::TEMPLATES.contains(&template),
                "template {template}"
            );
        }
    }

    /// Discovery treats a cache-side `meta.json` only as a marker, so a
    /// cache-only benchmark whose marker is not a generator header (hand-made
    /// fixtures, sampled snapshots) must load rather than fail the check.
    #[test]
    fn cache_only_benchmark_with_unparseable_meta_passes_through() {
        let dir = tempfile::tempdir().unwrap();
        let subdir = dir.path().join("hand-made");
        write_meta_and_yaml(&subdir, None);
        fs::write(subdir.join("meta.json"), "{}").unwrap();
        let mut def = static_def();
        def.name = "hand-made".to_string();
        let out = materialize(def, dir.path(), false).unwrap();
        assert_eq!(out.name, "hand-made");
    }

    /// A two-level `.context()` error reaches the benchmark's error with both
    /// messages, so a `kermit-generate` failure says what failed and why.
    #[test]
    fn generator_failure_keeps_the_context_chain() {
        let err = anyhow::anyhow!("inner").context("outer");
        match generator_failed("some-bench", &err) {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "some-bench");
                assert!(
                    reason.starts_with("generator pipeline failed: "),
                    "{reason}"
                );
                assert!(reason.contains("outer"), "{reason}");
                assert!(reason.contains("inner"), "{reason}");
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
    }

    fn workspace_tree() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(
            tmp.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"a\"]\n",
        )
        .unwrap();
        fs::create_dir_all(tmp.path().join("a/b")).unwrap();
        // A member crate manifest with no [workspace] table must be skipped.
        fs::write(tmp.path().join("a/Cargo.toml"), "[package]\nname = \"a\"\n").unwrap();
        tmp
    }

    #[test]
    fn workspace_root_walks_up_to_the_workspace_manifest() {
        let tmp = workspace_tree();
        let fallback = Path::new("/fallback");
        let (got, source) = resolve_workspace_root(None, &tmp.path().join("a/b"), fallback);
        assert_eq!(got, tmp.path());
        assert_eq!(source, RootSource::WalkUp);
    }

    #[test]
    fn workspace_root_env_override_wins() {
        let tmp = workspace_tree();
        let fallback = Path::new("/fallback");
        let (got, source) = resolve_workspace_root(
            Some("/explicit/workspace"),
            &tmp.path().join("a/b"),
            fallback,
        );
        assert_eq!(got, Path::new("/explicit/workspace"));
        assert_eq!(source, RootSource::Env);
    }

    #[test]
    fn workspace_root_empty_env_override_is_ignored() {
        let tmp = workspace_tree();
        let fallback = Path::new("/fallback");
        let (got, source) = resolve_workspace_root(Some(""), &tmp.path().join("a/b"), fallback);
        assert_eq!(got, tmp.path());
        assert_eq!(source, RootSource::WalkUp);
    }

    #[test]
    fn workspace_root_falls_back_when_no_manifest_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("x/y")).unwrap();
        let fallback = Path::new("/fallback");
        let (got, source) = resolve_workspace_root(None, &tmp.path().join("x/y"), fallback);
        assert_eq!(got, fallback);
        assert_eq!(source, RootSource::CompileTime);
    }

    /// Validation makes a spec with neither a graph nor a `url` + `sha256`
    /// pair unreachable here; the arm still fails loudly, and before it writes.
    #[test]
    fn run_snap_without_a_source_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        for (url, sha256) in [(None, None), (Some("https://h/x.gz"), None)] {
            let err = run_snap(None, url, sha256, None, "snap-x", dir.path(), "h").unwrap_err();
            assert!(err.to_string().contains("needs a graph"), "{err:#}");
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    /// `kind: h2o` through `materialize` (#95, D11): a miss generates, a hit
    /// reuses the cache, a changed seed is `SpecDrift`, and `--force`
    /// wipes the cache and regenerates. The scale is 1,000,000, below the
    /// floor, which `materialize` does not check (validation does, and this
    /// definition never goes through it); it makes `small` one key. The
    /// counts are the design session's independent model of the spec at
    /// (1,000,000, 1, 1,000).
    #[test]
    fn h2o_cache_misses_hits_drifts_and_regenerates() {
        fn spec(seed: u32, order: H2oOrder) -> GeneratorSpec {
            GeneratorSpec::H2o(H2oSpec {
                scale: 1_000_000,
                seed,
                order,
            })
        }
        fn definition(spec: GeneratorSpec) -> BenchmarkDefinition {
            BenchmarkDefinition {
                name: "h2o-cache".to_string(),
                description: "x".to_string(),
                relations: vec![],
                queries: vec![],
                generator: Some(spec),
            }
        }

        let root = tempfile::tempdir().unwrap();
        let subdir = root.path().join("h2o-cache");
        let meta_path = subdir.join("meta.json");
        let read_meta = || -> serde_json::Value {
            serde_json::from_str(&fs::read_to_string(&meta_path).unwrap()).unwrap()
        };
        let base = spec(108, H2oOrder::Shuffled);

        // A miss generates six relations and three queries, each with a count.
        let first = materialize(definition(base.clone()), root.path(), false).unwrap();
        let names: Vec<&str> = first.relations.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["x_id3", "big", "x_id1", "small", "x_id2", "medium"]);
        let counts: Vec<(&str, Option<u64>)> = first
            .queries
            .iter()
            .map(|q| (q.name.as_str(), q.expected))
            .collect();
        assert_eq!(counts, [
            ("q1", Some(1_000_000)),
            ("q2", Some(899_809)),
            ("q5", Some(900_000))
        ]);
        let meta = read_meta();
        assert_eq!(meta["kind"], "h2o");
        assert_eq!(meta["spec_hash"], base.spec_hash());
        assert_eq!(meta["seed"], 108);
        assert_eq!(meta["order"], "shuffled");
        assert_eq!(
            meta["plan"],
            serde_json::json!({ "rows": 1_000_000, "small": 1, "medium": 1_000 })
        );

        // A marker in the cache, and `meta.json` as it stands.
        let marker = subdir.join("planted.marker");
        fs::write(&marker, "planted").unwrap();
        let meta_bytes = fs::read(&meta_path).unwrap();
        let meta_modified = fs::metadata(&meta_path).unwrap().modified().unwrap();

        // The same spec is a hit: the cache is loaded and nothing is written.
        let hit = materialize(definition(base.clone()), root.path(), false).unwrap();
        assert_eq!(hit.relations.len(), 6);
        assert_eq!(hit.queries.len(), 3);
        assert_eq!(
            fs::metadata(&meta_path).unwrap().modified().unwrap(),
            meta_modified,
            "a hit regenerated the cache: meta.json was rewritten"
        );
        assert_eq!(fs::read(&meta_path).unwrap(), meta_bytes);
        assert!(marker.exists(), "a hit must not touch the cache");

        // Another seed is drift, and drift without --force deletes nothing.
        let drifted = spec(109, H2oOrder::Shuffled);
        match materialize(definition(drifted.clone()), root.path(), false).unwrap_err() {
            | BenchError::SpecDrift {
                name,
                expected_hash,
                actual_hash,
                ..
            } => {
                assert_eq!(name, "h2o-cache");
                assert_eq!(expected_hash, drifted.spec_hash());
                assert_eq!(actual_hash, base.spec_hash());
            },
            | other => panic!("expected SpecDrift, got {other:?}"),
        }
        assert!(
            marker.exists(),
            "drift without --force must not delete the cache"
        );
        assert_eq!(fs::read(&meta_path).unwrap(), meta_bytes);

        // --force wipes the cache and regenerates under the new spec. This
        // one also changes the order, so that `meta.json` shows both fields
        // of the spec reaching the generator.
        let forced_spec = spec(109, H2oOrder::Sorted);
        let forced = materialize(definition(forced_spec.clone()), root.path(), true).unwrap();
        assert!(!marker.exists(), "--force must wipe the old cache");
        assert_eq!(forced.relations.len(), 6);
        assert_eq!(forced.queries.len(), 3);
        let meta = read_meta();
        assert_eq!(meta["spec_hash"], forced_spec.spec_hash());
        assert_eq!(meta["seed"], 109);
        assert_eq!(meta["order"], "sorted");
    }

    /// `regenerate` reads the kind's tools, runs `preflight`, then `clear`,
    /// then `generate`, in that order, and hands `generate` a target that
    /// carries the spec hash and takes the benchmark's name as its tag.
    #[test]
    fn regenerate_runs_preflight_then_clear_then_generate() {
        testing::reset();
        let dir = tempfile::tempdir().unwrap();
        regenerate::<Probe>(
            &testing::spec(),
            &|| {
                testing::record("clear");
                Ok(())
            },
            "probe-bench",
            dir.path(),
            "deadbeef",
        )
        .unwrap();
        assert_eq!(testing::take_log(), [
            "preflight",
            "clear",
            "generate tag=probe-bench spec_hash=Some(\"deadbeef\") dir_exists=true"
        ]);
    }

    /// A failing `preflight` stops `regenerate` before `clear`: Decision 9,
    /// a missing tool must not cost a drifted cache.
    #[test]
    fn regenerate_does_not_clear_when_preflight_fails() {
        testing::reset();
        testing::fail_preflight();
        let dir = tempfile::tempdir().unwrap();
        let err = regenerate::<Probe>(
            &testing::spec(),
            &|| {
                testing::record("clear");
                Ok(())
            },
            "probe-bench",
            dir.path(),
            "deadbeef",
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("probe preflight failed"),
            "{err:#}"
        );
        assert_eq!(testing::take_log(), ["preflight"]);
    }

    /// Decision 9 through `materialize`: `--force` over a drifted cache whose
    /// kind fails its preflight (an H2O scale of 999,999 has a `small` of no
    /// keys, which `materialize` does not validate) leaves the cache as it
    /// was and reports a generator failure naming the kind.
    #[test]
    fn force_over_a_drifted_cache_keeps_it_when_preflight_fails() {
        let root = tempfile::tempdir().unwrap();
        let subdir = root.path().join("h2o-cache");
        write_meta_and_yaml(&subdir, Some("stale"));
        let marker = subdir.join("planted.marker");
        fs::write(&marker, "planted").unwrap();
        let meta_bytes = fs::read(subdir.join("meta.json")).unwrap();
        let def = BenchmarkDefinition {
            name: "h2o-cache".to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(
                H2oSpec {
                    scale: 999_999,
                    seed: 108,
                    order: H2oOrder::Shuffled,
                }
                .into(),
            ),
        };
        match materialize(def, root.path(), true).unwrap_err() {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "h2o-cache");
                assert!(
                    reason.starts_with("generator pipeline failed: the h2o generator: "),
                    "{reason}"
                );
                assert!(reason.contains("small = 0"), "{reason}");
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
        assert!(
            marker.exists(),
            "a failed preflight must not delete the cache"
        );
        assert_eq!(fs::read(subdir.join("meta.json")).unwrap(), meta_bytes);
    }

    /// `kind_name` is each arm's `KIND`.
    #[test]
    fn kind_name_is_the_kinds_name() {
        let spec: GeneratorSpec = testing::spec().into();
        assert_eq!(kind_name(&spec), H2o::KIND);
    }
}
