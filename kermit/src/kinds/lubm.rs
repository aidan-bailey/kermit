//! LUBM on the kind layer: `bench gen lubm` and a `kind: lubm` YAML spec run
//! the same `preflight` and `generate`.

use {
    super::BenchmarkKind,
    crate::materialize::vendored_lubm_jar,
    kermit_bench::LubmSpec,
    kermit_rdf::{
        generator::Target,
        lubm::{
            driver::LubmDriverInputs,
            pipeline::{run_lubm_pipeline, LubmPipelineInputs, LubmQuerySpec},
            queries::{lubm_query_specs, lubm_reference_applies},
        },
    },
    std::path::PathBuf,
};

/// The LUBM kind: the LUBM-UBA jar, Univ-Bench entailment, the 14 queries.
pub(crate) struct Lubm;

/// The external tool LUBM needs, as a flag with an environment fallback.
#[derive(clap::Args, Debug, Clone, Default)]
pub(crate) struct LubmTools {
    /// Override the LUBM-UBA jar path (default: vendored)
    #[arg(long, value_name = "PATH", env = "KERMIT_LUBM_JAR")]
    pub(crate) lubm_jar: Option<PathBuf>,
}

/// What `preflight` found: the jar and the queries to translate.
#[derive(Debug)]
pub(crate) struct LubmReady {
    pub(crate) jar: PathBuf,
    pub(crate) queries: Vec<LubmQuerySpec>,
}

/// The queries `names` selects, in the order given; all of `all` when there
/// are no names.
fn select_queries(
    all: Vec<LubmQuerySpec>, names: Option<&[String]>,
) -> anyhow::Result<Vec<LubmQuerySpec>> {
    let Some(names) = names else {
        return Ok(all);
    };
    let mut selected = Vec::with_capacity(names.len());
    for name in names {
        let query = all
            .iter()
            .find(|q| q.name == *name)
            .ok_or_else(|| anyhow::anyhow!("unknown LUBM query: {name}"))?;
        selected.push(query.clone());
    }
    Ok(selected)
}

impl BenchmarkKind for Lubm {
    type Ready = LubmReady;
    type Spec = LubmSpec;
    type Tools = LubmTools;

    const KIND: &'static str = "lubm";

    fn bench_name(spec: &LubmSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("lubm-{}-{tag}", spec.scale))
    }

    fn preflight(spec: &LubmSpec, tools: LubmTools) -> anyhow::Result<LubmReady> {
        let jar = tools.lubm_jar.unwrap_or_else(vendored_lubm_jar);
        if !jar.exists() {
            anyhow::bail!(
                "LUBM-UBA jar not found at {jar:?}; build with `mvn package` in lubm-uba-rs and \
                 copy to kermit-rdf/vendor/lubm-uba/, or override with --lubm-jar / \
                 KERMIT_LUBM_JAR"
            );
        }
        // Reference cardinalities are only attached for LUBM(1, 0).
        let all = lubm_query_specs(lubm_reference_applies(
            spec.scale,
            spec.seed,
            spec.start_index,
        ));
        let queries = select_queries(all, spec.queries.as_deref())?;
        Ok(LubmReady {
            jar,
            queries,
        })
    }

    fn generate(spec: &LubmSpec, ready: &LubmReady, target: Target<'_>) -> anyhow::Result<String> {
        let inputs = LubmPipelineInputs {
            driver: LubmDriverInputs {
                jar_path: &ready.jar,
                scale: spec.scale,
                seed: spec.seed,
                start_index: spec.start_index,
                threads: spec.threads,
                ontology_iri: &spec.ontology,
            },
            out_dir: target.out_dir,
            bench_name: target.bench_name,
            tag: target.tag,
            queries: &ready.queries,
            spec_hash: target.spec_hash,
        };
        let meta =
            run_lubm_pipeline(&inputs).map_err(|e| anyhow::anyhow!("lubm pipeline failed: {e}"))?;
        Ok(format!(
            "pre={}, post={}, derived={}, relations={}, queries={}",
            meta.triple_count_pre_entailment,
            meta.triple_count_post_entailment,
            meta.derived_triple_count,
            meta.relation_count,
            meta.query_count
        ))
    }
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_bench::{LubmSpec, DEFAULT_LUBM_ONTOLOGY},
    };

    fn spec(scale: u32, queries: Option<&[&str]>) -> LubmSpec {
        LubmSpec {
            scale,
            seed: 0,
            threads: 1,
            start_index: 0,
            ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
            queries: queries.map(|names| names.iter().map(|n| (*n).to_string()).collect()),
        }
    }

    /// A path that exists on every host, standing in for the jar: `preflight`
    /// checks that the jar exists and never opens it.
    fn existing_file() -> PathBuf { std::env::current_exe().expect("the test binary has a path") }

    fn tools(jar: PathBuf) -> LubmTools {
        LubmTools {
            lubm_jar: Some(jar),
        }
    }

    fn names(ready: &LubmReady) -> Vec<&str> {
        ready.queries.iter().map(|q| q.name.as_str()).collect()
    }

    #[test]
    fn bench_name_is_scale_and_tag() {
        assert_eq!(
            Lubm::bench_name(&spec(2, None), "dev").unwrap(),
            "lubm-2-dev"
        );
        assert_eq!(
            Lubm::bench_name(&spec(10, None), "a-b").unwrap(),
            "lubm-10-a-b"
        );
    }

    /// The flag's jar is the one `preflight` resolves, and with no `queries`
    /// all fourteen LUBM queries are selected, in order.
    #[test]
    fn preflight_resolves_the_flag_jar_and_selects_every_query() {
        let jar = existing_file();
        let ready = Lubm::preflight(&spec(1, None), tools(jar.clone())).unwrap();
        assert_eq!(ready.jar, jar);
        let selected = names(&ready);
        assert_eq!(selected.len(), 14);
        assert_eq!(selected[0], "q1");
        assert_eq!(selected[13], "q14");
    }

    /// With no flag, `preflight` falls back to the vendored jar, which is
    /// committed, so it exists in every checkout.
    #[test]
    fn preflight_falls_back_to_the_vendored_jar() {
        let ready = Lubm::preflight(&spec(1, None), LubmTools::default()).unwrap();
        assert_eq!(ready.jar, vendored_lubm_jar());
    }

    /// A missing jar is refused before anything is created, and the message
    /// names the path, the flag and the environment variable.
    #[test]
    fn preflight_names_the_flag_and_variable_when_the_jar_is_missing() {
        let missing = PathBuf::from("/nonexistent/lubm-uba.jar");
        let message = Lubm::preflight(&spec(1, None), tools(missing))
            .unwrap_err()
            .to_string();
        assert!(message.contains("/nonexistent/lubm-uba.jar"), "{message}");
        assert!(
            message.contains("--lubm-jar / KERMIT_LUBM_JAR"),
            "{message}"
        );
    }

    /// `queries` selects by name and keeps the order it was given.
    #[test]
    fn preflight_keeps_the_order_of_a_query_subset() {
        let ready = Lubm::preflight(&spec(1, Some(&["q3", "q1"])), tools(existing_file())).unwrap();
        assert_eq!(names(&ready), ["q3", "q1"]);
    }

    #[test]
    fn preflight_refuses_an_unknown_query() {
        let message = Lubm::preflight(&spec(1, Some(&["q1", "q99"])), tools(existing_file()))
            .unwrap_err()
            .to_string();
        assert_eq!(message, "unknown LUBM query: q99");
    }

    /// The paper's reference cardinalities attach only to LUBM(1, 0): another
    /// scale, seed or start index gets none, because they do not generalise.
    #[test]
    fn reference_cardinalities_attach_only_at_lubm_1_0() {
        let expected = |spec: LubmSpec| -> Vec<Option<u64>> {
            Lubm::preflight(&spec, tools(existing_file()))
                .unwrap()
                .queries
                .iter()
                .map(|q| q.expected_cardinality)
                .collect()
        };
        let reference = expected(spec(1, None));
        assert_eq!(reference[0], Some(4), "q1 of LUBM(1, 0) has 4 answers");
        for other in [
            spec(2, None),
            LubmSpec {
                seed: 1,
                ..spec(1, None)
            },
            LubmSpec {
                start_index: 1,
                ..spec(1, None)
            },
        ] {
            assert!(expected(other).iter().all(Option::is_none));
        }
    }
}
