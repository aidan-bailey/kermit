//! The generated-benchmark kinds: one [`BenchmarkKind`] per generator, shared
//! by `bench gen <kind>` (`bench::gen::gen`) and by the YAML path
//! (`materialize::regenerate`), so a kind's naming, tools, preflight and
//! generation are written once.
//!
//! A kind is a marker type in its own file (`h2o.rs`: [`H2o`]) implementing
//! [`BenchmarkKind`] over its `kermit_bench` spec struct. Three sites name the
//! marker: `bench::gen::run`, `materialize::dispatch` and
//! `materialize::kind_name`. The tests' hand-written marker lists
//! (`kinds_agree_across_yaml_cli_and_dispatch` and
//! `tool_flags_name_their_environment_variables`) name it too.

use kermit_bench::GeneratorSpec;

mod h2o;
mod job;
mod lsqb;
mod lubm;
mod rmat;
mod snap;
mod watdiv;

pub(crate) use {
    h2o::H2o,
    job::Job,
    lsqb::{Lsqb, LsqbTools},
    lubm::{Lubm, LubmTools},
    rmat::Rmat,
    snap::Snap,
    watdiv::{Watdiv, WatdivBasic, WatdivTools},
};

/// One generated-benchmark kind: how `bench gen <kind>` names it, and how both
/// `bench gen` and `materialize` turn its spec into a cache directory.
pub(crate) trait BenchmarkKind {
    /// The YAML `kind` and the `bench gen` subcommand (`"h2o"`).
    const KIND: &'static str;
    /// The kind's spec (`kermit_bench::H2oSpec`).
    type Spec: Into<GeneratorSpec> + Clone;
    /// External-tool overrides, each a flag with an environment fallback
    /// (`--watdiv-bin` / `KERMIT_WATDIV_BIN`); `NoTools` for a kind with none.
    type Tools: clap::Args + clap::FromArgMatches;
    /// What `preflight` found: a resolved binary or jar, a located DuckDB.
    type Ready;
    /// `bench gen`'s benchmark name (`h2o-{scale}-{tag}`).
    fn bench_name(spec: &Self::Spec, tag: &str) -> anyhow::Result<String>;
    /// Checks the host can run the generator. Creates and deletes no file.
    fn preflight(spec: &Self::Spec, tools: Self::Tools) -> anyhow::Result<Self::Ready>;
    /// Writes the benchmark into `target.out_dir`; returns `bench gen`'s
    /// summary.
    fn generate(
        spec: &Self::Spec, ready: &Self::Ready, target: kermit_rdf::generator::Target<'_>,
    ) -> anyhow::Result<String>;
}

/// The tools of a kind that needs none: it adds no flag to its subcommand.
#[derive(clap::Args, Debug, Clone, Copy, Default)]
pub(crate) struct NoTools {}

/// Reads a kind's tools from nothing but the environment: parses `T` from an
/// empty argument list through the same clap definition `bench gen` flattens
/// into its subcommand, so every field takes its `env` fallback or its
/// default. `materialize` has no flags, and this gives it the semantics
/// `bench gen` has.
pub(crate) fn tools_from_env<T: clap::Args + clap::FromArgMatches>() -> anyhow::Result<T> {
    let matches = T::augment_args(clap::Command::new("kermit")).try_get_matches_from(["kermit"])?;
    Ok(T::from_arg_matches(&matches)?)
}

/// A test-only kind that records the order its steps run in, so a driver's
/// ordering is checked rather than assumed. It reuses H2O's spec; its
/// `preflight` can be made to fail, and nothing it does touches the disk.
#[cfg(test)]
pub(crate) mod testing {
    use {
        super::{BenchmarkKind, NoTools},
        kermit_bench::H2oSpec,
        kermit_rdf::generator::Target,
        std::cell::{Cell, RefCell},
    };

    thread_local! {
        static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static FAIL_PREFLIGHT: Cell<bool> = const { Cell::new(false) };
        static NAME_IS_TAG: Cell<bool> = const { Cell::new(false) };
    }

    /// Clears this thread's log, makes `preflight` succeed again and
    /// `bench_name` return `probe-{tag}` again.
    pub(crate) fn reset() {
        LOG.with_borrow_mut(Vec::clear);
        FAIL_PREFLIGHT.set(false);
        NAME_IS_TAG.set(false);
    }

    /// Appends `step` to this thread's log.
    pub(crate) fn record(step: impl Into<String>) {
        LOG.with_borrow_mut(|log| log.push(step.into()));
    }

    /// Returns and clears this thread's log.
    pub(crate) fn take_log() -> Vec<String> { LOG.with_borrow_mut(std::mem::take) }

    /// Makes `Probe::preflight` fail until the next [`reset`].
    pub(crate) fn fail_preflight() { FAIL_PREFLIGHT.set(true); }

    /// Makes `Probe::bench_name` return the tag itself until the next
    /// [`reset`], so a test can name a benchmark a workspace YAML uses.
    pub(crate) fn name_is_tag() { NAME_IS_TAG.set(true); }

    /// A valid spec (H2O's floor, seed and order).
    pub(crate) fn spec() -> H2oSpec {
        H2oSpec {
            scale: kermit_bench::H2O_MIN_SCALE,
            seed: kermit_bench::DEFAULT_H2O_SEED,
            order: kermit_bench::H2oOrder::Shuffled,
        }
    }

    /// The recording kind: `bench_name` is `probe-{tag}` (the tag itself
    /// after [`name_is_tag`]), `preflight` and `generate` log themselves.
    pub(crate) struct Probe;

    impl BenchmarkKind for Probe {
        type Ready = ();
        type Spec = H2oSpec;
        type Tools = NoTools;

        const KIND: &'static str = "probe";

        fn bench_name(_spec: &H2oSpec, tag: &str) -> anyhow::Result<String> {
            Ok(if NAME_IS_TAG.get() {
                tag.to_string()
            } else {
                format!("probe-{tag}")
            })
        }

        fn preflight(_spec: &H2oSpec, _tools: NoTools) -> anyhow::Result<()> {
            record("preflight");
            anyhow::ensure!(!FAIL_PREFLIGHT.get(), "probe preflight failed");
            Ok(())
        }

        fn generate(_spec: &H2oSpec, _ready: &(), target: Target<'_>) -> anyhow::Result<String> {
            record(format!(
                "generate tag={} spec_hash={:?} dir_exists={}",
                target.tag,
                target.spec_hash,
                target.out_dir.is_dir()
            ));
            Ok("probe".to_string())
        }
    }
}

#[cfg(test)]
mod env_tests {
    use {super::*, std::path::PathBuf};

    /// A tool set of one environment-backed flag and one plain flag, each
    /// with an environment variable nothing sets.
    #[derive(clap::Args, Debug)]
    struct Sample {
        #[arg(long, value_name = "PATH", env = "KERMIT_KINDS_TEST_NEVER_SET")]
        path: Option<PathBuf>,
        #[arg(long)]
        flag: bool,
    }

    /// A set environment variable reaches the field that names it, through
    /// the same clap definition. The variable is unique to this test.
    #[test]
    fn tools_from_env_reads_the_environment() {
        #[derive(clap::Args, Debug)]
        struct Set {
            #[arg(long, value_name = "PATH", env = "KERMIT_KINDS_TEST_SET_BY_TEST")]
            path: Option<PathBuf>,
        }

        std::env::set_var("KERMIT_KINDS_TEST_SET_BY_TEST", "/some/tool");
        let set = tools_from_env::<Set>().unwrap();
        std::env::remove_var("KERMIT_KINDS_TEST_SET_BY_TEST");
        assert_eq!(set.path, Some(PathBuf::from("/some/tool")));
    }

    /// An empty argument list gives every field its default, and `NoTools`
    /// parses too: this is the semantics both `bench gen` and `materialize`
    /// share for a kind's tools.
    #[test]
    fn tools_from_env_gives_the_defaults() {
        let sample = tools_from_env::<Sample>().unwrap();
        assert_eq!(sample.path, None);
        assert!(!sample.flag);
        tools_from_env::<NoTools>().unwrap();
    }
}

#[cfg(test)]
mod tests {
    use {
        super::{BenchmarkKind, H2o, Job, Lsqb, Lubm, Rmat, Snap, Watdiv, WatdivBasic},
        crate::{materialize::kind_name, Cli},
        clap::{Args, CommandFactory},
        kermit_bench::{BenchmarkDefinition, GeneratorSpec},
        std::{
            collections::{BTreeMap, BTreeSet},
            fs,
            path::Path,
        },
    };

    /// Every committed `benchmarks/*.yml` with a `generator:` block: its file
    /// name, the `kind` its YAML writes (read from the raw YAML, so it does not
    /// pass through the typed spec under test) and the spec it parses to.
    fn committed_generators() -> Vec<(String, String, GeneratorSpec)> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("the kermit crate is inside the workspace")
            .join("benchmarks");
        let mut files: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "yml"))
            .collect();
        files.sort();
        let mut found = Vec::new();
        for path in files {
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = fs::read_to_string(&path).unwrap();
            let yaml: serde_yaml::Value =
                serde_yaml::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"));
            let Some(generator) = yaml.get("generator") else {
                continue;
            };
            let kind = generator
                .get("kind")
                .and_then(|kind| kind.as_str())
                .unwrap_or_else(|| panic!("{file}: its generator block has no kind"))
                .to_string();
            let definition: BenchmarkDefinition =
                serde_yaml::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"));
            let spec = definition
                .generator
                .unwrap_or_else(|| panic!("{file}: a generator block that parsed to no spec"));
            found.push((file, kind, spec));
        }
        found
    }

    #[test]
    fn kinds_agree_across_yaml_cli_and_dispatch() {
        let committed = committed_generators();
        assert!(
            !committed.is_empty(),
            "no committed benchmark has a generator block"
        );
        let yaml_kinds: BTreeSet<String> =
            committed.iter().map(|(_, kind, _)| kind.clone()).collect();

        let cli = Cli::command();
        let generate = cli
            .find_subcommand("bench")
            .and_then(|bench| bench.find_subcommand("gen"))
            .expect("`bench gen` is a subcommand");
        let cli_kinds: BTreeSet<String> = generate
            .get_subcommands()
            .map(|subcommand| subcommand.get_name().to_string())
            .filter(|name| name != "help")
            .collect();
        assert!(!cli_kinds.is_empty(), "`bench gen` has no subcommands");

        let marker_kinds: BTreeSet<String> = [
            H2o::KIND,
            Snap::KIND,
            Job::KIND,
            Lsqb::KIND,
            Lubm::KIND,
            Rmat::KIND,
            Watdiv::KIND,
            WatdivBasic::KIND,
        ]
        .into_iter()
        .map(str::to_string)
        .collect();

        assert_eq!(
            yaml_kinds, cli_kinds,
            "the `kind` values of the committed benchmarks/*.yml and the `bench gen` subcommands \
             differ: a kind needs a subcommand and a committed YAML (recipe steps 5 and 6, \
             .claude/skills/add-benchmark/kind.md)"
        );
        assert_eq!(
            marker_kinds, cli_kinds,
            "the `KIND` constants and the `bench gen` subcommands differ"
        );
        for (file, kind, spec) in &committed {
            assert_eq!(
                kind_name(spec),
                kind,
                "{file}: `kind_name` of its spec is not the `kind` its YAML writes"
            );
        }
    }

    /// `K`'s tool arguments as `--flag` (without dashes) to environment
    /// variable. Reads the `Command` clap builds from `K::Tools`; sets nothing.
    fn tool_env<K: BenchmarkKind>() -> BTreeMap<String, String> {
        <K::Tools as Args>::augment_args(clap::Command::new("kermit"))
            .get_arguments()
            .map(|arg| {
                let flag = arg
                    .get_long()
                    .unwrap_or_else(|| panic!("{}: a tool argument has no long flag", K::KIND))
                    .to_string();
                let variable = arg
                    .get_env()
                    .unwrap_or_else(|| {
                        panic!("{}: --{flag} names no environment variable", K::KIND)
                    })
                    .to_string_lossy()
                    .into_owned();
                (flag, variable)
            })
            .collect()
    }

    fn table(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(flag, variable)| (flag.to_string(), variable.to_string()))
            .collect()
    }

    #[test]
    fn tool_flags_name_their_environment_variables() {
        let watdiv = table(&[
            ("watdiv-bin", "KERMIT_WATDIV_BIN"),
            ("no-bwrap", "KERMIT_NO_BWRAP"),
        ]);
        assert_eq!(tool_env::<Watdiv>(), watdiv);
        assert_eq!(tool_env::<WatdivBasic>(), watdiv);
        assert_eq!(
            tool_env::<Lubm>(),
            table(&[("lubm-jar", "KERMIT_LUBM_JAR")])
        );
        // The kinds with no external tool to override have no tool argument.
        assert_eq!(tool_env::<H2o>(), table(&[]));
        assert_eq!(tool_env::<Snap>(), table(&[]));
        assert_eq!(tool_env::<Job>(), table(&[]));
        assert_eq!(
            tool_env::<Lsqb>(),
            table(&[("lsqb-mirror", "KERMIT_LSQB_MIRROR")])
        );
        assert_eq!(tool_env::<Rmat>(), table(&[]));
    }
}
