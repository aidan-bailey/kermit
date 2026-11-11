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
| `kermit-generate/src/lib.rs` | `mod rng;`, `pub mod graph;` (S1); `pub mod rmat;` and rmat in its module doc and `# Generators` list (S3) | S1, S3 |
| `kermit-bench/src/definition.rs` | `Probability`, `RmatOrder`, `RmatSpec`, `GeneratorSpec::Rmat`, `From`, `validate`, the defaults; `validate_generator`'s arm; unit tests | S2 |
| `kermit-bench/src/lib.rs` | Re-exports the new public items | S2 |
| `kermit/src/materialize.rs` | S2: a placeholder `dispatch` arm and a `"rmat"` `kind_name` arm, so the binary compiles; S5: both become `Rmat`'s | S2, S5 |
| `kermit-generate/src/rmat/plan.rs` (new) | `RmatPlan`: the validated numbers of a spec | S3 |
| `kermit-generate/src/rmat/draw.rs` (new) | Streams, the one-edge quadrant draw, the redraw rounds, the permutation; their unit tests | S3 |
| `kermit-generate/src/rmat/mod.rs` (new) | S3: module doc and re-exports; S4: `RmatGenerator`, `RmatExtras`, row building and ordering | S3, S4 |
| `kermit-generate/tests/rmat.rs` (new) | What `run` leaves, golden digests, dense-matrix counts | S4 |
| `kermit-generate/src/generator.rs` | Its doc's list of `meta.json` `kind` values gains `"rmat"` | S4 |
| `kermit/src/kinds/rmat.rs` (new), `kermit/src/kinds/mod.rs` | The `Rmat` kind; its re-export and the two marker lists | S5 |
| `kermit/src/bench/gen.rs` | `GenSubcommand::Rmat`, its `run` arm, its `required_flags_parse_as_required_yaml_keys` case | S5 |
| `benchmarks/rmat-example.yml` (new) | The committed example | S5 |
| `kermit-bench/tests/spec_hashes.rs` | `rmat-example.yml` and the rmat omitted-defaults form pinned | S5 |
| `kermit/tests/rmat_generate.rs` (new) | Every cell, every optimiser, over generated fixtures | S6 |
| `kermit/tests/cli_rmat_gen.rs` (new) | `bench gen rmat` through the binary | S6 |
| `docs/benchmarks/RMAT.md` (new), `docs/benchmarks/README.md`, `benchmarks/README.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/specs/benchmarking-architecture.md`, `docs/benchmarks/SNAP.md`, `docs/benchmarks/H2O.md`, `README.md`, `USAGE.md` | The documentation the spec lists | S7 |

## Names contract

Names one story defines and a later one uses. The design session wrote these; after it, only `/flow:draft`'s manager edits them.

**Shared modules** (S1):

- `kermit-generate/src/rng.rs`, crate-private (`mod rng;`): `pub(crate) struct SplitMix64` with `pub(crate) fn new(state: u64) -> Self`, `pub(crate) fn next_u64(&mut self) -> u64`, `pub(crate) fn bounded(&mut self, n: u64) -> u64`, `pub(crate) fn shuffle<T>(&mut self, items: &mut [T])`; `pub(crate) fn mix(z: u64) -> u64`. Bodies verbatim from today's `h2o/rng.rs`.
- `kermit_generate::graph` (public): `pub const EDGE: &str = "edge"`, `pub fn edge_header() -> RelationHeader`, `pub fn rule(query: SnapQuery) -> &'static str`, `pub(crate) fn query_description(query: SnapQuery) -> &'static str`, `pub use counts::expected_counts` (`pub fn expected_counts(edges: &Tuples, queries: &[SnapQuery]) -> anyhow::Result<Vec<u64>>`). Texts verbatim from today's `snap.rs` and `snap/counts.rs`.
- `kermit_generate::snap` keeps exporting `EDGE`, `edge_header`, `rule` and `expected_counts` (`pub use crate::graph::{…}`), so `kermit/tests/snap_generate.rs`, `cli_snap_gen.rs` and `kinds/snap.rs` compile unchanged.

**Spec** (`kermit-bench/src/definition.rs`, S2; every public item re-exported from the crate root):

- `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)] pub struct Probability(u32)`, parts per million. An associated constant, `impl Probability { pub const PPM_PER_ONE: u32 = 1_000_000; }`, named `Probability::PPM_PER_ONE` by every user (S3's plan and tests included, never a private copy), with no crate-root `PPM_PER_ONE` beside it; `pub const fn from_ppm(ppm: u32) -> Option<Self>` (`None` above `PPM_PER_ONE`); `pub const fn ppm(self) -> u32`. `impl FromStr` (`Err = String`), `Display`, `Serialize` (the `f64` `ppm / 1e6`) and `Deserialize` (from a YAML number). Parsing reads an `f64` and accepts it only if finite, in `[0, 1]`, and within `1e-6` ppm of a whole number of ppm. Messages: `probability {text:?} is not a number` (also for text that parses to a non-finite `f64`, such as `nan` or `inf`), `probability {x} is outside [0, 1]`, `probability {x} is not a whole number of millionths`; a non-finite number arriving through YAML (`.inf`, `.nan`) gives `probability {x} is not a number`.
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

**Placeholder** (S2, replaced in S5): `materialize::dispatch`'s arm `| GeneratorSpec::Rmat(_) => anyhow::bail!("the rmat generator is not wired yet")`, and `kind_name`'s arm `| GeneratorSpec::Rmat(_) => "rmat"`, each preceded by one comment line, `// Placeholder: Story 5 replaces this arm with `regenerate::<Rmat>`.` and `// Placeholder: Story 5 replaces this arm with `Rmat::KIND`.`. S5 quotes each comment-and-arm pair as its "current" block and replaces both lines; every fixer of S2 leaves those four lines unchanged.

**Generator** (`kermit_generate::rmat`, S3–S4):

- `pub struct RmatPlan` (private fields; `Debug, Clone, Copy, PartialEq, Eq`), `pub fn from_spec(spec: &RmatSpec) -> anyhow::Result<Self>` (runs `spec.validate()` first, so it is total), accessors `scale() -> u32`, `edge_factor() -> u32`, `vertices() -> u64`, `edges() -> u64` (m), `a()`, `b()`, `c()`, `d() -> Probability`. S3.
- `pub(crate) enum RmatStep { Edges = 0, Permute = 1, Shuffle = 2 }`; `pub(crate) fn stream(seed: u32, step: RmatStep) -> SplitMix64`, state `mix(u64::from(seed) << 32 | step as u64)`. S3.
- `pub(crate) fn draw_edge(rng: &mut SplitMix64, plan: &RmatPlan) -> (u64, u64)`: one `(u, v)` by the spec's quadrant rule; level `i` sets bit `scale − 1 − i`. S3.
- `pub(crate) const DRAW_BUDGET_PER_EDGE: u64 = 100`. `pub(crate) struct Drawn { pub(crate) keys: Vec<u64>, pub(crate) draws: u64, pub(crate) self_loops: u64, pub(crate) duplicates: u64, pub(crate) rounds: u32 }`, `keys` sorted ascending, each `min << 32 | max` over raw ids. `pub(crate) fn draw_edges(plan: &RmatPlan, seed: u32) -> anyhow::Result<Drawn>`; its budget error: `the rmat draw made {draws} draws for {kept} of {m} distinct edges, over its budget of 100 × m; lower edge_factor or the skew`. S3.
- `pub(crate) fn permutation(vertices: usize, seed: u32) -> Vec<usize>`: `(0..vertices)` shuffled by the `Permute` stream. S3.
- S3 declares `#[allow(dead_code)] mod draw;` in `rmat/mod.rs` (with a comment naming S4), because the crate-private draw items have no caller until S4; S4's first task removes that `#[allow(dead_code)]` and its comment, leaving `mod draw;`. S4 quotes S3's comment-and-`#[allow(dead_code)] mod draw;` lines as its "current" block, so every fixer of S3 leaves that text unchanged. S3's `#[cfg(test)] pub(crate) mod fixtures` in `plan.rs` (`UNIFORM`, `MILD`, `GRAPH500`, `SKEWS`, `spec`, `plan_for`) may be used by S4's unit tests in `rmat/mod.rs`, never by `kermit-generate/tests/rmat.rs`. S3.
- `pub struct RmatGenerator<'a>`, `pub fn new(target: Target<'a>, plan: RmatPlan, seed: u32, order: RmatOrder, queries: Option<&[SnapQuery]>) -> Self` (`None` = `SnapQuery::ALL`); `impl Generator` with `KIND = "rmat"`, `Extras = RmatExtras`; writes one relation, `graph::edge_header()`. Description: `R-MAT scale {scale}, edge factor {edge_factor}, a/b/c/d = {a}/{b}/{c}/{d}, seed {seed}, {order} rows: one symmetric `edge` relation; queries count walks, not simple paths or cycles`. S4.
- `pub struct RmatExtras { pub scale: u32, pub edge_factor: u32, pub a: Probability, pub b: Probability, pub c: Probability, pub d: Probability, pub seed: u32, pub order: RmatOrder, pub draws: u64, pub self_loops: u64, pub duplicates: u64, pub rounds: u32, pub vertices_with_edges: u64, pub max_degree: u64 }`, `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`. S4.

**Kind and CLI** (S5):

- `kermit/src/kinds/rmat.rs`: `pub(crate) struct Rmat`; `KIND = "rmat"`, `Spec = RmatSpec`, `Tools = NoTools`, `Ready = kermit_generate::rmat::RmatPlan`; `bench_name` = `rmat-{scale}-{tag}`; `preflight` = `RmatPlan::from_spec`; `generate` returns `relations={}, queries={}` as H2O's does. `kinds/mod.rs` gains `mod rmat;` and `rmat::Rmat` in its `pub(crate) use` block, and `Rmat::KIND` / `tool_env::<Rmat>()` lines in `kinds_agree_across_yaml_cli_and_dispatch` and `tool_flags_name_their_environment_variables`.
- `GenSubcommand::Rmat { #[command(flatten)] spec: RmatSpec, #[command(flatten)] tools: NoTools, #[command(flatten)] target: GenTarget }`, run by `gen::<Rmat>`.
- `benchmarks/rmat-example.yml`: `name: rmat-example`, `generator: { kind: rmat, scale: 10, queries: [triangle, clique4] }` (every other field defaulted), with a description naming scale 10, 32,768 edge rows, Graph500 skew and shuffled rows.
- `kermit-bench/tests/spec_hashes.rs`: `COMMITTED_SPEC_COUNT` goes from 42 to 43; `rmat-example.yml` joins `COMMITTED`, and `kind: rmat\nscale: 10\n` joins `OMITTED_DEFAULTS`, and an rmat row joins `KIND_FORMS` and an rmat form joins `FULLY_POPULATED` (with its `FULLY_POPULATED_HASHES` entry), since the test requires every kind in each; all three hashes taken from `print_committed_spec_hashes`, never invented.

**Tests** (names later stories or docs cite):

- `kermit-generate/tests/rmat.rs` (S4): `run_leaves_the_edge_relation_and_meta`, `the_reference_plan_matches_its_golden_digests`, `the_reference_plan_counts_match_a_dense_matrix_count`. The reference plan is scale 8, edge factor 4, seed 1, under the three skews (uniform 0.25 / 0.25 / 0.25, mild 0.45 / 0.22 / 0.22, Graph500 0.57 / 0.19 / 0.19) and both orders; digests are SHA-256 of the edge data as H2O's are, taken from an `#[ignore]` printer, never invented.
- `kermit/tests/rmat_generate.rs` (S6): `every_cell_answers_the_generated_counts`.
- `kermit/tests/cli_rmat_gen.rs` (S6): `bench_gen_rmat_writes_a_cache`, `flags_default_to_the_yaml_defaults`, `a_probability_sum_above_one_exits_1`, `a_malformed_probability_is_a_usage_error` (`--a 0.1234567`), `an_out_of_range_scale_or_edge_factor_is_a_usage_error` (`--scale 27`, `--scale 0`, `--edge-factor 0`).

**Design stage:** /flow:draft session afbd7d3a-0398-4773-bb2b-4769d3d2c270, 2026-11-11T08:24:59Z to 2026-11-11T08:45:39Z UTC: $18.85 logged, $18.92 with estimated thinking; 6850 plan lines, $2.75 per 1,000 lines.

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

  Adds `RmatGenerator` and `RmatExtras` to `rmat/mod.rs`. `generate` draws the edges and the permutation, builds the 2m symmetric rows in key order, then shuffles all rows with the `Shuffle` stream under `shuffled` or sorts them with `Tuples::sort` under `sorted`. It writes `edge` through the sink, counts the queries with `graph::expected_counts` and fills the extras' draw record (`vertices_with_edges`, `max_degree` from the rows). Adds `kermit-generate/tests/rmat.rs` with the three tests the names contract lists. The dense-matrix count shares no code with the oracle: `1ᵀA³1`, `tr(A³)` and `tr(A⁴)` by products of the 256 × 256 adjacency matrix, and a nested ascending loop for `clique4`. The golden test's doc states the bump-and-floor rule (`META_SCHEMA_VERSION`, an `rmat` floor in `OUTDATED_BEFORE`). Adds `"rmat"` to `generator.rs`'s doc list of `meta.json` `kind` values.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-generate/src/rmat/mod.rs`, `kermit-generate/tests/rmat.rs`, `kermit-generate/src/generator.rs`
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

  Writes `docs/benchmarks/RMAT.md` in the layout `docs/benchmarks/README.md` defines. It covers the model and its parameters, D1–D9, the in-cache-to-DRAM size table from spec § Grid, the redraw-equivalence argument, costs and a Tests table. It says the committed grid and the NetworKit validation are recorded there once measured (spec § Sequencing 6–7). Adds every other site spec § Documentation lists: the README index entry and a comparison-matrix column with every row filled, the `benchmarks/README.md` row, `generator.kind` and `scale` rows and field table, CLAUDE.md's Build Commands line, Benchmark Reference Docs entry and kind lists, ARCHITECTURE.md's kind lists, and `benchmarking-architecture.md`'s `bench gen` lists. Every edit to a file the `lsqb` session may also touch stays a few lines. Also repoints the citations Story 1's moves leave stale in `docs/benchmarks/SNAP.md` and `docs/benchmarks/H2O.md` (`snap/counts.rs` → `graph/counts.rs`; `SplitMix64` → `rng.rs`, while `stream`, `KeyColumn` and `Step` stay in `h2o/rng.rs`). Adds rmat to `README.md`'s `bench gen` examples and kind sentence, and a "Generate an R-MAT benchmark (`bench gen rmat`)" section to `USAGE.md` beside the other kinds'.

  - **Developer:** junior-dev
  - **Files:** `docs/benchmarks/RMAT.md`, `docs/benchmarks/README.md`, `benchmarks/README.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/specs/benchmarking-architecture.md`, `docs/benchmarks/SNAP.md`, `docs/benchmarks/H2O.md`, `README.md`, `USAGE.md`
  - **Interfaces:** none; cites the names contract's flags, defaults, messages and test names
  - **Verify:** `bash -c 'grep -q rmat-example benchmarks/README.md && grep -q "bench gen rmat" CLAUDE.md && grep -q rmat ARCHITECTURE.md && grep -q rmat docs/specs/benchmarking-architecture.md && grep -q RMAT.md docs/benchmarks/README.md'`
  - **Review:** light (prose only; no code)
  - **Reading:** spec § Documentation, § Grid, § Decisions; `docs/benchmarks/README.md`; `docs/benchmarks/H2O.md`; `docs/benchmarks/SNAP.md`; `benchmarks/README.md:1-120`; `ARCHITECTURE.md:20-60,420-500,600-610`

<!-- plan_join: the stories below are generated from the drafts; edit the drafts, then re-join -->

## Story 1: Shared random numbers and graph layer

- **Developer:** intermediate-dev
- **Files:** `kermit-generate/src/rng.rs`, `kermit-generate/src/h2o/rng.rs`, `kermit-generate/src/graph/mod.rs`, `kermit-generate/src/graph/counts.rs`, `kermit-generate/src/snap/counts.rs`, `kermit-generate/src/snap.rs`, `kermit-generate/src/lib.rs`
- **Interfaces:** exposes `crate::rng::{SplitMix64, mix}` and `kermit_generate::graph::{EDGE, edge_header, rule, query_description, expected_counts}`; `snap`'s exports unchanged
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate && cargo test -p kermit --test snap_generate --test h2o_generate --test cli_snap_gen'`
- **Review:** light (verbatim moves; H2O's golden digests and SNAP's unchanged tests check them)

This story moves two things out of the generators that the R-MAT generator will share, and changes no output. Task 1.1 moves `SplitMix64`, its `mix` function and their reference-model tests from `h2o/rng.rs` into a new crate-private `rng.rs`, leaving `KeyColumn`, `Step` and `stream` in `h2o/rng.rs` over `crate::rng` (`mix` goes from private to `pub(crate)`, nothing else about the bodies changes). Task 1.2 moves SNAP's query layer (`EDGE`, `edge_header`, `rule`, `query_description`) into a new public `graph/mod.rs`, and `snap/counts.rs` to `graph/counts.rs` with `git mv`, all verbatim, and `snap.rs` re-exports what it exported before, so `kinds/snap.rs` and the SNAP tests compile unchanged. The proof that nothing moved is that H2O's golden-digest test (`kermit-generate/tests/h2o.rs`) and SNAP's own tests, which this story does not edit, pass as they are. This is the spec's one justified deviation from "do not change other kinds' generators" (§ Recipe conformance). The code holds no landmine marker.

### Task 1.1: `SplitMix64` moves to `crate::rng`

**Files:**
- Create: `kermit-generate/src/rng.rs`
- Modify: `kermit-generate/src/h2o/rng.rs` (whole file; nothing else touches it)
- Modify: `kermit-generate/src/lib.rs:65-72`
- Test: `kermit-generate/src/rng.rs`, `kermit-generate/src/h2o/rng.rs`, `kermit-generate/tests/h2o.rs` (unchanged; the golden digests)

- [ ] **Step 1: Write the failing test**

Register the module. In `kermit-generate/src/lib.rs`, add the line `mod rng;` directly after `mod output_dir;` (and before `mod run;`).

Create `kermit-generate/src/rng.rs` holding only the moved tests (the seven tests of `h2o/rng.rs` that exercise `SplitMix64`, copied verbatim; the code they test arrives in Step 3):

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix64_matches_the_reference_implementation() {
        let mut zero = SplitMix64::new(0);
        let got: Vec<u64> = (0..5).map(|_| zero.next_u64()).collect();
        assert_eq!(got, [
            0xe220_a839_7b1d_cdaf,
            0x6e78_9e6a_a1b9_65f4,
            0x06c4_5d18_8009_454f,
            0xf88b_b8a8_724c_81ec,
            0x1b39_896a_51a8_749b,
        ]);
        let mut seeded = SplitMix64::new(1_234_567);
        let got: Vec<u64> = (0..5).map(|_| seeded.next_u64()).collect();
        assert_eq!(got, [
            0x599e_d017_fb08_fc85,
            0x2c73_f084_5854_0fa5,
            0x883e_bce5_a3f2_7c77,
            0x3fbe_f740_e917_7b3f,
            0xe3b8_3467_08cb_5ecd,
        ]);
    }

    #[test]
    fn bounded_matches_the_reference_model() {
        let mut rng = SplitMix64::new(0);
        let got: Vec<u64> = (0..8).map(|_| rng.bounded(10)).collect();
        assert_eq!(got, [8, 4, 0, 9, 1, 3, 1, 7]);
        // n = 2^63 + 1 rejects more than half of the raw draws, so this case
        // runs Lemire's rejection loop. Without the loop the sequence starts
        // 8147104208329303768.
        let n = (1_u64 << 63) + 1;
        let mut rng = SplitMix64::new(0);
        let got: Vec<u64> = (0..8).map(|_| rng.bounded(n)).collect();
        assert_eq!(got, [
            243_808_509_735_772_839,
            8_954_805_688_390_271_222,
            980_875_101_213_047_373,
            1_603_648_013_000_153_456,
            7_116_260_932_800_173_470,
            2_266_080_580_496_311_649,
            8_780_933_256_989_530_195,
            3_656_771_639_923_220_100,
        ]);
    }

    #[test]
    fn bounded_stays_in_range() {
        let bounds = [
            1,
            2,
            3,
            7,
            8,
            9,
            (1_u64 << 32) - 1,
            1 << 32,
            (1 << 32) + 1,
            1 << 63,
            u64::MAX,
        ];
        for n in bounds {
            let mut rng = SplitMix64::new(7);
            for draw in 0..10_000 {
                let value = rng.bounded(n);
                assert!(value < n, "draw {draw} of bounded({n}) gave {value}");
            }
        }
        let mut rng = SplitMix64::new(7);
        assert!(
            (0..100).all(|_| rng.bounded(1) == 0),
            "bounded(1) must be 0"
        );
    }

    #[test]
    fn bounded_is_uniform_on_a_small_range() {
        let mut rng = SplitMix64::new(42);
        let mut counts = [0_u32; 10];
        for _ in 0..100_000 {
            counts[rng.bounded(10) as usize] += 1;
        }
        // The counts of the reference model; pinning them pins the stream.
        assert_eq!(counts, [
            10066, 9876, 10129, 9933, 10060, 10042, 10104, 10155, 9839, 9796
        ]);
        let chi_square: f64 = counts
            .iter()
            .map(|&count| {
                let off = f64::from(count) - 10_000.0;
                off * off / 10_000.0
            })
            .sum();
        // 27.88 is the p = 0.001 point of chi-square with 9 degrees of freedom;
        // the reference model gives 14.8604.
        assert!(chi_square < 27.88, "chi-square {chi_square}");
    }

    #[test]
    #[should_panic(expected = "n must be positive")]
    fn bounded_of_zero_panics() { SplitMix64::new(0).bounded(0); }

    #[test]
    fn shuffle_yields_a_permutation() {
        let original: Vec<u32> = (0..1000).collect();
        let mut items = original.clone();
        SplitMix64::new(3).shuffle(&mut items);
        assert_ne!(
            items, original,
            "a 1000-element shuffle left the order alone"
        );
        items.sort_unstable();
        assert_eq!(items, original);

        let mut empty: [u32; 0] = [];
        SplitMix64::new(3).shuffle(&mut empty);
        let mut one = [5_u32];
        SplitMix64::new(3).shuffle(&mut one);
        assert_eq!(one, [5]);
    }

    #[test]
    fn shuffle_matches_the_reference_model() {
        let mut ten: Vec<u32> = (0..10).collect();
        SplitMix64::new(3).shuffle(&mut ten);
        assert_eq!(ten, [5, 7, 2, 8, 3, 9, 0, 4, 6, 1]);
        let mut twenty: Vec<u32> = (0..20).collect();
        SplitMix64::new(3).shuffle(&mut twenty);
        assert_eq!(twenty, [
            12, 8, 0, 18, 7, 4, 19, 15, 10, 6, 14, 5, 17, 16, 9, 3, 1, 11, 13, 2
        ]);
    }
}
```

Fails without: `splitmix64_matches_the_reference_implementation`: `GAMMA` or either multiplier or shift of `mix` changed (Step 3's code).
Fails without: `bounded_matches_the_reference_model`: Lemire's rejection loop (`while low < threshold`) removed, which the `n = 2^63 + 1` case catches.
Fails without: `bounded_stays_in_range`: `(product >> 64) as u64` replaced by `low`.
Fails without: `bounded_is_uniform_on_a_small_range`: `bounded` replaced by `next_u64() % n`, which changes the pinned counts.
Fails without: `bounded_of_zero_panics`: the `assert!(n > 0, …)` removed.
Fails without: `shuffle_yields_a_permutation`: the loop in `shuffle` emptied, so the 1000-element order is unchanged.
Fails without: `shuffle_matches_the_reference_model`: `bounded(i as u64 + 1)` replaced by `bounded(i as u64)` (Sattolo's cycle), which changes both sequences.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib rng::`

Expected: the build fails, with `error[E0433]: failed to resolve: use of undeclared type `SplitMix64`` (once per use in the seven tests) and no test run.

- [ ] **Step 3: Implement**

Put this above the `#[cfg(test)]` line of `kermit-generate/src/rng.rs`. The bodies are `h2o/rng.rs`'s, byte for byte; the only differences are the module doc and that `mix` is `pub(crate)`:

```rust
//! The random numbers behind the generators' data.
//!
//! Three published algorithms, written out here:
//!
//! - `SplitMix64` (Steele, Lea & Flood, "Fast splittable pseudorandom number
//!   generators", OOPSLA 2014), exactly as Vigna's reference `splitmix64.c` has
//!   it. It passes `BigCrush`, and its period of 2⁶⁴ is far beyond the roughly
//!   10¹⁰ draws the largest N needs.
//! - Lemire's nearly divisionless bounded draws (ACM TOMACS 2019): an unbiased
//!   value in `0..n` from one 128-bit multiply, with a rejection step that
//!   almost never runs.
//! - The Fisher-Yates shuffle, in Durstenfeld's form (1964).
//!
//! They are in this repository because a generator's output must be a pure
//! function of its spec (#74), and `rand`'s `StdRng` and its sampling
//! algorithms are not value-stable across versions: a dependency bump would
//! change every relation, and the golden hashes of the tests with it.
//!
//! Each generator derives its own streams from these (H2O's are in
//! `h2o/rng.rs`), so no relation's data depends on the order in which the
//! others are made.

/// The increment of `SplitMix64`, the golden-ratio constant of
/// `splitmix64.c`.
const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

/// The output function of `SplitMix64`. Each step is a bijection on `u64`, so
/// the whole function is one too.
pub(crate) fn mix(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// `SplitMix64`, exactly as Vigna's `splitmix64.c`.
#[derive(Debug, Clone)]
pub(crate) struct SplitMix64 {
    /// `splitmix64.c`'s `x`.
    state: u64,
}

impl SplitMix64 {
    /// A generator whose state is `state`, which is `splitmix64.c`'s `x`.
    pub(crate) fn new(state: u64) -> Self {
        Self {
            state,
        }
    }

    /// `splitmix64.c`'s `next()`: add `GAMMA` to the state (wrapping) and
    /// return its image under `mix`.
    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GAMMA);
        mix(self.state)
    }

    /// An unbiased value in `0..n`, by Lemire's method. The high 64 bits of
    /// `next * n` (a 128-bit product) are the candidate; it is biased only
    /// when the low 64 bits fall below `2⁶⁴ mod n`, so those draws are
    /// redrawn. The `low < n` test lets the division in the threshold be
    /// skipped almost always.
    ///
    /// # Panics
    ///
    /// Panics if `n` is 0.
    pub(crate) fn bounded(&mut self, n: u64) -> u64 {
        assert!(n > 0, "SplitMix64::bounded: n must be positive");
        let mut product = u128::from(self.next_u64()) * u128::from(n);
        let mut low = product as u64;
        if low < n {
            // 2⁶⁴ mod n, as `(2⁶⁴ - n) mod n`.
            let threshold = n.wrapping_neg() % n;
            while low < threshold {
                product = u128::from(self.next_u64()) * u128::from(n);
                low = product as u64;
            }
        }
        (product >> 64) as u64
    }

    /// Fisher-Yates (Durstenfeld): for `i` from `len - 1` down to 1, swap
    /// item `i` with item `bounded(i + 1)`.
    pub(crate) fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.bounded(i as u64 + 1) as usize;
            items.swap(i, j);
        }
    }
}
```

Then replace the whole of `kermit-generate/src/h2o/rng.rs` (the code above and the seven `SplitMix64` tests have left it; what stays is `KeyColumn`, `Step`, `stream`, `ALL_STREAMS` and the stream test, verbatim):

```rust
//! The random streams behind H2O's data.
//!
//! The generator itself (`SplitMix64`, Lemire's bounded draws and the
//! Fisher-Yates shuffle) is shared with the other generators and lives in
//! `crate::rng`, where its reasons for being in-repo are written down.
//!
//! Key generation gives every (column, step) pair its own stream (see
//! [`stream`]), so no relation's data depends on the order in which the
//! others are made.

use crate::rng::{mix, SplitMix64};

/// H2O's key columns, numbered as the streams number them. Renumbering one
/// changes every relation the generator writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyColumn {
    /// `id1`, the key of `small`.
    Id1 = 0,
    /// `id2`, the key of `medium`.
    Id2 = 1,
    /// `id3`, the key of `big`.
    Id3 = 2,
}

/// The steps of key generation that draw random numbers, numbered as the
/// streams number them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Shuffling the pool of keys.
    Pool = 0,
    /// Drawing the keys that pad `x`'s column out to N rows.
    Pad = 1,
    /// Shuffling `x`'s column.
    LeftShuffle = 2,
    /// Shuffling the right-hand table.
    RightShuffle = 3,
}

/// The generator of one (column, step) pair under `seed`. Its state is
/// `mix(seed << 32 | (column * 4 + step))`. That input is injective in
/// (seed, column, step) and `mix` is a bijection, so every stream starts at
/// its own point on the 2⁶⁴ cycle, and no relation depends on the order in
/// which the others are generated.
pub(crate) fn stream(seed: u32, column: KeyColumn, step: Step) -> SplitMix64 {
    let id = column as u64 * 4 + step as u64;
    SplitMix64::new(mix((u64::from(seed) << 32) | id))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All twelve (column, step) pairs, in stream-number order.
    const ALL_STREAMS: [(KeyColumn, Step); 12] = [
        (KeyColumn::Id1, Step::Pool),
        (KeyColumn::Id1, Step::Pad),
        (KeyColumn::Id1, Step::LeftShuffle),
        (KeyColumn::Id1, Step::RightShuffle),
        (KeyColumn::Id2, Step::Pool),
        (KeyColumn::Id2, Step::Pad),
        (KeyColumn::Id2, Step::LeftShuffle),
        (KeyColumn::Id2, Step::RightShuffle),
        (KeyColumn::Id3, Step::Pool),
        (KeyColumn::Id3, Step::Pad),
        (KeyColumn::Id3, Step::LeftShuffle),
        (KeyColumn::Id3, Step::RightShuffle),
    ];

    #[test]
    fn streams_are_seeded_by_seed_column_and_step() {
        assert_eq!(
            stream(108, KeyColumn::Id3, Step::Pool).next_u64(),
            0x44a7_9af1_687f_f9dc
        );
        assert_eq!(
            stream(108, KeyColumn::Id1, Step::Pad).next_u64(),
            0xa1b0_6f19_77ea_1cb8
        );
        assert_eq!(
            stream(108, KeyColumn::Id2, Step::RightShuffle).next_u64(),
            0xde70_fad6_0a6e_c795
        );
        let firsts: std::collections::HashSet<u64> = ALL_STREAMS
            .iter()
            .map(|&(column, step)| stream(108, column, step).next_u64())
            .collect();
        assert_eq!(firsts.len(), 12, "two (column, step) pairs share a stream");
        assert_ne!(
            stream(109, KeyColumn::Id3, Step::Pool).next_u64(),
            stream(108, KeyColumn::Id3, Step::Pool).next_u64(),
            "the seed must reach the stream"
        );
    }
}
```

`kermit-generate/src/h2o/mod.rs` (`mod rng;`, `rng::KeyColumn`) and `h2o/keys.rs` (`super::rng::{stream, KeyColumn, Step}`) import from `h2o::rng` and stay as they are. Run `direnv exec . env CARGO_INCREMENTAL=0 cargo fmt --all` before the commit.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rng`

Expected: `test rng::tests::...` 7 tests and `h2o::rng::tests::streams_are_seeded_by_seed_column_and_step` pass, `test result: ok.`.

Then run `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test h2o`: the H2O golden-digest test `the_reference_plan_matches_its_golden_digests` passes unchanged, which is the proof that H2O's output did not move.

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/src/rng.rs
git commit -m "refactor(kermit-generate): move SplitMix64 into a shared crate::rng" -- kermit-generate/src/rng.rs kermit-generate/src/h2o/rng.rs kermit-generate/src/lib.rs
```

### Task 1.2: SNAP's query layer and oracle move to `kermit_generate::graph`

**Files:**
- Create: `kermit-generate/src/graph/mod.rs`
- Move: `kermit-generate/src/snap/counts.rs` to `kermit-generate/src/graph/counts.rs` (`git mv`, no content change)
- Modify: `kermit-generate/src/snap.rs:10-23,34-40,157-182`
- Modify: `kermit-generate/src/lib.rs:65-72` and its module doc (`# Generators` list)
- Test: `kermit-generate/src/graph/mod.rs`, `kermit-generate/src/graph/counts.rs` (its seven tests, unchanged), `kermit-generate/src/snap.rs` (its tests, unchanged)

- [ ] **Step 1: Write the failing test**

Register the module. In `kermit-generate/src/lib.rs`, add the line `pub mod graph;` directly after `mod generator;` (and before `pub mod h2o;`).

Create `kermit-generate/src/graph/mod.rs` holding only a module doc and one new test, which pins the four description texts `benchmark.yml` carries (no test reads them today):

```rust
//! What the graph benchmarks share: the `edge` relation, the four queries over
//! it and the oracle that counts their answers.

#[cfg(test)]
mod tests {
    use {super::*, kermit_bench::SnapQuery};

    #[test]
    fn query_descriptions_say_what_each_expected_counts() {
        let got: Vec<(&str, &str)> = SnapQuery::ALL
            .iter()
            .map(|&query| (query.name(), query_description(query)))
            .collect();
        assert_eq!(got, [
            ("triangle", "6 × triangles"),
            ("path3", "3-step walks (vertices may repeat)"),
            ("cycle4", "closed 4-step walks, tr(A⁴): not 8 × 4-cycles"),
            ("clique4", "24 × 4-cliques"),
        ]);
    }
}
```

Fails without: `query_descriptions_say_what_each_expected_counts`: any of the four texts of `query_description` (Step 3) changed or two swapped.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib graph::`

Expected: the build fails with `error[E0425]: cannot find function `query_description` in this scope`.

- [ ] **Step 3: Implement**

1. Move the oracle, content unchanged:

```bash
mkdir -p kermit-generate/src/graph
git mv kermit-generate/src/snap/counts.rs kermit-generate/src/graph/counts.rs
```

2. Replace the whole of `kermit-generate/src/graph/mod.rs` with the module doc, the module declaration and the four moved items (`EDGE`, `edge_header`, `rule` and `query_description` are `snap.rs`'s, byte for byte; `query_description` becomes `pub(crate)`):

```rust
//! What the graph benchmarks share: the `edge` relation, the four queries over
//! it and the oracle that counts their answers.
//!
//! SNAP's benchmarks (#96) are the first user, and R-MAT's are the second:
//! both write one symmetric, self-loop-free, duplicate-free `edge(src, dst)`
//! relation and carry the same four queries, so the query texts and the
//! count oracle live here once. [`expected_counts`] reads only the edge batch
//! and shares no code with the joins.

mod counts;

use {kermit_bench::SnapQuery, kermit_ds::RelationHeader};

pub use counts::expected_counts;

/// The one relation every SNAP benchmark has.
pub const EDGE: &str = "edge";

/// `edge(src, dst)`.
pub fn edge_header() -> RelationHeader {
    RelationHeader::new(EDGE, vec!["src".to_string(), "dst".to_string()])
}

/// The Datalog rule for `query` (the spec's § Workload, verbatim).
///
/// `cycle4` closes with `edge(A, D)`, not `edge(D, A)`. Both run, and on a
/// symmetric relation the two hold the same tuples, but when the plan puts
/// `A` before `D`, `edge(D, A)` needs a second, reordered index of `edge`.
pub fn rule(query: SnapQuery) -> &'static str {
    match query {
        | SnapQuery::Triangle => "T(A, B, C) :- edge(A, B), edge(B, C), edge(A, C).",
        | SnapQuery::Path3 => "P(A, B, C, D) :- edge(A, B), edge(B, C), edge(C, D).",
        | SnapQuery::Cycle4 => "C(A, B, C, D) :- edge(A, B), edge(B, C), edge(C, D), edge(A, D).",
        | SnapQuery::Clique4 => {
            "K(A, B, C, D) :- edge(A, B), edge(A, C), edge(A, D), edge(B, C), edge(B, D), edge(C, \
             D)."
        },
    }
}

/// What a query's `expected` counts, for `benchmark.yml`.
pub(crate) fn query_description(query: SnapQuery) -> &'static str {
    match query {
        | SnapQuery::Triangle => "6 × triangles",
        | SnapQuery::Path3 => "3-step walks (vertices may repeat)",
        | SnapQuery::Cycle4 => "closed 4-step walks, tr(A⁴): not 8 × 4-cycles",
        | SnapQuery::Clique4 => "24 × 4-cliques",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_descriptions_say_what_each_expected_counts() {
        let got: Vec<(&str, &str)> = SnapQuery::ALL
            .iter()
            .map(|&query| (query.name(), query_description(query)))
            .collect();
        assert_eq!(got, [
            ("triangle", "6 × triangles"),
            ("path3", "3-step walks (vertices may repeat)"),
            ("cycle4", "closed 4-step walks, tr(A⁴): not 8 × 4-cycles"),
            ("clique4", "24 × 4-cliques"),
        ]);
    }
}
```

3. Edit `kermit-generate/src/snap.rs`. Replace the head of its imports

```rust
mod counts;
pub use counts::expected_counts;
use {
    crate::{
        generator::{Generated, Generator},
        sink::RelationSink,
    },
```

with

```rust
pub use crate::graph::{edge_header, expected_counts, rule, EDGE};
use {
    crate::{
        generator::{Generated, Generator},
        graph::query_description,
        sink::RelationSink,
    },
```

Replace

```rust
    kermit_ds::{RelationHeader, Tuples},
```

with

```rust
    kermit_ds::Tuples,
```

Delete these lines (`EDGE` and `edge_header`, now in `graph`), together with the blank line after them:

```rust
/// The one relation every SNAP benchmark has.
pub const EDGE: &str = "edge";

/// `edge(src, dst)`.
pub fn edge_header() -> RelationHeader {
    RelationHeader::new(EDGE, vec!["src".to_string(), "dst".to_string()])
}
```

Delete `rule` and `query_description`, from the doc line `/// The Datalog rule for `query` (the spec's § Workload, verbatim).` through the closing `}` of `query_description` (the line before `/// Where a graph's `.gz` comes from.`), together with the blank line after it. Nothing else in `snap.rs` changes: `parse_edge_list`, `SnapGenerator` and the tests reach the moved names through the `pub use` and the `use`, and the tests' `use super::*;` still sees them.

4. In `kermit-generate/src/lib.rs`'s module doc, in the `# Generators` list, add the line below before `- [`h2o`]:` (alphabetical):

```rust
//! - [`graph`]: the `edge` relation, the four graph queries and their count
//!   oracle, shared by the graph benchmarks (SNAP, R-MAT).
```

Run `direnv exec . env CARGO_INCREMENTAL=0 cargo fmt --all` before the commit.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate graph`

Expected: `graph::tests::query_descriptions_say_what_each_expected_counts` and the seven `graph::counts::tests::...` tests pass, `test result: ok.`.

Then run the story's whole check: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate && cargo test -p kermit --test snap_generate --test h2o_generate --test cli_snap_gen'`. Every SNAP test in `snap.rs` (unedited) and `kermit/tests/snap_generate.rs` passes through the re-exports, and H2O's golden digests still pass. Also run `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo clippy -p kermit-generate -p kermit --all-targets -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-generate'`; both are clean.

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/src/graph/mod.rs
git commit -m "refactor(kermit-generate): move SNAP's query layer and count oracle into a shared graph module" -- kermit-generate/src/graph/mod.rs kermit-generate/src/graph/counts.rs kermit-generate/src/snap/counts.rs kermit-generate/src/snap.rs kermit-generate/src/lib.rs
```

## Story 2: The rmat spec

- **Developer:** intermediate-dev
- **Files:** `kermit-bench/src/definition.rs`, `kermit-bench/src/lib.rs`, `kermit/src/materialize.rs`
- **Interfaces:** exposes `Probability`, `RmatOrder`, `RmatSpec`, the `DEFAULT_RMAT_*` and `RMAT_MAX_SCALE` constants, `GeneratorSpec::Rmat`; uses `SnapQuery`
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench && cargo clippy -p kermit-bench --all-targets -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo build -p kermit'`
- **Review:** deep (the spec hash and the probability encoding are persisted in every cache)

This story gives `kind: rmat` its spec in `kermit-bench`, the leaf crate that every YAML, `bench gen` flag set and `meta.json` spec hash goes through. Task 2.1 adds `Probability`, a quadrant probability held as a whole number of parts per million, so the spec types can keep deriving `Eq` and hashing through their YAML while the YAML still reads `a: 0.57`. Task 2.2 adds `RmatOrder`, the defaults, `RmatSpec` with its `validate`, `GeneratorSpec::Rmat`, `From`, `validate_generator`'s arm and the crate-root re-exports, plus the two placeholder arms in `kermit/src/materialize.rs` that keep the binary compiling until Story 5 replaces them. Task 2.3 adds the clap derives (the `bench gen rmat` flag set) and their tests, behind the `clap` feature that only the binary enables, so `kermit-bench` still builds, lints and documents without it. Every name is the names contract's; the YAML key spelling (`edge_factor`) and the validation messages are persisted or user-facing, so they are exact. `PPM_PER_ONE` is only the associated constant `Probability::PPM_PER_ONE`; there is no crate-root one.

### Task 2.1: `Probability`

**Files:**
- Modify: `kermit-bench/src/definition.rs:684-686` (insert above the `WatdivStressSpec` doc comment)
- Test: `kermit-bench/src/definition.rs:2523` (insert above the NIST vector test in `mod tests`)

- [ ] **Step 1: Write the failing test**

In `kermit-bench/src/definition.rs`, inside `mod tests`, insert immediately above the doc comment that starts `    /// Pins the encoding against the NIST SHA-256 vector for `"abc"`. The`:

```rust
    /// A `Probability` from parts per million, which the tests spell often.
    fn ppm(ppm: u32) -> Probability {
        Probability::from_ppm(ppm).expect("within one million")
    }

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
            assert_eq!(serde_yaml::from_str::<Probability>(&yaml).unwrap(), p, "{yaml}");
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
            assert!(error.to_string().contains("is not a number"), "{bad}: {error}");
        }
    }

```

Fails without: `probability_parses_and_prints_in_millionths`: `Probability::from_ppm` returning `Some` above `Probability::PPM_PER_ONE`, or `Display` printing the ppm count instead of the decimal.
Fails without: `probability_rejects_what_it_cannot_hold`: the whole-number check in `Probability::from_f64` removed (`0.1234567` would round to 123457 and parse), the `[0, 1]` range check removed, or the finite check removed (`inf` would reach the range check and print the wrong message).
Fails without: `probability_round_trips_through_yaml`: `Serialize` writing the integer ppm instead of `ppm / 1e6` (the first assertion reads `570000`), or `Deserialize` bypassing `from_f64` (the two error assertions and the non-finite ones would pass through).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench probability`

Expected: the crate's tests do not compile: `error[E0412]: cannot find type `Probability` in this scope` and `error[E0433]: failed to resolve: use of undeclared type `Probability``.

- [ ] **Step 3: Implement**

In `kermit-bench/src/definition.rs`, insert immediately above the doc comment that starts `/// WatDiv stress-template parameters. Field defaults match the `bench gen` (line 686):

```rust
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

    /// The probability in parts per million, at most [`Probability::PPM_PER_ONE`].
    pub const fn ppm(self) -> u32 { self.0 }

    /// The probability a decimal names; the one rule `FromStr` and `Deserialize`
    /// share.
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

```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench probability`

Expected: `test definition::tests::probability_parses_and_prints_in_millionths ... ok`, `probability_rejects_what_it_cannot_hold ... ok`, `probability_round_trips_through_yaml ... ok`, then `test result: ok. 3 passed`.

- [ ] **Step 5: Commit**

Run `direnv exec . cargo fmt --all`, then:

```bash
git commit -m "feat(kermit-bench): Probability, a quadrant probability in whole millionths" -- kermit-bench/src/definition.rs
```

### Task 2.2: `RmatSpec`, `GeneratorSpec::Rmat` and `validate`

**Files:**
- Modify: `kermit-bench/src/definition.rs:56-59` (the `GeneratorSpec` doc), `:74-77` (the variant), `:331-333` (`RmatSpec` after `JobSpec`), `:509` (`impl RmatSpec` above `impl From<WatdivSpec>`), `:529-531` (`From<RmatSpec>`), `:686` (`RmatOrder` and the constants above the `WatdivStressSpec` doc), `:757-758` (the default functions), `:1051-1053` (`validate_generator`)
- Modify: `kermit-bench/src/lib.rs:21-27` (the `pub use` block)
- Modify: `kermit/src/materialize.rs:307-310`, `:342` (the placeholder arms)
- Test: `kermit-bench/src/definition.rs` (`mod tests`, above the NIST vector test)

- [ ] **Step 1: Write the failing test**

In `kermit-bench/src/definition.rs`, inside `mod tests`, insert immediately above the doc comment that starts `    /// Pins the encoding against the NIST SHA-256 vector for `"abc"`. The` (below Task 2.1's tests):

```rust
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
            "kind: rmat\nscale: 10\nedge_factor: 16\na: 0.57\nb: 0.19\nc: 0.19\nseed: 1\n\
             order: shuffled\n"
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
                "rmat generator has 4294967296 rows at scale 26 and edge_factor 32, more than \
                 one batch holds (4294967295)",
            ),
            (
                rmat_with(|s| {
                    s.scale = 4;
                    s.edge_factor = 4;
                }),
                "rmat generator wants 64 edges, more than half of the 120 vertex pairs at \
                 scale 4",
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
                "rmat generator queries list must be non-empty if provided (omit to run all \
                 four)",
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

```

In the same file, in the test `newtype_variants_serialize_as_the_struct_variants_did` (`mod tests`), the kind list that every kind must round-trip through. Current text:

```rust
        let snap = GeneratorSpec::from(SnapSpec {
            graph: Some(SnapGraph::ComDblp),
            url: None,
            sha256: None,
            queries: Some(vec![SnapQuery::Path3]),
        });
        for spec in [job, basic, h2o, lubm, watdiv, snap] {
```

New text:

```rust
        let snap = GeneratorSpec::from(SnapSpec {
            graph: Some(SnapGraph::ComDblp),
            url: None,
            sha256: None,
            queries: Some(vec![SnapQuery::Path3]),
        });
        let rmat = GeneratorSpec::from(rmat_with(|s| s.order = RmatOrder::Sorted));
        for spec in [job, basic, h2o, lubm, watdiv, snap, rmat] {
```

Fails without: `rmat_constants_are_the_documented_defaults`: any `DEFAULT_RMAT_*` or `RMAT_MAX_SCALE` value changed.
Fails without: `rmat_order_names_match_their_serde_spelling`: `RmatOrder::name` returning a spelling other than its kebab-case serde name, or `#[default]` moved off `Shuffled`.
Fails without: `rmat_spec_parses_with_its_defaults`: a `#[serde(default = ...)]` on `edge_factor`, `a`, `b`, `c` or `seed`, or `#[serde(default)]` on `order`, removed (the omitted-fields YAML would not parse), or a default function returning another value.
Fails without: `rmat_spec_parses_every_field`: `queries` losing its `Option<Vec<SnapQuery>>` type or `Probability` losing its range checks (the `a: 1.5` and `a: 0.1234567` blocks would parse).
Fails without: `rmat_spec_hash_covers_every_field`: any field of `RmatSpec` marked `#[serde(skip)]`, or `Probability` serialised as a rounded value (a one-ppm change in `a`, `b` or `c` would hash alike).
Fails without: `rmat_validate_accepts_the_edges_of_its_ranges`: any bound in `RmatSpec::validate` made one too strict (`<` for `<=` at the row limit, the pairs limit or the one-ppm floor).
Fails without: `rmat_validate_names_the_first_problem`: any of the six checks removed, its message changed, or two checks swapped.
Fails without: `rmat_validate_is_reached_through_the_loader`: `validate_generator`'s `GeneratorSpec::Rmat(spec) => spec.validate()` arm returning `Ok(())`.
Fails without: `newtype_variants_serialize_as_the_struct_variants_did`: `impl From<RmatSpec> for GeneratorSpec` building another variant, or the `Rmat` variant's internally tagged serde form changed (the `rmat` entry would not survive its YAML round trip).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench rmat`

Expected: the crate's tests do not compile: `error[E0422]: cannot find struct, variant or union type `RmatSpec` in this scope`, `error[E0433]: failed to resolve: use of undeclared type `RmatOrder``, `error[E0425]: cannot find value `DEFAULT_RMAT_A` in this scope`.

- [ ] **Step 3: Implement**

Edits (a) to (h) are in `kermit-bench/src/definition.rs`, (i) is in `kermit-bench/src/lib.rs` and (j) is in `kermit/src/materialize.rs`. Each current text is quoted from the tree as it is; each new text goes in its place.

(a) The `GeneratorSpec` doc comment. Current text in `kermit-bench/src/definition.rs`:

```
/// `kind: h2o` or `kind: job`). Each variant wraps its kind's spec struct,
/// which holds the kind's fields and checks them (`validate`).
```

New text in `kermit-bench/src/definition.rs`:

```rust
/// `kind: h2o`, `kind: job` or `kind: rmat`). Each variant wraps its kind's
/// spec struct, which holds the kind's fields and checks them (`validate`).
```

(b) The variant. Current text in `kermit-bench/src/definition.rs`:

```
    /// Drives the Join Order Benchmark generator
    /// (`kermit_generate::job::JobGenerator`).
    Job(JobSpec),
}
```

New text in `kermit-bench/src/definition.rs`:

```rust
    /// Drives the Join Order Benchmark generator
    /// (`kermit_generate::job::JobGenerator`).
    Job(JobSpec),
    /// Drives the R-MAT generator (`kermit_generate::rmat::RmatGenerator`).
    Rmat(RmatSpec),
}
```

(c) `RmatSpec`, after `JobSpec` and before `impl WatdivSpec`. Current text in `kermit-bench/src/definition.rs`:

```
    pub template: u8,
}

impl WatdivSpec {
```

New text in `kermit-bench/src/definition.rs`:

```rust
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
pub struct RmatSpec {
    /// `log2` of the vertex count: the graph has 2^`scale` vertices. `1` to
    /// [`RMAT_MAX_SCALE`].
    pub scale: u32,
    /// Edges per vertex: m = `edge_factor` x 2^`scale` distinct undirected
    /// edges. Default [`DEFAULT_RMAT_EDGE_FACTOR`].
    #[serde(default = "default_rmat_edge_factor")]
    pub edge_factor: u32,
    /// The top-left quadrant's probability. Default [`DEFAULT_RMAT_A`].
    #[serde(default = "default_rmat_a")]
    pub a: Probability,
    /// The top-right quadrant's probability. Default [`DEFAULT_RMAT_B`].
    #[serde(default = "default_rmat_b")]
    pub b: Probability,
    /// The bottom-left quadrant's probability. Default [`DEFAULT_RMAT_C`].
    #[serde(default = "default_rmat_c")]
    pub c: Probability,
    /// Default [`DEFAULT_RMAT_SEED`].
    #[serde(default = "default_rmat_seed")]
    pub seed: u32,
    /// Default [`RmatOrder::Shuffled`].
    #[serde(default)]
    pub order: RmatOrder,
    /// Optional subset of the four queries, in the order to emit them.
    /// `None` or omitted = all four, in [`SnapQuery::ALL`] order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queries: Option<Vec<SnapQuery>>,
}

impl WatdivSpec {
```

(d) `RmatSpec::validate`. Insert immediately above `impl From<WatdivSpec> for GeneratorSpec {`:

```rust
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

```

(e) `From`. Current text in `kermit-bench/src/definition.rs`:

```
impl From<JobSpec> for GeneratorSpec {
    fn from(spec: JobSpec) -> Self { Self::Job(spec) }
}
```

New text in `kermit-bench/src/definition.rs`:

```rust
impl From<JobSpec> for GeneratorSpec {
    fn from(spec: JobSpec) -> Self { Self::Job(spec) }
}

impl From<RmatSpec> for GeneratorSpec {
    fn from(spec: RmatSpec) -> Self { Self::Rmat(spec) }
}
```

(f) `RmatOrder` and the constants. Insert immediately above the doc comment that starts `/// WatDiv stress-template parameters. Field defaults match the `bench gen` (below Task 2.1's `Probability` code):

```rust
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

/// The largest R-MAT scale: 2^26 vertices, so that every vertex id fits the
/// 32 bits an edge key packs it into.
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
    #[cfg_attr(
        feature = "clap",
        value(help = "The rows in a uniformly random order")
    )]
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

```

(g) The serde default functions. Current text in `kermit-bench/src/definition.rs`:

```
/// `GeneratorSpec::H2o`'s default `seed`.
fn default_h2o_seed() -> u32 { DEFAULT_H2O_SEED }
```

New text in `kermit-bench/src/definition.rs`:

```rust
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
```

(h) `validate_generator`. Current text in `kermit-bench/src/definition.rs`:

```
        | GeneratorSpec::Job(spec) => spec.validate(),
    };
```

New text in `kermit-bench/src/definition.rs`:

```rust
        | GeneratorSpec::Job(spec) => spec.validate(),
        | GeneratorSpec::Rmat(spec) => spec.validate(),
    };
```

(i) The `pub use` block. Current text in `kermit-bench/src/lib.rs`:

```
pub use {
    definition::{
        BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec, JobSpec, LubmSpec, QueryDefinition,
        RelationSource, SnapGraph, SnapQuery, SnapSpec, WatdivBasicSpec, WatdivSpec,
        WatdivStressSpec, DEFAULT_H2O_SEED, DEFAULT_LUBM_ONTOLOGY, H2O_MIN_SCALE,
    },
    error::BenchError,
};
```

New text in `kermit-bench/src/lib.rs`:

```rust
pub use {
    definition::{
        BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec, JobSpec, LubmSpec, Probability,
        QueryDefinition, RelationSource, RmatOrder, RmatSpec, SnapGraph, SnapQuery, SnapSpec,
        WatdivBasicSpec, WatdivSpec, WatdivStressSpec, DEFAULT_H2O_SEED, DEFAULT_LUBM_ONTOLOGY,
        DEFAULT_RMAT_A, DEFAULT_RMAT_B, DEFAULT_RMAT_C, DEFAULT_RMAT_EDGE_FACTOR,
        DEFAULT_RMAT_SEED, H2O_MIN_SCALE, RMAT_MAX_SCALE,
    },
    error::BenchError,
};
```

(j) The placeholder arms Story 5 replaces. Current text of `dispatch` in `kermit/src/materialize.rs`:

```
        | GeneratorSpec::Job(spec) => {
            regenerate::<Job>(spec, clear, bench_name, out_dir, spec_hash)
        },
    }
}
```

New text in `kermit/src/materialize.rs`:

```rust
        | GeneratorSpec::Job(spec) => {
            regenerate::<Job>(spec, clear, bench_name, out_dir, spec_hash)
        },
        // Placeholder: Story 5 replaces this arm with `regenerate::<Rmat>`.
        | GeneratorSpec::Rmat(_) => anyhow::bail!("the rmat generator is not wired yet"),
    }
}
```

Current text of `kind_name` in `kermit/src/materialize.rs`:

```
        | GeneratorSpec::Job(_) => Job::KIND,
    }
```

New text in `kermit/src/materialize.rs`:

```rust
        | GeneratorSpec::Job(_) => Job::KIND,
        // Placeholder: Story 5 replaces this arm with `Rmat::KIND`.
        | GeneratorSpec::Rmat(_) => "rmat",
    }
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench`

Expected: `test result: ok.` with every test, the eight new `rmat_*` tests and Task 2.1's three `probability_*` tests among them.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo build -p kermit`

Expected: `Finished`, with no error from `materialize.rs`.

- [ ] **Step 5: Commit**

Run `direnv exec . cargo fmt --all`, then:

```bash
git commit -m "feat(kermit-bench): kind: rmat, RmatSpec with its validation and spec hash" -- kermit-bench/src/definition.rs kermit-bench/src/lib.rs kermit/src/materialize.rs
```

### Task 2.3: The `bench gen rmat` flags

**Files:**
- Modify: `kermit-bench/src/definition.rs` (the `RmatSpec` struct from Task 2.2)
- Test: `kermit-bench/src/definition.rs` (`mod clap_tests`, below `h2o_scale_below_the_floor_is_a_usage_error`)

- [ ] **Step 1: Write the failing test**

In `kermit-bench/src/definition.rs`, inside `mod clap_tests`, insert immediately above the `#[test]` line of `job_template_outside_the_range_is_a_usage_error`:

```rust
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
        assert_eq!(flags.queries, Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]));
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

```

In the same module, in the test `value_enum_names_are_the_spec_names`, add the `RmatOrder` check at the end of the function. Current text:

```rust
        let orders: Vec<String> = H2oOrder::ALL.iter().map(|o| o.name().to_string()).collect();
        assert_eq!(clap_names::<H2oOrder>(), orders);
    }
```

New text:

```rust
        let orders: Vec<String> = H2oOrder::ALL.iter().map(|o| o.name().to_string()).collect();
        assert_eq!(clap_names::<H2oOrder>(), orders);
        let rmat_orders: Vec<String> =
            RmatOrder::ALL.iter().map(|o| o.name().to_string()).collect();
        assert_eq!(clap_names::<RmatOrder>(), rmat_orders);
    }
```

Fails without: `rmat_flags_default_to_the_serde_defaults`: a `default_value_t` on `--edge-factor`, `--a`, `--b`, `--c`, `--seed` or `--order` missing or unequal to the serde default, or `--queries` losing its `value_delimiter = ','`.
Fails without: `rmat_scale_and_edge_factor_outside_their_ranges_are_usage_errors`: `--scale`'s `value_parser!(u32).range(1..=26)` or `--edge-factor`'s `.range(1..)` removed.
Fails without: `rmat_probability_flags_read_a_probability`: the probability fields parsed by anything other than `Probability`'s `FromStr` (the three refusals would not carry its messages).
Fails without: `value_enum_names_are_the_spec_names`: `#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]` removed from `RmatOrder` (the test does not compile), or `RmatOrder::name` returning a spelling other than the one clap derives from the variant name.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --features clap rmat_`

Expected: the crate's tests do not compile: `error[E0277]: the trait bound `RmatSpec: clap::Args` is not satisfied` at each `parse::<RmatSpec>` and `refusal::<RmatSpec>` call.

- [ ] **Step 3: Implement**

In `kermit-bench/src/definition.rs`, replace the whole `RmatSpec` struct from Task 2.2, from its doc comment (`/// The fields of `kind: rmat`: the R-MAT generator`) through its closing `}` (the line before `impl WatdivSpec {`), with the same struct plus the clap attributes:

```rust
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
    /// [`RMAT_MAX_SCALE`].
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(1..=i64::from(RMAT_MAX_SCALE)),
            help = "log2 of the vertex count: 2^N vertices (1 to 26)"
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
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --features clap`

Expected: `test result: ok.`, with `rmat_flags_default_to_the_serde_defaults`, `rmat_scale_and_edge_factor_outside_their_ranges_are_usage_errors` and `rmat_probability_flags_read_a_probability` among the tests.

Then run the story's gates once, both without and with the feature, to see the crate still builds, lints and documents either way:

`direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo clippy -p kermit-bench --all-targets -- -D warnings && cargo clippy -p kermit-bench --all-targets --features clap -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo build -p kermit'`

Expected: each command finishes with no warning or error.

- [ ] **Step 5: Commit**

Run `direnv exec . cargo fmt --all`, then:

```bash
git commit -m "feat(kermit-bench): the bench gen rmat flag set on RmatSpec" -- kermit-bench/src/definition.rs
```

## Story 3: The R-MAT draw

- **Developer:** intermediate-dev
- **Files:** `kermit-generate/src/rmat/mod.rs`, `kermit-generate/src/rmat/plan.rs`, `kermit-generate/src/rmat/draw.rs`, `kermit-generate/src/lib.rs`
- **Interfaces:** exposes `RmatPlan` (public), `RmatStep`, `stream`, `draw_edge`, `draw_edges`, `Drawn`, `DRAW_BUDGET_PER_EDGE`, `permutation` (crate-private); uses `crate::rng` (S1) and `RmatSpec` (S2)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rmat`
- **Review:** deep (the redraw equivalence and the integer quadrant rule decide every byte)

This story adds the R-MAT draw as pure functions, with no `Generator` yet (Story 4 writes that). `plan.rs` holds `RmatPlan`, the validated numbers of an `RmatSpec` (it runs `RmatSpec::validate` first, so building one is total). `draw.rs` holds the three SplitMix64 streams (`Edges`, `Permute`, `Shuffle`, numbered as the spec fixes them), the one-edge quadrant draw (integer thresholds over `bounded(1_000_000)`, no floating point; level `i` sets bit `scale - 1 - i`), the redraw rounds that keep exactly m distinct non-loop undirected edges as sorted `min << 32 | max` keys under a `100 × m` draw budget, and the vertex permutation. The rounds draw exactly the deficit, so the kept set is the first m distinct non-loop edges of the `Edges` stream, which a sequential `HashSet` loop also keeps; a unit test pins that equivalence (keys, draw count, loop count and duplicate count) under all three skews. Nothing in `draw.rs` has a caller until Story 4, so `rmat/mod.rs` carries a temporary `#[allow(dead_code)]` on `mod draw;`, which Story 4 removes. No landmine marker is in this code: the random numbers are the in-repo `SplitMix64`, and the one `HashSet` is in a test, compared as a sorted `Vec`.

### Task 3.1: `RmatPlan`

**Files:**
- Create: `kermit-generate/src/rmat/plan.rs`
- Create: `kermit-generate/src/rmat/mod.rs`
- Modify: `kermit-generate/src/lib.rs` (after the line `mod output_dir;`, and its module doc)
- Test: `kermit-generate/src/rmat/plan.rs`

- [ ] **Step 1: Write the failing test**

Register the module. In `kermit-generate/src/lib.rs`, add one line directly after `mod output_dir;`:

```rust
pub mod rmat;
```

Then update the module doc in the same file. Story 1 has already added the `graph` entry to the `# Generators` list, so the text below is quoted as it stands after Story 1. Replace

```rust
//! only its own module: `pub mod h2o;`, `pub mod snap;` and `pub mod job;`,
//! added by the issues that introduce them (#95, #96 and #97).
```

with

```rust
//! only its own module: `pub mod h2o;`, `pub mod snap;`, `pub mod job;` and
//! `pub mod rmat;`, added by the issues that introduce them (#95, #96, #97 and
//! the R-MAT one).
```

and in the `# Generators` list, between the `job` and `snap` entries, replace

```rust
//! - [`job`]: the Join Order Benchmark over IMDb (#97).
//! - [`snap`]: SNAP community graphs (#96).
```

with

```rust
//! - [`job`]: the Join Order Benchmark over IMDb (#97).
//! - [`rmat`]: R-MAT synthetic graphs.
//! - [`snap`]: SNAP community graphs (#96).
```

Create `kermit-generate/src/rmat/mod.rs`:

```rust
//! R-MAT graphs: Chakrabarti, Zhan & Faloutsos, "R-MAT: A Recursive Model for
//! Graph Mining" (SDM 2004), in its classic form (no per-level noise).
//!
//! Each edge descends `scale` levels of the 2ˢᶜᵃˡᵉ × 2ˢᶜᵃˡᵉ adjacency matrix,
//! choosing one quadrant per level with probabilities `a`, `b`, `c` and
//! `d = 1 - a - b - c`; the draw is integer-only (see `draw`). This module
//! keeps exactly m = `edge_factor` × 2ˢᶜᵃˡᵉ distinct undirected edges by
//! redrawing, and permutes the vertex ids.
//!
//! - [`RmatPlan`]: the validated numbers of a spec.
//! - `draw`: the streams, the one-edge draw, the redraw rounds and the
//!   permutation.

mod plan;

pub use plan::RmatPlan;
```

Create `kermit-generate/src/rmat/plan.rs` holding only the test support and the tests (the type comes in Step 3):

```rust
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
            (plan.a().ppm(), plan.b().ppm(), plan.c().ppm(), plan.d().ppm()),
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
```

Fails without: the_reference_plan_has_the_spec_numbers: `edges()` returning `edge_factor + vertices` (1024 becomes 260), or `d` taken from anything but the remainder.
Fails without: d_is_what_a_b_and_c_leave: `d` computed as `1_000_000 - a` alone (the uniform and mild cases differ from the remainder).
Fails without: from_spec_refuses_what_validate_refuses: the `spec.validate()` call in `from_spec` removed (scale 0 would build a plan, so `unwrap_err` panics).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rmat::plan`

Expected: a compile error, `error[E0433]: failed to resolve: use of undeclared type RmatPlan` (and `unresolved import plan::RmatPlan` in `rmat/mod.rs`), since `plan.rs` has no type yet.

- [ ] **Step 3: Implement**

At the very top of `kermit-generate/src/rmat/plan.rs`, above the `#[cfg(test)]` line that opens `pub(crate) mod fixtures`, insert:

```rust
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
        // Validation keeps `a + b + c` at most 999_999 ppm, so `d` is at least 1.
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

```

(The blank line above `#[cfg(test)]` stays.)

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rmat::plan`

Expected: `test rmat::plan::tests::the_reference_plan_has_the_spec_numbers ... ok`, `d_is_what_a_b_and_c_leave ... ok`, `from_spec_refuses_what_validate_refuses ... ok`, and `test result: ok. 3 passed` for the library tests.

Then run `direnv exec . cargo fmt --all` and `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit-generate --all-targets -- -D warnings`; both leave nothing to fix (the accessors are `pub` on a public type, so nothing is dead).

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/src/rmat/mod.rs kermit-generate/src/rmat/plan.rs
git commit -m "feat(generate): RmatPlan, the validated numbers of an R-MAT spec" -- kermit-generate/src/rmat/mod.rs kermit-generate/src/rmat/plan.rs kermit-generate/src/lib.rs
```

### Task 3.2: Streams, the one-edge draw and the permutation

**Files:**
- Create: `kermit-generate/src/rmat/draw.rs`
- Modify: `kermit-generate/src/rmat/mod.rs` (before the line `mod plan;`)
- Test: `kermit-generate/src/rmat/draw.rs`

- [ ] **Step 1: Write the failing test**

In `kermit-generate/src/rmat/mod.rs`, replace the line

```rust
mod plan;
```

with

```rust
// Story 4's `RmatGenerator` is the first caller of everything in `draw`; it
// removes this allow.
#[allow(dead_code)]
mod draw;
mod plan;
```

Create `kermit-generate/src/rmat/draw.rs` with the tests only (the code comes in Step 3):

```rust
#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::{
            rmat::plan::fixtures::{plan_for, GRAPH500},
            rng::{mix, SplitMix64},
        },
        std::collections::HashSet,
    };

    /// `a`, `a + b` and `a + b + c` of the Graph500 skew, in ppm.
    const THRESHOLDS: [u64; 3] = [570_000, 760_000, 950_000];

    #[test]
    fn the_quadrant_rule_switches_at_its_thresholds() {
        // (set u's bit, set v's bit): top-left sets neither, top-right v's,
        // bottom-left u's, bottom-right both.
        assert_eq!(quadrant(0, THRESHOLDS), (false, false));
        assert_eq!(quadrant(569_999, THRESHOLDS), (false, false));
        assert_eq!(quadrant(570_000, THRESHOLDS), (false, true));
        assert_eq!(quadrant(759_999, THRESHOLDS), (false, true));
        assert_eq!(quadrant(760_000, THRESHOLDS), (true, false));
        assert_eq!(quadrant(949_999, THRESHOLDS), (true, false));
        assert_eq!(quadrant(950_000, THRESHOLDS), (true, true));
        assert_eq!(quadrant(999_999, THRESHOLDS), (true, true));
    }

    #[test]
    fn level_i_sets_bit_scale_minus_one_minus_i() {
        // Four levels: top-right, bottom-left, top-left, bottom-right.
        let plan = plan_for(4, 1, GRAPH500);
        let mut script = [570_000u64, 760_000, 569_999, 950_000].into_iter();
        let edge = edge_from_levels(&plan, || script.next().expect("one draw per level"));
        // u: levels 1 and 3 set bits 2 and 0; v: levels 0 and 3 set bits 3 and 0.
        assert_eq!(edge, (0b0101, 0b1001));
        assert!(script.next().is_none(), "one draw per level, no more");
    }

    #[test]
    fn a_dominant_top_left_draws_the_origin() {
        // a = 1 - 3 ppm: an edge leaves (0, 0) with probability about 2.4e-5.
        let plan = plan_for(8, 4, [999_997, 1, 1]);
        let mut rng = stream(1, RmatStep::Edges);
        let away = (0..2_000).filter(|_| draw_edge(&mut rng, &plan) != (0, 0)).count();
        assert!(away <= 2, "{away} of 2000 edges left the origin");
    }

    #[test]
    fn the_first_level_follows_the_probabilities() {
        // a, b, c, d = 0.5, 0.3, 0.1, 0.1: b sets v's top bit, c sets u's.
        let plan = plan_for(8, 4, [500_000, 300_000, 100_000]);
        let mut rng = stream(1, RmatStep::Edges);
        let draws = 20_000usize;
        let mut seen = [0usize; 4]; // top-left, top-right, bottom-left, bottom-right
        for _ in 0..draws {
            let (u, v) = draw_edge(&mut rng, &plan);
            seen[usize::from(u >> 7 == 1) * 2 + usize::from(v >> 7 == 1)] += 1;
        }
        for (count, want) in seen.into_iter().zip([0.5, 0.3, 0.1, 0.1]) {
            let share = count as f64 / draws as f64;
            assert!((share - want).abs() < 0.02, "share {share}, expected {want}");
        }
    }

    #[test]
    fn an_edge_stays_inside_the_vertex_set() {
        let plan = plan_for(8, 4, GRAPH500);
        let mut rng = stream(1, RmatStep::Edges);
        for _ in 0..1_000 {
            let (u, v) = draw_edge(&mut rng, &plan);
            assert!(u < plan.vertices() && v < plan.vertices());
        }
    }

    #[test]
    fn the_step_numbers_are_pinned() {
        assert_eq!(RmatStep::Edges as u64, 0);
        assert_eq!(RmatStep::Permute as u64, 1);
        assert_eq!(RmatStep::Shuffle as u64, 2);
    }

    #[test]
    fn a_stream_starts_at_mix_of_seed_and_step() {
        let mut got = stream(7, RmatStep::Permute);
        let mut want = SplitMix64::new(mix((7u64 << 32) | 1));
        assert_eq!(got.next_u64(), want.next_u64());
    }

    #[test]
    fn the_three_streams_and_two_seeds_start_apart() {
        let mut firsts = HashSet::new();
        for seed in [1, 2] {
            for step in [RmatStep::Edges, RmatStep::Permute, RmatStep::Shuffle] {
                assert!(
                    firsts.insert(stream(seed, step).next_u64()),
                    "seed {seed}, {step:?} repeats another stream's first output"
                );
            }
        }
    }

    #[test]
    fn the_permutation_is_a_bijection() {
        let p = permutation(256, 1);
        let mut sorted = p.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..256).collect::<Vec<usize>>());
        assert_ne!(p, (0..256).collect::<Vec<usize>>(), "a shuffle of 256 is not the identity");
    }

    #[test]
    fn the_permutation_is_deterministic_and_seeded() {
        assert_eq!(permutation(256, 1), permutation(256, 1));
        assert_ne!(permutation(256, 1), permutation(256, 2));
    }

    #[test]
    fn the_permutation_is_the_permute_streams_shuffle() {
        let mut expected: Vec<usize> = (0..64).collect();
        stream(3, RmatStep::Permute).shuffle(&mut expected);
        assert_eq!(permutation(64, 3), expected);

        let mut other: Vec<usize> = (0..64).collect();
        stream(3, RmatStep::Edges).shuffle(&mut other);
        assert_ne!(permutation(64, 3), other, "the Permute and Edges streams differ");
    }
}
```

Fails without: the_quadrant_rule_switches_at_its_thresholds: a `<` in `quadrant` turned into `<=` (570_000 would read as top-left), or the branches reordered.
Fails without: level_i_sets_bit_scale_minus_one_minus_i: the shift `scale - 1 - level` replaced by `level` (the edge becomes (0b1010, 0b1001)), or the roles of top-right and bottom-left swapped.
Fails without: a_dominant_top_left_draws_the_origin: `quadrant`'s first branch (`r < a`) inverted, so most draws leave the origin.
Fails without: the_first_level_follows_the_probabilities: u's and v's bits swapped for `b` and `c` (the top-right and bottom-left shares exchange 0.3 and 0.1).
Fails without: an_edge_stays_inside_the_vertex_set: the shift taken as `scale - level` (bits at or above `scale` appear).
Fails without: the_step_numbers_are_pinned: any `RmatStep` renumbered.
Fails without: a_stream_starts_at_mix_of_seed_and_step: `stream` dropping the `<< 32` or the step from its state.
Fails without: the_three_streams_and_two_seeds_start_apart: `stream` ignoring its `step` or its `seed`.
Fails without: the_permutation_is_a_bijection: `permutation` returning `(0..vertices)` unshuffled, or overwriting an entry.
Fails without: the_permutation_is_deterministic_and_seeded: the seed left out of the `Permute` stream.
Fails without: the_permutation_is_the_permute_streams_shuffle: `permutation` drawing from `RmatStep::Edges` or `Shuffle`.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rmat::draw`

Expected: compile errors, `cannot find function quadrant`, `cannot find function edge_from_levels`, `cannot find function draw_edge`, `cannot find function stream`, `cannot find function permutation` and `cannot find type RmatStep in this scope`.

- [ ] **Step 3: Implement**

At the very top of `kermit-generate/src/rmat/draw.rs`, above the `#[cfg(test)]` line, insert (keep a blank line between it and `#[cfg(test)]`):

```rust
//! The R-MAT draw: its random streams, one edge by the quadrant rule, and the
//! vertex permutation. Everything here is integer arithmetic, so a spec's
//! output is the same on every host and compiler.

use {
    super::plan::RmatPlan,
    crate::rng::{mix, SplitMix64},
    kermit_bench::Probability,
};

/// The steps of an R-MAT generation that draw random numbers, numbered as the
/// streams number them. Renumbering one changes every graph the generator
/// writes. `Shuffle` is used only under `order: shuffled`, so the two orders
/// share their edges and their permutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RmatStep {
    /// Drawing the edges.
    Edges = 0,
    /// Shuffling the vertex ids into the permutation.
    Permute = 1,
    /// Shuffling the written rows.
    Shuffle = 2,
}

/// The generator of one step under `seed`. Its state is
/// `mix(seed << 32 | step)`. That input is injective in (seed, step) and `mix`
/// is a bijection, so every stream starts at its own point on the 2⁶⁴ cycle,
/// and no step's numbers depend on whether the others ran.
pub(crate) fn stream(seed: u32, step: RmatStep) -> SplitMix64 {
    SplitMix64::new(mix((u64::from(seed) << 32) | step as u64))
}

/// `a`, `a + b` and `a + b + c` in parts per million: the quadrant rule's
/// cumulative thresholds.
fn thresholds(plan: &RmatPlan) -> [u64; 3] {
    let a = u64::from(plan.a().ppm());
    let ab = a + u64::from(plan.b().ppm());
    [a, ab, ab + u64::from(plan.c().ppm())]
}

/// The quadrant of one level for the draw `r` in `0..1_000_000`, as
/// `(set u's bit, set v's bit)`: `r < a` is top-left (neither), `r < a + b`
/// top-right (`v`), `r < a + b + c` bottom-left (`u`), else bottom-right
/// (both).
fn quadrant(r: u64, [a, ab, abc]: [u64; 3]) -> (bool, bool) {
    if r < a {
        (false, false)
    } else if r < ab {
        (false, true)
    } else if r < abc {
        (true, false)
    } else {
        (true, true)
    }
}

/// One edge `(u, v)` from `scale` per-level draws, each in `0..1_000_000`,
/// taken from `level_draw` in level order. Level `i` sets bit `scale - 1 - i`,
/// so the first level decides the top bit.
fn edge_from_levels(plan: &RmatPlan, mut level_draw: impl FnMut() -> u64) -> (u64, u64) {
    let thresholds = thresholds(plan);
    let (mut u, mut v) = (0u64, 0u64);
    for level in 0..plan.scale() {
        let bit = plan.scale() - 1 - level;
        let (set_u, set_v) = quadrant(level_draw(), thresholds);
        u |= u64::from(set_u) << bit;
        v |= u64::from(set_v) << bit;
    }
    (u, v)
}

/// One edge `(u, v)` of the R-MAT matrix by the quadrant rule: for each of the
/// `scale` levels, one `bounded(1_000_000)` draw picks the quadrant. The ids
/// are raw: no permutation, and `u` may equal `v`.
pub(crate) fn draw_edge(rng: &mut SplitMix64, plan: &RmatPlan) -> (u64, u64) {
    edge_from_levels(plan, || rng.bounded(u64::from(Probability::PPM_PER_ONE)))
}

/// The vertex permutation: `0..vertices` shuffled by the `Permute` stream.
/// Vertex `v` of the raw draw becomes `permutation[v]`.
pub(crate) fn permutation(vertices: usize, seed: u32) -> Vec<usize> {
    let mut ids: Vec<usize> = (0..vertices).collect();
    stream(seed, RmatStep::Permute).shuffle(&mut ids);
    ids
}

```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rmat::draw`

Expected: the eleven `rmat::draw::tests::*` tests print `ok`, and `test result: ok. 11 passed` for the library tests.

Then `direnv exec . cargo fmt --all` and `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit-generate --all-targets -- -D warnings` leave nothing to fix.

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/src/rmat/draw.rs
git commit -m "feat(generate): the R-MAT streams, the one-edge quadrant draw and the vertex permutation" -- kermit-generate/src/rmat/draw.rs kermit-generate/src/rmat/mod.rs
```

### Task 3.3: The redraw rounds

**Files:**
- Modify: `kermit-generate/src/rmat/draw.rs` (the imports at its top, after `permutation`, and the `tests` module)
- Test: `kermit-generate/src/rmat/draw.rs`

- [ ] **Step 1: Write the failing test**

In the `tests` module of `kermit-generate/src/rmat/draw.rs`, replace the import block

```rust
    use {
        super::*,
        crate::{
            rmat::plan::fixtures::{plan_for, GRAPH500},
            rng::{mix, SplitMix64},
        },
        std::collections::HashSet,
    };
```

with

```rust
    use {
        super::*,
        crate::{
            rmat::plan::fixtures::{plan_for, GRAPH500, SKEWS, UNIFORM},
            rng::{mix, SplitMix64},
        },
        std::collections::HashSet,
    };
```

and add these tests and helpers at the end of the module (after `the_permutation_is_the_permute_streams_shuffle`):

```rust
    /// The sequential loop `draw_edges` must equal: draw one edge at a time
    /// from the `Edges` stream, drop self-loops, and stop at the m-th distinct
    /// key. Returns the sorted keys and the counts a `Drawn` records.
    fn sequential(plan: &RmatPlan, seed: u32) -> (Vec<u64>, u64, u64, u64) {
        let mut rng = stream(seed, RmatStep::Edges);
        let mut seen = HashSet::new();
        let (mut draws, mut self_loops, mut duplicates) = (0, 0, 0);
        while (seen.len() as u64) < plan.edges() {
            draws += 1;
            let (u, v) = draw_edge(&mut rng, plan);
            if u == v {
                self_loops += 1;
            } else if !seen.insert((u.min(v) << 32) | u.max(v)) {
                duplicates += 1;
            }
        }
        let mut keys: Vec<u64> = seen.into_iter().collect();
        keys.sort_unstable();
        (keys, draws, self_loops, duplicates)
    }

    /// The degree of every raw vertex over `keys`.
    fn degrees(keys: &[u64], vertices: u64) -> Vec<u64> {
        let mut degree = vec![0u64; vertices as usize];
        for key in keys {
            degree[(key >> 32) as usize] += 1;
            degree[(key & 0xffff_ffff) as usize] += 1;
        }
        degree
    }

    #[test]
    fn the_batched_rounds_equal_a_sequential_loop() {
        for (name, abc) in SKEWS {
            let plan = plan_for(8, 4, abc);
            let drawn = draw_edges(&plan, 1).unwrap();
            let (keys, draws, self_loops, duplicates) = sequential(&plan, 1);
            assert_eq!(drawn.keys, keys, "{name}: keys");
            assert_eq!(drawn.draws, draws, "{name}: draws");
            assert_eq!(drawn.self_loops, self_loops, "{name}: self-loops");
            assert_eq!(drawn.duplicates, duplicates, "{name}: duplicates");
        }
    }

    #[test]
    fn it_keeps_exactly_m_distinct_edges_and_no_self_loop() {
        for (name, abc) in SKEWS {
            let plan = plan_for(8, 4, abc);
            let drawn = draw_edges(&plan, 5).unwrap();
            assert_eq!(drawn.keys.len() as u64, plan.edges(), "{name}");
            assert!(
                drawn.keys.windows(2).all(|pair| pair[0] < pair[1]),
                "{name}: keys are strictly ascending, so distinct"
            );
            for key in &drawn.keys {
                let (lo, hi) = (key >> 32, key & 0xffff_ffff);
                assert!(lo < hi, "{name}: {lo} and {hi} are not an edge's ends, smaller first");
                assert!(hi < plan.vertices(), "{name}: {hi} is outside the vertex set");
            }
        }
    }

    #[test]
    fn every_draw_is_accounted_for() {
        for (name, abc) in SKEWS {
            let plan = plan_for(8, 4, abc);
            let drawn = draw_edges(&plan, 1).unwrap();
            assert_eq!(
                drawn.keys.len() as u64 + drawn.self_loops + drawn.duplicates,
                drawn.draws,
                "{name}"
            );
        }
    }

    #[test]
    fn a_skewed_first_round_leaves_a_deficit_for_a_later_one() {
        let drawn = draw_edges(&plan_for(8, 4, GRAPH500), 1).unwrap();
        assert!(drawn.rounds >= 2, "{} round(s)", drawn.rounds);
        assert!(drawn.duplicates > 0 && drawn.self_loops > 0);
    }

    #[test]
    fn the_same_plan_and_seed_draw_the_same_edges() {
        let plan = plan_for(8, 4, GRAPH500);
        assert_eq!(draw_edges(&plan, 1).unwrap(), draw_edges(&plan, 1).unwrap());
        assert_ne!(draw_edges(&plan, 1).unwrap().keys, draw_edges(&plan, 2).unwrap().keys);
    }

    #[test]
    fn a_pathological_skew_exhausts_the_budget() {
        // Valid (m = 1024 is far below half of 523,776 pairs), but almost every
        // edge is the self-loop (0, 0): about 3 draws in 100,000 leave it.
        let plan = plan_for(10, 1, [999_997, 1, 1]);
        let err = draw_edges(&plan, 1).unwrap_err().to_string();
        assert!(err.starts_with("the rmat draw made 102400 draws for "), "{err}");
        assert!(
            err.ends_with(
                " of 1024 distinct edges, over its budget of 100 × m; lower edge_factor or the \
                 skew"
            ),
            "{err}"
        );
    }

    #[test]
    fn uniform_degrees_average_two_m_over_n_and_graph500_has_a_hub() {
        let uniform = plan_for(10, 8, UNIFORM);
        let uniform_degrees = degrees(&draw_edges(&uniform, 1).unwrap().keys, uniform.vertices());
        // Every edge adds one to two vertices: the mean is 2m / n = 16 exactly.
        assert_eq!(uniform_degrees.iter().sum::<u64>(), 2 * uniform.edges());
        assert_eq!(2 * uniform.edges() / uniform.vertices(), 16);
        let uniform_max = *uniform_degrees.iter().max().unwrap();
        assert!(uniform_max < 64, "uniform maximum degree {uniform_max}");

        let skewed = plan_for(10, 8, GRAPH500);
        let skewed_degrees = degrees(&draw_edges(&skewed, 1).unwrap().keys, skewed.vertices());
        let skewed_max = *skewed_degrees.iter().max().unwrap();
        assert!(
            skewed_max > 2 * uniform_max,
            "Graph500 maximum degree {skewed_max}, uniform {uniform_max}"
        );
    }
```

Fails without: the_batched_rounds_equal_a_sequential_loop: a round drawing more than the deficit (it overshoots, so its keys and draws exceed the sequential loop's), self-loops kept as keys, or duplicates not removed across rounds.
Fails without: it_keeps_exactly_m_distinct_edges_and_no_self_loop: the `dedup` after each merge removed (repeats stay), the `u == v` drop removed (`lo < hi` fails), or `key` not ordering its ends.
Fails without: every_draw_is_accounted_for: a self-loop or a repeat left out of its counter.
Fails without: a_skewed_first_round_leaves_a_deficit_for_a_later_one: the loop stopping after one round, or `rounds` never incremented.
Fails without: the_same_plan_and_seed_draw_the_same_edges: the seed left out of the `Edges` stream (the second assertion fails), or a draw taken from anything but `stream(seed, Edges)`.
Fails without: a_pathological_skew_exhausts_the_budget: `DRAW_BUDGET_PER_EDGE` raised (the message names a larger draw count); with the budget check removed the loop never ends and the test hangs.
Fails without: uniform_degrees_average_two_m_over_n_and_graph500_has_a_hub: `draw_edge` ignoring its plan's skew (Graph500's maximum degree stops exceeding twice the uniform one), or a self-loop kept (the degree sum exceeds 2m).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rmat::draw`

Expected: a compile error, `cannot find function draw_edges in this scope`.

- [ ] **Step 3: Implement**

In the import block at the top of `kermit-generate/src/rmat/draw.rs`, replace

```rust
use {
    super::plan::RmatPlan,
    crate::rng::{mix, SplitMix64},
    kermit_bench::Probability,
};
```

with

```rust
use {
    super::plan::RmatPlan,
    crate::rng::{mix, SplitMix64},
    anyhow::bail,
    kermit_bench::Probability,
};
```

Then insert the following after the `permutation` function and before the `#[cfg(test)]` line:

```rust
/// The draw budget: a spec that needs more than this many draws per wanted
/// edge is an error naming what it drew, not a hang. The reference skews need
/// well under 2 per edge at the grid's sizes.
pub(crate) const DRAW_BUDGET_PER_EDGE: u64 = 100;

/// What [`draw_edges`] kept and what it dropped on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Drawn {
    /// The m distinct undirected edges over the raw ids, each
    /// `min << 32 | max`, sorted ascending.
    pub(crate) keys: Vec<u64>,
    /// Every edge drawn, kept or not.
    pub(crate) draws: u64,
    /// Draws with `u == v`, dropped.
    pub(crate) self_loops: u64,
    /// Draws of an edge already drawn (in this round or an earlier one),
    /// dropped.
    pub(crate) duplicates: u64,
    /// The rounds it took.
    pub(crate) rounds: u32,
}

/// The key of the undirected edge `{u, v}`: `min << 32 | max`. Raw ids fit 32
/// bits, since `scale <= 26`.
fn key(u: u64, v: u64) -> u64 { (u.min(v) << 32) | u.max(v) }

/// Exactly m distinct non-loop undirected edges, redrawn until reached.
///
/// Round by round: draw exactly the deficit `m - kept` edges from the `Edges`
/// stream, dropping self-loops; sort the new keys, merge them into the kept
/// ones and drop repeats. A round never overshoots, since it draws only the
/// deficit, and the loop ends only when a round's every draw was new, so the
/// m-th distinct edge is the last one drawn. The kept set is therefore exactly
/// the first m distinct non-loop edges of the stream, which a one-edge-at-a-time
/// `HashSet` loop would also keep: the batching is unobservable.
///
/// # Errors
///
/// When `100 × m` draws have not found m distinct edges.
pub(crate) fn draw_edges(plan: &RmatPlan, seed: u32) -> anyhow::Result<Drawn> {
    let m = plan.edges();
    let budget = DRAW_BUDGET_PER_EDGE * m;
    let mut rng = stream(seed, RmatStep::Edges);
    let mut kept: Vec<u64> = Vec::with_capacity(usize::try_from(m)?);
    let (mut draws, mut self_loops, mut duplicates, mut rounds) = (0u64, 0u64, 0u64, 0u32);
    while (kept.len() as u64) < m {
        if draws >= budget {
            bail!(
                "the rmat draw made {draws} draws for {} of {m} distinct edges, over its budget \
                 of {DRAW_BUDGET_PER_EDGE} × m; lower edge_factor or the skew",
                kept.len()
            );
        }
        let deficit = m - kept.len() as u64;
        // The last round before the budget runs out may draw less than the
        // deficit; the next pass then reports the error.
        let round = deficit.min(budget - draws);
        rounds += 1;
        let mut fresh: Vec<u64> = Vec::with_capacity(usize::try_from(round)?);
        for _ in 0..round {
            let (u, v) = draw_edge(&mut rng, plan);
            if u == v {
                self_loops += 1;
            } else {
                fresh.push(key(u, v));
            }
        }
        draws += round;

        // Two sorted runs, `kept` and `fresh`: the stable sort finds both and
        // merges them in linear time. `kept` has room for `fresh`, since
        // `kept.len() + round <= m`.
        fresh.sort_unstable();
        let arrived = fresh.len();
        let before = kept.len();
        kept.append(&mut fresh);
        kept.sort();
        kept.dedup();
        duplicates += (arrived - (kept.len() - before)) as u64;
    }
    Ok(Drawn {
        keys: kept,
        draws,
        self_loops,
        duplicates,
        rounds,
    })
}

```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate rmat`

Expected: every `rmat::plan::tests::*` and `rmat::draw::tests::*` test prints `ok` (3 + 18), the seven new ones among them, and `test result: ok. 21 passed` for the library tests. The Story's gates then run: `direnv exec . cargo fmt --all` leaves no diff, `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit-generate --all-targets -- -D warnings` is clean, and `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-generate'` is clean.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(generate): R-MAT's redraw rounds, exactly m distinct edges under a draw budget" -- kermit-generate/src/rmat/draw.rs
```

## Story 4: The generator and its golden pins

- **Developer:** intermediate-dev
- **Files:** `kermit-generate/src/rmat/mod.rs`, `kermit-generate/tests/rmat.rs`, `kermit-generate/src/generator.rs`
- **Interfaces:** exposes `RmatGenerator`, `RmatExtras`; uses S3's draw and plan, `graph::{edge_header, rule, query_description, expected_counts}` (S1), `RmatOrder` (S2)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate`
- **Review:** deep (golden digests pin output; an invented or self-referential pin passes silently)

This story turns S3's draw into a benchmark. `RmatGenerator::generate` draws the exactly-m distinct keys and the vertex permutation, builds the 2m symmetric rows in key order, then shuffles all rows with the `Shuffle` stream (`shuffled`) or sorts them with `Tuples::sort` (`sorted`), writes `edge` through the sink, counts the requested queries with `graph::expected_counts` and fills `RmatExtras` (the draw record from S3's `Drawn`, `vertices_with_edges` and `max_degree` from the written rows). `kermit-generate/tests/rmat.rs` then checks what `run` leaves, pins the output with golden SHA-256 digests (three skews, both orders, scale 8, edge factor 4, seed 1), and pins the four counts against a dense adjacency-matrix count that shares no code with the oracle. No landmine marker appears in this story's code: the random numbers come from S3's in-repo streams, never `rand`. The golden digests cannot be derived by hand: Task 4.3 takes them from an `#[ignore]` printer, as the names contract says, and the independent pin on the data's correctness is Task 4.2's dense count. Adds `"rmat"` to `generator.rs`'s doc list of `meta.json` `kind` values.

### Task 4.1: `RmatGenerator` and `RmatExtras`

**Files:**
- Modify: `kermit-generate/src/rmat/mod.rs` (drop S3's `#[allow(dead_code)]` and its comment above `mod draw;`; append after the `mod` / `pub use` lines S3 left; S3's other content stays)
- Modify: `kermit-generate/src/generator.rs:19`
- Create: `kermit-generate/tests/rmat.rs`
- Test: `kermit-generate/src/rmat/mod.rs` (a `generate_tests` module), `kermit-generate/tests/rmat.rs`

- [ ] **Step 1: Write the failing tests**

First the unit tests of the two row helpers. Append to `kermit-generate/src/rmat/mod.rs`:

```rust
#[cfg(test)]
mod generate_tests {
    use super::*;

    #[test]
    fn symmetric_rows_emit_each_key_forwards_then_backwards_through_the_permutation() {
        // Keys are `min << 32 | max` over raw ids: (0, 2) and (1, 3).
        let keys = [2, (1 << 32) | 3];
        let permutation = [2, 0, 3, 1];
        // perm[0] = 2, perm[2] = 3: rows (2, 3), (3, 2); perm[1] = 0, perm[3] = 1: (0, 1), (1, 0).
        assert_eq!(
            symmetric_rows(&keys, &permutation),
            [[2, 3], [3, 2], [0, 1], [1, 0]]
        );
    }

    #[test]
    fn degree_record_counts_vertices_with_edges_and_the_largest_degree() {
        // The path 0 - 1 - 2 over five vertex ids: 3 and 4 are isolated.
        let edges = Tuples::from_flat(2, 4, vec![0, 1, 1, 0, 1, 2, 2, 1]);
        assert_eq!(degree_record(&edges, 5), (3, 2));
    }
}
```

Fails without: `symmetric_rows_emit_each_key_forwards_then_backwards_through_the_permutation`: the `rows.push([v, u])` line removed, the permutation not applied, or the two pushes swapped.
Fails without: `degree_record_counts_vertices_with_edges_and_the_largest_degree`: `vertices_with_edges` taken as `vertices` (5, not 3), or `max_degree` taken as the count of non-isolated vertices.

Now the integration test file, with the helpers every later test uses and the first test. Create `kermit-generate/tests/rmat.rs`:

```rust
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
        assert!(u < VERTICES && v < VERTICES, "{context}: ({u}, {v}) is outside the id space");
        assert_ne!(u, v, "{context}: a self-loop at {u}");
        assert!(rows.contains(&(v, u)), "{context}: ({u}, {v}) has no reverse");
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
        assert_eq!((out.edges.len(), out.edges.arity()), (2 * EDGES, 2), "{context}");
        assert_eq!(assert_simple_symmetric(&out.edges, &context), EDGES, "{context}");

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
            assert!(definition.expected.is_some(), "{context} {}", definition.name);
        }
        assert_eq!(
            out.definition.description,
            format!(
                "R-MAT scale {SCALE}, edge factor {EDGE_FACTOR}, a/b/c/d = {}/{}/{}/{}, seed \
                 {SEED}, {} rows: one symmetric `edge` relation; queries count walks, not \
                 simple paths or cycles",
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
        assert_eq!((out.meta.relation_count, out.meta.query_count), (1, 4), "{context}");
        let record = &out.meta.relations[0];
        assert_eq!(record.name, "edge", "{context}");
        assert_eq!(record.columns, ["src", "dst"], "{context}");
        assert_eq!(record.rows, 2 * EDGES as u64, "{context}");
        assert_eq!(Some(record.sha256.as_str()), relation.sha256.as_deref(), "{context}");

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
        assert_eq!(extras.vertices_with_edges, degrees.len() as u64, "{context}");
        assert_eq!(
            extras.max_degree,
            degrees.values().copied().max().unwrap(),
            "{context}"
        );
        let read: GeneratedMeta<RmatExtras> = read_meta_json(&out.out_dir).unwrap();
        assert_eq!(&read.extras, extras, "{context}");
    }
}
```

Fails without: `run_leaves_the_edge_relation_and_meta`: the `rows.push([v, u])` symmetrisation (rows would be m, not 2m, and the reverse check fails), the permutation or the key unpacking (an id outside `0..256`, or a self-loop), `draw_edges`'s exact-m guarantee (the undirected count differs from `EDGES`), the `sink.write` call (no `edge.parquet`), or the `extras` assignments (`draws`, `max_degree`, `vertices_with_edges` against the rows read back).

- [ ] **Step 2: Run them to see them fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib generate_tests` and `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test rmat run_leaves`

Expected: both fail to compile. The unit tests print `error[E0425]: cannot find function \`symmetric_rows\` in this scope` (and the same for `degree_record`); the integration test prints `error[E0432]: unresolved imports \`kermit_generate::rmat::RmatExtras\`, \`kermit_generate::rmat::RmatGenerator\``.

- [ ] **Step 3: Implement**

`draw` and `RmatPlan` are S3's (`mod draw;` and `pub use plan::RmatPlan;`); the code below names them through those paths, so it imports neither. Keep any import S3 already has.

In `kermit-generate/src/rmat/mod.rs`, first replace the lines S3 wrote to silence the dead-code lint on `draw` (this story's generator is the first caller of everything in it):

```rust
// Story 4's `RmatGenerator` is the first caller of everything in `draw`; it
// removes this allow.
#[allow(dead_code)]
mod draw;
```

with

```rust
mod draw;
```

Then add the following after the `mod` and `pub use` lines S3 left and before the `generate_tests` module of Step 1:

```rust
use {
    crate::{
        generator::{Generated, Generator},
        graph::{edge_header, expected_counts, query_description, rule},
        sink::RelationSink,
    },
    kermit_bench::{Probability, QueryDefinition, RmatOrder, SnapQuery},
    kermit_ds::Tuples,
    kermit_rdf::generator::Target,
    serde::{Deserialize, Serialize},
};

/// R-MAT's own `meta.json` fields, flattened beside the common ones: the
/// spec's numbers, then what the draw did and what the written graph holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RmatExtras {
    /// The graph has 2^`scale` vertex ids.
    pub scale: u32,
    /// m = `edge_factor` × 2^`scale` distinct undirected edges.
    pub edge_factor: u32,
    /// The top-left quadrant's probability.
    pub a: Probability,
    /// The top-right quadrant's probability.
    pub b: Probability,
    /// The bottom-left quadrant's probability.
    pub c: Probability,
    /// The bottom-right quadrant's probability, 1 − a − b − c.
    pub d: Probability,
    /// The seed every stream was drawn from.
    pub seed: u32,
    /// The row order of `edge`.
    pub order: RmatOrder,
    /// Edges drawn in all, self-loops and repeats included.
    pub draws: u64,
    /// Draws with both ends equal, dropped.
    pub self_loops: u64,
    /// Draws of an edge already kept, in either direction, dropped.
    pub duplicates: u64,
    /// Redraw rounds the draw took to keep m edges.
    pub rounds: u32,
    /// Vertex ids with at least one edge (the id space keeps isolated ones).
    pub vertices_with_edges: u64,
    /// The largest degree in the written graph.
    pub max_degree: u64,
}

/// Generates an R-MAT benchmark: one symmetric `edge` relation of exactly 2m
/// rows and up to four queries, each with the exact count the oracle
/// computed.
#[derive(Debug)]
pub struct RmatGenerator<'a> {
    target: Target<'a>,
    plan: RmatPlan,
    seed: u32,
    order: RmatOrder,
    /// Already defaulted to all four when the caller gave none.
    queries: Vec<SnapQuery>,
}

impl<'a> RmatGenerator<'a> {
    /// A generator of `plan`'s graph into `target`, drawn from `seed` and
    /// written in `order`. `queries: None` means [`SnapQuery::ALL`].
    pub fn new(
        target: Target<'a>, plan: RmatPlan, seed: u32, order: RmatOrder,
        queries: Option<&[SnapQuery]>,
    ) -> Self {
        Self {
            target,
            plan,
            seed,
            order,
            queries: queries.map_or_else(|| SnapQuery::ALL.to_vec(), <[SnapQuery]>::to_vec),
        }
    }
}

impl Generator for RmatGenerator<'_> {
    type Extras = RmatExtras;

    const KIND: &'static str = "rmat";

    fn target(&self) -> Target<'_> { self.target }

    /// Writes `edge` and returns the requested queries with their counts.
    ///
    /// Deduplication is done over raw ids, before the permutation (a
    /// bijection keeps distinct pairs distinct), so the draw's keys are
    /// dropped as soon as the rows exist. The rows are made in key order,
    /// each key forwards then backwards; `shuffled` then permutes all 2m of
    /// them with the `Shuffle` stream and `sorted` sorts them, so the two
    /// orders hold the same rows.
    fn generate(&self, sink: &mut RelationSink) -> anyhow::Result<Generated<RmatExtras>> {
        let plan = self.plan;
        let draw::Drawn {
            keys,
            draws,
            self_loops,
            duplicates,
            rounds,
        } = draw::draw_edges(&plan, self.seed)?;
        let vertices = plan.vertices() as usize;
        let permutation = draw::permutation(vertices, self.seed);
        let rows = symmetric_rows(&keys, &permutation);
        drop(keys);
        drop(permutation);
        let edges = ordered(rows, self.order, self.seed);
        sink.write(&edge_header(), &edges)?;

        let counts = expected_counts(&edges, &self.queries)?;
        let queries = self
            .queries
            .iter()
            .zip(counts)
            .map(|(&query, count)| QueryDefinition {
                name: query.name().to_string(),
                description: query_description(query).to_string(),
                query: rule(query).to_string(),
                expected: Some(count),
            })
            .collect();
        let (vertices_with_edges, max_degree) = degree_record(&edges, vertices);

        let (a, b, c, d) = (plan.a(), plan.b(), plan.c(), plan.d());
        Ok(Generated {
            description: format!(
                "R-MAT scale {}, edge factor {}, a/b/c/d = {a}/{b}/{c}/{d}, seed {}, {} rows: one \
                 symmetric `edge` relation; queries count walks, not simple paths or cycles",
                plan.scale(),
                plan.edge_factor(),
                self.seed,
                self.order.name()
            ),
            queries,
            extras: RmatExtras {
                scale: plan.scale(),
                edge_factor: plan.edge_factor(),
                a,
                b,
                c,
                d,
                seed: self.seed,
                order: self.order,
                draws,
                self_loops,
                duplicates,
                rounds,
                vertices_with_edges,
                max_degree,
            },
        })
    }
}

/// The 2m rows of the symmetric graph: each key `min << 32 | max`, over raw
/// ids, as `(perm[min], perm[max])` then `(perm[max], perm[min])`, in key
/// order.
fn symmetric_rows(keys: &[u64], permutation: &[usize]) -> Vec<[usize; 2]> {
    let mut rows = Vec::with_capacity(2 * keys.len());
    for &key in keys {
        let u = permutation[(key >> 32) as usize];
        let v = permutation[(key & 0xffff_ffff) as usize];
        rows.push([u, v]);
        rows.push([v, u]);
    }
    rows
}

/// `rows` as a batch in `order`: shuffled by the `Shuffle` stream
/// (Fisher-Yates over whole rows), or sorted by `Tuples::sort`.
fn ordered(mut rows: Vec<[usize; 2]>, order: RmatOrder, seed: u32) -> Tuples {
    if order == RmatOrder::Shuffled {
        draw::stream(seed, draw::RmatStep::Shuffle).shuffle(&mut rows);
    }
    let len = rows.len();
    let mut edges = Tuples::from_flat(2, len, rows.into_flattened());
    if order == RmatOrder::Sorted {
        edges.sort();
    }
    edges
}

/// How many of the `vertices` ids have an edge, and the largest degree. The
/// rows are symmetric, so a vertex's degree is how often it is a row's first
/// value.
fn degree_record(edges: &Tuples, vertices: usize) -> (u64, u64) {
    let mut degrees = vec![0u32; vertices];
    for row in edges.rows() {
        degrees[row[0]] += 1;
    }
    let with_edges = degrees.iter().filter(|&&degree| degree > 0).count();
    let largest = degrees.iter().copied().max().unwrap_or(0);
    (with_edges as u64, u64::from(largest))
}
```

In `kermit-generate/src/generator.rs`, in the `Generator` trait, replace the doc line

```rust
    /// `meta.json`'s `kind` (`"h2o"`, `"snap"`, `"job"`).
```

with

```rust
    /// `meta.json`'s `kind` (`"h2o"`, `"snap"`, `"job"`, `"rmat"`).
```

- [ ] **Step 4: Run them to see them pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib generate_tests` then `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test rmat run_leaves`

Expected: `test result: ok. 2 passed` for the unit tests and `test result: ok. 1 passed` for the integration test.

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/tests/rmat.rs
git commit -m "feat(rmat): RmatGenerator writes the symmetric edge relation and its counts" -- kermit-generate/src/rmat/mod.rs kermit-generate/src/generator.rs kermit-generate/tests/rmat.rs
```

### Task 4.2: The dense-matrix count, reproducibility, order and query subset

**Files:**
- Modify: `kermit-generate/tests/rmat.rs` (append after `run_leaves_the_edge_relation_and_meta`)
- Test: `kermit-generate/tests/rmat.rs`

- [ ] **Step 1: Write the tests**

The dense count shares no code with the oracle or the joins: it builds the 256 × 256 adjacency matrix from the rows read back from Parquet, takes `path3 = 1ᵀA³1`, `triangle = tr(A³)` and `cycle4 = tr(A⁴)` from the matrix product `A²`, and counts `clique4` with a nested ascending loop over adjacent vertices.

Append to `kermit-generate/tests/rmat.rs`:

```rust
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
                    assert!(count > 0, "{query} {} {order:?}: nothing is counted", skew.0);
                }
            }
        }
    }
    assert!(cliques_seen > 0, "no skew has a 4-clique, so clique4 is never exercised");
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
            (e.draws, e.self_loops, e.duplicates, e.rounds, e.vertices_with_edges, e.max_degree)
        };
        assert_eq!(record(&sorted), record(&shuffled), "{}", skew.0);
        for query in SnapQuery::ALL {
            let name = query.name();
            assert_eq!(sorted.expected(name), shuffled.expected(name), "{name} {}", skew.0);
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
```

Fails without: `the_reference_plan_counts_match_a_dense_matrix_count`: the reverse row in `symmetric_rows` (the matrix is then asymmetric and no count matches), `expected_counts` called on a batch other than the one written, or a change to the oracle's definitions (`path3` as `1ᵀA³1`, `triangle` as 6 × triangles, `cycle4` as `tr(A⁴)`, `clique4` as 24 × cliques).
Fails without: `the_same_spec_reproduces_and_another_seed_differs`: the seed reaching the `Edges`, `Permute` or `Shuffle` stream (another seed would give the same rows), or any dependence on a clock, a thread or hash-map order (two runs would differ).
Fails without: `sorted_rows_are_the_shuffled_rows_sorted`: the `Tuples::sort` branch of `ordered` (the rows stay in shuffled order and are not sorted), the `Shuffle` step (the shuffled rows stay in key order, which is not sorted order, so the comparison with the sorted rows fails), or `order` reaching the draw (the draw record would differ).
Fails without: `skew_changes_the_graph_but_not_its_size`: `a`, `b` and `c` reaching `draw_edge` (the three graphs would be equal and the hub check would fail), or the exactly-m rule (a skew would change its relation's size).
Fails without: `a_query_subset_keeps_its_order_and_its_counts`: `RmatGenerator::new`'s `queries` handling (the subset would be all four, or sorted into `SnapQuery::ALL` order).

- [ ] **Step 2: Run them, then prove the count test can fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test rmat`

Expected: `test result: ok. 6 passed`.

Then, to show the dense count is not vacuous, delete the line `rows.push([v, u]);` in `symmetric_rows` (`kermit-generate/src/rmat/mod.rs`) and run `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test rmat the_reference_plan_counts` again. It must fail (the oracle and the dense count both see an asymmetric matrix, and `assert_simple_symmetric` in the first test also fails); the run prints `test result: FAILED`. Restore the file with `git checkout -- kermit-generate/src/rmat/mod.rs` (Task 4.1's commit holds the correct text), and confirm the first command passes again.

- [ ] **Step 3: Implement**

Nothing to implement: the tests above cover Task 4.1's code. Step 2's temporary edit is reverted.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test rmat`

Expected: `test result: ok. 6 passed`, and `git status --short kermit-generate/src/rmat/mod.rs` prints nothing.

- [ ] **Step 5: Commit**

```bash
git commit -m "test(rmat): counts against a dense adjacency matrix, reproducibility, orders and query subsets" -- kermit-generate/tests/rmat.rs
```

### Task 4.3: Golden digests

**Files:**
- Modify: `kermit-generate/tests/rmat.rs` (append after `a_query_subset_keeps_its_order_and_its_counts`)
- Test: `kermit-generate/tests/rmat.rs`

The digests are a regression pin on the generator's bytes. They are not an independent check of its correctness: Task 4.2's dense count is that. A digest taken from the code it pins can only show that the output has not moved, so the developer must (1) take the lines from the printer below, never type or adapt them, (2) run the printer twice and see identical output (determinism), and (3) leave the printer in the file for the next intentional change.

- [ ] **Step 1: Add the digest helper and the printer**

Append to `kermit-generate/tests/rmat.rs`:

```rust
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
/// `cargo test -p kermit-generate --test rmat print_golden_digests -- --ignored --nocapture`,
/// only when the generator's output has changed on purpose.
#[test]
#[ignore = "prints the golden digests; run by hand when the output changes on purpose"]
fn print_golden_digests() {
    for skew in SKEWS {
        for order in RmatOrder::ALL {
            let out = generate(skew, SEED, order, None);
            println!("    (\"{}\", \"{}\", \"{}\"),", skew.0, order.name(), digest(&out.edges));
        }
    }
}
```

- [ ] **Step 2: Run the printer twice**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test rmat print_golden_digests -- --ignored --nocapture`

Expected: six lines between cargo's `running 1 test` and `test result`, in the order uniform shuffled, uniform sorted, mild shuffled, mild sorted, graph500 shuffled, graph500 sorted, each of the form `    ("uniform", "shuffled", "<64 lowercase hex digits>"),`. Run it a second time; the six lines must be identical to the first run's (a difference is a determinism bug in the generator: stop and report it, do not pin it). Keep the first run's six lines for Step 3.

- [ ] **Step 3: Write the golden test**

Append to `kermit-generate/tests/rmat.rs`, replacing the comment line `// the six lines printed in Step 2, unchanged` inside the array with those six lines exactly as printed:

```rust
/// The reference plan's `edge` data under each skew and order (name, order,
/// SHA-256 of the values, see [`digest`]), as `print_golden_digests` prints
/// them.
const GOLDEN: [(&str, &str, &str); 6] = [
    // the six lines printed in Step 2, unchanged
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
```

Fails without: `the_reference_plan_matches_its_golden_digests`: any change to the generator's bytes: a stream number in `RmatStep`, the quadrant thresholds or bit order, the redraw rule, the permutation, the key-order row emission, the `Shuffle` stream's use, or `Tuples::sort` under `sorted`.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate`

Expected: every test passes, `print_golden_digests` is reported `ignored`, and `the_reference_plan_matches_its_golden_digests` is `ok`. Then, to show the pin can fail, change one hexadecimal digit of any `GOLDEN` line, run `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test rmat the_reference_plan_matches` (it must print `test result: FAILED`, naming that skew and order), and restore the line.

- [ ] **Step 5: Commit**

```bash
git commit -m "test(rmat): golden digests of the reference plan under three skews and both orders" -- kermit-generate/tests/rmat.rs
```

## Story 5: The kind, `bench gen rmat` and the example YAML

- **Developer:** intermediate-dev
- **Files:** `kermit/src/kinds/rmat.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`, `benchmarks/rmat-example.yml`, `kermit-bench/tests/spec_hashes.rs`
- **Interfaces:** exposes the `Rmat` kind and `bench gen rmat`; uses `RmatSpec` (S2), `RmatPlan` and `RmatGenerator` (S3, S4)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --test spec_hashes && cargo test -p kermit --bin kermit -- kinds gen materialize'`
- **Review:** light (one line per recipe site; `kinds_agree_across_yaml_cli_and_dispatch` checks the sites agree)

This story wires the R-MAT generator into the generated-benchmark recipe's kind layer. Task 5.1 adds the `Rmat` marker (`kinds/rmat.rs`), registers it in `kinds/mod.rs`, and replaces S2's two placeholder arms in `materialize.rs` (`dispatch`'s "not wired yet" bail and `kind_name`'s `"rmat"` literal) with `regenerate::<Rmat>` and `Rmat::KIND`, so a workspace YAML with `kind: rmat` generates through `bench run`. Task 5.2 adds `GenSubcommand::Rmat` and its `run` arm, the committed `benchmarks/rmat-example.yml`, both marker lists of `kinds_agree_across_yaml_cli_and_dispatch`, and the pins in `kermit-bench/tests/spec_hashes.rs`; those four land together because that one test requires the YAML kinds, the CLI subcommands and the marker kinds to be the same set, and `spec_hashes.rs` requires every committed generator YAML to be pinned. No code here holds a landmine marker. Two small extensions beyond the entry's wording, both inside its **Files** line: `spec_hashes.rs` also gains a `KIND_FORMS` row (its `OMITTED_DEFAULTS` pin must list every kind there, so the names contract's pin needs it) and a `FULLY_POPULATED` row (the file's own header says every kind has one; it pins how `queries` and a non-default probability serialise).

### Task 5.1: The `Rmat` kind and its dispatch

**Files:**
- Create: `kermit/src/kinds/rmat.rs`
- Modify: `kermit/src/kinds/mod.rs:15-26`
- Modify: `kermit/src/materialize.rs:28`, `kermit/src/materialize.rs:298-345` (S2's two placeholder arms), `kermit/src/materialize.rs:349-354` and the end of its `tests` module
- Test: `kermit/src/kinds/rmat.rs`, `kermit/src/materialize.rs`

- [ ] **Step 1: Write the failing tests**

Register the module in `kermit/src/kinds/mod.rs` (the `pub(crate) use` comes with the implementation in Step 3). Replace, in `kermit/src/kinds/mod.rs`:

```rust
mod h2o;
mod job;
mod lubm;
mod snap;
mod watdiv;
```

by, in `kermit/src/kinds/mod.rs`:

```rust
mod h2o;
mod job;
mod lubm;
mod rmat;
mod snap;
mod watdiv;
```

Create `kermit/src/kinds/rmat.rs` holding only its tests for now (Step 3 adds the implementation above them):

```rust
#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_bench::{
            Probability, RmatOrder, SnapQuery, DEFAULT_RMAT_A, DEFAULT_RMAT_B, DEFAULT_RMAT_C,
            DEFAULT_RMAT_EDGE_FACTOR, DEFAULT_RMAT_SEED,
        },
        std::fs,
    };

    /// A valid spec at `scale`: the defaults (Graph500 skew, edge factor 16).
    fn spec(scale: u32) -> RmatSpec {
        RmatSpec {
            scale,
            edge_factor: DEFAULT_RMAT_EDGE_FACTOR,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed: DEFAULT_RMAT_SEED,
            order: RmatOrder::Shuffled,
            queries: None,
        }
    }

    fn ppm(value: u32) -> Probability { Probability::from_ppm(value).expect("a valid probability") }

    /// `rmat-<scale>-<tag>`, as `bench gen h2o` names `h2o-<scale>-<tag>`. The
    /// skew, the seed and the order go to `meta.json`, not the name.
    #[test]
    fn bench_name_is_scale_and_tag() {
        assert_eq!(Rmat::bench_name(&spec(10), "dev").unwrap(), "rmat-10-dev");
        assert_eq!(Rmat::bench_name(&spec(24), "a-b").unwrap(), "rmat-24-a-b");
        let skewed = RmatSpec {
            seed: 9,
            order: RmatOrder::Sorted,
            a: ppm(250_000),
            b: ppm(250_000),
            c: ppm(250_000),
            ..spec(10)
        };
        assert_eq!(Rmat::bench_name(&skewed, "dev").unwrap(), "rmat-10-dev");
    }

    /// The preflight is the plan of the spec: its vertex and edge counts are
    /// the spec's `2^scale` and `edge_factor * 2^scale`.
    #[test]
    fn preflight_builds_the_plan_of_a_valid_spec() {
        let plan = Rmat::preflight(&spec(10), NoTools {}).unwrap();
        assert_eq!(plan.vertices(), 1024);
        assert_eq!(plan.edges(), 16_384);
        let plan = Rmat::preflight(&RmatSpec { edge_factor: 3, ..spec(6) }, NoTools {}).unwrap();
        assert_eq!(plan.vertices(), 64);
        assert_eq!(plan.edges(), 192);
    }

    /// An invalid spec is refused by the preflight with `RmatSpec::validate`'s
    /// message: a scale outside 1..=26, probabilities summing above 1 (a
    /// negative `d`), and more edges than half the vertex pairs.
    #[test]
    fn preflight_refuses_an_invalid_spec_with_its_message() {
        let err = Rmat::preflight(&spec(27), NoTools {}).unwrap_err();
        assert!(
            format!("{err:#}").contains("rmat generator scale 27 is outside 1..=26"),
            "{err:#}"
        );

        let over_one = RmatSpec { a: ppm(500_000), b: ppm(300_000), c: ppm(300_000), ..spec(10) };
        let err = Rmat::preflight(&over_one, NoTools {}).unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains("rmat generator d = "), "{message}");
        assert!(message.contains("must each be at least 0.000001"), "{message}");

        let too_dense = RmatSpec { edge_factor: 8, ..spec(4) };
        let err = Rmat::preflight(&too_dense, NoTools {}).unwrap_err();
        assert!(
            format!("{err:#}").contains(
                "rmat generator wants 128 edges, more than half of the 120 vertex pairs at scale 4"
            ),
            "{err:#}"
        );
    }

    /// `generate` writes the one `edge` relation and only the selected
    /// queries, and reports both counts in `bench gen`'s summary.
    #[test]
    fn generate_writes_one_relation_and_the_selected_queries() {
        let parent = tempfile::tempdir().unwrap();
        let dir = parent.path().join("rmat-6-t");
        fs::create_dir_all(&dir).unwrap();
        let subset = RmatSpec {
            edge_factor: 2,
            queries: Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]),
            ..spec(6)
        };
        let plan = Rmat::preflight(&subset, NoTools {}).unwrap();
        let summary = Rmat::generate(&subset, &plan, Target {
            out_dir: &dir,
            bench_name: "rmat-6-t",
            tag: "t",
            spec_hash: None,
        })
        .unwrap();
        assert_eq!(summary, "relations=1, queries=2");
        assert!(dir.join("edge.parquet").is_file());
        assert!(dir.join("meta.json").is_file());
    }
}
```

Add `kind_name`'s and `dispatch`'s tests to `kermit/src/materialize.rs`. First its test imports. Replace, in `kermit/src/materialize.rs`:

```rust
        kermit_bench::{
            H2oOrder, H2oSpec, JobSpec, LubmSpec, QueryDefinition, RelationSource, WatdivSpec,
            WatdivStressSpec,
        },
```

by, in `kermit/src/materialize.rs`:

```rust
        kermit_bench::{
            H2oOrder, H2oSpec, JobSpec, LubmSpec, QueryDefinition, RelationSource, RmatOrder,
            RmatSpec, SnapQuery, WatdivSpec, WatdivStressSpec, DEFAULT_RMAT_A, DEFAULT_RMAT_B,
            DEFAULT_RMAT_C,
        },
```

Then the tests. Replace, in `kermit/src/materialize.rs`, the last test of the module and the module's closing brace:

```rust
    fn kind_name_is_the_kinds_name() {
        let spec: GeneratorSpec = testing::spec().into();
        assert_eq!(kind_name(&spec), H2o::KIND);
    }
}
```

by, in `kermit/src/materialize.rs`:

```rust
    fn kind_name_is_the_kinds_name() {
        let spec: GeneratorSpec = testing::spec().into();
        assert_eq!(kind_name(&spec), H2o::KIND);
    }

    /// A scale-4, edge-factor-2 R-MAT spec (32 edges of the 120 vertex pairs)
    /// with two of the four queries: small enough to generate in a unit test.
    fn rmat_spec(seed: u32, order: RmatOrder) -> GeneratorSpec {
        GeneratorSpec::Rmat(RmatSpec {
            scale: 4,
            edge_factor: 2,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed,
            order,
            queries: Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]),
        })
    }

    /// `kind_name` is `Rmat::KIND` for an R-MAT spec: the YAML's `kind`.
    #[test]
    fn kind_name_of_an_rmat_spec_is_rmat() {
        let spec = rmat_spec(1, RmatOrder::Shuffled);
        assert_eq!(kind_name(&spec), "rmat");
        assert_eq!(kind_name(&spec), <Rmat as BenchmarkKind>::KIND);
    }

    /// `kind: rmat` through `materialize`: a miss generates the `edge`
    /// relation and the selected queries, each with a count, a hit reuses the
    /// cache, another seed is `SpecDrift`, and `--force` wipes the cache and
    /// regenerates.
    #[test]
    fn rmat_cache_misses_hits_drifts_and_regenerates() {
        fn definition(spec: GeneratorSpec) -> BenchmarkDefinition {
            BenchmarkDefinition {
                name: "rmat-cache".to_string(),
                description: "x".to_string(),
                relations: vec![],
                queries: vec![],
                generator: Some(spec),
            }
        }

        let root = tempfile::tempdir().unwrap();
        let subdir = root.path().join("rmat-cache");
        let meta_path = subdir.join("meta.json");
        let read_meta = || -> serde_json::Value {
            serde_json::from_str(&fs::read_to_string(&meta_path).unwrap()).unwrap()
        };
        let base = rmat_spec(1, RmatOrder::Shuffled);

        // A miss generates one relation and the two selected queries.
        let first = materialize(definition(base.clone()), root.path(), false).unwrap();
        let names: Vec<&str> = first.relations.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["edge"]);
        let mut queries: Vec<&str> = first.queries.iter().map(|q| q.name.as_str()).collect();
        queries.sort_unstable();
        assert_eq!(queries, ["clique4", "triangle"]);
        assert!(
            first.queries.iter().all(|q| q.expected.is_some()),
            "every R-MAT query carries its exact count"
        );
        let meta = read_meta();
        assert_eq!(meta["kind"], "rmat");
        assert_eq!(meta["spec_hash"], base.spec_hash());
        assert_eq!(meta["scale"], 4);
        assert_eq!(meta["seed"], 1);
        assert_eq!(meta["order"], "shuffled");

        // A marker in the cache, and `meta.json` as it stands.
        let marker = subdir.join("planted.marker");
        fs::write(&marker, "planted").unwrap();
        let meta_bytes = fs::read(&meta_path).unwrap();
        let meta_modified = fs::metadata(&meta_path).unwrap().modified().unwrap();

        // The same spec is a hit: the cache is loaded and nothing is written.
        let hit = materialize(definition(base.clone()), root.path(), false).unwrap();
        assert_eq!(hit.relations.len(), 1);
        assert_eq!(hit.queries.len(), 2);
        assert_eq!(
            fs::metadata(&meta_path).unwrap().modified().unwrap(),
            meta_modified,
            "a hit regenerated the cache: meta.json was rewritten"
        );
        assert_eq!(fs::read(&meta_path).unwrap(), meta_bytes);
        assert!(marker.exists(), "a hit must not touch the cache");

        // Another seed is drift, and drift without --force deletes nothing.
        let drifted = rmat_spec(2, RmatOrder::Shuffled);
        match materialize(definition(drifted.clone()), root.path(), false).unwrap_err() {
            | BenchError::SpecDrift {
                name,
                expected_hash,
                actual_hash,
                ..
            } => {
                assert_eq!(name, "rmat-cache");
                assert_eq!(expected_hash, drifted.spec_hash());
                assert_eq!(actual_hash, base.spec_hash());
            },
            | other => panic!("expected SpecDrift, got {other:?}"),
        }
        assert!(
            marker.exists(),
            "drift without --force must not delete the cache"
        );
        assert_eq!(fs::read(&meta_path).unwrap(), meta_bytes);

        // --force wipes the cache and regenerates under the new spec. This
        // one also changes the order, so that `meta.json` shows both fields
        // of the spec reaching the generator.
        let forced_spec = rmat_spec(2, RmatOrder::Sorted);
        let forced = materialize(definition(forced_spec.clone()), root.path(), true).unwrap();
        assert!(!marker.exists(), "--force must wipe the old cache");
        assert_eq!(forced.relations.len(), 1);
        assert_eq!(forced.queries.len(), 2);
        let meta = read_meta();
        assert_eq!(meta["spec_hash"], forced_spec.spec_hash());
        assert_eq!(meta["seed"], 2);
        assert_eq!(meta["order"], "sorted");
    }
}
```

Fails without: `bench_name_is_scale_and_tag`: `bench_name`'s `rmat-{scale}-{tag}` format (naming it after `edge_factor` or the seed makes the first assertion, or the skewed one, fail).
Fails without: `preflight_builds_the_plan_of_a_valid_spec`: `preflight`'s `RmatPlan::from_spec(spec)` (a plan of another spec, such as a fixed one, gives other vertex and edge counts).
Fails without: `preflight_refuses_an_invalid_spec_with_its_message`: `preflight`'s call to `RmatPlan::from_spec` (replaced by `Ok(..)` of a plan built without validation, the three invalid specs pass or panic instead of returning their messages).
Fails without: `generate_writes_one_relation_and_the_selected_queries`: `generate`'s `spec.queries.as_deref()` (passing `None` writes all four queries, so the summary reads `queries=4`).
Fails without: `rmat_cache_misses_hits_drifts_and_regenerates`: the `GeneratorSpec::Rmat` arm of `dispatch` (S2's placeholder returns "not wired yet", so the first `materialize` is an error), and `regenerate::<Rmat>`'s passing the spec's `seed` and `order` through `generate` (`meta["seed"]` and `meta["order"]` would keep the old values after `--force`).
Fails without: `kind_name_of_an_rmat_spec_is_rmat`: `kind_name`'s `Rmat::KIND` arm (any other literal differs from `"rmat"`).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- kinds::rmat materialize::tests::rmat_cache materialize::tests::kind_name_of_an_rmat`

Expected: the binary's tests do not compile: `error[E0433]: failed to resolve: use of undeclared type `Rmat`` (and `cannot find type `RmatSpec` in this scope`) in `kermit/src/kinds/rmat.rs`, and the same for `Rmat` in `kermit/src/materialize.rs`'s tests.

- [ ] **Step 3: Implement**

Put the kind above the tests in `kermit/src/kinds/rmat.rs`:

```rust
//! The R-MAT synthetic graphs (`kind: rmat`): its benchmark name, its
//! preflight (the plan of its spec) and its generation through
//! [`kermit_generate::rmat::RmatGenerator`].

use {
    super::{BenchmarkKind, NoTools},
    kermit_bench::RmatSpec,
    kermit_generate::rmat::{RmatGenerator, RmatPlan},
    kermit_rdf::generator::Target,
};

/// The R-MAT kind. It needs no external tool: nothing is downloaded.
pub(crate) struct Rmat;

impl BenchmarkKind for Rmat {
    type Ready = RmatPlan;
    type Spec = RmatSpec;
    type Tools = NoTools;

    const KIND: &'static str = "rmat";

    /// `rmat-<scale>-<tag>`, as `bench gen h2o` names `h2o-<scale>-<tag>`.
    /// The skew, the seed and the order go to `meta.json`, not the name.
    fn bench_name(spec: &RmatSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("rmat-{}-{tag}", spec.scale))
    }

    /// The plan of the spec, which is an error for a spec that
    /// `RmatSpec::validate` refuses. It creates and deletes no file.
    fn preflight(spec: &RmatSpec, _tools: NoTools) -> anyhow::Result<RmatPlan> {
        RmatPlan::from_spec(spec)
    }

    fn generate(spec: &RmatSpec, plan: &RmatPlan, target: Target<'_>) -> anyhow::Result<String> {
        let generator = RmatGenerator::new(
            target,
            *plan,
            spec.seed,
            spec.order,
            spec.queries.as_deref(),
        );
        let meta = kermit_generate::run(&generator)?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}

```

(the `#[cfg(test)] mod tests` from Step 1 follows, unchanged.)

Re-export the marker. Replace, in `kermit/src/kinds/mod.rs`:

```rust
pub(crate) use {
    h2o::H2o,
    job::Job,
    lubm::{Lubm, LubmTools},
    snap::Snap,
    watdiv::{Watdiv, WatdivBasic, WatdivTools},
};
```

by, in `kermit/src/kinds/mod.rs`:

```rust
pub(crate) use {
    h2o::H2o,
    job::Job,
    lubm::{Lubm, LubmTools},
    rmat::Rmat,
    snap::Snap,
    watdiv::{Watdiv, WatdivBasic, WatdivTools},
};
```

Replace S2's placeholder arms in `kermit/src/materialize.rs`. The imports, replace:

```rust
    crate::kinds::{tools_from_env, BenchmarkKind, H2o, Job, Lubm, Snap, Watdiv, WatdivBasic},
```

by, in `kermit/src/materialize.rs`:

```rust
    crate::kinds::{
        tools_from_env, BenchmarkKind, H2o, Job, Lubm, Rmat, Snap, Watdiv, WatdivBasic,
    },
```

`dispatch`'s placeholder comment and arm (S2 added it after the `Job` arm; if rustfmt laid it out on several lines, it is the one arm naming `GeneratorSpec::Rmat`). Replace, in `kermit/src/materialize.rs`:

```rust
        // Placeholder: Story 5 replaces this arm with `regenerate::<Rmat>`.
        | GeneratorSpec::Rmat(_) => anyhow::bail!("the rmat generator is not wired yet"),
```

by, in `kermit/src/materialize.rs`:

```rust
        | GeneratorSpec::Rmat(spec) => {
            regenerate::<Rmat>(spec, clear, bench_name, out_dir, spec_hash)
        },
```

`kind_name`'s placeholder comment and arm. Replace, in `kermit/src/materialize.rs`:

```rust
        // Placeholder: Story 5 replaces this arm with `Rmat::KIND`.
        | GeneratorSpec::Rmat(_) => "rmat",
```

by, in `kermit/src/materialize.rs`:

```rust
        | GeneratorSpec::Rmat(_) => Rmat::KIND,
```

Then run `direnv exec . cargo fmt --all` (the arm layouts above are rustfmt's, but the dev shell's rustfmt decides).

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- kinds::rmat materialize::tests::rmat_cache materialize::tests::kind_name_of_an_rmat`

Expected: `test result: ok. 6 passed; 0 failed` (four in `kinds::rmat::tests`, `materialize::tests::rmat_cache_misses_hits_drifts_and_regenerates` and `materialize::tests::kind_name_of_an_rmat_spec_is_rmat`).

Then the story gates' lint on the binary: `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit --all-targets -- -D warnings` prints no warning (the `Rmat` marker is used by `materialize.rs`, so no dead-code lint).

- [ ] **Step 5: Commit**

```bash
git add -N kermit/src/kinds/rmat.rs
git commit -m "feat(kermit): the rmat kind and its materialize dispatch" -- kermit/src/kinds/rmat.rs kermit/src/kinds/mod.rs kermit/src/materialize.rs
```

### Task 5.2: `bench gen rmat`, the example YAML and the spec pins

**Files:**
- Modify: `kermit/src/bench/gen.rs:12-17`, `kermit/src/bench/gen.rs:125-137`, `kermit/src/bench/gen.rs:171-184`, and its `tests` module (after the H2O flags test, `parse_gen`'s match, `required_flags_parse_as_required_yaml_keys`)
- Modify: `kermit/src/kinds/mod.rs:198`, `kermit/src/kinds/mod.rs:268-277`, `kermit/src/kinds/mod.rs:339-343` (the tests' use list, marker list and tool table)
- Create: `benchmarks/rmat-example.yml`
- Modify: `kermit-bench/tests/spec_hashes.rs:19-21` (the count and its doc), the `COMMITTED`, `OMITTED_DEFAULTS`, `FULLY_POPULATED_HASHES`, `KIND_FORMS` and `FULLY_POPULATED` tables
- Test: `kermit/src/bench/gen.rs`, `kermit/src/kinds/mod.rs`, `kermit-bench/tests/spec_hashes.rs`

- [ ] **Step 1: Write the failing tests**

The marker lists of `kinds_agree_across_yaml_cli_and_dispatch` and `tool_flags_name_their_environment_variables`. Replace, in `kermit/src/kinds/mod.rs`:

```rust
        super::{BenchmarkKind, H2o, Job, Lubm, Snap, Watdiv, WatdivBasic},
```

by, in `kermit/src/kinds/mod.rs`:

```rust
        super::{BenchmarkKind, H2o, Job, Lubm, Rmat, Snap, Watdiv, WatdivBasic},
```

Replace, in `kermit/src/kinds/mod.rs`:

```rust
            H2o::KIND,
            Snap::KIND,
            Job::KIND,
            Lubm::KIND,
            Watdiv::KIND,
            WatdivBasic::KIND,
        ]
```

by, in `kermit/src/kinds/mod.rs`:

```rust
            H2o::KIND,
            Snap::KIND,
            Job::KIND,
            Lubm::KIND,
            Rmat::KIND,
            Watdiv::KIND,
            WatdivBasic::KIND,
        ]
```

Replace, in `kermit/src/kinds/mod.rs`:

```rust
        assert_eq!(tool_env::<H2o>(), table(&[]));
        assert_eq!(tool_env::<Snap>(), table(&[]));
        assert_eq!(tool_env::<Job>(), table(&[]));
```

by, in `kermit/src/kinds/mod.rs`:

```rust
        assert_eq!(tool_env::<H2o>(), table(&[]));
        assert_eq!(tool_env::<Snap>(), table(&[]));
        assert_eq!(tool_env::<Job>(), table(&[]));
        assert_eq!(tool_env::<Rmat>(), table(&[]));
```

The CLI's tests, in `kermit/src/bench/gen.rs`. First the flags test: insert it before `parse_gen`'s doc comment (the `fn` line below it stays). Replace, in `kermit/src/bench/gen.rs`:

```rust
    /// Parses `bench gen <args>` (the kind first, its `--tag` among the
    /// flags) and returns the spec the subcommand carries, as the YAML
    /// `generator:` block would spell it.
```

by, in `kermit/src/bench/gen.rs`:

```rust
    /// `--scale` is required and capped at `RMAT_MAX_SCALE`; every other flag
    /// defaults to the YAML default; a flag that is given reaches the spec;
    /// and a value outside any range, a probability that is not a number or
    /// not a whole number of millionths, and a name outside an enum are all
    /// refused at parse time, before the handler runs.
    #[test]
    fn rmat_flags_default_and_enforce_the_range() {
        use kermit_bench::{
            Probability, RmatOrder, RmatSpec, SnapQuery, DEFAULT_RMAT_A, DEFAULT_RMAT_B,
            DEFAULT_RMAT_C, DEFAULT_RMAT_EDGE_FACTOR, DEFAULT_RMAT_SEED,
        };

        let parse = |extra: &[&str]| {
            let mut argv = vec!["kermit", "bench", "gen", "rmat", "--tag", "t"];
            argv.extend_from_slice(extra);
            Cli::try_parse_from(argv)
        };
        let spec_of = |extra: &[&str]| -> RmatSpec {
            let cli = parse(extra).unwrap_or_else(|e| panic!("{extra:?} did not parse: {e}"));
            let Commands::Bench {
                subcommand:
                    BenchSubcommand::Gen {
                        subcommand:
                            GenSubcommand::Rmat {
                                spec, ..
                            },
                    },
                ..
            } = cli.command
            else {
                panic!("not a `bench gen rmat` command");
            };
            spec
        };

        assert_eq!(spec_of(&["--scale", "10"]), RmatSpec {
            scale: 10,
            edge_factor: DEFAULT_RMAT_EDGE_FACTOR,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed: DEFAULT_RMAT_SEED,
            order: RmatOrder::Shuffled,
            queries: None,
        });
        let ppm = |value| Probability::from_ppm(value).unwrap();
        assert_eq!(
            spec_of(&[
                "--scale",
                "26",
                "--edge-factor",
                "1",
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
                "clique4,triangle",
            ]),
            RmatSpec {
                scale: 26,
                edge_factor: 1,
                a: ppm(450_000),
                b: ppm(220_000),
                c: ppm(220_000),
                seed: 7,
                order: RmatOrder::Sorted,
                queries: Some(vec![SnapQuery::Clique4, SnapQuery::Triangle]),
            }
        );

        // The messages name the flag and the value; the probability's own
        // message is clap's `invalid value` text.
        let refused = |extra: &[&str]| -> String {
            let Err(error) = parse(extra) else {
                panic!("{extra:?} was accepted");
            };
            error.to_string()
        };
        let message = refused(&["--scale", "27"]);
        assert!(message.contains("--scale") && message.contains("27"), "{message}");
        let message = refused(&["--scale", "0"]);
        assert!(message.contains("--scale") && message.contains('0'), "{message}");
        let message = refused(&["--scale", "10", "--edge-factor", "0"]);
        assert!(message.contains("--edge-factor"), "{message}");
        let message = refused(&["--scale", "10", "--a", "0.1234567"]);
        assert!(
            message.contains("--a")
                && message.contains("0.1234567")
                && message.contains("whole number of millionths"),
            "{message}"
        );
        let message = refused(&["--scale", "10", "--b", "1.5"]);
        assert!(message.contains("outside [0, 1]"), "{message}");
        let message = refused(&["--scale", "10", "--c", "lots"]);
        assert!(message.contains("is not a number"), "{message}");

        let rejected: &[&[&str]] = &[
            // no scale at all
            &[],
            // an order outside the enum, or spelled in another case
            &["--scale", "10", "--order", "random"],
            &["--scale", "10", "--order", "Sorted"],
            // a query outside the enum
            &["--scale", "10", "--queries", "triangle,pentagon"],
        ];
        for args in rejected {
            assert!(parse(args).is_err(), "{args:?} should be rejected");
        }
    }

    /// Parses `bench gen <args>` (the kind first, its `--tag` among the
    /// flags) and returns the spec the subcommand carries, as the YAML
    /// `generator:` block would spell it.
```

`parse_gen`'s match must name the new variant (it is exhaustive). Replace, in `kermit/src/bench/gen.rs`:

```rust
            | GenSubcommand::H2o {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Job {
                spec, ..
            } => spec.into(),
```

by, in `kermit/src/bench/gen.rs`:

```rust
            | GenSubcommand::H2o {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Rmat {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Job {
                spec, ..
            } => spec.into(),
```

The required-flags/YAML comparison gets two R-MAT cases and a non-vacuity check. Replace, in `kermit/src/bench/gen.rs`:

```rust
            (
                vec!["job", "--template", "6", "--tag", "t"],
                "kind: job\ntemplate: 6\n".to_string(),
            ),
```

by, in `kermit/src/bench/gen.rs`:

```rust
            (
                vec!["rmat", "--scale", "10", "--tag", "t"],
                "kind: rmat\nscale: 10\n".to_string(),
            ),
            (
                vec![
                    "rmat",
                    "--scale",
                    "11",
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
                    "clique4,triangle",
                    "--tag",
                    "t",
                ],
                "kind: rmat\nscale: 11\nedge_factor: 8\na: 0.45\nb: 0.22\nc: 0.22\nseed: 7\n\
                 order: sorted\nqueries: [clique4, triangle]\n"
                    .to_string(),
            ),
            (
                vec!["job", "--template", "6", "--tag", "t"],
                "kind: job\ntemplate: 6\n".to_string(),
            ),
```

Replace, in `kermit/src/bench/gen.rs`:

```rust
        assert_ne!(
            parse_gen(&["job", "--template", "6", "--tag", "t"]),
            parse_gen(&["job", "--template", "7", "--tag", "t"])
        );
```

by, in `kermit/src/bench/gen.rs`:

```rust
        assert_ne!(
            parse_gen(&["job", "--template", "6", "--tag", "t"]),
            parse_gen(&["job", "--template", "7", "--tag", "t"])
        );
        assert_ne!(
            parse_gen(&["rmat", "--scale", "10", "--tag", "t"]),
            parse_gen(&["rmat", "--scale", "10", "--seed", "2", "--tag", "t"])
        );
```

The pins, in `kermit-bench/tests/spec_hashes.rs`. The count and its doc. Replace, in `kermit-bench/tests/spec_hashes.rs`:

```rust
/// The `benchmarks/*.yml` files that carry a `generator:` block: 33 JOB
/// templates, two each of H2O, SNAP, LUBM and WatDiv, and `watdiv-basic`.
const COMMITTED_SPEC_COUNT: usize = 42;
```

by, in `kermit-bench/tests/spec_hashes.rs`:

```rust
/// The `benchmarks/*.yml` files that carry a `generator:` block: 33 JOB
/// templates, two each of H2O, SNAP, LUBM and WatDiv, `watdiv-basic` and
/// `rmat-example`.
const COMMITTED_SPEC_COUNT: usize = 43;
```

The bare, default-written and changed forms of the `rmat` kind. Replace, in `kermit-bench/tests/spec_hashes.rs`:

```rust
    KindForms {
        kind: "job",
        omitted: "kind: job\ntemplate: 6\n",
        written: "kind: job\ntemplate: 6\n",
        changed: None,
    },
];
```

by, in `kermit-bench/tests/spec_hashes.rs`:

```rust
    KindForms {
        kind: "job",
        omitted: "kind: job\ntemplate: 6\n",
        written: "kind: job\ntemplate: 6\n",
        changed: None,
    },
    KindForms {
        kind: "rmat",
        omitted: "kind: rmat\nscale: 10\n",
        written: "kind: rmat\nscale: 10\nedge_factor: 16\na: 0.57\nb: 0.19\nc: 0.19\nseed: 1\n\
                  order: shuffled\n",
        changed: Some("kind: rmat\nscale: 10\nseed: 2\n"),
    },
];
```

The fully-populated form (every optional key present and non-default). Replace, in `kermit-bench/tests/spec_hashes.rs`:

```rust
    (
        "h2o",
        "kind: h2o\nscale: 10000001\nseed: 109\norder: sorted\n",
    ),
];
```

by, in `kermit-bench/tests/spec_hashes.rs`:

```rust
    (
        "h2o",
        "kind: h2o\nscale: 10000001\nseed: 109\norder: sorted\n",
    ),
    (
        "rmat",
        "kind: rmat\nscale: 11\nedge_factor: 8\na: 0.45\nb: 0.22\nc: 0.22\nseed: 7\norder: \
         sorted\nqueries: [clique4, triangle]\n",
    ),
];
```

The hash tables get their three new entries in Step 3, from the printer. With these edits and no YAML, no CLI subcommand and no pin yet, the tests are red.

Fails without: `rmat_flags_default_and_enforce_the_range`: the `GenSubcommand::Rmat` variant's `#[command(flatten)] spec: kermit_bench::RmatSpec` (removed, `bench gen rmat` is not a subcommand and every `parse` errors), and S2's `Probability` `FromStr` and range attributes (a clap default or range that differs from the YAML's makes the first `assert_eq!` or a `refused` message fail).
Fails without: `required_flags_parse_as_required_yaml_keys`: the flags' clap defaults equalling serde's (an `--edge-factor` default of 8, or a missing `--order` default, makes `parse_gen` of the bare command differ from the bare YAML), and `--queries`' comma delimiter (the second case's `clique4,triangle` parses as one bad value).
Fails without: `kinds_agree_across_yaml_cli_and_dispatch`: any one of the `Rmat::KIND` marker entry, `GenSubcommand::Rmat`, or `benchmarks/rmat-example.yml` (the three sets then differ), and `materialize::kind_name`'s `Rmat::KIND` arm (the YAML's `kind` and `kind_name` of its spec differ).
Fails without: `tool_flags_name_their_environment_variables`: `Tools = NoTools` on `Rmat` (a tool flag with no environment variable, or one at all, differs from the empty table).
Fails without: `committed_specs_keep_their_hashes`: the `rmat-example.yml` entry in `COMMITTED` (the file is unpinned) and `COMMITTED_SPEC_COUNT` of 43 (the count of YAMLs with a generator block).
Fails without: `omitted_defaults_hash_as_written_defaults`: the `rmat` `KindForms` row's serde defaults in S2's `RmatSpec` (a default other than 16, 0.57, 0.19, 0.19, 1 or `shuffled` makes the omitted and written forms differ), and the `changed` form moving the hash (a `seed` not serialised leaves it equal).
Fails without: `fully_populated_forms_keep_their_hashes`: `queries` and the non-default probabilities reaching the serialised spec (a spec that skips them gives a hash other than the pinned one).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes`

Expected: `committed_specs_keep_their_hashes` fails with `the number of committed generator specs changed: add or remove it in the pin` (left 42, right 43), `omitted_defaults_hash_as_written_defaults` with `the pin holds 6 kinds, not 7: regenerate it with `print_committed_spec_hashes``, and `fully_populated_forms_keep_their_hashes` with `the pin holds 5 forms, not 6: regenerate it with `print_committed_spec_hashes``.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- kinds gen`

Expected: the binary's tests do not compile: `error[E0599]: no variant or associated item named `Rmat` found for enum `GenSubcommand``.

- [ ] **Step 3: Implement**

The subcommand. Replace, in `kermit/src/bench/gen.rs`:

```rust
        kinds::{
            BenchmarkKind, H2o, Job, Lubm, LubmTools, NoTools, Snap, Watdiv, WatdivBasic,
            WatdivTools,
        },
```

by, in `kermit/src/bench/gen.rs`:

```rust
        kinds::{
            BenchmarkKind, H2o, Job, Lubm, LubmTools, NoTools, Rmat, Snap, Watdiv, WatdivBasic,
            WatdivTools,
        },
```

Replace, in `kermit/src/bench/gen.rs`:

```rust
    /// Generate one Join Order Benchmark template on the fly (needs DuckDB)
    Job {
```

by, in `kermit/src/bench/gen.rs`:

```rust
    /// Generate a reproducible R-MAT synthetic graph benchmark
    Rmat {
        #[command(flatten)]
        spec: kermit_bench::RmatSpec,

        #[command(flatten)]
        tools: NoTools,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate one Join Order Benchmark template on the fly (needs DuckDB)
    Job {
```

Its `run` arm. Replace, in `kermit/src/bench/gen.rs`:

```rust
        } => gen::<H2o>(spec, tools, target),
```

by, in `kermit/src/bench/gen.rs`:

```rust
        } => gen::<H2o>(spec, tools, target),

        | GenSubcommand::Rmat {
            spec,
            tools,
            target,
        } => gen::<Rmat>(spec, tools, target),
```

The committed example. Create `benchmarks/rmat-example.yml`:

```yaml
name: rmat-example
description: "R-MAT scale 10 (1,024 vertices, 32,768 edge rows once symmetrised) with Graph500 skew (a = 0.57, b = c = 0.19) and shuffled rows: the triangle and clique4 queries over one symmetric edge relation, with exact walk-semantics counts."
generator:
  kind: rmat
  scale: 10
  queries: [triangle, clique4]
```

The pins. Run the printer, which reads the new YAML and the new forms:

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes -- --ignored --nocapture print_committed_spec_hashes
```

It prints the three tables. Copy exactly three lines from its output into `kermit-bench/tests/spec_hashes.rs`, each with the hash the printer shows:

- the `("rmat-example.yml", "<64 hex digits>"),` entry, as a tuple in the file's multi-line layout, into `COMMITTED` between `lubm-reference.yml` and `snap-amazon.yml`;
- the `("rmat", "<64 hex digits>"),` entry printed under `OMITTED_DEFAULTS`, after the `"job"` entry;
- the `("rmat", "<64 hex digits>"),` entry printed under `FULLY_POPULATED_HASHES`, after the `"h2o"` entry.

Every other line the printer prints must equal the one already in the file; if one differs, an earlier story moved a hash, so stop and report it. Never type a hash that the printer did not print. Then run `direnv exec . cargo fmt --all`.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes`

Expected: `test result: ok. 3 passed; 0 failed; 1 ignored`.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- kinds gen materialize`

Expected: `test result: ok.` with `0 failed`, including `kinds::tests::kinds_agree_across_yaml_cli_and_dispatch`, `kinds::tests::tool_flags_name_their_environment_variables`, `bench::gen::tests::rmat_flags_default_and_enforce_the_range` and `bench::gen::tests::required_flags_parse_as_required_yaml_keys`.

Then `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo clippy -p kermit -p kermit-bench --all-targets -- -D warnings'` prints no warning.

- [ ] **Step 5: Commit**

```bash
git add -N benchmarks/rmat-example.yml
git commit -m "feat(kermit): bench gen rmat, the rmat-example benchmark and its spec pins" -- kermit/src/bench/gen.rs kermit/src/kinds/mod.rs benchmarks/rmat-example.yml kermit-bench/tests/spec_hashes.rs
```

## Story 6: End-to-end and CLI tests

- **Developer:** intermediate-dev
- **Files:** `kermit/tests/rmat_generate.rs`, `kermit/tests/cli_rmat_gen.rs`
- **Interfaces:** none exposed; uses `RmatGenerator`, `RmatPlan` (S3, S4), `bench gen rmat` (S5), `common::generated::{bench_dir, assert_every_cell_answers_expected}`
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test rmat_generate --test cli_rmat_gen`
- **Review:** deep

This story adds the two integration test files the R-MAT kind needs and changes no source. `kermit/tests/rmat_generate.rs` generates scale-8, edge-factor-4 fixtures with `kermit_generate::run` into `bench_dir(…)` (the three skews of spec § Grid, uniform 0.25 / 0.25 / 0.25, mild 0.45 / 0.22 / 0.22 and Graph500 0.57 / 0.19 / 0.19, shuffled, plus Graph500 sorted), then runs `assert_every_cell_answers_expected` on each, so every query is verified against the generator's own `expected` on every `Execution` cell under every optimiser. Around that hook it pins what the generator promises independently of the oracle that wrote `expected`: exactly 2m symmetric, loop-free, repeat-free rows; the row order the spec asked for; `meta.json`'s degree record against a re-reading of the rows; and the `6 ×` / `24 ×` divisibility of the triangle and clique4 walk counts. `kermit/tests/cli_rmat_gen.rs` drives `bench gen rmat` through the binary under a scratch `XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME`: the cache layout and summary line, that the flags' defaults and a YAML with only `scale` produce one and the same cache, exit 1 with `RmatSpec::validate`'s message for a spec that parses but is invalid, and exit 2 for what clap's value parsers refuse. Nothing needs an external tool, so nothing skips except on a non-Linux host (`dirs` honours `XDG_CACHE_HOME` only on Linux). No code here holds a landmine marker.

### Task 6.1: `rmat_generate.rs`, the generated fixtures on every cell

**Files:**
- Create: `kermit/tests/rmat_generate.rs`
- Test: `kermit/tests/rmat_generate.rs`

- [ ] **Step 1: Write the failing test**

The file needs `benchmarks/rmat-example.yml` (S5), `RmatGenerator` and `RmatPlan` (S3, S4), and the `rmat` subcommand's kind through `bench probe` (S5), all of which earlier stories have landed, so the red here is the assertion each test makes about them (see the `Fails without` lines). Create `kermit/tests/rmat_generate.rs`:

```rust
//! End-to-end R-MAT check (D2, D4): the reference plan goes through
//! `kermit_generate::run` into a cache directory under each of three skews
//! (and, for Graph500's, both row orders), then the shared hook
//! (`common/generated.rs`) runs `bench probe -i all -a all` over it under every
//! optimiser, and every query on every cell must return the count the
//! generator recorded as `expected`.
//!
//! It lives in the `kermit` crate for the reason `h2o_generate.rs` does: only
//! this crate has both the generator and the binary the hook runs. R-MAT has
//! no floor on `scale` (H2O's 1e7 stops any small `bench gen h2o`), so the data
//! could come from `bench gen rmat`; `kermit_generate::run` is called directly
//! so that the test names the plan, the seed and the order it generates.
//!
//! # The reference plan
//!
//! Scale 8, edge factor 4, seed 1: n = 256 vertices, m = 1,024 distinct
//! undirected edges, so 2,048 `edge` rows under every skew (D2). The expected
//! counts are the generator's (`graph::expected_counts`, SNAP's oracle), and
//! `kermit-generate/tests/rmat.rs` pins them against a dense-matrix count that
//! shares no code with it. This file checks what the oracle cannot: that the
//! joins on every cell agree with it, and that the relation the joins read has
//! the shape the generator promises.

mod common;

use {
    common::generated::{assert_every_cell_answers_expected, bench_dir},
    kermit_bench::{
        discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec, Probability, RmatOrder,
        RmatSpec, SnapQuery, DEFAULT_RMAT_A, DEFAULT_RMAT_B, DEFAULT_RMAT_C,
        DEFAULT_RMAT_EDGE_FACTOR, DEFAULT_RMAT_SEED,
    },
    kermit_ds::read_parquet,
    kermit_generate::{
        rmat::{RmatExtras, RmatGenerator, RmatPlan},
        GeneratedMeta,
    },
    kermit_rdf::generator::Target,
    std::{
        collections::{HashMap, HashSet},
        fs,
        path::{Path, PathBuf},
    },
};

/// The reference plan: 2^8 vertices, 4 × 2^8 distinct undirected edges.
const SCALE: u32 = 8;
const EDGE_FACTOR: u32 = 4;
const SEED: u32 = 1;
const VERTICES: usize = 1 << SCALE;
/// Rows of `edge`: both directions of each of the m = 1,024 edges.
const ROWS: usize = 2 * (EDGE_FACTOR as usize) * VERTICES;

/// The three skews of spec § Grid, as `(name, a, b, c)` in parts per million;
/// `d` is the rest.
const SKEWS: [(&str, u32, u32, u32); 3] = [
    ("uniform", 250_000, 250_000, 250_000),
    ("mild", 450_000, 220_000, 220_000),
    ("graph500", 570_000, 190_000, 190_000),
];

/// The fixtures: each skew shuffled, and Graph500's skew sorted. The index is
/// into [`SKEWS`].
const FIXTURES: [(usize, RmatOrder); 4] = [
    (0, RmatOrder::Shuffled),
    (1, RmatOrder::Shuffled),
    (2, RmatOrder::Shuffled),
    (2, RmatOrder::Sorted),
];

fn ppm(value: u32) -> Probability {
    Probability::from_ppm(value).expect("a probability in [0, 1]")
}

/// The reference plan's spec under `skew`, in `order`, with every query.
fn spec(skew: usize, order: RmatOrder) -> RmatSpec {
    let (_, a, b, c) = SKEWS[skew];
    RmatSpec {
        scale: SCALE,
        edge_factor: EDGE_FACTOR,
        a: ppm(a),
        b: ppm(b),
        c: ppm(c),
        seed: SEED,
        order,
        queries: None,
    }
}

/// A generation of one fixture into `<root>/kermit/benchmarks/<name>`, where
/// a `bench` command run with `XDG_CACHE_HOME=<root>` finds it.
struct Generation {
    /// The cache home: a temp dir standing in for `XDG_CACHE_HOME`.
    root: tempfile::TempDir,
    /// The benchmark's name, which `kermit_generate::run` requires to be its
    /// directory's last component.
    name: String,
    /// The benchmark's directory in it.
    dir: PathBuf,
    /// Which skew and order this is.
    skew: usize,
    order: RmatOrder,
    /// What `run` returned.
    meta: GeneratedMeta<RmatExtras>,
}

/// Runs the generator on the reference plan under `skew` in `order`.
fn generate(skew: usize, order: RmatOrder) -> Generation {
    let spec = spec(skew, order);
    let root = tempfile::tempdir().expect("create temp dir");
    let name = format!("rmat-test-{}-{}", SKEWS[skew].0, order.name());
    let dir = bench_dir(root.path(), &name);
    let plan = RmatPlan::from_spec(&spec).expect("the reference plan is valid");
    let meta = {
        let generator = RmatGenerator::new(
            Target {
                out_dir: &dir,
                bench_name: &name,
                tag: "test",
                spec_hash: None,
            },
            plan,
            spec.seed,
            spec.order,
            spec.queries.as_deref(),
        );
        kermit_generate::run(&generator).expect("the reference plan must generate")
    };
    Generation {
        root,
        name,
        dir,
        skew,
        order,
        meta,
    }
}

/// Every fixture, generated.
fn generate_all() -> Vec<Generation> {
    FIXTURES
        .iter()
        .map(|&(skew, order)| generate(skew, order))
        .collect()
}

/// Parses the `benchmark.yml` a generation emitted into `dir`.
fn emitted_benchmark(dir: &Path) -> BenchmarkDefinition {
    let yaml =
        fs::read_to_string(dir.join("benchmark.yml")).expect("emitted benchmark.yml missing");
    serde_yaml::from_str(&yaml).expect("benchmark.yml malformed")
}

/// Each emitted query's name and `expected`, in order.
fn emitted_counts(bench: &BenchmarkDefinition) -> Vec<(String, u64)> {
    bench
        .queries
        .iter()
        .map(|q| {
            let expected = q
                .expected
                .unwrap_or_else(|| panic!("query {} has no expected count", q.name));
            (q.name.clone(), expected)
        })
        .collect()
}

/// The committed example declares what its name and description say: scale 10,
/// every other field at its default, the triangle and clique4 queries.
/// (`load_benchmark` validates.)
#[test]
fn the_committed_example_declares_rmat_at_scale_10() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("kermit is inside the workspace");
    let def = load_benchmark(root, "rmat-example").unwrap_or_else(|e| panic!("rmat-example: {e}"));
    assert_eq!(
        def.generator,
        Some(GeneratorSpec::Rmat(RmatSpec {
            scale: 10,
            edge_factor: DEFAULT_RMAT_EDGE_FACTOR,
            a: DEFAULT_RMAT_A,
            b: DEFAULT_RMAT_B,
            c: DEFAULT_RMAT_C,
            seed: DEFAULT_RMAT_SEED,
            order: RmatOrder::Shuffled,
            queries: Some(vec![SnapQuery::Triangle, SnapQuery::Clique4]),
        }))
    );
    for words in ["scale 10", "32,768", "Graph500", "shuffled"] {
        assert!(
            def.description.contains(words),
            "description {:?} should say {words:?}",
            def.description
        );
    }
    assert!(def.relations.is_empty() && def.queries.is_empty());
}

/// The relation the joins read is what the generator promises, under every
/// skew and order: exactly 2m rows (D2), no self-loop, no repeated row, every
/// row's reverse present, ids inside `0..n` (D8), the rows in the order asked
/// for (D7); and `meta.json` records the spec and a draw whose degree counts
/// match a fresh reading of the rows.
#[test]
fn the_edge_relation_is_symmetric_loop_free_and_exactly_2m_rows() {
    for generation in generate_all() {
        let label = format!("{} / {}", SKEWS[generation.skew].0, generation.order.name());
        let meta = &generation.meta;
        assert_eq!(meta.kind, "rmat", "{label}");
        assert_eq!(meta.relations.len(), 1, "{label}");
        let edge = &meta.relations[0];
        assert_eq!(edge.name, "edge", "{label}");
        assert_eq!(edge.columns, ["src", "dst"], "{label}");
        assert_eq!(edge.rows, ROWS as u64, "{label}");

        let (_, tuples) =
            read_parquet(generation.dir.join("edge.parquet")).expect("edge.parquet reads back");
        assert_eq!(tuples.len(), ROWS, "{label}");
        let rows: Vec<(usize, usize)> = tuples
            .rows()
            .map(|row| {
                assert_eq!(row.len(), 2, "{label}");
                (row[0], row[1])
            })
            .collect();
        let set: HashSet<(usize, usize)> = rows.iter().copied().collect();
        assert_eq!(set.len(), ROWS, "{label}: a row is repeated");
        for &(u, v) in &rows {
            assert_ne!(u, v, "{label}: a self-loop ({u}, {v})");
            assert!(u < VERTICES && v < VERTICES, "{label}: ({u}, {v}) is not in 0..{VERTICES}");
            assert!(set.contains(&(v, u)), "{label}: ({u}, {v}) has no reverse row");
        }

        let ascending = rows.windows(2).all(|pair| pair[0] <= pair[1]);
        match generation.order {
            | RmatOrder::Sorted => assert!(ascending, "{label}: the rows are not sorted"),
            | RmatOrder::Shuffled => {
                assert!(!ascending, "{label}: shuffled rows came out sorted")
            },
        }

        // The extras record the spec and the draw.
        let extras = &meta.extras;
        let (_, a, b, c) = SKEWS[generation.skew];
        assert_eq!(extras.scale, SCALE, "{label}");
        assert_eq!(extras.edge_factor, EDGE_FACTOR, "{label}");
        assert_eq!(extras.a, ppm(a), "{label}");
        assert_eq!(extras.b, ppm(b), "{label}");
        assert_eq!(extras.c, ppm(c), "{label}");
        assert_eq!(extras.d, ppm(1_000_000 - a - b - c), "{label}");
        assert_eq!(extras.seed, SEED, "{label}");
        assert_eq!(extras.order, generation.order, "{label}");
        assert!(
            extras.draws >= (ROWS / 2) as u64,
            "{label}: {} draws for {} edges",
            extras.draws,
            ROWS / 2
        );
        let mut degree: HashMap<usize, u64> = HashMap::new();
        for &(u, _) in &rows {
            *degree.entry(u).or_default() += 1;
        }
        assert_eq!(extras.vertices_with_edges, degree.len() as u64, "{label}");
        assert_eq!(
            extras.max_degree,
            degree.values().copied().max().unwrap(),
            "{label}"
        );
    }
}

/// The emitted counts come in `SnapQuery::ALL` order, and each is a walk count
/// with its factor: triangles count 6 times each, 4-cliques 24 times each, so
/// `triangle` is a multiple of 6 and `clique4` of 24. The other three are
/// non-zero (a zero count would make the verification of a cell vacuous),
/// under every skew. (`clique4` may legitimately be 0 on a sparse uniform
/// graph, which a cell must also answer.)
#[test]
fn the_emitted_counts_are_in_query_order_and_have_their_walk_factors() {
    for generation in generate_all() {
        let label = format!("{} / {}", SKEWS[generation.skew].0, generation.order.name());
        let counts = emitted_counts(&emitted_benchmark(&generation.dir));
        let names: Vec<&str> = counts.iter().map(|(name, _)| name.as_str()).collect();
        let want: Vec<&str> = SnapQuery::ALL.iter().map(|q| q.name()).collect();
        assert_eq!(names, want, "{label}");
        let count = |name: &str| counts.iter().find(|(n, _)| n == name).unwrap().1;
        for name in ["triangle", "path3", "cycle4"] {
            assert!(count(name) > 0, "{label}: {name} counts 0: {counts:?}");
        }
        assert_eq!(count("triangle") % 6, 0, "{label}: {counts:?}");
        assert_eq!(count("clique4") % 24, 0, "{label}: {counts:?}");
        assert_eq!(generation.meta.query_count, 4, "{label}");
    }
}

/// Skew changes the graph and not its size (D2): every fixture has the same
/// 2,048 rows, no two fixtures hold the same bytes (the skew and the order both
/// reach the output), and Graph500's hub is heavier than uniform's.
#[test]
fn skew_and_order_reach_the_data_at_matched_size() {
    let generations = generate_all();
    let digests: HashSet<&str> = generations
        .iter()
        .map(|g| g.meta.relations[0].sha256.as_str())
        .collect();
    assert_eq!(
        digests.len(),
        generations.len(),
        "two fixtures wrote the same edge.parquet"
    );
    for generation in &generations {
        assert_eq!(generation.meta.relations[0].rows, ROWS as u64);
    }
    let uniform = generations[0].meta.extras.max_degree;
    let graph500 = generations[2].meta.extras.max_degree;
    assert!(
        graph500 > uniform,
        "Graph500's maximum degree {graph500} should exceed uniform's {uniform}"
    );
}

/// Every query returns its `expected` count on every cell, under every
/// optimiser, for every skew and both orders.
///
/// The hook (`common/generated.rs`) runs `bench probe -i all -a all` over the
/// generated cache once per optimiser, so a cell or an optimiser added later
/// reaches this test with no edit here. The plan an optimiser picks changes
/// the join's descent order and so the columns each index lists first, never
/// the answer.
#[test]
fn every_cell_answers_the_generated_counts() {
    for generation in generate_all() {
        let bench = emitted_benchmark(&generation.dir);
        assert_eq!(bench.queries.len(), SnapQuery::ALL.len());
        assert!(
            bench.queries.iter().all(|q| q.expected.is_some()),
            "a query without `expected` would not be verified: {:?}",
            emitted_counts(&bench)
        );
        // The harness shows this line only for a failure, naming the fixture.
        eprintln!(
            "rmat {} / {} rows:",
            SKEWS[generation.skew].0,
            generation.order.name()
        );
        assert_every_cell_answers_expected(generation.root.path(), &generation.name);
    }
}
```

Fails without: `the_committed_example_declares_rmat_at_scale_10`: S5's `benchmarks/rmat-example.yml` (absent or with another scale, seed, skew or `queries`, the `assert_eq!` on the spec differs), and its description naming scale 10, 32,768 rows, Graph500 and shuffled rows.
Fails without: `the_edge_relation_is_symmetric_loop_free_and_exactly_2m_rows`: S4's symmetrisation (rows written once, or the mirrored row dropped, gives `ROWS / 2` rows and a missing reverse), its drop of self-loops and its `Shuffle` / `Tuples::sort` step (an unshuffled `sorted`-by-construction order fails the `Shuffled` arm, a missing sort fails the `Sorted` arm), and its `vertices_with_edges` and `max_degree` fields (counted from other rows than the written ones).
Fails without: `the_emitted_counts_are_in_query_order_and_have_their_walk_factors`: `graph::expected_counts` and `graph::rule` as S4 wires them (a count taken on the one-direction edges, or an `expected` paired with another query's rule, breaks the divisibility by 6 or 24, or one of the three non-zero counts).
Fails without: `skew_and_order_reach_the_data_at_matched_size`: `draw_edge`'s thresholds from `a`, `b`, `c` (a draw that ignores them gives the three skews one graph, so two digests coincide and the maximum degrees match), the `Shuffle` stream (shuffled and sorted Graph500 coincide), and D2's redraw to exactly m edges (a skew that shrinks the relation changes `rows`).
Fails without: `every_cell_answers_the_generated_counts`: any cell's join on the generated relation (a wrong answer on one structure, algorithm or optimiser aborts `bench probe` with `verification failed`), and the `expected` the generator writes (the hook panics for a query without one).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test rmat_generate`

Expected on a tree where S1-S5 are in place: the file compiles and every test passes, because this story's subject is the integration of those stories; the first run is the check, and a red here names a defect in an earlier story. To see that the file can fail, run it once against a mutated expectation: change `ROWS`'s `2 *` to `3 *` in the file, run the command, and see `the_edge_relation_is_symmetric_loop_free_and_exactly_2m_rows` fail with `assertion `left == right` failed` on `edge.rows` (left 2048, right 3072) and `skew_and_order_reach_the_data_at_matched_size` fail on its `rows` assertion; then restore the `2 *`. (Without the S5 kind and YAML in the tree the run instead stops at `the_committed_example_declares_rmat_at_scale_10` with `rmat-example: benchmark not found: rmat-example`.)

- [ ] **Step 3: Implement**

Nothing to implement: the file written in Step 1 is the story's code for this task. Run `direnv exec . cargo fmt --all`, which lays out the long lines (the `assert!` lines with several arguments, and the closures) as the repo's rustfmt does.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test rmat_generate`

Expected: `test result: ok. 5 passed; 0 failed`. `every_cell_answers_the_generated_counts` runs the binary once per optimiser for each of the four fixtures, each probe a sweep of the four cells over 2,048 rows.

Then `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit --test rmat_generate -- -D warnings` prints no warning.

- [ ] **Step 5: Commit**

```bash
git add -N kermit/tests/rmat_generate.rs
git commit -m "test(kermit): every cell answers the generated R-MAT counts" -- kermit/tests/rmat_generate.rs
```

### Task 6.2: `cli_rmat_gen.rs`, `bench gen rmat` through the binary

**Files:**
- Create: `kermit/tests/cli_rmat_gen.rs`
- Test: `kermit/tests/cli_rmat_gen.rs`

- [ ] **Step 1: Write the failing test**

Create `kermit/tests/cli_rmat_gen.rs`:

```rust
//! CLI end-to-end for R-MAT: `bench gen rmat` through the binary, and the
//! declarative `kind: rmat` YAML through `bench run`. It needs no network and
//! no external tool: the data is drawn in-repo.
//!
//! `XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME` point at temp
//! dirs, so the shared cache, the real `benchmarks/` and the workspace's
//! `target/criterion/` are never touched. Linux only, as the other CLI tests
//! that set `XDG_CACHE_HOME` (`dirs` honours it nowhere else).

mod common;

use {
    common::{cli::kermit_bin, generated::assert_every_cell_answers_expected},
    kermit_bench::{cache::sha256_hex, BenchmarkDefinition},
    kermit_ds::read_parquet,
    std::{
        fs,
        path::{Path, PathBuf},
        process::{Command, Output},
    },
    tempfile::TempDir,
};

fn skip_unsupported() -> bool {
    if cfg!(not(target_os = "linux")) {
        eprintln!("skipping cli_rmat_gen test: XDG_CACHE_HOME needs Linux");
        return true;
    }
    false
}

/// Three temp dirs: the cache root, the workspace (with an empty
/// `benchmarks/`) and Criterion's home.
struct Sandbox {
    cache: TempDir,
    workspace: TempDir,
    criterion: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self {
            cache: tempfile::tempdir().unwrap(),
            workspace: tempfile::tempdir().unwrap(),
            criterion: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(sandbox.workspace.path().join("benchmarks")).unwrap();
        sandbox
    }

    /// `<cache>/kermit/benchmarks/<name>`, where the binary keeps a benchmark.
    fn cache_subdir(&self, name: &str) -> PathBuf {
        self.cache.path().join("kermit/benchmarks").join(name)
    }

    /// A `kermit` command inside the sandbox.
    fn kermit(&self) -> Command {
        let mut command = Command::new(kermit_bin());
        command
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .env("XDG_CACHE_HOME", self.cache.path())
            .env("KERMIT_WORKSPACE", self.workspace.path())
            .env("CRITERION_HOME", self.criterion.path())
            .current_dir(self.workspace.path());
        command
    }

    /// `bench gen rmat <args>`; the caller's arguments carry `--tag`.
    fn gen_rmat(&self, args: &[&str]) -> Output {
        self.kermit()
            .args(["bench", "gen", "rmat"])
            .args(args)
            .output()
            .unwrap()
    }

    /// Writes the workspace YAML `benchmarks/<name>.yml`: a `kind: rmat`
    /// generator whose block is `generator_lines` (already indented).
    fn write_spec(&self, name: &str, generator_lines: &str) {
        let yaml = format!(
            "name: {name}\ndescription: declarative R-MAT smoke test\ngenerator:\n  kind: \
             rmat\n{generator_lines}"
        );
        fs::write(
            self.workspace
                .path()
                .join(format!("benchmarks/{name}.yml")),
            yaml,
        )
        .unwrap();
    }

    /// `bench run <name> -i tree-trie -a leapfrog-triejoin --metrics space
    /// --verify`: generates the cache of a workspace YAML (a miss), then
    /// checks every query's count against its `expected`.
    fn bench_run_verified(&self, name: &str) -> Output {
        self.kermit()
            .args([
                "bench",
                "--sample-size",
                "10",
                "--measurement-time",
                "1",
                "--warm-up-time",
                "1",
                "--report-json",
            ])
            .arg(self.workspace.path().join("report.json"))
            .args(["run", name])
            .args(["-i", "tree-trie", "-a", "leapfrog-triejoin"])
            .args(["--metrics", "space", "--verify"])
            .output()
            .unwrap()
    }
}

/// Everything a process printed.
fn combined(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The `benchmark.yml` a cache subdir holds.
fn cached_definition(dir: &Path) -> BenchmarkDefinition {
    let yaml = fs::read_to_string(dir.join("benchmark.yml")).unwrap();
    serde_yaml::from_str(&yaml).unwrap()
}

/// The queries of `bench`, each with its `expected` (which R-MAT always
/// writes), in file order.
fn queries_with_counts(bench: &BenchmarkDefinition) -> Vec<(String, u64)> {
    bench
        .queries
        .iter()
        .map(|q| {
            let expected = q
                .expected
                .unwrap_or_else(|| panic!("query {} has no expected count", q.name));
            (q.name.clone(), expected)
        })
        .collect()
}

/// The names in `dir`, sorted; empty when it does not exist.
fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// `bench gen rmat --scale 6 --edge-factor 2 --seed 3 --order sorted
/// --queries triangle,path3 --tag t` writes `rmat-6-t`: `benchmark.yml` with
/// the `edge` relation (a `file://` URL and its digest) and the two queries
/// with their counts, `edge.parquet` with 2m rows, and `meta.json` with the
/// spec and the draw. `bench probe` then verifies every cell against it.
#[test]
fn bench_gen_rmat_writes_a_cache() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();
    let generated = sandbox.gen_rmat(&[
        "--scale",
        "6",
        "--edge-factor",
        "2",
        "--seed",
        "3",
        "--order",
        "sorted",
        "--queries",
        "triangle,path3",
        "--tag",
        "t",
    ]);
    let text = combined(&generated);
    assert!(generated.status.success(), "{text}");
    assert!(text.contains("[gen rmat] wrote"), "{text}");
    assert!(text.contains("rmat-6-t"), "{text}");
    assert!(text.contains("relations=1, queries=2"), "{text}");

    let dir = sandbox.cache_subdir("rmat-6-t");
    assert_eq!(file_names(&dir), [
        "benchmark.yml",
        "edge.parquet",
        "meta.json"
    ]);

    let meta = read_json(&dir.join("meta.json"));
    assert_eq!(meta["kind"], "rmat");
    assert_eq!(meta["tag"], "t");
    assert!(
        meta.get("spec_hash").is_none(),
        "an imperative run records no spec hash: {meta}"
    );
    assert_eq!(meta["scale"], 6);
    assert_eq!(meta["edge_factor"], 2);
    assert_eq!(meta["seed"], 3);
    assert_eq!(meta["order"], "sorted");
    assert_eq!(meta["query_count"], 2);
    // The default Graph500 skew, written as the decimals the YAML uses.
    assert_eq!(meta["a"].as_f64(), Some(0.57), "{meta}");
    assert_eq!(meta["b"].as_f64(), Some(0.19), "{meta}");
    assert_eq!(meta["c"].as_f64(), Some(0.19), "{meta}");
    assert_eq!(meta["d"].as_f64(), Some(0.05), "{meta}");

    let bench = cached_definition(&dir);
    let mut names: Vec<String> = queries_with_counts(&bench)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["path3", "triangle"]);
    assert_eq!(bench.relations.len(), 1);
    let edge = &bench.relations[0];
    assert_eq!(edge.name, "edge");
    assert!(
        edge.url
            .as_deref()
            .is_some_and(|url| url.starts_with("file://")),
        "{:?}",
        edge.url
    );
    let parquet = dir.join("edge.parquet");
    assert_eq!(
        edge.sha256.as_deref(),
        Some(sha256_hex(&parquet).unwrap().as_str())
    );
    let (_, tuples) = read_parquet(&parquet).expect("edge.parquet reads back");
    assert_eq!(tuples.len(), 2 * 2 * 64, "2m rows at scale 6, edge factor 2");

    assert_every_cell_answers_expected(sandbox.cache.path(), "rmat-6-t");
}

/// A command line with only `--scale` and a YAML with only `scale` make the
/// same benchmark: the flags' defaults are the YAML's, shown by one `meta.json`
/// record and one `edge.parquet` digest, and the YAML's cache (generated by
/// `bench run`, which verifies it) answers its counts. A flag that is given
/// (`--seed 2`) moves the data, so the equality is not vacuous.
#[test]
fn flags_default_to_the_yaml_defaults() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();
    let by_flags = sandbox.gen_rmat(&["--scale", "8", "--tag", "flags"]);
    assert!(by_flags.status.success(), "{}", combined(&by_flags));

    sandbox.write_spec("rmat-yaml", "  scale: 8\n");
    let by_yaml = sandbox.bench_run_verified("rmat-yaml");
    assert!(by_yaml.status.success(), "{}", combined(&by_yaml));

    let flags_dir = sandbox.cache_subdir("rmat-8-flags");
    let yaml_dir = sandbox.cache_subdir("rmat-yaml");
    let flags_meta = read_json(&flags_dir.join("meta.json"));
    let yaml_meta = read_json(&yaml_dir.join("meta.json"));
    assert_eq!(yaml_meta["kind"], "rmat");
    assert!(
        yaml_meta.get("spec_hash").is_some(),
        "a YAML run records its spec hash: {yaml_meta}"
    );
    for key in [
        "scale",
        "edge_factor",
        "a",
        "b",
        "c",
        "d",
        "seed",
        "order",
        "draws",
        "self_loops",
        "duplicates",
        "rounds",
        "vertices_with_edges",
        "max_degree",
        "query_count",
        "relations",
    ] {
        assert!(flags_meta.get(key).is_some(), "meta.json has no `{key}`");
        assert_eq!(flags_meta[key], yaml_meta[key], "meta.json `{key}`");
    }

    // The documented defaults themselves.
    assert_eq!(flags_meta["edge_factor"], 16);
    assert_eq!(flags_meta["seed"], 1);
    assert_eq!(flags_meta["order"], "shuffled");
    assert_eq!(flags_meta["a"].as_f64(), Some(0.57));
    assert_eq!(flags_meta["b"].as_f64(), Some(0.19));
    assert_eq!(flags_meta["c"].as_f64(), Some(0.19));
    assert_eq!(flags_meta["d"].as_f64(), Some(0.05));

    // Both caches hold the four queries, in `SnapQuery::ALL` order, with the
    // same counts.
    let flags_counts = queries_with_counts(&cached_definition(&flags_dir));
    let yaml_counts = queries_with_counts(&cached_definition(&yaml_dir));
    let names: Vec<&str> = flags_counts.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["triangle", "path3", "cycle4", "clique4"]);
    assert_eq!(flags_counts, yaml_counts);

    // A flag that is given reaches the data.
    let other = sandbox.gen_rmat(&["--scale", "8", "--seed", "2", "--tag", "other"]);
    assert!(other.status.success(), "{}", combined(&other));
    let other_meta = read_json(&sandbox.cache_subdir("rmat-8-other").join("meta.json"));
    assert_eq!(other_meta["seed"], 2);
    assert_ne!(other_meta["relations"], flags_meta["relations"]);
}

/// A spec that parses but is invalid is refused by `RmatSpec::validate`
/// before anything is written: exit 1, the message on stderr, no cache
/// directory. Probabilities summing above 1 leave `d` negative; a probability
/// of 0 is below the 0.000001 floor; and an edge factor of 8 at scale 4 wants
/// 128 of the 120 vertex pairs' half.
#[test]
fn a_probability_sum_above_one_exits_1() {
    if skip_unsupported() {
        return;
    }
    const FLOOR: &str = "must each be at least 0.000001";
    let cases: [(&[&str], &str, &[&str]); 3] = [
        (
            &["--scale", "8", "--a", "0.5", "--b", "0.3", "--c", "0.3", "--tag", "t"],
            "rmat-8-t",
            &["rmat generator d = ", FLOOR],
        ),
        (
            &["--scale", "8", "--c", "0", "--tag", "t"],
            "rmat-8-t",
            &["rmat generator c = ", FLOOR],
        ),
        (
            &["--scale", "4", "--edge-factor", "8", "--tag", "t"],
            "rmat-4-t",
            &["rmat generator wants 128 edges, more than half of the 120 vertex pairs at scale 4"],
        ),
    ];
    for (args, name, messages) in cases {
        let sandbox = Sandbox::new();
        let output = sandbox.gen_rmat(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
        for message in messages {
            assert!(stderr.contains(message), "{args:?}: {stderr}");
        }
        assert!(
            !sandbox.cache_subdir(name).exists(),
            "{args:?}: a refused spec created its cache directory"
        );
    }
}

/// A probability clap's value parser refuses (more than six decimals, outside
/// [0, 1], not a number) is a usage error, exit 2, naming the flag and the
/// value, before the handler creates anything.
#[test]
fn a_malformed_probability_is_a_usage_error() {
    if skip_unsupported() {
        return;
    }
    let cases: [(&[&str], &str, &str); 3] = [
        (&["--a", "0.1234567"], "0.1234567", "whole number of millionths"),
        (&["--a", "1.5"], "1.5", "outside [0, 1]"),
        (&["--b", "lots"], "lots", "is not a number"),
    ];
    for (flag_and_value, value, message) in cases {
        let sandbox = Sandbox::new();
        let mut args = vec!["--scale", "8", "--tag", "t"];
        args.extend_from_slice(flag_and_value);
        let output = sandbox.gen_rmat(&args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{flag_and_value:?}: {stderr}");
        assert!(
            stderr.contains(flag_and_value[0]) && stderr.contains(value),
            "the error must name the flag and the value: {stderr}"
        );
        assert!(stderr.contains(message), "{flag_and_value:?}: {stderr}");
        assert_eq!(
            fs::read_dir(sandbox.cache.path()).unwrap().count(),
            0,
            "nothing may be written before the flag is validated"
        );
    }
}

/// `--scale` is required and capped at 26, and `--edge-factor` is at least 1:
/// each is a usage error, as `--scale 0` is for the other kinds.
#[test]
fn an_out_of_range_scale_or_edge_factor_is_a_usage_error() {
    if skip_unsupported() {
        return;
    }
    let cases: [(&[&str], &str); 4] = [
        (&["--scale", "27", "--tag", "t"], "--scale"),
        (&["--scale", "0", "--tag", "t"], "--scale"),
        (&["--tag", "t"], "--scale"),
        (&["--scale", "8", "--edge-factor", "0", "--tag", "t"], "--edge-factor"),
    ];
    for (args, flag) in cases {
        let sandbox = Sandbox::new();
        let output = sandbox.gen_rmat(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains(flag), "{args:?}: {stderr}");
        assert_eq!(
            fs::read_dir(sandbox.cache.path()).unwrap().count(),
            0,
            "{args:?}: nothing may be written before the flag is validated"
        );
    }
}
```

Fails without: `bench_gen_rmat_writes_a_cache`: S5's `GenSubcommand::Rmat` arm in `run` (`bench gen rmat` is a usage error, exit 2), S4's one-relation write and S2's `queries` flag (all four queries, or a second relation, change the summary and the file names), `RmatGenerator`'s extras (`scale`, `seed`, `order` and the decimals `a`..`d` missing or mistyped in `meta.json`), and S4's 2m rows.
Fails without: `flags_default_to_the_yaml_defaults`: S2's clap defaults (`default_value_t`) equalling its serde defaults (a flag default of another edge factor, seed or skew gives the two caches different `meta.json` and digests), S5's `materialize` arm (the YAML run cannot generate), and the seed reaching the draw (`--seed 2` would leave the digest equal).
Fails without: `a_probability_sum_above_one_exits_1`: S2's `RmatSpec::validate` checks 3 and 5 (a spec that skips them is generated, exit 0) and `gen`'s validate-before-`prepare` order (a cache directory would exist).
Fails without: `a_malformed_probability_is_a_usage_error`: S2's `Probability::from_str` checks (`0.1234567` accepted as 123,457 ppm, `1.5` accepted, or `lots` accepted exits 0 or 1 instead of 2) and the flags' `value_parser`.
Fails without: `an_out_of_range_scale_or_edge_factor_is_a_usage_error`: S2's `value_parser!(u32).range(1..=26)` on `--scale` and `range(1..)` on `--edge-factor` (a larger scale would start generating, exit 0 or 1), and `--scale` being required.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_rmat_gen`

Expected on a tree where S1-S5 are in place: the file compiles and every test passes, since it tests the integration of those stories. To see that the file can fail, break one expectation and restore it: change `"relations=1, queries=2"` to `"relations=1, queries=4"`, run the command, and see `bench_gen_rmat_writes_a_cache` fail with the summary line printed in its assertion message (`[gen rmat] wrote … (relations=1, queries=2)`); then restore it. (Without S5's subcommand, every test fails at once with exit 2 and clap's `unrecognized subcommand 'rmat'`.)

- [ ] **Step 3: Implement**

Nothing to implement: the file written in Step 1 is the story's code for this task. Run `direnv exec . cargo fmt --all`, which lays out the argument arrays and the case tables.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test rmat_generate --test cli_rmat_gen`

Expected: `test result: ok. 5 passed; 0 failed` for `rmat_generate` and `test result: ok. 5 passed; 0 failed` for `cli_rmat_gen`.

Then `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit --test rmat_generate --test cli_rmat_gen -- -D warnings` prints no warning.

- [ ] **Step 5: Commit**

```bash
git add -N kermit/tests/cli_rmat_gen.rs
git commit -m "test(kermit): bench gen rmat through the binary" -- kermit/tests/cli_rmat_gen.rs
```

## Story 7: Documentation

- **Developer:** junior-dev
- **Files:** `docs/benchmarks/RMAT.md`, `docs/benchmarks/README.md`, `benchmarks/README.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/specs/benchmarking-architecture.md`, `docs/benchmarks/SNAP.md`, `docs/benchmarks/H2O.md`, `README.md`, `USAGE.md`
- **Interfaces:** none; cites the names contract's flags, defaults, messages and test names
- **Verify:** `bash -c 'grep -q rmat-example benchmarks/README.md && grep -q "bench gen rmat" CLAUDE.md && grep -q rmat ARCHITECTURE.md && grep -q rmat docs/specs/benchmarking-architecture.md && grep -q RMAT.md docs/benchmarks/README.md'`
- **Review:** light (prose only; no code)

This story writes the documentation for `kind: rmat`: the reference page `docs/benchmarks/RMAT.md` in the layout `docs/benchmarks/README.md` defines (model, flags and YAML keys, D1 to D9, the redraw-equivalence argument, the in-cache-to-DRAM size table, costs, a Tests table, and a closing section saying that the measured grid and the NetworKit validation are recorded there once they exist), and every other site spec § Documentation lists: the benchmark index and comparison matrix, `benchmarks/README.md`, CLAUDE.md, ARCHITECTURE.md and `benchmarking-architecture.md`. It is prose only, with no code and no landmine marker. Because story 1 moved SNAP's oracle to `graph/counts.rs` and H2O's `SplitMix64` to `rng.rs`, the CLAUDE.md edits also correct the two paths it still gives for them. A sibling session (`lsqb`) edits the same lists, so every edit below is a few words in an existing line or one new line beside its neighbours; do not reflow or rewrite any list. Each task's check is a shell script that fails before the task and passes after it, since there is no test code to run. Also repoints the citations Story 1's moves leave stale in `docs/benchmarks/SNAP.md` and `docs/benchmarks/H2O.md` (`snap/counts.rs` → `graph/counts.rs`; `SplitMix64` → `rng.rs`, while `stream`, `KeyColumn` and `Step` stay in `h2o/rng.rs`). Adds rmat to `README.md`'s `bench gen` examples and kind sentence, and a "Generate an R-MAT benchmark (`bench gen rmat`)" section to `USAGE.md` beside the other kinds'.

### Task 7.1: The R-MAT reference page

**Files:**
- Create: `docs/benchmarks/RMAT.md`

- [ ] **Step 1: Write the failing check**

The check asserts that the page exists, that its `##` headings are exactly the schema's required sections in canonical order (with the one applicable-when-relevant section, `Inference / preprocessing`, in its slot between the output layout and the workload reference, and `Practical scale ceiling` between determinism and the vendored generator; the measurement ladder and the NetworKit validation are a `###` subsection of `## Future work`, so they add no `##` heading), and that its Tests table names the nine test names the names contract fixes for stories 4 and 6.

```bash
bash <<'EOF'
set -e
f=docs/benchmarks/RMAT.md
test -f "$f"
diff <(grep '^## ' "$f") <(printf '%s\n' \
  '## How to run' \
  '## Pipeline' \
  '## Output layout' \
  '## Inference / preprocessing' \
  '## Workload reference' \
  '## Determinism' \
  '## Practical scale ceiling' \
  '## Vendored generator' \
  '## Tests' \
  '## References' \
  '## Future work')
for t in run_leaves_the_edge_relation_and_meta \
         the_reference_plan_matches_its_golden_digests \
         the_reference_plan_counts_match_a_dense_matrix_count \
         every_cell_answers_the_generated_counts \
         bench_gen_rmat_writes_a_cache \
         flags_default_to_the_yaml_defaults \
         a_probability_sum_above_one_exits_1 \
         a_malformed_probability_is_a_usage_error \
         an_out_of_range_scale_or_edge_factor_is_a_usage_error; do
  grep -q "$t" "$f"
done
echo ok
EOF
```

Fails without: the existence check: `docs/benchmarks/RMAT.md` is not created by this task.
Fails without: the headings diff: any required `##` heading is missing, renamed or out of order in the page this task writes.
Fails without: the test-name loop: the Tests table of the page this task writes omits any of the nine contract test names.

- [ ] **Step 2: Run it to see it fail**

Run the script from the repository root. Expected: it prints nothing and exits 1 (`test -f` fails, because the file does not exist yet).

- [ ] **Step 3: Write the page**

Create `docs/benchmarks/RMAT.md` with exactly this content (the outer fence here is four backticks; the file itself contains ordinary three-backtick fences):

````markdown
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
Unlike [SNAP](SNAP.md) it downloads nothing, and unlike [H2O](H2O.md) its queries are cyclic.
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
| `--scale` | required | log₂ of the vertex count: n = 2^scale. 1 to 26; a value outside it is a usage error that exits 2 (clap's range check) |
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
  scale: 16            # required, 1 to 26
  edge_factor: 16      # default 16, at least 1
  a: 0.57              # default 0.57
  b: 0.19              # default 0.19
  c: 0.19              # default 0.19; d = 1 - a - b - c is derived
  seed: 1              # default 1
  order: shuffled      # default shuffled; or sorted
  queries: [triangle, path3, cycle4, clique4]   # omit for all four; non-empty, no duplicates
```

Required: `scale`. All other keys are optional, and an omitted one hashes the same as its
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
| 10 | 32,768 | 512 KB (Oxford's largest) |
| 13 | 262,144 | 4 MB |
| 15 | 1,048,576 | 16 MB |
| 16 | 2,097,152 | 32 MB |
| 20 | 33,554,432 | 512 MB |
| 24 | 536,870,912 | 8.6 GB |

The proposed grid points 16, 20 and 24 therefore all sit above L3; see
[Measurement ladder and NetworKit validation](#measurement-ladder-and-networkit-validation)
for how the committed grid is chosen.

| Quantity | Cost | Notes |
|----------|------|-------|
| Draw time | m × scale bounded draws | 6.4 billion at scale 24, single-threaded (a parallel generator would have to stay byte-identical, so there is none), plus the redraws |
| Generation memory | about 17 GB peak at scale 24 (m = 268M) | The sorted keys 2.1 GB, the permutation 128 MB, the rows 8.6 GB, and the oracle's CSR about 6.4 GB more. An estimate from the sizes, to be replaced by the measured peak RSS |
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
| `kermit-generate/src/rmat/` (the remaining unit tests) | `RmatPlan::from_spec` runs `validate` first | always |
| `kermit-generate/tests/rmat.rs` (`run_leaves_the_edge_relation_and_meta`) | `run` leaves `edge.parquet`, `benchmark.yml` (a `file://` URL and the SHA-256) and `meta.json` with the extras | always |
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
| `kermit/tests/cli_rmat_gen.rs` (`a_probability_sum_above_one_exits_1`) | `--a 0.5 --b 0.3 --c 0.3` exits 1 with `validate`'s message | always |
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
````

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 script again. Expected output: `ok`.

- [ ] **Step 5: Commit**

```bash
git add -N docs/benchmarks/RMAT.md
git commit -m "docs(benchmarks): R-MAT's reference page" -- docs/benchmarks/RMAT.md
```

### Task 7.2: The benchmark index and the comparison matrix

**Files:**
- Modify: `docs/benchmarks/README.md` (the `## Index` list, the `## How every benchmark is run` paragraph, and the table under `## Cross-benchmark comparison`)

- [ ] **Step 1: Write the failing check**

The check asserts the index entry, that all eleven matrix rows and the header have the same number of cells (the matrix has seven columns of cells after the edit: `Dimension` and six benchmarks), that the new column's header and its two distinguishing cells are there, and that the "builds each relation whole" list names R-MAT.

```bash
bash <<'EOF'
set -e
f=docs/benchmarks/README.md
grep -qF '[R-MAT](RMAT.md)' "$f"
grep -qF '(SNAP, H2O, JOB, R-MAT) builds each relation whole' "$f"
grep -qF '| Dimension | LUBM | WatDiv | SNAP | H2O | JOB | RMAT |' "$f"
grep -qF '| `kermit bench gen rmat` |' "$f"
sed -n '/^| Dimension/,/^| Pipeline command/p' "$f" | awk -F'|' 'NF != 9 { bad = 1 } END { exit bad }'
echo ok
EOF
```

Fails without: the index check: the `[R-MAT](RMAT.md)` index bullet is not added.
Fails without: the "builds each relation whole" check: `, R-MAT` is not added to the list of benchmarks without constants.
Fails without: the header and last-row checks: the `RMAT` column header or the `kermit bench gen rmat` cell is missing.
Fails without: the awk cell count: any one of the twelve table lines (header, separator or a row) lacks its new final cell, so it still has eight fields instead of nine.

- [ ] **Step 2: Run it to see it fail**

Run the script from the repository root. Expected: prints nothing and exits 1 (the first `grep -qF` finds no `[R-MAT](RMAT.md)`).

- [ ] **Step 3: Edit the index, the sentence and the matrix**

Edit 1. In `docs/benchmarks/README.md`, find the end of the JOB index entry:

```
  workload, and the natural evaluation of the cost-based optimiser and
  free per-query index orders.
```

and replace it with the same two lines followed by the new entry:

```
  workload, and the natural evaluation of the cost-based optimiser and
  free per-query index orders.
- [R-MAT](RMAT.md) — synthetic R-MAT graphs (Chakrabarti, Zhan and Faloutsos,
  SDM 2004) as one symmetric `edge` relation, with SNAP's four graph-pattern
  queries (`triangle`, `path3`, `cycle4`, `clique4`) and exact counts. Skew
  (`a`, `b`, `c`) and size (`scale`, `edge_factor`) are parameters, so one
  generator covers in-cache to DRAM sizes at uniform to Graph500 skew; the
  thesis's scale and skew workload, which supersedes Oxford DSI.
```

Edit 2. In the paragraph under `## How every benchmark is run`, find the words `one without them (SNAP, H2O, JOB) builds each relation whole` and replace them with `one without them (SNAP, H2O, JOB, R-MAT) builds each relation whole`.

Edit 3. In the comparison matrix, append one new cell to the end of each of the twelve table lines below, after the line's final `|`, keeping everything else on the line as it is. Find each row by its first cell. The new cell text (a leading space, the text, then ` |`) is:

| Line (first cell) | Append |
|---|---|
| `Dimension` (the header) | ` RMAT |` |
| the separator line (only dashes and pipes) | `---|` |
| `Query count per dataset` | ` 4 per graph (`triangle`, `path3`, `cycle4`, `clique4`), or any subset through `queries` |` |
| `Authoring` | ` SNAP's four graph patterns over a synthetic R-MAT graph, drawn from the SDM 2004 model |` |
| `Predicate arity` | ` One relation, `edge`, binary |` |
| `Inference required` | ` None — the graph is drawn, symmetrised and ordered, not inferred over |` |
| `Triangle queries` | ` **`triangle` and `clique4` explicit**; `cycle4` counts closed 4-step walks, as in SNAP |` |
| `Self-joins` | ` **Every query** (all atoms are `edge`) |` |
| `Result oracle` | ` **Generator-computed `expected` for every query**, by SNAP's oracle, which shares no code with the joins; the tests check it against a dense-matrix count |` |
| `Reproducibility` | ` Deterministic per `(scale, edge_factor, a, b, c, seed, order)` from an in-repo random-number generator; pinned by golden digests of a small plan; Parquet bytes are stable per build |` |
| `Sandbox` | ` — |` |
| `Vendored asset` | ` None — generated by kermit, nothing downloaded |` |
| `Pipeline command` | ` `kermit bench gen rmat` |` |

For example, the last row becomes
``| Pipeline command | `kermit bench gen lubm` | … | `kermit bench gen job` | `kermit bench gen rmat` |``
(with its existing cells unchanged), and the header becomes
`| Dimension | LUBM | WatDiv | SNAP | H2O | JOB | RMAT |`. The separator line gets one more `---|`, so it
has seven `---` groups. Do not touch the "Cell conventions" paragraph below the table.

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 script again. Expected output: `ok`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): index R-MAT and add its comparison-matrix column" -- docs/benchmarks/README.md
```

### Task 7.3: The benchmarks README

**Files:**
- Modify: `benchmarks/README.md` (the file-layout list, the two rows of the generator-block table, a new field table before the JOB one, and a YAML example after the H2O one)

- [ ] **Step 1: Write the failing check**

```bash
bash <<'EOF'
set -e
f=benchmarks/README.md
grep -qF '`rmat-example.yml` is a generator-driven' "$f"
grep -qF '`job` \| `rmat` | yes' "$f"
grep -qF '`h2o` and `rmat` | Scale factor' "$f"
grep -qF 'R-MAT-specific fields (under `generator:` when `kind: rmat`)' "$f"
grep -qF '| `generator.edge_factor`' "$f"
grep -qF 'kind: rmat' "$f"
echo ok
EOF
```

Fails without: the file-layout check: the `rmat-example.yml` bullet is not added.
Fails without: the `kind` row check: `rmat` is not added to the `generator.kind` enumeration.
Fails without: the `scale` row check: `rmat` is not added to the row's "required for" cell.
Fails without: the field-table checks: the R-MAT field table and its `generator.edge_factor` row are not added.
Fails without: the example check: the `kind: rmat` YAML example is not added.

- [ ] **Step 2: Run it to see it fail**

Run the script from the repository root. Expected: prints nothing and exits 1 (the first `grep -qF` finds no `rmat-example.yml` bullet).

- [ ] **Step 3: Edit the README**

Edit 1. In the "File layout" list, find the start of the JOB bullet:

```
- `job-1.yml` … `job-33.yml` are generator-driven specs for the Join Order Benchmark
```

and replace it with a new bullet followed by that same start of the JOB bullet:

```
- `rmat-example.yml` is a generator-driven R-MAT synthetic graph (`kind: rmat`: one symmetric `edge` relation at scale 10, SNAP's `triangle` and `clique4` queries with exact `expected` counts); see [`docs/benchmarks/RMAT.md`](../docs/benchmarks/RMAT.md).
- `job-1.yml` … `job-33.yml` are generator-driven specs for the Join Order Benchmark
```

Edit 2. In the generator-block table, find the row

```
| `generator.kind`            | `watdiv` \| `watdiv-basic` \| `lubm` \| `snap` \| `h2o` \| `job` | yes      | Selects the generator: a `kermit-rdf` pipeline, or for `snap`, `h2o` and `job` a `kermit-generate` module. |
```

and replace it with

```
| `generator.kind`            | `watdiv` \| `watdiv-basic` \| `lubm` \| `snap` \| `h2o` \| `job` \| `rmat` | yes      | Selects the generator: a `kermit-rdf` pipeline, or for `snap`, `h2o`, `job` and `rmat` a `kermit-generate` module. |
```

Edit 3. In the row just below it, find

```
| `generator.scale`           | u32 (≥ 1)          | for `watdiv`, `watdiv-basic`, `lubm` and `h2o` | Scale factor (`watdiv -d <N>` or `lubm-uba -u <N>`); for `h2o`, N, the rows of the fact table, at least 10000000. `snap` and `job` have no scale: `job`'s data is a fixed IMDb dump and `template` picks the queries. |
```

and replace it with

```
| `generator.scale`           | u32 (≥ 1)          | for `watdiv`, `watdiv-basic`, `lubm`, `h2o` and `rmat` | Scale factor (`watdiv -d <N>` or `lubm-uba -u <N>`); for `h2o`, N, the rows of the fact table, at least 10000000; for `rmat`, log₂ of the vertex count, 1 to 26. `snap` and `job` have no scale: `job`'s data is a fixed IMDb dump and `template` picks the queries. |
```

Edit 4. Find the line that opens the JOB field table's section:

```
JOB-specific fields (under `generator:` when `kind: job`; there is no `scale`):
```

and replace it with the R-MAT section followed by that same line:

```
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

An omitted field hashes the same as its default written out, so `a: 0.57` and an omitted `a` are one spec. See [`docs/benchmarks/RMAT.md`](../docs/benchmarks/RMAT.md) for the model, the validation messages and the sizes.

JOB-specific fields (under `generator:` when `kind: job`; there is no `scale`):
```

Edit 5. After the H2O example, find the paragraph

```
`h2o-sorted` generates the six H2O relations at N = 1e7 with every relation's rows sorted on first use; `h2o` is the same with `order` omitted (shuffled). `seed` defaults to 108. See `docs/benchmarks/H2O.md`.
```

and replace it with that same paragraph followed by the new example:

````
`h2o-sorted` generates the six H2O relations at N = 1e7 with every relation's rows sorted on first use; `h2o` is the same with `order` omitted (shuffled). `seed` defaults to 108. See `docs/benchmarks/H2O.md`.

```yaml
name: rmat-uniform-s12
description: "R-MAT scale 12, uniform skew, rows sorted: SNAP's four graph queries over a synthetic graph."
generator:
  kind: rmat
  scale: 12
  a: 0.25
  b: 0.25
  c: 0.25
  order: sorted
```

This is an illustration, not a committed file; the committed example is `rmat-example.yml` (scale 10, Graph500 skew, `queries: [triangle, clique4]`). `rmat-uniform-s12` would generate 4,096 vertices and 65,536 edges (131,072 rows) at uniform skew with the rows sorted on first use. `edge_factor` defaults to 16 and `seed` to 1. See `docs/benchmarks/RMAT.md`.
````

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 script again. Expected output: `ok`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): the rmat kind in the benchmarks README" -- benchmarks/README.md
```

### Task 7.4: CLAUDE.md

**Files:**
- Modify: `CLAUDE.md` (Build Commands, the `kermit-generate` and `kermit` architecture entries, "Adding a generated benchmark", Benchmark Reference Docs, and the declarative-generator, non-RDF-generators and H2O-random-numbers gotchas)

- [ ] **Step 1: Write the failing check**

```bash
bash <<'EOF'
set -e
f=CLAUDE.md
grep -qF 'bench gen rmat --scale 16 --tag dev' "$f"
grep -qF -- '- `docs/benchmarks/RMAT.md` — ' "$f"
grep -qF 'Each of the seven kinds' "$f"
grep -qF 'gen [watdiv|watdiv-basic|lubm|snap|h2o|job|rmat]' "$f"
grep -qF 'kind: watdiv|watdiv-basic|lubm|snap|h2o|job|rmat, ...' "$f"
grep -qF '`rmat/draw.rs`, the R-MAT draw' "$f"
grep -qF '`Job`, `Rmat`,' "$f"
grep -qF '`JobSpec`, `RmatSpec`' "$f"
grep -qF '(H2O, SNAP, JOB, R-MAT) implements' "$f"
! grep -qF 'snap/counts.rs' "$f"
! grep -qF 'src/h2o/rng.rs' "$f"
echo ok
EOF
```

Fails without: the Build Commands check: the `bench gen rmat` line is not added.
Fails without: the Benchmark Reference Docs check: the `docs/benchmarks/RMAT.md` entry is not added.
Fails without: the kind-list checks (`seven kinds`, `job|rmat]`, `job|rmat, ...`, `Rmat`, `RmatSpec`, `(H2O, SNAP, JOB, R-MAT)`): `rmat` is missing from one of the kind lists.
Fails without: the architecture check: the `rmat` generator files are not named in the `kermit-generate` entry.
Fails without: the two negated greps: the stale `snap/counts.rs` and `src/h2o/rng.rs` paths are not corrected after story 1 moved those files.

- [ ] **Step 2: Run it to see it fail**

Run the script from the repository root. Expected: prints nothing and exits 1 (the first `grep -qF` finds no `bench gen rmat` line).

- [ ] **Step 3: Edit CLAUDE.md**

Edit 1 (Build Commands). Find the JOB line

```
cargo run -- bench gen job --template 6 --tag dev                  # Generate JOB template 6 on the fly (imperative; needs DuckDB, downloads the 1.26 GB IMDb dump on first use)
```

and replace it with that same line followed by the R-MAT line, whose `#` is in the same column (column 68, after 67 characters):

```
cargo run -- bench gen job --template 6 --tag dev                  # Generate JOB template 6 on the fly (imperative; needs DuckDB, downloads the 1.26 GB IMDb dump on first use)
cargo run -- bench gen rmat --scale 16 --tag dev                   # Generate an R-MAT synthetic graph benchmark on the fly (imperative; scale 1 to 26, edge factor 16 and Graph500 skew by default; nothing is downloaded)
```

Edit 2 (the `kermit-generate` architecture entry). Find these three lines

```
                  `h2o` (#95: `h2o/mod.rs`, the generator; `h2o/rng.rs`, the random
                  numbers; `h2o/keys.rs`, the key columns), `snap` (#96: `snap.rs`, the
                  parser and generator, and `snap/counts.rs`, the count oracle), `job` (#97:
```

and replace them with

```
                  `h2o` (#95: `h2o/mod.rs`, the generator; `h2o/rng.rs`, its random
                  streams; `h2o/keys.rs`, the key columns), `snap` (#96: `snap.rs`, the
                  parser and generator), `job` (#97:
```

Then find the last line of that entry

```
                  the shared raw IMDb cache; `job/pins.rs`, its pinned digests).
```

and replace it with

```
                  the shared raw IMDb cache; `job/pins.rs`, its pinned digests) and `rmat`
                  (`rmat/mod.rs`, the generator; `rmat/plan.rs`, the validated plan;
                  `rmat/draw.rs`, the R-MAT draw). Two modules are shared: `rng` (crate-private:
                  SplitMix64, which `h2o` and `rmat` draw from) and `graph` (SNAP's query
                  layer and its count oracle, `graph/counts.rs`, which `snap` re-exports and
                  `rmat` counts with).
```

Edit 3 (the `kermit` architecture entry). Find `gen [watdiv|watdiv-basic|lubm|snap|h2o|job]).` and replace it with `gen [watdiv|watdiv-basic|lubm|snap|h2o|job|rmat]).`. Find ``has one impl per kind (`H2o`, `Snap`, `Job`,`` and replace it with ``has one impl per kind (`H2o`, `Snap`, `Job`, `Rmat`,``. Find ``` `LubmSpec`, `SnapSpec`, `H2oSpec`, `JobSpec`, wrapped by `GeneratorSpec` ``` and replace it with ``` `LubmSpec`, `SnapSpec`, `H2oSpec`, `JobSpec`, `RmatSpec`, wrapped by `GeneratorSpec` ```.

Edit 4 ("Adding a generated benchmark"). Find ``Each of the six kinds (`watdiv`, `watdiv-basic`, `lubm`, `snap`, `h2o`, `job`) has one spec struct`` and replace it with ``Each of the seven kinds (`watdiv`, `watdiv-basic`, `lubm`, `snap`, `h2o`, `job`, `rmat`) has one spec struct``.

Edit 5 (Benchmark Reference Docs). Find the JOB entry (one line, ending in `the per-template memory table.`) and add this line immediately after it:

```
- `docs/benchmarks/RMAT.md` — R-MAT synthetic graphs (`kind: rmat`): the quadrant model and its integer thresholds, the exactly-m-distinct-edges redraw and why batching is unobservable, the vertex permutation, the `order` axis, the size table from in-cache to DRAM, costs, and the pending measurement ladder and NetworKit validation.
```

Edit 6 (the declarative-generator gotcha). In the bullet **Declarative generator YAMLs**, make these three replacements: find `kind: watdiv|watdiv-basic|lubm|snap|h2o|job, ...` and replace it with `kind: watdiv|watdiv-basic|lubm|snap|h2o|job|rmat, ...`; find ``(`scale` is per-kind: `watdiv`, `watdiv-basic`, `lubm` and `h2o` require it,`` and replace it with ``(`scale` is per-kind: `watdiv`, `watdiv-basic`, `lubm`, `h2o` and `rmat` require it,``; find ``or `kermit-generate` for `snap`, `h2o` and `job`)`` and replace it with ``or `kermit-generate` for `snap`, `h2o`, `job` and `rmat`)``.

Edit 7 (the non-RDF generators gotcha). Find ``a generator that writes its relations itself (H2O, SNAP, JOB) implements`` and replace it with ``a generator that writes its relations itself (H2O, SNAP, JOB, R-MAT) implements``.

Edit 8 (the H2O random numbers gotcha). Find ``` `kermit-generate/src/h2o/rng.rs` is SplitMix64 with Lemire bounded draws and Fisher–Yates, ``` and replace it with ``` `kermit-generate/src/rng.rs` (shared with R-MAT; `h2o/rng.rs` keeps H2O's streams) is SplitMix64 with Lemire bounded draws and Fisher–Yates, ```.

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 script again. Expected output: `ok`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(claude): the rmat kind in the build commands, kind lists and reference docs" -- CLAUDE.md
```

### Task 7.5: ARCHITECTURE.md and the benchmarking architecture spec

**Files:**
- Modify: `ARCHITECTURE.md` (the crate tree line, the `kermit-generate` paragraph, the generator-driven kind list, the layer paragraph, and the two `bench gen` lists)
- Modify: `docs/specs/benchmarking-architecture.md` (its three `bench gen` kind lists)

- [ ] **Step 1: Write the failing check**

```bash
bash <<'EOF'
set -e
a=ARCHITECTURE.md
b=docs/specs/benchmarking-architecture.md
grep -qF 'SNAP #96, JOB #97, R-MAT)' "$a"
grep -qF 'JOB (#97) and R-MAT. Writing relations' "$a"
grep -qF 'kind: watdiv|watdiv-basic|lubm|snap|h2o|job|rmat, ...' "$a"
grep -qF '(`snap`, `h2o`, `job`, `rmat`)' "$a"
grep -qF '`job` (#97) and `rmat`. A generator implements' "$a"
grep -qF 'snap | h2o | job | rmat }' "$a"
grep -qF 'kind: watdiv | watdiv-basic | lubm | snap | h2o | job | rmat, ...' "$a"
grep -qF 'bench gen [watdiv|watdiv-basic|lubm|snap|h2o|job|rmat]' "$b"
grep -qF 'for `snap`, `h2o`, `job` and `rmat`)' "$b"
grep -qF 'snap, h2o, job, rmat' "$b"
grep -qF 'lubm, snap, h2o, job, rmat) this generates' "$b"
echo ok
EOF
```

Fails without: the ARCHITECTURE.md checks: `rmat` is missing from the tree line, the `kermit-generate` paragraph, the generator-driven kind list, the layer paragraph or either `bench gen` list.
Fails without: the benchmarking-architecture checks: `rmat` is missing from the `bench gen` heading, the generator-layer sentence, the usage diagram or the materialise step.

- [ ] **Step 2: Run it to see it fail**

Run the script from the repository root. Expected: prints nothing and exits 1 (the first `grep -qF` finds no `R-MAT)` in the tree line).

- [ ] **Step 3: Edit the two documents**

In `ARCHITECTURE.md`:

Edit 1 (tree line). Find ``├── kermit-generate/ # Layer shared by the non-RDF generators (H2O #95, SNAP #96, JOB #97)`` and replace `JOB #97)` with `JOB #97, R-MAT)`, giving ``├── kermit-generate/ # Layer shared by the non-RDF generators (H2O #95, SNAP #96, JOB #97, R-MAT)``.

Edit 2 (the first `kermit-generate` paragraph). Find ``join: H2O (#95), SNAP (#96) and JOB (#97). Writing relations needs`` and replace it with ``join: H2O (#95), SNAP (#96), JOB (#97) and R-MAT. Writing relations needs``.

Edit 3 (generator-driven kind list). Find ``declares a `generator: { kind: watdiv|watdiv-basic|lubm|snap|h2o|job, ... }` block instead (`scale: N` is required by `watdiv`, `watdiv-basic`, `lubm` and `h2o`; `snap` has none,`` and replace it with ``declares a `generator: { kind: watdiv|watdiv-basic|lubm|snap|h2o|job|rmat, ... }` block instead (`scale: N` is required by `watdiv`, `watdiv-basic`, `lubm`, `h2o` and `rmat`; `snap` has none,``. In the same bullet, find ``or a `kermit-generate` generator (`snap`, `h2o`, `job`).`` and replace it with ``or a `kermit-generate` generator (`snap`, `h2o`, `job`, `rmat`).``.

Edit 4 (layer paragraph). Find ``the generators themselves join it as modules: `h2o` (#95), `snap` (#96) and `job` (#97). A generator implements`` and replace it with ``the generators themselves join it as modules: `h2o` (#95), `snap` (#96), `job` (#97) and `rmat`. A generator implements``. The check string `` `job` (#97) and `rmat`. A generator implements`` is a substring of that replacement.

Edit 5 (`bench gen` list). Find `` `bench gen { watdiv | watdiv-basic | lubm | snap | h2o | job }` `` and replace it with `` `bench gen { watdiv | watdiv-basic | lubm | snap | h2o | job | rmat }` ``.

Edit 6 (the contributor steps). Find ``declare `generator: { kind: watdiv | watdiv-basic | lubm | snap | h2o | job, ... }` instead`` and replace it with ``declare `generator: { kind: watdiv | watdiv-basic | lubm | snap | h2o | job | rmat, ... }` instead``.

In `docs/specs/benchmarking-architecture.md`:

Edit 7. Find ``- **`bench gen [watdiv|watdiv-basic|lubm|snap|h2o|job]`** — Generate a fresh`` and replace it with ``- **`bench gen [watdiv|watdiv-basic|lubm|snap|h2o|job|rmat]`** — Generate a fresh``. On the line below it (`for `snap`, `h2o` and `job`).`), find ``for `snap`, `h2o` and `job`).`` and replace it with ``for `snap`, `h2o`, `job` and `rmat`).`` (the check string is `` for `snap`, `h2o`, `job` and `rmat`) ``).

Edit 8. Find ``kermit bench gen <kind>     Materialise a generator benchmark (CLI): watdiv, watdiv-basic, lubm, snap, h2o, job`` and replace its tail `snap, h2o, job` with `snap, h2o, job, rmat`.

Edit 9. Find ``   lubm, snap, h2o, job) this generates the data on demand, through the same`` and replace `snap, h2o, job)` with `snap, h2o, job, rmat)`, giving ``   lubm, snap, h2o, job, rmat) this generates the data on demand, through the same``.

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 script again. Expected output: `ok`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs: the rmat kind in ARCHITECTURE.md and the benchmarking architecture spec" -- ARCHITECTURE.md docs/specs/benchmarking-architecture.md
```

### Task 7.6: The SNAP and H2O pages' stale citations

**Files:**
- Modify: `docs/benchmarks/SNAP.md:213`, `docs/benchmarks/SNAP.md:288`, `docs/benchmarks/SNAP.md:313`
- Modify: `docs/benchmarks/H2O.md:187`, `docs/benchmarks/H2O.md:336`, `docs/benchmarks/H2O.md:356`

- [ ] **Step 1: Write the failing check**

The check asserts that SNAP's page no longer names the old oracle path and names the new one, and that H2O's page cites `kermit-generate/src/rng.rs` for the shared generator while keeping `kermit-generate/src/h2o/rng.rs` for the streams.

```bash
bash <<'EOF'
set -e
s=docs/benchmarks/SNAP.md
h=docs/benchmarks/H2O.md
! grep -qF 'snap/counts.rs' "$s"
test "$(grep -cF 'kermit-generate/src/graph/counts.rs' "$s")" -eq 3
grep -qF '`kermit-generate/src/rng.rs` (shared with R-MAT) holds the generator' "$h"
grep -qF '| `kermit-generate/src/rng.rs` | SplitMix64 reproduces' "$h"
grep -qF '| `kermit-generate/src/h2o/rng.rs` | Three streams' "$h"
grep -qF 'and the shared `kermit-generate/src/rng.rs`' "$h"
echo ok
EOF
```

Fails without: the SNAP checks: any of the three `snap/counts.rs` citations is left unrepointed, so the old path is still present or fewer than three `graph/counts.rs` citations exist.
Fails without: the H2O `holds the generator` check: line 187 still names `h2o/rng.rs` as the home of SplitMix64.
Fails without: the two Tests-row checks: the single row mixing the moved and the stream tests is not split into two.
Fails without: the last H2O check: the references list does not name the shared `rng.rs`.

- [ ] **Step 2: Run it to see it fail**

Run the script from the repository root. Expected: prints nothing and exits 1 (the first `! grep -qF` finds `snap/counts.rs` in `docs/benchmarks/SNAP.md`).

- [ ] **Step 3: Edit the two pages**

In `docs/benchmarks/SNAP.md`:

Edit 1 (line 213). Find

```
Every query's `expected` comes from `kermit-generate/src/snap/counts.rs`, which reads
```

and replace it with

```
Every query's `expected` comes from `kermit-generate/src/graph/counts.rs`, which reads
```

Edit 2 (line 288, the Tests table row). Find the start of the row, ``| `kermit-generate/src/snap/counts.rs` | K₄ gives 24,`` and replace ``kermit-generate/src/snap/counts.rs`` with ``kermit-generate/src/graph/counts.rs`` in it, leaving the rest of the row as it is, so it begins ``| `kermit-generate/src/graph/counts.rs` | K₄ gives 24,``.

Edit 3 (line 313). Find

```
- The generator: `kermit-generate/src/snap.rs` and `kermit-generate/src/snap/counts.rs`
```

and replace it with

```
- The generator: `kermit-generate/src/snap.rs` and `kermit-generate/src/graph/counts.rs`
```

In `docs/benchmarks/H2O.md`:

Edit 4 (line 187, the Random numbers section). Find

```
`kermit-generate/src/h2o/rng.rs` holds the generator, in-repo because `rand`'s `StdRng`
```

and replace it with

```
`kermit-generate/src/rng.rs` (shared with R-MAT) holds the generator, and
`kermit-generate/src/h2o/rng.rs` the streams drawn from it, in-repo because `rand`'s `StdRng`
```

Edit 5 (line 336, the Tests table). Find this one row

```
| `kermit-generate/src/h2o/rng.rs` | SplitMix64 reproduces `splitmix64.c`'s outputs for two seeds; three streams' first outputs are pinned and the twelve (column, step) streams differ; `bounded` matches a reference model, including a case that exercises Lemire's rejection loop, stays in range at n = 1, 2ᵏ and 2ᵏ ± 1, and passes a chi-square check on n = 10; `bounded(0)` panics; a shuffle is a permutation and, for 10 and 20 elements from seed 3, equals a reference model's output | always |
```

and replace it with these two rows (the tests of SplitMix64, `bounded` and the shuffle moved with Story 1 to `rng.rs`; the stream test stayed):

```
| `kermit-generate/src/rng.rs` | SplitMix64 reproduces `splitmix64.c`'s outputs for two seeds; `bounded` matches a reference model, including a case that exercises Lemire's rejection loop, stays in range at n = 1, 2ᵏ and 2ᵏ ± 1, and passes a chi-square check on n = 10; `bounded(0)` panics; a shuffle is a permutation and, for 10 and 20 elements from seed 3, equals a reference model's output | always |
| `kermit-generate/src/h2o/rng.rs` | Three streams' first outputs are pinned and the twelve (column, step) streams differ | always |
```

Edit 6 (line 356, the references list). Find

```
- The generator: `kermit-generate/src/h2o/mod.rs`, `kermit-generate/src/h2o/rng.rs` and
  `kermit-generate/src/h2o/keys.rs`
```

and replace it with

```
- The generator: `kermit-generate/src/h2o/mod.rs`, `kermit-generate/src/h2o/rng.rs` (the
  streams), `kermit-generate/src/h2o/keys.rs` and the shared `kermit-generate/src/rng.rs`
```

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 script again. Expected output: `ok`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): repoint SNAP's and H2O's citations at the shared graph and rng modules" -- docs/benchmarks/SNAP.md docs/benchmarks/H2O.md
```

### Task 7.7: The README's `bench gen` examples and USAGE.md's R-MAT section

**Files:**
- Modify: `README.md` (the `bench gen` examples block, the sentence under it and its doc links)
- Modify: `USAGE.md` (a new section after the H2O one, before `## JSON reports`)

- [ ] **Step 1: Write the failing check**

The check asserts that the README's examples block lists the R-MAT command and that its "All N write into" count equals the number of commands listed, that its sentence and links name R-MAT, and that USAGE.md has the new section between the H2O section and `## JSON reports`, with the bench name, the summary line and the committed example.

```bash
bash <<'EOF'
set -e
r=README.md
u=USAGE.md
grep -qF 'kermit bench gen rmat   --scale 16 --tag dev' "$r"
test "$(sed -n '/^### Generate fresh benchmarks/,/^All /p' "$r" | grep -c '^kermit bench gen ')" -eq 6
grep -qF 'All six write into' "$r"
grep -qF '[`docs/benchmarks/RMAT.md`](docs/benchmarks/RMAT.md)' "$r"
grep -qF 'R-MAT draws its graph from a seeded generator' "$r"
h=$(grep -n '^### Generate an H2O join benchmark' "$u" | cut -d: -f1)
m=$(grep -n '^### Generate an R-MAT benchmark (`bench gen rmat`)' "$u" | cut -d: -f1)
j=$(grep -n '^## JSON reports' "$u" | cut -d: -f1)
test "$h" -lt "$m" && test "$m" -lt "$j"
grep -qF 'rmat-<scale>-<tag>' "$u"
grep -qF '[gen rmat] wrote <dir> (relations=1, queries=N)' "$u"
grep -qF 'kermit bench run rmat-example -i all -a all --verify' "$u"
echo ok
EOF
```

Fails without: the first five `README.md` checks: the `rmat` example line, the "All six" count (the block lists six commands after the edit; the old "All four" never matched the five it already listed), the `RMAT.md` link or the R-MAT clause is not added.
Fails without: the `USAGE.md` checks: the section heading is missing or misplaced, or it omits the bench name, the summary line or the committed example.

- [ ] **Step 2: Run it to see it fail**

Run the script from the repository root. Expected: prints nothing and exits 1 (the first `grep -qF` finds no `kermit bench gen rmat` line in `README.md`).

- [ ] **Step 3: Edit the two files**

In `README.md`:

Edit 1. Find the H2O example line

```
kermit bench gen h2o    --scale 10000000 --tag dev   # → h2o-10000000-dev (N = 1e7 is the floor; nothing is downloaded)
```

and replace it with that same line followed by

```
kermit bench gen rmat   --scale 16 --tag dev   # → rmat-16-dev (a synthetic R-MAT graph; nothing is downloaded)
```

Edit 2. Find `All four write into` (at the start of the paragraph under the block) and replace it with `All six write into`.

Edit 3. In the same paragraph, find ``H2O draws its data from a seeded generator in the repo and needs neither a download nor a tool. See`` and replace it with ``H2O draws its data from a seeded generator in the repo and needs neither a download nor a tool; R-MAT draws its graph from a seeded generator in the repo likewise. See``. Then find ``[`docs/benchmarks/H2O.md`](docs/benchmarks/H2O.md), and [`USAGE.md`](USAGE.md)`` and replace it with ``[`docs/benchmarks/H2O.md`](docs/benchmarks/H2O.md), [`docs/benchmarks/RMAT.md`](docs/benchmarks/RMAT.md), and [`USAGE.md`](USAGE.md)``.

In `USAGE.md`:

Edit 4. Find the end of the H2O section and the heading that follows it

```
`kermit bench run h2o -i all -a all --verify` generates on first use.

## JSON reports
```

and replace it with the same two lines of the H2O section, then the new section, then the heading:

````
`kermit bench run h2o -i all -a all --verify` generates on first use.

### Generate an R-MAT benchmark (`bench gen rmat`)

Generates a synthetic R-MAT graph (Chakrabarti, Zhan and Faloutsos, SDM 2004): one
symmetric `edge` relation of 2^`scale` vertices, with SNAP's four queries (`triangle`,
`path3`, `cycle4`, `clique4`), each with an exact `expected` count. Skew and size are
parameters. Nothing is downloaded and no external tool runs: a seeded generator in the
repo draws the graph. Output lands at `~/.cache/kermit/benchmarks/rmat-<scale>-<tag>/`, so
subsequent `bench run` invocations pick it up, and the command prints
`[gen rmat] wrote <dir> (relations=1, queries=N)` on stderr.

```sh
kermit bench gen rmat --scale 16 --tag dev
# → ~/.cache/kermit/benchmarks/rmat-16-dev/
kermit bench run rmat-16-dev -i all -a all --verify
```

`--scale N` (log₂ of the vertex count, 1 to 26) and `--tag` are required; a `--scale`
outside the range is a usage error. Tunables (optional): `--edge-factor F` (default 16:
m = F × 2^scale distinct undirected edges, so 2m rows), `--a`, `--b` and `--c` (the quadrant
probabilities, default 0.57, 0.19 and 0.19, Graph500's skew; `d` is 1 − a − b − c, each of
the four must be at least 0.000001, and each flag takes a whole number of millionths),
`--seed S` (default 1), `--order shuffled|sorted` (default `shuffled`), `--queries
triangle,clique4` for a subset (default all four) and `--output-dir <PATH>` to write
outside the default cache (generated benchmarks placed there are NOT auto-discovered by
`bench list/fetch/run`). Only `scale` is in the name: everything else is recorded in
`meta.json`, so two generations that differ only in skew, seed or order need different tags.

The queries count walks, and `path3` and `cycle4` can have far more answers than
`triangle` and `clique4` on a skewed graph; generation at scale 24 peaks near 17 GB; see
[`docs/benchmarks/RMAT.md`](docs/benchmarks/RMAT.md). The committed `rmat-example` (scale
10, Graph500 skew, `triangle` and `clique4`) needs no `bench gen`:
`kermit bench run rmat-example -i all -a all --verify` generates on first use.

## JSON reports
````

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 script again. Expected output: `ok`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs: the rmat kind in README.md's bench gen examples and USAGE.md" -- README.md USAGE.md
```
