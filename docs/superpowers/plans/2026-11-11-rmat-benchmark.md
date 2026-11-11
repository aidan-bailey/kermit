# R-MAT Benchmark Kind Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add `kind: rmat`, a reproducible in-repo R-MAT graph generator in `kermit-generate`, whose one symmetric `edge` relation carries the four SNAP graph queries with exact counts, wired through the generated-benchmark recipe (spec struct, kind, `bench gen rmat`, a committed example YAML, tests, docs).

**Architecture:** SNAP's query layer and count oracle move verbatim into a shared `kermit_generate::graph` module, and H2O's `SplitMix64` into a crate-private `kermit_generate::rng`, with neither benchmark's output changing. `kermit_generate::rmat` draws exactly m distinct undirected edges by classic R-MAT over integer (parts-per-million) quadrant thresholds, in redraw rounds, permutes vertex ids, symmetrises, orders the rows, and counts the queries with `graph::expected_counts`. `kermit-bench` gains `RmatSpec` (with `Probability` and `RmatOrder`), and the binary gains the `Rmat` kind, dispatched like the other six.

**Tech Stack:** Rust (nightly, edition 2021), serde / serde_yaml, clap 4 behind `kermit-bench`'s `clap` feature, sha2 for golden digests, cargo integration tests through the `kermit` binary.

**Spec:** `docs/specs/2026-11-11-rmat-benchmark-design.md`

Not in this plan, by design (spec § Sequencing 6–7): the measurement ladder, the user's grid choice and the grid YAMLs, and the NetworKit validation. They are one-off runs and an owner decision, done after the run by the design session or a follow-up one.

---

## File structure

| File | Responsibility | Story |
|---|---|---|
| `kermit-generate/src/rng.rs` (new) | `SplitMix64` and `mix`, moved verbatim from `h2o/rng.rs` with their reference-model tests | S1 |
| `kermit-generate/src/h2o/rng.rs` | Keeps `KeyColumn`, `Step`, `stream` and their tests, over `crate::rng` | S1 |
| `kermit-generate/src/graph/mod.rs` (new) | `EDGE`, `edge_header`, `rule`, `query_description`, moved verbatim from `snap.rs`; re-exports `expected_counts` | S1 |
| `kermit-generate/src/graph/counts.rs` (moved from `snap/counts.rs`) | The count oracle, verbatim, with its tests | S1 |
| `kermit-generate/src/snap.rs` | Imports the moved items from `crate::graph` and re-exports `EDGE`, `edge_header`, `rule`, `expected_counts`; its tests unchanged | S1 |
| `kermit-generate/src/lib.rs` | `mod rng;`, `pub mod graph;` (S1); `pub mod rmat;` (S3) | S1, S3 |
| `kermit-bench/src/definition.rs` | `Probability`, `RmatOrder`, `RmatSpec`, `GeneratorSpec::Rmat`, `From`, `validate`, the defaults; `validate_generator`'s arm; unit tests | S2 |
| `kermit-bench/src/lib.rs` | Re-exports the new public items | S2 |
| `kermit/src/materialize.rs` | S2: a placeholder `dispatch` arm and a `"rmat"` `kind_name` arm, so the binary compiles; S5: both become `Rmat`'s | S2, S5 |
| `kermit-generate/src/rmat/plan.rs` (new) | `RmatPlan`: the validated numbers of a spec | S3 |
| `kermit-generate/src/rmat/draw.rs` (new) | Streams, the one-edge quadrant draw, the redraw rounds, the permutation; their unit tests | S3 |
| `kermit-generate/src/rmat/mod.rs` (new) | S3: module doc and re-exports; S4: `RmatGenerator`, `RmatExtras`, row building and ordering | S3, S4 |
| `kermit-generate/tests/rmat.rs` (new) | What `run` leaves, golden digests, dense-matrix counts | S4 |
| `kermit/src/kinds/rmat.rs` (new), `kermit/src/kinds/mod.rs` | The `Rmat` kind; its re-export and the two marker lists | S5 |
| `kermit/src/bench/gen.rs` | `GenSubcommand::Rmat`, its `run` arm, its `required_flags_parse_as_required_yaml_keys` case | S5 |
| `benchmarks/rmat-example.yml` (new) | The committed example | S5 |
| `kermit-bench/tests/spec_hashes.rs` | `rmat-example.yml` and the rmat omitted-defaults form pinned | S5 |
| `kermit/tests/rmat_generate.rs` (new) | Every cell, every optimiser, over generated fixtures | S6 |
| `kermit/tests/cli_rmat_gen.rs` (new) | `bench gen rmat` through the binary | S6 |
| `docs/benchmarks/RMAT.md` (new), `docs/benchmarks/README.md`, `benchmarks/README.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/specs/benchmarking-architecture.md` | The documentation the spec lists | S7 |

## Names contract

Names one story defines and a later one uses. The design session wrote these; after it, only `/flow:draft`'s manager edits them.

**Shared modules** (S1):

- `kermit-generate/src/rng.rs`, crate-private (`mod rng;`): `pub(crate) struct SplitMix64` with `pub(crate) fn new(state: u64) -> Self`, `pub(crate) fn next_u64(&mut self) -> u64`, `pub(crate) fn bounded(&mut self, n: u64) -> u64`, `pub(crate) fn shuffle<T>(&mut self, items: &mut [T])`; `pub(crate) fn mix(z: u64) -> u64`. Bodies verbatim from today's `h2o/rng.rs`.
- `kermit_generate::graph` (public): `pub const EDGE: &str = "edge"`, `pub fn edge_header() -> RelationHeader`, `pub fn rule(query: SnapQuery) -> &'static str`, `pub(crate) fn query_description(query: SnapQuery) -> &'static str`, `pub use counts::expected_counts` (`pub fn expected_counts(edges: &Tuples, queries: &[SnapQuery]) -> anyhow::Result<Vec<u64>>`). Texts verbatim from today's `snap.rs` and `snap/counts.rs`.
- `kermit_generate::snap` keeps exporting `EDGE`, `edge_header`, `rule` and `expected_counts` (`pub use crate::graph::{…}`), so `kermit/tests/snap_generate.rs`, `cli_snap_gen.rs` and `kinds/snap.rs` compile unchanged.

**Spec** (`kermit-bench/src/definition.rs`, S2; every public item re-exported from the crate root):

- `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)] pub struct Probability(u32)`, parts per million. `pub const PPM_PER_ONE: u32 = 1_000_000`; `pub const fn from_ppm(ppm: u32) -> Option<Self>` (`None` above `PPM_PER_ONE`); `pub const fn ppm(self) -> u32`. `impl FromStr` (`Err = String`), `Display`, `Serialize` (the `f64` `ppm / 1e6`) and `Deserialize` (from a YAML number). Parsing reads an `f64` and accepts it only if finite, in `[0, 1]`, and within `1e-6` ppm of a whole number of ppm. Messages: `probability {text:?} is not a number`, `probability {x} is outside [0, 1]`, `probability {x} is not a whole number of millionths`.
- `pub const DEFAULT_RMAT_A: Probability` (0.57), `DEFAULT_RMAT_B` (0.19), `DEFAULT_RMAT_C` (0.19); `pub const DEFAULT_RMAT_EDGE_FACTOR: u32 = 16`; `pub const DEFAULT_RMAT_SEED: u32 = 1`; `pub const RMAT_MAX_SCALE: u32 = 26`.
- `pub enum RmatOrder { Shuffled, Sorted }`: derives `Debug, Clone, Copy, Default (Shuffled), PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize`, `#[serde(rename_all = "kebab-case")]`, `clap::ValueEnum` behind the feature; `pub const ALL: [RmatOrder; 2]`, `pub fn name(self) -> &'static str` (`shuffled`, `sorted`).
- `pub struct RmatSpec { pub scale: u32, pub edge_factor: u32, pub a: Probability, pub b: Probability, pub c: Probability, pub seed: u32, pub order: RmatOrder, pub queries: Option<Vec<SnapQuery>> }`, fields in this order, deriving what `H2oSpec` derives (`clap::Args` behind the feature). Serde: `edge_factor`, `a`, `b`, `c`, `seed` take default functions returning the constants above, `order` takes `#[serde(default)]`, `queries` takes `#[serde(default, skip_serializing_if = "Option::is_none")]`; every other field is always serialised. Clap: `--scale` (`value_parser!(u32).range(1..=26)`, required), `--edge-factor` (`range(1..)`, default 16), `--a`, `--b`, `--c` (defaults the constants, parsed by `FromStr`), `--seed` (default 1), `--order` (value enum, default shuffled), `--queries` (value enum, comma-delimited).
- `GeneratorSpec::Rmat(RmatSpec)` (YAML `kind: rmat`), `impl From<RmatSpec> for GeneratorSpec`, and `| GeneratorSpec::Rmat(spec) => spec.validate()` in `validate_generator`.
- `RmatSpec::validate(&self) -> Result<(), String>`, first failure only, in this order, with n = 2^scale, m = edge_factor × n, rows = 2m, pairs = n(n − 1) / 2, all in `u64`:
  1. `rmat generator scale {scale} is outside 1..=26`
  2. `rmat generator edge_factor must be at least 1`
  3. for each of `a`, `b`, `c`, `d` in that order (d = 1 − a − b − c, computed in signed ppm): `rmat generator {name} = {value}; a, b, c and d must each be at least 0.000001` (`value` as a decimal; a negative `d` prints negative)
  4. `rmat generator has {rows} rows at scale {scale} and edge_factor {edge_factor}, more than one batch holds (4294967295)`
  5. `rmat generator wants {m} edges, more than half of the {pairs} vertex pairs at scale {scale}`
  6. `rmat generator queries list must be non-empty if provided (omit to run all four)`; `rmat generator query '{name}' is listed twice`

**Placeholder** (S2, replaced in S5): `materialize::dispatch`'s arm `| GeneratorSpec::Rmat(_) => anyhow::bail!("the rmat generator is not wired yet")`, and `kind_name`'s arm `| GeneratorSpec::Rmat(_) => "rmat"`.

**Generator** (`kermit_generate::rmat`, S3–S4):

- `pub struct RmatPlan` (private fields; `Debug, Clone, Copy, PartialEq, Eq`), `pub fn from_spec(spec: &RmatSpec) -> anyhow::Result<Self>` (runs `spec.validate()` first, so it is total), accessors `scale() -> u32`, `edge_factor() -> u32`, `vertices() -> u64`, `edges() -> u64` (m), `a()`, `b()`, `c()`, `d() -> Probability`. S3.
- `pub(crate) enum RmatStep { Edges = 0, Permute = 1, Shuffle = 2 }`; `pub(crate) fn stream(seed: u32, step: RmatStep) -> SplitMix64`, state `mix(u64::from(seed) << 32 | step as u64)`. S3.
- `pub(crate) fn draw_edge(rng: &mut SplitMix64, plan: &RmatPlan) -> (u64, u64)`: one `(u, v)` by the spec's quadrant rule; level `i` sets bit `scale − 1 − i`. S3.
- `pub(crate) const DRAW_BUDGET_PER_EDGE: u64 = 100`. `pub(crate) struct Drawn { pub(crate) keys: Vec<u64>, pub(crate) draws: u64, pub(crate) self_loops: u64, pub(crate) duplicates: u64, pub(crate) rounds: u32 }`, `keys` sorted ascending, each `min << 32 | max` over raw ids. `pub(crate) fn draw_edges(plan: &RmatPlan, seed: u32) -> anyhow::Result<Drawn>`; its budget error: `the rmat draw made {draws} draws for {kept} of {m} distinct edges, over its budget of 100 × m; lower edge_factor or the skew`. S3.
- `pub(crate) fn permutation(vertices: usize, seed: u32) -> Vec<usize>`: `(0..vertices)` shuffled by the `Permute` stream. S3.
- `pub struct RmatGenerator<'a>`, `pub fn new(target: Target<'a>, plan: RmatPlan, seed: u32, order: RmatOrder, queries: Option<&[SnapQuery]>) -> Self` (`None` = `SnapQuery::ALL`); `impl Generator` with `KIND = "rmat"`, `Extras = RmatExtras`; writes one relation, `graph::edge_header()`. Description: `R-MAT scale {scale}, edge factor {edge_factor}, a/b/c/d = {a}/{b}/{c}/{d}, seed {seed}, {order} rows: one symmetric `edge` relation; queries count walks, not simple paths or cycles`. S4.
- `pub struct RmatExtras { pub scale: u32, pub edge_factor: u32, pub a: Probability, pub b: Probability, pub c: Probability, pub d: Probability, pub seed: u32, pub order: RmatOrder, pub draws: u64, pub self_loops: u64, pub duplicates: u64, pub rounds: u32, pub vertices_with_edges: u64, pub max_degree: u64 }`, `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`. S4.

**Kind and CLI** (S5):

- `kermit/src/kinds/rmat.rs`: `pub(crate) struct Rmat`; `KIND = "rmat"`, `Spec = RmatSpec`, `Tools = NoTools`, `Ready = kermit_generate::rmat::RmatPlan`; `bench_name` = `rmat-{scale}-{tag}`; `preflight` = `RmatPlan::from_spec`; `generate` returns `relations={}, queries={}` as H2O's does. `kinds/mod.rs` gains `mod rmat;` and `rmat::Rmat` in its `pub(crate) use` block, and `Rmat::KIND` / `tool_env::<Rmat>()` lines in `kinds_agree_across_yaml_cli_and_dispatch` and `tool_flags_name_their_environment_variables`.
- `GenSubcommand::Rmat { #[command(flatten)] spec: RmatSpec, #[command(flatten)] tools: NoTools, #[command(flatten)] target: GenTarget }`, run by `gen::<Rmat>`.
- `benchmarks/rmat-example.yml`: `name: rmat-example`, `generator: { kind: rmat, scale: 10, queries: [triangle, clique4] }` (every other field defaulted), with a description naming scale 10, 32,768 edge rows, Graph500 skew and shuffled rows.
- `kermit-bench/tests/spec_hashes.rs`: `COMMITTED_SPEC_COUNT` goes from 42 to 43; `rmat-example.yml` joins `COMMITTED`, and `kind: rmat\nscale: 10\n` joins `OMITTED_DEFAULTS`, both hashes taken from `print_committed_spec_hashes`, never invented.

**Tests** (names later stories or docs cite):

- `kermit-generate/tests/rmat.rs` (S4): `run_leaves_the_edge_relation_and_meta`, `the_reference_plan_matches_its_golden_digests`, `the_reference_plan_counts_match_a_dense_matrix_count`. The reference plan is scale 8, edge factor 4, seed 1, under the three skews (uniform 0.25 / 0.25 / 0.25, mild 0.45 / 0.22 / 0.22, Graph500 0.57 / 0.19 / 0.19) and both orders; digests are SHA-256 of the edge data as H2O's are, taken from an `#[ignore]` printer, never invented.
- `kermit/tests/rmat_generate.rs` (S6): `every_cell_answers_the_generated_counts`.
- `kermit/tests/cli_rmat_gen.rs` (S6): `bench_gen_rmat_writes_a_cache`, `flags_default_to_the_yaml_defaults`, `a_probability_sum_above_one_exits_1`, `a_malformed_probability_is_a_usage_error`.

## Stories

- **Story 1** — Shared random numbers and graph layer.

  Moves `SplitMix64` and `mix` from `h2o/rng.rs` into a new crate-private `kermit-generate/src/rng.rs`, with their reference-model tests, leaving `KeyColumn`, `Step` and `stream` in `h2o/rng.rs` over `crate::rng`. Moves SNAP's query layer (`EDGE`, `edge_header`, `rule`, `query_description`) into a new public `kermit-generate/src/graph/mod.rs`, and `snap/counts.rs` to `graph/counts.rs` with `git mv`, both verbatim; `snap.rs` re-exports what it exported before. Every moved body stays byte-identical. No output changes: H2O's golden digests and SNAP's tests, which this story does not edit, are the proof. This is the spec's one justified deviation from "do not change other kinds' generators" (§ Recipe conformance).

  - **Developer:** intermediate-dev
  - **Files:** `kermit-generate/src/rng.rs`, `kermit-generate/src/h2o/rng.rs`, `kermit-generate/src/graph/mod.rs`, `kermit-generate/src/graph/counts.rs`, `kermit-generate/src/snap/counts.rs`, `kermit-generate/src/snap.rs`, `kermit-generate/src/lib.rs`
  - **Interfaces:** exposes `crate::rng::{SplitMix64, mix}` and `kermit_generate::graph::{EDGE, edge_header, rule, query_description, expected_counts}`; `snap`'s exports unchanged
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate && cargo test -p kermit --test snap_generate --test h2o_generate --test cli_snap_gen'`
  - **Review:** light (verbatim moves; H2O's golden digests and SNAP's unchanged tests check them)
  - **Reading:** spec § Recipe conformance, § Shared modules; `kermit-generate/src/h2o/rng.rs`; `kermit-generate/src/snap.rs:1-185`; `kermit-generate/src/snap/counts.rs:1-60`; `kermit-generate/src/lib.rs`

- **Story 2** — The rmat spec.

  Adds `Probability`, `RmatOrder`, the defaults and `RmatSpec` to `kermit-bench/src/definition.rs`, with `GeneratorSpec::Rmat`, `From`, `validate` and `validate_generator`'s arm, exactly as the names contract gives them, and re-exports them from `kermit-bench/src/lib.rs`. Unit tests beside SNAP's and H2O's: `Probability` parses, prints and round-trips through YAML (`0.57` stays `0.57`), rejects each malformed case with its message; `RmatSpec` with only `scale` deserialises to the defaults and hashes as the same spec with every default written; each `validate` message fires on its case and the checks run in order; changing any field changes `spec_hash`. Adds the names contract's placeholder arms to `materialize.rs` so the binary compiles. `kermit-bench` must still build, lint and document without the `clap` feature.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-bench/src/definition.rs`, `kermit-bench/src/lib.rs`, `kermit/src/materialize.rs`
  - **Interfaces:** exposes `Probability`, `RmatOrder`, `RmatSpec`, the `DEFAULT_RMAT_*` and `RMAT_MAX_SCALE` constants, `GeneratorSpec::Rmat`; uses `SnapQuery`
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench && cargo clippy -p kermit-bench --all-targets -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo build -p kermit'`
  - **Review:** deep (the spec hash and the probability encoding are persisted in every cache)
  - **Reading:** spec § Decisions D5–D7, § Spec; `kermit-bench/src/definition.rs:55-80,200-320,395-530,590-700,1040-1058,2200-2310`; `kermit-bench/src/lib.rs`; `kermit/src/materialize.rs:285-345`

- **Story 3** — The R-MAT draw.

  Adds `kermit-generate/src/rmat/` with `plan.rs` (`RmatPlan`) and `draw.rs` (streams, `draw_edge`, `draw_edges`, `permutation`), and a `mod.rs` holding the module doc and re-exporting `RmatPlan`; `lib.rs` gains `pub mod rmat;`. The draw is integer-only. Each round draws exactly the deficit, sorts and dedups the new keys and merges them into the kept keys, until m are kept, under the draw budget. Unit tests from spec § Testing: the quadrant rule at its thresholds and its bit order; the batched rounds equal a sequential `HashSet` loop over the same `Edges` stream on small plans under all three skews, with exactly m keys and no self-loop or repeat; the permutation is a bijection; determinism and every stream reaching the output; the budget error, through a plan validation passes (scale 10, edge factor 1, a = 0.999997, b = c = d = 0.000001); uniform skew's degrees average 2m / n and Graph500's maximum degree exceeds uniform's.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-generate/src/rmat/mod.rs`, `kermit-generate/src/rmat/plan.rs`, `kermit-generate/src/rmat/draw.rs`, `kermit-generate/src/lib.rs`
  - **Interfaces:** exposes `RmatPlan` (public), `RmatStep`, `stream`, `draw_edge`, `draw_edges`, `Drawn`, `DRAW_BUDGET_PER_EDGE`, `permutation` (crate-private); uses `crate::rng` (S1) and `RmatSpec` (S2)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rmat`
  - **Review:** deep (the redraw equivalence and the integer quadrant rule decide every byte)
  - **Reading:** spec § Decisions D2, D8, § The generator ("Streams", "One edge", "Exactly m distinct edges", "Permutation"), § Testing; `kermit-generate/src/rng.rs` (after S1); `kermit-generate/src/h2o/keys.rs:1-60`

- **Story 4** — The generator and its golden pins.

  Adds `RmatGenerator` and `RmatExtras` to `rmat/mod.rs`. `generate` draws the edges and the permutation, builds the 2m symmetric rows in key order, then shuffles all rows with the `Shuffle` stream under `shuffled` or sorts them with `Tuples::sort` under `sorted`. It writes `edge` through the sink, counts the queries with `graph::expected_counts` and fills the extras' draw record (`vertices_with_edges`, `max_degree` from the rows). Adds `kermit-generate/tests/rmat.rs` with the three tests the names contract lists. The dense-matrix count shares no code with the oracle: `1ᵀA³1`, `tr(A³)` and `tr(A⁴)` by products of the 256 × 256 adjacency matrix, and a nested ascending loop for `clique4`. The golden test's doc states the bump-and-floor rule (`META_SCHEMA_VERSION`, an `rmat` floor in `OUTDATED_BEFORE`).

  - **Developer:** intermediate-dev
  - **Files:** `kermit-generate/src/rmat/mod.rs`, `kermit-generate/tests/rmat.rs`
  - **Interfaces:** exposes `RmatGenerator`, `RmatExtras`; uses S3's draw and plan, `graph::{edge_header, rule, query_description, expected_counts}` (S1), `RmatOrder` (S2)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate`
  - **Review:** deep (golden digests pin output; an invented or self-referential pin passes silently)
  - **Reading:** spec § The generator ("Rows", "Counts", "Queries", "`RmatExtras`"), § Testing; `kermit-generate/src/h2o/mod.rs:88-225`; `kermit-generate/tests/h2o.rs`; `kermit-generate/src/generator.rs`

- **Story 5** — The kind, `bench gen rmat` and the example YAML.

  Adds `kermit/src/kinds/rmat.rs` and wires `Rmat` everywhere the names contract lists: the `kinds/mod.rs` re-export and both marker lists, `GenSubcommand::Rmat` and its `run` arm, `materialize::dispatch` and `kind_name` (replacing S2's placeholders), and a `rmat` case in `required_flags_parse_as_required_yaml_keys`. Adds `benchmarks/rmat-example.yml` and pins it and the omitted-defaults form in `spec_hashes.rs`. Unit tests in `kinds/rmat.rs` as H2O's: the bench name, and the preflight refusing an invalid spec with its message.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/kinds/rmat.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`, `benchmarks/rmat-example.yml`, `kermit-bench/tests/spec_hashes.rs`
  - **Interfaces:** exposes the `Rmat` kind and `bench gen rmat`; uses `RmatSpec` (S2), `RmatPlan` and `RmatGenerator` (S3, S4)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --test spec_hashes && cargo test -p kermit --bin kermit -- kinds gen materialize'`
  - **Review:** light (one line per recipe site; `kinds_agree_across_yaml_cli_and_dispatch` checks the sites agree)
  - **Reading:** spec § The kind, § YAMLs; `kermit/src/kinds/h2o.rs`; `kermit/src/kinds/mod.rs:1-60,190-345`; `kermit/src/bench/gen.rs:100-200,380-470`; `kermit/src/materialize.rs:285-345`; `kermit-bench/tests/spec_hashes.rs:1-60,195-230,360-400`; `benchmarks/h2o.yml`

- **Story 6** — End-to-end and CLI tests.

  Adds `kermit/tests/rmat_generate.rs`. It generates scale-8, edge-factor-4 fixtures with `kermit_generate::run` into `bench_dir(…)` (the three skews shuffled, plus Graph500 sorted), then runs `assert_every_cell_answers_expected` on each. Adds `kermit/tests/cli_rmat_gen.rs`, which runs `bench gen rmat` through the binary under a scratch `XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME`. It checks the cache layout and summary line, that the flags' defaults equal the YAML defaults (via `meta.json`'s extras), exit 1 with the `validate` message for `--a 0.5 --b 0.3 --c 0.3`, and exit 2 for `--a 0.1234567` and `--scale 27`.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/tests/rmat_generate.rs`, `kermit/tests/cli_rmat_gen.rs`
  - **Interfaces:** none exposed; uses `RmatGenerator`, `RmatPlan` (S3, S4), `bench gen rmat` (S5), `common::generated::{bench_dir, assert_every_cell_answers_expected}`
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test rmat_generate --test cli_rmat_gen`
  - **Review:** deep
  - **Reading:** spec § Testing; `kermit/tests/h2o_generate.rs`; `kermit/tests/cli_snap_gen.rs`; `kermit/tests/common/generated.rs`

- **Story 7** — Documentation.

  Writes `docs/benchmarks/RMAT.md` in the layout `docs/benchmarks/README.md` defines. It covers the model and its parameters, D1–D9, the in-cache-to-DRAM size table from spec § Grid, the redraw-equivalence argument, costs and a Tests table. It says the committed grid and the NetworKit validation are recorded there once measured (spec § Sequencing 6–7). Adds every other site spec § Documentation lists: the README index entry and a comparison-matrix column with every row filled, the `benchmarks/README.md` row, `generator.kind` and `scale` rows and field table, CLAUDE.md's Build Commands line, Benchmark Reference Docs entry and kind lists, ARCHITECTURE.md's kind lists, and `benchmarking-architecture.md`'s `bench gen` lists. Every edit to a file the `lsqb` session may also touch stays a few lines.

  - **Developer:** junior-dev
  - **Files:** `docs/benchmarks/RMAT.md`, `docs/benchmarks/README.md`, `benchmarks/README.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/specs/benchmarking-architecture.md`
  - **Interfaces:** none; cites the names contract's flags, defaults, messages and test names
  - **Verify:** `bash -c 'grep -q rmat-example benchmarks/README.md && grep -q "bench gen rmat" CLAUDE.md && grep -q rmat ARCHITECTURE.md && grep -q rmat docs/specs/benchmarking-architecture.md && grep -q RMAT.md docs/benchmarks/README.md'`
  - **Review:** light (prose only; no code)
  - **Reading:** spec § Documentation, § Grid, § Decisions; `docs/benchmarks/README.md`; `docs/benchmarks/H2O.md`; `docs/benchmarks/SNAP.md`; `benchmarks/README.md:1-120`; `ARCHITECTURE.md:20-60,420-500,600-610`

<!-- plan_join: the stories below are generated from the drafts; edit the drafts, then re-join -->
