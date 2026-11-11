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

/// The four counts of a symmetric, loop-free graph on `n` vertices, from its
/// dense adjacency matrix, as `(query name, count)`. It shares no code with
/// `graph::expected_counts`.
fn dense_counts(edges: &Tuples, n: usize) -> [(&'static str, u64); 4] {
    let mut a = vec![0u64; n * n];
    for row in edges.rows() {
        a[row[0] * n + row[1]] = 1;
    }
    // a2 = A·A.
    let mut a2 = vec![0u64; n * n];
    for i in 0..n {
        for k in 0..n {
            let aik = a[i * n + k];
            if aik == 0 {
                continue;
            }
            for j in 0..n {
                a2[i * n + j] += aik * a[k * n + j];
            }
        }
    }
    let degree: Vec<u64> = (0..n).map(|i| a[i * n..(i + 1) * n].iter().sum()).collect();
    let (mut path3, mut triangle, mut cycle4) = (0u64, 0u64, 0u64);
    for i in 0..n {
        for j in 0..n {
            // 1ᵀA³1 = Σ (A²)_ij · (A·1)_j; tr(A³) = Σ (A²)_ij · A_ji;
            // tr(A⁴) = Σ (A²)_ij · (A²)_ji.
            path3 += a2[i * n + j] * degree[j];
            triangle += a2[i * n + j] * a[j * n + i];
            cycle4 += a2[i * n + j] * a2[j * n + i];
        }
    }
    // Four mutually adjacent vertices p < q < r < s, each counted once; each
    // is 24 assignments of the query's four variables.
    let adjacent = |u: usize, v: usize| a[u * n + v] == 1;
    let mut cliques = 0u64;
    for p in 0..n {
        for q in p + 1..n {
            if !adjacent(p, q) {
                continue;
            }
            for r in q + 1..n {
                if !(adjacent(p, r) && adjacent(q, r)) {
                    continue;
                }
                for s in r + 1..n {
                    if adjacent(p, s) && adjacent(q, s) && adjacent(r, s) {
                        cliques += 1;
                    }
                }
            }
        }
    }
    [
        ("path3", path3),
        ("triangle", triangle),
        ("cycle4", cycle4),
        ("clique4", 24 * cliques),
    ]
}

#[test]
fn the_reference_plan_counts_match_a_dense_matrix_count() {
    let mut cliques_seen = 0;
    for skew in SKEWS {
        for order in RmatOrder::ALL {
            let out = generate(skew, SEED, order, None);
            for (query, count) in dense_counts(&out.edges, VERTICES) {
                assert_eq!(out.expected(query), count, "{query} {} {order:?}", skew.0);
                // Each count is nonzero, or the equality above is trivial.
                if query == "clique4" {
                    cliques_seen += count;
                } else {
                    assert!(
                        count > 0,
                        "{query} {} {order:?}: nothing is counted",
                        skew.0
                    );
                }
            }
        }
    }
    assert!(
        cliques_seen > 0,
        "no skew has a 4-clique, so clique4 is never exercised"
    );
}

#[test]
fn the_same_spec_reproduces_and_another_seed_differs() {
    for order in RmatOrder::ALL {
        let first = generate(GRAPH500, SEED, order, None);
        let second = generate(GRAPH500, SEED, order, None);
        assert_eq!(first.edges, second.edges, "{order:?}");
        // The files are byte-identical too: the records hold their hashes.
        assert_eq!(first.meta.relations, second.meta.relations, "{order:?}");
        assert_eq!(first.meta.extras, second.meta.extras, "{order:?}");

        let other = generate(GRAPH500, SEED + 1, order, None);
        assert_eq!(other.meta.extras.seed, 2, "{order:?}");
        assert_ne!(other.edges, first.edges, "{order:?}");
    }
}

#[test]
fn sorted_rows_are_the_shuffled_rows_sorted() {
    for skew in SKEWS {
        let shuffled = generate(skew, SEED, RmatOrder::Shuffled, None);
        let sorted = generate(skew, SEED, RmatOrder::Sorted, None);
        let mut expected = shuffled.edges.clone();
        expected.sort();
        assert_eq!(sorted.edges, expected, "{}", skew.0);
        assert!(sorted.edges.rows().is_sorted(), "{}: not sorted", skew.0);
        // The shuffle moved the rows, so the comparison above is between two
        // different orders.
        assert_ne!(sorted.edges, shuffled.edges, "{}", skew.0);
        // `order` changes row order and nothing else: the draw, the degrees
        // and every count are the same.
        let record = |out: &Output| {
            let e = &out.meta.extras;
            (
                e.draws,
                e.self_loops,
                e.duplicates,
                e.rounds,
                e.vertices_with_edges,
                e.max_degree,
            )
        };
        assert_eq!(record(&sorted), record(&shuffled), "{}", skew.0);
        for query in SnapQuery::ALL {
            let name = query.name();
            assert_eq!(
                sorted.expected(name),
                shuffled.expected(name),
                "{name} {}",
                skew.0
            );
        }
    }
}

#[test]
fn skew_changes_the_graph_but_not_its_size() {
    let graphs: Vec<Output> = SKEWS
        .into_iter()
        .map(|skew| generate(skew, SEED, RmatOrder::Sorted, None))
        .collect();
    for (skew, out) in SKEWS.iter().zip(&graphs) {
        assert_eq!(out.edges.len(), 2 * EDGES, "{}", skew.0);
    }
    assert_ne!(graphs[0].edges, graphs[1].edges);
    assert_ne!(graphs[1].edges, graphs[2].edges);
    // A skewed graph has a hub the uniform one lacks (m = 1,024 over 256
    // vertices gives uniform an average degree of 8).
    assert!(
        graphs[2].meta.extras.max_degree > graphs[0].meta.extras.max_degree,
        "graph500's largest degree {} is not above uniform's {}",
        graphs[2].meta.extras.max_degree,
        graphs[0].meta.extras.max_degree
    );
}

#[test]
fn a_query_subset_keeps_its_order_and_its_counts() {
    let all = generate(GRAPH500, SEED, RmatOrder::Shuffled, None);
    let subset = generate(
        GRAPH500,
        SEED,
        RmatOrder::Shuffled,
        Some(&[SnapQuery::Clique4, SnapQuery::Triangle]),
    );
    assert_eq!(subset.query_names(), ["clique4", "triangle"]);
    assert_eq!(subset.meta.query_count, 2);
    for name in ["clique4", "triangle"] {
        assert_eq!(subset.expected(name), all.expected(name), "{name}");
    }
    // The subset changes the queries, not the graph.
    assert_eq!(subset.edges, all.edges);
}

/// The SHA-256 of an `edge` relation's data, not of its file (the Parquet
/// footer records the `parquet` crate's version): every value of
/// `as_flat()`, in order, as `(v as u64).to_le_bytes()`.
fn digest(tuples: &Tuples) -> String {
    let mut hasher = Sha256::new();
    for &value in tuples.as_flat() {
        hasher.update((value as u64).to_le_bytes());
    }
    hex(&hasher.finalize())
}

/// Lowercase hex, as `bench fetch` compares digests.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").expect("writing to a String never fails");
    }
    out
}

/// Prints the lines of `GOLDEN`, skew by skew and `shuffled` before
/// `sorted`, for pasting. Run it by hand, with
/// `cargo test -p kermit-generate --test rmat print_golden_digests -- --ignored
/// --nocapture`, only when the generator's output has changed on purpose.
#[test]
#[ignore = "prints the golden digests; run by hand when the output changes on purpose"]
fn print_golden_digests() {
    for skew in SKEWS {
        for order in RmatOrder::ALL {
            let out = generate(skew, SEED, order, None);
            println!(
                "    (\"{}\", \"{}\", \"{}\"),",
                skew.0,
                order.name(),
                digest(&out.edges)
            );
        }
    }
}

/// The reference plan's `edge` data under each skew and order (name, order,
/// SHA-256 of the values, see [`digest`]), as `print_golden_digests` prints
/// them.
const GOLDEN: [(&str, &str, &str); 6] = [
    (
        "uniform",
        "shuffled",
        "b91e084d555636a87a0f338434c79bd5386a0c38ce19de2d3bad96084dc6c1a9",
    ),
    (
        "uniform",
        "sorted",
        "7c3b172e353d26f14a106bc9100da4dcb2902c42660fe2abe5e47cf074fcb6d5",
    ),
    (
        "mild",
        "shuffled",
        "cf3b61ed7e9fa31890a81ad906b212f05720add8fbde546e65339b6e41ff441f",
    ),
    (
        "mild",
        "sorted",
        "65f199c6a94c5125f6e419ec6e68c3db7247ae095c6134843444e3b5376f62ad",
    ),
    (
        "graph500",
        "shuffled",
        "87a6c6ee0ae02ef1f68c7b0a1dcc5e26f58edc1535a8d2ff80f00de69212964d",
    ),
    (
        "graph500",
        "sorted",
        "d0e446ca4ba9b56c1d2ade899ebb58bc37711d236d78423f71994d1c2caf43f9",
    ),
];

/// Pins the reference plan's data, under three skews and both orders, to the
/// digests of the generator's own output at the commit that introduced them.
/// The counts are pinned separately, to an independent dense-matrix count
/// (`the_reference_plan_counts_match_a_dense_matrix_count`).
///
/// If these digests must change, the generator's output changed: bump
/// `META_SCHEMA_VERSION` and add an `rmat` floor to `OUTDATED_BEFORE`
/// (`kermit-rdf/src/generator.rs`), so that caches generated before the
/// change are reported as outdated rather than passing as hits. Then run
/// `print_golden_digests` and paste its lines.
#[test]
fn the_reference_plan_matches_its_golden_digests() {
    let mut distinct = HashSet::new();
    for (skew_name, order_name, expected) in GOLDEN {
        let skew = *SKEWS
            .iter()
            .find(|skew| skew.0 == skew_name)
            .unwrap_or_else(|| panic!("no skew named {skew_name}"));
        let order = RmatOrder::ALL
            .into_iter()
            .find(|order| order.name() == order_name)
            .unwrap_or_else(|| panic!("no order named {order_name}"));
        let out = generate(skew, SEED, order, None);
        assert_eq!(digest(&out.edges), expected, "{skew_name} {order_name}");
        distinct.insert(expected);
    }
    // Six cells, six different data: the pin tells every skew and both
    // orders apart.
    assert_eq!(GOLDEN.len(), 6);
    assert_eq!(distinct.len(), 6);
}
