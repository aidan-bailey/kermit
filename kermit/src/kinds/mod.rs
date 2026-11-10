//! The generated-benchmark kinds: one [`BenchmarkKind`] per generator, shared
//! by `bench gen <kind>` (`bench::gen::gen`) and by the YAML path
//! (`materialize::regenerate`), so a kind's naming, tools, preflight and
//! generation are written once.
//!
//! A kind is a marker type in its own file (`h2o.rs`: [`H2o`]) implementing
//! [`BenchmarkKind`] over its `kermit_bench` spec struct. The `GeneratorSpec`
//! match in `materialize::dispatch`, `materialize::kind_name` and the
//! `GenSubcommand` variant are the three sites that name the marker.

use kermit_bench::GeneratorSpec;

mod h2o;
mod job;
mod snap;

pub(crate) use {h2o::H2o, job::Job, snap::Snap};
mod lubm;
pub(crate) use lubm::{Lubm, LubmTools};

mod watdiv;

pub(crate) use watdiv::{Watdiv, WatdivBasic, WatdivTools};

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
