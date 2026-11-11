//! The R-MAT generator through the layer's public API: `run` over an
//! `RmatGenerator`, then the Parquet file, `benchmark.yml` and `meta.json` it
//! leaves behind, read back the way `bench run` reads them.
//!
//! The reference plan is scale 8, edge factor 4 (256 vertex ids, 1,024
//! undirected edges, so 2,048 `edge` rows) at seed 1, under three skews.

use {
    kermit_bench::{
        cache::sha256_hex, BenchmarkDefinition, Probability, RmatOrder, RmatSpec, SnapQuery,
    },
    kermit_ds::{read_parquet, RelationHeader, Tuples},
    kermit_generate::{
        graph::rule,
        rmat::{RmatExtras, RmatGenerator, RmatPlan},
        run, GeneratedMeta,
    },
    kermit_rdf::generator::{read_meta_json, Target},
    sha2::{Digest, Sha256},
    std::{
        collections::{HashMap, HashSet},
        fs,
        path::{Path, PathBuf},
    },
};

/// The benchmark's name, which is also the last component of its directory.
const BENCH_NAME: &str = "rmat-test";

const SCALE: u32 = 8;

const EDGE_FACTOR: u32 = 4;

const SEED: u32 = 1;

/// 2^`SCALE` vertex ids.
const VERTICES: usize = 1 << SCALE;

/// m = `EDGE_FACTOR` × 2^`SCALE` distinct undirected edges.
const EDGES: usize = EDGE_FACTOR as usize * VERTICES;

/// A skew: its name, then a, b and c in parts per million (d is the rest).
type Skew = (&'static str, u32, u32, u32);

const UNIFORM: Skew = ("uniform", 250_000, 250_000, 250_000);

const MILD: Skew = ("mild", 450_000, 220_000, 220_000);

const GRAPH500: Skew = ("graph500", 570_000, 190_000, 190_000);

const SKEWS: [Skew; 3] = [UNIFORM, MILD, GRAPH500];

fn ppm(value: u32) -> Probability {
    Probability::from_ppm(value).expect("a probability within [0, 1]")
}

/// The reference plan under `skew`.
fn reference_plan(skew: Skew) -> RmatPlan {
    let (_, a, b, c) = skew;
    RmatPlan::from_spec(&RmatSpec {
        scale: SCALE,
        edge_factor: EDGE_FACTOR,
        a: ppm(a),
        b: ppm(b),
        c: ppm(c),
        seed: SEED,
        order: RmatOrder::Shuffled,
        queries: None,
    })
    .unwrap()
}

/// One generated benchmark, read back from disk.
struct Output {
    /// Keeps the directory alive.
    _dir: tempfile::TempDir,
    out_dir: PathBuf,
    meta: GeneratedMeta<RmatExtras>,
    definition: BenchmarkDefinition,
    header: RelationHeader,
    /// The `edge` relation as `read_parquet` returns it.
    edges: Tuples,
}

impl Output {
    /// The `expected` count `benchmark.yml` records for `query`.
    fn expected(&self, query: &str) -> u64 {
        let definition = self
            .definition
            .queries
            .iter()
            .find(|q| q.name == query)
            .unwrap_or_else(|| panic!("benchmark.yml has no query {query}"));
        definition
            .expected
            .unwrap_or_else(|| panic!("{query} has no expected count"))
    }

    fn query_names(&self) -> Vec<&str> {
        self.definition
            .queries
            .iter()
            .map(|q| q.name.as_str())
            .collect()
    }
}

/// Generates the reference plan under `skew`, `seed`, `order` and `queries`
/// into `<tempdir>/rmat-test`, with tag `test` and no spec hash.
fn generate(skew: Skew, seed: u32, order: RmatOrder, queries: Option<&[SnapQuery]>) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let out_dir = dir.path().join(BENCH_NAME);
    let target = Target {
        out_dir: &out_dir,
        bench_name: BENCH_NAME,
        tag: "test",
        spec_hash: None,
    };
    let generator = RmatGenerator::new(target, reference_plan(skew), seed, order, queries);
    let meta = run(&generator).unwrap();
    let yaml = fs::read_to_string(out_dir.join("benchmark.yml")).unwrap();
    let definition: BenchmarkDefinition = serde_yaml::from_str(&yaml).unwrap();
    let (header, edges) = read_parquet(out_dir.join("edge.parquet")).unwrap();
    Output {
        _dir: dir,
        out_dir,
        meta,
        definition,
        header,
        edges,
    }
}

/// Each vertex with an edge, with its degree: how often it is a row's first
/// value.
fn degree_of(edges: &Tuples) -> HashMap<usize, u64> {
    let mut degrees: HashMap<usize, u64> = HashMap::new();
    for row in edges.rows() {
        *degrees.entry(row[0]).or_default() += 1;
    }
    degrees
}

/// Asserts that `edges` is a simple undirected graph written both ways: ids
/// within the id space, no self-loop, no repeated row, every row's reverse
/// present. Returns the number of undirected edges.
fn assert_simple_symmetric(edges: &Tuples, context: &str) -> usize {
    let rows: HashSet<(usize, usize)> = edges.rows().map(|row| (row[0], row[1])).collect();
    assert_eq!(rows.len(), edges.len(), "{context}: a repeated row");
    for &(u, v) in &rows {
        assert!(
            u < VERTICES && v < VERTICES,
            "{context}: ({u}, {v}) is outside the id space"
        );
        assert_ne!(u, v, "{context}: a self-loop at {u}");
        assert!(
            rows.contains(&(v, u)),
            "{context}: ({u}, {v}) has no reverse"
        );
    }
    rows.len() / 2
}

#[test]
fn run_leaves_the_edge_relation_and_meta() {
    let (_, a, b, c) = GRAPH500;
    let d = Probability::PPM_PER_ONE - a - b - c;
    for order in RmatOrder::ALL {
        let out = generate(GRAPH500, SEED, order, None);
        let context = format!("graph500 {order:?}");

        // The file, with no half-written sibling.
        assert!(out.out_dir.join("edge.parquet").is_file(), "{context}");
        assert!(!out.out_dir.join("edge.parquet.part").exists(), "{context}");

        // The relation: `edge(src, dst)`, 2m rows, a simple symmetric graph
        // of exactly m undirected edges.
        assert_eq!(out.header.name(), "edge", "{context}");
        assert_eq!(out.header.attrs(), ["src", "dst"], "{context}");
        assert_eq!(
            (out.edges.len(), out.edges.arity()),
            (2 * EDGES, 2),
            "{context}"
        );
        assert_eq!(
            assert_simple_symmetric(&out.edges, &context),
            EDGES,
            "{context}"
        );

        // benchmark.yml: one relation with a `file://` URL and its digest.
        let listed: Vec<&str> = out
            .definition
            .relations
            .iter()
            .map(|relation| relation.name.as_str())
            .collect();
        assert_eq!(listed, ["edge"], "{context}");
        let relation = &out.definition.relations[0];
        let url = relation.url.as_deref().unwrap();
        let path = Path::new(url.strip_prefix("file://").expect("a file:// url"));
        assert!(path.is_file(), "{context}");
        assert_eq!(
            relation.sha256.as_deref(),
            Some(sha256_hex(path).unwrap().as_str()),
            "{context}"
        );

        // benchmark.yml: the four queries in order, each with a count.
        let names: Vec<&str> = SnapQuery::ALL.iter().map(|query| query.name()).collect();
        assert_eq!(out.query_names(), names, "{context}");
        for (query, definition) in SnapQuery::ALL.iter().zip(&out.definition.queries) {
            assert_eq!(definition.query, rule(*query), "{context}");
            assert!(
                definition.expected.is_some(),
                "{context} {}",
                definition.name
            );
        }
        assert_eq!(
            out.definition.description,
            format!(
                "R-MAT scale {SCALE}, edge factor {EDGE_FACTOR}, a/b/c/d = {}/{}/{}/{}, seed \
                 {SEED}, {} rows: one symmetric `edge` relation; queries count walks, not simple \
                 paths or cycles",
                ppm(a),
                ppm(b),
                ppm(c),
                ppm(d),
                order.name()
            ),
            "{context}"
        );

        // meta.json: the kind, the counts and the relation's record.
        assert_eq!(out.meta.kind, "rmat", "{context}");
        assert_eq!(
            (out.meta.relation_count, out.meta.query_count),
            (1, 4),
            "{context}"
        );
        let record = &out.meta.relations[0];
        assert_eq!(record.name, "edge", "{context}");
        assert_eq!(record.columns, ["src", "dst"], "{context}");
        assert_eq!(record.rows, 2 * EDGES as u64, "{context}");
        assert_eq!(
            Some(record.sha256.as_str()),
            relation.sha256.as_deref(),
            "{context}"
        );

        // meta.json: the extras. The draw record adds up (every draw is kept,
        // a self-loop or a repeat), and the degree figures equal a count over
        // the rows read back.
        let extras = &out.meta.extras;
        assert_eq!(
            (extras.scale, extras.edge_factor, extras.seed, extras.order),
            (SCALE, EDGE_FACTOR, SEED, order),
            "{context}"
        );
        assert_eq!(
            (extras.a, extras.b, extras.c, extras.d),
            (ppm(a), ppm(b), ppm(c), ppm(d)),
            "{context}"
        );
        assert_eq!(
            extras.draws,
            EDGES as u64 + extras.self_loops + extras.duplicates,
            "{context}"
        );
        // Graph500 skew puts much of the mass on the diagonal and the hot
        // corner, so the 1,024 draws cannot all be distinct non-loops.
        assert!(extras.self_loops + extras.duplicates > 0, "{context}");
        // Each drop leaves a deficit, so a second round was drawn.
        assert!(extras.rounds >= 2, "{context}");
        let degrees = degree_of(&out.edges);
        assert_eq!(
            extras.vertices_with_edges,
            degrees.len() as u64,
            "{context}"
        );
        assert_eq!(
            extras.max_degree,
            degrees.values().copied().max().unwrap(),
            "{context}"
        );
        let read: GeneratedMeta<RmatExtras> = read_meta_json(&out.out_dir).unwrap();
        assert_eq!(&read.extras, extras, "{context}");
    }
}
