//! YAML-schema Serde types for benchmark definitions.
//!
//! Each benchmark lives in a single YAML file with one [`BenchmarkDefinition`]
//! at the top level. The schema is documented in the workspace
//! `benchmarks/README.md`.

use {
    crate::error::BenchError,
    std::{
        collections::HashSet,
        path::{Component, Path},
    },
};

/// Number of canonical LUBM queries (`q1`..`q14`, paper Appendix A). The domain
/// constant lives here so the accepted range and its error messages agree.
const LUBM_QUERY_COUNT: u32 = 14;

/// The JOB templates a `kind: job` spec may name: the benchmark has 33 (Leis
/// et al., VLDB 2015). Mirrors `kermit_generate::job::TEMPLATES`, which this
/// crate cannot name (it is a leaf); a test in the `kermit` binary pins the
/// two together.
const JOB_TEMPLATES: std::ops::RangeInclusive<u8> = 1..=33;

/// A benchmark definition loaded from a YAML file.
///
/// A benchmark is either *static* — `relations` and `queries` are populated
/// directly from the YAML — or *generated* — `generator` describes how to
/// materialise the data on demand via a `kermit-rdf` pipeline. The two are
/// mutually exclusive; [`BenchmarkDefinition::validate`] enforces the XOR.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct BenchmarkDefinition {
    /// Unique benchmark name. Must match the filename stem.
    pub name: String,
    /// Human-readable description, shown in `bench list` output.
    pub description: String,
    /// The relations referenced by this benchmark's queries. Empty for a
    /// generator-driven YAML; the relations are produced by the generator
    /// pipeline and recorded in the cache-side `benchmark.yml`.
    #[serde(default)]
    pub relations: Vec<RelationSource>,
    /// One or more named queries to run against the relations. Empty for a
    /// generator-driven YAML; the queries are produced by the generator
    /// pipeline.
    #[serde(default)]
    pub queries: Vec<QueryDefinition>,
    /// Optional declarative generator spec. When present, `bench run` runs
    /// the corresponding generator (a `kermit-rdf` pipeline or a
    /// `kermit-generate` one) on first invocation and caches the artefacts;
    /// subsequent runs short-circuit on the cached `meta.json` if the spec
    /// hash matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<GeneratorSpec>,
}

/// A declarative generator spec. Tagged on the `kind` field
/// (`kind: watdiv`, `kind: watdiv-basic`, `kind: lubm`, `kind: snap`,
/// `kind: h2o`, `kind: job`, `kind: lsqb` or `kind: rmat`). Each variant wraps
/// its kind's spec struct, which holds the kind's fields and checks them
/// (`validate`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum GeneratorSpec {
    /// Drives the WatDiv pipeline (`kermit_rdf::pipeline::run_pipeline`).
    Watdiv(WatdivSpec),
    /// Drives the WatDiv Basic Testing workload.
    WatdivBasic(WatdivBasicSpec),
    /// Drives the LUBM pipeline
    /// (`kermit_rdf::lubm::pipeline::run_lubm_pipeline`).
    Lubm(LubmSpec),
    /// Drives the SNAP generator (`kermit_generate::snap::SnapGenerator`).
    Snap(SnapSpec),
    /// Drives the H2O generator (`kermit_generate::h2o::H2oGenerator`).
    H2o(H2oSpec),
    /// Drives the Join Order Benchmark generator
    /// (`kermit_generate::job::JobGenerator`).
    Job(JobSpec),
    /// Drives the LSQB generator (`kermit_generate::lsqb::LsqbGenerator`).
    Lsqb(LsqbSpec),
    /// Drives the R-MAT generator (`kermit_generate::rmat::RmatGenerator`).
    Rmat(RmatSpec),
}

/// The fields of `kind: watdiv`: the WatDiv pipeline
/// (`kermit_rdf::pipeline::run_pipeline`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct WatdivSpec {
    /// Scale factor passed to `watdiv -d` (>= 1).
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Scale factor passed to watdiv -d (>= 1)"
        )
    )]
    pub scale: u32,
    /// Stress-template parameters. Defaults to the same values as the
    /// `bench gen watdiv` CLI defaults.
    #[serde(default)]
    #[cfg_attr(feature = "clap", command(flatten))]
    pub stress: WatdivStressSpec,
}

/// The fields of `kind: watdiv-basic`: the WatDiv Basic Testing workload, the
/// 20 canonical L/S/F/C query templates
/// (`kermit_rdf::pipeline::run_basic_pipeline`). It carries no stress
/// parameters: the templates are fixed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct WatdivBasicSpec {
    /// Scale factor passed to `watdiv -d` (>= 1).
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Scale factor passed to watdiv -d (>= 1)"
        )
    )]
    pub scale: u32,
}

/// The fields of `kind: lubm`: the LUBM pipeline
/// (`kermit_rdf::lubm::pipeline::run_lubm_pipeline`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct LubmSpec {
    /// Universities to generate (`-u`); must be >= 1.
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Number of universities to generate (`-u`); must be >= 1"
        )
    )]
    pub scale: u32,
    /// RNG seed (`-s`). Default `0`.
    #[serde(default = "default_lubm_seed")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            default_value_t = default_lubm_seed(),
            help = "RNG seed (`-s`). Default 0 matches LUBM-UBA's documented default"
        )
    )]
    pub seed: u32,
    /// Worker thread count (`-t`). Default `1` for reproducibility.
    #[serde(default = "default_lubm_threads")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            default_value_t = default_lubm_threads(),
            help = "Worker thread count (`-t`). Default 1 for reproducibility"
        )
    )]
    pub threads: u32,
    /// Starting university index (`-i`). Default `0`.
    #[serde(default)]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            default_value_t = 0,
            help = "Starting university index (`-i`)"
        )
    )]
    pub start_index: u32,
    /// Ontology IRI (`--ontology`). Default
    /// [`DEFAULT_LUBM_ONTOLOGY`].
    #[serde(default = "default_lubm_ontology")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "URL",
            default_value = DEFAULT_LUBM_ONTOLOGY,
            help = "Ontology IRI used as the base URL for generated entity IRIs; the canonical \
                    Univ-Bench TBox URL by default"
        )
    )]
    pub ontology: String,
    /// Optional subset of the 14 LUBM queries to run, by stem
    /// (`q1` … `q14`). `None` or omitted = all 14.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "Q",
            value_delimiter = ',',
            help = "Queries to run, comma-separated stems q1 … q14 (default: all 14)"
        )
    )]
    pub queries: Option<Vec<String>>,
}

/// The fields of `kind: snap`: the SNAP generator
/// (`kermit_generate::snap::SnapGenerator`), one symmetric `edge` relation
/// from a SNAP community edge list and the four SNAP queries with their exact
/// counts. Names the graph with `graph`, or a `url` and the `sha256` of the
/// `.gz` it serves; exactly one of the two ([`SnapSpec::validate`] enforces
/// it).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct SnapSpec {
    /// A named graph with a pinned download.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_enum,
            required_unless_present = "url",
            conflicts_with_all = ["url", "sha256"],
            help = "A named graph with a pinned download"
        )
    )]
    pub graph: Option<SnapGraph>,
    /// A SNAP edge-list `.gz` to download instead of a named graph.
    /// Needs `sha256`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "URL",
            requires = "sha256",
            help = "A SNAP edge-list `.gz` URL; requires --sha256"
        )
    )]
    pub url: Option<String>,
    /// SHA-256 of the `.gz` at `url`, 64 lowercase hex characters. The
    /// spec hash covers this text, not the file, so a `url` must pin
    /// its content here. Forbidden with `graph`, which carries its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "HEX",
            requires = "url",
            help = "SHA-256 of the `.gz` at --url (64 lowercase hex)"
        )
    )]
    pub sha256: Option<String>,
    /// Optional subset of the four queries, in the order to emit them.
    /// `None` or omitted = all four, in [`SnapQuery::ALL`] order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_enum,
            value_delimiter = ',',
            help = "Queries to emit, comma-separated (default: all four)"
        )
    )]
    pub queries: Option<Vec<SnapQuery>>,
}

/// The fields of `kind: lsqb`: the LSQB generator
/// (`kermit_generate::lsqb::LsqbGenerator`), the LDBC SNB social network at one
/// scale factor as binary and unary relations, and LSQB's queries Q1 to Q4 with
/// LSQB's published counts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct LsqbSpec {
    /// The scale factor; YAML `scale: 0.1` or `scale: "0.1"`.
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_enum,
            value_name = "SF",
            help = "LSQB scale factor: example, 0.1, 0.3, 1, 3, 10, 30, 100 or 300"
        )
    )]
    pub scale: LsqbScale,
    /// Optional subset of the four queries, in the order to emit them.
    /// `None` or omitted = all four, in [`LsqbQuery::ALL`] order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_enum,
            value_delimiter = ',',
            help = "Queries to emit, comma-separated (default: all four)"
        )
    )]
    pub queries: Option<Vec<LsqbQuery>>,
}

/// The fields of `kind: h2o`: the H2O generator
/// (`kermit_generate::h2o::H2oGenerator`), six relations from db-benchmark's
/// join data generator (J1) at `scale` rows, and the queries q1, q2 and q5
/// with their exact counts. All three fields are always serialized, so all
/// three feed `spec_hash`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct H2oSpec {
    /// N, the rows of `x`. At least [`H2O_MIN_SCALE`].
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(i64::from(H2O_MIN_SCALE)..),
            help = "N, the rows of the fact table `x` (at least 10000000, upstream's floor)"
        )
    )]
    pub scale: u32,
    /// Default [`DEFAULT_H2O_SEED`] (upstream's `set.seed(108)`).
    #[serde(default = "default_h2o_seed")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "SEED",
            default_value_t = DEFAULT_H2O_SEED,
            help = "Random seed (default: upstream's 108)"
        )
    )]
    pub seed: u32,
    /// Default [`H2oOrder::Shuffled`].
    #[serde(default)]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_enum,
            default_value_t = H2oOrder::Shuffled,
            help = "Row order of every relation"
        )
    )]
    pub order: H2oOrder,
}

/// The fields of `kind: job`: the Join Order Benchmark generator
/// (`kermit_generate::job::JobGenerator`), every variant of one JOB template
/// over IMDb, with each alias's filters applied during generation. It has no
/// `scale`: the template picks the queries and so the data.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct JobSpec {
    /// The JOB template, `1` to `33`.
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u8)
                .range(i64::from(*JOB_TEMPLATES.start())..=i64::from(*JOB_TEMPLATES.end())),
            help = "The JOB template to generate, 1-33: every variant of it (`6` is `6a`-`6f`) \
                    becomes one query of the benchmark"
        )
    )]
    pub template: u8,
}

/// The fields of `kind: rmat`: the R-MAT generator
/// (`kermit_generate::rmat::RmatGenerator`), one symmetric `edge` relation of
/// exactly `edge_factor` x 2^`scale` distinct undirected edges drawn by
/// classic R-MAT (Chakrabarti, Zhan and Faloutsos, SDM 2004), and the four
/// SNAP queries with their exact counts. `a`, `b` and `c` are the
/// probabilities of the top-left, top-right and bottom-left quadrants and
/// `d = 1 - a - b - c` the bottom-right's, so they set the skew. Every field
/// but `queries` is always serialized, so all of them feed `spec_hash`;
/// [`RmatSpec::validate`] checks them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct RmatSpec {
    /// `log2` of the vertex count: the graph has 2^`scale` vertices. `1` to
    /// [`RMAT_MAX_SCALE`] parses, but scales 1 and 2 never validate (their
    /// vertex pairs are too few for even an edge factor of 1 to stay within
    /// half of them), so 3 is the smallest usable scale.
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..=i64::from(RMAT_MAX_SCALE)),
            help = "log2 of the vertex count: 2^N vertices (3 to 26; 1 and 2 are too small)"
        )
    )]
    pub scale: u32,
    /// Edges per vertex: m = `edge_factor` x 2^`scale` distinct undirected
    /// edges. Default [`DEFAULT_RMAT_EDGE_FACTOR`].
    #[serde(default = "default_rmat_edge_factor")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..),
            default_value_t = DEFAULT_RMAT_EDGE_FACTOR,
            help = "Distinct undirected edges per vertex (default 16, Graph500's)"
        )
    )]
    pub edge_factor: u32,
    /// The top-left quadrant's probability. Default [`DEFAULT_RMAT_A`].
    #[serde(default = "default_rmat_a")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "P",
            default_value_t = DEFAULT_RMAT_A,
            help = "Top-left quadrant probability, a whole number of millionths (default 0.57)"
        )
    )]
    pub a: Probability,
    /// The top-right quadrant's probability. Default [`DEFAULT_RMAT_B`].
    #[serde(default = "default_rmat_b")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "P",
            default_value_t = DEFAULT_RMAT_B,
            help = "Top-right quadrant probability, a whole number of millionths (default 0.19)"
        )
    )]
    pub b: Probability,
    /// The bottom-left quadrant's probability. Default [`DEFAULT_RMAT_C`].
    #[serde(default = "default_rmat_c")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "P",
            default_value_t = DEFAULT_RMAT_C,
            help = "Bottom-left quadrant probability, a whole number of millionths (default \
                    0.19); the bottom-right's is 1 - a - b - c"
        )
    )]
    pub c: Probability,
    /// Default [`DEFAULT_RMAT_SEED`].
    #[serde(default = "default_rmat_seed")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "SEED",
            default_value_t = DEFAULT_RMAT_SEED,
            help = "Random seed (default 1)"
        )
    )]
    pub seed: u32,
    /// Default [`RmatOrder::Shuffled`].
    #[serde(default)]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_enum,
            default_value_t = RmatOrder::Shuffled,
            help = "Row order of the edge relation"
        )
    )]
    pub order: RmatOrder,
    /// Optional subset of the four queries, in the order to emit them.
    /// `None` or omitted = all four, in [`SnapQuery::ALL`] order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_enum,
            value_delimiter = ',',
            help = "Queries to emit, comma-separated (default: all four)"
        )
    )]
    pub queries: Option<Vec<SnapQuery>>,
}

impl WatdivSpec {
    /// Checks the spec, naming the first problem: the scale must be >= 1.
    ///
    /// # Errors
    ///
    /// Returns the reason the spec is invalid.
    pub fn validate(&self) -> Result<(), String> {
        if self.scale == 0 {
            return Err("watdiv generator scale must be >= 1".to_string());
        }
        Ok(())
    }
}

impl WatdivBasicSpec {
    /// Checks the spec, naming the first problem: the scale must be >= 1.
    ///
    /// # Errors
    ///
    /// Returns the reason the spec is invalid.
    pub fn validate(&self) -> Result<(), String> {
        if self.scale == 0 {
            return Err("watdiv-basic generator scale must be >= 1".to_string());
        }
        Ok(())
    }
}

impl LubmSpec {
    /// Checks the spec, naming the first problem: the scale must be >= 1, the
    /// ontology non-empty, and `queries`, when given, a non-empty list of
    /// distinct names from `q1` to `q14`.
    ///
    /// # Errors
    ///
    /// Returns the reason the spec is invalid.
    pub fn validate(&self) -> Result<(), String> {
        if self.scale == 0 {
            return Err("lubm generator scale must be >= 1".to_string());
        }
        if self.ontology.is_empty() {
            return Err("lubm generator ontology must not be empty".to_string());
        }
        if let Some(qs) = &self.queries {
            if qs.is_empty() {
                return Err(format!(
                    "lubm generator queries list must be non-empty if provided (omit to run all \
                     {LUBM_QUERY_COUNT})"
                ));
            }
            let mut seen = HashSet::new();
            for q in qs {
                if !is_valid_lubm_query_name(q) {
                    return Err(format!(
                        "lubm generator query '{q}' is not one of q1..q{LUBM_QUERY_COUNT}"
                    ));
                }
                if !seen.insert(q) {
                    return Err(format!("duplicate lubm query name: {q}"));
                }
            }
        }
        Ok(())
    }
}

impl SnapSpec {
    /// Checks the spec, naming the first problem: exactly one of `graph` and
    /// `url`; a `url` that is http(s) with a 64-character lowercase hex
    /// `sha256`; no `sha256` beside a `graph`; and `queries`, when given,
    /// non-empty and without repeats.
    ///
    /// # Errors
    ///
    /// Returns the reason the spec is invalid.
    pub fn validate(&self) -> Result<(), String> {
        match (&self.graph, &self.url) {
            | (Some(_), Some(_)) => {
                return Err("snap generator takes `graph` or `url`, not both".to_string());
            },
            | (None, None) => {
                return Err("snap generator needs `graph` or `url`".to_string());
            },
            | (Some(_), None) => {
                if self.sha256.is_some() {
                    return Err(
                        "snap generator `sha256` is only for `url`; a named `graph` carries its \
                         own pinned digest"
                            .to_string(),
                    );
                }
            },
            | (None, Some(url)) => {
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return Err(format!(
                        "snap generator url '{url}' must start with http:// or https://"
                    ));
                }
                match &self.sha256 {
                    | None => {
                        return Err("snap generator `url` requires `sha256`: the spec hash \
                                    covers the spec, not the file"
                            .to_string());
                    },
                    | Some(digest) if !is_sha256_hex(digest) => {
                        return Err(format!(
                            "snap generator sha256 must be 64 lowercase hex characters, got \
                             '{digest}'"
                        ));
                    },
                    | Some(_) => {},
                }
            },
        }
        if let Some(qs) = &self.queries {
            if qs.is_empty() {
                return Err(
                    "snap generator queries list must be non-empty if provided (omit to run all \
                     four)"
                        .to_string(),
                );
            }
            let mut seen = HashSet::new();
            for q in qs {
                if !seen.insert(*q) {
                    return Err(format!(
                        "snap generator query '{}' is listed twice",
                        q.name()
                    ));
                }
            }
        }
        Ok(())
    }
}

impl LsqbSpec {
    /// Checks the spec: `queries`, when given, is non-empty and has no
    /// repeats.
    ///
    /// # Errors
    ///
    /// Returns the reason the spec is invalid.
    pub fn validate(&self) -> Result<(), String> {
        if let Some(queries) = &self.queries {
            if queries.is_empty() {
                return Err(
                    "lsqb generator queries list must be non-empty if provided (omit to run all \
                     four)"
                        .to_string(),
                );
            }
            let mut seen = HashSet::new();
            for query in queries {
                if !seen.insert(*query) {
                    return Err(format!(
                        "lsqb generator query '{}' is listed twice",
                        query.name()
                    ));
                }
            }
        }
        Ok(())
    }
}

impl H2oSpec {
    /// Checks the spec, naming the first problem: the scale is at least
    /// [`H2O_MIN_SCALE`].
    ///
    /// # Errors
    ///
    /// Returns the reason the spec is invalid.
    pub fn validate(&self) -> Result<(), String> {
        let scale = self.scale;
        if scale < H2O_MIN_SCALE {
            return Err(format!(
                "h2o generator scale {scale} is below the floor {H2O_MIN_SCALE}: upstream's join \
                 data generator needs N >= 1e7, below which `small` (N / 1e6 keys) has no \
                 left-only or right-only key"
            ));
        }
        Ok(())
    }
}

impl JobSpec {
    /// Checks the spec, naming the first problem: the template is one of the
    /// 33 JOB templates.
    ///
    /// # Errors
    ///
    /// Returns the reason the spec is invalid.
    pub fn validate(&self) -> Result<(), String> {
        if !JOB_TEMPLATES.contains(&self.template) {
            return Err(format!(
                "job generator template must be in {}..={}",
                JOB_TEMPLATES.start(),
                JOB_TEMPLATES.end()
            ));
        }
        Ok(())
    }
}

impl RmatSpec {
    /// Checks the spec, naming the first problem, in this order: the scale is
    /// `1..=`[`RMAT_MAX_SCALE`]; the edge factor is at least 1; `a`, `b`, `c`
    /// and `d = 1 - a - b - c` are each at least one millionth (all four
    /// quadrants reachable, so every vertex pair can be drawn); the `2m` rows
    /// fit one `Tuples` batch (at most `u32::MAX`, the largest `RowId`); `m`
    /// is at most half the `n(n - 1) / 2` possible undirected pairs, so the
    /// redraw loop stays far from saturation; and `queries`, when given, is
    /// non-empty and without repeats. Here n = 2^`scale` and
    /// m = `edge_factor` x n.
    ///
    /// # Errors
    ///
    /// Returns the reason the spec is invalid.
    pub fn validate(&self) -> Result<(), String> {
        let scale = self.scale;
        if !(1..=RMAT_MAX_SCALE).contains(&scale) {
            return Err(format!(
                "rmat generator scale {scale} is outside 1..={RMAT_MAX_SCALE}"
            ));
        }
        let edge_factor = self.edge_factor;
        if edge_factor == 0 {
            return Err("rmat generator edge_factor must be at least 1".to_string());
        }
        let (a, b, c) = (
            i64::from(self.a.ppm()),
            i64::from(self.b.ppm()),
            i64::from(self.c.ppm()),
        );
        let d = i64::from(Probability::PPM_PER_ONE) - a - b - c;
        for (name, ppm) in [("a", a), ("b", b), ("c", c), ("d", d)] {
            if ppm < 1 {
                return Err(format!(
                    "rmat generator {name} = {}; a, b, c and d must each be at least 0.000001",
                    ppm as f64 / f64::from(Probability::PPM_PER_ONE)
                ));
            }
        }
        // `scale` is at most 26 here, so every product below fits `u64`.
        let n = 1_u64 << scale;
        let m = u64::from(edge_factor) * n;
        let rows = 2 * m;
        if rows > u64::from(u32::MAX) {
            return Err(format!(
                "rmat generator has {rows} rows at scale {scale} and edge_factor {edge_factor}, \
                 more than one batch holds ({})",
                u32::MAX
            ));
        }
        let pairs = n * (n - 1) / 2;
        if rows > pairs {
            return Err(format!(
                "rmat generator wants {m} edges, more than half of the {pairs} vertex pairs at \
                 scale {scale}"
            ));
        }
        if let Some(qs) = &self.queries {
            if qs.is_empty() {
                return Err(
                    "rmat generator queries list must be non-empty if provided (omit to run all \
                     four)"
                        .to_string(),
                );
            }
            let mut seen = HashSet::new();
            for q in qs {
                if !seen.insert(*q) {
                    return Err(format!(
                        "rmat generator query '{}' is listed twice",
                        q.name()
                    ));
                }
            }
        }
        Ok(())
    }
}

impl From<WatdivSpec> for GeneratorSpec {
    fn from(spec: WatdivSpec) -> Self { Self::Watdiv(spec) }
}

impl From<WatdivBasicSpec> for GeneratorSpec {
    fn from(spec: WatdivBasicSpec) -> Self { Self::WatdivBasic(spec) }
}

impl From<LubmSpec> for GeneratorSpec {
    fn from(spec: LubmSpec) -> Self { Self::Lubm(spec) }
}

impl From<SnapSpec> for GeneratorSpec {
    fn from(spec: SnapSpec) -> Self { Self::Snap(spec) }
}

impl From<H2oSpec> for GeneratorSpec {
    fn from(spec: H2oSpec) -> Self { Self::H2o(spec) }
}

impl From<JobSpec> for GeneratorSpec {
    fn from(spec: JobSpec) -> Self { Self::Job(spec) }
}

impl From<LsqbSpec> for GeneratorSpec {
    fn from(spec: LsqbSpec) -> Self { Self::Lsqb(spec) }
}

impl From<RmatSpec> for GeneratorSpec {
    fn from(spec: RmatSpec) -> Self { Self::Rmat(spec) }
}

/// A SNAP community graph with a pinned download (Yang & Leskovec, ICDM 2012).
///
/// The YAML and command-line spelling is kebab case (`graph: com-amazon`);
/// [`SnapGraph::name`] returns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum SnapGraph {
    /// `com-amazon`: the Amazon product co-purchasing network.
    #[cfg_attr(
        feature = "clap",
        value(help = "The Amazon product co-purchasing communities (`com-amazon`)")
    )]
    ComAmazon,
    /// `com-dblp`: the DBLP collaboration network.
    #[cfg_attr(
        feature = "clap",
        value(help = "The DBLP collaboration communities (`com-dblp`)")
    )]
    ComDblp,
    /// `com-youtube`: the YouTube social network.
    #[cfg_attr(
        feature = "clap",
        value(help = "The YouTube social communities (`com-youtube`)")
    )]
    ComYoutube,
}

impl SnapGraph {
    /// Every named graph, in this order.
    pub const ALL: [SnapGraph; 3] = [Self::ComAmazon, Self::ComDblp, Self::ComYoutube];

    /// The YAML and CLI spelling: `com-amazon`, `com-dblp`, `com-youtube`.
    pub fn name(self) -> &'static str {
        match self {
            | Self::ComAmazon => "com-amazon",
            | Self::ComDblp => "com-dblp",
            | Self::ComYoutube => "com-youtube",
        }
    }

    /// The pinned download: its URL and the SHA-256 of the `.gz` it serves
    /// (64 lowercase hex characters).
    pub fn source(self) -> (&'static str, &'static str) {
        match self {
            | Self::ComAmazon => (
                "https://snap.stanford.edu/data/bigdata/communities/com-amazon.ungraph.txt.gz",
                "bb4b9fcf549c9174049e885e9a0a4057c9724846e7297c4a1ea299b8e92eec34",
            ),
            | Self::ComDblp => (
                "https://snap.stanford.edu/data/bigdata/communities/com-dblp.ungraph.txt.gz",
                "9eb0bd30312ddd04e2624f7c36c0983a2e99b116f0385be5a7fce6d6170f4cb3",
            ),
            | Self::ComYoutube => (
                "https://snap.stanford.edu/data/bigdata/communities/com-youtube.ungraph.txt.gz",
                "dff1b97ba7d2fa9c59884b67dcd2275e717ff9501f86ed82ce6582ed4971f3e0",
            ),
        }
    }
}

/// One of the four SNAP queries (spec § Workload).
///
/// The YAML and command-line spelling is kebab case (`queries: [triangle,
/// clique4]`); [`SnapQuery::name`] returns it, and it is also the query's name
/// in the generated `benchmark.yml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum SnapQuery {
    /// Six times the triangle count.
    #[cfg_attr(
        feature = "clap",
        value(help = "`edge(A, B), edge(B, C), edge(A, C)`: 6 x the triangles")
    )]
    Triangle,
    /// Three-step walks, vertices may repeat.
    #[cfg_attr(
        feature = "clap",
        value(help = "The 3-step walks (vertices may repeat)")
    )]
    Path3,
    /// Closed four-step walks, `tr(A⁴)`.
    #[cfg_attr(feature = "clap", value(help = "The closed 4-step walks, tr(A^4)"))]
    Cycle4,
    /// Twenty-four times the 4-clique count.
    #[cfg_attr(feature = "clap", value(help = "24 x the 4-cliques"))]
    Clique4,
}

impl SnapQuery {
    /// Every query, in the default order a spec without `queries` uses.
    pub const ALL: [SnapQuery; 4] = [Self::Triangle, Self::Path3, Self::Cycle4, Self::Clique4];

    /// The YAML, CLI and query name: `triangle`, `path3`, `cycle4`, `clique4`.
    pub fn name(self) -> &'static str {
        match self {
            | Self::Triangle => "triangle",
            | Self::Path3 => "path3",
            | Self::Cycle4 => "cycle4",
            | Self::Clique4 => "clique4",
        }
    }
}

/// An LSQB scale factor (the LDBC SNB scale of LSQB's data sets).
///
/// `Example` is LDBC's tiny example data set, vendored with kermit; the other
/// eight are the scale factors kermit pins a digest for. The canonical text
/// ([`LsqbScale::as_str`]) is the YAML and command-line spelling, the text in
/// the archive's file name and the text in the benchmark's name. YAML also
/// accepts a number (`scale: 0.1`, `scale: 1`), which is formatted and matched
/// against the canonical texts, and the spec always serialises the string, so
/// `scale: 0.1` and `scale: "0.1"` have one `spec_hash`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
pub enum LsqbScale {
    /// LDBC's `example` data set (vendored; nothing is downloaded).
    #[cfg_attr(feature = "clap", value(name = "example"))]
    Example,
    /// Scale factor 0.1.
    #[cfg_attr(feature = "clap", value(name = "0.1"))]
    Sf0_1,
    /// Scale factor 0.3.
    #[cfg_attr(feature = "clap", value(name = "0.3"))]
    Sf0_3,
    /// Scale factor 1.
    #[cfg_attr(feature = "clap", value(name = "1"))]
    Sf1,
    /// Scale factor 3.
    #[cfg_attr(feature = "clap", value(name = "3"))]
    Sf3,
    /// Scale factor 10.
    #[cfg_attr(feature = "clap", value(name = "10"))]
    Sf10,
    /// Scale factor 30.
    #[cfg_attr(feature = "clap", value(name = "30"))]
    Sf30,
    /// Scale factor 100.
    #[cfg_attr(feature = "clap", value(name = "100"))]
    Sf100,
    /// Scale factor 300.
    #[cfg_attr(feature = "clap", value(name = "300"))]
    Sf300,
}

impl LsqbScale {
    /// Every scale, smallest first.
    pub const ALL: [LsqbScale; 9] = [
        Self::Example,
        Self::Sf0_1,
        Self::Sf0_3,
        Self::Sf1,
        Self::Sf3,
        Self::Sf10,
        Self::Sf30,
        Self::Sf100,
        Self::Sf300,
    ];

    /// The canonical text: `example`, `0.1`, `0.3`, `1`, `3`, `10`, `30`,
    /// `100` or `300`.
    pub fn as_str(self) -> &'static str {
        match self {
            | Self::Example => "example",
            | Self::Sf0_1 => "0.1",
            | Self::Sf0_3 => "0.3",
            | Self::Sf1 => "1",
            | Self::Sf3 => "3",
            | Self::Sf10 => "10",
            | Self::Sf30 => "30",
            | Self::Sf100 => "100",
            | Self::Sf300 => "300",
        }
    }
}

impl std::fmt::Display for LsqbScale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for LsqbScale {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|scale| scale.as_str() == text)
            .ok_or_else(|| {
                format!(
                    "unknown LSQB scale factor {text:?}; expected one of {}",
                    Self::ALL.map(Self::as_str).join(", ")
                )
            })
    }
}

impl serde::Serialize for LsqbScale {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for LsqbScale {
    /// A string, or a YAML integer or float: an integer is formatted with
    /// `{}`, a float with `f64`'s shortest round-trip `{}` (`1.0` is `1`,
    /// `0.1` is `0.1`), and the text is matched against [`LsqbScale::ALL`].
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ScaleVisitor;

        impl serde::de::Visitor<'_> for ScaleVisitor {
            type Value = LsqbScale;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an LSQB scale factor, as a string or a number")
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<LsqbScale, E> {
                text.parse().map_err(E::custom)
            }

            fn visit_u64<E: serde::de::Error>(self, number: u64) -> Result<LsqbScale, E> {
                format!("{number}").parse().map_err(E::custom)
            }

            fn visit_i64<E: serde::de::Error>(self, number: i64) -> Result<LsqbScale, E> {
                format!("{number}").parse().map_err(E::custom)
            }

            fn visit_f64<E: serde::de::Error>(self, number: f64) -> Result<LsqbScale, E> {
                format!("{number}").parse().map_err(E::custom)
            }
        }

        deserializer.deserialize_any(ScaleVisitor)
    }
}

/// One of LSQB's queries that kermit's Datalog can express: `q1` to `q4`
/// (Q5 and Q6 need `!=`, and Q7 to Q9 are out of scope).
///
/// The YAML and command-line spelling is kebab case (`queries: [q2, q3]`);
/// [`LsqbQuery::name`] returns it, and it is also the query's name in the
/// generated `benchmark.yml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum LsqbQuery {
    /// A 9-join path from a country to a tag class.
    Q1,
    /// A 4-cycle: a comment replying to a post by a person the comment's
    /// author knows.
    Q2,
    /// A triangle of `knows` edges between people in cities of one country.
    Q3,
    /// A star around a message: its tag, creator, a reply and a like.
    Q4,
}

impl LsqbQuery {
    /// Every query, in the default order a spec without `queries` uses.
    pub const ALL: [LsqbQuery; 4] = [Self::Q1, Self::Q2, Self::Q3, Self::Q4];

    /// The YAML, CLI and query name: `q1`, `q2`, `q3`, `q4`.
    pub fn name(self) -> &'static str {
        match self {
            | Self::Q1 => "q1",
            | Self::Q2 => "q2",
            | Self::Q3 => "q3",
            | Self::Q4 => "q4",
        }
    }
}

/// The smallest H2O scale: upstream's floor. Below N = 1e7, `small` (N / 1e6
/// keys) has no left-only or right-only key.
pub const H2O_MIN_SCALE: u32 = 10_000_000;

/// The default H2O seed: upstream's `set.seed(108)`.
pub const DEFAULT_H2O_SEED: u32 = 108;

/// The row order of every relation an H2O generator writes (#101's
/// input-order axis).
///
/// The YAML and command-line spelling is kebab case (`order: sorted`);
/// [`H2oOrder::name`] returns it.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize,
)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum H2oOrder {
    /// The order the generator draws rows in, as upstream writes them.
    #[cfg_attr(
        feature = "clap",
        value(help = "Each relation's rows in the order they are drawn (upstream's)")
    )]
    #[default]
    Shuffled,
    /// Each relation's rows sorted lexicographically (`Tuples::sort`), the
    /// order the sorted tries build in. The draws are the same as
    /// `Shuffled`'s.
    #[cfg_attr(
        feature = "clap",
        value(help = "Each relation's rows sorted, the order the sorted tries build in")
    )]
    Sorted,
}

impl H2oOrder {
    /// Every order, in this order.
    pub const ALL: [H2oOrder; 2] = [Self::Shuffled, Self::Sorted];

    /// The YAML and CLI spelling: `shuffled`, `sorted`.
    pub fn name(self) -> &'static str {
        match self {
            | Self::Shuffled => "shuffled",
            | Self::Sorted => "sorted",
        }
    }
}

/// How far a decimal may sit from a whole number of parts per million and
/// still name it: the rounding error of the `f64` a decimal is read through,
/// not a fraction of a millionth.
const WHOLE_PPM_TOLERANCE: f64 = 1e-6;

/// A probability in `[0, 1]`, held as a whole number of parts per million.
///
/// Spec types derive `Eq` and are hashed through their YAML, so a probability
/// cannot be an `f64` field; and the generator draws integers and compares
/// them with integer thresholds, so it has no floating point at all. The YAML
/// and the command line still write a decimal (`a: 0.57`, `--a 0.57`).
/// Reading accepts a decimal only if it is finite, in `[0, 1]` and a whole
/// number of millionths (`0.1234567` is refused, not rounded); writing is the
/// `f64` `ppm / 1e6`, which `serde_yaml` prints in its shortest form (`0.57`),
/// so the spec hash text is stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Probability(u32);

impl Probability {
    /// Parts per million in one: the scale of a `Probability`.
    pub const PPM_PER_ONE: u32 = 1_000_000;

    /// The probability of `ppm` parts per million, or `None` above one.
    pub const fn from_ppm(ppm: u32) -> Option<Self> {
        if ppm <= Self::PPM_PER_ONE {
            Some(Self(ppm))
        } else {
            None
        }
    }

    /// The probability in parts per million, at most
    /// [`Probability::PPM_PER_ONE`].
    pub const fn ppm(self) -> u32 { self.0 }

    /// The probability a decimal names; the one rule `FromStr` and
    /// `Deserialize` share.
    fn from_f64(x: f64) -> Result<Self, String> {
        if !x.is_finite() {
            return Err(format!("probability {x} is not a number"));
        }
        if !(0.0..=1.0).contains(&x) {
            return Err(format!("probability {x} is outside [0, 1]"));
        }
        let ppm = x * f64::from(Self::PPM_PER_ONE);
        let whole = ppm.round();
        if (ppm - whole).abs() > WHOLE_PPM_TOLERANCE {
            return Err(format!(
                "probability {x} is not a whole number of millionths"
            ));
        }
        Ok(Self(whole as u32))
    }
}

impl std::str::FromStr for Probability {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text.parse::<f64>() {
            | Ok(x) if x.is_finite() => Self::from_f64(x),
            | _ => Err(format!("probability {text:?} is not a number")),
        }
    }
}

impl std::fmt::Display for Probability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", f64::from(self.0) / f64::from(Self::PPM_PER_ONE))
    }
}

impl serde::Serialize for Probability {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(f64::from(self.0) / f64::from(Self::PPM_PER_ONE))
    }
}

impl<'de> serde::Deserialize<'de> for Probability {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let x = <f64 as serde::Deserialize>::deserialize(deserializer)?;
        Self::from_f64(x).map_err(serde::de::Error::custom)
    }
}

/// `GeneratorSpec::Rmat`'s default `a`: Graph500's 0.57, the probability of
/// the top-left quadrant.
pub const DEFAULT_RMAT_A: Probability = Probability(570_000);

/// `GeneratorSpec::Rmat`'s default `b`: Graph500's 0.19, the probability of
/// the top-right quadrant.
pub const DEFAULT_RMAT_B: Probability = Probability(190_000);

/// `GeneratorSpec::Rmat`'s default `c`: Graph500's 0.19, the probability of
/// the bottom-left quadrant. The bottom-right's `d` is the remaining 0.05.
pub const DEFAULT_RMAT_C: Probability = Probability(190_000);

/// `GeneratorSpec::Rmat`'s default `edge_factor`: Graph500's 16.
pub const DEFAULT_RMAT_EDGE_FACTOR: u32 = 16;

/// `GeneratorSpec::Rmat`'s default `seed`.
pub const DEFAULT_RMAT_SEED: u32 = 1;

/// The largest R-MAT scale: 2^26 vertices. It is the spec's choice; the 32-bit
/// packing of an edge key would allow up to 32, and guarantees every vertex id
/// fits at 26.
pub const RMAT_MAX_SCALE: u32 = 26;

/// The row order of the `edge` relation an R-MAT generator writes.
///
/// The YAML and command-line spelling is kebab case (`order: sorted`);
/// [`RmatOrder::name`] returns it. Unlike [`H2oOrder::Shuffled`], which keeps
/// the order rows were drawn in, `Shuffled` here is a uniformly random order
/// of all the rows, and the two orders hold the same rows.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize,
)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum RmatOrder {
    /// A uniformly random order of all the rows.
    #[cfg_attr(feature = "clap", value(help = "The rows in a uniformly random order"))]
    #[default]
    Shuffled,
    /// The rows sorted lexicographically (`Tuples::sort`), the order the
    /// sorted tries build in.
    #[cfg_attr(
        feature = "clap",
        value(help = "The rows sorted, the order the sorted tries build in")
    )]
    Sorted,
}

impl RmatOrder {
    /// Every order, in this order.
    pub const ALL: [RmatOrder; 2] = [Self::Shuffled, Self::Sorted];

    /// The YAML and CLI spelling: `shuffled`, `sorted`.
    pub fn name(self) -> &'static str {
        match self {
            | Self::Shuffled => "shuffled",
            | Self::Sorted => "sorted",
        }
    }
}

/// WatDiv stress-template parameters. Field defaults match the `bench gen
/// watdiv` CLI defaults.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct WatdivStressSpec {
    /// `<max-query-size>` in stress templates. Default `5`.
    #[serde(default = "default_watdiv_max_query_size")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            default_value_t = default_watdiv_max_query_size(),
            help = "max-query-size for stress templates (default 5)"
        )
    )]
    pub max_query_size: u32,
    /// `<query-count>` per template. Default `20`.
    #[serde(default = "default_watdiv_query_count")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            default_value_t = default_watdiv_query_count(),
            help = "concrete queries per template (default 20)"
        )
    )]
    pub query_count: u32,
    /// `<constants-per-query>`. Default `2`.
    #[serde(default = "default_watdiv_constants_per_query")]
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            default_value_t = default_watdiv_constants_per_query(),
            help = "constants per query (default 2)"
        )
    )]
    pub constants_per_query: u32,
    /// `<allow-join-vertex>`. Default `false`.
    #[serde(default)]
    #[cfg_attr(
        feature = "clap",
        arg(long, help = "allow join-vertex (default false)")
    )]
    pub allow_join_vertex: bool,
}

impl Default for WatdivStressSpec {
    fn default() -> Self {
        Self {
            max_query_size: default_watdiv_max_query_size(),
            query_count: default_watdiv_query_count(),
            constants_per_query: default_watdiv_constants_per_query(),
            allow_join_vertex: false,
        }
    }
}

/// Default LUBM ontology IRI. Mirrors
/// `kermit_rdf::lubm::driver::DEFAULT_ONTOLOGY_IRI`.
pub const DEFAULT_LUBM_ONTOLOGY: &str = "http://www.lehigh.edu/~zhp2/2004/0401/univ-bench.owl";

fn default_watdiv_max_query_size() -> u32 { 5 }
fn default_watdiv_query_count() -> u32 { 20 }
fn default_watdiv_constants_per_query() -> u32 { 2 }
fn default_lubm_seed() -> u32 { 0 }
fn default_lubm_threads() -> u32 { 1 }
fn default_lubm_ontology() -> String { DEFAULT_LUBM_ONTOLOGY.to_string() }
/// `GeneratorSpec::H2o`'s default `seed`.
fn default_h2o_seed() -> u32 { DEFAULT_H2O_SEED }
/// `GeneratorSpec::Rmat`'s default `edge_factor`.
fn default_rmat_edge_factor() -> u32 { DEFAULT_RMAT_EDGE_FACTOR }
/// `GeneratorSpec::Rmat`'s default `a`.
fn default_rmat_a() -> Probability { DEFAULT_RMAT_A }
/// `GeneratorSpec::Rmat`'s default `b`.
fn default_rmat_b() -> Probability { DEFAULT_RMAT_B }
/// `GeneratorSpec::Rmat`'s default `c`.
fn default_rmat_c() -> Probability { DEFAULT_RMAT_C }
/// `GeneratorSpec::Rmat`'s default `seed`.
fn default_rmat_seed() -> u32 { DEFAULT_RMAT_SEED }

impl GeneratorSpec {
    /// Computes the canonical SHA-256 hash of this spec, used by the
    /// materialization layer to detect parameter drift against a cached
    /// `meta.json`. Hashes the YAML serialization of the spec; field
    /// ordering is fixed by the struct/enum definition so the output is
    /// deterministic across runs and platforms (no `HashMap` fields).
    ///
    /// # Panics
    ///
    /// Panics if `serde_yaml::to_string` fails for `Self`. The serializer
    /// is total over all `GeneratorSpec` values.
    pub fn spec_hash(&self) -> String {
        use sha2::{Digest, Sha256};
        let yaml = serde_yaml::to_string(self).expect("GeneratorSpec serializes to YAML");
        let mut h = Sha256::new();
        h.update(yaml.as_bytes());
        hex_digest(&h.finalize())
    }
}

/// Lowercase, zero-padded hex encoding of a digest.
///
/// sha2 0.11 returns a `hybrid_array::Array` from `finalize`, which no longer
/// implements `LowerHex`. This reproduces the exact string the previous
/// `format!("{:x}", ..)` produced — the digests are persisted (in `meta.json`,
/// and compared by `spec_hash` drift detection), so the encoding must not
/// shift under a dependency bump.
pub(crate) fn hex_digest(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        write!(out, "{b:02x}").expect("writing to a String never fails");
    }
    out
}

/// Where a relation's tuples come from: either a download URL or a file
/// committed alongside the benchmark.
///
/// Exactly one of `url` and `path` must be set;
/// [`BenchmarkDefinition::validate`] enforces the XOR. `url` suits large or
/// externally-hosted datasets, which are fetched once into the cache; `path`
/// suits small worked examples that should be readable in the repository and
/// runnable with no network (see `benchmarks/triangle.yml`).
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct RelationSource {
    /// Relation identifier; matched against predicate names in Datalog
    /// queries.
    pub name: String,
    /// HTTP(S) URL of a Parquet file containing the relation's tuples.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Workspace-relative path to a committed CSV or Parquet file. The file
    /// stem must equal `name`, because the loaders take the relation's name
    /// from the filename.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Optional SHA-256 of the relation file, 64 lowercase hex characters.
    /// Checked after a download and by `bench fetch`; never on `bench run`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

impl RelationSource {
    /// Whether this relation is committed in the repository rather than
    /// fetched. Local relations need no cache entry and no network.
    #[must_use]
    pub fn is_local(&self) -> bool { self.path.is_some() }
}

/// A named query within a benchmark.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct QueryDefinition {
    /// Query identifier; used to select a specific query via the CLI.
    pub name: String,
    /// Human-readable description shown in `bench list` output.
    pub description: String,
    /// The Datalog query string (see `kermit-parser` for grammar).
    pub query: String,
    /// Expected number of result tuples, when known. Read by `bench run
    /// --verify`; absent means "unknown", not "zero".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<u64>,
}

impl BenchmarkDefinition {
    /// Validates structural invariants of the benchmark definition.
    ///
    /// Requires the benchmark to declare *either* `relations`+`queries`
    /// (static) *or* a `generator` (generated); the two are mutually
    /// exclusive. `name` must be non-empty and a portable filename (ASCII
    /// alphanumerics plus `.`, `_`, `-`, and never a path separator or `..`).
    /// For static benchmarks, `relations` and `queries` must be non-empty,
    /// every query must have a non-empty `name` and `query`, and relation
    /// names and query names must be unique within the benchmark. For
    /// generated benchmarks, the spec is checked by `validate_generator`
    /// (scale must be >= 1, etc.).
    ///
    /// # Errors
    ///
    /// Returns [`BenchError::Invalid`] describing the first failing
    /// constraint.
    ///
    /// # Example
    ///
    /// ```
    /// use kermit_bench::{BenchmarkDefinition, QueryDefinition, RelationSource};
    ///
    /// let def = BenchmarkDefinition {
    ///     name: "triangle".into(),
    ///     description: "Triangle query".into(),
    ///     relations: vec![RelationSource {
    ///         name: "edge".into(),
    ///         url: Some("https://example.com/edge.parquet".into()),
    ///         path: None,
    ///         sha256: None,
    ///     }],
    ///     queries: vec![QueryDefinition {
    ///         name: "triangle".into(),
    ///         description: "triangle".into(),
    ///         query: "T(X, Y, Z) :- edge(X, Y), edge(Y, Z), edge(X, Z).".into(),
    ///         expected: None,
    ///     }],
    ///     generator: None,
    /// };
    /// assert!(def.validate().is_ok());
    /// ```
    pub fn validate(&self) -> Result<(), BenchError> {
        if self.name.is_empty() {
            return Err(BenchError::Invalid {
                name: self.name.clone(),
                reason: "name must not be empty".to_string(),
            });
        }

        // The name doubles as a cache subdir component (and, for static
        // benchmarks, a downloaded relation's parent dir). The
        // materialization layer also calls `fs::remove_dir_all` on the
        // cache subdir during `--force` regeneration, so the name must not
        // be able to escape it. Restrict to portable filename characters.
        if !is_portable_filename(&self.name) {
            return Err(BenchError::Invalid {
                name: self.name.clone(),
                reason: "name may only contain ASCII alphanumerics, '.', '_', or '-' (no path \
                         separators or '..')"
                    .to_string(),
            });
        }

        let has_static = !self.relations.is_empty() || !self.queries.is_empty();
        match (&self.generator, has_static) {
            | (Some(_), true) => {
                return Err(BenchError::Invalid {
                    name: self.name.clone(),
                    reason: "benchmark cannot mix `generator` with `relations`/`queries`; pick one"
                        .to_string(),
                });
            },
            | (None, false) => {
                return Err(BenchError::Invalid {
                    name: self.name.clone(),
                    reason: "benchmark must declare either `relations`+`queries` or `generator`"
                        .to_string(),
                });
            },
            | (Some(spec), false) => return validate_generator(&self.name, spec),
            | (None, true) => {},
        }

        if self.relations.is_empty() {
            return Err(BenchError::Invalid {
                name: self.name.clone(),
                reason: "relations must not be empty".to_string(),
            });
        }

        if self.queries.is_empty() {
            return Err(BenchError::Invalid {
                name: self.name.clone(),
                reason: "queries must not be empty".to_string(),
            });
        }

        for q in &self.queries {
            if q.name.is_empty() {
                return Err(BenchError::Invalid {
                    name: self.name.clone(),
                    reason: "query name must not be empty".to_string(),
                });
            }
            if q.query.is_empty() {
                return Err(BenchError::Invalid {
                    name: self.name.clone(),
                    reason: format!("query '{}' has empty query string", q.name),
                });
            }
        }

        let mut seen = HashSet::new();
        for rel in &self.relations {
            if !seen.insert(&rel.name) {
                return Err(BenchError::Invalid {
                    name: self.name.clone(),
                    reason: format!("duplicate relation name: {}", rel.name),
                });
            }
            self.validate_relation_source(rel)?;
        }

        seen.clear();
        for q in &self.queries {
            if !seen.insert(&q.name) {
                return Err(BenchError::Invalid {
                    name: self.name.clone(),
                    reason: format!("duplicate query name: {}", q.name),
                });
            }
        }

        Ok(())
    }

    /// Enforces the `url` XOR `path` rule and the constraints a committed
    /// `path` must satisfy.
    ///
    /// A local path is resolved against the workspace root, so it must stay
    /// inside the workspace: absolute paths and `..` components are rejected.
    /// The file stem must equal the relation's `name`, because `from_csv` /
    /// `from_parquet` derive the relation name from the filename — a mismatch
    /// would load a relation the benchmark's queries cannot refer to.
    fn validate_relation_source(&self, rel: &RelationSource) -> Result<(), BenchError> {
        let invalid = |reason: String| BenchError::Invalid {
            name: self.name.clone(),
            reason,
        };

        if let Some(digest) = &rel.sha256 {
            if !is_sha256_hex(digest) {
                return Err(invalid(format!(
                    "relation '{}' sha256 must be 64 lowercase hex characters",
                    rel.name
                )));
            }
        }

        let path = match (&rel.url, &rel.path) {
            | (Some(_), Some(_)) => {
                return Err(invalid(format!(
                    "relation '{}' sets both `url` and `path`; pick one",
                    rel.name
                )));
            },
            | (None, None) => {
                return Err(invalid(format!(
                    "relation '{}' must set either `url` (fetched) or `path` (committed)",
                    rel.name
                )));
            },
            | (Some(_), None) => return Ok(()),
            | (None, Some(path)) => Path::new(path),
        };

        if path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
            return Err(invalid(format!(
                "relation '{}' path must be workspace-relative and must not contain '..'",
                rel.name
            )));
        }

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if stem != rel.name {
            return Err(invalid(format!(
                "relation '{}' path has file stem '{stem}'; the loaders take the relation name \
                 from the filename, so the stem must match the relation name",
                rel.name
            )));
        }

        Ok(())
    }
}

fn validate_generator(bench_name: &str, spec: &GeneratorSpec) -> Result<(), BenchError> {
    let verdict = match spec {
        | GeneratorSpec::Watdiv(spec) => spec.validate(),
        | GeneratorSpec::WatdivBasic(spec) => spec.validate(),
        | GeneratorSpec::Lubm(spec) => spec.validate(),
        | GeneratorSpec::Snap(spec) => spec.validate(),
        | GeneratorSpec::H2o(spec) => spec.validate(),
        | GeneratorSpec::Job(spec) => spec.validate(),
        | GeneratorSpec::Lsqb(spec) => spec.validate(),
        | GeneratorSpec::Rmat(spec) => spec.validate(),
    };
    verdict.map_err(|reason| BenchError::Invalid {
        name: bench_name.to_string(),
        reason,
    })
}

/// Returns true if `digest` is a SHA-256 as the specs spell it: 64 lowercase
/// hex characters.
fn is_sha256_hex(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_valid_lubm_query_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('q') else {
        return false;
    };
    // Reject leading zeros (`q01`) so canonical-form `q1`..`q14` is the only
    // accepted spelling. Otherwise `u32::parse` would happily accept padded
    // forms here that fail at materialize time when matched exactly against
    // `lubm_query_specs()`'s canonical names.
    if rest.len() > 1 && rest.starts_with('0') {
        return false;
    }
    matches!(rest.parse::<u32>(), Ok(n) if (1..=LUBM_QUERY_COUNT).contains(&n))
}

/// Returns true if `name` is safe to use as a cache subdir component.
/// Restricts to ASCII alphanumerics plus `.`, `_`, `-`. Rejects anything
/// containing path separators (`/`, `\`) or relative-path tokens (`..`).
fn is_portable_filename(name: &str) -> bool {
    if name == "." || name == ".." || name.is_empty() {
        return false;
    }
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_query(name: &str, query: &str) -> QueryDefinition {
        QueryDefinition {
            name: name.to_string(),
            description: format!("{name} query"),
            query: query.to_string(),
            expected: None,
        }
    }

    /// A minimal valid static definition: one fetched relation, one query.
    fn valid_static_definition() -> BenchmarkDefinition {
        BenchmarkDefinition {
            name: "static".to_string(),
            description: "static".to_string(),
            relations: vec![RelationSource {
                name: "r".to_string(),
                url: Some("http://x".to_string()),
                path: None,
                sha256: None,
            }],
            queries: vec![make_query("q", "Q(X) :- r(X).")],
            generator: None,
        }
    }

    #[test]
    fn relation_sha256_must_be_64_lowercase_hex() {
        let good = "a".repeat(64);
        let upper = "A".repeat(64);
        let short = "a".repeat(63);
        let non_hex = "g".repeat(64);
        let cases: [(&str, bool); 4] = [
            (&good, true),
            (&upper, false),
            (&short, false),
            (&non_hex, false),
        ];
        for (digest, ok) in cases {
            let mut def = valid_static_definition();
            def.relations[0].sha256 = Some(digest.to_string());
            assert_eq!(def.validate().is_ok(), ok, "{digest}");
        }
    }

    #[test]
    fn query_expected_round_trips_through_yaml() {
        let mut q = make_query("t", "Q(X) :- r(X).");
        q.expected = Some(7);
        let yaml = serde_yaml::to_string(&q).unwrap();
        assert!(yaml.contains("expected: 7"), "{yaml}");
        let back: QueryDefinition = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(back.expected, Some(7));
    }

    #[test]
    fn query_without_expected_serialises_without_the_key() {
        let q = make_query("t", "Q(X) :- r(X).");
        let yaml = serde_yaml::to_string(&q).unwrap();
        assert!(!yaml.contains("expected"), "{yaml}");
    }

    #[test]
    fn legacy_query_yaml_without_expected_deserialises_to_none() {
        let back: QueryDefinition =
            serde_yaml::from_str("name: t\ndescription: d\nquery: 'Q(X) :- r(X).'\n").unwrap();
        assert_eq!(back.expected, None);
    }

    #[test]
    fn deserialize_valid_yaml() {
        let yaml = r#"
name: triangle
description: "Triangle query"
relations:
  - name: edge
    url: "https://example.com/edge.parquet"
queries:
  - name: triangle
    description: "Triangle query"
    query: "T(X, Y, Z) :- edge(X, Y), edge(Y, Z), edge(X, Z)."
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(def.name, "triangle");
        assert_eq!(def.relations.len(), 1);
        assert_eq!(def.relations[0].name, "edge");
        assert_eq!(def.queries.len(), 1);
        assert_eq!(def.queries[0].name, "triangle");
        assert!(def.validate().is_ok());
        assert!(!def.relations[0].is_local());
    }

    /// The committed-relation form used by `benchmarks/triangle.yml`: a
    /// workspace-relative `path` in place of `url`, needing no network.
    #[test]
    fn deserialize_committed_path_relation() {
        let yaml = r#"
name: triangle
description: "Triangle query over a committed edge relation"
relations:
  - name: edge
    path: "benchmarks/data/triangle/edge.csv"
queries:
  - name: triangle
    description: "Triangle query"
    query: "T(X, Y, Z) :- edge(X, Y), edge(Y, Z), edge(X, Z)."
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        assert!(def.validate().is_ok());
        assert!(def.relations[0].is_local());
        assert!(def.relations[0].url.is_none());
    }

    fn relation_yaml(relation_fields: &str) -> String {
        format!(
            r#"
name: triangle
description: "Triangle query"
relations:
  - name: edge
{relation_fields}
queries:
  - name: triangle
    description: "Triangle query"
    query: "T(X, Y, Z) :- edge(X, Y), edge(Y, Z), edge(X, Z)."
"#
        )
    }

    #[test]
    fn relation_must_set_exactly_one_source() {
        // Neither.
        let def: BenchmarkDefinition = serde_yaml::from_str(&relation_yaml("")).unwrap();
        assert!(def.validate().is_err());

        // Both.
        let yaml = relation_yaml(
            "    url: \"https://example.com/edge.parquet\"\n    path: \
             \"benchmarks/data/triangle/edge.csv\"",
        );
        let def: BenchmarkDefinition = serde_yaml::from_str(&yaml).unwrap();
        assert!(def.validate().is_err());
    }

    /// A local path is joined onto the workspace root, so it must not be able
    /// to address anything outside the workspace.
    #[test]
    fn relation_path_must_stay_inside_the_workspace() {
        for bad in ["/etc/edge.csv", "../../elsewhere/edge.csv"] {
            let def: BenchmarkDefinition =
                serde_yaml::from_str(&relation_yaml(&format!("    path: \"{bad}\""))).unwrap();
            assert!(def.validate().is_err(), "should reject path {bad}");
        }
    }

    /// The CSV/Parquet loaders take the relation name from the filename, so a
    /// stem that disagrees with `name` would load a relation the queries
    /// cannot reference.
    #[test]
    fn relation_path_stem_must_match_relation_name() {
        let def: BenchmarkDefinition = serde_yaml::from_str(&relation_yaml(
            "    path: \"benchmarks/data/triangle/edges.csv\"",
        ))
        .unwrap();
        assert!(def.validate().is_err());
    }

    #[test]
    fn deserialize_multiple_relations() {
        let yaml = r#"
name: path
description: "Path query"
relations:
  - name: edge
    url: "https://example.com/edge.parquet"
  - name: node
    url: "https://example.com/node.parquet"
queries:
  - name: path
    description: "Path query"
    query: "P(X, Z) :- edge(X, Y), node(Y), edge(Y, Z)."
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(def.relations.len(), 2);
        assert!(def.validate().is_ok());
    }

    #[test]
    fn deserialize_multiple_queries() {
        let yaml = r#"
name: graph
description: "Graph queries"
relations:
  - name: edge
    url: "https://example.com/edge.parquet"
queries:
  - name: triangle
    description: "Triangle query"
    query: "T(X, Y, Z) :- edge(X, Y), edge(Y, Z), edge(X, Z)."
  - name: two-hop
    description: "Two-hop path"
    query: "P(X, Z) :- edge(X, Y), edge(Y, Z)."
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(def.name, "graph");
        assert_eq!(def.queries.len(), 2);
        assert_eq!(def.queries[0].name, "triangle");
        assert_eq!(def.queries[1].name, "two-hop");
        assert!(def.validate().is_ok());
    }

    #[test]
    fn validate_empty_name() {
        let def = BenchmarkDefinition {
            name: String::new(),
            description: "test".to_string(),
            relations: vec![RelationSource {
                name: "r".to_string(),
                url: Some("http://x".to_string()),
                path: None,
                sha256: None,
            }],
            queries: vec![make_query("q", "Q(X) :- r(X).")],
            generator: None,
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn validate_empty_relations() {
        let def = BenchmarkDefinition {
            name: "test".to_string(),
            description: "test".to_string(),
            relations: vec![],
            queries: vec![make_query("q", "Q(X) :- r(X).")],
            generator: None,
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn validate_empty_queries() {
        let def = BenchmarkDefinition {
            name: "test".to_string(),
            description: "test".to_string(),
            relations: vec![RelationSource {
                name: "r".to_string(),
                url: Some("http://x".to_string()),
                path: None,
                sha256: None,
            }],
            queries: vec![],
            generator: None,
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn validate_empty_query_name() {
        let def = BenchmarkDefinition {
            name: "test".to_string(),
            description: "test".to_string(),
            relations: vec![RelationSource {
                name: "r".to_string(),
                url: Some("http://x".to_string()),
                path: None,
                sha256: None,
            }],
            queries: vec![make_query("", "Q(X) :- r(X).")],
            generator: None,
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn validate_empty_query_string() {
        let def = BenchmarkDefinition {
            name: "test".to_string(),
            description: "test".to_string(),
            relations: vec![RelationSource {
                name: "r".to_string(),
                url: Some("http://x".to_string()),
                path: None,
                sha256: None,
            }],
            queries: vec![make_query("q", "")],
            generator: None,
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn validate_duplicate_relation_names() {
        let def = BenchmarkDefinition {
            name: "test".to_string(),
            description: "test".to_string(),
            relations: vec![
                RelationSource {
                    name: "edge".to_string(),
                    url: Some("http://x".to_string()),
                    path: None,
                    sha256: None,
                },
                RelationSource {
                    name: "edge".to_string(),
                    url: Some("http://y".to_string()),
                    path: None,
                    sha256: None,
                },
            ],
            queries: vec![make_query("q", "Q(X) :- edge(X).")],
            generator: None,
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn validate_duplicate_query_names() {
        let def = BenchmarkDefinition {
            name: "test".to_string(),
            description: "test".to_string(),
            relations: vec![RelationSource {
                name: "r".to_string(),
                url: Some("http://x".to_string()),
                path: None,
                sha256: None,
            }],
            queries: vec![
                make_query("q", "Q(X) :- r(X)."),
                make_query("q", "Q(Y) :- r(Y)."),
            ],
            generator: None,
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn missing_required_fields_fails_validation() {
        let yaml = r#"
name: triangle
description: "Triangle query"
relations:
  - name: edge
    url: "https://example.com/edge.parquet"
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        assert!(
            def.validate().is_err(),
            "queries-less static benchmark must fail validation"
        );
    }

    #[test]
    fn deserialize_watdiv_generator() {
        let yaml = r#"
name: watdiv-100
description: "watdiv at scale 100"
generator:
  kind: watdiv
  scale: 100
  stress:
    max_query_size: 5
    query_count: 20
    constants_per_query: 2
    allow_join_vertex: false
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        assert!(def.relations.is_empty());
        assert!(def.queries.is_empty());
        match def.generator.as_ref().unwrap() {
            | GeneratorSpec::Watdiv(WatdivSpec {
                scale,
                stress,
            }) => {
                assert_eq!(*scale, 100);
                assert_eq!(stress.query_count, 20);
            },
            | other => panic!("expected watdiv, got {other:?}"),
        }
        assert!(def.validate().is_ok());
    }

    #[test]
    fn deserialize_watdiv_generator_with_default_stress() {
        let yaml = r#"
name: watdiv-1
description: "watdiv default stress"
generator:
  kind: watdiv
  scale: 1
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        match def.generator.as_ref().unwrap() {
            | GeneratorSpec::Watdiv(WatdivSpec {
                stress, ..
            }) => {
                assert_eq!(stress, &WatdivStressSpec::default());
            },
            | _ => panic!("expected watdiv"),
        }
        assert!(def.validate().is_ok());
    }

    #[test]
    fn deserialize_lubm_generator_full() {
        let yaml = r#"
name: lubm-2
description: "lubm scale 2"
generator:
  kind: lubm
  scale: 2
  seed: 7
  threads: 4
  start_index: 1
  ontology: "http://example.com/onto"
  queries: [q1, q3, q14]
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        match def.generator.as_ref().unwrap() {
            | GeneratorSpec::Lubm(LubmSpec {
                scale,
                seed,
                threads,
                start_index,
                ontology,
                queries,
            }) => {
                assert_eq!(*scale, 2);
                assert_eq!(*seed, 7);
                assert_eq!(*threads, 4);
                assert_eq!(*start_index, 1);
                assert_eq!(ontology, "http://example.com/onto");
                assert_eq!(queries.as_ref().unwrap(), &vec!["q1", "q3", "q14"]);
            },
            | _ => panic!("expected lubm"),
        }
        assert!(def.validate().is_ok());
    }

    #[test]
    fn deserialize_lubm_generator_minimal() {
        let yaml = r#"
name: lubm-1
description: "lubm minimal"
generator:
  kind: lubm
  scale: 1
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        match def.generator.as_ref().unwrap() {
            | GeneratorSpec::Lubm(LubmSpec {
                scale,
                seed,
                threads,
                start_index,
                ontology,
                queries,
            }) => {
                assert_eq!(*scale, 1);
                assert_eq!(*seed, 0);
                assert_eq!(*threads, 1);
                assert_eq!(*start_index, 0);
                assert_eq!(ontology, DEFAULT_LUBM_ONTOLOGY);
                assert!(queries.is_none());
            },
            | _ => panic!("expected lubm"),
        }
        assert!(def.validate().is_ok());
    }

    #[test]
    fn xor_rejects_generator_with_relations_and_queries() {
        let yaml = r#"
name: hybrid
description: "both"
relations:
  - name: r
    url: "http://x"
queries:
  - name: q
    description: "default"
    query: "Q(X) :- r(X)."
generator:
  kind: watdiv
  scale: 1
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        let err = def.validate().unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("cannot mix"), "expected XOR error, got: {msg}");
    }

    #[test]
    fn xor_rejects_neither_generator_nor_relations() {
        let yaml = r#"
name: empty
description: "nothing"
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        let err = def.validate().unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("must declare"),
            "expected XOR error, got: {msg}"
        );
    }

    #[test]
    fn lubm_invalid_query_name_rejected() {
        let def = BenchmarkDefinition {
            name: "lubm-bad".to_string(),
            description: "bad query".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(GeneratorSpec::Lubm(LubmSpec {
                scale: 1,
                seed: 0,
                threads: 1,
                start_index: 0,
                ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
                queries: Some(vec!["q15".to_string()]),
            })),
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn lubm_zero_scale_rejected() {
        let def = BenchmarkDefinition {
            name: "lubm-zero".to_string(),
            description: "zero scale".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(GeneratorSpec::Lubm(LubmSpec {
                scale: 0,
                seed: 0,
                threads: 1,
                start_index: 0,
                ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
                queries: None,
            })),
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn watdiv_zero_scale_rejected() {
        let def = BenchmarkDefinition {
            name: "watdiv-zero".to_string(),
            description: "zero scale".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(GeneratorSpec::Watdiv(WatdivSpec {
                scale: 0,
                stress: WatdivStressSpec::default(),
            })),
        };
        assert!(def.validate().is_err());
    }

    #[test]
    fn spec_hash_is_deterministic() {
        let a = GeneratorSpec::Watdiv(WatdivSpec {
            scale: 10,
            stress: WatdivStressSpec::default(),
        });
        let b = GeneratorSpec::Watdiv(WatdivSpec {
            scale: 10,
            stress: WatdivStressSpec::default(),
        });
        assert_eq!(a.spec_hash(), b.spec_hash());
    }

    #[test]
    fn spec_hash_differs_on_param_change() {
        let a = GeneratorSpec::Watdiv(WatdivSpec {
            scale: 10,
            stress: WatdivStressSpec::default(),
        });
        let b = GeneratorSpec::Watdiv(WatdivSpec {
            scale: 20,
            stress: WatdivStressSpec::default(),
        });
        assert_ne!(a.spec_hash(), b.spec_hash());
    }

    #[test]
    fn name_with_path_traversal_rejected() {
        for evil in [
            "../escape",
            "..",
            ".",
            "with/slash",
            "with\\backslash",
            "has space",
            "has:colon",
        ] {
            let def = BenchmarkDefinition {
                name: evil.to_string(),
                description: "x".to_string(),
                relations: vec![RelationSource {
                    name: "r".to_string(),
                    url: Some("http://x".to_string()),
                    path: None,
                    sha256: None,
                }],
                queries: vec![make_query("q", "Q(X) :- r(X).")],
                generator: None,
            };
            assert!(
                def.validate().is_err(),
                "expected rejection for name = {evil:?}"
            );
        }
    }

    #[test]
    fn lubm_zero_padded_query_name_rejected() {
        for bad in ["q01", "q014", "q00", "q001"] {
            let def = BenchmarkDefinition {
                name: "lubm-zero-pad".to_string(),
                description: "x".to_string(),
                relations: vec![],
                queries: vec![],
                generator: Some(GeneratorSpec::Lubm(LubmSpec {
                    scale: 1,
                    seed: 0,
                    threads: 1,
                    start_index: 0,
                    ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
                    queries: Some(vec![bad.to_string()]),
                })),
            };
            assert!(
                def.validate().is_err(),
                "expected rejection for query name = {bad:?}"
            );
        }
    }

    #[test]
    fn deserialize_watdiv_basic_generator() {
        let yaml = r#"
name: watdiv-basic
description: "watdiv basic"
generator:
  kind: watdiv-basic
  scale: 10
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        def.validate().unwrap();
        match def.generator.as_ref().unwrap() {
            | GeneratorSpec::WatdivBasic(WatdivBasicSpec {
                scale,
            }) => assert_eq!(*scale, 10),
            | other => panic!("expected WatdivBasic, got {other:?}"),
        }
    }

    #[test]
    fn watdiv_basic_scale_zero_is_invalid() {
        let spec = GeneratorSpec::WatdivBasic(WatdivBasicSpec {
            scale: 0,
        });
        assert!(validate_generator("b", &spec).is_err());
    }

    #[test]
    fn watdiv_basic_spec_hash_differs_from_watdiv() {
        let basic = GeneratorSpec::WatdivBasic(WatdivBasicSpec {
            scale: 10,
        });
        let stress = GeneratorSpec::Watdiv(WatdivSpec {
            scale: 10,
            stress: WatdivStressSpec::default(),
        });
        assert_ne!(basic.spec_hash(), stress.spec_hash());
    }

    #[test]
    fn spec_hash_distinguishes_lubm_query_subset() {
        let a = GeneratorSpec::Lubm(LubmSpec {
            scale: 1,
            seed: 0,
            threads: 1,
            start_index: 0,
            ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
            queries: None,
        });
        let b = GeneratorSpec::Lubm(LubmSpec {
            scale: 1,
            seed: 0,
            threads: 1,
            start_index: 0,
            ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
            queries: Some(vec!["q1".to_string(), "q2".to_string()]),
        });
        assert_ne!(a.spec_hash(), b.spec_hash());
    }

    #[test]
    fn job_spec_parses() {
        let yaml = r#"
name: job-6
description: "Join Order Benchmark, template 6 (6a-6f)"
generator:
  kind: job
  template: 6
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(yaml).unwrap();
        def.validate().unwrap();
        assert_eq!(
            def.generator,
            Some(GeneratorSpec::Job(JobSpec {
                template: 6
            }))
        );
    }

    /// `template` has no default and must fit a byte: a missing, oversized,
    /// negative or non-numeric one is a parse error, not a silent template 0.
    #[test]
    fn job_spec_requires_a_template_that_fits_a_byte() {
        // Positive control: `kind: job` with a template parses, so the failures
        // below come from the template.
        let ok = "name: job-x\ndescription: \"x\"\ngenerator:\n  kind: job\n  template: 6\n";
        assert!(serde_yaml::from_str::<BenchmarkDefinition>(ok).is_ok());
        for generator in [
            "kind: job",
            "kind: job\n  template: 256",
            "kind: job\n  template: -1",
            "kind: job\n  template: six",
        ] {
            let yaml = format!("name: job-x\ndescription: \"x\"\ngenerator:\n  {generator}\n");
            assert!(
                serde_yaml::from_str::<BenchmarkDefinition>(&yaml).is_err(),
                "{generator}"
            );
        }
    }

    #[test]
    fn job_template_out_of_range_is_rejected() {
        for template in [0u8, 34, 255] {
            let spec = GeneratorSpec::Job(JobSpec {
                template,
            });
            let message = validate_generator("job-x", &spec).unwrap_err().to_string();
            assert!(
                message.contains("job generator template must be in 1..=33"),
                "{message}"
            );
        }
        for template in [1u8, 17, 33] {
            let spec = GeneratorSpec::Job(JobSpec {
                template,
            });
            assert!(validate_generator("job-x", &spec).is_ok(), "{template}");
        }
    }

    #[test]
    fn job_spec_hash_changes_with_template() {
        let one = GeneratorSpec::Job(JobSpec {
            template: 1,
        });
        let two = GeneratorSpec::Job(JobSpec {
            template: 2,
        });
        assert_ne!(one.spec_hash(), two.spec_hash());
        assert_eq!(
            one.spec_hash(),
            GeneratorSpec::Job(JobSpec {
                template: 1
            })
            .spec_hash()
        );
    }

    #[test]
    fn snap_names_match_their_serde_spelling() {
        for graph in SnapGraph::ALL {
            assert_eq!(
                serde_yaml::to_string(&graph).unwrap().trim_end(),
                graph.name()
            );
            let parsed: SnapGraph = serde_yaml::from_str(graph.name()).unwrap();
            assert_eq!(parsed, graph);
        }
        for query in SnapQuery::ALL {
            assert_eq!(
                serde_yaml::to_string(&query).unwrap().trim_end(),
                query.name()
            );
            let parsed: SnapQuery = serde_yaml::from_str(query.name()).unwrap();
            assert_eq!(parsed, query);
        }
        // The documented spellings, in the documented order.
        assert_eq!(SnapGraph::ALL.map(SnapGraph::name), [
            "com-amazon",
            "com-dblp",
            "com-youtube"
        ]);
        assert_eq!(SnapQuery::ALL.map(SnapQuery::name), [
            "triangle", "path3", "cycle4", "clique4"
        ]);
    }

    #[test]
    fn snap_graph_sources_are_pinned() {
        let mut urls = HashSet::new();
        let mut digests = HashSet::new();
        for graph in SnapGraph::ALL {
            let (url, sha256) = graph.source();
            assert!(url.starts_with("https://snap.stanford.edu/"), "{url}");
            assert!(
                url.ends_with(&format!("/{}.ungraph.txt.gz", graph.name())),
                "{url} is not the .gz of {}",
                graph.name()
            );
            assert!(
                sha256.len() == 64
                    && sha256
                        .bytes()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                "{sha256} is not 64 lowercase hex characters"
            );
            assert!(urls.insert(url), "{url} is pinned twice");
            assert!(digests.insert(sha256), "{sha256} is pinned twice");
        }
        // The digests of spec § Measured facts, spelled out so that an edit to
        // one is a failing test rather than a silent re-pin.
        assert_eq!(
            SnapGraph::ComAmazon.source().1,
            "bb4b9fcf549c9174049e885e9a0a4057c9724846e7297c4a1ea299b8e92eec34"
        );
        assert_eq!(
            SnapGraph::ComDblp.source().1,
            "9eb0bd30312ddd04e2624f7c36c0983a2e99b116f0385be5a7fce6d6170f4cb3"
        );
        assert_eq!(
            SnapGraph::ComYoutube.source().1,
            "dff1b97ba7d2fa9c59884b67dcd2275e717ff9501f86ed82ce6582ed4971f3e0"
        );
    }

    #[test]
    fn an_unknown_snap_name_fails_to_parse() {
        for bad in ["com-orkut", "ComAmazon", "com_amazon", ""] {
            let parsed = serde_yaml::from_str::<SnapGraph>(&format!("'{bad}'"));
            assert!(parsed.is_err(), "graph {bad:?} parsed as {parsed:?}");
        }
        for bad in ["path4", "Triangle", "cycle-4", ""] {
            let parsed = serde_yaml::from_str::<SnapQuery>(&format!("'{bad}'"));
            assert!(parsed.is_err(), "query {bad:?} parsed as {parsed:?}");
        }
        // The error names the valid spellings (spec § Testing).
        let err = serde_yaml::from_str::<SnapGraph>("'com-orkut'")
            .unwrap_err()
            .to_string();
        assert!(err.contains("com-amazon"), "{err}");
        let err = serde_yaml::from_str::<SnapQuery>("'path4'")
            .unwrap_err()
            .to_string();
        assert!(err.contains("clique4"), "{err}");
        // One unknown name spoils a whole list; the same list without it
        // parses.
        assert!(serde_yaml::from_str::<Vec<SnapQuery>>("[triangle, nope]").is_err());
        assert_eq!(
            serde_yaml::from_str::<Vec<SnapQuery>>("[triangle, clique4]").unwrap(),
            [SnapQuery::Triangle, SnapQuery::Clique4]
        );
    }

    #[test]
    fn lsqb_scales_parse_from_a_number_or_a_string() {
        for (yaml, expected) in [
            ("example", LsqbScale::Example),
            ("0.1", LsqbScale::Sf0_1),
            ("'0.1'", LsqbScale::Sf0_1),
            ("0.3", LsqbScale::Sf0_3),
            ("1", LsqbScale::Sf1),
            ("1.0", LsqbScale::Sf1),
            ("'1'", LsqbScale::Sf1),
            ("3", LsqbScale::Sf3),
            ("10", LsqbScale::Sf10),
            ("30", LsqbScale::Sf30),
            ("100", LsqbScale::Sf100),
            ("100.0", LsqbScale::Sf100),
            ("300", LsqbScale::Sf300),
            ("'300'", LsqbScale::Sf300),
        ] {
            let parsed: LsqbScale =
                serde_yaml::from_str(yaml).unwrap_or_else(|e| panic!("{yaml}: {e}"));
            assert_eq!(parsed, expected, "scale: {yaml}");
        }
    }

    #[test]
    fn an_unknown_lsqb_scale_names_the_accepted_values() {
        for bad in ["0.2", "1000", "2", "-1", "'x'", "''", "Example"] {
            let err = serde_yaml::from_str::<LsqbScale>(bad)
                .expect_err(bad)
                .to_string();
            assert!(err.contains("unknown LSQB scale factor"), "{bad}: {err}");
            assert!(
                err.contains("expected one of example, 0.1, 0.3, 1, 3, 10, 30, 100, 300"),
                "{bad}: {err}"
            );
        }
        // The text names the offending value, and `FromStr` gives the whole
        // message.
        assert_eq!(
            "0.2".parse::<LsqbScale>().unwrap_err(),
            "unknown LSQB scale factor \"0.2\"; expected one of example, 0.1, 0.3, 1, 3, 10, 30, \
             100, 300"
        );
        let err = serde_yaml::from_str::<LsqbScale>("1000")
            .unwrap_err()
            .to_string();
        assert!(err.contains("\"1000\""), "{err}");
    }

    #[test]
    fn lsqb_scales_serialise_to_their_canonical_text() {
        // The documented spellings, in the documented order.
        assert_eq!(LsqbScale::ALL.map(LsqbScale::as_str), [
            "example", "0.1", "0.3", "1", "3", "10", "30", "100", "300"
        ]);
        for scale in LsqbScale::ALL {
            let yaml = serde_yaml::to_string(&scale).unwrap();
            // It reads back as the same variant.
            assert_eq!(
                serde_yaml::from_str::<String>(&yaml).unwrap(),
                scale.as_str(),
                "{yaml}"
            );
            assert_eq!(serde_yaml::from_str::<LsqbScale>(&yaml).unwrap(), scale);
            assert_eq!(scale.to_string(), scale.as_str());
            assert_eq!(scale.as_str().parse::<LsqbScale>().unwrap(), scale);
        }
        // `serde_yaml` reads an unquoted `0.1` back as a string too, so the
        // round trip above cannot tell a quoted scale from a number: pin the
        // exact text. These fail if `Serialize` writes a number.
        assert_eq!(serde_yaml::to_string(&LsqbScale::Sf0_1).unwrap(), "'0.1'\n");
        assert_eq!(serde_yaml::to_string(&LsqbScale::Sf1).unwrap(), "'1'\n");
        assert_eq!(
            serde_yaml::to_string(&LsqbScale::Example).unwrap(),
            "example\n"
        );
        let spec = serde_yaml::to_string(&lsqb(LsqbScale::Sf1, None)).unwrap();
        assert!(spec.contains("scale: '1'"), "{spec}");
    }

    #[test]
    fn lsqb_query_names_match_their_serde_spelling() {
        for query in LsqbQuery::ALL {
            assert_eq!(
                serde_yaml::to_string(&query).unwrap().trim_end(),
                query.name()
            );
            let parsed: LsqbQuery = serde_yaml::from_str(query.name()).unwrap();
            assert_eq!(parsed, query);
        }
        // The documented spellings, in the documented order.
        assert_eq!(LsqbQuery::ALL.map(LsqbQuery::name), [
            "q1", "q2", "q3", "q4"
        ]);
        assert!(serde_yaml::from_str::<LsqbQuery>("q5").is_err());
        assert!(serde_yaml::from_str::<LsqbQuery>("Q1").is_err());
    }

    /// A `GeneratorSpec::Lsqb` with exactly the fields given.
    fn lsqb(scale: LsqbScale, queries: Option<Vec<LsqbQuery>>) -> GeneratorSpec {
        GeneratorSpec::Lsqb(LsqbSpec {
            scale,
            queries,
        })
    }

    /// The definition whose `generator:` block is `kind: lsqb` with this
    /// `scale:` text, parsed and validated.
    fn lsqb_definition(scale: &str) -> BenchmarkDefinition {
        let yaml = format!(
            "name: lsqb-t\ndescription: \"t\"\ngenerator:\n  kind: lsqb\n  scale: {scale}\n"
        );
        let def: BenchmarkDefinition =
            serde_yaml::from_str(&yaml).unwrap_or_else(|e| panic!("{yaml:?}: {e}"));
        def.validate().unwrap_or_else(|e| panic!("{yaml:?}: {e}"));
        def
    }

    #[test]
    fn lsqb_numbers_and_strings_give_one_spec_hash() {
        for (a, b, expected) in [
            ("0.1", "\"0.1\"", LsqbScale::Sf0_1),
            ("1", "1.0", LsqbScale::Sf1),
            ("1", "\"1\"", LsqbScale::Sf1),
            ("100", "100.0", LsqbScale::Sf100),
            ("example", "\"example\"", LsqbScale::Example),
        ] {
            let (a, b) = (lsqb_definition(a), lsqb_definition(b));
            assert_eq!(a.generator, Some(lsqb(expected, None)));
            assert_eq!(a.generator, b.generator);
            // The hashes agree because the parsed specs do; that `Serialize`
            // writes the canonical text is pinned by
            // `lsqb_scales_serialise_to_their_canonical_text`.
            assert_eq!(
                a.generator.unwrap().spec_hash(),
                b.generator.unwrap().spec_hash()
            );
        }
        // A scale that is not one of the nine is a parse error naming them.
        let yaml = "name: lsqb-t\ndescription: \"t\"\ngenerator:\n  kind: lsqb\n  scale: 0.2\n";
        let err = serde_yaml::from_str::<BenchmarkDefinition>(yaml)
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown LSQB scale factor"), "{err}");
    }

    #[test]
    fn lsqb_spec_hash_moves_with_the_scale_and_the_queries() {
        use LsqbQuery::{Q2, Q3};

        let base = lsqb(LsqbScale::Sf1, None).spec_hash();
        assert_eq!(base, lsqb(LsqbScale::Sf1, None).spec_hash());
        assert_ne!(base, lsqb(LsqbScale::Sf3, None).spec_hash());
        assert_ne!(base, lsqb(LsqbScale::Sf1, Some(vec![Q2])).spec_hash());
        // The order of the queries is the order they are emitted in.
        assert_ne!(
            lsqb(LsqbScale::Sf1, Some(vec![Q2, Q3])).spec_hash(),
            lsqb(LsqbScale::Sf1, Some(vec![Q3, Q2])).spec_hash()
        );
        // An absent `queries` stays out of the YAML that `spec_hash` covers.
        let yaml = serde_yaml::to_string(&lsqb(LsqbScale::Sf1, None)).unwrap();
        assert!(yaml.starts_with("kind: lsqb\n"), "{yaml}");
        assert!(!yaml.contains("queries"), "{yaml}");
    }

    #[test]
    fn lsqb_spec_rejects_an_empty_or_repeating_query_list() {
        use LsqbQuery::{Q2, Q3, Q4};

        for accepted in [
            lsqb(LsqbScale::Sf1, None),
            lsqb(LsqbScale::Sf100, Some(vec![Q4, Q2, Q3])),
        ] {
            validate_generator("s", &accepted).unwrap();
        }
        assert_eq!(
            snap_reason(&lsqb(LsqbScale::Sf1, Some(vec![]))),
            "lsqb generator queries list must be non-empty if provided (omit to run all four)"
        );
        assert_eq!(
            snap_reason(&lsqb(LsqbScale::Sf1, Some(vec![Q2, Q3, Q2]))),
            "lsqb generator query 'q2' is listed twice"
        );
    }

    #[test]
    fn h2o_order_names_match_their_serde_spelling() {
        for order in H2oOrder::ALL {
            assert_eq!(
                serde_yaml::to_string(&order).unwrap().trim_end(),
                order.name()
            );
            let parsed: H2oOrder = serde_yaml::from_str(order.name()).unwrap();
            assert_eq!(parsed, order);
        }
        // The documented spellings, in the documented order.
        assert_eq!(H2oOrder::ALL.map(H2oOrder::name), ["shuffled", "sorted"]);
    }

    #[test]
    fn h2o_order_defaults_to_shuffled() {
        assert_eq!(H2oOrder::default(), H2oOrder::Shuffled);
        assert_eq!(H2oOrder::ALL[0], H2oOrder::default());
        // The other two defaults of an H2O spec: upstream's floor and seed.
        assert_eq!(H2O_MIN_SCALE, 10_000_000);
        assert_eq!(DEFAULT_H2O_SEED, 108);
    }

    #[test]
    fn an_unknown_h2o_order_fails_to_parse() {
        for bad in ["random", "Sorted", ""] {
            let parsed = serde_yaml::from_str::<H2oOrder>(&format!("'{bad}'"));
            assert!(parsed.is_err(), "order {bad:?} parsed as {parsed:?}");
        }
        // The error names the valid spellings.
        let err = serde_yaml::from_str::<H2oOrder>("'random'")
            .unwrap_err()
            .to_string();
        assert!(err.contains("shuffled"), "{err}");
        assert!(err.contains("sorted"), "{err}");
    }

    /// A `GeneratorSpec::Snap` with exactly the fields given.
    fn snap(
        graph: Option<SnapGraph>, url: Option<&str>, sha256: Option<&str>,
        queries: Option<Vec<SnapQuery>>,
    ) -> GeneratorSpec {
        GeneratorSpec::Snap(SnapSpec {
            graph,
            url: url.map(str::to_string),
            sha256: sha256.map(str::to_string),
            queries,
        })
    }

    /// The reason `validate_generator` rejects `spec` with; `spec` must be
    /// invalid.
    fn snap_reason(spec: &GeneratorSpec) -> String {
        match validate_generator("s", spec).unwrap_err() {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "s");
                reason
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
    }

    #[test]
    fn snap_named_and_url_forms_parse() {
        let named = r#"
name: snap-amazon
description: "amazon"
generator:
  kind: snap
  graph: com-amazon
"#;
        let def: BenchmarkDefinition = serde_yaml::from_str(named).unwrap();
        def.validate().unwrap();
        let named_spec = snap(Some(SnapGraph::ComAmazon), None, None, None);
        assert_eq!(def.generator, Some(named_spec.clone()));
        // Absent fields stay out of the YAML that `spec_hash` covers.
        assert_eq!(
            serde_yaml::to_string(&named_spec).unwrap(),
            "kind: snap\ngraph: com-amazon\n"
        );

        let digest = "ab".repeat(32);
        let by_url = format!(
            r#"
name: snap-mini
description: "mini"
generator:
  kind: snap
  url: https://example.org/data/mini.ungraph.txt.gz
  sha256: '{digest}'
  queries: [triangle, clique4]
"#
        );
        let def: BenchmarkDefinition = serde_yaml::from_str(&by_url).unwrap();
        def.validate().unwrap();
        assert_eq!(
            def.generator,
            Some(snap(
                None,
                Some("https://example.org/data/mini.ungraph.txt.gz"),
                Some(&digest),
                Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]),
            ))
        );
    }

    #[test]
    fn snap_spec_rejects_bad_combinations() {
        let url = "https://example.org/mini.ungraph.txt.gz";
        let digest = "ab".repeat(32);
        let upper = "AB".repeat(32);
        let non_hex = "g".repeat(64);
        let graph = SnapGraph::ComAmazon;

        // The accepted forms, so that each rejection below is one field away
        // from a spec that passes.
        for accepted in [
            snap(Some(graph), None, None, None),
            snap(None, Some(url), Some(&digest), None),
            snap(
                None,
                Some("http://127.0.0.1:8000/m.gz"),
                Some(&digest),
                None,
            ),
            snap(
                Some(graph),
                None,
                None,
                Some(vec![SnapQuery::Clique4, SnapQuery::Triangle]),
            ),
        ] {
            validate_generator("s", &accepted).unwrap();
        }

        let cases = [
            (snap(Some(graph), Some(url), None, None), "not both"),
            (
                snap(Some(graph), Some(url), Some(&digest), None),
                "not both",
            ),
            (snap(None, None, None, None), "needs `graph` or `url`"),
            (
                snap(None, None, Some(&digest), None),
                "needs `graph` or `url`",
            ),
            (snap(None, Some(url), None, None), "requires `sha256`"),
            (
                snap(Some(graph), None, Some(&digest), None),
                "only for `url`",
            ),
            (
                snap(None, Some("ftp://h/m.gz"), Some(&digest), None),
                "http:// or https://",
            ),
            (
                snap(None, Some("/data/m.gz"), Some(&digest), None),
                "http:// or https://",
            ),
            (
                snap(None, Some(url), Some(&upper), None),
                "64 lowercase hex",
            ),
            (
                snap(None, Some(url), Some(&non_hex), None),
                "64 lowercase hex",
            ),
            (
                snap(None, Some(url), Some(&digest[..63]), None),
                "64 lowercase hex",
            ),
            (snap(Some(graph), None, None, Some(vec![])), "non-empty"),
            (
                snap(
                    Some(graph),
                    None,
                    None,
                    Some(vec![
                        SnapQuery::Triangle,
                        SnapQuery::Path3,
                        SnapQuery::Triangle,
                    ]),
                ),
                "listed twice",
            ),
        ];
        for (spec, fragment) in &cases {
            let reason = snap_reason(spec);
            assert!(reason.starts_with("snap generator"), "{reason}");
            assert!(
                reason.contains(fragment),
                "{reason:?} lacks {fragment:?} for {spec:?}"
            );
        }
    }

    #[test]
    fn snap_spec_hash_changes_with_each_field() {
        let url_a = "https://example.org/a.ungraph.txt.gz";
        let url_b = "https://example.org/b.ungraph.txt.gz";
        let digest_a = "ab".repeat(32);
        let digest_b = "cd".repeat(32);
        let amazon = SnapGraph::ComAmazon;
        let specs = [
            snap(Some(amazon), None, None, None),
            snap(Some(SnapGraph::ComDblp), None, None, None),
            snap(Some(amazon), None, None, Some(vec![SnapQuery::Triangle])),
            snap(
                Some(amazon),
                None,
                None,
                Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]),
            ),
            snap(None, Some(url_a), Some(&digest_a), None),
            snap(None, Some(url_b), Some(&digest_a), None),
            snap(None, Some(url_a), Some(&digest_b), None),
            snap(
                None,
                Some(url_a),
                Some(&digest_a),
                Some(vec![SnapQuery::Triangle]),
            ),
        ];
        let hashes: HashSet<String> = specs.iter().map(GeneratorSpec::spec_hash).collect();
        assert_eq!(hashes.len(), specs.len(), "two specs share a spec_hash");
        // A spec hashes the same twice, and a snap spec never hashes as a
        // spec of another kind.
        assert_eq!(specs[0].spec_hash(), specs[0].clone().spec_hash());
        let lubm = GeneratorSpec::Lubm(LubmSpec {
            scale: 1,
            seed: 0,
            threads: 1,
            start_index: 0,
            ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
            queries: None,
        });
        assert!(!hashes.contains(&lubm.spec_hash()));
    }

    /// A `GeneratorSpec::H2o` with exactly the fields given.
    fn h2o(scale: u32, seed: u32, order: H2oOrder) -> GeneratorSpec {
        GeneratorSpec::H2o(H2oSpec {
            scale,
            seed,
            order,
        })
    }

    /// The reason `validate_generator` rejects `spec` with; `spec` must be
    /// invalid.
    fn h2o_reason(spec: &GeneratorSpec) -> String {
        match validate_generator("h", spec).unwrap_err() {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "h");
                reason
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
    }

    /// The `generator:` block of a definition whose only other fields are a
    /// name and a description, parsed.
    fn h2o_generator(block: &str) -> Result<GeneratorSpec, serde_yaml::Error> {
        let yaml = format!("name: h2o-x\ndescription: \"h2o\"\ngenerator:\n{block}");
        let def: BenchmarkDefinition = serde_yaml::from_str(&yaml)?;
        def.validate().expect("the definition is valid");
        Ok(def.generator.expect("the block was parsed"))
    }

    #[test]
    fn h2o_spec_parses_with_its_defaults() {
        let spec = h2o_generator("  kind: h2o\n  scale: 10000000\n").unwrap();
        assert_eq!(spec, h2o(10_000_000, 108, H2oOrder::Shuffled));
        // All three fields are written, so all three feed `spec_hash`.
        assert_eq!(
            serde_yaml::to_string(&spec).unwrap(),
            "kind: h2o\nscale: 10000000\nseed: 108\norder: shuffled\n"
        );
    }

    #[test]
    fn h2o_order_sorted_parses() {
        let spec =
            h2o_generator("  kind: h2o\n  scale: 10000000\n  seed: 7\n  order: sorted\n").unwrap();
        assert_eq!(spec, h2o(10_000_000, 7, H2oOrder::Sorted));
        assert_eq!(
            serde_yaml::to_string(&spec).unwrap(),
            "kind: h2o\nscale: 10000000\nseed: 7\norder: sorted\n"
        );
        // An order outside the enum is a parse error, not a silent default.
        assert!(h2o_generator("  kind: h2o\n  scale: 10000000\n  order: random\n").is_err());
        // So is a missing scale: it has no default.
        assert!(h2o_generator("  kind: h2o\n  seed: 7\n").is_err());
    }

    #[test]
    fn h2o_spec_hash_covers_every_field() {
        let base = h2o(10_000_000, 108, H2oOrder::Shuffled);
        let specs = [
            base.clone(),
            h2o(10_000_001, 108, H2oOrder::Shuffled),
            h2o(10_000_000, 109, H2oOrder::Shuffled),
            h2o(10_000_000, 108, H2oOrder::Sorted),
        ];
        let hashes: HashSet<String> = specs.iter().map(GeneratorSpec::spec_hash).collect();
        assert_eq!(hashes.len(), specs.len(), "two specs share a spec_hash");
        assert_eq!(base.spec_hash(), base.clone().spec_hash());

        // Omitted fields hash as their defaults: the cache of a YAML that
        // spells the defaults out is a hit for one that leaves them off.
        let omitted = h2o_generator("  kind: h2o\n  scale: 10000000\n").unwrap();
        let spelled =
            h2o_generator("  kind: h2o\n  scale: 10000000\n  seed: 108\n  order: shuffled\n")
                .unwrap();
        assert_eq!(omitted.spec_hash(), spelled.spec_hash());
        assert_eq!(omitted.spec_hash(), base.spec_hash());
    }

    #[test]
    fn h2o_scale_below_the_floor_is_rejected() {
        // The floor itself validates, with any seed and either order.
        for order in H2oOrder::ALL {
            validate_generator("h", &h2o(10_000_000, 108, order)).unwrap();
            validate_generator("h", &h2o(u32::MAX, 0, order)).unwrap();
        }
        for scale in [0, 1, 1_000_000, 9_999_999] {
            let reason = h2o_reason(&h2o(scale, 108, H2oOrder::Shuffled));
            assert!(
                reason.starts_with(&format!(
                    "h2o generator scale {scale} is below the floor 10000000: "
                )),
                "{reason}"
            );
            assert!(reason.contains("`small`"), "{reason}");
        }
        // The loader reaches the same check through the definition.
        let def = BenchmarkDefinition {
            name: "h2o-small".to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(h2o(9_999_999, 108, H2oOrder::Sorted)),
        };
        match def.validate().unwrap_err() {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "h2o-small");
                assert!(reason.contains("10000000"), "{reason}");
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
    }

    /// `benchmarks/job-1.yml` … `job-33.yml` are the 33 JOB templates: each
    /// loads through discovery (so it parses, validates and is named for its
    /// file), declares its own template, and no other `job-*.yml` exists.
    #[test]
    fn committed_job_yamls_are_the_33_templates() {
        let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for template in 1..=33u8 {
            let name = format!("job-{template}");
            let def = crate::discovery::load_benchmark(&workspace, &name)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            assert_eq!(
                def.generator,
                Some(GeneratorSpec::Job(JobSpec {
                    template
                })),
                "{name} must declare its own template"
            );
        }
        let committed = std::fs::read_dir(workspace.join("benchmarks"))
            .unwrap()
            .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
            .filter(|file| file.starts_with("job-") && file.ends_with(".yml"))
            .count();
        assert_eq!(committed, 33);
    }

    /// The spec structs carry what the struct variants carried: the same
    /// reasons, the same YAML. (`kermit-bench/tests/spec_hashes.rs` pins the
    /// committed specs' hashes; this checks the shapes it cannot reach.)
    #[test]
    fn each_spec_struct_validates_with_its_old_reason() {
        let watdiv = WatdivSpec {
            scale: 0,
            stress: WatdivStressSpec::default(),
        };
        assert_eq!(
            watdiv.validate().unwrap_err(),
            "watdiv generator scale must be >= 1"
        );
        assert_eq!(
            WatdivBasicSpec {
                scale: 0
            }
            .validate()
            .unwrap_err(),
            "watdiv-basic generator scale must be >= 1"
        );
        let lubm = LubmSpec {
            scale: 1,
            seed: 0,
            threads: 1,
            start_index: 0,
            ontology: String::new(),
            queries: None,
        };
        assert_eq!(
            lubm.validate().unwrap_err(),
            "lubm generator ontology must not be empty"
        );
        let snap = SnapSpec {
            graph: None,
            url: None,
            sha256: None,
            queries: None,
        };
        assert_eq!(
            snap.validate().unwrap_err(),
            "snap generator needs `graph` or `url`"
        );
        let h2o = H2oSpec {
            scale: 9_999_999,
            seed: 108,
            order: H2oOrder::Shuffled,
        };
        assert!(h2o
            .validate()
            .unwrap_err()
            .starts_with("h2o generator scale 9999999 is below the floor 10000000: "));
        assert_eq!(
            JobSpec {
                template: 34
            }
            .validate()
            .unwrap_err(),
            "job generator template must be in 1..=33"
        );

        // The accepted forms, so each rejection above is one field away from a
        // spec that passes.
        assert!(WatdivSpec {
            scale: 1,
            ..watdiv.clone()
        }
        .validate()
        .is_ok());
        assert!(WatdivBasicSpec {
            scale: 1
        }
        .validate()
        .is_ok());
        assert!(LubmSpec {
            ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
            ..lubm
        }
        .validate()
        .is_ok());
        assert!(SnapSpec {
            graph: Some(SnapGraph::ComAmazon),
            ..snap
        }
        .validate()
        .is_ok());
        assert!(H2oSpec {
            scale: H2O_MIN_SCALE,
            ..h2o
        }
        .validate()
        .is_ok());
        assert!(JobSpec {
            template: 33
        }
        .validate()
        .is_ok());

        // `validate_generator` wraps the reason with the benchmark's name.
        match validate_generator("w", &GeneratorSpec::from(watdiv)).unwrap_err() {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "w");
                assert_eq!(reason, "watdiv generator scale must be >= 1");
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
    }

    /// An internally tagged newtype variant serializes as the struct variant
    /// did: the tag, then the fields in declaration order. `spec_hash` is the
    /// hash of this text.
    #[test]
    fn newtype_variants_serialize_as_the_struct_variants_did() {
        let job = GeneratorSpec::from(JobSpec {
            template: 6,
        });
        assert_eq!(
            serde_yaml::to_string(&job).unwrap(),
            "kind: job\ntemplate: 6\n"
        );
        let basic = GeneratorSpec::from(WatdivBasicSpec {
            scale: 10,
        });
        assert_eq!(
            serde_yaml::to_string(&basic).unwrap(),
            "kind: watdiv-basic\nscale: 10\n"
        );
        let h2o = GeneratorSpec::from(H2oSpec {
            scale: 10_000_000,
            seed: 108,
            order: H2oOrder::Shuffled,
        });
        assert_eq!(
            serde_yaml::to_string(&h2o).unwrap(),
            "kind: h2o\nscale: 10000000\nseed: 108\norder: shuffled\n"
        );
        // Every kind survives a round trip through its own YAML, and `From`
        // builds the variant that parsing builds.
        let lubm = GeneratorSpec::from(LubmSpec {
            scale: 2,
            seed: 7,
            threads: 4,
            start_index: 1,
            ontology: "http://example.com/onto".to_string(),
            queries: Some(vec!["q1".to_string(), "q14".to_string()]),
        });
        let watdiv = GeneratorSpec::from(WatdivSpec {
            scale: 3,
            stress: WatdivStressSpec::default(),
        });
        let snap = GeneratorSpec::from(SnapSpec {
            graph: Some(SnapGraph::ComDblp),
            url: None,
            sha256: None,
            queries: Some(vec![SnapQuery::Path3]),
        });
        let lsqb = GeneratorSpec::from(LsqbSpec {
            scale: LsqbScale::Sf0_1,
            queries: Some(vec![LsqbQuery::Q4, LsqbQuery::Q2]),
        });
        let rmat = GeneratorSpec::from(rmat_with(|s| s.order = RmatOrder::Sorted));
        for spec in [job, basic, h2o, lubm, watdiv, snap, lsqb, rmat] {
            let yaml = serde_yaml::to_string(&spec).unwrap();
            assert_eq!(serde_yaml::from_str::<GeneratorSpec>(&yaml).unwrap(), spec);
        }
    }

    /// A `Probability` from parts per million, which the tests spell often.
    fn ppm(ppm: u32) -> Probability { Probability::from_ppm(ppm).expect("within one million") }

    #[test]
    fn probability_parses_and_prints_in_millionths() {
        for (text, expected) in [
            ("0", 0),
            ("0.57", 570_000),
            ("0.19", 190_000),
            ("1", 1_000_000),
            ("0.000001", 1),
            (".5", 500_000),
            ("1e-3", 1_000),
        ] {
            assert_eq!(
                text.parse::<Probability>().unwrap().ppm(),
                expected,
                "{text}"
            );
        }
        for (value, text) in [
            (0, "0"),
            (1, "0.000001"),
            (190_000, "0.19"),
            (570_000, "0.57"),
            (123_456, "0.123456"),
            (1_000_000, "1"),
        ] {
            assert_eq!(ppm(value).to_string(), text);
        }
        // Printing then parsing returns the same probability.
        for value in (0..1_000_000).step_by(997).chain([1_000_000]) {
            let p = ppm(value);
            assert_eq!(p.to_string().parse::<Probability>().unwrap(), p, "{p}");
        }
        assert_eq!(Probability::PPM_PER_ONE, 1_000_000);
        assert_eq!(
            Probability::from_ppm(Probability::PPM_PER_ONE),
            Some(ppm(1_000_000))
        );
        assert_eq!(Probability::from_ppm(Probability::PPM_PER_ONE + 1), None);
        assert!(ppm(1) < ppm(2));
    }

    #[test]
    fn probability_rejects_what_it_cannot_hold() {
        for text in ["", "abc", "0.5x", "nan", "inf", "-inf"] {
            assert_eq!(
                text.parse::<Probability>().unwrap_err(),
                format!("probability {text:?} is not a number")
            );
        }
        for text in ["1.5", "-0.1", "1.000001", "2"] {
            assert_eq!(
                text.parse::<Probability>().unwrap_err(),
                format!("probability {text} is outside [0, 1]")
            );
        }
        // Eight digits are not a whole number of millionths, and neither is
        // half a millionth.
        for text in ["0.1234567", "0.0000005", "0.570000002"] {
            assert_eq!(
                text.parse::<Probability>().unwrap_err(),
                format!("probability {text} is not a whole number of millionths")
            );
        }
        // A decimal within a millionth of a ppm of a whole ppm is that ppm: a
        // float's own rounding error is not a fraction of one.
        assert_eq!("0.5700000000001".parse::<Probability>(), Ok(ppm(570_000)));
    }

    #[test]
    fn probability_round_trips_through_yaml() {
        // `serde_yaml` prints the `f64` in its shortest form.
        assert_eq!(serde_yaml::to_string(&ppm(570_000)).unwrap(), "0.57\n");
        assert_eq!(
            serde_yaml::from_str::<Probability>("0.57").unwrap(),
            ppm(570_000)
        );
        // A YAML integer is a probability too.
        assert_eq!(
            serde_yaml::from_str::<Probability>("1").unwrap(),
            ppm(1_000_000)
        );
        assert_eq!(serde_yaml::from_str::<Probability>("0").unwrap(), ppm(0));
        for value in (0..1_000_000).step_by(997).chain([1, 1_000_000]) {
            let p = ppm(value);
            let yaml = serde_yaml::to_string(&p).unwrap();
            assert_eq!(
                serde_yaml::from_str::<Probability>(&yaml).unwrap(),
                p,
                "{yaml}"
            );
        }
        // The same checks as the command line's, with serde's wrapping.
        let outside = serde_yaml::from_str::<Probability>("1.5").unwrap_err();
        assert!(outside.to_string().contains("outside [0, 1]"), "{outside}");
        let fraction = serde_yaml::from_str::<Probability>("0.1234567").unwrap_err();
        assert!(
            fraction.to_string().contains("whole number of millionths"),
            "{fraction}"
        );
        for bad in ["'0.5'", "[0.5]", "abc"] {
            assert!(serde_yaml::from_str::<Probability>(bad).is_err(), "{bad}");
        }
        // A non-finite YAML number is refused with the same words as the
        // command line's.
        for bad in [".nan", ".inf", "-.inf"] {
            let error = serde_yaml::from_str::<Probability>(bad).unwrap_err();
            assert!(
                error.to_string().contains("is not a number"),
                "{bad}: {error}"
            );
        }
    }

    /// The default R-MAT spec at scale 10, with `change` applied.
    fn rmat_with(change: impl FnOnce(&mut RmatSpec)) -> RmatSpec {
        let mut spec = RmatSpec {
            scale: 10,
            edge_factor: 16,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed: 1,
            order: RmatOrder::Shuffled,
            queries: None,
        };
        change(&mut spec);
        spec
    }

    /// The `generator:` block of a definition whose only other fields are a
    /// name and a description, parsed.
    fn rmat_generator(block: &str) -> Result<GeneratorSpec, serde_yaml::Error> {
        let yaml = format!("name: rmat-x\ndescription: \"rmat\"\ngenerator:\n{block}");
        let def: BenchmarkDefinition = serde_yaml::from_str(&yaml)?;
        def.validate().expect("the definition is valid");
        Ok(def.generator.expect("the block was parsed"))
    }

    #[test]
    fn rmat_constants_are_the_documented_defaults() {
        assert_eq!(DEFAULT_RMAT_A.ppm(), 570_000);
        assert_eq!(DEFAULT_RMAT_B.ppm(), 190_000);
        assert_eq!(DEFAULT_RMAT_C.ppm(), 190_000);
        assert_eq!(DEFAULT_RMAT_EDGE_FACTOR, 16);
        assert_eq!(DEFAULT_RMAT_SEED, 1);
        assert_eq!(RMAT_MAX_SCALE, 26);
        // Graph500's d is the remainder.
        assert_eq!(
            Probability::PPM_PER_ONE
                - DEFAULT_RMAT_A.ppm()
                - DEFAULT_RMAT_B.ppm()
                - DEFAULT_RMAT_C.ppm(),
            50_000
        );
    }

    #[test]
    fn rmat_order_names_match_their_serde_spelling() {
        for order in RmatOrder::ALL {
            assert_eq!(
                serde_yaml::to_string(&order).unwrap().trim_end(),
                order.name()
            );
            let parsed: RmatOrder = serde_yaml::from_str(order.name()).unwrap();
            assert_eq!(parsed, order);
        }
        assert_eq!(RmatOrder::ALL.map(RmatOrder::name), ["shuffled", "sorted"]);
        assert_eq!(RmatOrder::default(), RmatOrder::Shuffled);
        assert_eq!(RmatOrder::ALL[0], RmatOrder::default());
        assert!(serde_yaml::from_str::<RmatOrder>("random").is_err());
    }

    #[test]
    fn rmat_spec_parses_with_its_defaults() {
        let spec = rmat_generator("  kind: rmat\n  scale: 10\n").unwrap();
        assert_eq!(spec, GeneratorSpec::Rmat(rmat_with(|_| {})));
        // Every field but `queries` is written, so all of them feed
        // `spec_hash`; the probabilities print as decimals.
        assert_eq!(
            serde_yaml::to_string(&spec).unwrap(),
            "kind: rmat\nscale: 10\nedge_factor: 16\na: 0.57\nb: 0.19\nc: 0.19\nseed: 1\norder: \
             shuffled\n"
        );
        // The bare struct has the same defaults.
        assert_eq!(
            serde_yaml::from_str::<RmatSpec>("scale: 10\n").unwrap(),
            rmat_with(|_| {})
        );
    }

    #[test]
    fn rmat_spec_parses_every_field() {
        let spec = rmat_generator(
            "  kind: rmat\n  scale: 12\n  edge_factor: 8\n  a: 0.45\n  b: 0.22\n  c: 0.22\n  \
             seed: 7\n  order: sorted\n  queries: [triangle, clique4]\n",
        )
        .unwrap();
        let expected = GeneratorSpec::Rmat(rmat_with(|s| {
            s.scale = 12;
            s.edge_factor = 8;
            s.a = ppm(450_000);
            s.b = ppm(220_000);
            s.c = ppm(220_000);
            s.seed = 7;
            s.order = RmatOrder::Sorted;
            s.queries = Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]);
        }));
        assert_eq!(spec, expected);
        // It survives a round trip through its own YAML.
        let yaml = serde_yaml::to_string(&spec).unwrap();
        assert_eq!(serde_yaml::from_str::<GeneratorSpec>(&yaml).unwrap(), spec);
        // A YAML integer is a probability: `a: 1` is one, here with the bare
        // struct, which does not validate.
        let bare = serde_yaml::from_str::<RmatSpec>("scale: 10\na: 1\n").unwrap();
        assert_eq!(bare.a.ppm(), Probability::PPM_PER_ONE);

        // A missing scale has no default; an order or probability outside
        // its type is a parse error, not a silent default.
        assert!(rmat_generator("  kind: rmat\n  seed: 7\n").is_err());
        assert!(rmat_generator("  kind: rmat\n  scale: 10\n  order: random\n").is_err());
        assert!(rmat_generator("  kind: rmat\n  scale: 10\n  a: 1.5\n").is_err());
        assert!(rmat_generator("  kind: rmat\n  scale: 10\n  a: 0.1234567\n").is_err());
        assert!(rmat_generator("  kind: rmat\n  scale: 10\n  queries: [path4]\n").is_err());
    }

    #[test]
    fn rmat_spec_hash_covers_every_field() {
        let base = GeneratorSpec::Rmat(rmat_with(|_| {}));
        let specs = [
            base.clone(),
            GeneratorSpec::Rmat(rmat_with(|s| s.scale = 11)),
            GeneratorSpec::Rmat(rmat_with(|s| s.edge_factor = 17)),
            GeneratorSpec::Rmat(rmat_with(|s| s.a = ppm(570_001))),
            GeneratorSpec::Rmat(rmat_with(|s| s.b = ppm(190_001))),
            GeneratorSpec::Rmat(rmat_with(|s| s.c = ppm(190_001))),
            GeneratorSpec::Rmat(rmat_with(|s| s.seed = 2)),
            GeneratorSpec::Rmat(rmat_with(|s| s.order = RmatOrder::Sorted)),
            GeneratorSpec::Rmat(rmat_with(|s| s.queries = Some(vec![SnapQuery::Triangle]))),
        ];
        let hashes: HashSet<String> = specs.iter().map(GeneratorSpec::spec_hash).collect();
        assert_eq!(hashes.len(), specs.len(), "two specs share a spec_hash");
        assert_eq!(base.spec_hash(), base.clone().spec_hash());

        // Omitted fields hash as their defaults, and a decimal hashes as the
        // millionths it names: the cache of a YAML that spells the defaults
        // out is a hit for one that leaves them off.
        let omitted = rmat_generator("  kind: rmat\n  scale: 10\n").unwrap();
        let spelled = rmat_generator(
            "  kind: rmat\n  scale: 10\n  edge_factor: 16\n  a: 0.570\n  b: 0.19\n  c: 0.19\n  \
             seed: 1\n  order: shuffled\n",
        )
        .unwrap();
        assert_eq!(omitted.spec_hash(), spelled.spec_hash());
        assert_eq!(omitted.spec_hash(), base.spec_hash());
    }

    #[test]
    fn rmat_validate_accepts_the_edges_of_its_ranges() {
        for spec in [
            rmat_with(|_| {}),
            rmat_with(|s| s.scale = 26),
            // 2 x 31 x 2^26 rows is the most 2^26 vertices allow.
            rmat_with(|s| {
                s.scale = 26;
                s.edge_factor = 31;
            }),
            rmat_with(|s| {
                s.scale = 3;
                s.edge_factor = 1;
            }),
            // 96 rows of the 120 vertex pairs.
            rmat_with(|s| {
                s.scale = 4;
                s.edge_factor = 3;
            }),
            // d is one millionth.
            rmat_with(|s| {
                s.a = ppm(999_997);
                s.b = ppm(1);
                s.c = ppm(1);
            }),
            rmat_with(|s| s.queries = Some(vec![SnapQuery::Clique4, SnapQuery::Triangle])),
        ] {
            spec.validate().unwrap();
        }
    }

    #[test]
    fn rmat_validate_names_the_first_problem() {
        let cases = [
            // Each check, alone.
            (
                rmat_with(|s| s.scale = 0),
                "rmat generator scale 0 is outside 1..=26",
            ),
            (
                rmat_with(|s| s.scale = 27),
                "rmat generator scale 27 is outside 1..=26",
            ),
            (
                rmat_with(|s| s.edge_factor = 0),
                "rmat generator edge_factor must be at least 1",
            ),
            (
                rmat_with(|s| s.a = ppm(0)),
                "rmat generator a = 0; a, b, c and d must each be at least 0.000001",
            ),
            (
                rmat_with(|s| s.b = ppm(0)),
                "rmat generator b = 0; a, b, c and d must each be at least 0.000001",
            ),
            (
                rmat_with(|s| s.c = ppm(0)),
                "rmat generator c = 0; a, b, c and d must each be at least 0.000001",
            ),
            // d is what is left: zero, and below zero.
            (
                rmat_with(|s| {
                    s.a = ppm(400_000);
                    s.b = ppm(300_000);
                    s.c = ppm(300_000);
                }),
                "rmat generator d = 0; a, b, c and d must each be at least 0.000001",
            ),
            (
                rmat_with(|s| {
                    s.a = ppm(500_000);
                    s.b = ppm(300_000);
                    s.c = ppm(300_000);
                }),
                "rmat generator d = -0.1; a, b, c and d must each be at least 0.000001",
            ),
            (
                rmat_with(|s| {
                    s.scale = 26;
                    s.edge_factor = 32;
                }),
                "rmat generator has 4294967296 rows at scale 26 and edge_factor 32, more than one \
                 batch holds (4294967295)",
            ),
            (
                rmat_with(|s| {
                    s.scale = 4;
                    s.edge_factor = 4;
                }),
                "rmat generator wants 64 edges, more than half of the 120 vertex pairs at scale 4",
            ),
            (
                rmat_with(|s| {
                    s.scale = 1;
                    s.edge_factor = 1;
                }),
                "rmat generator wants 2 edges, more than half of the 1 vertex pairs at scale 1",
            ),
            (
                rmat_with(|s| s.queries = Some(vec![])),
                "rmat generator queries list must be non-empty if provided (omit to run all four)",
            ),
            (
                rmat_with(|s| {
                    s.queries = Some(vec![
                        SnapQuery::Triangle,
                        SnapQuery::Path3,
                        SnapQuery::Triangle,
                    ]);
                }),
                "rmat generator query 'triangle' is listed twice",
            ),
            // The checks run in order: with two problems, the earlier one is
            // reported.
            (
                rmat_with(|s| {
                    s.scale = 0;
                    s.edge_factor = 0;
                    s.a = ppm(0);
                }),
                "rmat generator scale 0 is outside 1..=26",
            ),
            (
                rmat_with(|s| {
                    s.edge_factor = 0;
                    s.a = ppm(0);
                }),
                "rmat generator edge_factor must be at least 1",
            ),
            (
                rmat_with(|s| {
                    s.b = ppm(0);
                    s.c = ppm(0);
                }),
                "rmat generator b = 0; a, b, c and d must each be at least 0.000001",
            ),
            (
                rmat_with(|s| {
                    s.scale = 26;
                    s.edge_factor = 40;
                    s.a = ppm(0);
                }),
                "rmat generator a = 0; a, b, c and d must each be at least 0.000001",
            ),
            (
                rmat_with(|s| {
                    s.scale = 3;
                    s.edge_factor = 1_000_000_000;
                }),
                "rmat generator has 16000000000 rows at scale 3 and edge_factor 1000000000, more \
                 than one batch holds (4294967295)",
            ),
            (
                rmat_with(|s| {
                    s.scale = 3;
                    s.edge_factor = 2;
                    s.queries = Some(vec![]);
                }),
                "rmat generator wants 16 edges, more than half of the 28 vertex pairs at scale 3",
            ),
        ];
        for (spec, message) in cases {
            assert_eq!(spec.validate().unwrap_err(), message, "{spec:?}");
        }
    }

    #[test]
    fn rmat_validate_is_reached_through_the_loader() {
        let spec = rmat_with(|s| s.a = ppm(0));
        match validate_generator("r", &GeneratorSpec::Rmat(spec.clone())).unwrap_err() {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "r");
                assert_eq!(reason, spec.validate().unwrap_err());
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
        validate_generator("r", &GeneratorSpec::Rmat(rmat_with(|_| {}))).unwrap();

        // The definition reaches the same check.
        let def = BenchmarkDefinition {
            name: "rmat-bad".to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(GeneratorSpec::Rmat(rmat_with(|s| s.scale = 27))),
        };
        match def.validate().unwrap_err() {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "rmat-bad");
                assert!(reason.contains("scale 27"), "{reason}");
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
    }

    /// Pins the encoding against the NIST SHA-256 vector for `"abc"`. The
    /// digests this crate emits are written into `meta.json` and compared on
    /// later runs, so a formatting change here would read as spec drift on
    /// every already-cached benchmark.
    #[test]
    fn hex_digest_matches_the_nist_abc_vector() {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(b"abc");
        assert_eq!(
            hex_digest(&h.finalize()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}

/// The spec structs' clap derives (feature `clap`): the flags of `bench gen
/// <kind>` are the fields of the spec, and every flag's default is its serde
/// default.
#[cfg(all(test, feature = "clap"))]
mod clap_tests {
    use {
        super::*,
        clap::{Args, Command, FromArgMatches, ValueEnum},
    };

    /// Parses `args` as the flags of one spec struct alone.
    fn parse<A: Args + FromArgMatches>(args: &[&str]) -> Result<A, clap::Error> {
        let matches = A::augment_args(Command::new("spec").no_binary_name(true))
            .try_get_matches_from(args)?;
        A::from_arg_matches(&matches)
    }

    /// The message clap refuses `args` with.
    fn refusal<A: Args + FromArgMatches + std::fmt::Debug>(args: &[&str]) -> String {
        parse::<A>(args)
            .expect_err(&format!("{args:?} should be refused"))
            .to_string()
    }

    fn yaml<T: serde::de::DeserializeOwned>(text: &str) -> T {
        serde_yaml::from_str(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
    }

    #[test]
    fn h2o_flags_default_to_the_serde_defaults() {
        let flags: H2oSpec = parse(&["--scale", "10000000"]).unwrap();
        assert_eq!(flags, yaml::<H2oSpec>("scale: 10000000"));
        assert_eq!(flags, H2oSpec {
            scale: 10_000_000,
            seed: 108,
            order: H2oOrder::Shuffled,
        });

        let flags: H2oSpec =
            parse(&["--scale", "12000000", "--seed", "7", "--order", "sorted"]).unwrap();
        assert_eq!(
            flags,
            yaml::<H2oSpec>("scale: 12000000\nseed: 7\norder: sorted")
        );
        assert_eq!(flags.order, H2oOrder::Sorted);
    }

    #[test]
    fn h2o_scale_below_the_floor_is_a_usage_error() {
        let message = refusal::<H2oSpec>(&["--scale", "9999999"]);
        assert!(
            message.contains("--scale") && message.contains("10000000"),
            "{message}"
        );
        assert!(parse::<H2oSpec>(&["--scale", "10000000"]).is_ok());
        assert!(parse::<H2oSpec>(&[]).is_err(), "--scale has no default");
        assert!(parse::<H2oSpec>(&["--scale", "10000000", "--order", "random"]).is_err());
    }

    #[test]
    fn rmat_flags_default_to_the_serde_defaults() {
        let flags: RmatSpec = parse(&["--scale", "10"]).unwrap();
        assert_eq!(flags, yaml::<RmatSpec>("scale: 10"));
        assert_eq!(flags, RmatSpec {
            scale: 10,
            edge_factor: 16,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed: 1,
            order: RmatOrder::Shuffled,
            queries: None,
        });

        let flags: RmatSpec = parse(&[
            "--scale",
            "12",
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
            "triangle,clique4",
        ])
        .unwrap();
        assert_eq!(
            flags,
            yaml::<RmatSpec>(
                "scale: 12\nedge_factor: 8\na: 0.45\nb: 0.22\nc: 0.22\nseed: 7\norder: \
                 sorted\nqueries: [triangle, clique4]"
            )
        );
        assert_eq!(flags.order, RmatOrder::Sorted);
        assert_eq!(flags.a.ppm(), 450_000);
        assert_eq!(
            flags.queries,
            Some(vec![SnapQuery::Triangle, SnapQuery::Clique4])
        );
    }

    #[test]
    fn rmat_scale_and_edge_factor_outside_their_ranges_are_usage_errors() {
        for scale in ["0", "27"] {
            let message = refusal::<RmatSpec>(&["--scale", scale]);
            assert!(
                message.contains("--scale") && message.contains("1..=26"),
                "{message}"
            );
        }
        for scale in ["1", "26"] {
            assert!(parse::<RmatSpec>(&["--scale", scale]).is_ok(), "{scale}");
        }
        assert!(parse::<RmatSpec>(&[]).is_err(), "--scale has no default");
        let message = refusal::<RmatSpec>(&["--scale", "10", "--edge-factor", "0"]);
        assert!(message.contains("--edge-factor"), "{message}");
        assert!(parse::<RmatSpec>(&["--scale", "10", "--edge-factor", "1"]).is_ok());
        assert!(parse::<RmatSpec>(&["--scale", "10", "--order", "random"]).is_err());
        assert!(parse::<RmatSpec>(&["--scale", "10", "--queries", "triangle,path4"]).is_err());
    }

    #[test]
    fn rmat_probability_flags_read_a_probability() {
        let message = refusal::<RmatSpec>(&["--scale", "10", "--a", "0.1234567"]);
        assert!(
            message.contains("--a") && message.contains("whole number of millionths"),
            "{message}"
        );
        let message = refusal::<RmatSpec>(&["--scale", "10", "--b", "1.5"]);
        assert!(
            message.contains("--b") && message.contains("outside [0, 1]"),
            "{message}"
        );
        let message = refusal::<RmatSpec>(&["--scale", "10", "--c", "abc"]);
        assert!(
            message.contains("--c") && message.contains("is not a number"),
            "{message}"
        );
        // A sum above one is the spec's `validate`, not the parser's: the
        // flags parse and `bench gen` exits 1 with the message.
        let flags: RmatSpec =
            parse(&["--scale", "10", "--a", "0.5", "--b", "0.3", "--c", "0.3"]).unwrap();
        assert!(flags.validate().unwrap_err().contains("d = -0.1"));
    }

    #[test]
    fn job_template_outside_the_range_is_a_usage_error() {
        for template in ["0", "34"] {
            let message = refusal::<JobSpec>(&["--template", template]);
            assert!(
                message.contains("--template") && message.contains("1..=33"),
                "{message}"
            );
        }
        assert_eq!(parse::<JobSpec>(&["--template", "1"]).unwrap(), JobSpec {
            template: 1
        });
        assert_eq!(
            parse::<JobSpec>(&["--template", "33"]).unwrap().template,
            33
        );
        assert!(parse::<JobSpec>(&[]).is_err(), "--template has no default");
    }

    #[test]
    fn snap_graph_and_url_flags_conflict_and_require_as_documented() {
        let digest = "ab".repeat(32);
        let d = digest.as_str();
        let url = "https://example.invalid/g.ungraph.txt.gz";

        assert!(parse::<SnapSpec>(&["--graph", "com-amazon"]).is_ok());
        assert!(parse::<SnapSpec>(&["--url", url, "--sha256", d]).is_ok());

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
            assert!(
                parse::<SnapSpec>(args).is_err(),
                "{args:?} should be rejected"
            );
        }

        let flags: SnapSpec =
            parse(&["--graph", "com-dblp", "--queries", "triangle,clique4"]).unwrap();
        assert_eq!(
            flags,
            yaml::<SnapSpec>("graph: com-dblp\nqueries: [triangle, clique4]")
        );
        assert_eq!(
            flags.queries,
            Some(vec![SnapQuery::Triangle, SnapQuery::Clique4])
        );
        // An omitted flag is an omitted key.
        assert_eq!(
            parse::<SnapSpec>(&["--graph", "com-dblp"]).unwrap(),
            yaml::<SnapSpec>("graph: com-dblp")
        );
    }

    #[test]
    fn lsqb_flags_parse_to_the_spec_its_yaml_gives() {
        let flags: LsqbSpec = parse(&["--scale", "0.1", "--queries", "q2,q3"]).unwrap();
        assert_eq!(flags, yaml::<LsqbSpec>("scale: 0.1\nqueries: [q2, q3]"));
        assert_eq!(flags, LsqbSpec {
            scale: LsqbScale::Sf0_1,
            queries: Some(vec![LsqbQuery::Q2, LsqbQuery::Q3]),
        });
        // An omitted flag is an omitted key.
        assert_eq!(
            parse::<LsqbSpec>(&["--scale", "example"]).unwrap(),
            yaml::<LsqbSpec>("scale: example")
        );
        assert_eq!(
            parse::<LsqbSpec>(&["--scale", "300"]).unwrap().scale,
            LsqbScale::Sf300
        );
        // `--scale` is required and takes only the nine scale factors; a query
        // outside q1 to q4 is refused.
        assert!(parse::<LsqbSpec>(&[]).is_err(), "--scale has no default");
        for bad in ["0.2", "1000", "sf1", ""] {
            assert!(
                parse::<LsqbSpec>(&["--scale", bad]).is_err(),
                "--scale {bad:?} should be refused"
            );
        }
        assert!(parse::<LsqbSpec>(&["--scale", "1", "--queries", "q1,q5"]).is_err());
    }

    #[test]
    fn watdiv_and_lubm_flags_default_to_the_serde_defaults() {
        let flags: WatdivSpec = parse(&["--scale", "10"]).unwrap();
        assert_eq!(flags, yaml::<WatdivSpec>("scale: 10"));
        assert_eq!(flags.stress, WatdivStressSpec::default());
        let flags: WatdivSpec = parse(&[
            "--scale",
            "10",
            "--max-query-size",
            "7",
            "--query-count",
            "3",
            "--constants-per-query",
            "1",
            "--allow-join-vertex",
        ])
        .unwrap();
        assert_eq!(
            flags,
            yaml::<WatdivSpec>(
                "scale: 10\nstress:\n  max_query_size: 7\n  query_count: 3\n  \
                 constants_per_query: 1\n  allow_join_vertex: true\n"
            )
        );

        assert_eq!(
            parse::<WatdivBasicSpec>(&["--scale", "10"]).unwrap(),
            yaml::<WatdivBasicSpec>("scale: 10")
        );

        let flags: LubmSpec = parse(&["--scale", "1"]).unwrap();
        assert_eq!(flags, yaml::<LubmSpec>("scale: 1"));
        assert_eq!(flags.ontology, DEFAULT_LUBM_ONTOLOGY);
        assert_eq!(flags.queries, None);
        let flags: LubmSpec = parse(&[
            "--scale",
            "2",
            "--seed",
            "5",
            "--threads",
            "4",
            "--start-index",
            "3",
            "--ontology",
            "http://example.invalid/o.owl",
            "--queries",
            "q1,q14",
        ])
        .unwrap();
        assert_eq!(
            flags,
            yaml::<LubmSpec>(
                "scale: 2\nseed: 5\nthreads: 4\nstart_index: 3\n\
                 ontology: http://example.invalid/o.owl\nqueries: [q1, q14]\n"
            )
        );
    }

    #[test]
    fn scale_zero_is_a_usage_error_for_watdiv_watdiv_basic_and_lubm() {
        for message in [
            refusal::<WatdivSpec>(&["--scale", "0"]),
            refusal::<WatdivBasicSpec>(&["--scale", "0"]),
            refusal::<LubmSpec>(&["--scale", "0"]),
        ] {
            assert!(message.contains("--scale"), "{message}");
        }
    }

    #[test]
    fn value_enum_names_are_the_spec_names() {
        fn clap_names<V: ValueEnum>() -> Vec<String> {
            V::value_variants()
                .iter()
                .map(|v| {
                    v.to_possible_value()
                        .expect("no variant is skipped")
                        .get_name()
                        .to_string()
                })
                .collect()
        }
        let graphs: Vec<String> = SnapGraph::ALL
            .iter()
            .map(|g| g.name().to_string())
            .collect();
        assert_eq!(clap_names::<SnapGraph>(), graphs);
        let queries: Vec<String> = SnapQuery::ALL
            .iter()
            .map(|q| q.name().to_string())
            .collect();
        assert_eq!(clap_names::<SnapQuery>(), queries);
        let orders: Vec<String> = H2oOrder::ALL.iter().map(|o| o.name().to_string()).collect();
        assert_eq!(clap_names::<H2oOrder>(), orders);
        let scales: Vec<String> = LsqbScale::ALL
            .iter()
            .map(|s| s.as_str().to_string())
            .collect();
        assert_eq!(clap_names::<LsqbScale>(), scales);
        let lsqb_queries: Vec<String> = LsqbQuery::ALL
            .iter()
            .map(|q| q.name().to_string())
            .collect();
        assert_eq!(clap_names::<LsqbQuery>(), lsqb_queries);
        let rmat_orders: Vec<String> = RmatOrder::ALL
            .iter()
            .map(|o| o.name().to_string())
            .collect();
        assert_eq!(clap_names::<RmatOrder>(), rmat_orders);
    }
}
