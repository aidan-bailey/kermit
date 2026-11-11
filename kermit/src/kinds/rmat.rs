//! The R-MAT synthetic graphs (`kind: rmat`): its benchmark name, its
//! preflight (the plan of its spec) and its generation through
//! [`kermit_generate::rmat::RmatGenerator`].

use {
    super::{BenchmarkKind, NoTools},
    kermit_bench::RmatSpec,
    kermit_generate::rmat::{RmatGenerator, RmatPlan},
    kermit_rdf::generator::Target,
};

/// The R-MAT kind. It needs no external tool: nothing is downloaded.
pub(crate) struct Rmat;

impl BenchmarkKind for Rmat {
    type Ready = RmatPlan;
    type Spec = RmatSpec;
    type Tools = NoTools;

    const KIND: &'static str = "rmat";

    /// `rmat-<scale>-<tag>`, as `bench gen h2o` names `h2o-<scale>-<tag>`.
    /// The skew, the seed and the order go to `meta.json`, not the name.
    fn bench_name(spec: &RmatSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("rmat-{}-{tag}", spec.scale))
    }

    /// The plan of the spec, which is an error for a spec that
    /// `RmatSpec::validate` refuses. It creates and deletes no file.
    fn preflight(spec: &RmatSpec, _tools: NoTools) -> anyhow::Result<RmatPlan> {
        RmatPlan::from_spec(spec)
    }

    fn generate(spec: &RmatSpec, plan: &RmatPlan, target: Target<'_>) -> anyhow::Result<String> {
        let generator = RmatGenerator::new(
            target,
            *plan,
            spec.seed,
            spec.order,
            spec.queries.as_deref(),
        );
        let meta = kermit_generate::run(&generator)?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_bench::{
            Probability, RmatOrder, SnapQuery, DEFAULT_RMAT_A, DEFAULT_RMAT_B, DEFAULT_RMAT_C,
            DEFAULT_RMAT_EDGE_FACTOR, DEFAULT_RMAT_SEED,
        },
        std::fs,
    };

    /// A valid spec at `scale`: the defaults (Graph500 skew, edge factor 16).
    fn spec(scale: u32) -> RmatSpec {
        RmatSpec {
            scale,
            edge_factor: DEFAULT_RMAT_EDGE_FACTOR,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed: DEFAULT_RMAT_SEED,
            order: RmatOrder::Shuffled,
            queries: None,
        }
    }

    fn ppm(value: u32) -> Probability { Probability::from_ppm(value).expect("a valid probability") }

    /// `rmat-<scale>-<tag>`, as `bench gen h2o` names `h2o-<scale>-<tag>`. The
    /// skew, the seed and the order go to `meta.json`, not the name.
    #[test]
    fn bench_name_is_scale_and_tag() {
        assert_eq!(Rmat::bench_name(&spec(10), "dev").unwrap(), "rmat-10-dev");
        assert_eq!(Rmat::bench_name(&spec(24), "a-b").unwrap(), "rmat-24-a-b");
        let skewed = RmatSpec {
            seed: 9,
            order: RmatOrder::Sorted,
            a: ppm(250_000),
            b: ppm(250_000),
            c: ppm(250_000),
            ..spec(10)
        };
        assert_eq!(Rmat::bench_name(&skewed, "dev").unwrap(), "rmat-10-dev");
    }

    /// The preflight is the plan of the spec: its vertex and edge counts are
    /// the spec's `2^scale` and `edge_factor * 2^scale`.
    #[test]
    fn preflight_builds_the_plan_of_a_valid_spec() {
        let plan = Rmat::preflight(&spec(10), NoTools {}).unwrap();
        assert_eq!(plan.vertices(), 1024);
        assert_eq!(plan.edges(), 16_384);
        let plan = Rmat::preflight(
            &RmatSpec {
                edge_factor: 3,
                ..spec(6)
            },
            NoTools {},
        )
        .unwrap();
        assert_eq!(plan.vertices(), 64);
        assert_eq!(plan.edges(), 192);
    }

    /// An invalid spec is refused by the preflight with `RmatSpec::validate`'s
    /// message: a scale outside 1..=26, probabilities summing above 1 (a
    /// negative `d`), and more edges than half the vertex pairs.
    #[test]
    fn preflight_refuses_an_invalid_spec_with_its_message() {
        let err = Rmat::preflight(&spec(27), NoTools {}).unwrap_err();
        assert!(
            format!("{err:#}").contains("rmat generator scale 27 is outside 1..=26"),
            "{err:#}"
        );

        let over_one = RmatSpec {
            a: ppm(500_000),
            b: ppm(300_000),
            c: ppm(300_000),
            ..spec(10)
        };
        let err = Rmat::preflight(&over_one, NoTools {}).unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains("rmat generator d = "), "{message}");
        assert!(
            message.contains("must each be at least 0.000001"),
            "{message}"
        );

        let too_dense = RmatSpec {
            edge_factor: 8,
            ..spec(4)
        };
        let err = Rmat::preflight(&too_dense, NoTools {}).unwrap_err();
        assert!(
            format!("{err:#}").contains(
                "rmat generator wants 128 edges, more than half of the 120 vertex pairs at scale 4"
            ),
            "{err:#}"
        );
    }

    /// `generate` writes the one `edge` relation and only the selected
    /// queries, and reports both counts in `bench gen`'s summary.
    #[test]
    fn generate_writes_one_relation_and_the_selected_queries() {
        let parent = tempfile::tempdir().unwrap();
        let dir = parent.path().join("rmat-6-t");
        fs::create_dir_all(&dir).unwrap();
        let subset = RmatSpec {
            edge_factor: 2,
            queries: Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]),
            ..spec(6)
        };
        let plan = Rmat::preflight(&subset, NoTools {}).unwrap();
        let summary = Rmat::generate(&subset, &plan, Target {
            out_dir: &dir,
            bench_name: "rmat-6-t",
            tag: "t",
            spec_hash: None,
        })
        .unwrap();
        assert_eq!(summary, "relations=1, queries=2");
        assert!(dir.join("edge.parquet").is_file());
        assert!(dir.join("meta.json").is_file());
    }
}
