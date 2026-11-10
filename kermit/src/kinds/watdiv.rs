//! The WatDiv kinds: `watdiv` (the stress workload,
//! `kermit_rdf::pipeline::run_pipeline`) and `watdiv-basic` (the 20 canonical
//! L/S/F/C templates, `run_basic_pipeline`). Both drive the vendored `watdiv`
//! binary, so they share one [`WatdivTools`], one [`WatdivReady`] and one
//! `preflight`.

use {
    super::BenchmarkKind,
    crate::materialize::vendored_watdiv_root,
    kermit_bench::{WatdivBasicSpec, WatdivSpec},
    kermit_rdf::{
        driver::{DriverInputs, StressParams},
        generator::Target,
        pipeline::{run_basic_pipeline, run_pipeline, PipelineInputs, PipelineMeta},
    },
    std::path::PathBuf,
};

/// The WatDiv binary and its sandbox, each a flag with an environment fallback,
/// which clap reads on both paths (`bench gen`, and `materialize` through
/// `tools_from_env`).
#[derive(clap::Args, Debug, Clone, Default)]
pub(crate) struct WatdivTools {
    /// Override the watdiv binary path (default: vendored)
    #[arg(long, value_name = "PATH", env = "KERMIT_WATDIV_BIN")]
    pub(crate) watdiv_bin: Option<PathBuf>,

    /// Skip the bwrap sandbox; requires host /usr/share/dict/words.
    /// `KERMIT_NO_BWRAP` is a boolean: unset, `0`, `false`, `no`, `off` or
    /// empty keep bwrap, anything else skips it
    #[arg(
        long,
        env = "KERMIT_NO_BWRAP",
        value_parser = clap::builder::FalseyValueParser::new()
    )]
    pub(crate) no_bwrap: bool,
}

/// What `preflight` found: the binary, the vendor root, the vendor's `files`
/// directory and `MODEL.txt`, and whether to sandbox.
#[derive(Debug)]
pub(crate) struct WatdivReady {
    bin: PathBuf,
    vendor: PathBuf,
    files: PathBuf,
    model: PathBuf,
    use_bwrap: bool,
}

/// Resolves the binary (flag or variable, else the vendored one) and checks it
/// exists, creating and deleting nothing.
fn locate(tools: WatdivTools) -> anyhow::Result<WatdivReady> {
    let vendor = vendored_watdiv_root();
    let bin = tools
        .watdiv_bin
        .unwrap_or_else(|| vendor.join("bin/Release/watdiv"));
    if !bin.exists() {
        anyhow::bail!("watdiv binary not found at {bin:?} (set --watdiv-bin or KERMIT_WATDIV_BIN)");
    }
    Ok(WatdivReady {
        bin,
        files: vendor.join("files"),
        model: vendor.join("MODEL.txt"),
        vendor,
        use_bwrap: !tools.no_bwrap,
    })
}

/// `bench gen`'s summary: both pipelines return the same `PipelineMeta`.
fn summary(meta: &PipelineMeta) -> String {
    format!(
        "triples={}, relations={}, queries={}",
        meta.triple_count, meta.relation_count, meta.query_count
    )
}

/// The pipeline inputs both kinds share: the vendored binary, files and model
/// from `ready`, and what differs per kind (the stress parameters and the
/// number of queries per template).
fn pipeline_inputs<'a>(
    ready: &'a WatdivReady, scale: u32, stress: StressParams, query_count_per_template: u32,
    target: Target<'a>,
) -> PipelineInputs<'a> {
    PipelineInputs {
        driver: DriverInputs {
            watdiv_bin: &ready.bin,
            vendor_files: &ready.files,
            model_file: &ready.model,
            scale,
            stress,
            query_count_per_template,
            use_bwrap: ready.use_bwrap,
        },
        out_dir: target.out_dir,
        bench_name: target.bench_name,
        tag: target.tag,
        spec_hash: target.spec_hash,
    }
}

/// What the stress workload hands the pipeline from its spec: the stress
/// parameters and the number of queries per template (the spec's
/// `query_count`).
fn stress_workload(spec: &WatdivSpec) -> (StressParams, u32) {
    let stress = &spec.stress;
    (
        StressParams {
            max_query_size: stress.max_query_size,
            query_count: stress.query_count,
            constants_per_query: stress.constants_per_query,
            allow_join_vertex: stress.allow_join_vertex,
        },
        stress.query_count,
    )
}

/// What the Basic workload hands the pipeline: basic templates ignore stress
/// parameters (the defaults are recorded in `meta.json` only for provenance),
/// and one concrete query per template gives the 20 canonical L/S/F/C
/// queries.
fn basic_workload() -> (StressParams, u32) { (StressParams::default(), 1) }

/// The WatDiv stress workload (`benchmarks/watdiv-stress-*.yml`, `bench gen
/// watdiv`).
pub(crate) struct Watdiv;

impl BenchmarkKind for Watdiv {
    type Ready = WatdivReady;
    type Spec = WatdivSpec;
    type Tools = WatdivTools;

    const KIND: &'static str = "watdiv";

    fn bench_name(spec: &WatdivSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("watdiv-stress-{}-{tag}", spec.scale))
    }

    fn preflight(_spec: &WatdivSpec, tools: WatdivTools) -> anyhow::Result<WatdivReady> {
        locate(tools)
    }

    fn generate(
        spec: &WatdivSpec, ready: &WatdivReady, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let (stress, query_count_per_template) = stress_workload(spec);
        let inputs = pipeline_inputs(ready, spec.scale, stress, query_count_per_template, target);
        let meta =
            run_pipeline(&inputs).map_err(|e| anyhow::anyhow!("watdiv pipeline failed: {e}"))?;
        Ok(summary(&meta))
    }
}

/// The WatDiv Basic Testing workload (`benchmarks/watdiv-basic.yml`, `bench gen
/// watdiv-basic`).
pub(crate) struct WatdivBasic;

impl BenchmarkKind for WatdivBasic {
    type Ready = WatdivReady;
    type Spec = WatdivBasicSpec;
    type Tools = WatdivTools;

    const KIND: &'static str = "watdiv-basic";

    fn bench_name(spec: &WatdivBasicSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("watdiv-basic-{}-{tag}", spec.scale))
    }

    fn preflight(_spec: &WatdivBasicSpec, tools: WatdivTools) -> anyhow::Result<WatdivReady> {
        locate(tools)
    }

    fn generate(
        spec: &WatdivBasicSpec, ready: &WatdivReady, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let testsuite = ready.vendor.join("testsuite");
        let (stress, query_count_per_template) = basic_workload();
        let inputs = pipeline_inputs(ready, spec.scale, stress, query_count_per_template, target);
        let meta = run_basic_pipeline(&inputs, &testsuite)
            .map_err(|e| anyhow::anyhow!("watdiv basic pipeline failed: {e}"))?;
        Ok(summary(&meta))
    }
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        clap::{Args, FromArgMatches},
        kermit_bench::{WatdivBasicSpec, WatdivSpec, WatdivStressSpec},
    };

    fn stress_spec(scale: u32) -> WatdivSpec {
        WatdivSpec {
            scale,
            stress: WatdivStressSpec::default(),
        }
    }

    #[test]
    fn bench_names_follow_the_kind_the_scale_and_the_tag() {
        assert_eq!(
            Watdiv::bench_name(&stress_spec(100), "dev").unwrap(),
            "watdiv-stress-100-dev"
        );
        assert_eq!(
            WatdivBasic::bench_name(
                &WatdivBasicSpec {
                    scale: 3
                },
                "dev"
            )
            .unwrap(),
            "watdiv-basic-3-dev"
        );
    }

    #[test]
    fn a_missing_binary_names_the_flag_and_the_variable() {
        let tools = WatdivTools {
            watdiv_bin: Some(PathBuf::from("/nonexistent/watdiv")),
            no_bwrap: false,
        };
        let stress = Watdiv::preflight(&stress_spec(1), tools.clone()).unwrap_err();
        let basic = WatdivBasic::preflight(
            &WatdivBasicSpec {
                scale: 1,
            },
            tools,
        )
        .unwrap_err();
        for message in [stress.to_string(), basic.to_string()] {
            assert!(message.contains("/nonexistent/watdiv"), "{message}");
            assert!(message.contains("--watdiv-bin"), "{message}");
            assert!(message.contains("KERMIT_WATDIV_BIN"), "{message}");
        }
    }

    #[test]
    fn a_found_binary_is_ready_and_no_bwrap_switches_the_sandbox_off() {
        // Any existing file passes the check; `preflight` never runs it.
        let exe = std::env::current_exe().unwrap();
        let ready = |no_bwrap| {
            Watdiv::preflight(&stress_spec(1), WatdivTools {
                watdiv_bin: Some(exe.clone()),
                no_bwrap,
            })
            .unwrap()
        };
        let sandboxed = ready(false);
        let bare = ready(true);
        assert!(sandboxed.use_bwrap);
        assert!(!bare.use_bwrap);
        assert_eq!(sandboxed.bin, exe);
        assert_eq!(sandboxed.vendor, vendored_watdiv_root());
    }

    #[test]
    fn the_stress_workload_maps_each_spec_field_to_its_own_parameter() {
        // Four distinct values, so a swap of any two u32 fields shows.
        let spec = WatdivSpec {
            scale: 9,
            stress: WatdivStressSpec {
                max_query_size: 11,
                query_count: 13,
                constants_per_query: 17,
                allow_join_vertex: true,
            },
        };
        let (stress, per_template) = stress_workload(&spec);
        assert_eq!(stress.max_query_size, 11);
        assert_eq!(stress.query_count, 13);
        assert_eq!(stress.constants_per_query, 17);
        assert!(stress.allow_join_vertex);
        assert_eq!(per_template, 13);
    }

    #[test]
    fn the_basic_workload_asks_one_query_per_template_under_default_stress() {
        let (stress, per_template) = basic_workload();
        let default = StressParams::default();
        assert_eq!(stress.max_query_size, default.max_query_size);
        assert_eq!(stress.query_count, default.query_count);
        assert_eq!(stress.constants_per_query, default.constants_per_query);
        assert_eq!(stress.allow_join_vertex, default.allow_join_vertex);
        assert_eq!(per_template, 1);
    }

    #[test]
    fn no_bwrap_reads_its_variable_as_a_boolean() {
        // kermit's own argument, so the test fails if its `value_parser`
        // changes.
        let command = WatdivTools::augment_args(clap::Command::new("t"));
        let argument = command
            .get_arguments()
            .find(|a| a.get_id() == "no_bwrap")
            .expect("WatdivTools has a no_bwrap argument");
        // `ValueParser::parse_ref` is crate-private, so kermit's own parser
        // is handed to a probe argument that takes its value on the command
        // line.
        let probe = clap::Command::new("t").arg(
            clap::Arg::new("value")
                .long("value")
                .num_args(1)
                .value_parser(argument.get_value_parser().clone()),
        );
        let parse = |value: &str| -> bool {
            let matches = probe
                .clone()
                .try_get_matches_from(["t", "--value", value])
                .unwrap_or_else(|e| panic!("{value:?} must parse: {e}"));
            *matches.get_one::<bool>("value").expect("a bool")
        };
        for off in ["0", "false", "no", "off", ""] {
            assert!(!parse(off), "{off:?}");
        }
        for on in ["1", "true", "yes"] {
            assert!(parse(on), "{on:?}");
        }
    }

    #[test]
    fn the_tool_flags_parse_under_their_documented_spellings() {
        let command = WatdivTools::augment_args(clap::Command::new("t"));
        let matches = command
            .try_get_matches_from(["t", "--no-bwrap", "--watdiv-bin", "/x/watdiv"])
            .unwrap();
        let tools = WatdivTools::from_arg_matches(&matches).unwrap();
        assert!(tools.no_bwrap);
        assert_eq!(tools.watdiv_bin, Some(PathBuf::from("/x/watdiv")));
    }
}
