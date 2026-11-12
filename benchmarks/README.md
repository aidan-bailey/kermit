# Kermit Benchmarks

This directory holds YAML benchmark definitions consumed by the `kermit bench` CLI and the `kermit-bench` crate. Each `*.yml` file declares a benchmark: a set of relations (downloaded from remote URLs and cached locally) and one or more named Datalog queries to run against them.

## File layout

- One benchmark per `*.yml` file. The filename stem must match the `name` field exactly (enforced by `kermit_bench::discovery::load_benchmark`).
- `triangle.yml` is the minimal working example.
- `oxford-uniform-s*.yml` and `oxford-zipf-s*.yml` are realistic multi-relation benchmarks from the Oxford DSI dataset.
- `watdiv-example.yml`, `watdiv-basic.yml`, `lubm-example.yml`, and `lubm-reference.yml` are generator-driven examples illustrating the generator schema below; `watdiv-stress-default.yml` is a declarative generator spec (distinct from the frozen `watdiv-stress-*` snapshots covered later).
- `snap-amazon.yml` and `snap-dblp.yml` are generator-driven SNAP community graphs (`kind: snap`: one symmetric `edge` relation, four graph-pattern queries with exact `expected` counts); see [`docs/benchmarks/SNAP.md`](../docs/benchmarks/SNAP.md).
- `h2o.yml` and `h2o-sorted.yml` are generator-driven H2O db-benchmark joins at N = 1e7 (`kind: h2o`: six relations, three queries with exact `expected` counts; the second writes every relation sorted); see [`docs/benchmarks/H2O.md`](../docs/benchmarks/H2O.md).
- `rmat-example.yml` is a generator-driven R-MAT synthetic graph (`kind: rmat`: one symmetric `edge` relation at scale 10, SNAP's `triangle` and `clique4` queries with exact `expected` counts); see [`docs/benchmarks/RMAT.md`](../docs/benchmarks/RMAT.md). The thesis grid adds nine: `rmat-uniform-s12.yml`, `rmat-uniform-s16.yml`, `rmat-uniform-s20.yml`, `rmat-mild-s12.yml`, `rmat-mild-s16.yml`, `rmat-mild-s20.yml`, `rmat-graph500-s12.yml`, `rmat-graph500-s14.yml` and `rmat-graph500-s16.yml`, each with the queries its measured costs allow (RMAT.md, "The committed grid").
- `job-1.yml` … `job-33.yml` are generator-driven specs for the Join Order Benchmark, one per template (`kind: job`: `job-6` holds queries 6a–6f, each with DuckDB's `COUNT(*)` as its `expected`); see [`docs/benchmarks/JOB.md`](../docs/benchmarks/JOB.md).
- `lsqb-sf0.1.yml`, `lsqb-sf1.yml`, `lsqb-sf10.yml` and `lsqb-sf100.yml` are generator-driven LSQB benchmarks over the LDBC social network (`kind: lsqb`: 17 relations, queries `q1` to `q4` with LSQB's published counts as `expected`; the SF 100 one runs `q2` to `q4` only, since `q1` has 38.3 billion answers there); see [`docs/benchmarks/LSQB.md`](../docs/benchmarks/LSQB.md).

## Schema

Each file deserializes into `BenchmarkDefinition` (see `kermit-bench/src/definition.rs`).

A benchmark is **either** static (the relations and queries are spelled out directly) **or** generator-driven (a `generator:` block declares parameters and the data is produced on demand by a `kermit-rdf` pipeline). The two are mutually exclusive — `BenchmarkDefinition::validate` enforces the XOR.

### Common fields

| Field                       | Type               | Required | Description |
|-----------------------------|--------------------|----------|-------------|
| `name`                      | string             | yes      | Benchmark identifier. Must match the filename stem and be non-empty. |
| `description`               | string             | yes      | Human-readable summary. May be empty but the key must be present. |

### Static benchmark fields

| Field                       | Type               | Required | Description |
|-----------------------------|--------------------|----------|-------------|
| `relations`                 | list               | yes      | Relations to load. Must be non-empty; names must be unique within the file. |
| `relations[].name`          | string             | yes      | Relation identifier referenced in Datalog queries below. |
| `relations[].url`           | string             | one of   | HTTP(S) download URL for the relation's Parquet file. Fetched once into the cache. |
| `relations[].path`          | string             | one of   | Workspace-relative path to a committed CSV or Parquet file. Read in place — never downloaded, copied, or cached. |
| `relations[].sha256`        | string (64 lowercase hex) | no | Digest of the relation file, checked against a download before it is cached and re-checked by `bench fetch`; never on `bench run`. Compute with `sha256sum <file>`. |
| `queries`                   | list               | yes      | Named queries to run. Must be non-empty; names must be unique. |
| `queries[].name`            | string             | yes      | Query identifier (used by `kermit bench run <benchmark> -q <query>`). |
| `queries[].description`     | string             | yes      | Human-readable summary of what the query computes. |
| `queries[].query`           | string             | yes      | A Datalog rule parsed by `kermit-parser`. See the grammar below. |
| `queries[].expected`        | integer            | no       | The query's result cardinality, counted as the tuples the join returns (including any multiset duplicates from `HashTrie`-backed relations, not a distinct count). `bench run --verify` runs the query once and aborts on a mismatch. |

Exactly one of `url` and `path` must be set per relation. Use `url` for large or
externally-hosted datasets; use `path` for small worked examples that should be
readable in the repository and runnable offline on a cold cache.

Two constraints apply to `path`, both enforced by `BenchmarkDefinition::validate`:

- It must stay inside the workspace — no absolute paths, no `..` components — because
  it is resolved by joining onto the workspace root.
- Its **file stem must equal the relation's `name`**. The CSV and Parquet loaders take
  the relation's name from the filename, so `path: data/edges.csv` under
  `name: edge` would load a relation the queries cannot refer to.

### Generator block (declarative)

A `generator:` block replaces `relations` and `queries`. On `bench run <name>`, the data is materialised on first invocation and cached for subsequent runs.

| Field                       | Type               | Required | Description |
|-----------------------------|--------------------|----------|-------------|
| `generator.kind`            | `watdiv` \| `watdiv-basic` \| `lubm` \| `snap` \| `h2o` \| `job` \| `lsqb` \| `rmat` | yes      | Selects the generator: a `kermit-rdf` pipeline, or for `snap`, `h2o`, `job`, `lsqb` and `rmat` a `kermit-generate` module. |
| `generator.scale`           | u32 (≥ 1)          | for `watdiv`, `watdiv-basic`, `lubm`, `h2o`, `lsqb` and `rmat` | Scale factor (`watdiv -d <N>` or `lubm-uba -u <N>`); for `h2o`, N, the rows of the fact table, at least 10000000; for `rmat`, log₂ of the vertex count, 1 to 26. `snap` and `job` have no scale: `job`'s data is a fixed IMDb dump and `template` picks the queries. For `lsqb`, an LDBC scale factor, not a u32: a number or a string, one of `example`, `0.1`, `0.3`, `1`, `3`, `10`, `30`, `100`, `300`. |

WatDiv-specific fields (under `generator:` when `kind: watdiv`):

| Field                              | Type   | Default | Description |
|------------------------------------|--------|---------|-------------|
| `generator.stress.max_query_size`  | u32    | 5       | `<max-query-size>` in stress templates. |
| `generator.stress.query_count`     | u32    | 20      | `<query-count>` per stress template. |
| `generator.stress.constants_per_query` | u32 | 2     | `<constants-per-query>`. |
| `generator.stress.allow_join_vertex` | bool | false   | `<allow-join-vertex>`. |

When `kind: watdiv-basic`, the generator runs the WatDiv Basic Testing workload — the 20 canonical L/S/F/C query templates (`kermit_rdf::pipeline::run_basic_pipeline`). The templates are fixed, so there is no `stress` block; `scale` is the only field. See `benchmarks/watdiv-basic.yml`.

Both WatDiv kinds run the vendored binary inside a `bwrap` sandbox (see [`docs/benchmarks/WATDIV.md`](../docs/benchmarks/WATDIV.md)). The sandbox is skipped by `--no-bwrap` on `bench gen watdiv` and `bench gen watdiv-basic`, and by the environment variable `KERMIT_NO_BWRAP` on both paths (`bench gen` and `bench run`): unset, `0`, `false`, `no`, `off` or empty keep it, anything else skips it. `KERMIT_WATDIV_BIN` names the binary on both paths too, and `KERMIT_LUBM_JAR` names LUBM's jar.

LUBM-specific fields (under `generator:` when `kind: lubm`):

| Field                       | Type        | Default                                                     | Description |
|-----------------------------|-------------|-------------------------------------------------------------|-------------|
| `generator.seed`            | u32         | 0                                                           | RNG seed. |
| `generator.threads`         | u32         | 1                                                           | Worker thread count. |
| `generator.start_index`     | u32         | 0                                                           | Starting university index. |
| `generator.ontology`        | string      | `http://www.lehigh.edu/~zhp2/2004/0401/univ-bench.owl`     | Univ-Bench TBox IRI. |
| `generator.queries`         | list of `q1`..`q14` | all 14 if omitted                                  | Subset of LUBM queries to materialise. |

SNAP-specific fields (under `generator:` when `kind: snap`; there is no `scale`):

| Field                       | Type        | Default                                                     | Description |
|-----------------------------|-------------|-------------------------------------------------------------|-------------|
| `generator.graph`           | `com-amazon` \| `com-dblp` \| `com-youtube` | —                                | A named graph with a pinned URL and `.gz` SHA-256. Exactly one of `graph` and `url`. |
| `generator.url`             | string      | —                                                           | `http://` or `https://` URL of a SNAP edge-list `.gz`. Requires `sha256`. |
| `generator.sha256`          | string (64 lowercase hex) | —                                             | SHA-256 of the `.gz` at `url`. Required with `url`, rejected with `graph`. |
| `generator.queries`         | non-empty list of `triangle`, `path3`, `cycle4`, `clique4` | all four                     | Subset of queries to emit; no duplicates. |

See [`docs/benchmarks/SNAP.md`](../docs/benchmarks/SNAP.md) for the graphs, the query semantics and the cleaning rules.

H2O-specific fields (under `generator:` when `kind: h2o`):

| Field                       | Type        | Default                                                     | Description |
|-----------------------------|-------------|-------------------------------------------------------------|-------------|
| `generator.scale`           | u32 (≥ 10000000) | required                                               | N, the rows of the fact table `x`. 10000000 is upstream's floor; a smaller value is rejected by `BenchmarkDefinition::validate`. |
| `generator.seed`            | u32         | 108                                                         | Random seed (upstream's `set.seed(108)`). |
| `generator.order`           | `shuffled` \| `sorted` | `shuffled`                                       | Row order of every relation: as drawn, or sorted. |

All three feed the spec hash, and an omitted `seed` hashes the same as `seed: 108`. See [`docs/benchmarks/H2O.md`](../docs/benchmarks/H2O.md) for the relations, the queries and the floor.

R-MAT-specific fields (under `generator:` when `kind: rmat`):

| Field                       | Type        | Default                                                     | Description |
|-----------------------------|-------------|-------------------------------------------------------------|-------------|
| `generator.scale`           | u32 (1 to 26) | required                                                  | log₂ of the vertex count: n = 2^scale. |
| `generator.edge_factor`     | u32 (≥ 1)   | 16                                                          | m = edge_factor × n distinct undirected edges, so 2m rows. |
| `generator.a`               | probability | 0.57                                                        | Top-left quadrant probability: a number in [0, 1] that is a whole number of millionths. |
| `generator.b`               | probability | 0.19                                                        | Top-right quadrant probability. |
| `generator.c`               | probability | 0.19                                                        | Bottom-left quadrant probability. d = 1 − a − b − c is derived; each of a, b, c and d must be at least 0.000001. |
| `generator.seed`            | u32         | 1                                                           | Random seed. |
| `generator.order`           | `shuffled` \| `sorted` | `shuffled`                                       | Row order of the relation: a uniformly random order, or sorted. |
| `generator.queries`         | non-empty list of `triangle`, `path3`, `cycle4`, `clique4` | all four                     | Subset of queries to emit; no duplicates. |

An omitted field other than `queries` hashes the same as its default written out, so `a: 0.57` and an omitted `a` are one spec; an omitted `queries` (all four) and a written-out list of all four are different specs. See [`docs/benchmarks/RMAT.md`](../docs/benchmarks/RMAT.md) for the model, the validation messages and the sizes.

JOB-specific fields (under `generator:` when `kind: job`; there is no `scale`):

| Field                       | Type        | Required | Description |
|-----------------------------|-------------|----------|-------------|
| `generator.template`        | u8 (1–33)   | yes      | The JOB template: `job-<N>` holds every variant of template N (`job-6` = 6a–6f). `BenchmarkDefinition::validate` rejects a template outside 1–33. |

A `job` benchmark needs DuckDB (on `PATH` inside `nix develop`, or at `KERMIT_DUCKDB_BIN`) and, on first use, downloads the 1.26 GB IMDb dump into a raw cache shared by every template, `~/.cache/kermit/imdb/`, which sits outside the `benchmarks/` cache. See [`docs/benchmarks/JOB.md`](../docs/benchmarks/JOB.md).

LSQB-specific fields (under `generator:` when `kind: lsqb`):

| Field                       | Type        | Default                                                     | Description |
|-----------------------------|-------------|-------------------------------------------------------------|-------------|
| `generator.scale`           | `example` \| `0.1` \| `0.3` \| `1` \| `3` \| `10` \| `30` \| `100` \| `300` | required      | The LDBC scale factor, written as a number or a string (`scale: 0.1` and `scale: "0.1"` hash alike). Each remote scale factor has a pinned archive URL and SHA-256; `example` is vendored. An unknown value is a parse error that lists the accepted ones. |
| `generator.queries`         | non-empty list of `q1`, `q2`, `q3`, `q4` | all four                                     | Subset of queries to emit, in that order; no duplicates. Only the relations they read are written. |

An `lsqb` benchmark downloads its archive on first use (4 MB at SF 0.1 to 13 GB at SF 300) and checks it against a pinned digest; the `--lsqb-mirror` flag of `bench gen lsqb` (or `KERMIT_LSQB_MIRROR`, which `bench run` reads too) fetches it from another base URL, with the digest still checked. See [`docs/benchmarks/LSQB.md`](../docs/benchmarks/LSQB.md) for the relations, the queries and the pins.

Structural invariants are checked at load time by `BenchmarkDefinition::validate`.

## Datalog query syntax

Queries follow the Datalog rule syntax accepted by `kermit-parser`:

```
Head(Var1, Var2, …) :- Body1(…), Body2(…), …, BodyN(…).
```

- Variables are upper-case identifiers (`X`, `Var1`).
- Atoms are identifiers starting with a lower-case letter (e.g. `alice`, `edge`); they map to the `Term::Atom` variant. Numeric/constant literals are not accepted by the parser (the WatDiv `c<id>` constants are an atom-name convention, not numeric tokens).
- `_` is a placeholder for an unused position.
- A query is terminated with a period.
- Body predicate names must match a `relations[].name` declared above.

## Minimal example (`triangle.yml`)

The smallest complete benchmark, and the one to copy when starting a new one. Its
relation is committed rather than fetched, so it runs offline on a cold cache:

```yaml
name: triangle
description: "Triangle query over a small committed edge relation (sanity workload)"
relations:
  # Committed in the repository rather than fetched: this is a worked example,
  # so it should be readable in-tree and runnable offline on a cold cache.
  # `path` is workspace-relative and its file stem must match `name`.
  - name: edge
    path: "benchmarks/data/triangle/edge.csv"
    sha256: "942b63a8faab8c2241f1df373bde53b8dc629e992be4a8eee5b1e9514d84862e"
queries:
  - name: triangle
    description: "Three-way cyclic join; four matches over the committed graph"
    query: "T(X, Y, Z) :- edge(X, Y), edge(Y, Z), edge(X, Z)."
    expected: 4
```

`benchmarks/data/triangle/edge.csv` is a directed graph on five vertices with eight
edges, chosen so the result can be checked by hand — the file's comments list the four
expected matches and two near-misses. Run it with:

```sh
kermit bench run triangle -i tree-trie -a leapfrog-triejoin
```

or, to see the answers rather than the timings:

```sh
kermit join -q <(echo 'T(X, Y, Z) :- edge(X, Y), edge(Y, Z), edge(X, Z).') \
  -r benchmarks/data/triangle/edge.csv -i tree-trie -a leapfrog-triejoin
```

## Multi-relation, multi-query example

See `oxford-uniform-s1.yml` for a benchmark with 8 relations and 3 queries (`binary-join`, `triangle`, `six-way`). Each query shares the same relation set, so downloading the data once amortises across all queries.

## Declarative generator example (WatDiv)

```yaml
name: watdiv-100-stress1
description: "WatDiv stress, scale 100"
generator:
  kind: watdiv
  scale: 100
  stress:
    max_query_size: 5
    query_count: 20
    constants_per_query: 2
    allow_join_vertex: false
```

`bench run watdiv-100-stress1` will materialise the data on first invocation. Subsequent runs short-circuit on the cached `meta.json` if the spec hash matches; if you edit the YAML's params, the next run errors with `SpecDrift` instead of silently regenerating — re-run with `--force` to opt into regeneration.

```yaml
name: lubm-1-q1q3q5
description: "LUBM(1, 0), three queries only"
generator:
  kind: lubm
  scale: 1
  queries: [q1, q3, q5]
```

```yaml
name: snap-amazon
description: "SNAP com-amazon (Yang & Leskovec, ICDM 2012) as one symmetric edge relation, with the triangle, path3, cycle4 and clique4 queries (walk semantics)."
generator:
  kind: snap
  graph: com-amazon
```

`snap-amazon` downloads the pinned `.gz` (4.5 MB, SHA-256 checked) on first use. A graph outside the named table takes `url` and `sha256` instead of `graph`; see `docs/benchmarks/SNAP.md`.

```yaml
name: h2o-sorted
description: "H2O db-benchmark join (J1) at N = 1e7: q1, q2 and q5 over per-query projections of x, rows sorted, #101's input-order axis (#95)."
generator:
  kind: h2o
  scale: 10000000
  order: sorted
```

`h2o-sorted` generates the six H2O relations at N = 1e7 with every relation's rows sorted on first use; `h2o` is the same with `order` omitted (shuffled). `seed` defaults to 108. See `docs/benchmarks/H2O.md`.

```yaml
name: rmat-uniform-s12-sorted
description: "R-MAT scale 12, uniform skew, rows sorted: SNAP's four graph queries over a synthetic graph."
generator:
  kind: rmat
  scale: 12
  a: 0.25
  b: 0.25
  c: 0.25
  order: sorted
```

This is an illustration, not a committed file: the sorted twin of the committed `rmat-uniform-s12.yml`. `rmat-uniform-s12-sorted` would generate 4,096 vertices and 65,536 edges (131,072 rows) at uniform skew with the rows sorted on first use. `edge_factor` defaults to 16 and `seed` to 1. See `docs/benchmarks/RMAT.md`.

```yaml
name: job-6
description: "Join Order Benchmark, template 6 (6a-6f)"
generator:
  kind: job
  template: 6
```

`job-6` generates every variant of JOB template 6 over IMDb, with each alias's filters applied during generation. There is no `scale`. See `docs/benchmarks/JOB.md`.

## Frozen snapshots and the `scripts/` preprocessors

Two families of committed YAMLs are **frozen snapshots**, not declarative specs. Each was produced by a one-shot Python preprocessor under `scripts/`, and the data it references was uploaded to ZivaHub afterwards — the YAMLs only carry the URLs:

| Committed YAMLs | Producer | Hosted data |
| --- | --- | --- |
| `watdiv-stress-{100,1000}-{warmup,test-1..5}.yml` | `scripts/watdiv-preprocess/` | `dict.parquet` + one `<predicate>.parquet` per relation |
| `oxford-{uniform,zipf}-s{1..6}.yml` | `scripts/convert_oxford.py` | one `<relation>.parquet` per Oxford DSI `.tbl` |

`scripts/` is retained **only** so these bundles can be regenerated. Nothing in the Rust workspace reproduces them: `kermit-rdf` supersedes the WatDiv preprocessor for *new* workloads (`generator: { kind: watdiv, ... }`), but it writes `file://` URLs into the local cache rather than the hosted snapshot, and the Oxford converter has no Rust counterpart at all. Do not delete the directory as part of a Python cleanup, and do not edit the snapshot YAMLs by hand — regenerate them via the matching script.

The WatDiv snapshots must be regenerated as a unit: the `c<dict-id>` atoms in their query bodies (below) are tied to the dictionary of one specific preprocessor run, so the YAMLs, `dict.parquet`, and all `<predicate>.parquet` files must be rebuilt and re-uploaded together; mixing files from different runs makes constant atoms point at the wrong rows. Expected cardinalities for these snapshots are not yet in the YAMLs (the preprocessor's `expected.json` values could be folded in later); the on-the-fly WatDiv generator attaches none, because the vendored binary emits no `.desc` sidecars.

Every WatDiv query body may contain `c<dict-id>` atom terms filtering a BGP position against a constant URI. At join time, `prepare` turns each such constant into a filter on the index built for that body atom (`kermit-algos/src/access.rs`; Veldhuizen 2014 §3.4 point 4), so only the matching rows are copied into the index, inside the timed `build`, and the join never sees the constant.

## Caching

Relation files are downloaded on first use and cached at:

- Linux: `~/.cache/kermit/benchmarks/<benchmark-name>/<relation-name>.parquet`
- macOS: `~/Library/Caches/kermit/benchmarks/<benchmark-name>/<relation-name>.parquet`
- Windows: `%LOCALAPPDATA%\kermit\benchmarks\<benchmark-name>\<relation-name>.parquet`

Exact layout comes from `dirs::cache_dir()` (see `kermit-bench/src/cache.rs`). Use `kermit bench clean <name>` to drop a single benchmark's cache, or `kermit bench clean --all` to purge every benchmark's cache. The JOB generator's raw IMDb cache (`<cache dir>/kermit/imdb/`) is shared by all its templates and sits beside `benchmarks/`, so neither command removes it.

Downloads write to a `*.parquet.part` file and atomically rename on completion, so an interrupted download cannot leave a partial file that later reads trust.

## Adding a new benchmark

A static benchmark:

1. Create `benchmarks/<name>.yml` with the schema above.
2. Run `cargo run -- bench list` to confirm discovery.
3. Run `cargo run -- bench fetch <name>` to pre-download the relations.
4. Run `cargo run -- bench run <name>` to execute the benchmark.

A new generator kind is a different job (a spec struct, a generator, a `BenchmarkKind` impl, tests and docs): follow the generated-benchmark recipe in `.claude/skills/add-benchmark/kind.md` (the `/add-benchmark` skill in Claude Code, whose `instance.md` covers a YAML for an existing kind). A YAML file for an existing kind needs only steps 1, 2 and 4: `bench run <name>` materialises its data on first use (`bench fetch` has no relations to download for it).

Because `load_all_benchmarks` sorts entries by filename, benchmarks surface in alphabetical order in CLI listings.
