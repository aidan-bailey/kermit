//! `bench gen`: generate a benchmark on the fly into the cache, where `bench
//! list` and `bench run` discover it.
//!
//! [`GenSubcommand`] is the clap subtree and [`run`] hands it to one handler
//! per kind. A kind on the kind layer (`h2o`; the rest move over kind by kind)
//! goes through the one generic driver [`gen`] over
//! [`crate::kinds::BenchmarkKind`], with [`GenTarget`]'s output flags; the
//! others keep their own handlers. No handler records a `spec_hash`, which is
//! what marks a generation as imperative rather than a workspace YAML's.

use {
    crate::{
        kinds::{BenchmarkKind, H2o, NoTools},
        materialize::{vendored_lubm_jar, vendored_watdiv_root, workspace_root},
    },
    clap::Subcommand,
    kermit_bench::BenchmarkDefinition,
    std::path::PathBuf,
};

/// Output flags shared by every non-RDF `bench gen <kind>` (D15).
#[derive(clap::Args)]
pub(crate) struct GenTarget {
    /// Tag appended to the benchmark name; pick a value that won't
    /// collide with committed snapshot names
    #[arg(long, value_name = "STRING", required = true)]
    tag: String,

    /// Override the cache dir parent (default: ~/.cache/kermit/benchmarks).
    /// NOTE: benchmarks generated outside the default cache are NOT
    /// auto-discovered by `bench list/fetch/run`; mainly useful for tests.
    #[arg(long, value_name = "PATH")]
    output_dir: Option<PathBuf>,
}

impl GenTarget {
    /// Refuses a benchmark name a workspace YAML already uses. It runs before
    /// a kind's `preflight`, which runs before [`GenTarget::prepare`], so a
    /// refused name touches nothing.
    fn refuse_workspace_name(&self, bench_name: &str) -> anyhow::Result<()> {
        let workspace_names = kermit_bench::discovery::list_benchmarks(&workspace_root())
            .map_err(|e| anyhow::anyhow!("failed to enumerate workspace benchmarks: {e}"))?;
        if workspace_names.iter().any(|n| n == bench_name) {
            anyhow::bail!(
                "--tag {:?} produces bench name {bench_name:?} which already exists in the \
                 workspace; pick a different tag",
                self.tag
            );
        }
        Ok(())
    }

    /// Resolves and creates `bench_name`'s output directory: notes an
    /// undiscovered `--output-dir` and a non-empty directory on stderr.
    fn prepare(&self, kind: &str, bench_name: &str) -> anyhow::Result<PathBuf> {
        let out = kermit_generate::output_dir(bench_name, self.output_dir.as_deref())?;
        if !out.discovered {
            eprintln!(
                "[gen {kind}] note: --output-dir is set; {} will NOT be auto-discovered by `bench \
                 list/fetch/run`",
                out.path.display()
            );
        }
        if std::fs::read_dir(&out.path)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false)
        {
            eprintln!(
                "[gen {kind}] note: {} is non-empty; existing files will be overwritten",
                out.path.display()
            );
        }
        std::fs::create_dir_all(&out.path)?;
        Ok(out.path)
    }
}

#[derive(Subcommand)]
pub(crate) enum GenSubcommand {
    /// Generate a fresh watdiv benchmark on the fly
    Watdiv {
        /// Scale factor passed to watdiv -d (>= 1)
        #[arg(
            long,
            value_name = "N",
            required = true,
            value_parser = clap::value_parser!(u32).range(1..)
        )]
        scale: u32,

        /// Tag appended to the benchmark name; must contain a non-numeric
        /// character so it cannot collide with committed snapshot names
        #[arg(long, value_name = "STRING", required = true)]
        tag: String,

        /// max-query-size for stress templates (default 5)
        #[arg(long, value_name = "N", default_value = "5")]
        max_query_size: u32,

        /// concrete queries per template (default 20)
        #[arg(long, value_name = "N", default_value = "20")]
        query_count: u32,

        /// constants per query (default 2)
        #[arg(long, value_name = "N", default_value = "2")]
        constants_per_query: u32,

        /// allow join-vertex (default false)
        #[arg(long)]
        allow_join_vertex: bool,

        /// Override the watdiv binary path (default: vendored)
        #[arg(long, value_name = "PATH", env = "KERMIT_WATDIV_BIN")]
        watdiv_bin: Option<PathBuf>,

        /// Override the cache dir parent (default: ~/.cache/kermit/benchmarks).
        /// NOTE: benchmarks generated outside the default cache are NOT
        /// auto-discovered by `bench list/fetch/run`; mainly useful for tests.
        #[arg(long, value_name = "PATH")]
        output_dir: Option<PathBuf>,

        /// Skip bwrap sandbox; require host /usr/share/dict/words
        #[arg(long)]
        no_bwrap: bool,
    },

    /// Generate a fresh LUBM benchmark on the fly
    Lubm {
        /// Number of universities to generate (`-u`); must be >= 1
        #[arg(
            long,
            value_name = "N",
            required = true,
            value_parser = clap::value_parser!(u32).range(1..)
        )]
        scale: u32,

        /// Tag appended to the benchmark name; pick a value that won't
        /// collide with committed snapshot names
        #[arg(long, value_name = "STRING", required = true)]
        tag: String,

        /// RNG seed (`-s`). Default 0 matches LUBM-UBA's documented default
        #[arg(long, value_name = "N", default_value = "0")]
        seed: u32,

        /// Starting university index (`-i`)
        #[arg(long, value_name = "N", default_value = "0")]
        start_index: u32,

        /// Worker thread count (`-t`). Default 1 for reproducibility.
        #[arg(long, value_name = "N", default_value = "1")]
        threads: u32,

        /// Override the LUBM-UBA jar path (default: vendored)
        #[arg(long, value_name = "PATH", env = "KERMIT_LUBM_JAR")]
        lubm_jar: Option<PathBuf>,

        /// Ontology IRI used as the base URL for generated entity IRIs.
        /// Defaults to the canonical Univ-Bench TBox URL — override only if
        /// you've mirrored the ontology elsewhere.
        #[arg(
            long,
            value_name = "URL",
            default_value = "http://www.lehigh.edu/~zhp2/2004/0401/univ-bench.owl"
        )]
        ontology: String,

        /// Override the cache dir parent (default: ~/.cache/kermit/benchmarks).
        /// NOTE: benchmarks generated outside the default cache are NOT
        /// auto-discovered by `bench list/fetch/run`; mainly useful for tests.
        #[arg(long, value_name = "PATH")]
        output_dir: Option<PathBuf>,
    },

    /// Generate a SNAP community-graph benchmark (#96)
    Snap {
        #[command(flatten)]
        spec: kermit_bench::SnapSpec,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate an H2O db-benchmark join benchmark (#95)
    H2o {
        #[command(flatten)]
        spec: kermit_bench::H2oSpec,

        #[command(flatten)]
        tools: NoTools,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate one Join Order Benchmark template on the fly (needs DuckDB)
    Job {
        #[command(flatten)]
        spec: kermit_bench::JobSpec,

        #[command(flatten)]
        target: GenTarget,
    },
}

/// Runs a parsed `bench gen <kind>` through its handler.
pub(crate) fn run(subcommand: GenSubcommand) -> anyhow::Result<()> {
    match subcommand {
        | GenSubcommand::Watdiv {
            scale,
            tag,
            max_query_size,
            query_count,
            constants_per_query,
            allow_join_vertex,
            watdiv_bin,
            output_dir,
            no_bwrap,
        } => run_gen_watdiv(
            scale,
            tag,
            max_query_size,
            query_count,
            constants_per_query,
            allow_join_vertex,
            watdiv_bin,
            output_dir,
            no_bwrap,
        ),

        | GenSubcommand::Lubm {
            scale,
            tag,
            seed,
            start_index,
            threads,
            lubm_jar,
            ontology,
            output_dir,
        } => run_gen_lubm(
            scale,
            tag,
            seed,
            start_index,
            threads,
            lubm_jar,
            ontology,
            output_dir,
        ),

        | GenSubcommand::Snap {
            spec,
            target,
        } => run_gen_snap(spec, target),

        | GenSubcommand::H2o {
            spec,
            tools,
            target,
        } => gen::<H2o>(spec, tools, target),

        | GenSubcommand::Job {
            spec,
            target,
        } => run_gen_job(spec, target),
    }
}

/// The one `bench gen` driver, for every kind on the kind layer. It runs, in
/// order: the benchmark's name (`K::bench_name`); the equivalent declarative
/// spec's validation, so a bad scale, template or name fails before anything
/// else; the refusal of a name a workspace YAML uses; `K::preflight`, which
/// creates and deletes nothing, so a host that cannot run the generator
/// fails before the output directory exists; `GenTarget::prepare`;
/// `K::generate`; and the summary line `[gen <kind>] wrote <dir> (<summary>)`.
/// The run has no `spec_hash`, which marks it as imperative rather than a
/// workspace YAML's.
fn gen<K: BenchmarkKind>(spec: K::Spec, tools: K::Tools, target: GenTarget) -> anyhow::Result<()> {
    let bench_name = K::bench_name(&spec, &target.tag)?;
    BenchmarkDefinition {
        name: bench_name.clone(),
        description: String::new(),
        relations: vec![],
        queries: vec![],
        generator: Some(spec.clone().into()),
    }
    .validate()?;
    target.refuse_workspace_name(&bench_name)?;
    let ready = K::preflight(&spec, tools)?;
    let out_dir = target.prepare(K::KIND, &bench_name)?;
    let summary = K::generate(&spec, &ready, kermit_rdf::generator::Target {
        out_dir: &out_dir,
        bench_name: &bench_name,
        tag: &target.tag,
        spec_hash: None,
    })?;
    eprintln!("[gen {}] wrote {} ({summary})", K::KIND, out_dir.display());
    Ok(())
}

/// Handler for `bench gen watdiv`: materialise a fresh WatDiv benchmark on
/// the fly via the `kermit-rdf` pipeline.
#[allow(clippy::too_many_arguments)]
fn run_gen_watdiv(
    scale: u32, tag: String, max_query_size: u32, query_count: u32, constants_per_query: u32,
    allow_join_vertex: bool, watdiv_bin: Option<PathBuf>, output_dir: Option<PathBuf>,
    no_bwrap: bool,
) -> anyhow::Result<()> {
    let bench_name = format!("watdiv-stress-{scale}-{tag}");
    let workspace = workspace_root();
    let workspace_names = kermit_bench::discovery::list_benchmarks(&workspace)
        .map_err(|e| anyhow::anyhow!("failed to enumerate workspace benchmarks: {e}"))?;
    if workspace_names.iter().any(|n| n == &bench_name) {
        anyhow::bail!(
            "--tag {tag:?} produces bench name {bench_name:?} which already exists in the \
             workspace; pick a different tag"
        );
    }
    let vendor = vendored_watdiv_root();
    let bin = watdiv_bin.unwrap_or_else(|| vendor.join("bin/Release/watdiv"));
    if !bin.exists() {
        anyhow::bail!("watdiv binary not found at {bin:?}");
    }
    let default_cache = kermit_bench::cache::base_cache_dir()
        .map_err(|e| anyhow::anyhow!("no cache directory available: {e}"))?;
    let cache_parent = output_dir.unwrap_or_else(|| default_cache.clone());
    if cache_parent != default_cache {
        eprintln!(
            "[gen watdiv] note: --output-dir is set to {}; the generated benchmark will NOT be \
             auto-discovered by `bench list/fetch/run` (those scan {})",
            cache_parent.display(),
            default_cache.display()
        );
    }
    let out_dir = cache_parent.join(&bench_name);
    std::fs::create_dir_all(&out_dir)?;

    let stress = kermit_rdf::driver::StressParams {
        max_query_size,
        query_count,
        constants_per_query,
        allow_join_vertex,
    };
    let inputs = kermit_rdf::pipeline::PipelineInputs {
        driver: kermit_rdf::driver::DriverInputs {
            watdiv_bin: &bin,
            vendor_files: &vendor.join("files"),
            model_file: &vendor.join("MODEL.txt"),
            scale,
            stress,
            query_count_per_template: query_count,
            use_bwrap: !no_bwrap,
        },
        out_dir: &out_dir,
        bench_name: &bench_name,
        tag: &tag,
        spec_hash: None,
    };
    let meta = kermit_rdf::pipeline::run_pipeline(&inputs)
        .map_err(|e| anyhow::anyhow!("gen watdiv pipeline failed: {e}"))?;
    eprintln!(
        "[gen watdiv] wrote {} (triples={}, relations={}, queries={})",
        out_dir.display(),
        meta.triple_count,
        meta.relation_count,
        meta.query_count
    );
    Ok(())
}

/// Handler for `bench gen lubm`: materialise a fresh LUBM benchmark on the
/// fly via the `kermit-rdf` LUBM pipeline.
#[allow(clippy::too_many_arguments)]
fn run_gen_lubm(
    scale: u32, tag: String, seed: u32, start_index: u32, threads: u32, lubm_jar: Option<PathBuf>,
    ontology: String, output_dir: Option<PathBuf>,
) -> anyhow::Result<()> {
    let bench_name = format!("lubm-{scale}-{tag}");
    let workspace = workspace_root();
    let workspace_names = kermit_bench::discovery::list_benchmarks(&workspace)
        .map_err(|e| anyhow::anyhow!("failed to enumerate workspace benchmarks: {e}"))?;
    if workspace_names.iter().any(|n| n == &bench_name) {
        anyhow::bail!(
            "--tag {tag:?} produces bench name {bench_name:?} which already exists in the \
             workspace; pick a different tag"
        );
    }
    let jar = lubm_jar.unwrap_or_else(vendored_lubm_jar);
    if !jar.exists() {
        anyhow::bail!(
            "LUBM-UBA jar not found at {jar:?}; build with `mvn package` in lubm-uba-rs and copy \
             to kermit-rdf/vendor/lubm-uba/, or override with --lubm-jar / KERMIT_LUBM_JAR"
        );
    }
    let default_cache = kermit_bench::cache::base_cache_dir()
        .map_err(|e| anyhow::anyhow!("no cache directory available: {e}"))?;
    let cache_parent = output_dir.unwrap_or_else(|| default_cache.clone());
    if cache_parent != default_cache {
        eprintln!(
            "[gen lubm] note: --output-dir is set to {}; the generated benchmark will NOT be \
             auto-discovered by `bench list/fetch/run` (those scan {})",
            cache_parent.display(),
            default_cache.display()
        );
    }
    let out_dir = cache_parent.join(&bench_name);
    if out_dir.exists()
        && std::fs::read_dir(&out_dir)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false)
    {
        eprintln!(
            "[gen lubm] note: {} is non-empty; existing files will be overwritten",
            out_dir.display()
        );
    }
    std::fs::create_dir_all(&out_dir)?;

    // Reference cardinalities are only attached for LUBM(1, 0).
    let queries = kermit_rdf::lubm::queries::lubm_query_specs(
        kermit_rdf::lubm::queries::lubm_reference_applies(scale, seed, start_index),
    );

    let inputs = kermit_rdf::lubm::pipeline::LubmPipelineInputs {
        driver: kermit_rdf::lubm::driver::LubmDriverInputs {
            jar_path: &jar,
            scale,
            seed,
            start_index,
            threads,
            ontology_iri: &ontology,
        },
        out_dir: &out_dir,
        bench_name: &bench_name,
        tag: &tag,
        queries: &queries,
        spec_hash: None,
    };
    let meta = kermit_rdf::lubm::pipeline::run_lubm_pipeline(&inputs)
        .map_err(|e| anyhow::anyhow!("gen lubm pipeline failed: {e}"))?;
    eprintln!(
        "[gen lubm] wrote {} (pre={}, post={}, derived={}, relations={}, queries={})",
        out_dir.display(),
        meta.triple_count_pre_entailment,
        meta.triple_count_post_entailment,
        meta.derived_triple_count,
        meta.relation_count,
        meta.query_count
    );
    Ok(())
}

/// The name of a `bench gen snap` benchmark: `snap-<name>-<tag>`, where
/// `<name>` is the graph's name or the URL's file name up to its first `.`
/// (`.../com-orkut.ungraph.txt.gz` gives `com-orkut`).
///
/// A URL with no such name (one ending in `/`, or in `/.gz`) is an error that
/// names it. Whether the result is a portable filename is not checked here:
/// `BenchmarkDefinition::validate` does that for the finished name.
fn snap_bench_name(
    graph: Option<kermit_bench::SnapGraph>, url: Option<&str>, tag: &str,
) -> anyhow::Result<String> {
    let name = match (graph, url) {
        | (Some(g), _) => g.name(),
        | (None, Some(u)) => {
            let Some(stem) = kermit_generate::snap::url_stem(u) else {
                anyhow::bail!("--url {u:?} has no file name to name the benchmark by");
            };
            stem
        },
        | (None, None) => anyhow::bail!("pass --graph, or --url together with --sha256"),
    };
    Ok(format!("snap-{name}-{tag}"))
}

/// Handler for `bench gen snap`: download (or take) a SNAP edge list and write
/// a benchmark from it through [`kermit_generate::snap::SnapGenerator`].
///
/// The benchmark is named by [`snap_bench_name`]. The name, the digest and
/// the URL are checked once, by validating the equivalent declarative spec,
/// before anything is downloaded. The run has no `spec_hash`, like every
/// imperative `bench gen`.
fn run_gen_snap(spec: kermit_bench::SnapSpec, target: GenTarget) -> anyhow::Result<()> {
    use kermit_generate::snap::{SnapGenerator, SnapSource};

    let bench_name = snap_bench_name(spec.graph, spec.url.as_deref(), &target.tag)?;

    BenchmarkDefinition {
        name: bench_name.clone(),
        description: String::new(),
        relations: vec![],
        queries: vec![],
        generator: Some(spec.clone().into()),
    }
    .validate()?;

    let kermit_bench::SnapSpec {
        graph,
        url,
        sha256,
        queries,
    } = spec;
    let source = match (graph, url, sha256) {
        | (Some(g), None, None) => SnapSource::named(g),
        | (None, Some(url), Some(sha256)) => SnapSource::Remote {
            url,
            sha256,
        },
        | _ => anyhow::bail!("pass --graph, or --url together with --sha256"),
    };
    target.refuse_workspace_name(&bench_name)?;
    let out = target.prepare("snap", &bench_name)?;
    let generator = SnapGenerator::new(
        kermit_rdf::generator::Target {
            out_dir: &out,
            bench_name: &bench_name,
            tag: &target.tag,
            spec_hash: None,
        },
        graph,
        source,
        queries.as_deref(),
    );
    kermit_generate::run(&generator)?;
    eprintln!("snap benchmark written to {}", out.display());
    Ok(())
}

/// Handler for `bench gen job`: generate one JOB template into
/// `job-{template}-{tag}` through `kermit-generate`, with no spec hash (like
/// `bench gen lubm`). The range and the benchmark's name are checked first and
/// DuckDB is located before the output directory is made, so a bad template,
/// a bad tag or a host without DuckDB leaves nothing behind. A raw cache that
/// is then refused or fails to build still leaves the empty `job-N-<tag>`
/// output directory `GenTarget::prepare` made, as SNAP's download inside
/// `generate` does; discovery ignores a directory without `meta.json`.
fn run_gen_job(spec: kermit_bench::JobSpec, target: GenTarget) -> anyhow::Result<()> {
    use kermit_generate::job::{duckdb::Duckdb, raw, JobGenerator, TEMPLATES};

    let template = spec.template;
    anyhow::ensure!(
        TEMPLATES.contains(&template),
        "--template {template} is not a JOB template: the benchmark has templates {}..={}",
        TEMPLATES.start(),
        TEMPLATES.end()
    );
    let bench_name = format!("job-{template}-{}", target.tag);
    // The name is checked here, as `run_gen_snap` does, because `run` would
    // check it only after the raw cache and every filter had been built.
    BenchmarkDefinition {
        name: bench_name.clone(),
        description: String::new(),
        relations: vec![],
        queries: vec![],
        generator: Some(spec.into()),
    }
    .validate()?;
    let duckdb = Duckdb::locate()?;
    target.refuse_workspace_name(&bench_name)?;
    let out_dir = target.prepare("job", &bench_name)?;
    let cache = raw::ensure(&duckdb, &raw::default_raw_dir()?)?;
    let generator = JobGenerator {
        template,
        raw: &cache,
        duckdb: &duckdb,
        target: kermit_rdf::generator::Target {
            out_dir: &out_dir,
            bench_name: &bench_name,
            tag: &target.tag,
            spec_hash: None,
        },
    };
    let meta = kermit_generate::run(&generator)?;
    eprintln!(
        "[gen job] wrote {} (relations={}, queries={})",
        out_dir.display(),
        meta.relation_count,
        meta.query_count
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::{
            kinds::testing::{self, Probe},
            BenchSubcommand, Cli, Commands,
        },
        clap::Parser,
    };

    /// A graph names the benchmark by its name, a URL by its file name up to
    /// the first `.`, and a URL with no file name is refused naming the URL.
    #[test]
    fn snap_bench_name_follows_the_graph_or_the_url_stem() {
        use kermit_bench::SnapGraph;

        assert_eq!(
            snap_bench_name(Some(SnapGraph::ComAmazon), None, "dev").unwrap(),
            "snap-com-amazon-dev"
        );
        assert_eq!(
            snap_bench_name(
                None,
                Some("https://h.invalid/d/com-orkut.ungraph.txt.gz"),
                "dev"
            )
            .unwrap(),
            "snap-com-orkut-dev"
        );
        for url in ["https://h.invalid/d/", "https://h.invalid/d/.gz"] {
            let err = snap_bench_name(None, Some(url), "dev")
                .unwrap_err()
                .to_string();
            assert!(err.contains(url), "{err}");
        }
    }

    /// `--graph` xor (`--url` with `--sha256`) is required, the pairs require
    /// each other, `--queries` splits on commas, and a name outside the enums
    /// is refused, all at parse time, before the handler runs.
    #[test]
    fn snap_flags_conflict_and_require_as_documented() {
        let parse = |extra: &[&str]| {
            let mut argv = vec!["kermit", "bench", "gen", "snap", "--tag", "t"];
            argv.extend_from_slice(extra);
            Cli::try_parse_from(argv)
        };
        let digest = "0".repeat(64);
        let d = digest.as_str();
        let url = "https://example.invalid/g.ungraph.txt.gz";

        assert!(parse(&["--graph", "com-amazon"]).is_ok());
        assert!(parse(&["--url", url, "--sha256", d]).is_ok());

        let rejected: &[&[&str]] = &[
            // neither a graph nor a URL
            &[],
            // a URL without its digest, and a digest without its URL
            &["--url", url],
            &["--sha256", d],
            // a graph with a URL, and a graph with a digest
            &["--graph", "com-amazon", "--url", url, "--sha256", d],
            &["--graph", "com-amazon", "--sha256", d],
            // names outside the enums
            &["--graph", "com-orkut"],
            &["--graph", "com-amazon", "--queries", "triangle,pentagon"],
        ];
        for args in rejected {
            assert!(parse(args).is_err(), "{args:?} should be rejected");
        }

        let cli = parse(&["--graph", "com-dblp", "--queries", "triangle,clique4"])
            .expect("a graph with two queries parses");
        let Commands::Bench {
            subcommand:
                BenchSubcommand::Gen {
                    subcommand:
                        GenSubcommand::Snap {
                            spec, ..
                        },
                },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen snap` command");
        };
        let names: Vec<&str> = spec.queries.iter().flatten().map(|q| q.name()).collect();
        assert_eq!(names, ["triangle", "clique4"]);
    }

    /// `--scale` is required and floored at `H2O_MIN_SCALE`, `--seed` and
    /// `--order` default to upstream's 108 and `shuffled`, and a value
    /// outside any of them is refused at parse time, before the handler
    /// runs.
    #[test]
    fn h2o_flags_default_and_enforce_the_floor() {
        use kermit_bench::H2oOrder;

        let parse = |extra: &[&str]| {
            let mut argv = vec!["kermit", "bench", "gen", "h2o", "--tag", "t"];
            argv.extend_from_slice(extra);
            Cli::try_parse_from(argv)
        };
        let fields = |cli: Cli| {
            let Commands::Bench {
                subcommand:
                    BenchSubcommand::Gen {
                        subcommand:
                            GenSubcommand::H2o {
                                spec, ..
                            },
                    },
                ..
            } = cli.command
            else {
                panic!("not a `bench gen h2o` command");
            };
            (spec.scale, spec.seed, spec.order)
        };

        let cli = parse(&["--scale", "10000000"]).expect("the floor itself parses");
        assert_eq!(fields(cli), (10_000_000, 108, H2oOrder::Shuffled));
        let cli = parse(&["--scale", "12000000", "--order", "sorted", "--seed", "7"])
            .expect("a seed and an order parse");
        assert_eq!(fields(cli), (12_000_000, 7, H2oOrder::Sorted));
        let cli = parse(&["--scale", "4294967295"]).expect("the largest u32 parses");
        assert_eq!(fields(cli).0, u32::MAX);

        // One below the floor is refused, and the error names the flag and
        // the floor.
        let Err(below) = parse(&["--scale", "9999999"]) else {
            panic!("--scale 9999999 was accepted");
        };
        let message = below.to_string();
        assert!(
            message.contains("--scale") && message.contains("10000000"),
            "{message}"
        );

        let rejected: &[&[&str]] = &[
            // zero, and no scale at all
            &["--scale", "0"],
            &[],
            // an order outside the enum, or spelled in another case
            &["--scale", "10000000", "--order", "random"],
            &["--scale", "10000000", "--order", "Sorted"],
        ];
        for args in rejected {
            assert!(parse(args).is_err(), "{args:?} should be rejected");
        }
    }

    /// Parses `bench gen <args>` (the kind first, its `--tag` among the
    /// flags) and returns the spec the subcommand carries, as the YAML
    /// `generator:` block would spell it.
    fn parse_gen(args: &[&str]) -> kermit_bench::GeneratorSpec {
        let mut argv = vec!["kermit", "bench", "gen"];
        argv.extend_from_slice(args);
        let cli =
            Cli::try_parse_from(argv).unwrap_or_else(|e| panic!("{args:?} did not parse: {e}"));
        let Commands::Bench {
            subcommand: BenchSubcommand::Gen {
                subcommand,
            },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen` command: {args:?}");
        };
        match subcommand {
            | GenSubcommand::Snap {
                spec, ..
            } => spec.into(),
            | GenSubcommand::H2o {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Job {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Watdiv {
                ..
            }
            | GenSubcommand::Lubm {
                ..
            } => {
                panic!("`bench gen {args:?}` does not carry a spec yet")
            },
        }
    }

    /// A command line with only its required flags gives the spec a YAML
    /// block with only its required keys gives, so clap's defaults and
    /// serde's cannot drift apart; and a flag that is given reaches the spec.
    #[test]
    fn required_flags_parse_as_required_yaml_keys() {
        use kermit_bench::{GeneratorSpec, H2oOrder, H2oSpec, JobSpec};

        let from_yaml = |yaml: &str| -> GeneratorSpec {
            serde_yaml::from_str(yaml).unwrap_or_else(|e| panic!("{yaml:?}: {e}"))
        };
        let digest = "ab".repeat(32);
        let url = "https://example.invalid/g.ungraph.txt.gz";

        let cases: Vec<(Vec<&str>, String)> = vec![
            (
                vec!["snap", "--graph", "com-amazon", "--tag", "t"],
                "kind: snap\ngraph: com-amazon\n".to_string(),
            ),
            (
                vec![
                    "snap",
                    "--url",
                    url,
                    "--sha256",
                    digest.as_str(),
                    "--tag",
                    "t",
                ],
                format!("kind: snap\nurl: {url}\nsha256: {digest}\n"),
            ),
            (
                vec!["h2o", "--scale", "10000000", "--tag", "t"],
                "kind: h2o\nscale: 10000000\n".to_string(),
            ),
            (
                vec![
                    "h2o", "--scale", "12000000", "--seed", "7", "--order", "sorted", "--tag", "t",
                ],
                "kind: h2o\nscale: 12000000\nseed: 7\norder: sorted\n".to_string(),
            ),
            (
                vec!["job", "--template", "6", "--tag", "t"],
                "kind: job\ntemplate: 6\n".to_string(),
            ),
        ];
        for (args, yaml) in &cases {
            assert_eq!(
                parse_gen(args),
                from_yaml(yaml),
                "{args:?} against {yaml:?}"
            );
        }

        // The comparison is not vacuous: the defaults are the documented
        // ones, and a flag that is given moves the spec.
        assert_eq!(
            parse_gen(&["h2o", "--scale", "10000000", "--tag", "t"]),
            GeneratorSpec::H2o(H2oSpec {
                scale: 10_000_000,
                seed: 108,
                order: H2oOrder::Shuffled,
            })
        );
        assert_eq!(
            parse_gen(&["job", "--template", "6", "--tag", "t"]),
            GeneratorSpec::Job(JobSpec {
                template: 6
            })
        );
        assert_ne!(
            parse_gen(&["job", "--template", "6", "--tag", "t"]),
            parse_gen(&["job", "--template", "7", "--tag", "t"])
        );
    }

    /// A `GenTarget` writing under `parent`, as `--tag <tag> --output-dir
    /// <parent>` does.
    fn probe_target(parent: &tempfile::TempDir, tag: &str) -> GenTarget {
        GenTarget {
            tag: tag.to_string(),
            output_dir: Some(parent.path().to_path_buf()),
        }
    }

    /// `gen` names, validates, refuses, preflights, prepares and generates, in
    /// that order, and hands `generate` a target with no `spec_hash`, the
    /// tag, and an output directory that already exists.
    #[test]
    fn gen_runs_its_steps_in_order() {
        testing::reset();
        let parent = tempfile::tempdir().unwrap();
        gen::<Probe>(testing::spec(), NoTools {}, probe_target(&parent, "ok")).unwrap();
        assert_eq!(testing::take_log(), [
            "preflight",
            "generate tag=ok spec_hash=None dir_exists=true"
        ]);
        assert!(parent.path().join("probe-ok").is_dir());
    }

    /// A failing `preflight` leaves nothing behind: the output directory is
    /// made only after it.
    #[test]
    fn gen_makes_no_directory_when_preflight_fails() {
        testing::reset();
        testing::fail_preflight();
        let parent = tempfile::tempdir().unwrap();
        let err =
            gen::<Probe>(testing::spec(), NoTools {}, probe_target(&parent, "fails")).unwrap_err();
        assert!(
            err.to_string().contains("probe preflight failed"),
            "{err:#}"
        );
        assert_eq!(testing::take_log(), ["preflight"]);
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
    }

    /// An invalid spec is refused before anything else runs, `preflight`
    /// included (Decision 8: every `bench gen` validates first).
    #[test]
    fn gen_validates_the_spec_before_preflight() {
        testing::reset();
        let parent = tempfile::tempdir().unwrap();
        let below_the_floor = kermit_bench::H2oSpec {
            scale: 1,
            ..testing::spec()
        };
        let err = gen::<Probe>(
            below_the_floor,
            NoTools {},
            probe_target(&parent, "invalid"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("below the floor"), "{err:#}");
        assert!(testing::take_log().is_empty());
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
    }

    /// A name a workspace YAML uses is refused before `preflight` runs and
    /// before any directory exists: the log is empty and nothing is created.
    #[test]
    fn gen_refuses_a_workspace_name_before_preflight() {
        testing::reset();
        testing::name_is_tag();
        let parent = tempfile::tempdir().unwrap();
        let err =
            gen::<Probe>(testing::spec(), NoTools {}, probe_target(&parent, "h2o")).unwrap_err();
        assert!(
            err.to_string().contains("already exists in the workspace"),
            "{err:#}"
        );
        assert!(testing::take_log().is_empty());
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
        testing::reset();
    }

    /// A tag that makes a workspace benchmark's name is refused with the
    /// message `GenTarget::prepare` used to give; another tag is not.
    #[test]
    fn a_workspace_benchmark_name_is_refused() {
        let target = GenTarget {
            tag: "dev".to_string(),
            output_dir: None,
        };
        let err = target.refuse_workspace_name("h2o").unwrap_err().to_string();
        assert!(
            err.contains("already exists in the workspace") && err.contains("--tag \"dev\""),
            "{err}"
        );
        target.refuse_workspace_name("h2o-10000000-dev").unwrap();
    }
}
