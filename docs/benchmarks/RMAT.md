# R-MAT (recursive-matrix synthetic graphs)

R-MAT (Chakrabarti, Zhan and Faloutsos, SDM 2004) generates a graph with 2^`scale`
vertices by dropping each edge into a recursively subdivided adjacency matrix: at every one
of `scale` levels the edge falls into one of the four quadrants with probabilities
`a`, `b`, `c` and `d = 1 − a − b − c`. Unequal probabilities give the skewed, heavy-tailed
degrees of real graphs; equal ones give a uniform random graph. Kermit generates one
symmetric `edge(src, dst)` relation from the model, in the repo (`kermit-generate`,
`kermit-generate/src/rmat/`), and runs SNAP's four graph queries over it, `triangle`,
`path3`, `cycle4` and `clique4`, each with an exact `expected` count. Skew is a parameter and
so is size (`scale`, `edge_factor`), so one generator covers in-cache to DRAM sizes at
uniform to Graph500 skew. It supersedes Oxford DSI as the thesis's scale and skew workload:
Oxford's largest relation has 32,768 rows, so every query's indexes fit the benchmark node's
15 MiB L3 and it cannot test "the gap widens with scale" or "skew widens ColumnTrie's lead"
(`kermit-msc-thesis/artifacts/plan/thesis-points.md` § 4.2.8). Oxford stays, at one
replicate, until R-MAT's small sizes reproduce its findings. One binary relation means
two-level tries, so R-MAT says nothing about trie depth; that rests on JOB and LSQB.
Unlike [SNAP](SNAP.md) it downloads nothing, and unlike [H2O](H2O.md) three of its four queries (`triangle`, `cycle4`, `clique4`) are cyclic.
For a side-by-side comparison with the other benchmarks in the suite, see
[`README.md`](README.md#cross-benchmark-comparison).

## How to run

### On-the-fly generation

```bash
kermit bench gen rmat --scale N [--edge-factor F] [--a P] [--b P] [--c P] [--seed S] \
    [--order shuffled|sorted] [--queries triangle,clique4] --tag STR [--output-dir PATH]
```

Writes `~/.cache/kermit/benchmarks/rmat-<scale>-<tag>/` and prints
`[gen rmat] wrote <dir> (relations=…, queries=…)` on stderr. Run it with the unmodified
`kermit bench run`:

```bash
kermit bench gen rmat --scale 16 --tag dev
kermit bench run rmat-16-dev -i all -a all --verify
```

The bench name is collision-checked against committed YAMLs at runtime. Everything but
`scale` goes to `meta.json`, not to the name, so two generations that differ only in skew,
seed or order need different tags.

| Flag | Default | Notes |
|------|---------|-------|
| `--scale` | required | log₂ of the vertex count: n = 2^scale. 1 to 26 parses, and a value outside it is a usage error that exits 2 (clap's range check); scales 1 and 2 always fail the half-of-the-vertex-pairs check (below), so 3 is the smallest usable scale |
| `--edge-factor` | 16 | m = edge_factor × n distinct undirected edges, so 2m rows. At least 1 (clap's range check) |
| `--a` | 0.57 | Top-left quadrant probability. A probability in [0, 1] that is a whole number of millionths: `--a 0.1234567` is a usage error that exits 2 |
| `--b` | 0.19 | Top-right quadrant probability |
| `--c` | 0.19 | Bottom-left quadrant probability |
| `--seed` | 1 | Any `u32` |
| `--order` | `shuffled` | `shuffled` (a uniformly random order of all 2m rows) or `sorted` (`Tuples::sort`; see [Rows and order](#rows-and-order-the-order-axis)) |
| `--queries` | all four | Comma-delimited subset of `triangle`, `path3`, `cycle4`, `clique4`; no duplicates |
| `--tag` | required | Suffix on the bench name |
| `--output-dir` | `~/.cache/kermit/benchmarks` | Custom output dirs are NOT auto-discovered by `bench list/fetch/run` |

`d` has no flag: it is 1 − a − b − c. A spec that clap accepts can still be refused by
`RmatSpec::validate`, which exits 1 with a message naming the first failed check (see
[Validation](#validation)); `--a 0.5 --b 0.3 --c 0.3` is one, since d would be negative.
The defaults are Graph500's skew, and they equal the YAML defaults below
(`flags_default_to_the_yaml_defaults` pins that).

### Declarative YAML spec (commit-and-run)

`benchmarks/rmat-example.yml` is committed. `bench run rmat-example` generates and caches
the data on first invocation. Its `generator:` block:

```yaml
generator:
  kind: rmat
  scale: 10
  queries: [triangle, clique4]
```

Every other field takes its default, so it is scale 10 (1,024 vertices, 16,384 edges, 32,768
rows, as many as Oxford's largest relation) at Graph500 skew, rows shuffled. Every key:

```yaml
generator:
  kind: rmat
  scale: 16            # required, 3 to 26 (1 and 2 parse but never validate)
  edge_factor: 16      # default 16, at least 1
  a: 0.57              # default 0.57
  b: 0.19              # default 0.19
  c: 0.19              # default 0.19; d = 1 - a - b - c is derived
  seed: 1              # default 1
  order: shuffled      # default shuffled; or sorted
  queries: [triangle, path3, cycle4, clique4]   # omit for all four; non-empty, no duplicates
```

Required: `scale`. All other keys are optional, and an omitted one other than `queries` hashes the same as its
default written out (`a: 0.57` stays `0.57` through a YAML round trip, since a probability is
stored as an integer number of millionths). An omitted `queries` (all four) and a written-out
list of all four are different specs with different hashes. An unknown `order` or query
name is a parse error that lists the valid names.

Editing the YAML and re-running errors with `SpecDrift`; pass `--force` to opt into
regenerating. See `benchmarks/README.md` for the full schema. `bench run --all` includes
`rmat-example` (scale 10, so it is cheap).

### Validation

`RmatSpec::validate` runs in `BenchmarkDefinition::validate` for a YAML and in the kind's
preflight for `bench gen`, and reports the first failure only, in this order (n = 2^scale,
m = edge_factor × n, rows = 2m, pairs = n(n − 1) / 2):

| Check | Message |
|---|---|
| scale | `rmat generator scale {scale} is outside 1..=26` |
| edge factor | `rmat generator edge_factor must be at least 1` |
| each of a, b, c, d, in that order | `rmat generator {name} = {value}; a, b, c and d must each be at least 0.000001` (a negative d prints negative) |
| rows | `rmat generator has {rows} rows at scale {scale} and edge_factor {edge_factor}, more than one batch holds (4294967295)` |
| edges | `rmat generator wants {m} edges, more than half of the {pairs} vertex pairs at scale {scale}` |
| queries | `rmat generator queries list must be non-empty if provided (omit to run all four)`; `rmat generator query '{name}' is listed twice` |

The floor of 0.000001 (one part per million) on every quadrant keeps all four reachable,
so the draw can always make progress. The rows check is `RowId`'s 4-byte limit: at scale 26,
edge factor 31 is the largest that passes. The edges check keeps the graph sparse enough
that redrawing converges quickly.

## Pipeline

```
(scale, edge_factor, a, b, c, seed, order)   RmatPlan::from_spec: n = 2^scale, m = edge_factor × n
         │
         │ kermit-generate::rng   SplitMix64, one stream per (seed, step)
         ▼
  Edges stream ──► draw_edges: rounds of exactly the deficit; sort, dedup, merge
         │                      ──► m sorted keys  min << 32 | max
  Permute stream ─► permutation of 0..n
         ▼
  2m rows (perm[u], perm[v]) and (perm[v], perm[u]), in key order
         │
         │ order: shuffled — Fisher–Yates over all rows   (Shuffle stream)
         │ order: sorted   — Tuples::sort
         ▼
  RelationSink::write ──► edge.parquet
         │
         ▼
  graph::expected_counts (SNAP's oracle, on the written rows) ──► expected per query
         ▼
  benchmark.yml + meta.json
```

The draw is integer-only and single-threaded, and nothing is read from the clock, a hash
map's order or a download. The graph, its permutation and its row order come from three
separate random streams, so `order` changes the row order and nothing else.

## Output layout

```
~/.cache/kermit/benchmarks/rmat-16-dev/
  meta.json        kind = "rmat"; written last, so its presence marks a finished cache
  benchmark.yml    one relation (file:// URL + SHA-256) and the chosen queries, each with `expected`
  edge.parquet     edge(src, dst): 2m rows, every undirected edge in both directions
```

There is no `raw/` directory: nothing is downloaded. A declarative spec writes the same
layout into a directory named after the YAML (`rmat-example`). `meta.json` has the fields
every generated benchmark has (`kind`, `tag`, `generated_at_utc`, `spec_hash` for a
declarative run, and the relation's name, columns, rows and SHA-256) plus R-MAT's own
(`RmatExtras`):

| Field | Meaning |
|-------|---------|
| `scale`, `edge_factor` | The size parameters |
| `a`, `b`, `c`, `d` | The four quadrant probabilities, written as numbers (`0.57`) |
| `seed` | The seed every random stream was drawn from |
| `order` | `shuffled` or `sorted`, the row order |
| `draws` | Edges drawn from the `Edges` stream in all rounds, self-loops and repeats included |
| `self_loops` | Draws dropped for having `u = v` |
| `duplicates` | Draws dropped for repeating an edge already kept |
| `rounds` | Redraw rounds the loop needed |
| `vertices_with_edges` | Vertices of degree at least 1; the other n − this are isolated |
| `max_degree` | The largest degree, the skew's one-number summary |

## Inference / preprocessing

R-MAT has no input data: the graph is drawn from the plan (n, m, a, b, c), whose numbers
`RmatPlan` holds after `validate` has passed (`RmatPlan::from_spec` runs it first, so it is
total).

### One edge

For level `i` in `0..scale`, draw `r = bounded(1_000_000)` and pick the quadrant by integer
thresholds in parts per million: `r < a` is top-left; `r < a + b` top-right (set `v`'s bit);
`r < a + b + c` bottom-left (set `u`'s bit); otherwise bottom-right (both bits). Level `i`
sets bit `scale − 1 − i`, so the first level decides the most significant bit. No
floating-point number is involved, which is why a probability is stored as a whole number
of millionths (decision D5, below).

### Exactly m distinct edges

Graph500 draws m edges and keeps the distinct ones, so a more skewed graph has fewer edges.
Kermit draws until m distinct undirected edges are held (decision D2), so every skew at one
scale has exactly 2m rows. An edge is kept as the `u64` key `min(u, v) << 32 | max(u, v)`
over the raw ids (scale is at most 26, so each id fits in 32 bits). Round by round:

1. `deficit = m − kept.len()`; draw exactly `deficit` edges from the `Edges` stream, dropping
   self-loops (counted);
2. sort and dedup the new keys, then merge them into `kept`, dropping repeats (counted as
   duplicates);
3. repeat until `deficit == 0`.

A round draws only the deficit, so it never overshoots. **Why batching is unobservable.** Let
the *sequential loop* be the obvious one: draw one edge at a time, skip a self-loop or an
edge already kept, and stop when m are kept. Let T be the draw at which it stops. Claim: the
rounds keep exactly the sequential loop's set, having consumed exactly its T draws.

- After D draws in total, `kept` is the set of distinct non-loop edges among the first D
  draws. This holds after the first round, and each later round extends the stream by its
  own draws and adds exactly their new distinct edges.
- A round that starts with k edges kept draws m − k edges, so it can add at most m − k new
  ones, and `kept` reaches m only if every one of its draws is new, in which case the m-th
  distinct edge is the round's last draw.
- Hence a round that ends below m has not reached the sequential loop's stopping draw (so
  T > D and the next round continues the same stream in the same place), and the round that
  reaches m ends exactly at T. The loop ends only when a round's every draw is new, and the
  kept set is the first m distinct non-loop edges of the `Edges` stream, which the
  sequential loop also keeps.

A unit test pins this against a `HashSet` loop over the same stream on small plans under all
three skews. The final sort and dedup never iterate a hash map, which is the recipe's
reproducibility rule. A total budget of `100 × m` draws (`DRAW_BUDGET_PER_EDGE`) turns a
pathological spec (every draw lands on a few edges) into an error instead of a hang:
`the rmat draw made {draws} draws for {kept} of {m} distinct edges, over its budget of 100 × m;
lower edge_factor or the skew`. The unit test reaches it with a spec validation passes
(scale 10, edge factor 1, a = 0.999997, b = c = d = 0.000001).

### The permutation

`perm = (0..n)` shuffled with the `Permute` stream; vertex `v` becomes `perm[v]` (decision
D8). Deduplication is done before permuting, since a bijection preserves distinctness.
Isolated vertices stay in the id space (`0..2^scale`), so the id space never depends on the
draws, and `vertices_with_edges` in `meta.json` records how many vertices have an edge.

### Rows and order (the `order` axis)

Each kept key `(u, v)` pushes `(perm[u], perm[v])` then `(perm[v], perm[u])`, in key order,
so every undirected edge is in both directions and there are 2m rows and no self-loop.

- **`shuffled`** (the default): a Fisher–Yates shuffle of all 2m rows with the `Shuffle`
  stream, a uniformly random order.
- **`sorted`**: `Tuples::sort`, the sort both sorted tries build with.

`Shuffle` is used only under `shuffled`, so the two orders hold the same rows, and a sorted
relation equals its shuffled counterpart sorted; `expected` is identical. The order is a
field of the spec, so the two orders are two benchmarks with two caches. H2O's
`order: shuffled` means "the order drawn", which differs, so `RmatOrder` is R-MAT's own enum
(decision D7).

### Random numbers

`kermit-generate/src/rng.rs` (crate-private, shared with H2O) holds SplitMix64 (Steele, Lea
and Flood, 2014), Lemire's nearly divisionless bounded draw and a Fisher–Yates shuffle, in-repo
because `rand`'s algorithms are not value-stable across versions; see
[H2O's Random numbers](H2O.md#random-numbers) for the three. R-MAT's streams are
`stream(seed, step)`, whose state starts at SplitMix64's output function applied to
`seed << 32 | step`, with `Edges = 0`, `Permute = 1` and `Shuffle = 2`. The numbering is
fixed: renumbering a step is an output change.

### Decisions

| # | Decision | Chosen | Why |
|---|---|---|---|
| D1 | Per-level noise | **Classic R-MAT, no noise** | Matches Graph500, GAP, PaRMAT and NetworKit, so the NetworKit validation is like-for-like. A `noise` field (NSKG) can be added later without moving any spec hash, if it is serialised only when non-default. Per-edge noise (the SDM paper's) barely smooths the oscillations, so it is not offered |
| D2 | Edge count | **Exactly m = `edge_factor` × 2^`scale` distinct undirected edges**, redrawn until reached (NetworKit's unweighted convention) | Every skew at one scale has exactly 2m rows, so a skew comparison is at matched size. Graph500's convention (m draws, then drop) shrinks the relation as skew grows |
| D3 | Grid | **Measure first, choose afterwards** | The proposed scales 16, 20 and 24 all sit above L3 (see [Practical scale ceiling](#practical-scale-ceiling)). A ladder is measured, and the user picks the committed YAMLs from that table |
| D4 | Code sharing | **Shared `graph` and `rng` modules** in `kermit-generate` | SNAP's query layer and H2O's generic random numbers moved to shared modules; neither's output changed, which SNAP's tests and H2O's golden digests prove. Importing from the siblings directly would couple R-MAT to two other benchmarks' internals |
| D5 | Probability type | Parts per million, as an integer (`Probability(u32)`) | Spec types derive `Eq` and are hashed through their YAML, so an `f64` field cannot be used. The YAML still writes `a: 0.57`, and the draw loop compares integer draws with integer thresholds |
| D6 | Query enum | Reuse `kermit_bench::SnapQuery` | The four queries and their semantics are SNAP's exactly, and so is the YAML spelling |
| D7 | Row order | New `RmatOrder { Shuffled, Sorted }`, default `Shuffled` | `shuffled` is a uniformly random order of all 2m rows; `sorted` is `Tuples::sort` |
| D8 | Vertex ids | A random permutation of `0..2^scale`; isolated vertices kept in the id space | Id order carries no degree locality, as in Graph500. Compaction would make the id space depend on the draws |
| D9 | Name and seed | `rmat-<scale>-<tag>`; `seed: u32`, default 1 | As H2O names `h2o-<scale>-<tag>`; the skew and the rest go to `meta.json` |

## Workload reference

### The relation

| Relation | Columns | Rows | Holds |
|----------|---------|------|-------|
| `edge` | `src`, `dst` | 2 × `edge_factor` × 2^`scale` | An undirected graph with no self-loops and no repeated edge, every edge in both directions |

Vertex ids are integers in `0..2^scale`, used as `usize` directly: there is no dictionary.
Because the edges are distinct, set and bag semantics agree, so every structure returns the
same count, HashTrie's multiset count included.

### The queries

They are SNAP's, with SNAP's text (`graph::rule`) and the same `edge(A, D)` closing atom in
`cycle4`; see [SNAP's queries](SNAP.md#the-queries) for the table and the walk semantics.
No query forces its variables to be distinct, so they count **walks**, not simple paths or
simple cycles: `triangle` counts 6 × triangles, `path3` the 3-step walks (1ᵀA³1),
`cycle4` the closed 4-step walks (tr(A⁴)), and `clique4` 24 × 4-cliques. A representative
emitted query:

```
T(A, B, C) :- edge(A, B), edge(B, C), edge(A, C).
```

### Parameters

| Parameter | Effect | Set by |
|---|---|---|
| `scale` | n = 2^scale vertices; the size axis | `--scale` / `generator.scale` |
| `edge_factor` | m = edge_factor × n edges (average degree 2 × edge_factor) | `--edge-factor` / `generator.edge_factor` |
| `a`, `b`, `c` (and `d`) | Skew. Uniform is 0.25 / 0.25 / 0.25 (d 0.25), mild 0.45 / 0.22 / 0.22 (d 0.11), Graph500 0.57 / 0.19 / 0.19 (d 0.05). More skew gives a heavier tail and a larger maximum degree at the same row count | `--a` `--b` `--c` / `generator.a` … |
| `seed` | Which graph of those parameters | `--seed` / `generator.seed` |
| `order` | Row order only | `--order` / `generator.order` |

Uniform skew's degrees average 2m / n, and Graph500 skew's maximum degree exceeds uniform's
at the same scale; the generator's unit tests check both.

### How `expected` is computed

Every query's `expected` is `graph::expected_counts` on the written rows: SNAP's count
oracle (see [SNAP's How `expected` is computed](SNAP.md#how-expected-is-computed)), which
reads only the rows, shares no code with the joins, and uses checked `u64` arithmetic (an
overflow is an error, never a wrong `expected`). The generator's tests pin it a second way:
for the reference plan (scale 8, edge factor 4, seed 1), a dense 256 × 256 adjacency matrix
gives 1ᵀA³1, tr(A³) and tr(A⁴) by matrix products and the 4-cliques by a nested ascending
loop over adjacent vertices, in code that shares nothing with the oracle.

`bench run rmat-example -i all -a all --verify` then runs each query once and aborts on a
mismatch.

## Determinism

The output is a pure function of `(scale, edge_factor, a, b, c, seed, order)`: the same spec
always gives the same rows in the same order and the same counts. The Parquet bytes are
identical when regenerating with the same build; they can differ across builds, since the
file's footer records the Parquet writer's version. `meta.json` records every parameter, the
draw record and the relation's SHA-256, and `benchmark.yml` carries the same digest, so a bare
`bench fetch`, or `bench fetch rmat-<scale>-<tag>` with the cache's own name, verifies a
generated cache.

`kermit-generate/tests/rmat.rs` pins the data itself: SHA-256 digests over the edge data
(not its file bytes) for the reference plan (scale 8, edge factor 4, seed 1), under the
three skews and both orders. If the digests must change, the output of an existing spec has
changed: bump `META_SCHEMA_VERSION` and add an `rmat` floor to `OUTDATED_BEFORE`, so that
old caches show as `stale` and `bench run` refuses them, rather than passing as hits.

## Practical scale ceiling

Flat bytes are about 512 B × 2^scale at edge factor 16 (2 × 16 × 2^scale rows of two 8-byte
values), so the benchmark node's 15 MiB L3 falls near scale 15:

| scale | rows (2m) | flat bytes |
|---|---|---|
| 10 | 32,768 | 512 KiB (Oxford's largest) |
| 13 | 262,144 | 4 MiB |
| 15 | 1,048,576 | 16 MiB |
| 16 | 2,097,152 | 32 MiB |
| 20 | 33,554,432 | 512 MiB |
| 24 | 536,870,912 | 8 GiB |

The proposed grid points 16, 20 and 24 therefore all sit above L3; see
[Measurement ladder and NetworKit validation](#measurement-ladder-and-networkit-validation)
for how the committed grid is chosen.

| Quantity | Cost | Notes |
|----------|------|-------|
| Draw time | m × scale bounded draws | 6.4 billion at scale 24, single-threaded (a parallel generator would have to stay byte-identical, so there is none), plus the redraws |
| Generation memory | about 14–15 GiB peak at scale 24 (m = 268M) | The peak is the oracle phase: the rows 8 GiB, the CSR about 6 GiB and the oriented graph; `generate` has dropped the sorted keys (2 GiB) and the permutation (128 MiB) by then, so they are never alive with it. An estimate from the sizes, to be replaced by the measured peak RSS |
| Row count | at most 4,294,967,295 | A relation's rows are addressed by a 4-byte `RowId`; `validate` refuses a spec above it |
| Result sizes | grow with skew and scale | The joins stream every answer to a counter, but timing them still enumerates every row; `path3` and `cycle4` can be far larger than `triangle` and `clique4` |

- **Never write a result to disk.** `kermit join` writes every row as CSV; `bench run` only
  counts.
- **Use `queries`** to keep `triangle` and `clique4` where `path3` and `cycle4` have
  intractable answer counts.
- **`bench run --all` includes `rmat-example`**, which is scale 10 and runs in moments.

## Vendored generator

Nothing is vendored: the data is generated from a seed, and kermit's code is its own
implementation of the published model, not a copy of any of the tools below.

| Field | Value |
|---|---|
| Upstream | The R-MAT model, Chakrabarti, Zhan and Faloutsos, SDM 2004. Reference implementations: Graph500, GAP, PaRMAT, NetworKit's `RmatGenerator` |
| Version pin | none: no upstream code is copied or run; NetworKit is used once, for [validation](#measurement-ladder-and-networkit-validation), in a scratch environment |
| Build toolchain | none (no external tool runs) |
| Vendor path | none |
| Committed vs fetched | nothing committed or fetched; the data is generated on first use and cached |

Why in-repo: PaRMAT seeds from `std::random_device` and cannot be reproduced; Graph500 and
GAP fix the skew at 0.57 / 0.19 / 0.19; NetworKit and SNAP's `GenRMat` need C++ or Python
dependencies; no Rust crate exists. To regenerate, run `bench run --force <name>`, or delete
the cache directory.

## Tests

| Test | What it validates | Gate |
|------|-------------------|------|
| `kermit-generate/src/rmat/draw.rs` (unit tests) | The quadrant rule at its thresholds (`r = a − 1`, `r = a`) and its bit order, and `a = 1 − 3 ppm` drawing mostly top-left; the batched redraw equals the sequential `HashSet` loop on small plans under every skew, with exactly m edges and no self-loop or repeat; the permutation is a bijection; the same spec gives the same rows, and the seed and every stream reach the output; the draw budget fails with its message on a contrived spec; uniform skew's degrees average 2m / n and Graph500's maximum degree exceeds uniform's | always |
| `kermit-generate/src/rmat/plan.rs` (unit tests: `the_reference_plan_has_the_spec_numbers`, `d_is_what_a_b_and_c_leave`, `from_spec_refuses_what_validate_refuses`) | The reference plan carries the spec's numbers (n, m, the four probabilities); `d` is what `a`, `b` and `c` leave; `RmatPlan::from_spec` runs `validate` first and refuses with its messages | always |
| `kermit-generate/src/rmat/mod.rs` (unit tests: `symmetric_rows_emit_each_key_forwards_then_backwards_through_the_permutation`, `degree_record_counts_vertices_with_edges_and_the_largest_degree`) | Each key becomes its two directed rows, forwards then backwards, through the permutation; the degree record counts the vertices with edges and the largest degree | always |
| `kermit-generate/tests/rmat.rs` (`run_leaves_the_edge_relation_and_meta`) | `run` leaves `edge.parquet`, `benchmark.yml` (a `file://` URL and the SHA-256) and `meta.json` with the extras | always |
| `kermit-generate/tests/rmat.rs` (`the_same_spec_reproduces_and_another_seed_differs`) | The same spec generates the same edges, file hashes and extras twice under both orders, and another seed generates other edges | always |
| `kermit-generate/tests/rmat.rs` (`skew_changes_the_graph_but_not_its_size`) | Each skew gives a different graph of exactly 2m rows, and Graph500's largest degree exceeds uniform's | always |
| `kermit-generate/tests/rmat.rs` (`a_query_subset_keeps_its_order_and_its_counts`) | A `queries` subset keeps the order asked for and each query's count, and leaves the graph unchanged | always |
| `kermit-generate/tests/rmat.rs` (`print_golden_digests`) | An `#[ignore]`d helper that prints the golden digests, run by hand when the output changes on purpose | by hand |
| `kermit-generate/tests/rmat.rs` (`the_reference_plan_matches_its_golden_digests`) | SHA-256 digests of the edge data for scale 8, edge factor 4, seed 1, under the uniform, mild and Graph500 skews and both orders; its doc states the bump-and-floor rule | always |
| `kermit-generate/tests/rmat.rs` (`the_reference_plan_counts_match_a_dense_matrix_count`) | The four counts equal a dense-matrix count that shares no code with the oracle | always |
| `kermit-generate/tests/rmat.rs` (`sorted_rows_are_the_shuffled_rows_sorted`) | `sorted` and `shuffled` hold the same rows: the sorted relation equals the shuffled one sorted, with the same counts | always |
| `kermit-bench/src/definition.rs` (the `Probability` and `RmatSpec` unit tests) | A probability parses, prints and round-trips through YAML (`0.57` stays `0.57`) and each malformed case is rejected with its message; a spec with only `scale` deserialises to the defaults and hashes as the same spec with every default written; each `validate` message fires on its case, in order; changing any field changes `spec_hash` | always |
| `kermit-bench/src/definition.rs` (`clap_tests`: `rmat_flags_default_to_the_serde_defaults`, `rmat_scale_and_edge_factor_outside_their_ranges_are_usage_errors`, `rmat_probability_flags_read_a_probability`) | The `bench gen rmat` flags parse to the YAML's defaults and to every field; `--scale` outside 1 to 26 and `--edge-factor` 0 are usage errors; a probability flag reads a whole number of millionths | always |
| `kermit-bench/tests/spec_hashes.rs` | `rmat-example.yml` and the omitted-defaults form hash as pinned | always |
| `kermit/src/kinds/rmat.rs` (unit tests) | The benchmark name is `rmat-<scale>-<tag>`; the preflight refuses an invalid spec with its message | always |
| `kermit/src/kinds/mod.rs` (`kinds_agree_across_yaml_cli_and_dispatch`, `tool_flags_name_their_environment_variables`) | The kind's name agrees across the YAML, the CLI and the dispatch, and it has no tool flag | always |
| `kermit/src/materialize.rs` (`materialize::tests::rmat_cache_misses_hits_drifts_and_regenerates`, `kind_name_of_an_rmat_spec_is_rmat`) | `kind: rmat` through `materialize`: a miss generates the relation and the selected queries with counts, a hit reuses the cache, another seed is `SpecDrift`, `--force` regenerates; the kind's name is `rmat` | always |
| `kermit/src/bench/gen.rs` (`bench::gen::tests::rmat_flags_default_and_enforce_the_range`) | `bench gen rmat`'s flags default to the YAML's values and enforce their ranges | always |
| `kermit/tests/rmat_generate.rs` (`the_committed_example_declares_rmat_at_scale_10`, `the_edge_relation_is_symmetric_loop_free_and_exactly_2m_rows`, `the_emitted_counts_are_in_query_order_and_have_their_walk_factors`, `skew_and_order_reach_the_data_at_matched_size`) | The committed example declares scale 10; the relation is symmetric, loop-free and exactly 2m rows in the order asked for, with `meta.json`'s draw record matching a fresh reading; the counts are in query order with their walk factors; skew and order reach the data at matched size | always |
| `kermit/tests/rmat_generate.rs` (`every_cell_answers_the_generated_counts`) | Scale-8, edge-factor-4 fixtures (the three skews shuffled, and Graph500 sorted) join to their `expected` counts on every cell under every optimiser | always |
| `kermit/tests/cli_rmat_gen.rs` (`bench_gen_rmat_writes_a_cache`) | `bench gen rmat` writes the cache layout and prints the summary line | always |
| `kermit/tests/cli_rmat_gen.rs` (`flags_default_to_the_yaml_defaults`) | The flags' defaults equal the YAML defaults, read from `meta.json`'s extras | always |
| `kermit/tests/cli_rmat_gen.rs` (`an_invalid_spec_exits_1_before_writing`) | `--a 0.5 --b 0.3 --c 0.3` exits 1 with `validate`'s message | always |
| `kermit/tests/cli_rmat_gen.rs` (`a_malformed_probability_is_a_usage_error`) | `--a 0.1234567` exits 2 | always |
| `kermit/tests/cli_rmat_gen.rs` (`an_out_of_range_scale_or_edge_factor_is_a_usage_error`) | `--scale 27`, `--scale 0`, a missing `--scale` and `--edge-factor 0` exit 2 and write nothing | always |
| SNAP's tests and H2O's golden digests, unchanged | The move of the oracle and `SplitMix64` into shared modules changed no output | always |
| `bench gen rmat --scale 10 --tag t`, then `bench run rmat-example --verify` | Every cell verifies through the path `bench run` takes, which the integration test does not | manual; a scratch `XDG_CACHE_HOME` |

No test needs an external tool, so none skips.

## References

- D. Chakrabarti, Y. Zhan, C. Faloutsos. *R-MAT: A recursive model for graph mining.* SIAM
  International Conference on Data Mining (SDM), 2004.
- C. Seshadhri, A. Pinar, T. G. Kolda. The analysis of stochastic Kronecker graphs and their
  noisy variant (NSKG), which shows per-edge noise barely smooths R-MAT's degree
  oscillations (decision D1).
- Graph500 benchmark specification: <https://graph500.org/>
- S. Beamer, K. Asanović, D. Patterson. *The GAP benchmark suite.* arXiv:1508.03619, 2015.
- PaRMAT: <https://github.com/farkhor/PaRMAT>
- NetworKit's `RmatGenerator`: <https://networkit.github.io/>
- G. L. Steele Jr., D. Lea, C. H. Flood. *Fast splittable pseudorandom number generators.*
  OOPSLA 2014. D. Lemire. *Fast random integer generation in an interval.* ACM TOMACS 29(1),
  2019. R. Durstenfeld. *Algorithm 235: Random permutation.* CACM 7(7), 1964.
- Design: `docs/specs/2026-11-11-rmat-benchmark-design.md`
- The generator: `kermit-generate/src/rmat/mod.rs`, `kermit-generate/src/rmat/plan.rs` and
  `kermit-generate/src/rmat/draw.rs`; the shared modules `kermit-generate/src/rng.rs` and
  `kermit-generate/src/graph/`
- Sibling benchmark references: [`SNAP.md`](SNAP.md), [`H2O.md`](H2O.md),
  [`LUBM.md`](LUBM.md), [`WATDIV.md`](WATDIV.md), [`JOB.md`](JOB.md)

## Future work

- **The committed grid.** Only `rmat-example` is committed. After the measurement ladder
  the user picks the grid YAMLs, named `rmat-<skew>-s<scale>.yml` (for example
  `rmat-uniform-s16.yml`, `rmat-mild-s16.yml`, `rmat-graph500-s16.yml`), with `-sorted`
  twins only if asked for.
- **Noise (D1).** A noise field could be added without moving any spec hash, if it is
  serialised only when non-default.
- **A parallel generator.** Its output would have to stay byte-identical to the serial one.
- **Directed or weighted graphs and other query shapes.** Out of scope: one symmetric
  relation and SNAP's four queries only.
- **Retiring Oxford.** A later decision, once R-MAT's small sizes reproduce its findings.

### Measurement ladder and NetworKit validation

Neither has been run yet. Both are one-off runs, recorded in this section once they exist.

**The ladder.** Scales 10, 12, 14, 16, 18 and 20 (and 22 and 24 where memory allows), under
the three skews (uniform 0.25 / 0.25 / 0.25, mild 0.45 / 0.22 / 0.22, Graph500
0.57 / 0.19 / 0.19), at edge factor 16, with all four queries. Per point it records
generation time, disk, rows, peak RSS (`/usr/bin/time -v`), the draw record and each query's
answer count. Every run goes through `loom job submit`, under a scratch `XDG_CACHE_HOME`,
never `~/.cache/kermit`. The user then picks the committed grid: which scales, which queries
(`triangle` and `clique4` first; `path3` and `cycle4` only where their answer counts are
tractable), and whether sorted twins are wanted.

**The validation.** Once, at scale 16 under each of the three skews, NetworKit's
`RmatGenerator` (unweighted, `discardSelfLoops=True`, the same scale, edge factor and
a, b, c, d) runs in a scratch `uv` environment outside the worktree, and is compared with
kermit's output for the same parameters. NetworKit's unweighted generator also draws until m
distinct edges (D2) and does not permute, which leaves the degree distribution unchanged.
Compared: edge count, maximum degree, isolated vertices, degree quantiles (50, 90, 99 and
99.9 %) and the two-sample Kolmogorov–Smirnov statistic of the degree distributions. The
NetworKit version and the script are recorded here with the result.
