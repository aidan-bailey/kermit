# R-MAT Synthetic Graphs as a Generated Benchmark (`kind: rmat`)

Status: design approved 2026-11-11. Targets the thesis sweep after the code
freeze, not the pilot (`d8e9d9d2`).

## Summary

`kind: rmat` generates one symmetric `edge(src, dst)` relation from the R-MAT
model (Chakrabarti, Zhan and Faloutsos, SDM 2004) and the four SNAP graph
queries (`triangle`, `path3`, `cycle4`, `clique4`), each with the exact count
SNAP's count oracle computes. Skew is a parameter (`a`, `b`, `c`; `d = 1 − a −
b − c`) and size is another (`scale`, `edge_factor`), so one generator covers
in-cache to DRAM sizes at uniform to Graph500 skew. It supersedes Oxford DSI as
the thesis's scale and skew workload. Oxford stays, at one replicate, until
R-MAT's small sizes reproduce its findings.

The generator is written in-repo on the SplitMix64 / Lemire / Fisher–Yates
code H2O already carries, so a spec always gives the same bytes. It lives in
`kermit-generate`, and follows the generated-benchmark recipe
(`docs/specs/2026-11-10-generated-benchmark-recipe-design.md`).

## Motivation

- Oxford's largest relations are 32,768 rows (P, Q) and 8,192 (R, S, T).
  Every query's indexes fit the benchmark node's 15 MiB L3, so Oxford cannot
  test H3's "the gap widens with scale" or H4a's "skew widens ColumnTrie's
  lead" (`kermit-msc-thesis/artifacts/plan/thesis-points.md` §4.2.8).
- R-MAT gives skew as a parameter at any size.
- Known limit: one binary relation means two-level tries, so H3's depth clause
  rests on JOB and LSQB, not on R-MAT.

Why in-repo (decided by the user 2026-11-10): PaRMAT seeds from
`std::random_device` and cannot be reproduced; Graph500 and GAP fix the skew at
0.57 / 0.19 / 0.19; NetworKit and SNAP's `GenRMat` need C++ or Python
dependencies; no Rust crate exists.

## Decisions

| # | Decision | Chosen | Why |
|---|---|---|---|
| D1 | Per-level noise | **Classic R-MAT, no noise** | Matches Graph500, GAP, PaRMAT and NetworKit, so the NetworKit validation is like-for-like. A `noise` field (NSKG, Seshadhri, Pinar & Kolda) can be added later without moving any spec hash, if it is serialised only when non-default. Per-edge noise (the SDM paper's) barely smooths the oscillations (Seshadhri et al.), so it is not offered. |
| D2 | Edge count | **Exactly m = `edge_factor` × 2^`scale` distinct undirected edges**, redrawn until reached (NetworKit's unweighted convention) | Every skew at one scale has exactly 2m rows, so a skew comparison is at matched size (H4a). Graph500's convention (m draws, then drop) shrinks the relation as skew grows. |
| D3 | Grid | **Measure first, choose afterwards** | The proposed scales 16, 20 and 24 all sit above L3 (§ Grid). A ladder of scales × the three skews × the four queries is measured, and the user picks the committed YAMLs from that table. |
| D4 | Code sharing | **Approach A: shared `graph` and `rng` modules** in `kermit-generate` | SNAP's query layer and H2O's generic random numbers move to shared modules; SNAP's and H2O's outputs do not change, which their existing tests and golden digests prove. Importing from the siblings directly (B) would couple R-MAT to two other benchmarks' internals; going through SNAP's text parser (C) needs a text round trip and a `HashSet` of 268M pairs at scale 24. |
| D5 | Probability type | Parts per million, as an integer (`Probability(u32)`) | Spec types derive `Eq` and are hashed through their YAML, so an `f64` field cannot be used. The YAML still writes `a: 0.57`. The draw loop compares integer draws with integer thresholds, so it has no floating point at all. |
| D6 | Query enum | Reuse `kermit_bench::SnapQuery` | The four queries and their semantics are SNAP's exactly; its YAML spelling (`queries: [triangle, clique4]`) is unchanged. Renaming it would touch SNAP's spec code and the LSQB merge surface. |
| D7 | Row order | New `RmatOrder { Shuffled, Sorted }`, default `Shuffled` | `shuffled` is a uniformly random order of all 2m rows; `sorted` is `Tuples::sort`. H2O's `H2oOrder::Shuffled` means "the order drawn", which differs, so the enum is R-MAT's own. |
| D8 | Vertex ids | A random permutation of `0..2^scale`, as Graph500 does; isolated vertices are kept in the id space, not compacted | Id order carries no degree locality. Compaction would make the id space depend on the draws. |
| D9 | Name and seed | `rmat-<scale>-<tag>`; `seed: u32`, default 1 | As H2O names `h2o-<scale>-<tag>`; the skew and the rest go to `meta.json`. |

## Recipe conformance

This kind follows CLAUDE.md's "Adding a generated benchmark" step for step:

| Step | Where here |
|---|---|
| 0 Classify | `kermit-generate`: the generator writes its relation itself |
| 1 Spec | § Spec: `RmatSpec`, variant, `From`, serde defaults, `validate`, clap behind the feature (`kermit-bench` still builds without it), `RmatOrder` deriving `ValueEnum`, clap defaults equal serde defaults, flags spelled as their YAML keys, `spec_hashes.rs` entries |
| 2 Generator | § The generator: `kermit-generate/src/rmat/`, `pub mod rmat;`, no new dependency |
| 3 Answer counts | SNAP's count oracle (`graph::expected_counts`) |
| 4 Reproducibility | in-repo SplitMix64 streams; deduplication by sort, never hash-map order; no clock, no threads, no download; golden digests |
| 5 Kind | § The kind: `kinds/rmat.rs`, re-exported from `kinds/mod.rs`, `preflight` touches no file; `GenSubcommand`, `validate_generator`, `bench::gen::run`, `materialize::dispatch`, `materialize::kind_name`, both marker lists |
| 6 YAML | `benchmarks/rmat-example.yml` |
| 7 Tests | § Testing: `kermit-generate/tests/rmat.rs`, `kermit/tests/rmat_generate.rs`, `kermit/tests/cli_rmat_gen.rs`; no external tool, so nothing skips |
| 8 Afterwards | the bump-and-floor rule, stated in the golden test's doc |
| 9 Docs | § Documentation |

**One deviation, justified.** The recipe ends "do not change other kinds'
generators". The shared-module move (D4) edits SNAP's and H2O's source: it
moves SNAP's query layer and oracle into `graph/` and H2O's `SplitMix64` into
`rng.rs`, verbatim. Neither generator's output changes, and the step lands
first, on its own, with SNAP's tests and H2O's golden digests passing
unchanged as the proof. The brief allows this ("refactor only as far as
sharing needs; don't change SNAP's output").

## Design

### Spec (`kermit-bench/src/definition.rs`)

```rust
pub struct RmatSpec {
    pub scale: u32,                       // 2^scale vertices; required
    pub edge_factor: u32,                 // default 16
    pub a: Probability,                   // default 0.57
    pub b: Probability,                   // default 0.19
    pub c: Probability,                   // default 0.19
    pub seed: u32,                        // default 1
    pub order: RmatOrder,                 // default shuffled
    pub queries: Option<Vec<SnapQuery>>,  // default: all four, SnapQuery::ALL order
}
```

- `GeneratorSpec::Rmat(RmatSpec)`, `From<RmatSpec>`, clap attributes behind the
  `clap` feature; every clap default equals its serde default and every flag
  keeps its YAML key's spelling (`--edge-factor`, `--a`, `--b`, `--c`).
- Every field but `queries` is always serialised (as H2O does), so all of them
  feed `spec_hash`; `queries` is skipped when `None` (as SNAP does).
- `Probability(u32)`: parts per million, `0..=1_000_000`. Deserialises from a
  YAML number and parses from a CLI string; rejects a value that is not finite,
  outside `[0, 1]`, or not a whole number of millionths (`0.1234567`).
  Serialises as the `f64` `ppm / 1e6`, which `serde_yaml` prints in shortest
  form (`0.57`), so the hash text is stable. `Display` prints the same.
- `RmatSpec::validate` names the first problem:
  - `1 <= scale <= 26` and `edge_factor >= 1`;
  - `a`, `b`, `c` and `d = 1 − a − b − c` each at least one millionth (all four
    quadrants reachable, so every vertex pair can be drawn);
  - `2 × m <= RowId::MAX` (one `Tuples` batch holds the relation);
  - `m <= n(n − 1) / 4`, at most half the possible undirected pairs, so the
    redraw loop stays far from saturation;
  - `queries`, when given, non-empty and without repeats (SNAP's rule).
- Committed YAMLs and the omitted-defaults form go into
  `kermit-bench/tests/spec_hashes.rs`.

### Shared modules (`kermit-generate`)

- `src/rng.rs` (new, crate-private): `SplitMix64` (`new`, `next_u64`,
  `bounded`, `shuffle`) and its `mix`, moved verbatim from `h2o/rng.rs` with
  their reference-model tests. `h2o/rng.rs` keeps `KeyColumn`, `Step` and
  `stream`, importing from `crate::rng`. H2O's golden digests must not move.
- `src/graph/` (new, public): SNAP's query layer, moved verbatim: `EDGE`,
  `edge_header`, `rule`, `query_description` (`mod.rs`) and the count oracle
  `expected_counts` (`counts.rs`, with its tests). `snap` re-exports
  `expected_counts`, `EDGE` and `edge_header`, so no caller changes. SNAP's
  tests must pass unchanged.
- `lib.rs` gains `pub mod graph;`, `pub mod rmat;` and `mod rng;`: three lines,
  kept apart from LSQB's expected additions.

### The generator (`kermit-generate/src/rmat/`)

`mod.rs` holds `RmatGenerator` (the `Generator` impl, `KIND = "rmat"`) and
`RmatExtras`; `draw.rs` holds the R-MAT loop, the redraw rounds and the
permutation; `plan.rs` holds `RmatPlan`, the validated numbers (`n`, `m`, the
three cumulative thresholds) built from a spec, which the kind's `preflight`
returns.

**Streams.** `stream(seed, step) = SplitMix64::new(mix(seed << 32 | step))`,
with `RmatStep { Edges = 0, Permute = 1, Shuffle = 2 }`. Renumbering a step is
an output change. `Shuffle` is used only under `order: shuffled`, so the two
orders share their edges and their permutation: `order` changes row order and
nothing else.

**One edge.** For level `i` in `0..scale`, draw `r = bounded(1_000_000)` and
pick the quadrant: `r < a` top-left; `r < a + b` top-right (set `v`'s bit);
`r < a + b + c` bottom-left (set `u`'s bit); else bottom-right (both). Level
`i` sets bit `scale − 1 − i`. No floating point is involved.

**Exactly m distinct edges (D2).** Edges are kept as `u64` keys
`min(u, v) << 32 | max(u, v)` over the raw ids (`scale <= 26`, so each id fits
in 32 bits). Round by round:

1. `deficit = m − kept.len()`; draw exactly `deficit` edges from `Edges`,
   dropping self-loops (counted);
2. sort and dedup the new keys, merge them into `kept` dropping repeats
   (counted as duplicates);
3. repeat until `deficit == 0`.

A round never overshoots, since it draws only the deficit. The loop ends only
when a round's every draw is new, so the m-th distinct edge is the last draw
made: the kept set is exactly the first m distinct non-loop edges of the
`Edges` stream, which a sequential `HashSet` loop would also keep. Batching is
therefore unobservable, and a unit test pins it against that loop. A budget of
`100 × m` total draws turns a pathological spec into an error naming the draws
made and the edges still missing, rather than a hang.

**Permutation (D8).** `perm = (0..n)` shuffled with `Permute`; vertex `v`
becomes `perm[v]`. Deduplication is done before permuting, since a bijection
preserves distinctness.

**Rows.** Each kept key `(u, v)` pushes `(perm[u], perm[v])` then
`(perm[v], perm[u])`, in key order. Then `shuffled`: Fisher–Yates over all 2m
rows with `Shuffle`; `sorted`: `Tuples::sort`. Written as `edge(src, dst)`
through the sink.

**Counts.** `graph::expected_counts(&tuples, &queries)` on the written rows:
the SNAP oracle, which shares no code with the joins, in checked `u64`. The
edges are distinct, so set and bag semantics agree and every structure returns
the same count.

**Queries.** `graph::rule` and `graph::query_description`, so R-MAT's text is
SNAP's, `cycle4` closing with `edge(A, D)` included.

**`RmatExtras`** (in `meta.json`): `scale`, `edge_factor`, `a`, `b`, `c`, `d`
(ppm), `seed`, `order`, and the draw record: `draws`, `self_loops`,
`duplicates`, `rounds`, `vertices_with_edges`, `max_degree`.

**Memory and time.** At scale 24 (m = 268M): keys 2.1 GB, permutation 128 MB,
rows 8.6 GB, the oracle's CSR about 6.4 GB more; peak about 17 GB. The draw
loop is m × scale bounded draws (6.4 billion at scale 24), single-threaded.
Measured per grid point (§ Grid).

### The kind (`kermit/src/kinds/rmat.rs`)

Marker `Rmat`: `KIND = "rmat"`, `Spec = RmatSpec`, `Tools = NoTools`,
`Ready = RmatPlan`; `bench_name` is `rmat-<scale>-<tag>`; `preflight` builds
the plan and creates no file; `generate` runs `kermit_generate::run`. Then one
line each in `GenSubcommand`, `validate_generator`, `bench::gen::run`,
`materialize::dispatch`, `materialize::kind_name`, and the two marker lists
(`kinds_agree_across_yaml_cli_and_dispatch`,
`tool_flags_name_their_environment_variables`).

### YAMLs

- Now: `benchmarks/rmat-example.yml`, scale 10, defaults (Graph500 skew),
  `queries: [triangle, clique4]`. The kind needs one committed YAML from the
  start (`kinds_agree_across_yaml_cli_and_dispatch`), and scale 10 matches
  Oxford's largest relation (32,768 rows).
- After the measurement: the grid YAMLs the user picks (§ Grid), named
  `rmat-<skew>-s<scale>.yml` (`rmat-uniform-s16.yml`, `rmat-mild-s16.yml`,
  `rmat-graph500-s16.yml`), with `-sorted` twins only if the user asks for
  them.

## Grid (D3)

Flat bytes are about 512 B × 2^scale at edge factor 16, so L3 (15 MiB) falls
near scale 15:

| scale | rows (2m) | flat bytes |
|---|---|---|
| 10 | 32,768 | 512 KB (Oxford's largest) |
| 13 | 262,144 | 4 MB |
| 15 | 1,048,576 | 16 MB |
| 16 | 2,097,152 | 32 MB |
| 20 | 33,554,432 | 512 MB |
| 24 | 536,870,912 | 8.6 GB |

The measurement runs scales 10, 12, 14, 16, 18 and 20, and 22 and 24 where
memory allows, under three skews: uniform 0.25 / 0.25 / 0.25, mild 0.45 / 0.22
/ 0.22 and Graph500 0.57 / 0.19 / 0.19, at edge factor 16, with all four
queries. Per point it records generation time, disk, rows, peak RSS
(`/usr/bin/time -v`), the draw record and each query's answer count. Every run
goes through `loom job submit`, under a scratch `XDG_CACHE_HOME`, never
`~/.cache/kermit`. The user then picks the committed grid: which scales, which
queries (`triangle` and `clique4` first; `path3` and `cycle4` only where their
answer counts are tractable), and whether sorted twins are wanted.

## Validation

Once, at scale 16 under each of the three skews: NetworKit's `RmatGenerator`
(unweighted, `discardSelfLoops=True`, same scale, edge factor and a, b, c, d)
in a scratch `uv` environment outside the worktree, against kermit's output
with the same parameters. NetworKit's unweighted generator also draws until m
distinct edges (D2) and does not permute, which leaves the degree distribution
unchanged. Compared: edge count, maximum degree, isolated vertices, degree
quantiles (50, 90, 99, 99.9 %) and the two-sample Kolmogorov–Smirnov statistic
of the degree distributions. Recorded in `docs/benchmarks/RMAT.md` with the
NetworKit version and the script.

## Testing

**`kermit-generate` unit tests (`rmat/`)**
- the quadrant rule: thresholds at their edges (`r = a − 1`, `r = a`), the bit
  order, `a = 1 − 3ppm` drawing mostly top-left;
- the batched redraw equals the sequential `HashSet` loop on small plans, under
  every skew, and yields exactly m edges with no self-loop or repeat;
- the permutation is a bijection; the same spec gives the same rows; the seed
  and every stream reach the output; `sorted` and `shuffled` hold the same rows;
- the draw budget fails with its message on a contrived spec;
- uniform skew's degrees have mean 2m / n; Graph500 skew's maximum degree is
  larger than uniform's at the same scale.

**`kermit-generate/tests/rmat.rs`**: what `run` leaves (`edge.parquet`,
`benchmark.yml` with `file://` URLs and sha256, `meta.json` with the extras);
golden SHA-256 digests of the edge data for a small reference plan (scale 8,
edge factor 4) under each skew and both orders, with the bump-and-floor rule
(`META_SCHEMA_VERSION`, an `rmat` floor in `OUTDATED_BEFORE`) in its doc; and
the reference plan's four counts pinned against a count in the test that
shares no code with the oracle: a dense adjacency matrix (n = 256), with
`1ᵀA³1`, `tr(A³)` and `tr(A⁴)` by matrix products for `path3`, `triangle` and
`cycle4`, and a nested ascending loop over adjacent vertices for `clique4`
(an assignment-by-assignment brute force, 256⁴, is too slow).

**`kermit-bench`**: `Probability` parsing, rejection and round trip; `RmatSpec`
defaults, validation messages and spec hashes; `spec_hashes.rs` entries.

**`kermit/tests/rmat_generate.rs`**: a scale-8 fixture generated into
`bench_dir(…)`, then `assert_every_cell_answers_expected` (every cell, every
optimiser).

**`kermit/tests/cli_rmat_gen.rs`**: `bench gen rmat` under a scratch
`XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME`: the flags and their
defaults, the cache layout; a probability sum above 1 rejected by `validate`
with exit 1, and a malformed probability (`--a 0.1234567`) or an
out-of-range `--scale` rejected by clap's value parser as a usage error, exit
2 (as `--scale 0` is for the other kinds).

**Unchanged and required to pass**: SNAP's tests and H2O's golden digests,
which prove the shared-module move changes no output.

## Documentation

- `docs/benchmarks/RMAT.md` in the layout `docs/benchmarks/README.md` defines:
  model, parameters, D1–D9, the grid table with the measurements, the
  NetworKit validation, costs, tests.
- `docs/benchmarks/README.md`: index entry and comparison-matrix column.
- `benchmarks/README.md`: a row for `rmat-example.yml` (and later each grid
  YAML), `rmat` in the `generator.kind` row and the `scale` row, and the
  `rmat` field table.
- `CLAUDE.md`: a `bench gen rmat` line in Build Commands, a Benchmark Reference
  Docs entry, `rmat` in the kind lists (the `kermit-generate` architecture
  entry, the "Adding a generated benchmark" intro's six kinds, the
  declarative-generator gotcha).
- `ARCHITECTURE.md`: `rmat` in the `kermit-generate` tree line and paragraph,
  the generator-driven kind list, the `kermit-generate` layer paragraph, and
  the `bench gen` kind lists.
- `docs/specs/benchmarking-architecture.md`: `rmat` in its `bench gen` kind
  lists.

These are the sites `.claude/flow.toml`'s registries list for a new
`GeneratorSpec` variant.

## Sequencing

1. Shared modules (`rng`, `graph`); SNAP's and H2O's tests unchanged and green.
2. `RmatSpec`, `Probability`, `RmatOrder` in `kermit-bench`.
3. The generator in `kermit-generate`, with its unit and golden tests.
4. The kind, `bench gen rmat`, `rmat-example.yml`, the CLI and end-to-end tests.
5. Docs; the gate (test, clippy `-Dwarnings`, fmt via `direnv exec .`, doc).
6. The measurement ladder; the user picks the grid; grid YAMLs committed.
7. The NetworKit validation, recorded in `RMAT.md`.

## Out of scope

- Noise (D1), weighted edges, directed graphs, other query shapes.
- A parallel generator (the output would have to stay byte-identical).
- Any change to structures, algorithms, optimisers or other benchmarks.
- Retiring Oxford: a later decision, once R-MAT's small sizes reproduce it.

## Coordination

A sibling session, `lsqb`, adds LSQB in parallel. Both touch
`kermit-generate/src/lib.rs`, `bench gen`'s CLI (`GenSubcommand`, the kind
lists) and `benchmarks/README.md`; each edit here stays a few lines so the
merge is mechanical.

## Acceptance

- `bench gen rmat --scale 10 --tag t` and `bench run rmat-example --verify`
  succeed on every cell under a scratch cache.
- The gate is green; SNAP's tests and H2O's golden digests are unchanged.
- The measurement table is reported to the user, and the grid YAMLs they pick
  are committed.
- The NetworKit comparison is recorded in `RMAT.md`.
