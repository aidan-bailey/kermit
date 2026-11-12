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
regenerating. See `benchmarks/README.md` for the full schema.

Nine more YAMLs make up the thesis grid, `rmat-<skew>-s<scale>.yml`, each with the
queries its measured costs allow; see [The committed grid](#the-committed-grid).
`bench run --all` includes all ten: `rmat-example` runs in moments, while the scale-20 points
take a minute or more to generate and minutes per run on some cells.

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

### Validation against NetworKit

Run once on 2026-11-12, at scale 16 and edge factor 16 under the three skews, against
NetworKit 11.3's `RmatGenerator(scale, edgeFactor, a, b, c, d)` in a scratch `uv`
environment, single-threaded and seeded with `setSeed(seed, False)`. NetworKit 11.3 has no
`discardSelfLoops` argument: its unweighted generator already discards self-loops and draws
until m distinct undirected edges, kermit's convention (D2). It does not permute vertices,
which leaves the degree distribution unchanged. kermit's degrees are the row counts of the
`edge` relation's first column over all 2^16 vertices, isolated ones included.

First, kermit's ladder caches (seed 1) against NetworKit seeds 1 to 3: the edge count is
exactly 1,048,576 on both sides, and the degree quantiles agree to within 3 at every
percentile (50, 90, 99 and 99.9 %) under every skew. Then 20 seeds of each generator:

| skew | isolated vertices, kermit / NetworKit (mean ± sd) | p | max degree, kermit / NetworKit | p | KS to NetworKit's pooled degrees, kermit / NetworKit (leave-one-out) | p |
|---|---|---|---|---|---|---|
| uniform | 0 / 0 | – | 59.1 ± 1.9 / 59.3 ± 1.8 | 0.65 | 0.0019 / 0.0023 | 0.03 |
| mild | 2,904 ± 46 / 2,885 ± 33 | 0.22 | 3,076 ± 58 / 3,066 ± 44 | 0.65 | 0.0019 / 0.0017 | 0.12 |
| Graph500 | 17,463 ± 42 / 17,452 ± 64 | 0.80 | 10,635 ± 48 / 10,622 ± 56 | 0.39 | 0.0017 / 0.0016 | 0.90 |

p is a two-sided Mann–Whitney U test over the 20 seeds. No difference is significant after
a Bonferroni correction for the eight tests (p < 0.006): the two generators draw the same
degree distribution. The one p below 0.05 (uniform's KS) has kermit *closer* to NetworKit's
pool than NetworKit's own seeds are.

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

Of the committed grid, scale 12 fits in L3, 14 sits near it, and 16 and 20 are well above
it; see [The measurement ladder](#the-measurement-ladder) for the measured costs and
[The committed grid](#the-committed-grid) for what was chosen from them.

| Quantity | Cost | Notes |
|----------|------|-------|
| Draw time | m × scale bounded draws | 6.4 billion at scale 24, single-threaded (a parallel generator would have to stay byte-identical, so there is none), plus the redraws |
| Generation time | 1.1 s (uniform) to 9.7 s (Graph500) at scale 16; 102 s to 81 min at scale 22 | At one scale every skew draws about the same number of edges; the spread is the `expected` counts, whose cost grows with skew, about 9× per two scales under Graph500, so Graph500 at scale 24 would take about 13 hours |
| Generation memory | 3.67 GiB peak at scale 22 under every skew, so about 14.7 GiB at scale 24 (m = 268M) | Measured (the ladder below); the scale-24 figure scales it by 4 and agrees with the estimate from the sizes. The peak is the oracle phase: the rows, the CSR and the oriented graph; `generate` has dropped the sorted keys and the permutation by then |
| Row count | at most 4,294,967,295 | A relation's rows are addressed by a 4-byte `RowId`; `validate` refuses a spec above it |
| Result sizes | grow with skew and scale | The joins stream every answer to a counter, but timing them still enumerates every row; `path3` and `cycle4` can be far larger than `triangle` and `clique4` |

- **Never write a result to disk.** `kermit join` writes every row as CSV; `bench run` only
  counts.
- **Use `queries`** to keep `triangle` and `clique4` where `path3` and `cycle4` have
  intractable answer counts.
- **`bench run --all` includes the whole grid**, whose scale-20 points generate for a
  minute or more and then run for minutes on the slower cells.

### The measurement ladder

Measured on 2026-11-12 at 779e4833 on the development host (16 cores, 30 GiB, shared), one
`loom job` per scale. Edge factor 16 and seed 1 throughout; the three skews are uniform
(0.25 / 0.25 / 0.25), mild (0.45 / 0.22 / 0.22) and Graph500 (0.57 / 0.19 / 0.19). Each point
ran `bench gen rmat` under a scratch cache, then `bench probe` per query and cell with a
300-second limit. A cell that timed out was skipped at the larger scales of that skew and
query (`·`). Every probe that finished verified its count against `expected`. Scale 24 was
not run: its generation alone needs about 15 GiB.

| scale | skew | generation | peak RSS | disk | redraw rounds | duplicates | vertices with edges | max degree | triangle | path3 | cycle4 | clique4 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 10 | uniform | 0.5 s | 75 MiB | 0.1 MB | 4 | 283 | 1,024 | 52 | 3.22e+04 | 3.57e+07 | 3.18e+06 | 792 |
| 10 | mild | 0.5 s | 79 MiB | 0.1 MB | 6 | 2,072 | 1,012 | 385 | 3.77e+05 | 1.85e+08 | 3.19e+07 | 3.27e+06 |
| 10 | graph500 | 0.5 s | 79 MiB | 0.1 MB | 18 | 12,756 | 941 | 591 | 1.11e+06 | 4.17e+08 | 1.27e+08 | 3.8e+07 |
| 12 | uniform | 0.5 s | 74 MiB | 0.5 MB | 3 | 270 | 4,096 | 53 | 3.26e+04 | 1.43e+08 | 9.57e+06 | 72 |
| 12 | mild | 0.6 s | 79 MiB | 0.5 MB | 5 | 3,260 | 4,030 | 837 | 9.88e+05 | 1.39e+09 | 1.25e+08 | 5.65e+06 |
| 12 | graph500 | 0.7 s | 76 MiB | 0.5 MB | 16 | 28,818 | 3,539 | 1,576 | 5.37e+06 | 4.99e+09 | 1.04e+09 | 2.45e+08 |
| 14 | uniform | 0.6 s | 79 MiB | 2.1 MB | 3 | 247 | 16,384 | 59 | 3.33e+04 | 5.71e+08 | 3.51e+07 | 0 |
| 14 | mild | 0.8 s | 80 MiB | 2.1 MB | 4 | 5,157 | 15,882 | 1,660 | 2.32e+06 | 9.72e+09 | 4.51e+08 | 7.92e+06 |
| 14 | graph500 | 1.6 s | 75 MiB | 2.0 MB | 11 | 69,469 | 13,093 | 4,161 | 2.59e+07 | 5.92e+10 | 8.42e+09 | 1.59e+09 |
| 16 | uniform | 1.1 s | 115 MiB | 10.5 MB | 2 | 273 | 65,536 | 62 | 3.37e+04 | 2.29e+09 | 1.37e+08 | 0 |
| 16 | mild | 2.6 s | 119 MiB | 10.2 MB | 4 | 8,179 | 62,542 | 3,139 | 5.1e+06 | 6.48e+10 | 1.62e+09 | 9.6e+06 |
| 16 | graph500 | 9.7 s | 129 MiB | 9.5 MB | 10 | 175,825 | 48,101 | 10,643 | 1.27e+08 | 7.03e+11 | 6.93e+10 | 1.08e+10 |
| 18 | uniform | 4.5 s | 260 MiB | 133.8 MB | 2 | 257 | 262,144 | 64 | 3.22e+04 | 9.14e+09 | 5.46e+08 | 0 |
| 18 | mild | 12.8 s | 256 MiB | 105.4 MB | 4 | 12,799 | 246,450 | 5,874 | 1.07e+07 | 4.19e+11 | 6.15e+09 | 1.03e+07 |
| 18 | graph500 | 1.2 min | 286 MiB | 47.7 MB | 9 | 455,808 | 177,370 | 27,038 | 6.11e+08 | 8.26e+12 | 5.63e+11 | 7.35e+10 |
| 20 | uniform | 19.8 s | 946 MiB | 551.1 MB | 2 | 253 | 1,048,576 | 64 | 3.22e+04 | 3.65e+10 | 2.18e+09 | 0 |
| 20 | mild | 1.1 min | 944 MiB | 529.8 MB | 3 | 20,284 | 968,911 | 10,623 | 2.21e+07 | 2.68e+12 | 2.52e+10 | 1.02e+07 |
| 20 | graph500 | 8.7 min | 972 MiB | 427.2 MB | 8 | 1,201,374 | 655,906 | 67,567 | 2.94e+09 | 9.64e+13 | 4.55e+12 | 5.05e+11 |
| 22 | uniform | 1.7 min | 3.58 GiB | 2.21 GB | 2 | 250 | 4,194,304 | 65 | 3.3e+04 | 1.46e+11 | 8.72e+09 | 0 |
| 22 | mild | 7.7 min | 3.59 GiB | 2.19 GB | 3 | 32,011 | 3,801,120 | 19,297 | 4.41e+07 | 1.69e+13 | 1.11e+11 | 9.46e+06 |
| 22 | graph500 | 81.3 min | 3.58 GiB | 2.04 GB | 7 | 3,185,310 | 2,421,676 | 168,612 | 1.4e+10 | 1.11e+15 | 3.63e+13 | 3.45e+12 |

`triangle`, build + iteration in seconds (TreeTrie / ColumnTrie / HashTrie / HashIndex):

| scale | uniform | mild | graph500 |
|---|---|---|---|
| 10 | 0.02 / 0.01 / 0.03 / 0.04 | 0.03 / 0.02 / 0.05 / 0.09 | 0.05 / 0.04 / 0.07 / 0.15 |
| 12 | 0.07 / 0.05 / 0.10 / 0.17 | 0.15 / 0.10 / 0.24 / 0.81 | 0.30 / 0.21 / 0.40 / 1.62 |
| 14 | 0.33 / 0.21 / 0.45 / 1.76 | 0.69 / 0.44 / 1.11 / 5.68 | 1.73 / 1.19 / 3.86 / 39.86 |
| 16 | 1.48 / 0.91 / 2.02 / 10.52 | 3.49 / 2.08 / 5.66 / 62.38 | 11.23 / 6.93 / 26.20 / 297.38 |
| 18 | 8.80 / 4.82 / 8.90 / 55.73 | 22.72 / 11.43 / 26.74 / > 300 | 92.65 / 55.51 / 153.20 / > 300 |
| 20 | 53.19 / 29.44 / 38.84 / 235.70 | 109.38 / 62.89 / 119.93 / · | > 300 / 289.28 / > 300 / · |
| 22 | 253.53 / 140.40 / 152.17 / > 300 | > 300 / > 300 / > 300 / · | · / > 300 / · / · |

`path3`, build + iteration in seconds (TreeTrie / ColumnTrie / HashTrie / HashIndex):

| scale | uniform | mild | graph500 |
|---|---|---|---|
| 10 | 0.47 / 0.38 / 0.88 / 0.23 | 2.29 / 1.86 / 4.52 / 1.13 | 5.09 / 4.41 / 10.14 / 2.57 |
| 12 | 1.89 / 1.65 / 3.93 / 1.37 | 18.12 / 14.25 / 36.11 / 12.00 | 70.26 / 54.59 / 126.00 / 64.01 |
| 14 | 7.79 / 6.37 / 15.75 / 8.18 | 124.29 / 98.69 / 249.23 / 159.10 | > 300 / > 300 / > 300 / > 300 |
| 16 | 31.77 / 25.24 / 63.01 / 97.43 | > 300 / > 300 / > 300 / > 300 | · / · / · / · |
| 18 | 139.53 / 107.31 / > 300 / > 300 | · / · / · / · | · / · / · / · |
| 20 | > 300 / > 300 / · / · | · / · / · / · | · / · / · / · |

`cycle4`, build + iteration in seconds (TreeTrie / ColumnTrie / HashTrie / HashIndex):

| scale | uniform | mild | graph500 |
|---|---|---|---|
| 10 | 0.52 / 0.35 / 0.72 / 1.20 | 2.19 / 1.44 / 3.09 / 6.03 | 5.31 / 3.62 / 7.86 / 14.60 |
| 12 | 2.26 / 1.55 / 3.46 / 6.58 | 13.94 / 9.90 / 26.86 / 75.96 | 63.92 / 39.82 / 101.97 / 288.47 |
| 14 | 10.02 / 6.25 / 14.88 / 48.65 | 88.53 / 60.66 / 148.37 / > 300 | > 300 / > 300 / > 300 / > 300 |
| 16 | 47.88 / 31.18 / 72.85 / > 300 | > 300 / > 300 / > 300 / · | · / · / · / · |
| 18 | > 300 / 203.77 / > 300 / · | · / · / · / · | · / · / · / · |
| 20 | · / > 300 / · / · | · / · / · / · | · / · / · / · |

`clique4`, build + iteration in seconds (TreeTrie / ColumnTrie / HashTrie / HashIndex):

| scale | uniform | mild | graph500 |
|---|---|---|---|
| 10 | 0.04 / 0.03 / 0.04 / 0.07 | 0.63 / 0.43 / 0.61 / 1.62 | 2.81 / 2.06 / 3.66 / 8.32 |
| 12 | 0.18 / 0.15 / 0.13 / 0.22 | 3.01 / 1.88 / 2.46 / 9.11 | 26.39 / 17.39 / 43.14 / 115.83 |
| 14 | 0.66 / 0.44 / 0.47 / 1.58 | 8.30 / 5.68 / 6.77 / 32.25 | 187.69 / 130.89 / > 300 / > 300 |
| 16 | 4.02 / 2.34 / 2.13 / 13.99 | 32.06 / 19.49 / 20.21 / 173.16 | > 300 / > 300 / · / · |
| 18 | 44.40 / 14.68 / 9.03 / 60.08 | 148.38 / 85.37 / 98.05 / > 300 | · / · / · / · |
| 20 | 257.42 / 82.62 / 38.02 / 228.04 | > 300 / > 300 / 279.32 / · | · / · / · / · |
| 22 | > 300 / > 300 / 156.84 / > 300 | · / · / > 300 / · | · / · / · / · |

What it shows:

- **Uniform skew has no 4-cliques from scale 14 on**, and its triangle count stays near
  33,000 at every scale: its `clique4` is useful at scale 12 at most.
- **Answer counts grow with skew by orders of magnitude at one size**: scale 16 has 3.4×10⁴
  triangles under uniform skew and 1.3×10⁸ under Graph500. `path3` and `cycle4` explode
  first: every cell stays within 300 s up to scale 12 under Graph500, 14 under mild skew and
  16 under uniform skew (cycle4's HashIndex excepted).
- **The binary hash join (HashIndex) times out first on every query**, as expected of a binary
  plan on cyclic queries; ColumnTrie is the fastest LFTJ cell everywhere (about 0.6×
  TreeTrie), and HashTrie overtakes it on `clique4` under uniform skew from scale 16.
- **Probe memory** peaked at 2.8 GiB at scale 20 and 11 GiB at scale 22.
- **The ladder overstates HashTrie's times.** It ran beside other jobs on a shared host, and
  HashTrie suffers most from that: on an exclusive host `clique4` of `rmat-graph500-s12` takes
  25 s on HashTrie against 43 s in the ladder, and 15.7 s on ColumnTrie against 17.4 s. Exclusive
  runs put HashTrie at 1.6–2.4× ColumnTrie's iteration time on R-MAT, not 2–3.8×.
- **HashTrie's gap is not its hasher.** On those exclusive runs (graph500-s12 `clique4`,
  graph500-s14 `triangle`, uniform-s16 `triangle`), FxHash in place of the default SipHash
  changes iteration time by at most 6%, and singleton pruning makes it slightly slower. What
  remains is layout: a table per vertex and a random address per lookup, against ColumnTrie's
  contiguous sorted runs walked forward by galloping seeks. That is an inference (no hardware
  counters were read), supported by HashTrie's larger loss to host sharing.

### The committed grid

Picked by the user from the ladder (2026-11-12): scales four times apart, from in-L3 to
DRAM, under all three skews; Graph500 stops at 16 and takes 14 in place of 20, since its
`triangle` costs about 290 s per run at 20 on the fastest cell. A query is kept where every
worst-case-optimal cell (TreeTrie, ColumnTrie, HashTrie) finished it within the ladder's
300 s limit, with one exception: `clique4` of `rmat-graph500-s14`, which HashTrie finishes in
209 s on an exclusive host (it timed out in the shared-host ladder; see below), kept so that
Graph500's `clique4` has two grid scales. Its single runs (131 s ColumnTrie, 188 s TreeTrie,
209 s HashTrie) are the grid's slowest; the next take about two minutes (HashTrie: 126 s on
`path3` of `rmat-graph500-s12`, 120 s on `triangle` of `rmat-mild-s20`). No sorted twins.

| YAML | rows | queries |
|---|---|---|
| `rmat-uniform-s12` | 131,072 | all four |
| `rmat-uniform-s16` | 2,097,152 | `triangle`, `path3`, `cycle4` |
| `rmat-uniform-s20` | 33,554,432 | `triangle` |
| `rmat-mild-s12` | 131,072 | all four |
| `rmat-mild-s16` | 2,097,152 | `triangle`, `clique4` |
| `rmat-mild-s20` | 33,554,432 | `triangle` |
| `rmat-graph500-s12` | 131,072 | all four |
| `rmat-graph500-s14` | 524,288 | `triangle`, `clique4` |
| `rmat-graph500-s16` | 2,097,152 | `triangle` |

**Timing in the sweep.** The grid runs under the sweep harness's own rule, as every workload
does (the user, 2026-11-12; the harness is the pilot's, in `kermit-bench-runs/`). The harness
screens every query on every cell with `bench probe` first. A query whose single-run build
and count take at most 10 s on every worst-case-optimal cell is timed under Criterion; one
that is verified but slower is timed by verified single runs (`bench probe`, which
kermit-lab keeps apart as `estimator = single`), and one that times out is excluded. The
binary hash join's queries are drawn from those sets by the same 10 s test, so it never
changes them, and a query it cannot finish is a finding, not a gap. By the ladder's
dev-host times, Criterion gets every query of `rmat-uniform-s12`, `triangle` and `clique4` of
`rmat-mild-s12`, and `triangle` of `rmat-graph500-s12`, `rmat-uniform-s16`, `rmat-mild-s16`
and `rmat-graph500-s14` (10 of the 22); the other 12 are single runs (the node's slower cores
may move a borderline one, such as `triangle` of `rmat-graph500-s12`, there too).
R-MAT's screening watchdog is 900 s instead of the harness's 300 s, so that `clique4` of
`rmat-graph500-s14` (131–209 s per cell here) survives the benchmark node's slower cores; a
timeout on one cell would drop the query from every cell. An earlier version of this section
proposed a 60 s Criterion limit for the binary hash join alone, written before the harness's
rule was checked; the harness's rule replaces it. The YAMLs encode none of this.

## Vendored generator

Nothing is vendored: the data is generated from a seed, and kermit's code is its own
implementation of the published model, not a copy of any of the tools below.

| Field | Value |
|---|---|
| Upstream | The R-MAT model, Chakrabarti, Zhan and Faloutsos, SDM 2004. Reference implementations: Graph500, GAP, PaRMAT, NetworKit's `RmatGenerator` |
| Version pin | none: no upstream code is copied or run; NetworKit is used once, for [validation](#validation-against-networkit), in a scratch environment |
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

- **Scale 24.** Not measured here: its generation needs about 15 GiB, and under Graph500
  about 13 hours. At scale 22 every cell already takes minutes on `triangle`, so it is a
  build and space point, planned for the benchmark node's pilot (the user, 2026-11-12):
  uniform and mild, with Graph500 last and optional, generated with `triangle` but probed
  on one scan, `Q(X, Y) :- edge(X, Y)`, which builds the same single `edge` index and whose
  count, 536,870,912 rows, is exact.
- **Noise (D1).** A noise field could be added without moving any spec hash, if it is
  serialised only when non-default.
- **A parallel generator.** Its output would have to stay byte-identical to the serial one.
- **Directed or weighted graphs and other query shapes.** Out of scope: one symmetric
  relation and SNAP's four queries only.
- **Retiring Oxford.** A later decision, once R-MAT's small sizes reproduce its findings.
