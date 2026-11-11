//! [`RmatPlan`]: the validated numbers of an R-MAT spec.

use kermit_bench::{Probability, RmatSpec};

/// The numbers an R-MAT draw runs on, taken from a spec that
/// [`RmatSpec::validate`] accepted: n = 2^`scale` vertices, m = `edge_factor`
/// × n undirected edges, and the four quadrant probabilities, `d` being what
/// `a`, `b` and `c` leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RmatPlan {
    /// The graph has 2^`scale` vertices.
    scale: u32,
    /// m = `edge_factor` × 2^`scale` undirected edges.
    edge_factor: u32,
    /// The top-left quadrant's probability.
    a: Probability,
    /// The top-right quadrant's probability.
    b: Probability,
    /// The bottom-left quadrant's probability.
    c: Probability,
    /// The bottom-right quadrant's probability, `1 - a - b - c`.
    d: Probability,
}

impl RmatPlan {
    /// The plan of `spec`.
    ///
    /// # Errors
    ///
    /// The first problem [`RmatSpec::validate`] names, so every plan that
    /// exists is one the draw can run: `scale` in `1..=26`, every quadrant
    /// reachable, 2m rows in one batch and m at most half the vertex pairs.
    pub fn from_spec(spec: &RmatSpec) -> anyhow::Result<Self> {
        spec.validate().map_err(anyhow::Error::msg)?;
        // Validation keeps `a + b + c` at most 999_999 ppm, so `d` is at least
        // 1.
        let d = Probability::PPM_PER_ONE - spec.a.ppm() - spec.b.ppm() - spec.c.ppm();
        Ok(Self {
            scale: spec.scale,
            edge_factor: spec.edge_factor,
            a: spec.a,
            b: spec.b,
            c: spec.c,
            d: Probability::from_ppm(d).expect("validate leaves d between 1 and 1_000_000 ppm"),
        })
    }

    /// The graph has 2^`scale` vertices.
    pub fn scale(&self) -> u32 { self.scale }

    /// m / n: the edges per vertex.
    pub fn edge_factor(&self) -> u32 { self.edge_factor }

    /// n = 2^`scale`.
    pub fn vertices(&self) -> u64 { 1u64 << self.scale }

    /// m = `edge_factor` × n, the number of distinct undirected edges.
    pub fn edges(&self) -> u64 { u64::from(self.edge_factor) * self.vertices() }

    /// The top-left quadrant's probability.
    pub fn a(&self) -> Probability { self.a }

    /// The top-right quadrant's probability.
    pub fn b(&self) -> Probability { self.b }

    /// The bottom-left quadrant's probability.
    pub fn c(&self) -> Probability { self.c }

    /// The bottom-right quadrant's probability, `1 - a - b - c`.
    pub fn d(&self) -> Probability { self.d }
}

#[cfg(test)]
pub(crate) mod fixtures {
    //! Plans the draw's tests share.

    use {
        super::RmatPlan,
        kermit_bench::{Probability, RmatOrder, RmatSpec, DEFAULT_RMAT_SEED},
    };

    /// `[a, b, c]` in parts per million: every quadrant equally likely.
    pub(crate) const UNIFORM: [u32; 3] = [250_000, 250_000, 250_000];
    /// `[a, b, c]` in parts per million: a mild skew.
    pub(crate) const MILD: [u32; 3] = [450_000, 220_000, 220_000];
    /// `[a, b, c]` in parts per million: the Graph500 skew.
    pub(crate) const GRAPH500: [u32; 3] = [570_000, 190_000, 190_000];
    /// The three skews of the spec's grid, named.
    pub(crate) const SKEWS: [(&str, [u32; 3]); 3] =
        [("uniform", UNIFORM), ("mild", MILD), ("graph500", GRAPH500)];

    /// A spec of the given scale, edge factor and `[a, b, c]` (ppm), with the
    /// defaults elsewhere.
    pub(crate) fn spec(scale: u32, edge_factor: u32, [a, b, c]: [u32; 3]) -> RmatSpec {
        let ppm = |x| Probability::from_ppm(x).expect("a fixture probability is at most one");
        RmatSpec {
            scale,
            edge_factor,
            a: ppm(a),
            b: ppm(b),
            c: ppm(c),
            seed: DEFAULT_RMAT_SEED,
            order: RmatOrder::Shuffled,
            queries: None,
        }
    }

    /// The plan of [`spec`], which the fixtures keep valid.
    pub(crate) fn plan_for(scale: u32, edge_factor: u32, abc: [u32; 3]) -> RmatPlan {
        RmatPlan::from_spec(&spec(scale, edge_factor, abc)).expect("a fixture plan is valid")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        fixtures::{plan_for, spec, GRAPH500, MILD, SKEWS, UNIFORM},
        *,
    };

    #[test]
    fn the_reference_plan_has_the_spec_numbers() {
        let plan = plan_for(8, 4, GRAPH500);
        assert_eq!(plan.scale(), 8);
        assert_eq!(plan.edge_factor(), 4);
        assert_eq!(plan.vertices(), 256);
        assert_eq!(plan.edges(), 1024);
        assert_eq!(
            (
                plan.a().ppm(),
                plan.b().ppm(),
                plan.c().ppm(),
                plan.d().ppm()
            ),
            (570_000, 190_000, 190_000, 50_000)
        );
        let big = plan_for(10, 16, GRAPH500);
        assert_eq!((big.vertices(), big.edges()), (1024, 16_384));
    }

    #[test]
    fn d_is_what_a_b_and_c_leave() {
        for (name, [a, b, c]) in SKEWS {
            let plan = plan_for(6, 2, [a, b, c]);
            assert_eq!(plan.d().ppm(), 1_000_000 - a - b - c, "{name}");
        }
        assert_eq!(plan_for(6, 2, UNIFORM).d().ppm(), 250_000);
        assert_eq!(plan_for(6, 2, MILD).d().ppm(), 110_000);
    }

    #[test]
    fn from_spec_refuses_what_validate_refuses() {
        let zero = spec(0, 4, GRAPH500);
        let err = RmatPlan::from_spec(&zero).unwrap_err().to_string();
        assert_eq!(err, "rmat generator scale 0 is outside 1..=26");
        assert_eq!(err, zero.validate().unwrap_err());

        // 2^3 = 8 vertices have 28 pairs; 4 × 8 = 32 edges are more than half.
        let dense = spec(3, 4, GRAPH500);
        let err = RmatPlan::from_spec(&dense).unwrap_err().to_string();
        assert_eq!(
            err,
            "rmat generator wants 32 edges, more than half of the 28 vertex pairs at scale 3"
        );
    }
}
