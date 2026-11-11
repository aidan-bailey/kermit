//! `bench gen`: generate a benchmark on the fly into the cache, where `bench
//! list` and `bench run` discover it.
//!
//! [`GenSubcommand`] is the clap subtree and [`run`] hands it to the one
//! generic driver [`gen`] over [`crate::kinds::BenchmarkKind`], once per kind.
//! Every subcommand takes its spec's flags, its kind's tool flags and
//! [`GenTarget`]'s `--tag` and `--output-dir`. No kind records a `spec_hash`,
//! which is what marks a generation as imperative rather than a workspace
//! YAML's.

use {
    crate::{
        kinds::{
            BenchmarkKind, H2o, Job, Lsqb, LsqbTools, Lubm, LubmTools, NoTools, Rmat, Snap, Watdiv,
            WatdivBasic, WatdivTools,
        },
        materialize::workspace_root,
    },
    clap::Subcommand,
    kermit_bench::BenchmarkDefinition,
    std::path::PathBuf,
};

/// Output flags shared by every `bench gen <kind>`: `--tag` and `--output-dir`.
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
        #[command(flatten)]
        spec: kermit_bench::WatdivSpec,
        #[command(flatten)]
        tools: WatdivTools,
        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate a fresh WatDiv Basic Testing benchmark on the fly: the 20
    /// canonical L/S/F/C queries
    WatdivBasic {
        #[command(flatten)]
        spec: kermit_bench::WatdivBasicSpec,
        #[command(flatten)]
        tools: WatdivTools,
        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate a fresh LUBM benchmark on the fly
    Lubm {
        #[command(flatten)]
        spec: kermit_bench::LubmSpec,
        #[command(flatten)]
        tools: LubmTools,
        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate a SNAP community-graph benchmark (#96)
    Snap {
        #[command(flatten)]
        spec: kermit_bench::SnapSpec,

        #[command(flatten)]
        tools: NoTools,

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

    /// Generate a reproducible R-MAT synthetic graph benchmark
    Rmat {
        #[command(flatten)]
        spec: kermit_bench::RmatSpec,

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
        tools: NoTools,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate an LSQB subgraph-query benchmark (LDBC SNB social network)
    Lsqb {
        #[command(flatten)]
        spec: kermit_bench::LsqbSpec,

        #[command(flatten)]
        tools: LsqbTools,

        #[command(flatten)]
        target: GenTarget,
    },
}

/// Runs a parsed `bench gen <kind>` through its handler.
pub(crate) fn run(subcommand: GenSubcommand) -> anyhow::Result<()> {
    match subcommand {
        | GenSubcommand::Watdiv {
            spec,
            tools,
            target,
        } => gen::<Watdiv>(spec, tools, target),

        | GenSubcommand::WatdivBasic {
            spec,
            tools,
            target,
        } => gen::<WatdivBasic>(spec, tools, target),

        | GenSubcommand::Lubm {
            spec,
            tools,
            target,
        } => gen::<Lubm>(spec, tools, target),

        | GenSubcommand::Snap {
            spec,
            tools,
            target,
        } => gen::<Snap>(spec, tools, target),

        | GenSubcommand::H2o {
            spec,
            tools,
            target,
        } => gen::<H2o>(spec, tools, target),

        | GenSubcommand::Rmat {
            spec,
            tools,
            target,
        } => gen::<Rmat>(spec, tools, target),

        | GenSubcommand::Job {
            spec,
            tools,
            target,
        } => gen::<Job>(spec, tools, target),

        | GenSubcommand::Lsqb {
            spec,
            tools,
            target,
        } => gen::<Lsqb>(spec, tools, target),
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

    /// `--scale` is required and capped at `RMAT_MAX_SCALE`; every other flag
    /// defaults to the YAML default; a flag that is given reaches the spec;
    /// and a value outside any range, a probability that is not a number or
    /// not a whole number of millionths, and a name outside an enum are all
    /// refused at parse time, before the handler runs.
    #[test]
    fn rmat_flags_default_and_enforce_the_range() {
        use kermit_bench::{
            Probability, RmatOrder, RmatSpec, SnapQuery, DEFAULT_RMAT_A, DEFAULT_RMAT_B,
            DEFAULT_RMAT_C, DEFAULT_RMAT_EDGE_FACTOR, DEFAULT_RMAT_SEED,
        };

        let parse = |extra: &[&str]| {
            let mut argv = vec!["kermit", "bench", "gen", "rmat", "--tag", "t"];
            argv.extend_from_slice(extra);
            Cli::try_parse_from(argv)
        };
        let spec_of = |extra: &[&str]| -> RmatSpec {
            let cli = parse(extra).unwrap_or_else(|e| panic!("{extra:?} did not parse: {e}"));
            let Commands::Bench {
                subcommand:
                    BenchSubcommand::Gen {
                        subcommand:
                            GenSubcommand::Rmat {
                                spec, ..
                            },
                    },
                ..
            } = cli.command
            else {
                panic!("not a `bench gen rmat` command");
            };
            spec
        };

        assert_eq!(spec_of(&["--scale", "10"]), RmatSpec {
            scale: 10,
            edge_factor: DEFAULT_RMAT_EDGE_FACTOR,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed: DEFAULT_RMAT_SEED,
            order: RmatOrder::Shuffled,
            queries: None,
        });
        let ppm = |value| Probability::from_ppm(value).unwrap();
        assert_eq!(
            spec_of(&[
                "--scale",
                "26",
                "--edge-factor",
                "1",
                "--a",
                "0.45",
                "--b",
                "0.22",
                "--c",
                "0.22",
                "--seed",
                "7",
                "--order",
                "sorted",
                "--queries",
                "clique4,triangle",
            ]),
            RmatSpec {
                scale: 26,
                edge_factor: 1,
                a: ppm(450_000),
                b: ppm(220_000),
                c: ppm(220_000),
                seed: 7,
                order: RmatOrder::Sorted,
                queries: Some(vec![SnapQuery::Clique4, SnapQuery::Triangle]),
            }
        );

        // The messages name the flag and the value; the probability's own
        // message is clap's `invalid value` text.
        let refused = |extra: &[&str]| -> String {
            let Err(error) = parse(extra) else {
                panic!("{extra:?} was accepted");
            };
            error.to_string()
        };
        let message = refused(&["--scale", "27"]);
        assert!(
            message.contains("--scale") && message.contains("27"),
            "{message}"
        );
        let message = refused(&["--scale", "0"]);
        assert!(
            message.contains("--scale") && message.contains('0'),
            "{message}"
        );
        let message = refused(&["--scale", "10", "--edge-factor", "0"]);
        assert!(message.contains("--edge-factor"), "{message}");
        let message = refused(&["--scale", "10", "--a", "0.1234567"]);
        assert!(
            message.contains("--a")
                && message.contains("0.1234567")
                && message.contains("whole number of millionths"),
            "{message}"
        );
        let message = refused(&["--scale", "10", "--b", "1.5"]);
        assert!(message.contains("outside [0, 1]"), "{message}");
        let message = refused(&["--scale", "10", "--c", "lots"]);
        assert!(message.contains("is not a number"), "{message}");

        let rejected: &[&[&str]] = &[
            // no scale at all
            &[],
            // an order outside the enum, or spelled in another case
            &["--scale", "10", "--order", "random"],
            &["--scale", "10", "--order", "Sorted"],
            // a query outside the enum
            &["--scale", "10", "--queries", "triangle,pentagon"],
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
            | GenSubcommand::Rmat {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Job {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Lubm {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Watdiv {
                spec, ..
            } => spec.into(),
            | GenSubcommand::WatdivBasic {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Lsqb {
                spec, ..
            } => spec.into(),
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
                vec!["rmat", "--scale", "10", "--tag", "t"],
                "kind: rmat\nscale: 10\n".to_string(),
            ),
            (
                vec![
                    "rmat",
                    "--scale",
                    "11",
                    "--edge-factor",
                    "8",
                    "--a",
                    "0.45",
                    "--b",
                    "0.22",
                    "--c",
                    "0.22",
                    "--seed",
                    "7",
                    "--order",
                    "sorted",
                    "--queries",
                    "clique4,triangle",
                    "--tag",
                    "t",
                ],
                "kind: rmat\nscale: 11\nedge_factor: 8\na: 0.45\nb: 0.22\nc: 0.22\nseed: \
                 7\norder: sorted\nqueries: [clique4, triangle]\n"
                    .to_string(),
            ),
            (
                vec!["job", "--template", "6", "--tag", "t"],
                "kind: job\ntemplate: 6\n".to_string(),
            ),
            (
                vec!["lubm", "--scale", "1", "--tag", "t"],
                "kind: lubm\nscale: 1\n".to_string(),
            ),
            (
                vec!["watdiv", "--scale", "7", "--tag", "t"],
                "kind: watdiv\nscale: 7\n".to_string(),
            ),
            (
                vec!["watdiv-basic", "--scale", "7", "--tag", "t"],
                "kind: watdiv-basic\nscale: 7\n".to_string(),
            ),
            (
                vec!["lsqb", "--scale", "0.1", "--tag", "t"],
                "kind: lsqb\nscale: 0.1\n".to_string(),
            ),
            (
                vec![
                    "lsqb",
                    "--scale",
                    "100",
                    "--queries",
                    "q2,q3,q4",
                    "--tag",
                    "t",
                ],
                "kind: lsqb\nscale: 100\nqueries: [q2, q3, q4]\n".to_string(),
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
        assert_ne!(
            parse_gen(&["lsqb", "--scale", "0.1", "--tag", "t"]),
            parse_gen(&["lsqb", "--scale", "1", "--tag", "t"])
        );
        assert_ne!(
            parse_gen(&["rmat", "--scale", "10", "--tag", "t"]),
            parse_gen(&["rmat", "--scale", "10", "--seed", "2", "--tag", "t"])
        );
    }

    /// A stress flag reaches the `watdiv` spec and leaves the others at their
    /// defaults, and the tool flags reach `watdiv-basic`'s tools.
    #[test]
    fn watdiv_stress_and_tool_flags_reach_the_subcommand() {
        use kermit_bench::{GeneratorSpec, WatdivSpec, WatdivStressSpec};

        let GeneratorSpec::Watdiv(WatdivSpec {
            scale,
            stress,
        }) = parse_gen(&[
            "watdiv",
            "--scale",
            "7",
            "--tag",
            "t",
            "--max-query-size",
            "9",
            "--allow-join-vertex",
        ])
        else {
            panic!("`bench gen watdiv` did not give a watdiv spec");
        };
        assert_eq!(scale, 7);
        assert_eq!(stress.max_query_size, 9);
        assert!(stress.allow_join_vertex);
        assert_eq!(
            stress.query_count,
            WatdivStressSpec::default().query_count,
            "an unset flag keeps its default"
        );

        let cli = Cli::try_parse_from([
            "kermit",
            "bench",
            "gen",
            "watdiv-basic",
            "--scale",
            "7",
            "--tag",
            "t",
            "--watdiv-bin",
            "/x/watdiv",
            "--no-bwrap",
        ])
        .expect("the flags parse");
        let Commands::Bench {
            subcommand:
                BenchSubcommand::Gen {
                    subcommand:
                        GenSubcommand::WatdivBasic {
                            tools, ..
                        },
                },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen watdiv-basic` command");
        };
        assert_eq!(tools.watdiv_bin, Some(PathBuf::from("/x/watdiv")));
        assert!(tools.no_bwrap);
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

    fn parse_lubm(extra: &[&str]) -> Result<Cli, clap::Error> {
        let mut argv = vec!["kermit", "bench", "gen", "lubm"];
        argv.extend_from_slice(extra);
        Cli::try_parse_from(argv)
    }

    fn gen_subcommand(cli: Cli) -> GenSubcommand {
        let Commands::Bench {
            subcommand: BenchSubcommand::Gen {
                subcommand,
            },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen` command");
        };
        subcommand
    }

    fn lubm_parts(cli: Cli) -> (kermit_bench::LubmSpec, LubmTools, GenTarget) {
        let GenSubcommand::Lubm {
            spec,
            tools,
            target,
        } = gen_subcommand(cli)
        else {
            panic!("not a `bench gen lubm` command");
        };
        (spec, tools, target)
    }

    /// `--scale` and `--tag` are required and `--scale` is floored at 1;
    /// `--seed`, `--threads`, `--start-index`, `--ontology` and `--queries`
    /// default to the YAML's defaults; `--queries` splits on commas; the tool
    /// flag and the output directory land in `tools` and `target`.
    #[test]
    fn lubm_flags_default_and_require_as_documented() {
        let (spec, _, target) = lubm_parts(parse_lubm(&["--scale", "1", "--tag", "t"]).unwrap());
        assert_eq!(spec, kermit_bench::LubmSpec {
            scale: 1,
            seed: 0,
            threads: 1,
            start_index: 0,
            ontology: kermit_bench::DEFAULT_LUBM_ONTOLOGY.to_string(),
            queries: None,
        });
        assert_eq!(target.tag, "t");
        assert!(target.output_dir.is_none());

        let (spec, tools, target) = lubm_parts(
            parse_lubm(&[
                "--scale",
                "3",
                "--tag",
                "t",
                "--seed",
                "7",
                "--threads",
                "4",
                "--start-index",
                "2",
                "--ontology",
                "http://example.com/onto",
                "--queries",
                "q1,q14",
                "--lubm-jar",
                "/x/lubm-uba.jar",
                "--output-dir",
                "/y",
            ])
            .unwrap(),
        );
        assert_eq!(
            (spec.scale, spec.seed, spec.threads, spec.start_index),
            (3, 7, 4, 2)
        );
        assert_eq!(spec.ontology, "http://example.com/onto");
        assert_eq!(
            spec.queries,
            Some(vec!["q1".to_string(), "q14".to_string()])
        );
        assert_eq!(tools.lubm_jar, Some(PathBuf::from("/x/lubm-uba.jar")));
        assert_eq!(target.output_dir, Some(PathBuf::from("/y")));

        let rejected: &[&[&str]] = &[
            // no scale, no tag, a zero scale
            &["--tag", "t"],
            &["--scale", "1"],
            &["--scale", "0", "--tag", "t"],
        ];
        for args in rejected {
            assert!(parse_lubm(args).is_err(), "{args:?} should be rejected");
        }
    }

    /// A missing jar fails in `preflight`, before `GenTarget::prepare` creates
    /// the benchmark directory.
    #[test]
    fn a_missing_lubm_jar_fails_before_any_directory_is_made() {
        let out = tempfile::tempdir().unwrap();
        let cli = parse_lubm(&[
            "--scale",
            "1",
            "--tag",
            "zz-no-jar",
            "--lubm-jar",
            "/nonexistent/lubm-uba.jar",
            "--output-dir",
            out.path().to_str().unwrap(),
        ])
        .unwrap();
        let message = run(gen_subcommand(cli)).unwrap_err().to_string();
        assert!(
            message.contains("--lubm-jar / KERMIT_LUBM_JAR"),
            "{message}"
        );
        assert_eq!(
            std::fs::read_dir(out.path()).unwrap().count(),
            0,
            "no directory may exist before the jar is found"
        );
    }
}
