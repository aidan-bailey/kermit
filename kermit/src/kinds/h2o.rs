//! The H2O db-benchmark joins (`kind: h2o`, #95): its benchmark name, its
//! preflight (the key plan of its scale) and its generation through
//! [`kermit_generate::h2o::H2oGenerator`].

use {
    super::{BenchmarkKind, NoTools},
    kermit_bench::H2oSpec,
    kermit_generate::h2o::{H2oGenerator, KeyPlan},
    kermit_rdf::generator::Target,
};

/// The H2O kind. It needs no external tool: nothing is downloaded.
pub(crate) struct H2o;

impl BenchmarkKind for H2o {
    type Ready = KeyPlan;
    type Spec = H2oSpec;
    type Tools = NoTools;

    const KIND: &'static str = "h2o";

    /// `h2o-<scale>-<tag>`, as `bench gen lubm` names `lubm-<scale>-<tag>`.
    /// The seed and the order go to `meta.json`, not the name.
    fn bench_name(spec: &H2oSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("h2o-{}-{tag}", spec.scale))
    }

    /// The key plan of the spec's scale, which is an error below 1,000,000
    /// rows (`small` would have no key).
    fn preflight(spec: &H2oSpec, _tools: NoTools) -> anyhow::Result<KeyPlan> {
        KeyPlan::for_scale(spec.scale)
    }

    fn generate(spec: &H2oSpec, plan: &KeyPlan, target: Target<'_>) -> anyhow::Result<String> {
        let meta = kermit_generate::run(&H2oGenerator::new(target, *plan, spec.seed, spec.order))?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}

#[cfg(test)]
mod tests {
    use {super::*, kermit_bench::H2oOrder};

    fn spec(scale: u32) -> H2oSpec {
        H2oSpec {
            scale,
            seed: 108,
            order: H2oOrder::Shuffled,
        }
    }

    /// `h2o-<scale>-<tag>`, as `bench gen lubm` names `lubm-<scale>-<tag>`.
    #[test]
    fn bench_name_is_scale_and_tag() {
        assert_eq!(
            H2o::bench_name(&spec(10_000_000), "dev").unwrap(),
            "h2o-10000000-dev"
        );
        assert_eq!(
            H2o::bench_name(&spec(12_000_000), "a-b").unwrap(),
            "h2o-12000000-a-b"
        );
    }

    /// The preflight is the key plan: the floor's plan builds, and a scale
    /// whose `small` would have no key is refused, naming the plan.
    #[test]
    fn preflight_is_the_key_plan_of_the_scale() {
        H2o::preflight(&spec(10_000_000), NoTools {}).unwrap();
        let err = H2o::preflight(&spec(999_999), NoTools {}).unwrap_err();
        assert!(err.to_string().contains("small = 0"), "{err:#}");
    }
}
