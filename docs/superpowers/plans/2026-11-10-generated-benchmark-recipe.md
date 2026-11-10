# Generated-Benchmark Recipe Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give every generated-benchmark kind one spec type (its YAML block and its `bench gen` flag set) and one `BenchmarkKind` impl shared by `bench gen` and `materialize`, verify every generated benchmark on every cell and optimiser through one hook, and write the recipe for adding a kind into CLAUDE.md.

**Architecture:** `kermit-bench`'s `GeneratorSpec` keeps its six variants, each now wrapping a per-kind struct that derives `clap::Args` behind an optional `clap` feature, with every committed spec hash pinned first. The binary gains `kermit/src/kinds/`, a `BenchmarkKind` trait with one impl per kind, and two generic drivers (`bench::gen::gen` and `materialize::regenerate`) that replace the per-kind functions of `gen.rs` and `materialize.rs`, kind by kind. A test hook runs `bench probe -i all -a all` under every optimiser over a generated cache, and the end-to-end generator tests move onto it.

**Tech Stack:** Rust (nightly, edition 2021), serde / serde_yaml, clap 4 (derive, env), cargo integration tests through the `kermit` binary.

**Spec:** `docs/specs/2026-11-10-generated-benchmark-recipe-design.md`

---

## File structure

| File | Responsibility | Story |
|---|---|---|
| `kermit-bench/tests/spec_hashes.rs` (new) | Pins the `spec_hash` of every committed generator spec and of each kind's omitted-defaults form | S1 |
| `kermit-bench/src/definition.rs` | `GeneratorSpec` over the six per-kind spec structs; each struct's `validate`; clap derives behind the feature | S2, S3 |
| `kermit-bench/src/lib.rs` | Re-exports the six spec structs | S2 |
| `kermit-bench/Cargo.toml`, `kermit/Cargo.toml`, `Cargo.lock` | The optional `clap` dependency and feature of `kermit-bench`, enabled by the binary | S3 |
| `kermit/src/kinds/mod.rs` (new) | `BenchmarkKind`, `NoTools`, `tools_from_env`, the marker re-exports; the cross-kind unit tests | S4–S8, S11 |
| `kermit/src/kinds/{h2o,snap,job,lubm,watdiv}.rs` (new) | One kind's naming, tools, preflight and generation, once (`watdiv.rs` holds `Watdiv` and `WatdivBasic`) | S4–S8 |
| `kermit/src/main.rs` | `mod kinds;`; its tests' spec constructions | S2, S4 |
| `kermit/src/bench/gen.rs` | `GenSubcommand` (spec, tools, target per kind), `GenTarget`, the generic `gen::<K>` driver | S2–S8 |
| `kermit/src/materialize.rs` | Cache classification (unchanged), `dispatch`, `regenerate::<K>`, `kind_name` | S2, S4–S8 |
| `kermit/tests/common/generated.rs` (new), `kermit/tests/common/mod.rs` | The shared hook `assert_every_cell_answers_expected` | S9 |
| `kermit/tests/{snap,h2o,job}_generate.rs`, `kermit/tests/lubm_mini_oracle.rs` | Moved onto the hook; their own kind-specific checks stay | S2, S9, S10 |
| `kermit/tests/cli_snap_gen.rs`, `kermit/tests/cli_gen_scale_range.rs` | The summary-line assertion; `watdiv-basic`'s scale range | S5, S8 |
| `kermit/tests/cli_gen_kinds.rs` (new) | Decision 9: `--force` with a missing tool keeps the drifted cache | S11 |
| `CLAUDE.md`, `benchmarks/README.md`, `docs/benchmarks/{README,WATDIV,LUBM,H2O,SNAP}.md`, `docs/specs/benchmarking-architecture.md`, `USAGE.md`, `ARCHITECTURE.md`, `README.md`, `kermit-rdf/README.md` | The recipe and the documentation the spec lists, plus every doc that lists the `bench gen` flags or the tests the plan moves | S12 |

## Names contract

Names one story defines and a later one uses. The design session wrote these; after it, only `/flow:draft`'s manager edits them.

**Spec structs** (`kermit-bench/src/definition.rs`, S2; re-exported from the crate root). Each derives `Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize`, keeps today's field order and today's serde attributes verbatim, has `pub fn validate(&self) -> Result<(), String>` (the reason only; `validate_generator` wraps it as `BenchError::Invalid { name, reason }`) and `impl From<Self> for GeneratorSpec`:

- `pub struct WatdivSpec { pub scale: u32, pub stress: WatdivStressSpec }` (`#[serde(default)]` on `stress`, as today)
- `pub struct WatdivBasicSpec { pub scale: u32 }`
- `pub struct LubmSpec { pub scale: u32, pub seed: u32, pub threads: u32, pub start_index: u32, pub ontology: String, pub queries: Option<Vec<String>> }`
- `pub struct SnapSpec { pub graph: Option<SnapGraph>, pub url: Option<String>, pub sha256: Option<String>, pub queries: Option<Vec<SnapQuery>> }`
- `pub struct H2oSpec { pub scale: u32, pub seed: u32, pub order: H2oOrder }`
- `pub struct JobSpec { pub template: u8 }`
- `pub enum GeneratorSpec { Watdiv(WatdivSpec), WatdivBasic(WatdivBasicSpec), Lubm(LubmSpec), Snap(SnapSpec), H2o(H2oSpec), Job(JobSpec) }`, with today's `#[serde(tag = "kind", rename_all = "kebab-case")]`.

**The `clap` feature** (S3): `kermit-bench/Cargo.toml` `[features] clap = ["dep:clap"]`, `clap = { version = "4.4", optional = true, features = ["derive", "env"] }`; `kermit/Cargo.toml` depends on `kermit-bench` with `features = ["clap"]`. Under it, each spec struct derives `clap::Args`, `WatdivStressSpec` derives `clap::Args` (flattened into `WatdivSpec` with `#[command(flatten)]`), and `SnapGraph`, `SnapQuery`, `H2oOrder` derive `clap::ValueEnum`. Flag spellings are today's: `--scale`, `--max-query-size`, `--query-count`, `--constants-per-query`, `--allow-join-vertex`, `--seed`, `--threads`, `--start-index`, `--ontology`, `--queries` (comma-delimited, on LUBM and SNAP), `--graph`, `--url`, `--sha256`, `--order`, `--template`. Every clap default equals its serde default. `--template` takes `clap::value_parser!(u8).range(1..=33)`; its error must contain `--template` and `1..=33` (`cli_job_gen.rs:105`). `--scale` keeps `range(1..)` for WatDiv, WatDiv-basic and LUBM and `range(H2O_MIN_SCALE..)` for H2O, so `--scale 0` stays a clap usage error, exit 2 (`cli_gen_scale_range.rs`).

**Kind layer** (`kermit/src/kinds/mod.rs`, S4):

- `pub(crate) trait BenchmarkKind { const KIND: &'static str; type Spec: Into<GeneratorSpec> + Clone; type Tools: clap::Args + clap::FromArgMatches; type Ready; fn bench_name(spec: &Self::Spec, tag: &str) -> anyhow::Result<String>; fn preflight(spec: &Self::Spec, tools: Self::Tools) -> anyhow::Result<Self::Ready>; fn generate(spec: &Self::Spec, ready: &Self::Ready, target: kermit_rdf::generator::Target<'_>) -> anyhow::Result<String>; }`, with the doc comments of the spec's "The kind layer".
- `#[derive(clap::Args, Debug, Clone, Copy, Default)] pub(crate) struct NoTools {}`.
- `pub(crate) fn tools_from_env<T: clap::Args + clap::FromArgMatches>() -> anyhow::Result<T>`: parses `T` from an empty argument list through `T::augment_args(clap::Command::new("kermit"))`.
- Marker unit structs, one per kind, re-exported from `kinds`: `H2o` (S4, `kinds/h2o.rs`), `Snap` (S5, `kinds/snap.rs`), `Job` (S6, `kinds/job.rs`), `Lubm` (S7, `kinds/lubm.rs`), `Watdiv` and `WatdivBasic` (S8, `kinds/watdiv.rs`). `KIND` values: `"h2o"`, `"snap"`, `"job"`, `"lubm"`, `"watdiv"`, `"watdiv-basic"`.
- Per kind, `Tools` / `Ready` / `bench_name`: `H2o`: `NoTools` / `kermit_generate::h2o::KeyPlan` / `h2o-{scale}-{tag}`. `Snap`: `NoTools` / `kermit_generate::snap::SnapSource` / `snap-{graph name or URL stem}-{tag}`. `Job`: `NoTools` / `kermit_generate::job::duckdb::Duckdb` / `job-{template}-{tag}`. `Lubm`: `LubmTools { lubm_jar: Option<PathBuf> }` (`#[arg(long, value_name = "PATH", env = "KERMIT_LUBM_JAR")]`) / `LubmReady { jar: PathBuf, queries: Vec<kermit_rdf::lubm::pipeline::LubmQuerySpec> }` / `lubm-{scale}-{tag}`. `Watdiv` and `WatdivBasic`: `WatdivTools { watdiv_bin: Option<PathBuf>, no_bwrap: bool }` (`#[arg(long, value_name = "PATH", env = "KERMIT_WATDIV_BIN")]`; `#[arg(long, env = "KERMIT_NO_BWRAP", value_parser = clap::builder::FalseyValueParser::new())]`) / `WatdivReady { bin: PathBuf, vendor: PathBuf, use_bwrap: bool }` / `watdiv-stress-{scale}-{tag}`, `watdiv-basic-{scale}-{tag}`.

**`bench gen`** (`kermit/src/bench/gen.rs`, S4 onward):

- `fn gen<K: BenchmarkKind>(spec: K::Spec, tools: K::Tools, target: GenTarget) -> anyhow::Result<()>`, running the spec's seven steps in order.
- `GenTarget::refuse_workspace_name(&self, bench_name: &str) -> anyhow::Result<()>`, split out of `GenTarget::prepare`, keeping its message `--tag {tag:?} produces bench name {bench_name:?} which already exists in the workspace; pick a different tag`; `GenTarget::prepare(&self, kind: &str, bench_name: &str) -> anyhow::Result<PathBuf>` keeps the notes and the directory creation.
- Each `GenSubcommand` variant (`Watdiv`, `WatdivBasic`, `Lubm`, `Snap`, `H2o`, `Job`) is `{ #[command(flatten)] spec: <Kind>Spec, #[command(flatten)] tools: <Tools>, #[command(flatten)] target: GenTarget }`.
- The summary line, matched by tests: `[gen {kind}] wrote {dir} ({summary})` (`cli_job_gen.rs:200` matches `[gen job] wrote`; `cli_snap_gen.rs:251` becomes `[gen snap] wrote` in S5).
- The binary test `required_flags_parse_as_required_yaml_keys` (S3: `snap`, `h2o`, `job`; S7 adds `lubm`; S8 adds `watdiv`, `watdiv-basic`) and its helper `fn parse_gen(args: &[&str]) -> GeneratorSpec`, in `gen.rs`'s tests module.

**`materialize`** (`kermit/src/materialize.rs`, S4 onward):

- `fn dispatch(spec: &GeneratorSpec, clear: &dyn Fn() -> std::io::Result<()>, bench_name: &str, out_dir: &Path, spec_hash: &str) -> anyhow::Result<()>`. `clear` removes a drifted or outdated cache when `materialize` decided to regenerate one (if it exists), then creates `out_dir`. An arm not yet moved to a kind calls `clear()` and then its old `run_<kind>`; S8 removes the last such arm.
- `fn regenerate<K: BenchmarkKind>(spec: &K::Spec, clear: &dyn Fn() -> std::io::Result<()>, bench_name: &str, out_dir: &Path, spec_hash: &str) -> anyhow::Result<()>`: `tools_from_env::<K::Tools>()`, `K::preflight`, `clear()`, then `K::generate` with `Target { out_dir, bench_name, tag: bench_name, spec_hash: Some(spec_hash) }`.
- `pub(crate) fn kind_name(spec: &GeneratorSpec) -> &'static str`, an exhaustive match returning each arm's `K::KIND`.

**Preflight messages** (unit- and CLI-tested): a missing WatDiv binary names `--watdiv-bin` and `KERMIT_WATDIV_BIN`; a missing LUBM jar keeps today's message, which names `--lubm-jar / KERMIT_LUBM_JAR`; a missing DuckDB keeps `Duckdb::locate`'s message, which names `KERMIT_DUCKDB_BIN` (`cli_job_gen.rs:142`); an unknown LUBM query is `unknown LUBM query: {name}` in `preflight`, a defensive guard only: `LubmSpec::validate` runs first on both paths and refuses an unknown name as `lubm generator query '{name}' is not one of q1..q14`, the message a user sees.

**Tests:**

- `kermit-bench/tests/spec_hashes.rs` (S1): `committed_specs_keep_their_hashes`, `omitted_defaults_hash_as_written_defaults`, and `#[ignore] print_committed_spec_hashes`, which prints the table in the test's source format.
- `kermit/tests/common/generated.rs` (S9), registered in `common/mod.rs` under `#[allow(dead_code)]`: `pub fn bench_dir(cache_home: &Path, bench: &str) -> PathBuf` (`<cache_home>/kermit/benchmarks/<bench>`) and `pub fn assert_every_cell_answers_expected(cache_home: &Path, bench: &str)`. It reuses `common::cli::{kermit_bin, reports_of}`.
- `kermit/src/kinds/mod.rs` tests (S11): `kinds_agree_across_yaml_cli_and_dispatch`, `tool_flags_name_their_environment_variables`.
- `kermit/tests/cli_gen_kinds.rs` (S11): `force_with_a_missing_lubm_jar_keeps_the_drifted_cache`, `force_with_a_missing_watdiv_binary_keeps_the_drifted_cache`.

**Settled while drafting** (`/flow:draft`, 2026-11-10):

- After S3, `GenSubcommand::{Snap, H2o, Job}` are `{ #[command(flatten)] spec: <Kind>Spec, #[command(flatten)] target: GenTarget }`, run by `run_gen_<kind>(spec: <Kind>Spec, target: GenTarget)`; each kind story adds `tools` and deletes its `run_gen_<kind>`. S4 adds a `target.refuse_workspace_name(&bench_name)?` call before `prepare` in the still-present `run_gen_snap` and `run_gen_job`, which S5 and S6 delete with them.
- `parse_gen(args)` prepends `["kermit", "bench", "gen"]`, so each case's `args` start with the subcommand (`parse_gen(&["h2o", "--scale", "10000000", "--tag", "t"])`). S3 leaves its `Watdiv`, `WatdivBasic` and `Lubm` arms panicking. S7 replaces the `Lubm` arm and adds its case to `required_flags_parse_as_required_yaml_keys`; S8 does the same for `Watdiv` and `WatdivBasic`. No story adds a separate per-kind parse test.
- `kind_name`'s arms are written `GeneratorSpec::<Variant> { .. } => …`. S4 writes `H2o::KIND` for H2O and string literals for the kinds not yet moved; each kind story (S5–S8) replaces its own arms' literals with `<Marker>::KIND`. `materialize` adds the context `the {kind} generator` (from `kind_name`) to a generator failure, so a failure reads `generator pipeline failed: the h2o generator: …`.
- S4's test-only modules in `kermit/src/kinds/mod.rs` are `kinds::testing` (the `Probe` kind over `H2oSpec`, recording the order of `preflight`, `clear`, the output-directory creation and `generate`) and `kinds::env_tests`; S11's module is `kinds::tests`.
- `kermit/src/bench/gen.rs`'s module doc: S8, the last kind to give up its own `--tag` / `--output-dir`, rewrites the sentence saying `watdiv` and `lubm` take their own output flags.
- `docs/benchmarks/H2O.md:31` and `docs/benchmarks/SNAP.md:29` quote the old summary line (`<kind> benchmark written to <dir>`); S12 rewrites both to `[gen <kind>] wrote <dir> (<summary>)` and lists them in its Files.
- **Imports in `kermit/src/materialize.rs`.** When a kind story turns its `dispatch` arm into `GeneratorSpec::<Variant>(spec)`, it removes that kind's spec struct (and any value enum it named there: `H2oOrder` in S4; `WatdivStressSpec` in S8) from the top-level `use kermit_bench::{…}` and adds each one `materialize`'s `mod tests` still uses to that module's own `use` (S4: `H2oSpec`, `H2oOrder`; S5: `SnapSpec` if used; S6: `JobSpec`; S7: `LubmSpec`; S8: `WatdivSpec`, `WatdivBasicSpec`, `WatdivStressSpec`). No story leaves a name in the top-level import that only tests use. Each story states its import edit as a removal or addition of named items, never as a full quoted `use` line, so the order in which S4–S8 land cannot break a later quote.
- **Re-exports from `kinds`.** A story re-exports from `kermit/src/kinds/mod.rs` only what its own task already uses outside `kinds`: S8 re-exports `WatdivTools` in the task that first names it in `gen.rs`, not earlier.
- **Named texts.** Later stories quote these as they stand after the earlier story; a fixer leaves each unchanged: S2's `kermit_bench` imports in `kermit/tests/snap_generate.rs` (`SnapGraph, SnapQuery, SnapSpec`) and `kermit/tests/h2o_generate.rs` (multi-line, with `H2oSpec`), quoted by S9; S3's `parse_gen` arm `Watdiv { .. } | Lubm { .. }` (S7 splits it) and S7's remaining `Watdiv` panic arm (S8 replaces it); S3's `required_flags_parse_as_required_yaml_keys` cases (S7, S8 append); S4's rewritten `gen.rs` module doc (S8 edits it); S4's `kind_name` literal arms (S5–S8 each replace their own).
- **Other docs (S12).** `USAGE.md` (the `bench gen` sections: `watdiv-basic`, LUBM's `--queries`, `KERMIT_NO_BWRAP`'s boolean meaning), `ARCHITECTURE.md` (the `bench gen { … }` list gains `watdiv-basic`; `materialize`'s description names the kind layer), `README.md` (the `bench gen` examples gain `watdiv-basic`), CLAUDE.md's JOB-generation gotcha (it cites `run_gen_job`, which S6 deletes), and the Tests tables of `docs/benchmarks/H2O.md` and `SNAP.md` (the tests S3–S5 delete or move: `h2o_clap_names_match_the_spec_names`, `h2o_bench_name_is_scale_and_tag`, `snap_clap_names_match_the_spec_names`, `snap_bench_name_follows_the_graph_or_the_url_stem`).

**Design stage:** /flow:draft session 33fad552-fc2c-4615-8946-51050fbbb55a, 2026-11-10T10:49:52Z to 2026-11-10T11:08:40Z UTC: $21.54 logged, $21.65 with estimated thinking; 8,242 plan lines, $2.61 per 1,000 lines.

## Stories

- **Story 1** — Pin every committed spec hash.

  Adds `kermit-bench/tests/spec_hashes.rs` on today's code, before any refactor. `committed_specs_keep_their_hashes` reads every `benchmarks/*.yml` (workspace root = `CARGO_MANIFEST_DIR`'s parent) that has a `generator:` block, asserts there are exactly 42, and compares each `GeneratorSpec::spec_hash` with a recorded table, failing with the file and both hashes. `omitted_defaults_hash_as_written_defaults` checks, per kind, that a YAML spec with only its required keys hashes as the same spec with every default written out, and records that hash too. The table is not invented: the developer writes the ignored `print_committed_spec_hashes`, runs it on today's code (`cargo test -p kermit-bench --test spec_hashes -- --ignored --nocapture`), and pastes its output into the table. The pin must be green before Story 2 starts.

  - **Developer:** junior-dev
  - **Files:** `kermit-bench/tests/spec_hashes.rs`
  - **Interfaces:** exposes the pin every later story keeps green; uses `kermit_bench::{BenchmarkDefinition, GeneratorSpec}` and `GeneratorSpec::spec_hash` as they are today
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes`
  - **Review:** deep (load-bearing for every cache; a vacuous pin would pass silently)
  - **Reading:** spec "Spec hashes", "Premises (checked 2026-11-10)"; `kermit-bench/src/definition.rs:54-150,318-330`; `kermit-bench/src/lib.rs`

- **Story 2** — Wrap each kind's fields in a spec struct.

  Turns `GeneratorSpec`'s six struct variants into newtype variants over `WatdivSpec`, `WatdivBasicSpec`, `LubmSpec`, `SnapSpec`, `H2oSpec` and `JobSpec`, with the fields, their order and their serde attributes moved verbatim, so every spec serializes and hashes as before (Story 1's pin stays green). Each struct gets `validate`, the body of its `validate_generator` arm returning the reason, and a `From` impl; `validate_generator` becomes one line per kind. Every construction and match of a struct variant moves to the new syntax: `definition.rs`'s own tests, `materialize.rs`, `bench/gen.rs`, `main.rs`'s tests, `h2o_generate.rs` and `snap_generate.rs`. No behaviour changes; no clap yet.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-bench/src/definition.rs`, `kermit-bench/src/lib.rs`, `kermit/src/materialize.rs`, `kermit/src/bench/gen.rs`, `kermit/src/main.rs`, `kermit/tests/h2o_generate.rs`, `kermit/tests/snap_generate.rs`
  - **Interfaces:** exposes the six spec structs, their `validate` and `From` impls, re-exported from `kermit_bench`; uses Story 1's pin
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench && cargo test -p kermit --no-run'`
  - **Review:** deep (the hash-preserving refactor the whole design rests on)
  - **Reading:** spec "Spec types", "Spec hashes", names contract "Spec structs"; `kermit-bench/src/definition.rs:1-330,596-770`; `kermit/src/materialize.rs:270-330`

- **Story 3** — The spec is the flag set for SNAP, H2O and JOB.

  Adds `kermit-bench`'s optional `clap` feature, enabled by the binary, and derives `clap::Args` on all six spec structs and `WatdivStressSpec` and `clap::ValueEnum` on `SnapGraph`, `SnapQuery` and `H2oOrder`, with the attributes the names contract lists. `GenSubcommand::{Snap, H2o, Job}` flatten their spec struct beside `GenTarget` (their `tools` field arrives with their kind story); `run_gen_snap`, `run_gen_h2o` and `run_gen_job` take the spec struct. `SnapGraphArg`, `SnapQueryArg`, `H2oOrderArg`, their `From` impls and their name-pinning tests are deleted. `required_flags_parse_as_required_yaml_keys` gets its `snap`, `h2o` and `job` cases. WatDiv's and LUBM's subcommands are untouched until Stories 7 and 8. `kermit-bench` must still build, lint and document without the feature.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-bench/Cargo.toml`, `kermit-bench/src/definition.rs`, `kermit/Cargo.toml`, `Cargo.lock`, `kermit/src/bench/gen.rs`
  - **Interfaces:** exposes the clap derives and `parse_gen`; uses Story 2's spec structs
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo clippy -p kermit-bench --all-targets -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo test -p kermit --bin kermit gen && cargo test -p kermit --test cli_snap_gen --test cli_job_gen --test cli_gen_scale_range'`
  - **Review:** deep
  - **Reading:** spec "The `clap` feature", Decision 4, names contract "The `clap` feature"; `kermit/src/bench/gen.rs:1-360,700-922`; `kermit/tests/cli_job_gen.rs:95-130`; `kermit/tests/cli_gen_scale_range.rs`

- **Story 4** — The kind layer, with H2O as its first kind.

  Creates `kermit/src/kinds/mod.rs` (the trait, `NoTools`, `tools_from_env`) and `kermit/src/kinds/h2o.rs`, and registers `mod kinds;` in `main.rs`. Adds the generic `gen::<K>` driver (splitting `GenTarget::refuse_workspace_name` out of `prepare`) and, in `materialize.rs`, `dispatch`'s `clear` parameter, `regenerate::<K>` and `kind_name`: `materialize` no longer removes a drifted or outdated cache itself, it passes a `clear` that does, so a kind's `preflight` runs before the removal (Decision 9). The arms not yet moved call `clear()` and then their old function. H2O's `GenSubcommand` variant gains `tools: NoTools`, its `run` and `dispatch` arms call the drivers, and `run_h2o` and `run_gen_h2o` are deleted. `bench gen h2o`'s summary becomes `[gen h2o] wrote …`. Unit tests in `kinds/h2o.rs`: its `bench_name`.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/kinds/mod.rs`, `kermit/src/kinds/h2o.rs`, `kermit/src/main.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`
  - **Interfaces:** exposes `BenchmarkKind`, `NoTools`, `tools_from_env`, `gen::<K>`, `regenerate::<K>`, `dispatch`'s `clear`, `kind_name`, `GenTarget::refuse_workspace_name`; uses Stories 2–3's `H2oSpec` and its clap derive
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test h2o_generate --test cli_gen_scale_range'`
  - **Review:** deep (the drivers and the reordered cache removal every later kind uses)
  - **Reading:** spec "The kind layer", "`bench gen`", "`materialize`", Decisions 8, 9, 11; names contract "Kind layer", "`bench gen`", "`materialize`"; `kermit/src/materialize.rs:180-330,476-500`; `kermit/src/bench/gen.rs:17-64,600-650`

- **Story 5** — SNAP onto the kind layer.

  Adds `kermit/src/kinds/snap.rs`: `bench_name` (today's `snap_bench_name`, whose tests move here), `preflight` resolving the `SnapSource`, `generate` calling `kermit_generate::run` with the summary `relations=…, queries=…`. SNAP's `GenSubcommand` variant gains `tools: NoTools`; its `run` and `dispatch` arms call the drivers; `run_snap`, `run_gen_snap` and `snap_bench_name` are deleted. `cli_snap_gen.rs:251`'s `snap benchmark written to` becomes `[gen snap] wrote` (Decision 11).

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/kinds/snap.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`, `kermit/tests/cli_snap_gen.rs`
  - **Interfaces:** exposes the `Snap` marker; uses Story 4's trait and drivers
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_snap_gen --test snap_generate'`
  - **Review:** light (moves an existing kind onto Story 4's reviewed drivers)
  - **Reading:** spec "The kind layer" (its table), Decision 11; `kermit/src/materialize.rs:456-480`; `kermit/src/bench/gen.rs:520-600,760-922`; `kermit/tests/cli_snap_gen.rs:240-255`

- **Story 6** — JOB onto the kind layer.

  Adds `kermit/src/kinds/job.rs`: `preflight` is `Duckdb::locate()` (it reads `KERMIT_DUCKDB_BIN`, then `PATH`; no flag is added), and `generate` runs `raw::ensure` on `raw::default_raw_dir()`, then `kermit_generate::run`, with the summary `relations=…, queries=…`. The template range is now clap's (Story 3), so `run_gen_job`'s `TEMPLATES` check goes with it. JOB's `GenSubcommand` variant gains `tools: NoTools`; its `run` and `dispatch` arms call the drivers; `run_job` and `run_gen_job` are deleted. `cli_job_gen.rs`'s order holds: a bad template or tag fails before DuckDB is looked for, and a missing DuckDB fails before the output directory is made.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/kinds/job.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`
  - **Interfaces:** exposes the `Job` marker; uses Story 4's trait and drivers
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_job_gen --test job_generate'`
  - **Review:** light (moves an existing kind onto Story 4's reviewed drivers; `cli_job_gen.rs` pins the order)
  - **Reading:** spec "The kind layer" (its table and the `raw::ensure` paragraph); `kermit/src/materialize.rs:500-520,790-850`; `kermit/src/bench/gen.rs:650-700`; `kermit/tests/cli_job_gen.rs:1-215`

- **Story 7** — LUBM onto the kind layer, with `--queries`.

  Adds `kermit/src/kinds/lubm.rs` with `LubmTools` and `LubmReady`: `preflight` resolves the jar (flag, then `KERMIT_LUBM_JAR`, then `vendored_lubm_jar()`; missing is today's error) and selects the queries (`lubm_query_specs(lubm_reference_applies(…))`, filtered by `spec.queries`, an unknown name being `unknown LUBM query: {name}`); `generate` runs `run_lubm_pipeline` with today's summary fields. LUBM's `GenSubcommand` variant becomes spec, tools and target, which adds `--queries` (Decision 6) and replaces its own `--tag` / `--output-dir` with `GenTarget`'s, same spellings. Its `run` and `dispatch` arms call the drivers; `run_lubm` and `run_gen_lubm` are deleted. `required_flags_parse_as_required_yaml_keys` gains its `lubm` case.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/kinds/lubm.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`
  - **Interfaces:** exposes the `Lubm` marker, `LubmTools`; uses Story 4's trait and drivers and Story 3's `parse_gen`
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test lubm_mini_oracle --test lubm_cardinalities'`
  - **Review:** deep (a new flag, and the tool fallback order on both paths)
  - **Reading:** spec "The kind layer", Decisions 6, 8; names contract "Kind layer" (LUBM), "Preflight messages"; `kermit/src/materialize.rs:400-456`; `kermit/src/bench/gen.rs:186-235,435-518`

- **Story 8** — WatDiv and WatDiv-basic onto the kind layer.

  Adds `kermit/src/kinds/watdiv.rs` with `WatdivTools` (`KERMIT_NO_BWRAP` through `FalseyValueParser`, Decision 7) and `WatdivReady`, shared by the `Watdiv` and `WatdivBasic` markers: `preflight` resolves the binary (flag, then `KERMIT_WATDIV_BIN`, then the vendored path; missing names `--watdiv-bin` and `KERMIT_WATDIV_BIN`), `generate` runs `run_pipeline` or `run_basic_pipeline` with today's driver inputs and summary fields. `GenSubcommand::Watdiv` becomes spec, tools and target (validation and the non-empty note now run, Decision 8), and `GenSubcommand::WatdivBasic` is new (Decision 5). Their `run` and `dispatch` arms call the drivers; `run_watdiv`, `run_watdiv_basic` and `run_gen_watdiv` are deleted, and with them `materialize.rs`'s `KERMIT_NO_BWRAP` reads and `dispatch`'s last `clear()`-then-old-function arm. `cli_gen_scale_range.rs` gains `watdiv-basic`; `required_flags_parse_as_required_yaml_keys` gains `watdiv` and `watdiv-basic`.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/kinds/watdiv.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`, `kermit/tests/cli_gen_scale_range.rs`
  - **Interfaces:** exposes the `Watdiv` and `WatdivBasic` markers, `WatdivTools`; uses Story 4's trait and drivers and Story 3's `parse_gen`
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_watdiv_gen --test cli_gen_scale_range --test watdiv_correctness'`
  - **Review:** deep (a changed environment-variable meaning, a new subcommand, the last kind)
  - **Reading:** spec "The kind layer", Decisions 5, 7, 8; names contract "Kind layer" (WatDiv); `kermit/src/materialize.rs:330-400`; `kermit/src/bench/gen.rs:138-186,365-435`; `kermit/tests/cli_watdiv_gen.rs`

- **Story 9** — The shared hook, and SNAP and H2O onto it.

  Adds `kermit/tests/common/generated.rs` with `bench_dir` and `assert_every_cell_answers_expected`, as the spec's "The shared hook" describes: it fails, naming the query, when a query lacks `expected`; runs `bench probe <bench> -i all -a all --optimiser <o> --report-json <tmp>` once per `Optimiser::value_variants()` with `XDG_CACHE_HOME=<cache_home>`, `KERMIT_WORKSPACE` at a temporary directory holding an empty `benchmarks/`, and `CRITERION_HOME` in a temporary directory; requires exit 0, `verified: true` on every report row, and every query under every `(data_structure, algorithm)` pair present; and skips with a stderr line off Linux. `snap_generate.rs` and `h2o_generate.rs` generate into `bench_dir(…)` and call the hook once per fixture; their `cell_mismatches` and hand-listed cells are deleted, and their kind-specific checks stay.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/tests/common/generated.rs`, `kermit/tests/common/mod.rs`, `kermit/tests/snap_generate.rs`, `kermit/tests/h2o_generate.rs`
  - **Interfaces:** exposes `bench_dir`, `assert_every_cell_answers_expected`; uses `common::cli::{kermit_bin, reports_of}`
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test snap_generate --test h2o_generate`
  - **Review:** deep (a correctness check that must not pass vacuously)
  - **Reading:** spec "The shared hook", "Existing tests moved onto it", Decision 12; `kermit/tests/common/cli.rs`; `kermit/tests/snap_generate.rs`; `kermit/tests/h2o_generate.rs`; `kermit/tests/common/mod.rs`

- **Story 10** — JOB and LUBM onto the hook.

  `job_generate.rs` generates each template into `bench_dir(…)` and calls the hook (its private `mismatches` and hand-listed cells go; the DuckDB skip, the hand-derived relations and the recount stay). `lubm_mini_oracle.rs` passes its hand-counted answers as each `LubmQuerySpec`'s `expected_cardinality`, generates into `bench_dir(…)`, and calls the hook, so its 14 queries run on all four cells; its seek-strategy loop and its derivation table stay. If a hash cell disagrees because a repeated triple survives partitioning, the developer reports it as a finding (BLOCKED, with the counts) instead of changing a count or dropping a cell.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/tests/job_generate.rs`, `kermit/tests/lubm_mini_oracle.rs`
  - **Interfaces:** uses Story 9's `bench_dir` and `assert_every_cell_answers_expected`
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test job_generate --test lubm_mini_oracle`
  - **Review:** deep (LUBM's first run on the hash cells may surface a real finding)
  - **Reading:** spec "Existing tests moved onto it"; `kermit/tests/job_generate.rs:380-600`; `kermit/tests/lubm_mini_oracle.rs`

- **Story 11** — The cross-kind tests and Decision 9's CLI test.

  In `kermit/src/kinds/mod.rs`'s tests: `kinds_agree_across_yaml_cli_and_dispatch` (the set of `kind` values across the committed `benchmarks/*.yml` equals the set of `bench gen` subcommands read from `Cli::command()`, and `kind_name` of each committed spec equals its YAML `kind`) and `tool_flags_name_their_environment_variables` (every `Tools` argument's `Arg::get_env` against the table `KERMIT_WATDIV_BIN`, `KERMIT_NO_BWRAP`, `KERMIT_LUBM_JAR`, setting no environment variable). New `kermit/tests/cli_gen_kinds.rs`: a cache under `XDG_CACHE_HOME` whose `meta.json` `spec_hash` differs from its workspace YAML's (`KERMIT_WORKSPACE`), then `bench run --force` with `KERMIT_LUBM_JAR=/nonexistent` (and, in the second test, `KERMIT_WATDIV_BIN=/nonexistent`) exits 1 and leaves the cache directory byte-identical. Linux only, as the other tests that set `XDG_CACHE_HOME`.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/kinds/mod.rs`, `kermit/tests/cli_gen_kinds.rs`
  - **Interfaces:** uses `kind_name`, `Cli`, every kind's `Tools`
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit kinds && cargo test -p kermit --test cli_gen_kinds'`
  - **Review:** deep
  - **Reading:** spec "Tying the kinds together", "Spec and kind tests", "CLI tests", Decision 9; `kermit/src/materialize.rs:180-240`; `kermit/tests/cli_snap_gen.rs:1-60`

- **Story 12** — The recipe and the documentation.

  Writes CLAUDE.md's "Adding a static benchmark" (today's text) and "Adding a generated benchmark" (the spec's recipe, steps 0–9) in "Extending the System", plus the Build Commands lines for `bench gen watdiv-basic` and `bench gen lubm --queries`, the kind layer in the `kermit` architecture entry, and the declarative-generator gotcha naming `kermit/src/kinds/`. Then every edit of the spec's "Documentation" section: `benchmarks/README.md`, `docs/benchmarks/README.md`, `docs/benchmarks/WATDIV.md`, `docs/benchmarks/LUBM.md`, `docs/specs/benchmarking-architecture.md`. Docs only.

  - **Developer:** intermediate-dev
  - **Files:** `CLAUDE.md`, `benchmarks/README.md`, `docs/benchmarks/README.md`, `docs/benchmarks/WATDIV.md`, `docs/benchmarks/LUBM.md`, `docs/benchmarks/H2O.md`, `docs/benchmarks/SNAP.md`, `docs/specs/benchmarking-architecture.md`, `USAGE.md`, `ARCHITECTURE.md`, `README.md`, `kermit-rdf/README.md`
  - **Interfaces:** documents every name of Stories 1–11
  - **Verify:** `bash -c 'grep -q "^### Adding a generated benchmark" CLAUDE.md && grep -q "^### Adding a static benchmark" CLAUDE.md && ! grep -n "generator-driven RDF" docs/benchmarks/README.md'`
  - **Review:** light (docs only; checked against the spec's recipe)
  - **Reading:** spec "The recipe (CLAUDE.md, \"Extending the System\")", "Documentation"; `CLAUDE.md` (sections "Extending the System", "Build Commands", "Gotchas"); `benchmarks/README.md:55-115,250-262`; `docs/benchmarks/README.md`

<!-- plan_join: the stories below are generated from the drafts; edit the drafts, then re-join -->

## Story 1: Pin every committed spec hash

- **Developer:** junior-dev
- **Files:** `kermit-bench/tests/spec_hashes.rs`
- **Interfaces:** exposes the pin every later story keeps green; uses `kermit_bench::{BenchmarkDefinition, GeneratorSpec}` and `GeneratorSpec::spec_hash` as they are today
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes`
- **Review:** deep (load-bearing for every cache; a vacuous pin would pass silently)

Adds `kermit-bench/tests/spec_hashes.rs` on today's code, before any refactor. `committed_specs_keep_their_hashes` reads every `benchmarks/*.yml` that has a `generator:` block (the workspace root is the parent of `CARGO_MANIFEST_DIR`), asserts there are exactly 42, and compares each `GeneratorSpec::spec_hash` with a recorded table, failing with the file and both hashes. `omitted_defaults_hash_as_written_defaults` checks, per kind, that a YAML spec with only its required keys parses to the same spec, and hashes the same, as the spec with every default written out, that changing one default moves the hash, and records the hash of each kind's bare form. The two tables are not invented: the ignored `print_committed_spec_hashes` prints them in the test's source format from today's code, and the developer pastes its output over the two empty tables. The pin must be green before Story 2 starts. No landmine marker is in this code.

### Task 1.1: The spec-hash pin

**Files:**
- Create: `kermit-bench/tests/spec_hashes.rs`
- Test: `kermit-bench/tests/spec_hashes.rs`

- [ ] **Step 1: Write the failing test**

Create `kermit-bench/tests/spec_hashes.rs` with this content. The two tables start empty, so the pin fails until Step 3 fills them from the program's own output.

```rust
//! Pins the `spec_hash` of every committed generator spec.
//!
//! `GeneratorSpec::spec_hash` is the SHA-256 of the spec's YAML serialization,
//! and `materialize` compares it with each cache's `meta.json`. A change to
//! how any committed spec serializes would make every cache of that kind
//! `SpecDrift`, refused without `--force`. These tests record the hash of each
//! committed spec, and of each kind's bare form, so a refactor of the spec
//! types cannot move one unnoticed.
//!
//! The tables below are printed by `print_committed_spec_hashes`
//! (`cargo test -p kermit-bench --test spec_hashes -- --ignored --nocapture`),
//! never typed by hand. Regenerate them only for a deliberate change to a
//! spec's serialization, which also needs a `META_SCHEMA_VERSION` bump and an
//! `OUTDATED_BEFORE` floor.

use {
    kermit_bench::{BenchmarkDefinition, GeneratorSpec},
    std::{collections::BTreeMap, fs, path::Path},
};

/// The `benchmarks/*.yml` files that carry a `generator:` block: 33 JOB
/// templates, two each of H2O, SNAP, LUBM and WatDiv, and `watdiv-basic`.
const COMMITTED_SPEC_COUNT: usize = 42;

/// `(file name, spec_hash)` of every committed generator spec.
const COMMITTED: &[(&str, &str)] = &[];

/// `(kind, spec_hash)` of each kind's bare form in `KIND_FORMS`.
const OMITTED_DEFAULTS: &[(&str, &str)] = &[];

/// One kind's spec written three ways, as the text under `generator:`.
struct KindForms {
    /// The `kind:` value.
    kind: &'static str,
    /// Only the keys the kind requires.
    omitted: &'static str,
    /// The same spec with every default written out.
    written: &'static str,
    /// The bare form with one default changed, when the kind has a default.
    changed: Option<&'static str>,
}

const KIND_FORMS: &[KindForms] = &[
    KindForms {
        kind: "watdiv",
        omitted: "kind: watdiv\nscale: 7\n",
        written: "kind: watdiv\nscale: 7\nstress:\n  max_query_size: 5\n  query_count: 20\n  \
                  constants_per_query: 2\n  allow_join_vertex: false\n",
        changed: Some("kind: watdiv\nscale: 7\nstress:\n  query_count: 21\n"),
    },
    KindForms {
        kind: "watdiv-basic",
        omitted: "kind: watdiv-basic\nscale: 7\n",
        written: "kind: watdiv-basic\nscale: 7\n",
        changed: None,
    },
    KindForms {
        kind: "lubm",
        omitted: "kind: lubm\nscale: 2\n",
        written: "kind: lubm\nscale: 2\nseed: 0\nthreads: 1\nstart_index: 0\nontology: \
                  \"http://www.lehigh.edu/~zhp2/2004/0401/univ-bench.owl\"\n",
        changed: Some("kind: lubm\nscale: 2\nseed: 1\n"),
    },
    KindForms {
        kind: "snap",
        omitted: "kind: snap\ngraph: com-amazon\n",
        written: "kind: snap\ngraph: com-amazon\n",
        changed: None,
    },
    KindForms {
        kind: "h2o",
        omitted: "kind: h2o\nscale: 10000000\n",
        written: "kind: h2o\nscale: 10000000\nseed: 108\norder: shuffled\n",
        changed: Some("kind: h2o\nscale: 10000000\nseed: 109\n"),
    },
    KindForms {
        kind: "job",
        omitted: "kind: job\ntemplate: 6\n",
        written: "kind: job\ntemplate: 6\n",
        changed: None,
    },
];

/// The spec a `generator:` block names, parsed and validated through a
/// definition that holds nothing else.
fn spec_of(block: &str) -> GeneratorSpec {
    let indented: String = block.lines().map(|line| format!("  {line}\n")).collect();
    let yaml = format!("name: pinned\ndescription: \"pinned\"\ngenerator:\n{indented}");
    let def: BenchmarkDefinition =
        serde_yaml::from_str(&yaml).unwrap_or_else(|error| panic!("{block:?}: {error}"));
    def.validate()
        .unwrap_or_else(|error| panic!("{block:?}: {error}"));
    def.generator.expect("the block names a generator")
}

/// `(file name, spec_hash)` of every `benchmarks/*.yml` with a `generator:`
/// block, sorted by file name.
fn committed_hashes() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("benchmarks");
    let mut found = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("yml") {
            continue;
        }
        let file = path.file_name().unwrap().to_str().unwrap().to_string();
        let text = fs::read_to_string(&path).unwrap();
        let def: BenchmarkDefinition =
            serde_yaml::from_str(&text).unwrap_or_else(|error| panic!("{file}: {error}"));
        if let Some(spec) = def.generator {
            found.push((file, spec.spec_hash()));
        }
    }
    found.sort();
    found
}

#[test]
fn committed_specs_keep_their_hashes() {
    let actual = committed_hashes();
    assert_eq!(
        actual.len(),
        COMMITTED_SPEC_COUNT,
        "the number of committed generator specs changed: add or remove it in the pin"
    );
    assert_eq!(
        COMMITTED.len(),
        COMMITTED_SPEC_COUNT,
        "the pin holds {} entries, not {COMMITTED_SPEC_COUNT}: regenerate it with \
         `print_committed_spec_hashes`",
        COMMITTED.len()
    );
    let pinned: BTreeMap<&str, &str> = COMMITTED.iter().copied().collect();
    assert_eq!(pinned.len(), COMMITTED.len(), "a file is pinned twice");
    for (file, hash) in &actual {
        let expected = pinned
            .get(file.as_str())
            .unwrap_or_else(|| panic!("{file} is not pinned (its spec_hash is {hash})"));
        assert_eq!(
            hash, expected,
            "{file}: spec_hash is {hash} but the pin records {expected}"
        );
    }
}

#[test]
fn omitted_defaults_hash_as_written_defaults() {
    let pinned: BTreeMap<&str, &str> = OMITTED_DEFAULTS.iter().copied().collect();
    assert_eq!(
        pinned.len(),
        KIND_FORMS.len(),
        "the pin holds {} kinds, not {}: regenerate it with `print_committed_spec_hashes`",
        pinned.len(),
        KIND_FORMS.len()
    );
    for forms in KIND_FORMS {
        let kind = forms.kind;
        let omitted = spec_of(forms.omitted);
        let written = spec_of(forms.written);
        assert_eq!(omitted, written, "{kind}: omitted and written specs differ");
        let hash = omitted.spec_hash();
        assert_eq!(
            hash,
            written.spec_hash(),
            "{kind}: omitting the defaults changes the hash"
        );
        if let Some(changed) = forms.changed {
            assert_ne!(
                hash,
                spec_of(changed).spec_hash(),
                "{kind}: changing a default leaves the hash unchanged"
            );
        }
        let expected = pinned
            .get(kind)
            .unwrap_or_else(|| panic!("{kind} is not pinned (its spec_hash is {hash})"));
        assert_eq!(
            &hash, expected,
            "{kind}: spec_hash is {hash} but the pin records {expected}"
        );
    }
}

/// Prints `COMMITTED` and `OMITTED_DEFAULTS` as they appear in this file. Run
/// by hand on code whose serialization is the one to keep.
#[test]
#[ignore = "prints the pin tables; run by hand"]
fn print_committed_spec_hashes() {
    println!("/// `(file name, spec_hash)` of every committed generator spec.");
    println!("const COMMITTED: &[(&str, &str)] = &[");
    for (file, hash) in committed_hashes() {
        println!("    (\"{file}\", \"{hash}\"),");
    }
    println!("];");
    println!();
    println!("/// `(kind, spec_hash)` of each kind's bare form in `KIND_FORMS`.");
    println!("const OMITTED_DEFAULTS: &[(&str, &str)] = &[");
    for forms in KIND_FORMS {
        println!(
            "    (\"{}\", \"{}\"),",
            forms.kind,
            spec_of(forms.omitted).spec_hash()
        );
    }
    println!("];");
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes`

Expected: the file compiles and two tests fail, one ignored:

```
test committed_specs_keep_their_hashes ... FAILED
test omitted_defaults_hash_as_written_defaults ... FAILED
test print_committed_spec_hashes ... ignored, prints the pin tables; run by hand
...
the pin holds 0 entries, not 42: regenerate it with `print_committed_spec_hashes`
...
the pin holds 0 kinds, not 6: regenerate it with `print_committed_spec_hashes`
```

If the first test instead fails on the count of committed specs (`left: N`, `right: 42`), stop: the tree does not match the design's premise (42 files on 2026-11-10) and the story is BLOCKED.

- [ ] **Step 3: Implement**

The implementation is the two tables. On today's code, with no other change in the tree, print them:

`direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes -- --ignored --nocapture`

The output holds, between cargo's own lines, one `const COMMITTED: &[(&str, &str)] = &[ ... ];` item of 42 `("<file>.yml", "<64 hex>"),` lines and one `const OMITTED_DEFAULTS: &[(&str, &str)] = &[ ... ];` item of 6 `("<kind>", "<64 hex>"),` lines. Replace the two empty items (`const COMMITTED: &[(&str, &str)] = &[];` and `const OMITTED_DEFAULTS: &[(&str, &str)] = &[];`, each with its `///` line) with the printed items, byte for byte. Do not edit a hash; do not run the print on any code but today's. Then format:

`direnv exec . cargo fmt -p kermit-bench`

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes`

Expected:

```
test omitted_defaults_hash_as_written_defaults ... ok
test committed_specs_keep_their_hashes ... ok
test print_committed_spec_hashes ... ignored, prints the pin tables; run by hand

test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
```

Then check the pin is not vacuous: in `COMMITTED`, change one hex digit of one hash, rerun, see `committed_specs_keep_their_hashes` fail naming that file and both hashes, and restore the digit (`git diff kermit-bench/tests/spec_hashes.rs` must show the pasted hash again).

- [ ] **Step 5: Commit**

```bash
git add -N kermit-bench/tests/spec_hashes.rs
git commit -m "test(bench): pin the spec hash of every committed generator spec" -- kermit-bench/tests/spec_hashes.rs
```

## Story 2: Wrap each kind's fields in a spec struct

- **Developer:** intermediate-dev
- **Files:** `kermit-bench/src/definition.rs`, `kermit-bench/src/lib.rs`, `kermit/src/materialize.rs`, `kermit/src/bench/gen.rs`, `kermit/src/main.rs`, `kermit/tests/h2o_generate.rs`, `kermit/tests/snap_generate.rs`
- **Interfaces:** exposes the six spec structs, their `validate` and `From` impls, re-exported from `kermit_bench`; uses Story 1's pin
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench && cargo test -p kermit --no-run'`
- **Review:** deep (the hash-preserving refactor the whole design rests on)

Turns `GeneratorSpec`'s six struct variants into newtype variants over `WatdivSpec`, `WatdivBasicSpec`, `LubmSpec`, `SnapSpec`, `H2oSpec` and `JobSpec`, with the fields, their order and their serde attributes moved verbatim, so every spec serializes and hashes as before and Story 1's pin stays green. Each struct gets `validate`, the body of its `validate_generator` arm returning the reason (messages unchanged, since the existing tests match them), and a `From` impl; `validate_generator` becomes one line per kind. Every construction and match of a struct variant moves to the new syntax: `definition.rs`'s own tests, `materialize.rs`, `bench/gen.rs`, `main.rs`'s tests, `h2o_generate.rs` and `snap_generate.rs`. No behaviour changes; no clap yet. The workspace does not build between the two tasks (the `kermit` crate names the old variants until Task 2.2), so Task 2.1 does not commit and Task 2.2 commits both. No landmine marker is in this code.

### Task 2.1: The spec structs in `kermit-bench`

**Files:**
- Modify: `kermit-bench/src/definition.rs:56-143` (the `GeneratorSpec` enum), `:596-762` (`validate_generator`), and the tests of `mod tests` named in Step 3
- Modify: `kermit-bench/src/lib.rs:29-35` (the re-export block)
- Test: `kermit-bench/src/definition.rs` (`mod tests`)

- [ ] **Step 1: Write the failing test**

In `kermit-bench/src/definition.rs`, inside `mod tests`, directly before the doc comment that starts `/// Pins the encoding against the NIST SHA-256 vector for "abc".`, add:

```rust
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
        assert!(
            h2o.validate()
                .unwrap_err()
                .starts_with("h2o generator scale 9999999 is below the floor 10000000: ")
        );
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
        assert_eq!(serde_yaml::to_string(&job).unwrap(), "kind: job\ntemplate: 6\n");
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
        for spec in [job, basic, h2o, lubm, watdiv, snap] {
            let yaml = serde_yaml::to_string(&spec).unwrap();
            assert_eq!(serde_yaml::from_str::<GeneratorSpec>(&yaml).unwrap(), spec);
        }
    }

```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --lib`

Expected: the crate's tests fail to compile, with errors such as ``error[E0422]: cannot find struct, variant or union type `WatdivSpec` in this scope`` (one per new name: `WatdivSpec`, `WatdivBasicSpec`, `LubmSpec`, `SnapSpec`, `H2oSpec`, `JobSpec`) and ``error[E0599]: no function or associated item named `from` found for enum `GeneratorSpec```.

- [ ] **Step 3: Implement**

Seven edits, in this order. All in `kermit-bench/src/definition.rs` except the second.

**(a) The enum and the six structs.** Replace the whole `GeneratorSpec` enum (from its doc comment `/// A declarative generator spec. Tagged on the `kind` field` at `definition.rs:56` through the enum's closing `}` at `:143`, the line before `/// A SNAP community graph with a pinned download (Yang & Leskovec, ICDM 2012).`) with:

```rust
/// A declarative generator spec. Tagged on the `kind` field
/// (`kind: watdiv`, `kind: watdiv-basic`, `kind: lubm`, `kind: snap`,
/// `kind: h2o` or `kind: job`). Each variant wraps its kind's spec struct,
/// which holds the kind's fields and checks them (`validate`).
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
}

/// The fields of `kind: watdiv`: the WatDiv pipeline
/// (`kermit_rdf::pipeline::run_pipeline`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct WatdivSpec {
    /// Scale factor passed to `watdiv -d` (>= 1).
    pub scale: u32,
    /// Stress-template parameters. Defaults to the same values as the
    /// `bench gen watdiv` CLI defaults.
    #[serde(default)]
    pub stress: WatdivStressSpec,
}

/// The fields of `kind: watdiv-basic`: the WatDiv Basic Testing workload, the
/// 20 canonical L/S/F/C query templates
/// (`kermit_rdf::pipeline::run_basic_pipeline`). It carries no stress
/// parameters: the templates are fixed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct WatdivBasicSpec {
    /// Scale factor passed to `watdiv -d` (>= 1).
    pub scale: u32,
}

/// The fields of `kind: lubm`: the LUBM pipeline
/// (`kermit_rdf::lubm::pipeline::run_lubm_pipeline`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct LubmSpec {
    /// Universities to generate (`-u`); must be >= 1.
    pub scale: u32,
    /// RNG seed (`-s`). Default `0`.
    #[serde(default = "default_lubm_seed")]
    pub seed: u32,
    /// Worker thread count (`-t`). Default `1` for reproducibility.
    #[serde(default = "default_lubm_threads")]
    pub threads: u32,
    /// Starting university index (`-i`). Default `0`.
    #[serde(default)]
    pub start_index: u32,
    /// Ontology IRI (`--ontology`). Default
    /// [`DEFAULT_LUBM_ONTOLOGY`].
    #[serde(default = "default_lubm_ontology")]
    pub ontology: String,
    /// Optional subset of the 14 LUBM queries to run, by stem
    /// (`q1` … `q14`). `None` or omitted = all 14.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queries: Option<Vec<String>>,
}

/// The fields of `kind: snap`: the SNAP generator
/// (`kermit_generate::snap::SnapGenerator`), one symmetric `edge` relation
/// from a SNAP community edge list and the four SNAP queries with their exact
/// counts. Names the graph with `graph`, or a `url` and the `sha256` of the
/// `.gz` it serves; exactly one of the two ([`SnapSpec::validate`] enforces
/// it).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct SnapSpec {
    /// A named graph with a pinned download.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<SnapGraph>,
    /// A SNAP edge-list `.gz` to download instead of a named graph.
    /// Needs `sha256`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// SHA-256 of the `.gz` at `url`, 64 lowercase hex characters. The
    /// spec hash covers this text, not the file, so a `url` must pin
    /// its content here. Forbidden with `graph`, which carries its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Optional subset of the four queries, in the order to emit them.
    /// `None` or omitted = all four, in [`SnapQuery::ALL`] order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queries: Option<Vec<SnapQuery>>,
}

/// The fields of `kind: h2o`: the H2O generator
/// (`kermit_generate::h2o::H2oGenerator`), six relations from db-benchmark's
/// join data generator (J1) at `scale` rows, and the queries q1, q2 and q5
/// with their exact counts. All three fields are always serialized, so all
/// three feed `spec_hash`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct H2oSpec {
    /// N, the rows of `x`. At least [`H2O_MIN_SCALE`].
    pub scale: u32,
    /// Default [`DEFAULT_H2O_SEED`] (upstream's `set.seed(108)`).
    #[serde(default = "default_h2o_seed")]
    pub seed: u32,
    /// Default [`H2oOrder::Shuffled`].
    #[serde(default)]
    pub order: H2oOrder,
}

/// The fields of `kind: job`: the Join Order Benchmark generator
/// (`kermit_generate::job::JobGenerator`), every variant of one JOB template
/// over IMDb, with each alias's filters applied during generation. It has no
/// `scale`: the template picks the queries and so the data.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct JobSpec {
    /// The JOB template, `1` to `33`.
    pub template: u8,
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
                    return Err("snap generator `sha256` is only for `url`; a named `graph` \
                                carries its own pinned digest"
                        .to_string());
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
                        return Err("snap generator `url` requires `sha256`: the spec hash covers \
                                    the spec, not the file"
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
                return Err("snap generator queries list must be non-empty if provided (omit to \
                            run all four)"
                    .to_string());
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
```

**(b) The re-export.** In `kermit-bench/src/lib.rs`, replace

```rust
pub use {
    definition::{
        BenchmarkDefinition, GeneratorSpec, H2oOrder, QueryDefinition, RelationSource, SnapGraph,
        SnapQuery, WatdivStressSpec, DEFAULT_H2O_SEED, DEFAULT_LUBM_ONTOLOGY, H2O_MIN_SCALE,
    },
    error::BenchError,
};
```

with

```rust
pub use {
    definition::{
        BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec, JobSpec, LubmSpec, QueryDefinition,
        RelationSource, SnapGraph, SnapQuery, SnapSpec, WatdivBasicSpec, WatdivSpec,
        WatdivStressSpec, DEFAULT_H2O_SEED, DEFAULT_LUBM_ONTOLOGY, H2O_MIN_SCALE,
    },
    error::BenchError,
};
```

**(c) `validate_generator`.** Replace the whole function (from `fn validate_generator(bench_name: &str, spec: &GeneratorSpec) -> Result<(), BenchError> {` through its closing `}`, the line before `/// Returns true if `digest` is a SHA-256 as the specs spell it: 64 lowercase`); its six arms are now the six `validate` methods of (a):

```rust
fn validate_generator(bench_name: &str, spec: &GeneratorSpec) -> Result<(), BenchError> {
    let verdict = match spec {
        | GeneratorSpec::Watdiv(spec) => spec.validate(),
        | GeneratorSpec::WatdivBasic(spec) => spec.validate(),
        | GeneratorSpec::Lubm(spec) => spec.validate(),
        | GeneratorSpec::Snap(spec) => spec.validate(),
        | GeneratorSpec::H2o(spec) => spec.validate(),
        | GeneratorSpec::Job(spec) => spec.validate(),
    };
    verdict.map_err(|reason| BenchError::Invalid {
        name: bench_name.to_string(),
        reason,
    })
}
```

**(d) Tests that match a variant.** In `mod tests`, each of these old blocks becomes the new one (the destructured names stay, so the assertions after them are unchanged).

1. In `deserialize_watdiv_generator` (old `:1175`):
   ```rust
               | GeneratorSpec::Watdiv {
                   scale,
                   stress,
               } => {
                   assert_eq!(*scale, 100);
   ```
   becomes
   ```rust
               | GeneratorSpec::Watdiv(WatdivSpec {
                   scale,
                   stress,
               }) => {
                   assert_eq!(*scale, 100);
   ```
2. In `deserialize_watdiv_generator_with_default_stress` (old `:1198`):
   ```rust
               | GeneratorSpec::Watdiv {
                   stress, ..
               } => {
                   assert_eq!(stress, &WatdivStressSpec::default());
   ```
   becomes
   ```rust
               | GeneratorSpec::Watdiv(WatdivSpec {
                   stress, ..
               }) => {
                   assert_eq!(stress, &WatdivStressSpec::default());
   ```
3. In `deserialize_lubm_generator_full` (old `:1224`):
   ```rust
               | GeneratorSpec::Lubm {
                   scale,
                   seed,
                   threads,
                   start_index,
                   ontology,
                   queries,
               } => {
                   assert_eq!(*scale, 2);
   ```
   becomes
   ```rust
               | GeneratorSpec::Lubm(LubmSpec {
                   scale,
                   seed,
                   threads,
                   start_index,
                   ontology,
                   queries,
               }) => {
                   assert_eq!(*scale, 2);
   ```
4. In `deserialize_lubm_generator_minimal` (old `:1255`): the same change, on the block whose next line is `assert_eq!(*scale, 1);` (so `} => {` becomes `}) => {` and `GeneratorSpec::Lubm {` becomes `GeneratorSpec::Lubm(LubmSpec {`).
5. In `deserialize_watdiv_basic_generator` (old `:1457`):
   ```rust
               | GeneratorSpec::WatdivBasic {
                   scale,
               } => assert_eq!(*scale, 10),
   ```
   becomes
   ```rust
               | GeneratorSpec::WatdivBasic(WatdivBasicSpec {
                   scale,
               }) => assert_eq!(*scale, 10),
   ```

**(e) Tests that construct a variant.** Each old construction becomes the same fields inside the spec struct, `GeneratorSpec::X { … }` to `GeneratorSpec::X(XSpec { … })`:

1. `lubm_invalid_query_name_rejected` (old `:1319`) and `lubm_zero_scale_rejected` (old `:1338`):
   ```rust
               generator: Some(GeneratorSpec::Lubm {
                   scale: 1,
                   seed: 0,
                   threads: 1,
                   start_index: 0,
                   ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
                   queries: Some(vec!["q15".to_string()]),
               }),
   ```
   becomes
   ```rust
               generator: Some(GeneratorSpec::Lubm(LubmSpec {
                   scale: 1,
                   seed: 0,
                   threads: 1,
                   start_index: 0,
                   ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
                   queries: Some(vec!["q15".to_string()]),
               })),
   ```
   and the second (`scale: 0`, `queries: None,`) gets the same wrapping: `Some(GeneratorSpec::Lubm(LubmSpec { scale: 0, seed: 0, threads: 1, start_index: 0, ontology: DEFAULT_LUBM_ONTOLOGY.to_string(), queries: None, }))`, one field per line.
2. `watdiv_zero_scale_rejected` (old `:1357`):
   ```rust
               generator: Some(GeneratorSpec::Watdiv {
                   scale: 0,
                   stress: WatdivStressSpec::default(),
               }),
   ```
   becomes
   ```rust
               generator: Some(GeneratorSpec::Watdiv(WatdivSpec {
                   scale: 0,
                   stress: WatdivStressSpec::default(),
               })),
   ```
3. `spec_hash_is_deterministic` and `spec_hash_differs_on_param_change` (old `:1365-1389`) become:
   ```rust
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
   ```
4. `lubm_zero_padded_query_name_rejected` (old `:1429`, one indent deeper, inside `for bad in …`):
   ```rust
                   generator: Some(GeneratorSpec::Lubm {
                       scale: 1,
                       seed: 0,
                       threads: 1,
                       start_index: 0,
                       ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
                       queries: Some(vec![bad.to_string()]),
                   }),
   ```
   becomes the same with `Some(GeneratorSpec::Lubm(LubmSpec {` and `})),`.
5. `watdiv_basic_scale_zero_is_invalid` and `watdiv_basic_spec_hash_differs_from_watdiv` (old `:1465-1482`):
   ```rust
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
   ```
6. `spec_hash_distinguishes_lubm_query_subset` (old `:1485-1503`):
   ```rust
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
   ```
7. `job_spec_parses` (old `:1516-1521`):
   ```rust
           assert_eq!(
               def.generator,
               Some(GeneratorSpec::Job {
                   template: 6
               })
           );
   ```
   becomes
   ```rust
           assert_eq!(
               def.generator,
               Some(GeneratorSpec::Job(JobSpec {
                   template: 6
               }))
           );
   ```
8. `job_template_out_of_range_is_rejected` (old `:1549` and `:1559`): both
   ```rust
               let spec = GeneratorSpec::Job {
                   template,
               };
   ```
   become
   ```rust
               let spec = GeneratorSpec::Job(JobSpec {
                   template,
               });
   ```
9. `job_spec_hash_changes_with_template` (old `:1567-1582`):
   ```rust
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
   ```
10. The `snap` helper (old `:1721-1726`):
    ```rust
            GeneratorSpec::Snap {
                graph,
                url: url.map(str::to_string),
                sha256: sha256.map(str::to_string),
                queries,
            }
    ```
    becomes
    ```rust
            GeneratorSpec::Snap(SnapSpec {
                graph,
                url: url.map(str::to_string),
                sha256: sha256.map(str::to_string),
                queries,
            })
    ```
11. In `snap_spec_hash_changes_with_each_field` (old `:1910-1917`):
    ```rust
            let lubm = GeneratorSpec::Lubm {
                scale: 1,
                seed: 0,
                threads: 1,
                start_index: 0,
                ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
                queries: None,
            };
    ```
    becomes
    ```rust
            let lubm = GeneratorSpec::Lubm(LubmSpec {
                scale: 1,
                seed: 0,
                threads: 1,
                start_index: 0,
                ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
                queries: None,
            });
    ```
12. The `h2o` helper (old `:1923-1927`):
    ```rust
            GeneratorSpec::H2o {
                scale,
                seed,
                order,
            }
    ```
    becomes
    ```rust
            GeneratorSpec::H2o(H2oSpec {
                scale,
                seed,
                order,
            })
    ```
13. `committed_job_yamls_are_the_33_templates` (old `:2052-2054`):
    ```rust
                Some(GeneratorSpec::Job {
                    template
                }),
    ```
    becomes
    ```rust
                Some(GeneratorSpec::Job(JobSpec {
                    template
                })),
    ```

**(f) The module doc.** No change: `definition.rs`'s header already describes the schema in terms the structs keep.

**(g) Format.** `direnv exec . cargo fmt -p kermit-bench`

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench`

Expected: the lib tests, the doc tests and `spec_hashes` all pass, including the two new tests and Story 1's `committed_specs_keep_their_hashes` and `omitted_defaults_hash_as_written_defaults`:

```
test definition::tests::each_spec_struct_validates_with_its_old_reason ... ok
test definition::tests::newtype_variants_serialize_as_the_struct_variants_did ... ok
...
test committed_specs_keep_their_hashes ... ok
test omitted_defaults_hash_as_written_defaults ... ok
```

If `committed_specs_keep_their_hashes` fails, a serde attribute or a field's position moved: the fix is in the struct, never in Story 1's table.

- [ ] **Step 5: Commit**

Do not commit: the `kermit` crate still names the struct variants, so the workspace does not build. Task 2.2 commits Tasks 2.1 and 2.2 together.

### Task 2.2: Move the `kermit` crate onto the spec structs

**Files:**
- Modify: `kermit/src/materialize.rs:26-30` (imports), `:278-330` (`dispatch`), `:593`, `:629`, `:662`, `:671-680`, `:798`, `:816`, `:965-971` (tests)
- Modify: `kermit/src/bench/gen.rs:550-563`, `:613-632`, `:672-681`
- Modify: `kermit/src/main.rs:1343`, `:1356`, `:1395`, `:1415`, `:1427`, `:1457`, `:1581` (tests)
- Modify: `kermit/tests/h2o_generate.rs:34`, `:169-173`
- Modify: `kermit/tests/snap_generate.rs:38-41`, `:187-192`
- Test: the existing tests of those files

- [ ] **Step 1: Write the failing test**

No new test: the existing tests of these files are the check, and they stop compiling against Task 2.1's variants. The change is a move of syntax with no behaviour to specify.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --no-run`

Expected: `kermit` fails to compile, with errors such as ``error[E0559]: variant `GeneratorSpec::Watdiv` has no field named `scale` `` in `src/materialize.rs`, `src/bench/gen.rs` and `src/main.rs`, and the same in the `h2o_generate` and `snap_generate` test targets.

- [ ] **Step 3: Implement**

**`kermit/src/materialize.rs`.**

1. The import. Replace
   ```rust
       kermit_bench::{
           BenchError, BenchmarkDefinition, GeneratorSpec, H2oOrder, SnapGraph, SnapQuery,
           WatdivStressSpec,
       },
   ```
   with
   ```rust
       kermit_bench::{
           BenchError, BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec, JobSpec, LubmSpec,
           SnapGraph, SnapQuery, SnapSpec, WatdivBasicSpec, WatdivSpec, WatdivStressSpec,
       },
   ```
   (the structs are used by `dispatch` below, so the import is not test-only; `mod tests` reaches them through `super::*`).
2. `dispatch`. Replace the `match spec { … }` (from `    match spec {` to its closing `    }`, `:281-329`) with the same arms over the structs; every arm's body is unchanged, because `spec` is a reference and the field bindings stay references:
   ```rust
       match spec {
           | GeneratorSpec::Watdiv(WatdivSpec {
               scale,
               stress,
           }) => run_watdiv(*scale, stress, bench_name, out_dir, spec_hash),
           | GeneratorSpec::WatdivBasic(WatdivBasicSpec {
               scale,
           }) => run_watdiv_basic(*scale, bench_name, out_dir, spec_hash),
           | GeneratorSpec::Lubm(LubmSpec {
               scale,
               seed,
               threads,
               start_index,
               ontology,
               queries,
           }) => run_lubm(
               *scale,
               *seed,
               *threads,
               *start_index,
               ontology,
               queries.as_deref(),
               bench_name,
               out_dir,
               spec_hash,
           ),
           | GeneratorSpec::Snap(SnapSpec {
               graph,
               url,
               sha256,
               queries,
           }) => run_snap(
               *graph,
               url.as_deref(),
               sha256.as_deref(),
               queries.as_deref(),
               bench_name,
               out_dir,
               spec_hash,
           ),
           | GeneratorSpec::H2o(H2oSpec {
               scale,
               seed,
               order,
           }) => run_h2o(*scale, *seed, *order, bench_name, out_dir, spec_hash),
           | GeneratorSpec::Job(JobSpec {
               template,
           }) => run_job(*template, bench_name, out_dir, spec_hash),
       }
   ```
3. Tests. In `cache_hit_loads_cached_yaml` (`:593`) replace
   ```rust
           let spec = GeneratorSpec::Watdiv {
               scale: 5,
               stress: WatdivStressSpec::default(),
           };
   ```
   with
   ```rust
           let spec = GeneratorSpec::Watdiv(WatdivSpec {
               scale: 5,
               stress: WatdivStressSpec::default(),
           });
   ```
   In `drift_without_force_errors_with_specdrift` (`:629`) and `legacy_meta_without_spec_hash_treated_as_drift` (`:662`) replace
   ```rust
               generator: Some(GeneratorSpec::Watdiv {
                   scale: 5,
                   stress: WatdivStressSpec::default(),
               }),
   ```
   with
   ```rust
               generator: Some(GeneratorSpec::Watdiv(WatdivSpec {
                   scale: 5,
                   stress: WatdivStressSpec::default(),
               })),
   ```
   Replace `lubm_spec`'s body
   ```rust
           GeneratorSpec::Lubm {
               scale: 1,
               seed: 0,
               threads: 1,
               start_index: 0,
               ontology: kermit_rdf::lubm::driver::DEFAULT_ONTOLOGY_IRI.to_string(),
               queries: None,
           }
   ```
   with
   ```rust
           GeneratorSpec::Lubm(LubmSpec {
               scale: 1,
               seed: 0,
               threads: 1,
               start_index: 0,
               ontology: kermit_rdf::lubm::driver::DEFAULT_ONTOLOGY_IRI.to_string(),
               queries: None,
           })
   ```
   In `job_def` (`:798`) replace
   ```rust
               generator: Some(GeneratorSpec::Job {
                   template,
               }),
   ```
   with
   ```rust
               generator: Some(GeneratorSpec::Job(JobSpec {
                   template,
               })),
   ```
   In `a_job_cache_is_a_hit_for_its_template_and_drift_for_another` (`:816`) replace
   ```rust
               "spec_hash": GeneratorSpec::Job { template: 6 }.spec_hash(),
   ```
   with
   ```rust
               "spec_hash": GeneratorSpec::Job(JobSpec { template: 6 }).spec_hash(),
   ```
   In `h2o_cache_misses_hits_drifts_and_regenerates` (`:965`) replace
   ```rust
               GeneratorSpec::H2o {
                   scale: 1_000_000,
                   seed,
                   order,
               }
   ```
   with
   ```rust
               GeneratorSpec::H2o(H2oSpec {
                   scale: 1_000_000,
                   seed,
                   order,
               })
   ```

**`kermit/src/bench/gen.rs`.** The three handlers import `GeneratorSpec` locally.

1. In `run_gen_snap`, replace
   ```rust
           kermit_bench::{GeneratorSpec, SnapGraph, SnapQuery},
   ```
   with
   ```rust
           kermit_bench::{GeneratorSpec, SnapGraph, SnapQuery, SnapSpec},
   ```
   and replace
   ```rust
       let spec = GeneratorSpec::Snap {
           graph,
           url: url.clone(),
           sha256: sha256.clone(),
           queries: queries.clone(),
       };
   ```
   with
   ```rust
       let spec = GeneratorSpec::Snap(SnapSpec {
           graph,
           url: url.clone(),
           sha256: sha256.clone(),
           queries: queries.clone(),
       });
   ```
2. In `run_gen_h2o`, replace
   ```rust
           kermit_bench::{GeneratorSpec, H2oOrder},
   ```
   with
   ```rust
           kermit_bench::{GeneratorSpec, H2oOrder, H2oSpec},
   ```
   and replace
   ```rust
           generator: Some(GeneratorSpec::H2o {
               scale,
               seed,
               order,
           }),
   ```
   with
   ```rust
           generator: Some(GeneratorSpec::H2o(H2oSpec {
               scale,
               seed,
               order,
           })),
   ```
3. In `run_gen_job`, replace
   ```rust
           generator: Some(kermit_bench::GeneratorSpec::Job {
               template,
           }),
   ```
   with
   ```rust
           generator: Some(kermit_bench::GeneratorSpec::Job(kermit_bench::JobSpec {
               template,
           })),
   ```

**`kermit/src/main.rs`** (all in `mod tests`). Each `kermit_bench::GeneratorSpec::X { … }` becomes `kermit_bench::GeneratorSpec::X(kermit_bench::XSpec { … })`:

1. `status_not_generated_when_no_meta` (`:1343`): replace
   ```rust
           let def = make_generator_def("watdiv-x", kermit_bench::GeneratorSpec::Watdiv {
               scale: 1,
               stress: kermit_bench::WatdivStressSpec::default(),
           });
   ```
   with
   ```rust
           let def = make_generator_def(
               "watdiv-x",
               kermit_bench::GeneratorSpec::Watdiv(kermit_bench::WatdivSpec {
                   scale: 1,
                   stress: kermit_bench::WatdivStressSpec::default(),
               }),
           );
   ```
2. The three tests that build `let spec = …;`, `status_cached_when_meta_hash_matches` (`:1356`), `status_stale_for_watdiv_cache_before_injective_variable_mapping` (`:1457`) and `status_uses_workspace_generator_when_merged_def_drops_it` (`:1581`): replace
   ```rust
           let spec = kermit_bench::GeneratorSpec::Watdiv {
               scale: 1,
               stress: kermit_bench::WatdivStressSpec::default(),
           };
   ```
   with
   ```rust
           let spec = kermit_bench::GeneratorSpec::Watdiv(kermit_bench::WatdivSpec {
               scale: 1,
               stress: kermit_bench::WatdivStressSpec::default(),
           });
   ```
   (`:1356` and `:1457`, both `scale: 1`), and the same with `scale: 3` at `:1581`.
3. `status_stale_when_meta_hash_differs` (`:1395`) and `status_stale_for_legacy_meta_without_spec_hash` (`:1415`): replace
   ```rust
           let def = make_generator_def("watdiv-stale", kermit_bench::GeneratorSpec::Watdiv {
               scale: 7,
               stress: kermit_bench::WatdivStressSpec::default(),
           });
   ```
   with
   ```rust
           let def = make_generator_def(
               "watdiv-stale",
               kermit_bench::GeneratorSpec::Watdiv(kermit_bench::WatdivSpec {
                   scale: 7,
                   stress: kermit_bench::WatdivStressSpec::default(),
               }),
           );
   ```
   and the `"watdiv-legacy"` one (`scale: 1`) the same way.
4. `lubm_status` (`:1427`): replace
   ```rust
           let spec = kermit_bench::GeneratorSpec::Lubm {
               scale: 1,
               seed: 0,
               threads: 1,
               start_index: 0,
               ontology: kermit_rdf::lubm::driver::DEFAULT_ONTOLOGY_IRI.to_string(),
               queries: None,
           };
   ```
   with
   ```rust
           let spec = kermit_bench::GeneratorSpec::Lubm(kermit_bench::LubmSpec {
               scale: 1,
               seed: 0,
               threads: 1,
               start_index: 0,
               ontology: kermit_rdf::lubm::driver::DEFAULT_ONTOLOGY_IRI.to_string(),
               queries: None,
           });
   ```

**`kermit/tests/h2o_generate.rs`.**

1. Replace
   ```rust
       kermit_bench::{discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec, H2oOrder},
   ```
   with
   ```rust
       kermit_bench::{
           discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec,
       },
   ```
2. Replace
   ```rust
               Some(GeneratorSpec::H2o {
                   scale: 10_000_000,
                   seed: 108,
                   order,
               }),
   ```
   with
   ```rust
               Some(GeneratorSpec::H2o(H2oSpec {
                   scale: 10_000_000,
                   seed: 108,
                   order,
               })),
   ```

**`kermit/tests/snap_generate.rs`.**

1. Replace
   ```rust
       kermit_bench::{
           cache::sha256_hex, discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec,
           SnapGraph, SnapQuery,
       },
   ```
   with
   ```rust
       kermit_bench::{
           cache::sha256_hex, discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec,
           SnapGraph, SnapQuery, SnapSpec,
       },
   ```
2. Replace
   ```rust
               Some(GeneratorSpec::Snap {
                   graph: Some(graph),
                   url: None,
                   sha256: None,
                   queries: None,
               }),
   ```
   with
   ```rust
               Some(GeneratorSpec::Snap(SnapSpec {
                   graph: Some(graph),
                   url: None,
                   sha256: None,
                   queries: None,
               })),
   ```

Then check no struct-variant use is left and format:

```bash
grep -rnE 'GeneratorSpec::(Watdiv|WatdivBasic|Lubm|Snap|H2o|Job) *\{' --include='*.rs' kermit kermit-bench kermit-rdf kermit-generate
direnv exec . cargo fmt --all
```

The grep prints nothing. (`direnv exec . cargo fmt --all` also reflows the lines the edits above wrapped differently from rustfmt.)

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench && cargo test -p kermit --no-run && cargo test -p kermit --bin kermit'`

Expected: `kermit-bench`'s tests pass as in Task 2.1; every `kermit` target compiles; the binary's unit tests pass, among them the `materialize::tests` cache cases and the `status_*` cases:

```
test materialize::tests::cache_hit_loads_cached_yaml ... ok
test materialize::tests::h2o_cache_misses_hits_drifts_and_regenerates ... ok
test tests::status_uses_workspace_generator_when_merged_def_drops_it ... ok
...
test result: ok. N passed; 0 failed; 0 ignored
```

- [ ] **Step 5: Commit**

```bash
git commit -m "refactor(bench): one spec struct per generator kind, hash-preserving" -- kermit-bench/src/definition.rs kermit-bench/src/lib.rs kermit/src/materialize.rs kermit/src/bench/gen.rs kermit/src/main.rs kermit/tests/h2o_generate.rs kermit/tests/snap_generate.rs
```

## Story 3: The spec is the flag set for SNAP, H2O and JOB

- **Developer:** intermediate-dev
- **Files:** `kermit-bench/Cargo.toml`, `kermit-bench/src/definition.rs`, `kermit/Cargo.toml`, `Cargo.lock`, `kermit/src/bench/gen.rs`
- **Interfaces:** exposes the clap derives and `parse_gen`; uses Story 2's spec structs
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo clippy -p kermit-bench --all-targets -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo test -p kermit --bin kermit gen && cargo test -p kermit --test cli_snap_gen --test cli_job_gen --test cli_gen_scale_range'`
- **Review:** deep

Adds `kermit-bench`'s optional `clap` feature, enabled only by the binary, and derives `clap::Args` on the six spec structs Story 2 made and on `WatdivStressSpec`, and `clap::ValueEnum` on `SnapGraph`, `SnapQuery` and `H2oOrder`, with the flag spellings, help texts, defaults and ranges of today's `bench gen` flags, so every clap default equals its serde default. `GenSubcommand::{Snap, H2o, Job}` then flatten their spec struct beside `GenTarget` (their `tools` field arrives with their kind story), `run_gen_snap`, `run_gen_h2o` and `run_gen_job` take the spec struct, and `SnapGraphArg`, `SnapQueryArg`, `H2oOrderArg`, their `From` impls and their two name-pinning tests are deleted. `--template` becomes a clap range (`1..=33`), so a bad template is a usage error before any handler runs; `run_gen_job`'s own `TEMPLATES` check is now unreachable and stays until Story 6 removes it. `required_flags_parse_as_required_yaml_keys` and its helper `parse_gen` pin, for `snap`, `h2o` and `job`, that a command line with only its required flags gives the spec a YAML block with only its required keys gives. WatDiv's and LUBM's subcommands are untouched (their specs get derives here, their flags move in Stories 7 and 8). `kermit-bench` still builds, lints and documents without the feature: every clap attribute is behind `cfg_attr(feature = "clap", …)`, and the clap tests in `kermit-bench` run under `--features clap` (and in any invocation that also builds `kermit`, where feature unification turns it on).

### Task 3.1: The `clap` feature and the derives on the specs

**Files:**
- Modify: `kermit-bench/Cargo.toml`
- Modify: `kermit/Cargo.toml:33`
- Modify: `Cargo.lock` (the `kermit-bench` package's `dependencies`)
- Modify: `kermit-bench/src/definition.rs` (the six spec structs Story 2 made, `WatdivStressSpec`, the three enums' derives; a test module at the end)
- Test: `kermit-bench/src/definition.rs`

- [ ] **Step 1: Write the failing test**

Append this module at the end of `kermit-bench/src/definition.rs`, after the closing brace of `mod tests`. It runs only with the feature on, and each test parses one spec struct's flags alone (the `--tag` and `--output-dir` of `GenTarget` are the binary's) and compares the result with the same spec read from YAML:

```rust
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
        assert_eq!(
            flags,
            H2oSpec {
                scale: 10_000_000,
                seed: 108,
                order: H2oOrder::Shuffled,
            }
        );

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
        assert!(
            parse::<H2oSpec>(&[]).is_err(),
            "--scale has no default"
        );
        assert!(parse::<H2oSpec>(&["--scale", "10000000", "--order", "random"]).is_err());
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
        assert_eq!(
            parse::<JobSpec>(&["--template", "1"]).unwrap(),
            JobSpec { template: 1 }
        );
        assert_eq!(parse::<JobSpec>(&["--template", "33"]).unwrap().template, 33);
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
        let graphs: Vec<String> = SnapGraph::ALL.iter().map(|g| g.name().to_string()).collect();
        assert_eq!(clap_names::<SnapGraph>(), graphs);
        let queries: Vec<String> = SnapQuery::ALL.iter().map(|q| q.name().to_string()).collect();
        assert_eq!(clap_names::<SnapQuery>(), queries);
        let orders: Vec<String> = H2oOrder::ALL.iter().map(|o| o.name().to_string()).collect();
        assert_eq!(clap_names::<H2oOrder>(), orders);
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --features clap --lib clap_tests`

Expected: cargo refuses before compiling, with an error that the package `kermit-bench` does not have the feature `clap`.

- [ ] **Step 3: Implement**

(a) `kermit-bench/Cargo.toml`: add `clap` as the first line under `[dependencies]` and a `[features]` table between `[dependencies]` and `[dev-dependencies]`. The current text

```toml
[dependencies]
dirs = "7"
```

becomes

```toml
[dependencies]
clap = { version = "4.4", optional = true, features = ["derive", "env"] }
dirs = "7"
```

and this table is inserted before `[dev-dependencies]`:

```toml
[features]
# `clap::Args` and `clap::ValueEnum` derives on the generator specs, so the
# flags of `bench gen <kind>` are the spec's fields. Only `kermit` enables it.
clap = ["dep:clap"]

```

(b) `kermit/Cargo.toml:33`: replace

```toml
kermit-bench = { version = "0.1.2", path = "../kermit-bench" }
```

with

```toml
kermit-bench = { version = "0.1.2", path = "../kermit-bench", features = ["clap"] }
```

(c) `Cargo.lock`: in the `kermit-bench` package, replace

```
name = "kermit-bench"
version = "0.1.2"
dependencies = [
 "dirs",
```

with

```
name = "kermit-bench"
version = "0.1.2"
dependencies = [
 "clap",
 "dirs",
```

(`cargo` would write the same line itself on the next build; the lock must not be left stale.)

(d) `kermit-bench/src/definition.rs`, the three enums. Replace each of these two-line anchors (each is unique through its `pub enum` line):

```rust
#[serde(rename_all = "kebab-case")]
pub enum SnapGraph {
```

```rust
#[serde(rename_all = "kebab-case")]
pub enum SnapQuery {
```

```rust
#[serde(rename_all = "kebab-case")]
pub enum H2oOrder {
```

with the same two lines preceded by one more line, respectively:

```rust
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum SnapGraph {
```

```rust
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum SnapQuery {
```

```rust
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum H2oOrder {
```

The names clap derives are the variants in kebab case, which are the serde names (`com-amazon`, `path3`, `shuffled`).

(e) `WatdivStressSpec` (unchanged by Story 2). Replace

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct WatdivStressSpec {
    /// `<max-query-size>` in stress templates. Default `5`.
    #[serde(default = "default_watdiv_max_query_size")]
    pub max_query_size: u32,
    /// `<query-count>` per template. Default `20`.
    #[serde(default = "default_watdiv_query_count")]
    pub query_count: u32,
    /// `<constants-per-query>`. Default `2`.
    #[serde(default = "default_watdiv_constants_per_query")]
    pub constants_per_query: u32,
    /// `<allow-join-vertex>`. Default `false`.
    #[serde(default)]
    pub allow_join_vertex: bool,
}
```

with

```rust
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
    #[cfg_attr(feature = "clap", arg(long, help = "allow join-vertex (default false)"))]
    pub allow_join_vertex: bool,
}
```

(f) The six spec structs. Story 2 made them (they hold the fields the variants of `GeneratorSpec` held, with their serde attributes and `validate` / `From` impls in separate `impl` blocks). Replace each `pub struct` item, from its first `///` line through its closing brace and including its `#[derive(…)]` line, with the text below. The `impl` blocks Story 2 wrote stay as they are. The field order, the serde attributes and the field names are Story 2's, moved here unchanged; what is new is the `cfg_attr` line(s) on the struct and on each field.

```rust
/// The `kind: watdiv` spec: drives the WatDiv pipeline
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

/// The `kind: watdiv-basic` spec: drives the WatDiv Basic Testing workload,
/// the 20 canonical L/S/F/C query templates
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

/// The `kind: lubm` spec: drives the LUBM pipeline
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
    /// Ontology IRI (`--ontology`). Default [`DEFAULT_LUBM_ONTOLOGY`].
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
    /// Optional subset of the 14 LUBM queries to run, by stem (`q1` … `q14`).
    /// `None` or omitted = all 14.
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

/// The `kind: snap` spec: drives the SNAP generator
/// (`kermit_generate::snap::SnapGenerator`), one symmetric `edge` relation
/// from a SNAP community edge list and the four SNAP queries with their exact
/// counts. It names the graph with `graph`, or a `url` and the `sha256` of the
/// `.gz` it serves; exactly one of the two (`BenchmarkDefinition::validate`
/// enforces it).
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
    /// A SNAP edge-list `.gz` to download instead of a named graph. Needs
    /// `sha256`.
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
    /// SHA-256 of the `.gz` at `url`, 64 lowercase hex characters. Forbidden
    /// with `graph`, which carries its own. The spec hash covers this text,
    /// not the file, so a `url` must pin its content here.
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
    /// Optional subset of the four queries, in the order to emit them. `None`
    /// or omitted = all four, in [`SnapQuery::ALL`] order.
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

/// The `kind: h2o` spec: drives the H2O generator
/// (`kermit_generate::h2o::H2oGenerator`), six relations from db-benchmark's
/// join data generator (J1) at `scale` rows and the queries q1, q2 and q5 with
/// their exact counts. All three fields are always serialized, so all three
/// feed `spec_hash`.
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

/// The `kind: job` spec: drives the Join Order Benchmark generator
/// (`kermit_generate::job::JobGenerator`), every variant of one JOB template
/// over IMDb with each alias's filters applied during generation. It has no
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
```

Then run `direnv exec . cargo fmt --all`.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --features clap`

Expected: `test result: ok.` for the lib tests, listing the seven `clap_tests::` tests as `ok` (`h2o_flags_default_to_the_serde_defaults`, `h2o_scale_below_the_floor_is_a_usage_error`, `job_template_outside_the_range_is_a_usage_error`, `snap_graph_and_url_flags_conflict_and_require_as_documented`, `watdiv_and_lubm_flags_default_to_the_serde_defaults`, `scale_zero_is_a_usage_error_for_watdiv_watdiv_basic_and_lubm`, `value_enum_names_are_the_spec_names`), and Story 1's `spec_hashes` tests still `ok` (every spec hashes as before: the derives touch no serde attribute).

Then check the crate without the feature:

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo clippy -p kermit-bench --all-targets -- -D warnings && cargo clippy -p kermit-bench --all-targets --features clap -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo test -p kermit-bench && cargo test -p kermit --no-run'`

Expected: no warnings, no errors; `cargo test -p kermit-bench` runs without the `clap_tests` module.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(kermit-bench): clap derives on the generator specs behind a clap feature" -- kermit-bench/Cargo.toml kermit-bench/src/definition.rs kermit/Cargo.toml Cargo.lock
```

### Task 3.2: `bench gen snap|h2o|job` flatten their spec

**Files:**
- Modify: `kermit/src/bench/gen.rs` (the three `*Arg` enums and their `From` impls, the `Snap`, `H2o` and `Job` variants of `GenSubcommand`, their three `run` arms, `run_gen_snap`, `run_gen_h2o`, `run_gen_job`, the tests module)
- Test: `kermit/src/bench/gen.rs`

- [ ] **Step 1: Write the failing test**

All in the `#[cfg(test)] mod tests` of `kermit/src/bench/gen.rs`.

(a) Delete the two name-pinning tests in full, each from its `///` doc comment through its closing brace: `snap_clap_names_match_the_spec_names` (its doc begins `/// The names clap accepts for `--graph` and `--queries` are the names the`) and `h2o_clap_names_match_the_spec_names` (its doc begins `/// The names clap accepts for `--order` are the names the YAML spec`). One enum now carries both spellings, and `value_enum_names_are_the_spec_names` in `kermit-bench` pins them.

(b) In `snap_flags_conflict_and_require_as_documented`, replace the last part of the test, from `let Commands::Bench {` to its final `assert_eq!`:

```rust
        let Commands::Bench {
            subcommand:
                BenchSubcommand::Gen {
                    subcommand:
                        GenSubcommand::Snap {
                            queries, ..
                        },
                },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen snap` command");
        };
        let names: Vec<&str> = queries
            .iter()
            .map(|q| kermit_bench::SnapQuery::from(*q).name())
            .collect();
        assert_eq!(names, ["triangle", "clique4"]);
```

with

```rust
        let Commands::Bench {
            subcommand:
                BenchSubcommand::Gen {
                    subcommand:
                        GenSubcommand::Snap {
                            spec, ..
                        },
                },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen snap` command");
        };
        let names: Vec<&str> = spec
            .queries
            .iter()
            .flatten()
            .map(|q| q.name())
            .collect();
        assert_eq!(names, ["triangle", "clique4"]);
```

(c) In `h2o_flags_default_and_enforce_the_floor`, replace the `fields` closure

```rust
        let fields = |cli: Cli| {
            let Commands::Bench {
                subcommand:
                    BenchSubcommand::Gen {
                        subcommand:
                            GenSubcommand::H2o {
                                scale,
                                seed,
                                order,
                                ..
                            },
                    },
                ..
            } = cli.command
            else {
                panic!("not a `bench gen h2o` command");
            };
            (scale, seed, H2oOrder::from(order))
        };
```

with

```rust
        let fields = |cli: Cli| {
            let Commands::Bench {
                subcommand:
                    BenchSubcommand::Gen {
                        subcommand:
                            GenSubcommand::H2o {
                                spec, ..
                            },
                    },
                ..
            } = cli.command
            else {
                panic!("not a `bench gen h2o` command");
            };
            (spec.scale, spec.seed, spec.order)
        };
```

(the `use kermit_bench::H2oOrder;` at the top of that test stays: its assertions compare against `H2oOrder::Shuffled` and `H2oOrder::Sorted`).

(d) Add `parse_gen` and the new test after `h2o_bench_name_is_scale_and_tag`, before the closing brace of `mod tests`. Stories 7 and 8 add their kinds' arms to `parse_gen` and their cases to the test:

```rust
    /// Parses `bench gen <args>` (the kind first, its `--tag` among the
    /// flags) and returns the spec the subcommand carries, as the YAML
    /// `generator:` block would spell it.
    fn parse_gen(args: &[&str]) -> kermit_bench::GeneratorSpec {
        let mut argv = vec!["kermit", "bench", "gen"];
        argv.extend_from_slice(args);
        let cli = Cli::try_parse_from(argv)
            .unwrap_or_else(|e| panic!("{args:?} did not parse: {e}"));
        let Commands::Bench {
            subcommand:
                BenchSubcommand::Gen {
                    subcommand,
                },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen` command: {args:?}");
        };
        match subcommand {
            | GenSubcommand::Snap {
                spec, ..
            } => spec.into(),
            | GenSubcommand::H2o {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Job {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Watdiv { .. } | GenSubcommand::Lubm { .. } => {
                panic!("`bench gen {args:?}` does not carry a spec yet")
            },
        }
    }

    /// A command line with only its required flags gives the spec a YAML
    /// block with only its required keys gives, so clap's defaults and
    /// serde's cannot drift apart; and a flag that is given reaches the spec.
    #[test]
    fn required_flags_parse_as_required_yaml_keys() {
        use kermit_bench::{GeneratorSpec, H2oOrder, H2oSpec, JobSpec};

        let from_yaml = |yaml: &str| -> GeneratorSpec {
            serde_yaml::from_str(yaml).unwrap_or_else(|e| panic!("{yaml:?}: {e}"))
        };
        let digest = "ab".repeat(32);
        let url = "https://example.invalid/g.ungraph.txt.gz";

        let cases: Vec<(Vec<&str>, String)> = vec![
            (
                vec!["snap", "--graph", "com-amazon", "--tag", "t"],
                "kind: snap\ngraph: com-amazon\n".to_string(),
            ),
            (
                vec![
                    "snap",
                    "--url",
                    url,
                    "--sha256",
                    digest.as_str(),
                    "--tag",
                    "t",
                ],
                format!("kind: snap\nurl: {url}\nsha256: {digest}\n"),
            ),
            (
                vec!["h2o", "--scale", "10000000", "--tag", "t"],
                "kind: h2o\nscale: 10000000\n".to_string(),
            ),
            (
                vec![
                    "h2o", "--scale", "12000000", "--seed", "7", "--order", "sorted", "--tag",
                    "t",
                ],
                "kind: h2o\nscale: 12000000\nseed: 7\norder: sorted\n".to_string(),
            ),
            (
                vec!["job", "--template", "6", "--tag", "t"],
                "kind: job\ntemplate: 6\n".to_string(),
            ),
        ];
        for (args, yaml) in &cases {
            assert_eq!(parse_gen(args), from_yaml(yaml), "{args:?} against {yaml:?}");
        }

        // The comparison is not vacuous: the defaults are the documented
        // ones, and a flag that is given moves the spec.
        assert_eq!(
            parse_gen(&["h2o", "--scale", "10000000", "--tag", "t"]),
            GeneratorSpec::H2o(H2oSpec {
                scale: 10_000_000,
                seed: 108,
                order: H2oOrder::Shuffled,
            })
        );
        assert_eq!(
            parse_gen(&["job", "--template", "6", "--tag", "t"]),
            GeneratorSpec::Job(JobSpec {
                template: 6
            })
        );
        assert_ne!(
            parse_gen(&["job", "--template", "6", "--tag", "t"]),
            parse_gen(&["job", "--template", "7", "--tag", "t"])
        );
    }
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit gen`

Expected: the binary's test build fails to compile, e.g. `error[E0026]: variant `GenSubcommand::Snap` does not have a field named `spec``, and the same for `H2o` and `Job`.

- [ ] **Step 3: Implement**

All in `kermit/src/bench/gen.rs`.

(a) Delete the three CLI mirror enums and their `From` impls: everything from the doc comment line `/// The CLI spelling of `kermit_bench::SnapGraph`. kermit-bench has no clap` through the closing brace of `impl From<H2oOrderArg> for kermit_bench::H2oOrder` (that is `SnapGraphArg`, its `From`, `SnapQueryArg`, its `From`, `H2oOrderArg`, its `From`, with the `#[allow(clippy::enum_variant_names)]` line and the `//` comment lines above `SnapGraphArg`), leaving `GenTarget`'s `impl` followed directly by `#[derive(Subcommand)] pub(crate) enum GenSubcommand`.

(b) In `GenSubcommand`, replace the `Snap`, `H2o` and `Job` variants, i.e. exactly this text:

```rust
    /// Generate a SNAP community-graph benchmark (#96)
    Snap {
        /// A named graph with a pinned download
        #[arg(
            long,
            value_enum,
            required_unless_present = "url",
            conflicts_with_all = ["url", "sha256"]
        )]
        graph: Option<SnapGraphArg>,

        /// A SNAP edge-list `.gz` URL; requires --sha256
        #[arg(long, value_name = "URL", requires = "sha256")]
        url: Option<String>,

        /// SHA-256 of the `.gz` at --url (64 lowercase hex)
        #[arg(long, value_name = "HEX", requires = "url")]
        sha256: Option<String>,

        /// Queries to emit, comma-separated (default: all four)
        #[arg(long, value_enum, value_delimiter = ',')]
        queries: Vec<SnapQueryArg>,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate an H2O db-benchmark join benchmark (#95)
    H2o {
        /// N, the rows of the fact table `x` (at least 10000000, upstream's
        /// floor)
        #[arg(
            long,
            value_name = "N",
            value_parser = clap::value_parser!(u32).range(i64::from(kermit_bench::H2O_MIN_SCALE)..)
        )]
        scale: u32,

        /// Random seed (default: upstream's 108)
        #[arg(long, value_name = "SEED", default_value_t = kermit_bench::DEFAULT_H2O_SEED)]
        seed: u32,

        /// Row order of every relation
        #[arg(long, value_enum, default_value_t = H2oOrderArg::Shuffled)]
        order: H2oOrderArg,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate one Join Order Benchmark template on the fly (needs DuckDB)
    Job {
        /// The JOB template to generate, 1-33: every variant of it (`6` is
        /// `6a`-`6f`) becomes one query of the benchmark
        #[arg(long, value_name = "N", required = true)]
        template: u8,

        #[command(flatten)]
        target: GenTarget,
    },
```

with

```rust
    /// Generate a SNAP community-graph benchmark (#96)
    Snap {
        #[command(flatten)]
        spec: kermit_bench::SnapSpec,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate an H2O db-benchmark join benchmark (#95)
    H2o {
        #[command(flatten)]
        spec: kermit_bench::H2oSpec,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate one Join Order Benchmark template on the fly (needs DuckDB)
    Job {
        #[command(flatten)]
        spec: kermit_bench::JobSpec,

        #[command(flatten)]
        target: GenTarget,
    },
```

(the variant's doc comment is each subcommand's `about`; the struct docs of the specs do not override it, because clap applies a variant's own `about` after its flattened fields).

(c) In `run`, replace the three arms

```rust
        | GenSubcommand::Snap {
            graph,
            url,
            sha256,
            queries,
            target,
        } => run_gen_snap(graph, url, sha256, queries, target),

        | GenSubcommand::H2o {
            scale,
            seed,
            order,
            target,
        } => run_gen_h2o(scale, seed, order, target),

        | GenSubcommand::Job {
            template,
            target,
        } => run_gen_job(template, target),
```

with

```rust
        | GenSubcommand::Snap {
            spec,
            target,
        } => run_gen_snap(spec, target),

        | GenSubcommand::H2o {
            spec,
            target,
        } => run_gen_h2o(spec, target),

        | GenSubcommand::Job {
            spec,
            target,
        } => run_gen_job(spec, target),
```

(d) Replace `run_gen_snap` in full, from its doc comment `/// Handler for `bench gen snap`: download (or take) a SNAP edge list and write` through its closing brace, with:

```rust
/// Handler for `bench gen snap`: download (or take) a SNAP edge list and write
/// a benchmark from it through [`kermit_generate::snap::SnapGenerator`].
///
/// The benchmark is named by [`snap_bench_name`]. The name, the digest and
/// the URL are checked once, by validating the equivalent declarative spec,
/// before anything is downloaded. The run has no `spec_hash`, like every
/// imperative `bench gen`.
fn run_gen_snap(spec: kermit_bench::SnapSpec, target: GenTarget) -> anyhow::Result<()> {
    use kermit_generate::snap::{SnapGenerator, SnapSource};

    let bench_name = snap_bench_name(spec.graph, spec.url.as_deref(), &target.tag)?;

    BenchmarkDefinition {
        name: bench_name.clone(),
        description: String::new(),
        relations: vec![],
        queries: vec![],
        generator: Some(spec.clone().into()),
    }
    .validate()?;

    let kermit_bench::SnapSpec {
        graph,
        url,
        sha256,
        queries,
    } = spec;
    let source = match (graph, url, sha256) {
        | (Some(g), None, None) => SnapSource::named(g),
        | (None, Some(url), Some(sha256)) => SnapSource::Remote {
            url,
            sha256,
        },
        | _ => anyhow::bail!("pass --graph, or --url together with --sha256"),
    };
    let out = target.prepare("snap", &bench_name)?;
    let generator = SnapGenerator::new(
        kermit_rdf::generator::Target {
            out_dir: &out,
            bench_name: &bench_name,
            tag: &target.tag,
            spec_hash: None,
        },
        graph,
        source,
        queries.as_deref(),
    );
    kermit_generate::run(&generator)?;
    eprintln!("snap benchmark written to {}", out.display());
    Ok(())
}
```

(e) Replace `run_gen_h2o` in full, from `/// Handler for `bench gen h2o`: generate the H2O db-benchmark join relations` through its closing brace (leave `h2o_bench_name` above it):

```rust
/// Handler for `bench gen h2o`: generate the H2O db-benchmark join relations
/// and queries through [`kermit_generate::h2o::H2oGenerator`].
///
/// The benchmark is named by [`h2o_bench_name`]. The equivalent declarative
/// spec is validated first (the floor and the name), before anything is
/// written. The run has no `spec_hash`, like every imperative `bench gen`.
fn run_gen_h2o(spec: kermit_bench::H2oSpec, target: GenTarget) -> anyhow::Result<()> {
    use kermit_generate::h2o::{H2oGenerator, KeyPlan};

    let bench_name = h2o_bench_name(spec.scale, &target.tag);

    BenchmarkDefinition {
        name: bench_name.clone(),
        description: String::new(),
        relations: vec![],
        queries: vec![],
        generator: Some(spec.clone().into()),
    }
    .validate()?;

    let plan = KeyPlan::for_scale(spec.scale)?;
    let out = target.prepare("h2o", &bench_name)?;
    let generator = H2oGenerator::new(
        kermit_rdf::generator::Target {
            out_dir: &out,
            bench_name: &bench_name,
            tag: &target.tag,
            spec_hash: None,
        },
        plan,
        spec.seed,
        spec.order,
    );
    kermit_generate::run(&generator)?;
    eprintln!("h2o benchmark written to {}", out.display());
    Ok(())
}
```

(f) Replace `run_gen_job` in full, from its doc comment `/// Handler for `bench gen job`: generate one JOB template into` through its closing brace, with the same body except that it takes the spec. Its `TEMPLATES` check can no longer fire (clap's range refuses first); it stays until Story 6 removes it with the handler.

```rust
/// Handler for `bench gen job`: generate one JOB template into
/// `job-{template}-{tag}` through `kermit-generate`, with no spec hash (like
/// `bench gen lubm`). The range and the benchmark's name are checked first and
/// DuckDB is located before the output directory is made, so a bad template,
/// a bad tag or a host without DuckDB leaves nothing behind. A raw cache that
/// is then refused or fails to build still leaves the empty `job-N-<tag>`
/// output directory `GenTarget::prepare` made, as SNAP's download inside
/// `generate` does; discovery ignores a directory without `meta.json`.
fn run_gen_job(spec: kermit_bench::JobSpec, target: GenTarget) -> anyhow::Result<()> {
    use kermit_generate::job::{duckdb::Duckdb, raw, JobGenerator, TEMPLATES};

    let template = spec.template;
    anyhow::ensure!(
        TEMPLATES.contains(&template),
        "--template {template} is not a JOB template: the benchmark has templates {}..={}",
        TEMPLATES.start(),
        TEMPLATES.end()
    );
    let bench_name = format!("job-{template}-{}", target.tag);
    // The name is checked here, as `run_gen_snap` does, because `run` would
    // check it only after the raw cache and every filter had been built.
    BenchmarkDefinition {
        name: bench_name.clone(),
        description: String::new(),
        relations: vec![],
        queries: vec![],
        generator: Some(spec.into()),
    }
    .validate()?;
    let duckdb = Duckdb::locate()?;
    let out_dir = target.prepare("job", &bench_name)?;
    let cache = raw::ensure(&duckdb, &raw::default_raw_dir()?)?;
    let generator = JobGenerator {
        template,
        raw: &cache,
        duckdb: &duckdb,
        target: kermit_rdf::generator::Target {
            out_dir: &out_dir,
            bench_name: &bench_name,
            tag: &target.tag,
            spec_hash: None,
        },
    };
    let meta = kermit_generate::run(&generator)?;
    eprintln!(
        "[gen job] wrote {} (relations={}, queries={})",
        out_dir.display(),
        meta.relation_count,
        meta.query_count
    );
    Ok(())
}
```

Then run `direnv exec . cargo fmt --all` (the repo's rustfmt is nightly-only, which the direnv shell provides).

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit gen`

Expected: `test result: ok.`, including `bench::gen::tests::required_flags_parse_as_required_yaml_keys`, `snap_flags_conflict_and_require_as_documented`, `h2o_flags_default_and_enforce_the_floor`, `snap_bench_name_follows_the_graph_or_the_url_stem` and `h2o_bench_name_is_scale_and_tag`; the two deleted name-pinning tests are gone from the list.

Then the CLI tests that run the real binary, which pin that the flags, their ranges and their messages are unchanged:

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_snap_gen --test cli_job_gen --test cli_gen_scale_range`

Expected: `test result: ok.` for each of the three binaries (`--template 0` and `--template 34` still fail naming `--template` and `1..=33`, now from clap, exit 2; `bench gen h2o --scale 0` and `--scale 9999999` are still usage errors; the SNAP flag conflicts are unchanged; the DuckDB-gated JOB tests skip without DuckDB, as before).

Then the story gates for the touched packages: `direnv exec . cargo fmt --all -- --check` and `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit-bench -p kermit --all-targets -- -D warnings`, both with no output beyond the build lines.

- [ ] **Step 5: Commit**

```bash
git commit -m "refactor(kermit): the snap, h2o and job subcommands flatten their spec struct" -- kermit/src/bench/gen.rs
```

## Story 4: The kind layer, with H2O as its first kind

- **Developer:** intermediate-dev
- **Files:** `kermit/src/kinds/mod.rs`, `kermit/src/kinds/h2o.rs`, `kermit/src/main.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`
- **Interfaces:** exposes `BenchmarkKind`, `NoTools`, `tools_from_env`, `gen::<K>`, `regenerate::<K>`, `dispatch`'s `clear`, `kind_name`, `GenTarget::refuse_workspace_name`; uses Stories 2–3's `H2oSpec` and its clap derive
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test h2o_generate --test cli_gen_scale_range'`
- **Review:** deep (the drivers and the reordered cache removal every later kind uses)

This story creates the kind layer every later story moves a generator onto. `kinds/mod.rs` holds the `BenchmarkKind` trait (one kind's name, spec, tools, preflight and generation), `NoTools` and `tools_from_env`; `kinds/h2o.rs` is the first kind, merging today's `run_h2o` (`materialize.rs`) and `run_gen_h2o` (`gen.rs`). Task 4.1 is the `bench gen` side: the generic `gen::<K>` driver, `GenTarget::refuse_workspace_name` split out of `GenTarget::prepare`, H2O's subcommand gaining `tools: NoTools`, and the summary line `[gen h2o] wrote …`. Task 4.2 is the `materialize` side: `dispatch` takes a `clear` closure, so `materialize` no longer removes a drifted or outdated cache itself and a kind's `preflight` runs before the removal (Decision 9); `regenerate::<K>` and `kind_name` are new, and the arms not yet moved call `clear()` and then their old `run_<kind>`. Both tasks also add a test-only `Probe` kind (`kinds::testing`) that records the order the driver's steps run in, so the orderings are tested, not assumed. No landmine marker appears in this story's code. Stories 2 and 3 have already landed when this story starts, so `GeneratorSpec`'s variants are newtypes (`GeneratorSpec::H2o(H2oSpec)`) and `GenSubcommand::H2o` already flattens `spec: kermit_bench::H2oSpec` and `target: GenTarget`; each step says where that matters.

### Task 4.1: The trait, H2O, and `bench gen`'s generic driver

**Files:**
- Create: `kermit/src/kinds/mod.rs`
- Create: `kermit/src/kinds/h2o.rs`
- Modify: `kermit/src/main.rs:27-31` (register `mod kinds;`)
- Modify: `kermit/src/bench/gen.rs` (module doc, imports, `GenTarget`, `GenSubcommand::H2o`, `run`, `run_gen_h2o`, the snap and job handlers, tests)
- Test: `kermit/src/bench/gen.rs` (`mod tests`), `kermit/src/kinds/h2o.rs` (`mod tests`)

- [ ] **Step 1: Write the failing tests**

In `kermit/src/bench/gen.rs`, extend the `use` of `mod tests` (currently `use { super::*, crate::{BenchSubcommand, Cli, Commands}, clap::Parser, };`) to:

```rust
    use {
        super::*,
        crate::{
            kinds::testing::{self, Probe},
            BenchSubcommand, Cli, Commands,
        },
        clap::Parser,
    };
```

and append these tests at the end of `mod tests` (after `h2o_flags_default_and_enforce_the_floor`; the old `h2o_bench_name_is_scale_and_tag` test is deleted in Step 3, its body moves to `kinds/h2o.rs`):

```rust
    /// A `GenTarget` writing under `parent`, as `--tag <tag> --output-dir <parent>` does.
    fn probe_target(parent: &tempfile::TempDir, tag: &str) -> GenTarget {
        GenTarget {
            tag: tag.to_string(),
            output_dir: Some(parent.path().to_path_buf()),
        }
    }

    /// `gen` names, validates, refuses, preflights, prepares and generates, in
    /// that order, and hands `generate` a target with no `spec_hash`, the
    /// tag, and an output directory that already exists.
    #[test]
    fn gen_runs_its_steps_in_order() {
        testing::reset();
        let parent = tempfile::tempdir().unwrap();
        gen::<Probe>(
            testing::spec(),
            NoTools {},
            probe_target(&parent, "ok"),
        )
        .unwrap();
        assert_eq!(testing::take_log(), [
            "preflight",
            "generate tag=ok spec_hash=None dir_exists=true"
        ]);
        assert!(parent.path().join("probe-ok").is_dir());
    }

    /// A failing `preflight` leaves nothing behind: the output directory is
    /// made only after it.
    #[test]
    fn gen_makes_no_directory_when_preflight_fails() {
        testing::reset();
        testing::fail_preflight();
        let parent = tempfile::tempdir().unwrap();
        let err = gen::<Probe>(
            testing::spec(),
            NoTools {},
            probe_target(&parent, "fails"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("probe preflight failed"), "{err:#}");
        assert_eq!(testing::take_log(), ["preflight"]);
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
    }

    /// An invalid spec is refused before anything else runs, `preflight`
    /// included (Decision 8: every `bench gen` validates first).
    #[test]
    fn gen_validates_the_spec_before_preflight() {
        testing::reset();
        let parent = tempfile::tempdir().unwrap();
        let below_the_floor = kermit_bench::H2oSpec {
            scale: 1,
            ..testing::spec()
        };
        let err = gen::<Probe>(
            below_the_floor,
            NoTools {},
            probe_target(&parent, "invalid"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("below the floor"), "{err:#}");
        assert!(testing::take_log().is_empty());
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
    }

    /// A tag that makes a workspace benchmark's name is refused with the
    /// message `GenTarget::prepare` used to give; another tag is not.
    #[test]
    fn a_workspace_benchmark_name_is_refused() {
        let target = GenTarget {
            tag: "dev".to_string(),
            output_dir: None,
        };
        let err = target.refuse_workspace_name("h2o").unwrap_err().to_string();
        assert!(
            err.contains("already exists in the workspace") && err.contains("--tag \"dev\""),
            "{err}"
        );
        target.refuse_workspace_name("h2o-10000000-dev").unwrap();
    }
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit gen`

Expected: the build fails, `error[E0432]: unresolved import `crate::kinds``, `error[E0425]: cannot find function `gen` in this scope` and `error[E0599]: no method named `refuse_workspace_name` found for struct `GenTarget``.

- [ ] **Step 3: Implement**

**3a. `kermit/src/kinds/mod.rs`** (new):

```rust
//! The generated-benchmark kinds: one [`BenchmarkKind`] per generator, shared
//! by `bench gen <kind>` (`bench::gen::gen`) and by the YAML path
//! (`materialize::regenerate`), so a kind's naming, tools, preflight and
//! generation are written once.
//!
//! A kind is a marker type in its own file (`h2o.rs`: [`H2o`]) implementing
//! [`BenchmarkKind`] over its `kermit_bench` spec struct. The `GeneratorSpec`
//! match in `materialize::dispatch` and the `GenSubcommand` variant are the
//! two sites that name the marker.

use kermit_bench::GeneratorSpec;

mod h2o;

pub(crate) use h2o::H2o;

/// One generated-benchmark kind: how `bench gen <kind>` names it, and how both
/// `bench gen` and `materialize` turn its spec into a cache directory.
pub(crate) trait BenchmarkKind {
    /// The YAML `kind` and the `bench gen` subcommand (`"h2o"`).
    const KIND: &'static str;
    /// The kind's spec (`kermit_bench::H2oSpec`).
    type Spec: Into<GeneratorSpec> + Clone;
    /// External-tool overrides, each a flag with an environment fallback
    /// (`--watdiv-bin` / `KERMIT_WATDIV_BIN`); `NoTools` for a kind with none.
    type Tools: clap::Args + clap::FromArgMatches;
    /// What `preflight` found: a resolved binary or jar, a located DuckDB.
    type Ready;
    /// `bench gen`'s benchmark name (`h2o-{scale}-{tag}`).
    fn bench_name(spec: &Self::Spec, tag: &str) -> anyhow::Result<String>;
    /// Checks the host can run the generator. Creates and deletes no file.
    fn preflight(spec: &Self::Spec, tools: Self::Tools) -> anyhow::Result<Self::Ready>;
    /// Writes the benchmark into `target.out_dir`; returns `bench gen`'s summary.
    fn generate(
        spec: &Self::Spec, ready: &Self::Ready, target: kermit_rdf::generator::Target<'_>,
    ) -> anyhow::Result<String>;
}

/// The tools of a kind that needs none: it adds no flag to its subcommand.
#[derive(clap::Args, Debug, Clone, Copy, Default)]
pub(crate) struct NoTools {}

/// A test-only kind that records the order its steps run in, so a driver's
/// ordering is checked rather than assumed. It reuses H2O's spec; its
/// `preflight` can be made to fail, and nothing it does touches the disk.
#[cfg(test)]
pub(crate) mod testing {
    use {
        super::{BenchmarkKind, NoTools},
        kermit_bench::H2oSpec,
        kermit_rdf::generator::Target,
        std::cell::{Cell, RefCell},
    };

    thread_local! {
        static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static FAIL_PREFLIGHT: Cell<bool> = const { Cell::new(false) };
    }

    /// Clears this thread's log and makes `preflight` succeed again.
    pub(crate) fn reset() {
        LOG.with_borrow_mut(Vec::clear);
        FAIL_PREFLIGHT.set(false);
    }

    /// Appends `step` to this thread's log.
    pub(crate) fn record(step: impl Into<String>) {
        LOG.with_borrow_mut(|log| log.push(step.into()));
    }

    /// Returns and clears this thread's log.
    pub(crate) fn take_log() -> Vec<String> { LOG.with_borrow_mut(std::mem::take) }

    /// Makes `Probe::preflight` fail until the next [`reset`].
    pub(crate) fn fail_preflight() { FAIL_PREFLIGHT.set(true); }

    /// A valid spec (H2O's floor, seed and order).
    pub(crate) fn spec() -> H2oSpec {
        H2oSpec {
            scale: kermit_bench::H2O_MIN_SCALE,
            seed: kermit_bench::DEFAULT_H2O_SEED,
            order: kermit_bench::H2oOrder::Shuffled,
        }
    }

    /// The recording kind: `bench_name` is `probe-{tag}`, `preflight` and
    /// `generate` log themselves.
    pub(crate) struct Probe;

    impl BenchmarkKind for Probe {
        type Ready = ();
        type Spec = H2oSpec;
        type Tools = NoTools;

        const KIND: &'static str = "probe";

        fn bench_name(_spec: &H2oSpec, tag: &str) -> anyhow::Result<String> {
            Ok(format!("probe-{tag}"))
        }

        fn preflight(_spec: &H2oSpec, _tools: NoTools) -> anyhow::Result<()> {
            record("preflight");
            anyhow::ensure!(!FAIL_PREFLIGHT.get(), "probe preflight failed");
            Ok(())
        }

        fn generate(_spec: &H2oSpec, _ready: &(), target: Target<'_>) -> anyhow::Result<String> {
            record(format!(
                "generate tag={} spec_hash={:?} dir_exists={}",
                target.tag,
                target.spec_hash,
                target.out_dir.is_dir()
            ));
            Ok("probe".to_string())
        }
    }
}
```

**3b. `kermit/src/kinds/h2o.rs`** (new):

```rust
//! The H2O db-benchmark joins (`kind: h2o`, #95): its benchmark name, its
//! preflight (the key plan of its scale) and its generation through
//! [`kermit_generate::h2o::H2oGenerator`].

use {
    super::{BenchmarkKind, NoTools},
    kermit_bench::H2oSpec,
    kermit_generate::h2o::{H2oGenerator, KeyPlan},
    kermit_rdf::generator::Target,
};

/// The H2O kind. It needs no external tool: nothing is downloaded.
pub(crate) struct H2o;

impl BenchmarkKind for H2o {
    type Ready = KeyPlan;
    type Spec = H2oSpec;
    type Tools = NoTools;

    const KIND: &'static str = "h2o";

    /// `h2o-<scale>-<tag>`, as `bench gen lubm` names `lubm-<scale>-<tag>`.
    /// The seed and the order go to `meta.json`, not the name.
    fn bench_name(spec: &H2oSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("h2o-{}-{tag}", spec.scale))
    }

    /// The key plan of the spec's scale, which is an error below 1,000,000
    /// rows (`small` would have no key).
    fn preflight(spec: &H2oSpec, _tools: NoTools) -> anyhow::Result<KeyPlan> {
        KeyPlan::for_scale(spec.scale)
    }

    fn generate(spec: &H2oSpec, plan: &KeyPlan, target: Target<'_>) -> anyhow::Result<String> {
        let meta = kermit_generate::run(&H2oGenerator::new(target, *plan, spec.seed, spec.order))?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}

#[cfg(test)]
mod tests {
    use {super::*, kermit_bench::H2oOrder};

    fn spec(scale: u32) -> H2oSpec {
        H2oSpec {
            scale,
            seed: 108,
            order: H2oOrder::Shuffled,
        }
    }

    /// `h2o-<scale>-<tag>`, as `bench gen lubm` names `lubm-<scale>-<tag>`.
    #[test]
    fn bench_name_is_scale_and_tag() {
        assert_eq!(
            H2o::bench_name(&spec(10_000_000), "dev").unwrap(),
            "h2o-10000000-dev"
        );
        assert_eq!(
            H2o::bench_name(&spec(12_000_000), "a-b").unwrap(),
            "h2o-12000000-a-b"
        );
    }

    /// The preflight is the key plan: the floor's plan builds, and a scale
    /// whose `small` would have no key is refused, naming the plan.
    #[test]
    fn preflight_is_the_key_plan_of_the_scale() {
        H2o::preflight(&spec(10_000_000), NoTools {}).unwrap();
        let err = H2o::preflight(&spec(999_999), NoTools {}).unwrap_err();
        assert!(err.to_string().contains("small = 0"), "{err:#}");
    }
}
```

**3c. `kermit/src/main.rs`**: register the module. Current lines 27-31:

```rust
mod bench;
mod bench_report;
mod execution;
mod materialize;
mod options;
```

become

```rust
mod bench;
mod bench_report;
mod execution;
mod kinds;
mod materialize;
mod options;
```

**3d. `kermit/src/bench/gen.rs`.**

(i) The module doc and imports. Replace the module doc's lines 1-8

```rust
//! `bench gen`: generate a benchmark on the fly into the cache, where `bench
//! list` and `bench run` discover it.
//!
//! [`GenSubcommand`] is the clap subtree and [`run`] hands it to one handler
//! per kind. `watdiv` and `lubm` drive `kermit-rdf`'s pipelines and take their
//! own output flags; `snap`, `h2o` and `job` are `kermit_generate::Generator`s
//! and share [`GenTarget`]'s. No handler records a `spec_hash`, which is what
//! marks a generation as imperative rather than a workspace YAML's.
```

with

```rust
//! `bench gen`: generate a benchmark on the fly into the cache, where `bench
//! list` and `bench run` discover it.
//!
//! [`GenSubcommand`] is the clap subtree and [`run`] hands it to one handler
//! per kind. A kind on the kind layer (`h2o`; the rest move over kind by kind)
//! goes through the one generic driver [`gen`] over
//! [`crate::kinds::BenchmarkKind`], with [`GenTarget`]'s output flags; the
//! others keep their own handlers. No handler records a `spec_hash`, which is
//! what marks a generation as imperative rather than a workspace YAML's.
```

and the `use` block (currently `crate::materialize::{vendored_lubm_jar, vendored_watdiv_root, workspace_root},` as its first entry) with

```rust
use {
    crate::{
        kinds::{BenchmarkKind, H2o, NoTools},
        materialize::{vendored_lubm_jar, vendored_watdiv_root, workspace_root},
    },
    clap::Subcommand,
    kermit_bench::BenchmarkDefinition,
    std::path::PathBuf,
};
```

(ii) `GenTarget`. Replace this head of `impl GenTarget` (current text):

```rust
impl GenTarget {
    /// Resolves and creates `bench_name`'s output directory, as `bench gen
    /// lubm` does: refuses a name a workspace YAML already uses, and notes
    /// an undiscovered `--output-dir` and a non-empty directory on stderr.
    fn prepare(&self, kind: &str, bench_name: &str) -> anyhow::Result<PathBuf> {
        let workspace_names = kermit_bench::discovery::list_benchmarks(&workspace_root())
            .map_err(|e| anyhow::anyhow!("failed to enumerate workspace benchmarks: {e}"))?;
        if workspace_names.iter().any(|n| n == bench_name) {
            anyhow::bail!(
                "--tag {:?} produces bench name {bench_name:?} which already exists in the \
                 workspace; pick a different tag",
                self.tag
            );
        }
        let out = kermit_generate::output_dir(bench_name, self.output_dir.as_deref())?;
```

with

```rust
impl GenTarget {
    /// Refuses a benchmark name a workspace YAML already uses. It runs before
    /// a kind's `preflight`, which runs before [`GenTarget::prepare`], so a
    /// refused name touches nothing.
    fn refuse_workspace_name(&self, bench_name: &str) -> anyhow::Result<()> {
        let workspace_names = kermit_bench::discovery::list_benchmarks(&workspace_root())
            .map_err(|e| anyhow::anyhow!("failed to enumerate workspace benchmarks: {e}"))?;
        if workspace_names.iter().any(|n| n == bench_name) {
            anyhow::bail!(
                "--tag {:?} produces bench name {bench_name:?} which already exists in the \
                 workspace; pick a different tag",
                self.tag
            );
        }
        Ok(())
    }

    /// Resolves and creates `bench_name`'s output directory: notes an
    /// undiscovered `--output-dir` and a non-empty directory on stderr.
    fn prepare(&self, kind: &str, bench_name: &str) -> anyhow::Result<PathBuf> {
        let out = kermit_generate::output_dir(bench_name, self.output_dir.as_deref())?;
```

(the rest of `prepare`, from `if !out.discovered {` on, is unchanged).

(iii) The two handlers not yet on the kind layer used `prepare` for the workspace refusal, so each calls it itself, right before `prepare`, in the same order as before. In `run_gen_snap`, the line

```rust
    let out = target.prepare("snap", &bench_name)?;
```

becomes

```rust
    target.refuse_workspace_name(&bench_name)?;
    let out = target.prepare("snap", &bench_name)?;
```

and in `run_gen_job`, the line

```rust
    let out_dir = target.prepare("job", &bench_name)?;
```

becomes

```rust
    target.refuse_workspace_name(&bench_name)?;
    let out_dir = target.prepare("job", &bench_name)?;
```

(Stories 5 and 6 delete these handlers.)

(iv) The H2O variant. Replace `GenSubcommand::H2o` (it follows the doc comment `/// Generate an H2O db-benchmark join benchmark (#95)`; after Story 3 it holds `spec: kermit_bench::H2oSpec` and `target: GenTarget`) with:

```rust
    /// Generate an H2O db-benchmark join benchmark (#95)
    H2o {
        #[command(flatten)]
        spec: kermit_bench::H2oSpec,

        #[command(flatten)]
        tools: NoTools,

        #[command(flatten)]
        target: GenTarget,
    },
```

and its arm in `run` (after Story 3: `| GenSubcommand::H2o { spec, target } => run_gen_h2o(spec, target),`, in whatever layout rustfmt gave it) with:

```rust
        | GenSubcommand::H2o {
            spec,
            tools,
            target,
        } => gen::<H2o>(spec, tools, target),
```

(v) The driver. Insert after `run`'s closing brace, before the doc comment of `run_gen_watdiv` (`/// Handler for `bench gen watdiv`: materialise a fresh WatDiv benchmark on`):

```rust
/// The one `bench gen` driver, for every kind on the kind layer. It runs, in
/// order: the benchmark's name (`K::bench_name`); the equivalent declarative
/// spec's validation, so a bad scale, template or name fails before anything
/// else; the refusal of a name a workspace YAML uses; `K::preflight`, which
/// creates and deletes nothing, so a host that cannot run the generator
/// fails before the output directory exists; `GenTarget::prepare`;
/// `K::generate`; and the summary line `[gen <kind>] wrote <dir> (<summary>)`.
/// The run has no `spec_hash`, which marks it as imperative rather than a
/// workspace YAML's.
fn gen<K: BenchmarkKind>(
    spec: K::Spec, tools: K::Tools, target: GenTarget,
) -> anyhow::Result<()> {
    let bench_name = K::bench_name(&spec, &target.tag)?;
    BenchmarkDefinition {
        name: bench_name.clone(),
        description: String::new(),
        relations: vec![],
        queries: vec![],
        generator: Some(spec.clone().into()),
    }
    .validate()?;
    target.refuse_workspace_name(&bench_name)?;
    let ready = K::preflight(&spec, tools)?;
    let out_dir = target.prepare(K::KIND, &bench_name)?;
    let summary = K::generate(&spec, &ready, kermit_rdf::generator::Target {
        out_dir: &out_dir,
        bench_name: &bench_name,
        tag: &target.tag,
        spec_hash: None,
    })?;
    eprintln!("[gen {}] wrote {} ({summary})", K::KIND, out_dir.display());
    Ok(())
}
```

(vi) Delete the two H2O handlers, `h2o_bench_name` and `run_gen_h2o`, with their doc comments: from `/// The name of a `bench gen h2o` benchmark: `h2o-<scale>-<tag>`, as `bench` through the `Ok(())` and `}` that close `run_gen_h2o` (the lines `eprintln!("h2o benchmark written to {}", out.display());`, `Ok(())`, `}`). Delete the test `h2o_bench_name_is_scale_and_tag` and its doc comment at the end of `mod tests` (its assertions are `bench_name_is_scale_and_tag` in `kinds/h2o.rs`). A test that destructures `GenSubcommand::H2o { .. }` by field names (such as `h2o_flags_default_and_enforce_the_floor`) needs a `..` for the new `tools` field if its pattern has none; nothing else in it changes.

Run `direnv exec . cargo fmt --all` afterwards (never plain `cargo fmt`); it settles the layout of the code above.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit gen`

Expected: builds, and `gen_runs_its_steps_in_order`, `gen_makes_no_directory_when_preflight_fails`, `gen_validates_the_spec_before_preflight`, `a_workspace_benchmark_name_is_refused`, `h2o_flags_default_and_enforce_the_floor` and the SNAP flag tests pass: `test result: ok.`

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds`

Expected: `kinds::h2o::tests::bench_name_is_scale_and_tag` and `kinds::h2o::tests::preflight_is_the_key_plan_of_the_scale` pass.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit --all-targets -- -D warnings`

Expected: no warnings. (`BenchmarkKind::KIND`, `NoTools` and `H2o` are all used by `run`; `tools_from_env` arrives with Task 4.2, which uses it.)

- [ ] **Step 5: Commit**

```bash
git add -N kermit/src/kinds/mod.rs kermit/src/kinds/h2o.rs
git commit -m "refactor(kermit): the kind layer, with H2O's bench gen on it" -- kermit/src/kinds/mod.rs kermit/src/kinds/h2o.rs kermit/src/main.rs kermit/src/bench/gen.rs
```

### Task 4.2: `materialize` regenerates through the kind, after preflight

**Files:**
- Modify: `kermit/src/kinds/mod.rs` (add `tools_from_env`)
- Modify: `kermit/src/materialize.rs:26-39` (imports), `:189-243` (`materialize`), `:276-330` (`dispatch`), `:481-497` (`run_h2o`), tests
- Test: `kermit/src/materialize.rs` (`mod tests`), `kermit/src/kinds/mod.rs` (`mod env_tests`)

- [ ] **Step 1: Write the failing tests**

In `kermit/src/kinds/mod.rs`, append at the end of the file:

```rust
#[cfg(test)]
mod env_tests {
    use {super::*, std::path::PathBuf};

    /// A tool set of one environment-backed flag and one plain flag, each
    /// with an environment variable nothing sets.
    #[derive(clap::Args, Debug)]
    struct Sample {
        #[arg(long, value_name = "PATH", env = "KERMIT_KINDS_TEST_NEVER_SET")]
        path: Option<PathBuf>,
        #[arg(long)]
        flag: bool,
    }

    /// An empty argument list gives every field its default, and `NoTools`
    /// parses too: this is the semantics both `bench gen` and `materialize`
    /// share for a kind's tools.
    #[test]
    fn tools_from_env_gives_the_defaults() {
        let sample = tools_from_env::<Sample>().unwrap();
        assert_eq!(sample.path, None);
        assert!(!sample.flag);
        tools_from_env::<NoTools>().unwrap();
    }
}
```

In `kermit/src/materialize.rs`, extend the `use` of `mod tests` (currently `use { super::*, kermit_bench::{QueryDefinition, RelationSource}, };`) to

```rust
    use {
        super::*,
        crate::kinds::testing::{self, Probe},
        kermit_bench::{H2oOrder, H2oSpec, QueryDefinition, RelationSource},
    };
```

and append these tests at the end of `mod tests` (after `h2o_cache_misses_hits_drifts_and_regenerates`):

```rust
    /// `regenerate` reads the kind's tools, runs `preflight`, then `clear`,
    /// then `generate`, in that order, and hands `generate` a target that
    /// carries the spec hash and takes the benchmark's name as its tag.
    #[test]
    fn regenerate_runs_preflight_then_clear_then_generate() {
        testing::reset();
        let dir = tempfile::tempdir().unwrap();
        regenerate::<Probe>(
            &testing::spec(),
            &|| {
                testing::record("clear");
                Ok(())
            },
            "probe-bench",
            dir.path(),
            "deadbeef",
        )
        .unwrap();
        assert_eq!(testing::take_log(), [
            "preflight",
            "clear",
            "generate tag=probe-bench spec_hash=Some(\"deadbeef\") dir_exists=true"
        ]);
    }

    /// A failing `preflight` stops `regenerate` before `clear`: Decision 9,
    /// a missing tool must not cost a drifted cache.
    #[test]
    fn regenerate_does_not_clear_when_preflight_fails() {
        testing::reset();
        testing::fail_preflight();
        let dir = tempfile::tempdir().unwrap();
        let err = regenerate::<Probe>(
            &testing::spec(),
            &|| {
                testing::record("clear");
                Ok(())
            },
            "probe-bench",
            dir.path(),
            "deadbeef",
        )
        .unwrap_err();
        assert!(err.to_string().contains("probe preflight failed"), "{err:#}");
        assert_eq!(testing::take_log(), ["preflight"]);
    }

    /// Decision 9 through `materialize`: `--force` over a drifted cache whose
    /// kind fails its preflight (an H2O scale of 999,999 has a `small` of no
    /// keys, which `materialize` does not validate) leaves the cache as it
    /// was and reports a generator failure naming the kind.
    #[test]
    fn force_over_a_drifted_cache_keeps_it_when_preflight_fails() {
        let root = tempfile::tempdir().unwrap();
        let subdir = root.path().join("h2o-cache");
        write_meta_and_yaml(&subdir, Some("stale"));
        let marker = subdir.join("planted.marker");
        fs::write(&marker, "planted").unwrap();
        let meta_bytes = fs::read(subdir.join("meta.json")).unwrap();
        let def = BenchmarkDefinition {
            name: "h2o-cache".to_string(),
            description: "x".to_string(),
            relations: vec![],
            queries: vec![],
            generator: Some(
                H2oSpec {
                    scale: 999_999,
                    seed: 108,
                    order: H2oOrder::Shuffled,
                }
                .into(),
            ),
        };
        match materialize(def, root.path(), true).unwrap_err() {
            | BenchError::Invalid {
                name,
                reason,
            } => {
                assert_eq!(name, "h2o-cache");
                assert!(
                    reason.starts_with("generator pipeline failed: the h2o generator: "),
                    "{reason}"
                );
                assert!(reason.contains("small = 0"), "{reason}");
            },
            | other => panic!("expected Invalid, got {other:?}"),
        }
        assert!(marker.exists(), "a failed preflight must not delete the cache");
        assert_eq!(fs::read(subdir.join("meta.json")).unwrap(), meta_bytes);
    }

    /// `kind_name` is each arm's `KIND`.
    #[test]
    fn kind_name_is_the_kinds_name() {
        let spec: GeneratorSpec = testing::spec().into();
        assert_eq!(kind_name(&spec), H2o::KIND);
    }
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- materialize kinds`

Expected: the build fails, `error[E0425]: cannot find function `tools_from_env` in this scope`, `error[E0425]: cannot find function `regenerate` in this scope` and `error[E0425]: cannot find function `kind_name` in this scope`.

- [ ] **Step 3: Implement**

**3a. `kermit/src/kinds/mod.rs`.** Insert after the `NoTools` struct (before `#[cfg(test)] pub(crate) mod testing`):

```rust
/// Reads a kind's tools from nothing but the environment: parses `T` from an
/// empty argument list through the same clap definition `bench gen` flattens
/// into its subcommand, so every field takes its `env` fallback or its
/// default. `materialize` has no flags, and this gives it the semantics
/// `bench gen` has.
pub(crate) fn tools_from_env<T: clap::Args + clap::FromArgMatches>() -> anyhow::Result<T> {
    let matches = T::augment_args(clap::Command::new("kermit")).try_get_matches_from(["kermit"])?;
    Ok(T::from_arg_matches(&matches)?)
}
```

**3b. `kermit/src/materialize.rs`, imports.** In the top `use { … }`, delete the line `h2o::{H2oGenerator, KeyPlan},` from the `kermit_generate::{…}` list, and add to the block

```rust
use {
    crate::kinds::{tools_from_env, BenchmarkKind, H2o},
    anyhow::Context,
    …
```

(keep the existing entries after them; `imports_granularity = "One"` and `cargo fmt` place them). `H2oOrder` and `H2oSpec` were imported for `run_h2o` and the `dispatch` arm (and the tests, through `use super::*`); once the H2O arm reads `GeneratorSpec::H2o(spec)` (Step 3d) and `run_h2o` is gone (Step 3e), neither is used outside tests, and the tests import both themselves (Step 1), so remove both `H2oOrder` and `H2oSpec` from the top-level `kermit_bench::{…}` import list (keep its other items).

**3c. `materialize`.** Replace its match and what follows (current text):

```rust
    match classify_cache(&meta_path, &expected_hash)? {
        | CacheState::Hit => return load_cached_yaml(&yml_path),
        | CacheState::Drift(actual) if !force => {
            return Err(BenchError::SpecDrift {
                name: def.name.clone(),
                expected_hash,
                actual_hash: actual.unwrap_or_else(|| MISSING_SPEC_HASH.to_string()),
                hint: REGENERATE_HINT.to_string(),
            });
        },
        | CacheState::Outdated(reason) if !force => {
            return Err(BenchError::OutdatedCache {
                name: def.name.clone(),
                reason: reason.to_string(),
                hint: REGENERATE_HINT.to_string(),
            });
        },
        | CacheState::Drift(_) | CacheState::Outdated(_) => fs::remove_dir_all(&cache_subdir)?,
        | CacheState::Miss => {},
    }

    fs::create_dir_all(&cache_subdir)?;
    dispatch(spec, &def.name, &cache_subdir, &expected_hash)
        .map_err(|e| generator_failed(&def.name, &e))?;
    load_cached_yaml(&yml_path)
}
```

with

```rust
    let remove_first = match classify_cache(&meta_path, &expected_hash)? {
        | CacheState::Hit => return load_cached_yaml(&yml_path),
        | CacheState::Drift(actual) if !force => {
            return Err(BenchError::SpecDrift {
                name: def.name.clone(),
                expected_hash,
                actual_hash: actual.unwrap_or_else(|| MISSING_SPEC_HASH.to_string()),
                hint: REGENERATE_HINT.to_string(),
            });
        },
        | CacheState::Outdated(reason) if !force => {
            return Err(BenchError::OutdatedCache {
                name: def.name.clone(),
                reason: reason.to_string(),
                hint: REGENERATE_HINT.to_string(),
            });
        },
        | CacheState::Drift(_) | CacheState::Outdated(_) => true,
        | CacheState::Miss => false,
    };

    // The drifted or outdated cache is removed by `clear`, which every kind
    // calls only after its `preflight` has passed, so a host that cannot run
    // the generator (no jar, no binary) keeps the cache it had.
    let clear = || -> std::io::Result<()> {
        if remove_first && cache_subdir.exists() {
            fs::remove_dir_all(&cache_subdir)?;
        }
        fs::create_dir_all(&cache_subdir)
    };
    dispatch(spec, &clear, &def.name, &cache_subdir, &expected_hash).map_err(|e| {
        generator_failed(
            &def.name,
            &e.context(format!("the {} generator", kind_name(spec))),
        )
    })?;
    load_cached_yaml(&yml_path)
}
```

**3d. `dispatch`, `regenerate` and `kind_name`.** Replace `dispatch` (its doc comment `/// Routes a `GeneratorSpec` to the appropriate …` through its closing brace) with the code below. Each arm other than H2O's keeps the pattern and the call it has in the tree after Story 2, now inside a block that first calls `clear()?`; do not change their arguments. The listing below shows those arms as they read before Story 2 (struct-variant patterns, today's arguments), so keep the tree's patterns and calls, and add only the `{ clear()?; … }` wrapper:

```rust
/// Routes a `GeneratorSpec` to its kind, passing `spec_hash` through so it
/// lands in the produced `meta.json`. `clear` removes a drifted or outdated
/// cache when `materialize` decided to regenerate one (if it exists), then
/// creates `out_dir`; a kind on the kind layer calls it after its
/// `preflight`, an arm not yet moved calls it first and then its old
/// `run_<kind>`.
fn dispatch(
    spec: &GeneratorSpec, clear: &dyn Fn() -> std::io::Result<()>, bench_name: &str,
    out_dir: &Path, spec_hash: &str,
) -> anyhow::Result<()> {
    match spec {
        | GeneratorSpec::Watdiv {
            scale,
            stress,
        } => {
            clear()?;
            run_watdiv(*scale, stress, bench_name, out_dir, spec_hash)
        },
        | GeneratorSpec::WatdivBasic {
            scale,
        } => {
            clear()?;
            run_watdiv_basic(*scale, bench_name, out_dir, spec_hash)
        },
        | GeneratorSpec::Lubm {
            scale,
            seed,
            threads,
            start_index,
            ontology,
            queries,
        } => {
            clear()?;
            run_lubm(
                *scale,
                *seed,
                *threads,
                *start_index,
                ontology,
                queries.as_deref(),
                bench_name,
                out_dir,
                spec_hash,
            )
        },
        | GeneratorSpec::Snap {
            graph,
            url,
            sha256,
            queries,
        } => {
            clear()?;
            run_snap(
                *graph,
                url.as_deref(),
                sha256.as_deref(),
                queries.as_deref(),
                bench_name,
                out_dir,
                spec_hash,
            )
        },
        | GeneratorSpec::H2o(spec) => {
            regenerate::<H2o>(spec, clear, bench_name, out_dir, spec_hash)
        },
        | GeneratorSpec::Job {
            template,
        } => {
            clear()?;
            run_job(*template, bench_name, out_dir, spec_hash)
        },
    }
}

/// Regenerates one kind's cache into `out_dir` for a workspace YAML's spec:
/// reads the kind's tools from the environment, runs its `preflight`, then
/// `clear` (which removes a drifted or outdated cache and creates `out_dir`),
/// then generates with the spec hash and the benchmark's name as the tag. A
/// preflight failure leaves whatever cache there was.
fn regenerate<K: BenchmarkKind>(
    spec: &K::Spec, clear: &dyn Fn() -> std::io::Result<()>, bench_name: &str, out_dir: &Path,
    spec_hash: &str,
) -> anyhow::Result<()> {
    let ready = K::preflight(spec, tools_from_env::<K::Tools>()?)?;
    clear().context("failed to prepare the cache directory")?;
    K::generate(spec, &ready, Target {
        out_dir,
        bench_name,
        tag: bench_name,
        spec_hash: Some(spec_hash),
    })?;
    Ok(())
}

/// The YAML `kind` of a spec: the `KIND` of the kind that generates it. Every
/// arm is named, so a new `GeneratorSpec` variant fails to compile here.
pub(crate) fn kind_name(spec: &GeneratorSpec) -> &'static str {
    match spec {
        | GeneratorSpec::Watdiv { .. } => "watdiv",
        | GeneratorSpec::WatdivBasic { .. } => "watdiv-basic",
        | GeneratorSpec::Lubm { .. } => "lubm",
        | GeneratorSpec::Snap { .. } => "snap",
        | GeneratorSpec::H2o(_) => H2o::KIND,
        | GeneratorSpec::Job { .. } => "job",
    }
}
```

(`kind_name`'s `Variant { .. }` patterns match the newtype variants Story 2 made. The arms of the kinds not yet moved return their literal name, which Stories 5–8 may replace by `<Kind>::KIND` as each lands, and Story 11's test pins every arm to the committed YAMLs' `kind`.)

**3e.** Delete `run_h2o` and its doc comment (from `/// Runs the H2O generator for a `kind: h2o` spec into `out_dir`, passing` through its closing brace); `regenerate::<H2o>` replaces it.

Run `direnv exec . cargo fmt --all` afterwards.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- materialize kinds`

Expected: `regenerate_runs_preflight_then_clear_then_generate`, `regenerate_does_not_clear_when_preflight_fails`, `force_over_a_drifted_cache_keeps_it_when_preflight_fails`, `kind_name_is_the_kinds_name`, `tools_from_env_gives_the_defaults`, the unchanged `h2o_cache_misses_hits_drifts_and_regenerates` (which now runs through `regenerate::<H2o>`) and the other `materialize` tests pass: `test result: ok.`

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test h2o_generate --test cli_gen_scale_range && cargo clippy -p kermit --all-targets -- -D warnings'`

Expected: all pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git commit -m "refactor(kermit): materialize regenerates through the kind, after its preflight" -- kermit/src/kinds/mod.rs kermit/src/materialize.rs
```

## Story 5: SNAP onto the kind layer

- **Developer:** intermediate-dev
- **Files:** `kermit/src/kinds/snap.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`, `kermit/tests/cli_snap_gen.rs`
- **Interfaces:** exposes the `Snap` marker; uses Story 4's trait and drivers
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_snap_gen --test snap_generate'`
- **Review:** light (moves an existing kind onto Story 4's reviewed drivers)

SNAP's two hand-written paths, `run_gen_snap` in `bench/gen.rs` and `run_snap` in `materialize.rs`, become one `BenchmarkKind` impl in `kermit/src/kinds/snap.rs`. `bench_name` is today's `snap_bench_name` (its test moves with it), `preflight` resolves the `SnapSource` from the spec (the same match both old paths made, now once, and with no file touched), and `generate` runs `kermit_generate::run` over `SnapGenerator` and returns the summary `relations=…, queries=…`. SNAP's `GenSubcommand` variant gains `tools: NoTools`, its `run` and `dispatch` arms call Story 4's drivers (`gen::<Snap>`, `regenerate::<Snap>`), and `run_gen_snap`, `run_snap` and `snap_bench_name` are deleted. The success line `snap benchmark written to <dir>` is replaced by the driver's `[gen snap] wrote <dir> (…)` (Decision 11), so `cli_snap_gen.rs`'s assertion on it changes. Stories 2, 3 and 4 have already changed the text around the edits below (the newtype variants, the flattened spec, the `clear` parameter); each step therefore names the item to replace and gives the full new code, and where it quotes today's text it says so.

### Task 5.1: The `Snap` kind

**Files:**
- Create: `kermit/src/kinds/snap.rs`
- Modify: `kermit/src/kinds/mod.rs` (register the module beside `h2o`)
- Modify: `kermit/src/bench/gen.rs` (SNAP's variant, its `run` arm, `snap_bench_name`, `run_gen_snap`, one test)
- Modify: `kermit/src/materialize.rs` (SNAP's `dispatch` arm, `run_snap`, its imports, one test, `kind_name`)
- Test: `kermit/src/kinds/snap.rs`, `kermit/tests/cli_snap_gen.rs`

- [ ] **Step 1: Write the failing tests**

In `kermit/tests/cli_snap_gen.rs`, in `bench_gen_snap_from_a_url_then_bench_run_verifies_every_cell`, replace this line (it is at line 251 today):

```rust
    assert!(text.contains("snap benchmark written to"), "{text}");
```

with:

```rust
    assert!(text.contains("[gen snap] wrote"), "{text}");
```

In `kermit/src/kinds/mod.rs`, add the module declaration beside `mod h2o;` (rustfmt keeps the declarations sorted, so it goes after it):

```rust
mod snap;
```

Create `kermit/src/kinds/snap.rs` holding only its tests for now (Step 3 adds the code above them):

```rust
//! `kind: snap` and `bench gen snap`: a SNAP community-graph benchmark.

#[cfg(test)]
mod tests {
    use {
        super::Snap,
        crate::kinds::{BenchmarkKind, NoTools},
        kermit_bench::{SnapGraph, SnapSpec},
        kermit_generate::snap::SnapSource,
    };

    /// A spec with only the fields a test sets; the query subset is never
    /// read by naming or by preflight.
    fn spec(graph: Option<SnapGraph>, url: Option<&str>, sha256: Option<&str>) -> SnapSpec {
        SnapSpec {
            graph,
            url: url.map(str::to_string),
            sha256: sha256.map(str::to_string),
            queries: None,
        }
    }

    /// A graph names the benchmark by its name, a URL by its file name up to
    /// the first `.`, and a URL with no file name is refused naming the URL.
    #[test]
    fn bench_name_follows_the_graph_or_the_url_stem() {
        assert_eq!(
            Snap::bench_name(&spec(Some(SnapGraph::ComAmazon), None, None), "dev").unwrap(),
            "snap-com-amazon-dev"
        );
        assert_eq!(
            Snap::bench_name(
                &spec(
                    None,
                    Some("https://h.invalid/d/com-orkut.ungraph.txt.gz"),
                    None
                ),
                "dev"
            )
            .unwrap(),
            "snap-com-orkut-dev"
        );
        for url in ["https://h.invalid/d/", "https://h.invalid/d/.gz"] {
            let err = Snap::bench_name(&spec(None, Some(url), None), "dev")
                .unwrap_err()
                .to_string();
            assert!(err.contains(url), "{err}");
        }
        let err = Snap::bench_name(&spec(None, None, None), "dev")
            .unwrap_err()
            .to_string();
        assert!(err.contains("--graph"), "{err}");
    }

    /// A named graph resolves to its pinned download and a URL to itself with
    /// its digest.
    #[test]
    fn preflight_resolves_the_source() {
        assert_eq!(
            Snap::preflight(
                &spec(Some(SnapGraph::ComDblp), None, None),
                NoTools::default()
            )
            .unwrap(),
            SnapSource::named(SnapGraph::ComDblp)
        );
        let digest = "0".repeat(64);
        assert_eq!(
            Snap::preflight(
                &spec(None, Some("https://h.invalid/g.gz"), Some(digest.as_str())),
                NoTools::default()
            )
            .unwrap(),
            SnapSource::Remote {
                url: "https://h.invalid/g.gz".to_string(),
                sha256: digest,
            }
        );
    }

    /// Validation makes a spec with neither a graph nor a `url` + `sha256`
    /// pair unreachable here; preflight still fails loudly.
    #[test]
    fn preflight_without_a_source_is_an_error() {
        for (url, sha256) in [(None, None), (Some("https://h/x.gz"), None)] {
            let err =
                Snap::preflight(&spec(None, url, sha256), NoTools::default()).unwrap_err();
            assert!(err.to_string().contains("needs a graph"), "{err:#}");
        }
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::snap`
Expected: compile error `unresolved import `super::Snap`` (no `Snap` in `kinds::snap` yet).

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_snap_gen bench_gen_snap_from_a_url_then_bench_run_verifies_every_cell`
Expected: FAIL at `assertion failed: text.contains("[gen snap] wrote")`, the output still carrying `snap benchmark written to`.

- [ ] **Step 3: Implement**

(a) `kermit/src/kinds/snap.rs`: insert this above the `#[cfg(test)]` module, below the `//!` line.

```rust
use {
    super::{BenchmarkKind, NoTools},
    kermit_bench::SnapSpec,
    kermit_generate::snap::{url_stem, SnapGenerator, SnapSource},
    kermit_rdf::generator::Target,
};

/// The SNAP kind: one symmetric `edge` relation from a SNAP community edge
/// list (`kermit_generate::snap::SnapGenerator`), and the four SNAP queries.
pub(crate) struct Snap;

impl BenchmarkKind for Snap {
    type Ready = SnapSource;
    type Spec = SnapSpec;
    type Tools = NoTools;

    const KIND: &'static str = "snap";

    /// `snap-<name>-<tag>`, where `<name>` is the graph's name or the URL's
    /// file name up to its first `.` (`.../com-orkut.ungraph.txt.gz` gives
    /// `com-orkut`).
    ///
    /// A URL with no such name (one ending in `/`, or in `/.gz`) is an error
    /// that names it. Whether the result is a portable filename is not
    /// checked here: `BenchmarkDefinition::validate` does that for the
    /// finished name.
    fn bench_name(spec: &SnapSpec, tag: &str) -> anyhow::Result<String> {
        let name = match (spec.graph, spec.url.as_deref()) {
            | (Some(graph), _) => graph.name(),
            | (None, Some(url)) => {
                let Some(stem) = url_stem(url) else {
                    anyhow::bail!("--url {url:?} has no file name to name the benchmark by");
                };
                stem
            },
            | (None, None) => anyhow::bail!("pass --graph, or --url together with --sha256"),
        };
        Ok(format!("snap-{name}-{tag}"))
    }

    /// A named graph fetches its pinned download; otherwise `url` and
    /// `sha256` name it. Validation guarantees one of the two, so the `bail!`
    /// is unreachable from a validated spec. Nothing is downloaded or
    /// written here: the generator downloads inside `generate`.
    fn preflight(spec: &SnapSpec, _tools: NoTools) -> anyhow::Result<SnapSource> {
        match (spec.graph, spec.url.as_deref(), spec.sha256.as_deref()) {
            | (Some(graph), ..) => Ok(SnapSource::named(graph)),
            | (None, Some(url), Some(sha256)) => Ok(SnapSource::Remote {
                url: url.to_string(),
                sha256: sha256.to_string(),
            }),
            | (None, ..) => anyhow::bail!("a snap spec needs a graph, or a url with a sha256"),
        }
    }

    fn generate(
        spec: &SnapSpec, source: &SnapSource, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let generator =
            SnapGenerator::new(target, spec.graph, source.clone(), spec.queries.as_deref());
        let meta = kermit_generate::run(&generator)?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}
```

(b) `kermit/src/kinds/mod.rs`: re-export the marker beside H2O's `pub(crate) use h2o::H2o;`:

```rust
pub(crate) use snap::Snap;
```

(c) `kermit/src/bench/gen.rs`:

Replace SNAP's variant of `GenSubcommand` (the one whose doc comment is `/// Generate a SNAP community-graph benchmark (#96)`, from that comment through its closing `},`; Story 3 left it as the doc comment, `#[command(flatten)] spec: kermit_bench::SnapSpec` and `#[command(flatten)] target: GenTarget`) with:

```rust
    /// Generate a SNAP community-graph benchmark (#96)
    Snap {
        #[command(flatten)]
        spec: kermit_bench::SnapSpec,

        #[command(flatten)]
        tools: crate::kinds::NoTools,

        #[command(flatten)]
        target: GenTarget,
    },
```

In `run`, replace SNAP's arm (today `| GenSubcommand::Snap { graph, url, sha256, queries, target } => run_gen_snap(graph, url, sha256, queries, target),`; after Story 3 it is `| GenSubcommand::Snap { spec, target } => run_gen_snap(spec, target),`) with:

```rust
        | GenSubcommand::Snap {
            spec,
            tools,
            target,
        } => gen::<crate::kinds::Snap>(spec, tools, target),
```

Delete `snap_bench_name` with its doc comment. Today it reads (Story 4 does not change it):

```rust
/// The name of a `bench gen snap` benchmark: `snap-<name>-<tag>`, where
/// `<name>` is the graph's name or the URL's file name up to its first `.`
/// (`.../com-orkut.ungraph.txt.gz` gives `com-orkut`).
///
/// A URL with no such name (one ending in `/`, or in `/.gz`) is an error that
/// names it. Whether the result is a portable filename is not checked here:
/// `BenchmarkDefinition::validate` does that for the finished name.
fn snap_bench_name(
    graph: Option<kermit_bench::SnapGraph>, url: Option<&str>, tag: &str,
) -> anyhow::Result<String> {
    let name = match (graph, url) {
        | (Some(g), _) => g.name(),
        | (None, Some(u)) => {
            let Some(stem) = kermit_generate::snap::url_stem(u) else {
                anyhow::bail!("--url {u:?} has no file name to name the benchmark by");
            };
            stem
        },
        | (None, None) => anyhow::bail!("pass --graph, or --url together with --sha256"),
    };
    Ok(format!("snap-{name}-{tag}"))
}
```

Delete `run_gen_snap` whole, from its doc comment (`/// Handler for \`bench gen snap\`: download (or take) a SNAP edge list and write`) through its closing brace, which ends with `eprintln!("snap benchmark written to {}", out.display());` and `Ok(())`. After Stories 3 and 4 it is `fn run_gen_snap(spec: kermit_bench::SnapSpec, target: GenTarget) -> anyhow::Result<()>`, and its body calls `target.refuse_workspace_name(&bench_name)?` (Story 4) before `prepare`; the whole function goes, that call with it.

In the `tests` module, delete `snap_bench_name_follows_the_graph_or_the_url_stem` with its doc comment (the test now lives in `kinds/snap.rs`). It begins:

```rust
    /// A graph names the benchmark by its name, a URL by its file name up to
    /// the first `.`, and a URL with no file name is refused naming the URL.
    #[test]
    fn snap_bench_name_follows_the_graph_or_the_url_stem() {
```

Leave `snap_flags_conflict_and_require_as_documented` as Story 3 left it. Remove any `use` in `gen.rs` that these deletions leave unused (clippy fails on one).

(d) `kermit/src/materialize.rs`:

Replace SNAP's arm in `dispatch` with the driver call. Today the arm is:

```rust
        | GeneratorSpec::Snap {
            graph,
            url,
            sha256,
            queries,
        } => run_snap(
            *graph,
            url.as_deref(),
            sha256.as_deref(),
            queries.as_deref(),
            bench_name,
            out_dir,
            spec_hash,
        ),
```

After Stories 2 and 4 it matches `GeneratorSpec::Snap(…)` and calls `clear()` before `run_snap(…)`. Replace the whole arm with:

```rust
        | GeneratorSpec::Snap(spec) => {
            regenerate::<crate::kinds::Snap>(spec, clear, bench_name, out_dir, spec_hash)
        },
```

In `kind_name`, replace SNAP's arm, which Story 4 wrote as the literal `| GeneratorSpec::Snap { .. } => "snap",`, with the kind's own constant (`BenchmarkKind` is already imported in this file, since Story 4's `H2o::KIND` arm needs it):

```rust
        | GeneratorSpec::Snap { .. } => crate::kinds::Snap::KIND,
```

Delete `run_snap` with its doc comment. Today it reads:

```rust
/// Runs the SNAP generator for a `kind: snap` spec into `out_dir`, passing
/// `spec_hash` through so it lands in the produced `meta.json`. A named
/// `graph` fetches its pinned download; otherwise `url` and `sha256` name it.
/// Validation guarantees one of the two, so the `bail!` below is unreachable
/// from a validated spec.
fn run_snap(
    graph: Option<SnapGraph>, url: Option<&str>, sha256: Option<&str>,
    queries: Option<&[SnapQuery]>, bench_name: &str, out_dir: &Path, spec_hash: &str,
) -> anyhow::Result<()> {
    let source = match (graph, url, sha256) {
        | (Some(graph), ..) => SnapSource::named(graph),
        | (None, Some(url), Some(sha256)) => SnapSource::Remote {
            url: url.to_string(),
            sha256: sha256.to_string(),
        },
        | (None, ..) => anyhow::bail!("a snap spec needs a graph, or a url with a sha256"),
    };
    let target = Target {
        out_dir,
        bench_name,
        tag: bench_name,
        spec_hash: Some(spec_hash),
    };
    kermit_generate::run(&SnapGenerator::new(target, graph, source, queries))?;
    Ok(())
}
```

In its `tests` module, delete `run_snap_without_a_source_is_an_error` with its doc comment (the test now lives in `kinds/snap.rs` as `preflight_without_a_source_is_an_error`). It begins:

```rust
    /// Validation makes a spec with neither a graph nor a `url` + `sha256`
    /// pair unreachable here; the arm still fails loudly, and before it writes.
    #[test]
    fn run_snap_without_a_source_is_an_error() {
```

Remove the imports the deletions leave unused. Today they are `SnapGraph` and `SnapQuery` in the `kermit_bench::{…}` import (lines 27-30) and `snap::{SnapGenerator, SnapSource},` in the `kermit_generate::{…}` import; Stories 2-4 may have changed these lists, so let the compiler's `unused import` warnings decide, and keep every import another kind still uses (`Target` stays: the LUBM and WatDiv functions use it until Stories 7 and 8).

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . cargo fmt --all`
Expected: no output.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::snap`
Expected: `test result: ok. 3 passed` (`bench_name_follows_the_graph_or_the_url_stem`, `preflight_resolves_the_source`, `preflight_without_a_source_is_an_error`).

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_snap_gen --test snap_generate'`
Expected: every test passes, including `bench_gen_snap_from_a_url_then_bench_run_verifies_every_cell` and the YAML-path tests of `cli_snap_gen`.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit --all-targets -- -D warnings`
Expected: no warnings (an `unused import` here names a leftover from the deletions).

- [ ] **Step 5: Commit**

```bash
git add -N kermit/src/kinds/snap.rs
git commit -m "refactor(kermit): SNAP onto the kind layer, one impl for bench gen and materialize" -- kermit/src/kinds/snap.rs kermit/src/kinds/mod.rs kermit/src/bench/gen.rs kermit/src/materialize.rs kermit/tests/cli_snap_gen.rs
```

## Story 6: JOB onto the kind layer

- **Developer:** intermediate-dev
- **Files:** `kermit/src/kinds/job.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`
- **Interfaces:** exposes the `Job` marker; uses Story 4's trait and drivers
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_job_gen --test job_generate'`
- **Review:** light (moves an existing kind onto Story 4's reviewed drivers; `cli_job_gen.rs` pins the order)

JOB's two hand-written paths, `run_gen_job` in `bench/gen.rs` and `run_job` in `materialize.rs`, become one `BenchmarkKind` impl in `kermit/src/kinds/job.rs`. `bench_name` is `job-{template}-{tag}`; `preflight` is `Duckdb::locate()`, which reads `KERMIT_DUCKDB_BIN` and then `PATH` (no flag is added, so `Tools` is `NoTools`); `generate` runs `raw::ensure` on `raw::default_raw_dir()` and then `kermit_generate::run` over `JobGenerator`, returning the summary `relations=…, queries=…`. `raw::ensure` writes files (it builds or checks the shared IMDb cache), so it stays in `generate`, after the driver has made the output directory, as `bench gen job` runs it today; a cache hit through `materialize` still needs neither DuckDB nor the raw cache, since `regenerate::<Job>` runs only on a miss. The template range is now clap's (Story 3), so `run_gen_job`'s `TEMPLATES` check goes with it; `BenchmarkDefinition::validate`, which the driver runs before `preflight`, still bounds a YAML spec's template. JOB's `GenSubcommand` variant gains `tools: NoTools`; its `run` and `dispatch` arms call Story 4's drivers; `run_gen_job` and `run_job` are deleted. The order `cli_job_gen.rs` pins holds because the driver's order does: a bad template (clap) or a bad tag (`validate`) fails before DuckDB is looked for, and a missing DuckDB (`preflight`) fails before the output directory is made. Story 5 has already moved SNAP the same way; the shared files (`kinds/mod.rs`, `gen.rs`, `materialize.rs`) are edited by naming the item to replace.

### Task 6.1: The `Job` kind

**Files:**
- Create: `kermit/src/kinds/job.rs`
- Modify: `kermit/src/kinds/mod.rs` (register the module beside `h2o` and `snap`)
- Modify: `kermit/src/bench/gen.rs` (JOB's variant, its `run` arm, `run_gen_job`)
- Modify: `kermit/src/materialize.rs` (JOB's `dispatch` arm, `run_job`, its imports, `kind_name`)
- Test: `kermit/src/kinds/job.rs`

- [ ] **Step 1: Write the failing test**

In `kermit/src/kinds/mod.rs`, add the module declaration beside `mod h2o;` and `mod snap;` (rustfmt keeps the declarations sorted, so it goes between them):

```rust
mod job;
```

Create `kermit/src/kinds/job.rs` holding only its test for now (Step 3 adds the code above it). `preflight` is not unit-tested: `Duckdb::locate` reads the process environment, which a unit test must not set, and `cli_job_gen.rs` pins that a missing DuckDB is refused naming `KERMIT_DUCKDB_BIN`, with nothing written.

```rust
//! `kind: job` and `bench gen job`: one Join Order Benchmark template.

#[cfg(test)]
mod tests {
    use {
        super::Job,
        crate::kinds::BenchmarkKind,
        kermit_bench::JobSpec,
    };

    /// The template and the tag make the name; nothing else does.
    #[test]
    fn bench_name_is_template_and_tag() {
        assert_eq!(
            Job::bench_name(&JobSpec { template: 6 }, "dev").unwrap(),
            "job-6-dev"
        );
        assert_eq!(
            Job::bench_name(&JobSpec { template: 33 }, "a-b").unwrap(),
            "job-33-a-b"
        );
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::job`
Expected: compile error `unresolved import `super::Job`` (no `Job` in `kinds::job` yet).

- [ ] **Step 3: Implement**

(a) `kermit/src/kinds/job.rs`: insert this above the `#[cfg(test)]` module, below the `//!` line.

```rust
use {
    super::{BenchmarkKind, NoTools},
    kermit_bench::JobSpec,
    kermit_generate::job::{duckdb::Duckdb, raw, JobGenerator},
    kermit_rdf::generator::Target,
};

/// The JOB kind: every variant of one Join Order Benchmark template over
/// IMDb (`kermit_generate::job::JobGenerator`).
pub(crate) struct Job;

impl BenchmarkKind for Job {
    type Ready = Duckdb;
    type Spec = JobSpec;
    type Tools = NoTools;

    const KIND: &'static str = "job";

    /// `job-<template>-<tag>`.
    fn bench_name(spec: &JobSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("job-{}-{tag}", spec.template))
    }

    /// Locates DuckDB: `KERMIT_DUCKDB_BIN`, else `duckdb` on `PATH`. A host
    /// without one fails here, naming the variable, before the driver makes
    /// the output directory or clears a cache. The raw IMDb cache is built in
    /// `generate`, because building it writes files.
    fn preflight(_spec: &JobSpec, _tools: NoTools) -> anyhow::Result<Duckdb> { Duckdb::locate() }

    /// Builds or checks the shared raw cache (on first use `raw::ensure`
    /// downloads the ~1.26 GB IMDb dump and the pinned queries), then
    /// generates the template.
    fn generate(spec: &JobSpec, duckdb: &Duckdb, target: Target<'_>) -> anyhow::Result<String> {
        let cache = raw::ensure(duckdb, &raw::default_raw_dir()?)?;
        let generator = JobGenerator {
            template: spec.template,
            raw: &cache,
            duckdb,
            target,
        };
        let meta = kermit_generate::run(&generator)?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}
```

(b) `kermit/src/kinds/mod.rs`: re-export the marker beside the `H2o` and `Snap` re-exports:

```rust
pub(crate) use job::Job;
```

(c) `kermit/src/bench/gen.rs`:

Replace JOB's variant of `GenSubcommand` (the one whose doc comment is `/// Generate one Join Order Benchmark template on the fly (needs DuckDB)`, from that comment through its closing `},`; Story 3 left it as the doc comment, `#[command(flatten)] spec: kermit_bench::JobSpec` and `#[command(flatten)] target: GenTarget`) with:

```rust
    /// Generate one Join Order Benchmark template on the fly (needs DuckDB)
    Job {
        #[command(flatten)]
        spec: kermit_bench::JobSpec,

        #[command(flatten)]
        tools: crate::kinds::NoTools,

        #[command(flatten)]
        target: GenTarget,
    },
```

In `run`, replace JOB's arm (after Story 3 it is `| GenSubcommand::Job { spec, target } => run_gen_job(spec, target),`) with:

```rust
        | GenSubcommand::Job {
            spec,
            tools,
            target,
        } => gen::<crate::kinds::Job>(spec, tools, target),
```

Delete `run_gen_job` whole, with its doc comment, from `/// Handler for \`bench gen job\`: generate one JOB template into` through its closing brace, which ends with the `eprintln!("[gen job] wrote {} (relations={}, queries={})", …)` and `Ok(())`. Today it reads, as Stories 3 and 4 left it (Story 3 made it take the spec struct and kept its now-unreachable `TEMPLATES` check, since clap bounds the template first; Story 4 added the `refuse_workspace_name` call before `prepare`; `…` marks lines elided here):

```rust
fn run_gen_job(spec: kermit_bench::JobSpec, target: GenTarget) -> anyhow::Result<()> {
    use kermit_generate::job::{duckdb::Duckdb, raw, JobGenerator, TEMPLATES};

    let template = spec.template;
    anyhow::ensure!(
        TEMPLATES.contains(&template),
        "--template {template} is not a JOB template: the benchmark has templates {}..={}",
        TEMPLATES.start(),
        TEMPLATES.end()
    );
    let bench_name = format!("job-{template}-{}", target.tag);
    // The name is checked here, as `run_gen_snap` does, because `run` would
    // check it only after the raw cache and every filter had been built.
    BenchmarkDefinition {
        …
    }
    .validate()?;
    let duckdb = Duckdb::locate()?;
    target.refuse_workspace_name(&bench_name)?;
    let out_dir = target.prepare("job", &bench_name)?;
    let cache = raw::ensure(&duckdb, &raw::default_raw_dir()?)?;
    let generator = JobGenerator {
        …
    };
    let meta = kermit_generate::run(&generator)?;
    eprintln!(
        "[gen job] wrote {} (relations={}, queries={})",
        …
    );
    Ok(())
}
```

Remove any `use` in `gen.rs` that this deletion leaves unused (clippy fails on one); `BenchmarkDefinition` stays, because Story 4's `gen::<K>` driver uses it.

(d) `kermit/src/materialize.rs`:

Replace JOB's arm in `dispatch` with the driver call. Today the arm is:

```rust
        | GeneratorSpec::Job {
            template,
        } => run_job(*template, bench_name, out_dir, spec_hash),
```

After Stories 2 and 4 it matches `GeneratorSpec::Job(…)` and calls `clear()` before `run_job(…)`. Replace the whole arm with:

```rust
        | GeneratorSpec::Job(spec) => {
            regenerate::<crate::kinds::Job>(spec, clear, bench_name, out_dir, spec_hash)
        },
```

In `kind_name`, replace JOB's arm, which Story 4 wrote with the literal:

```rust
        | GeneratorSpec::Job { .. } => "job",
```

with the kind's own constant (the `BenchmarkKind` trait is already in scope in `materialize.rs`, from Story 4's `use crate::kinds::{tools_from_env, BenchmarkKind, H2o}`, so the path names the marker):

```rust
        | GeneratorSpec::Job { .. } => crate::kinds::Job::KIND,
```

Delete `run_job` with its doc comment. Today it reads:

```rust
/// Generates one JOB template (`kind: job`) into `out_dir` through the shared
/// layer. DuckDB and the IMDb raw cache are found here, on a cache miss, so a
/// cache hit needs neither. On first use `raw::ensure` downloads the ~1.26 GB
/// IMDb dump (and the pinned queries) and builds the cache.
fn run_job(template: u8, bench_name: &str, out_dir: &Path, spec_hash: &str) -> anyhow::Result<()> {
    let duckdb = Duckdb::locate()?;
    let cache = raw::ensure(&duckdb, &raw::default_raw_dir()?)?;
    let generator = JobGenerator {
        template,
        raw: &cache,
        duckdb: &duckdb,
        target: Target {
            out_dir,
            bench_name,
            tag: bench_name,
            spec_hash: Some(spec_hash),
        },
    };
    kermit_generate::run(&generator)?;
    Ok(())
}
```

Remove the import `job::{duckdb::Duckdb, raw, JobGenerator},` from the `kermit_generate::{…}` import. Stories 4 and 5 removed its `h2o` and `snap` entries, so JOB's was the last: delete the whole `kermit_generate::{…},` entry of the `use` block rather than leave it empty. Keep every other import, `Target` included (the LUBM and WatDiv functions use it until Stories 7 and 8).

Once the JOB arm is `GeneratorSpec::Job(spec)`, `JobSpec` is named in `materialize.rs` only by its `mod tests`, which reaches it through `super::*` (the tests `a_job_cache_is_a_hit_for_its_template_and_drift_for_another` and `the_spec_and_the_generator_agree_on_the_template_range` build one). So make two named-item edits, quoting no `use` line: remove `JobSpec` from the top-level `use kermit_bench::{…}` import (clippy fails on it unused outside tests), and add `kermit_bench::JobSpec` to `mod tests`'s own `use` declarations, as a separate `use kermit_bench::JobSpec;` line if its imports are not one block. The tests themselves stay as Story 2 left them: they exercise `materialize` and the spec, not `run_job`.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . cargo fmt --all`
Expected: no output.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::job`
Expected: `test result: ok. 1 passed` (`bench_name_is_template_and_tag`).

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_job_gen --test job_generate'`
Expected: every test passes; `template_outside_1_to_33_is_rejected_before_anything_is_written`, `a_missing_duckdb_is_reported_before_anything_is_written` and `a_bad_tag_is_rejected_before_anything_is_written` pin the order, and the DuckDB-gated tests either run or print their skip line.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit --all-targets -- -D warnings`
Expected: no warnings.

- [ ] **Step 5: Commit**

```bash
git add -N kermit/src/kinds/job.rs
git commit -m "refactor(kermit): JOB onto the kind layer, one impl for bench gen and materialize" -- kermit/src/kinds/job.rs kermit/src/kinds/mod.rs kermit/src/bench/gen.rs kermit/src/materialize.rs
```

## Story 7: LUBM onto the kind layer, with `--queries`

- **Developer:** intermediate-dev
- **Files:** `kermit/src/kinds/lubm.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`
- **Interfaces:** exposes the `Lubm` marker, `LubmTools`; uses Story 4's trait and drivers and Story 3's `parse_gen`
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test lubm_mini_oracle --test lubm_cardinalities'`
- **Review:** deep (a new flag, and the tool fallback order on both paths)

This story moves LUBM onto Story 4's kind layer. `kinds/lubm.rs` holds what `run_gen_lubm` (in `bench/gen.rs`) and `run_lubm` (in `materialize.rs`) each did, once: `preflight` resolves the jar (the `--lubm-jar` flag, else `KERMIT_LUBM_JAR`, both through `LubmTools`, else `vendored_lubm_jar()`) and selects the queries (`lubm_query_specs(lubm_reference_applies(..))`, filtered by `LubmSpec::queries`), and `generate` runs `run_lubm_pipeline`. `bench gen lubm` gains `--queries` (Decision 6, it comes with `LubmSpec`) and takes `--tag` and `--output-dir` from `GenTarget`, same spellings. Task 7.1 moves `bench gen`, Task 7.2 moves `materialize`, so the tree is green after each with no stub: until Task 7.2 the YAML path still calls `run_lubm`. No landmine marker appears in this code. Two behaviours change on purpose: `bench gen lubm` now validates its spec and its name before it runs (Decision 8), and a missing jar is the one message `LUBM-UBA jar not found at {jar:?}; ... override with --lubm-jar / KERMIT_LUBM_JAR` on both paths. Story 3's `required_flags_parse_as_required_yaml_keys` gets its `lubm` case here, and Story 3's `parse_gen` its `Lubm` arm, so a command line with only `--scale` and `--tag` is pinned to the spec a YAML block with only `kind: lubm` and `scale: 1` gives.

### Task 7.1: `bench gen lubm` through `gen::<Lubm>`

**Files:**
- Create: `kermit/src/kinds/lubm.rs`
- Modify: `kermit/src/kinds/mod.rs` (the `mod` and `pub(crate) use` lines)
- Modify: `kermit/src/bench/gen.rs` (the `Lubm` variant of `GenSubcommand`, its arm in `run`, the `run_gen_lubm` handler, the `crate::materialize` import, the tests module)
- Test: `kermit/src/kinds/lubm.rs`, `kermit/src/bench/gen.rs`

- [ ] **Step 1: Write the failing tests**

Create `kermit/src/kinds/lubm.rs` holding only its test module for now (Step 3 adds the code above it):

```rust
#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_bench::{LubmSpec, DEFAULT_LUBM_ONTOLOGY},
    };

    fn spec(scale: u32, queries: Option<&[&str]>) -> LubmSpec {
        LubmSpec {
            scale,
            seed: 0,
            threads: 1,
            start_index: 0,
            ontology: DEFAULT_LUBM_ONTOLOGY.to_string(),
            queries: queries.map(|names| names.iter().map(|n| (*n).to_string()).collect()),
        }
    }

    /// A path that exists on every host, standing in for the jar: `preflight`
    /// checks that the jar exists and never opens it.
    fn existing_file() -> PathBuf { std::env::current_exe().expect("the test binary has a path") }

    fn tools(jar: PathBuf) -> LubmTools {
        LubmTools {
            lubm_jar: Some(jar),
        }
    }

    fn names(ready: &LubmReady) -> Vec<&str> {
        ready.queries.iter().map(|q| q.name.as_str()).collect()
    }

    #[test]
    fn bench_name_is_scale_and_tag() {
        assert_eq!(Lubm::bench_name(&spec(2, None), "dev").unwrap(), "lubm-2-dev");
        assert_eq!(Lubm::bench_name(&spec(10, None), "a-b").unwrap(), "lubm-10-a-b");
    }

    /// The flag's jar is the one `preflight` resolves, and with no `queries` all
    /// fourteen LUBM queries are selected, in order.
    #[test]
    fn preflight_resolves_the_flag_jar_and_selects_every_query() {
        let jar = existing_file();
        let ready = Lubm::preflight(&spec(1, None), tools(jar.clone()))
            .unwrap();
        assert_eq!(ready.jar, jar);
        let selected = names(&ready);
        assert_eq!(selected.len(), 14);
        assert_eq!(selected[0], "q1");
        assert_eq!(selected[13], "q14");
    }

    /// A missing jar is refused before anything is created, and the message
    /// names the path, the flag and the environment variable.
    #[test]
    fn preflight_names_the_flag_and_variable_when_the_jar_is_missing() {
        let missing = PathBuf::from("/nonexistent/lubm-uba.jar");
        let message = Lubm::preflight(&spec(1, None), tools(missing))
            .unwrap_err()
            .to_string();
        assert!(message.contains("/nonexistent/lubm-uba.jar"), "{message}");
        assert!(message.contains("--lubm-jar / KERMIT_LUBM_JAR"), "{message}");
    }

    /// `queries` selects by name and keeps the order it was given.
    #[test]
    fn preflight_keeps_the_order_of_a_query_subset() {
        let ready = Lubm::preflight(&spec(1, Some(&["q3", "q1"])), tools(existing_file()))
            .unwrap();
        assert_eq!(names(&ready), ["q3", "q1"]);
    }

    #[test]
    fn preflight_refuses_an_unknown_query() {
        let message = Lubm::preflight(&spec(1, Some(&["q1", "q99"])), tools(existing_file()))
            .unwrap_err()
            .to_string();
        assert_eq!(message, "unknown LUBM query: q99");
    }

    /// The paper's reference cardinalities attach only to LUBM(1, 0): another
    /// scale, seed or start index gets none, because they do not generalise.
    #[test]
    fn reference_cardinalities_attach_only_at_lubm_1_0() {
        let expected = |spec: LubmSpec| -> Vec<Option<u64>> {
            Lubm::preflight(&spec, tools(existing_file()))
                .unwrap()
                .queries
                .iter()
                .map(|q| q.expected_cardinality)
                .collect()
        };
        let reference = expected(spec(1, None));
        assert_eq!(reference[0], Some(4), "q1 of LUBM(1, 0) has 4 answers");
        for other in [
            spec(2, None),
            LubmSpec {
                seed: 1,
                ..spec(1, None)
            },
            LubmSpec {
                start_index: 1,
                ..spec(1, None)
            },
        ] {
            assert!(expected(other).iter().all(Option::is_none));
        }
    }
}
```

In `kermit/src/kinds/mod.rs`, beside the existing `mod <kind>;` lines and after the last `pub(crate) use <kind>::<Marker>;` line, add:

```rust
mod lubm;
pub(crate) use lubm::{Lubm, LubmTools};
```

In `kermit/src/bench/gen.rs`, in the tests module (its `use` block already names `super::*`, `crate::{BenchSubcommand, Cli, Commands}` and `clap::Parser`), add after the last test:

```rust
    fn parse_lubm(extra: &[&str]) -> Result<Cli, clap::Error> {
        let mut argv = vec!["kermit", "bench", "gen", "lubm"];
        argv.extend_from_slice(extra);
        Cli::try_parse_from(argv)
    }

    fn gen_subcommand(cli: Cli) -> GenSubcommand {
        let Commands::Bench {
            subcommand:
                BenchSubcommand::Gen {
                    subcommand,
                },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen` command");
        };
        subcommand
    }

    fn lubm_parts(cli: Cli) -> (kermit_bench::LubmSpec, crate::kinds::LubmTools, GenTarget) {
        let GenSubcommand::Lubm {
            spec,
            tools,
            target,
        } = gen_subcommand(cli)
        else {
            panic!("not a `bench gen lubm` command");
        };
        (spec, tools, target)
    }

    /// `--scale` and `--tag` are required and `--scale` is floored at 1;
    /// `--seed`, `--threads`, `--start-index`, `--ontology` and `--queries`
    /// default to the YAML's defaults; `--queries` splits on commas; the tool
    /// flag and the output directory land in `tools` and `target`.
    #[test]
    fn lubm_flags_default_and_require_as_documented() {
        let (spec, _, target) = lubm_parts(parse_lubm(&["--scale", "1", "--tag", "t"]).unwrap());
        assert_eq!(
            spec,
            kermit_bench::LubmSpec {
                scale: 1,
                seed: 0,
                threads: 1,
                start_index: 0,
                ontology: kermit_bench::DEFAULT_LUBM_ONTOLOGY.to_string(),
                queries: None,
            }
        );
        assert_eq!(target.tag, "t");
        assert!(target.output_dir.is_none());

        let (spec, tools, target) = lubm_parts(
            parse_lubm(&[
                "--scale",
                "3",
                "--tag",
                "t",
                "--seed",
                "7",
                "--threads",
                "4",
                "--start-index",
                "2",
                "--ontology",
                "http://example.com/onto",
                "--queries",
                "q1,q14",
                "--lubm-jar",
                "/x/lubm-uba.jar",
                "--output-dir",
                "/y",
            ])
            .unwrap(),
        );
        assert_eq!(
            (spec.scale, spec.seed, spec.threads, spec.start_index),
            (3, 7, 4, 2)
        );
        assert_eq!(spec.ontology, "http://example.com/onto");
        assert_eq!(spec.queries, Some(vec!["q1".to_string(), "q14".to_string()]));
        assert_eq!(tools.lubm_jar, Some(PathBuf::from("/x/lubm-uba.jar")));
        assert_eq!(target.output_dir, Some(PathBuf::from("/y")));

        let rejected: &[&[&str]] = &[
            // no scale, no tag, a zero scale
            &["--tag", "t"],
            &["--scale", "1"],
            &["--scale", "0", "--tag", "t"],
        ];
        for args in rejected {
            assert!(parse_lubm(args).is_err(), "{args:?} should be rejected");
        }
    }

    /// A missing jar fails in `preflight`, before `GenTarget::prepare` creates
    /// the benchmark directory.
    #[test]
    fn a_missing_lubm_jar_fails_before_any_directory_is_made() {
        let out = tempfile::tempdir().unwrap();
        let cli = parse_lubm(&[
            "--scale",
            "1",
            "--tag",
            "zz-no-jar",
            "--lubm-jar",
            "/nonexistent/lubm-uba.jar",
            "--output-dir",
            out.path().to_str().unwrap(),
        ])
        .unwrap();
        let message = run(gen_subcommand(cli)).unwrap_err().to_string();
        assert!(message.contains("--lubm-jar / KERMIT_LUBM_JAR"), "{message}");
        assert_eq!(
            std::fs::read_dir(out.path()).unwrap().count(),
            0,
            "no directory may exist before the jar is found"
        );
    }
```

Story 3's `parse_gen` (the same tests module) ends in the arm `| GenSubcommand::Watdiv { .. } | GenSubcommand::Lubm { .. } => {` with the panic `` `bench gen {args:?}` does not carry a spec yet ``. Replace that arm, which reads:

```rust
            | GenSubcommand::Watdiv { .. } | GenSubcommand::Lubm { .. } => {
                panic!("`bench gen {args:?}` does not carry a spec yet")
            },
```

with an arm for `Lubm` beside the others, leaving `Watdiv` panicking for Story 8:

```rust
            | GenSubcommand::Lubm {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Watdiv { .. } => {
                panic!("`bench gen {args:?}` does not carry a spec yet")
            },
```

And in Story 3's `required_flags_parse_as_required_yaml_keys`, add a `lubm` case to `cases`, after the `job` case (the entry ending `"kind: job\ntemplate: 6\n".to_string(),` and its closing `),`), before the `];` that closes the vector:

```rust
            (
                vec!["lubm", "--scale", "1", "--tag", "t"],
                "kind: lubm\nscale: 1\n".to_string(),
            ),
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- lubm required_flags_parse_as_required_yaml_keys`

Expected: it fails to compile, with `error[E0432]: unresolved import` / `cannot find type `Lubm` in this scope` / `cannot find type `LubmTools`` in `kinds/lubm.rs`, and in `gen.rs` ``error[E0026]: variant `GenSubcommand::Lubm` does not have a field named `spec` ``.

- [ ] **Step 3: Implement**

In `kermit/src/kinds/lubm.rs`, insert at the top of the file, above the `#[cfg(test)]` line:

```rust
//! LUBM on the kind layer: `bench gen lubm` and a `kind: lubm` YAML spec run
//! the same `preflight` and `generate`.

use {
    super::BenchmarkKind,
    crate::materialize::vendored_lubm_jar,
    kermit_bench::LubmSpec,
    kermit_rdf::{
        generator::Target,
        lubm::{
            driver::LubmDriverInputs,
            pipeline::{run_lubm_pipeline, LubmPipelineInputs, LubmQuerySpec},
            queries::{lubm_query_specs, lubm_reference_applies},
        },
    },
    std::path::PathBuf,
};

/// The LUBM kind: the LUBM-UBA jar, Univ-Bench entailment, the 14 queries.
pub(crate) struct Lubm;

/// The external tool LUBM needs, as a flag with an environment fallback.
#[derive(clap::Args, Debug, Clone, Default)]
pub(crate) struct LubmTools {
    /// Override the LUBM-UBA jar path (default: vendored)
    #[arg(long, value_name = "PATH", env = "KERMIT_LUBM_JAR")]
    pub(crate) lubm_jar: Option<PathBuf>,
}

/// What `preflight` found: the jar and the queries to translate.
#[derive(Debug)]
pub(crate) struct LubmReady {
    pub(crate) jar: PathBuf,
    pub(crate) queries: Vec<LubmQuerySpec>,
}

/// The queries `names` selects, in the order given; all of `all` when there
/// are no names.
fn select_queries(
    all: Vec<LubmQuerySpec>, names: Option<&[String]>,
) -> anyhow::Result<Vec<LubmQuerySpec>> {
    let Some(names) = names else {
        return Ok(all);
    };
    let mut selected = Vec::with_capacity(names.len());
    for name in names {
        let query = all
            .iter()
            .find(|q| q.name == *name)
            .ok_or_else(|| anyhow::anyhow!("unknown LUBM query: {name}"))?;
        selected.push(query.clone());
    }
    Ok(selected)
}

impl BenchmarkKind for Lubm {
    type Ready = LubmReady;
    type Spec = LubmSpec;
    type Tools = LubmTools;

    const KIND: &'static str = "lubm";

    fn bench_name(spec: &LubmSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("lubm-{}-{tag}", spec.scale))
    }

    fn preflight(spec: &LubmSpec, tools: LubmTools) -> anyhow::Result<LubmReady> {
        let jar = tools.lubm_jar.unwrap_or_else(vendored_lubm_jar);
        if !jar.exists() {
            anyhow::bail!(
                "LUBM-UBA jar not found at {jar:?}; build with `mvn package` in lubm-uba-rs and \
                 copy to kermit-rdf/vendor/lubm-uba/, or override with --lubm-jar / \
                 KERMIT_LUBM_JAR"
            );
        }
        // Reference cardinalities are only attached for LUBM(1, 0).
        let all = lubm_query_specs(lubm_reference_applies(
            spec.scale,
            spec.seed,
            spec.start_index,
        ));
        let queries = select_queries(all, spec.queries.as_deref())?;
        Ok(LubmReady {
            jar,
            queries,
        })
    }

    fn generate(
        spec: &LubmSpec, ready: &LubmReady, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let inputs = LubmPipelineInputs {
            driver: LubmDriverInputs {
                jar_path: &ready.jar,
                scale: spec.scale,
                seed: spec.seed,
                start_index: spec.start_index,
                threads: spec.threads,
                ontology_iri: &spec.ontology,
            },
            out_dir: target.out_dir,
            bench_name: target.bench_name,
            tag: target.tag,
            queries: &ready.queries,
            spec_hash: target.spec_hash,
        };
        let meta = run_lubm_pipeline(&inputs)
            .map_err(|e| anyhow::anyhow!("lubm pipeline failed: {e}"))?;
        Ok(format!(
            "pre={}, post={}, derived={}, relations={}, queries={}",
            meta.triple_count_pre_entailment,
            meta.triple_count_post_entailment,
            meta.derived_triple_count,
            meta.relation_count,
            meta.query_count
        ))
    }
}
```

In `kermit/src/bench/gen.rs`, replace the `Lubm` variant of `GenSubcommand`, which today reads (every line, from the doc comment to its closing `},`):

```rust
    /// Generate a fresh LUBM benchmark on the fly
    Lubm {
        /// Number of universities to generate (`-u`); must be >= 1
        #[arg(
            long,
            value_name = "N",
            required = true,
            value_parser = clap::value_parser!(u32).range(1..)
        )]
        scale: u32,

        /// Tag appended to the benchmark name; pick a value that won't
        /// collide with committed snapshot names
        #[arg(long, value_name = "STRING", required = true)]
        tag: String,

        /// RNG seed (`-s`). Default 0 matches LUBM-UBA's documented default
        #[arg(long, value_name = "N", default_value = "0")]
        seed: u32,

        /// Starting university index (`-i`)
        #[arg(long, value_name = "N", default_value = "0")]
        start_index: u32,

        /// Worker thread count (`-t`). Default 1 for reproducibility.
        #[arg(long, value_name = "N", default_value = "1")]
        threads: u32,

        /// Override the LUBM-UBA jar path (default: vendored)
        #[arg(long, value_name = "PATH", env = "KERMIT_LUBM_JAR")]
        lubm_jar: Option<PathBuf>,

        /// Ontology IRI used as the base URL for generated entity IRIs.
        /// Defaults to the canonical Univ-Bench TBox URL — override only if
        /// you've mirrored the ontology elsewhere.
        #[arg(
            long,
            value_name = "URL",
            default_value = "http://www.lehigh.edu/~zhp2/2004/0401/univ-bench.owl"
        )]
        ontology: String,

        /// Override the cache dir parent (default: ~/.cache/kermit/benchmarks).
        /// NOTE: benchmarks generated outside the default cache are NOT
        /// auto-discovered by `bench list/fetch/run`; mainly useful for tests.
        #[arg(long, value_name = "PATH")]
        output_dir: Option<PathBuf>,
    },
```

with:

```rust
    /// Generate a fresh LUBM benchmark on the fly
    Lubm {
        #[command(flatten)]
        spec: kermit_bench::LubmSpec,
        #[command(flatten)]
        tools: crate::kinds::LubmTools,
        #[command(flatten)]
        target: GenTarget,
    },
```

In the same file, replace the `Lubm` arm of `run`, which reads:

```rust
        | GenSubcommand::Lubm {
            scale,
            tag,
            seed,
            start_index,
            threads,
            lubm_jar,
            ontology,
            output_dir,
        } => run_gen_lubm(
            scale,
            tag,
            seed,
            start_index,
            threads,
            lubm_jar,
            ontology,
            output_dir,
        ),
```

with:

```rust
        | GenSubcommand::Lubm {
            spec,
            tools,
            target,
        } => gen::<crate::kinds::Lubm>(spec, tools, target),
```

Delete the function `run_gen_lubm` together with its doc comment and attribute: it starts at the lines

```rust
/// Handler for `bench gen lubm`: materialise a fresh LUBM benchmark on the
/// fly via the `kermit-rdf` LUBM pipeline.
#[allow(clippy::too_many_arguments)]
fn run_gen_lubm(
```

and ends at its closing `}`, the line after

```rust
        meta.relation_count,
        meta.query_count
    );
    Ok(())
```

(Delete the blank line that follows the function too, so one blank line separates its neighbours.) Then remove `vendored_lubm_jar` from the `crate::materialize::{..}` item of the file's `use` block (at the top it reads `crate::materialize::{vendored_lubm_jar, vendored_watdiv_root, workspace_root},` before this story; keep the other items, as they stand after Stories 4–6, and drop only this one).

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo fmt --all && cargo test -p kermit --bin kermit -- lubm required_flags_parse_as_required_yaml_keys'`

Expected: the tests of `kinds::lubm::tests` (6: `bench_name_is_scale_and_tag`, `preflight_resolves_the_flag_jar_and_selects_every_query`, `preflight_names_the_flag_and_variable_when_the_jar_is_missing`, `preflight_keeps_the_order_of_a_query_subset`, `preflight_refuses_an_unknown_query`, `reference_cardinalities_attach_only_at_lubm_1_0`) and `bench::gen::tests` (`lubm_flags_default_and_require_as_documented`, `required_flags_parse_as_required_yaml_keys` (with its `lubm` case), `a_missing_lubm_jar_fails_before_any_directory_is_made`) pass: `test result: ok. 9 passed` (plus whatever else the filter `lubm` matches in the binary, which also passes).

- [ ] **Step 5: Commit**

```bash
git add -N kermit/src/kinds/lubm.rs
git commit -m "feat(kermit): bench gen lubm on the kind layer, with --queries" -- kermit/src/kinds/lubm.rs kermit/src/kinds/mod.rs kermit/src/bench/gen.rs
```

### Task 7.2: `materialize` regenerates LUBM through `regenerate::<Lubm>`

**Files:**
- Modify: `kermit/src/materialize.rs` (the `Lubm` arm of `dispatch`, `kind_name`'s `Lubm` arm, the function `run_lubm`, the `crate::kinds` import, the tests module)
- Test: `kermit/src/materialize.rs`

- [ ] **Step 1: Write the failing test**

In the tests module of `kermit/src/materialize.rs`, directly after the helper `fn lubm_spec() -> GeneratorSpec { .. }` (Story 2 rewrote its body to `GeneratorSpec::Lubm(LubmSpec { .. })`, with `LubmSpec` imported; leave the helper as it is), add:

```rust
    /// `kind_name` is `Lubm::KIND` for a LUBM spec: the YAML's `kind`, which
    /// `bench gen`'s subcommand and `dispatch`'s error messages also use.
    #[test]
    fn kind_name_of_a_lubm_spec_is_lubm() {
        assert_eq!(kind_name(&lubm_spec()), "lubm");
        assert_eq!(
            kind_name(&lubm_spec()),
            <crate::kinds::Lubm as crate::kinds::BenchmarkKind>::KIND
        );
    }
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kind_name_of_a_lubm_spec_is_lubm`

Expected: it already passes (`kind_name` is an exhaustive match since Story 4, and `Lubm::KIND` exists since Task 7.1), so it pins the arm rather than driving the change. What Step 3 removes is still there: `grep -c 'fn run_lubm' kermit/src/materialize.rs` prints `1`.

- [ ] **Step 3: Implement**

In `kermit/src/materialize.rs`:

1. Replace the `Lubm` arm of `dispatch`: the arm that begins `| GeneratorSpec::Lubm(` and ends before the next `| GeneratorSpec::` arm (after Story 2 it destructured the spec and called `run_lubm`; Story 4 made it call `clear()` first). Replace the whole arm with:

```rust
        | GeneratorSpec::Lubm(spec) => {
            regenerate::<Lubm>(spec, clear, bench_name, out_dir, spec_hash)
        },
```

2. In `kind_name`, replace the arm `| GeneratorSpec::Lubm { .. } => "lubm",` with `| GeneratorSpec::Lubm { .. } => <Lubm as BenchmarkKind>::KIND,`.

3. Delete the function `run_lubm`, from its `#[allow(clippy::too_many_arguments)]` attribute to its closing `}`, which reads at its end:

```rust
    kermit_rdf::lubm::pipeline::run_lubm_pipeline(&inputs)
        .map_err(|e| anyhow::anyhow!("lubm pipeline failed: {e}"))?;
    Ok(())
}
```

(with the blank line that follows it). Its jar lookup, query selection and pipeline call now live in `kinds/lubm.rs`.

4. Add `Lubm` to the `crate::kinds::{..}` import that Story 4 put in the file's `use` block (add `crate::kinds::Lubm` as an item of that block if it names `crate::kinds` differently), and `BenchmarkKind` with it if `kind_name` needs the trait in scope. Then simplify the test of Step 1 to use the imports: replace its second assertion's path with `<Lubm as BenchmarkKind>::KIND`.

5. With the arm now `GeneratorSpec::Lubm(spec)`, nothing outside the tests module names `LubmSpec`. Remove the item `LubmSpec` from the top-level `use kermit_bench::{..}` block, and add the item `LubmSpec` to `mod tests`'s own `use kermit_bench::{..}` group (add `kermit_bench::LubmSpec` as an item of `mod tests`'s `use { super::*, .. }` block if it has no such group), since `lubm_spec()` and the cache-classification tests there reach it only through `super::*` today.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo fmt --all && cargo test -p kermit --bin kermit && cargo test -p kermit --test lubm_mini_oracle --test lubm_cardinalities'`

Expected: `test result: ok.` for the binary's tests (the LUBM cache-classification tests of `materialize.rs`, which build `lubm_spec()` caches, and `kind_name_of_a_lubm_spec_is_lubm` among them), and `ok` for both integration targets (each skips silently without `java` on `PATH`). `grep -c 'fn run_lubm' kermit/src/materialize.rs` prints `0`.

- [ ] **Step 5: Commit**

```bash
git commit -m "refactor(kermit): materialize regenerates LUBM through the kind layer" -- kermit/src/materialize.rs
```

## Story 8: WatDiv and WatDiv-basic onto the kind layer

- **Developer:** intermediate-dev
- **Files:** `kermit/src/kinds/watdiv.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`, `kermit/tests/cli_gen_scale_range.rs`
- **Interfaces:** exposes the `Watdiv` and `WatdivBasic` markers, `WatdivTools`; uses Story 4's trait and drivers and Story 3's `parse_gen`
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_watdiv_gen --test cli_gen_scale_range --test watdiv_correctness'`
- **Review:** deep (a changed environment-variable meaning, a new subcommand, the last kind)

The two WatDiv kinds, the last two to move onto Story 4's `BenchmarkKind`. `kinds/watdiv.rs` holds `WatdivTools` (`--watdiv-bin` / `KERMIT_WATDIV_BIN`, and `--no-bwrap` / `KERMIT_NO_BWRAP`, the latter now a boolean through clap's `FalseyValueParser` on both paths, Decision 7), `WatdivReady`, and the `Watdiv` and `WatdivBasic` markers, which share `WatdivTools`, `WatdivReady` and one `preflight`. `preflight` resolves the binary (flag, then the variable, which clap folds into the flag, then the vendored path) and refuses a missing one with a message naming `--watdiv-bin` and `KERMIT_WATDIV_BIN`; `generate` runs `run_pipeline` or `run_basic_pipeline` with the driver inputs `run_watdiv` and `run_gen_watdiv` / `run_watdiv_basic` build today, and returns the summary `triples=…, relations=…, queries=…`. Task 8.1 moves the `materialize` path (`dispatch` calls `regenerate`; `run_watdiv` and `run_watdiv_basic` and their `KERMIT_NO_BWRAP` reads go, and with them the last `clear()`-then-old-function arms). Task 8.2 moves `bench gen`: `GenSubcommand::Watdiv` becomes spec, tools and target, so it now validates its spec and prints the non-empty-directory note (Decision 8), `GenSubcommand::WatdivBasic` is new (Decision 5), and `run_gen_watdiv` is deleted. Neither task holds a landmine marker. The one behaviour change to expect: `KERMIT_NO_BWRAP=0` used to disable bwrap on the YAML path and now keeps it.

### Task 8.1: The WatDiv kinds, and `materialize` through `regenerate`

**Files:**
- Create: `kermit/src/kinds/watdiv.rs`
- Modify: `kermit/src/kinds/mod.rs`
- Modify: `kermit/src/materialize.rs`
- Test: `kermit/src/kinds/watdiv.rs`

- [ ] **Step 1: Write the failing test**

Declare the module and re-export its two marker names in `kermit/src/kinds/mod.rs` (`WatdivTools` joins the re-export in Task 8.2, where `bench/gen.rs` first names it outside `kinds`, so this task's clippy step sees no unused re-export), beside the `mod` and `pub(crate) use` lines Stories 4 to 7 added for `h2o`, `snap`, `job` and `lubm`:

```rust
mod watdiv;

pub(crate) use watdiv::{Watdiv, WatdivBasic};
```

Create `kermit/src/kinds/watdiv.rs` with the tests only:

```rust
#[cfg(test)]
mod tests {
    use {
        super::*,
        clap::{Args, FromArgMatches},
        kermit_bench::{WatdivBasicSpec, WatdivSpec, WatdivStressSpec},
    };

    fn stress_spec(scale: u32) -> WatdivSpec {
        WatdivSpec {
            scale,
            stress: WatdivStressSpec::default(),
        }
    }

    #[test]
    fn bench_names_follow_the_kind_the_scale_and_the_tag() {
        assert_eq!(
            Watdiv::bench_name(&stress_spec(100), "dev").unwrap(),
            "watdiv-stress-100-dev"
        );
        assert_eq!(
            WatdivBasic::bench_name(&WatdivBasicSpec { scale: 3 }, "dev").unwrap(),
            "watdiv-basic-3-dev"
        );
    }

    #[test]
    fn a_missing_binary_names_the_flag_and_the_variable() {
        let tools = WatdivTools {
            watdiv_bin: Some(PathBuf::from("/nonexistent/watdiv")),
            no_bwrap: false,
        };
        let stress = Watdiv::preflight(&stress_spec(1), tools.clone()).unwrap_err();
        let basic = WatdivBasic::preflight(&WatdivBasicSpec { scale: 1 }, tools).unwrap_err();
        for message in [stress.to_string(), basic.to_string()] {
            assert!(message.contains("/nonexistent/watdiv"), "{message}");
            assert!(message.contains("--watdiv-bin"), "{message}");
            assert!(message.contains("KERMIT_WATDIV_BIN"), "{message}");
        }
    }

    #[test]
    fn a_found_binary_is_ready_and_no_bwrap_switches_the_sandbox_off() {
        // Any existing file passes the check; `preflight` never runs it.
        let exe = std::env::current_exe().unwrap();
        let ready = |no_bwrap| {
            Watdiv::preflight(&stress_spec(1), WatdivTools {
                watdiv_bin: Some(exe.clone()),
                no_bwrap,
            })
            .unwrap()
        };
        let sandboxed = ready(false);
        let bare = ready(true);
        assert!(sandboxed.use_bwrap);
        assert!(!bare.use_bwrap);
        assert_eq!(sandboxed.bin, exe);
        assert_eq!(sandboxed.vendor, vendored_watdiv_root());
    }

    #[test]
    fn the_tool_flags_parse_under_their_documented_spellings() {
        let command = WatdivTools::augment_args(clap::Command::new("t"));
        let matches = command
            .try_get_matches_from(["t", "--no-bwrap", "--watdiv-bin", "/x/watdiv"])
            .unwrap();
        let tools = WatdivTools::from_arg_matches(&matches).unwrap();
        assert!(tools.no_bwrap);
        assert_eq!(tools.watdiv_bin, Some(PathBuf::from("/x/watdiv")));
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::watdiv`

Expected: the build fails, `error[E0432]: unresolved imports watdiv::Watdiv, watdiv::WatdivBasic, watdiv::WatdivTools` in `kinds/mod.rs`, and the test module's `Watdiv`, `WatdivTools` and `vendored_watdiv_root` are `cannot find` errors.

- [ ] **Step 3: Implement**

Put this above the `#[cfg(test)] mod tests` of `kermit/src/kinds/watdiv.rs`. The binary-resolution message, the `use_bwrap` inversion and the two pipelines' driver inputs are `run_watdiv`, `run_watdiv_basic` and `run_gen_watdiv`'s, read once:

```rust
//! The WatDiv kinds: `watdiv` (the stress workload, `kermit_rdf::pipeline::run_pipeline`) and
//! `watdiv-basic` (the 20 canonical L/S/F/C templates, `run_basic_pipeline`). Both drive the
//! vendored `watdiv` binary, so they share one [`WatdivTools`], one [`WatdivReady`] and one
//! `preflight`.

use {
    super::BenchmarkKind,
    crate::materialize::vendored_watdiv_root,
    kermit_bench::{WatdivBasicSpec, WatdivSpec},
    kermit_rdf::{
        driver::{DriverInputs, StressParams},
        generator::Target,
        pipeline::{run_basic_pipeline, run_pipeline, PipelineInputs, PipelineMeta},
    },
    std::path::PathBuf,
};

/// The WatDiv binary and its sandbox, each a flag with an environment fallback, which clap reads
/// on both paths (`bench gen`, and `materialize` through `tools_from_env`).
#[derive(clap::Args, Debug, Clone, Default)]
pub(crate) struct WatdivTools {
    /// Override the watdiv binary path (default: vendored)
    #[arg(long, value_name = "PATH", env = "KERMIT_WATDIV_BIN")]
    pub(crate) watdiv_bin: Option<PathBuf>,

    /// Skip the bwrap sandbox; requires host /usr/share/dict/words. `KERMIT_NO_BWRAP` is a
    /// boolean: unset, `0`, `false`, `no`, `off` or empty keep bwrap, anything else skips it
    #[arg(
        long,
        env = "KERMIT_NO_BWRAP",
        value_parser = clap::builder::FalseyValueParser::new()
    )]
    pub(crate) no_bwrap: bool,
}

/// What `preflight` found: the binary, the vendor root and whether to sandbox.
#[derive(Debug)]
pub(crate) struct WatdivReady {
    bin: PathBuf,
    vendor: PathBuf,
    use_bwrap: bool,
}

/// Resolves the binary (flag or variable, else the vendored one) and checks it exists, creating
/// and deleting nothing.
fn locate(tools: WatdivTools) -> anyhow::Result<WatdivReady> {
    let vendor = vendored_watdiv_root();
    let bin = tools
        .watdiv_bin
        .unwrap_or_else(|| vendor.join("bin/Release/watdiv"));
    if !bin.exists() {
        anyhow::bail!("watdiv binary not found at {bin:?} (set --watdiv-bin or KERMIT_WATDIV_BIN)");
    }
    Ok(WatdivReady {
        bin,
        vendor,
        use_bwrap: !tools.no_bwrap,
    })
}

/// `bench gen`'s summary: both pipelines return the same `PipelineMeta`.
fn summary(meta: &PipelineMeta) -> String {
    format!(
        "triples={}, relations={}, queries={}",
        meta.triple_count, meta.relation_count, meta.query_count
    )
}

/// The WatDiv stress workload (`benchmarks/watdiv-stress-*.yml`, `bench gen watdiv`).
pub(crate) struct Watdiv;

impl BenchmarkKind for Watdiv {
    type Ready = WatdivReady;
    type Spec = WatdivSpec;
    type Tools = WatdivTools;

    const KIND: &'static str = "watdiv";

    fn bench_name(spec: &WatdivSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("watdiv-stress-{}-{tag}", spec.scale))
    }

    fn preflight(_spec: &WatdivSpec, tools: WatdivTools) -> anyhow::Result<WatdivReady> {
        locate(tools)
    }

    fn generate(
        spec: &WatdivSpec, ready: &WatdivReady, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let stress = &spec.stress;
        let files = ready.vendor.join("files");
        let model = ready.vendor.join("MODEL.txt");
        let inputs = PipelineInputs {
            driver: DriverInputs {
                watdiv_bin: &ready.bin,
                vendor_files: &files,
                model_file: &model,
                scale: spec.scale,
                stress: StressParams {
                    max_query_size: stress.max_query_size,
                    query_count: stress.query_count,
                    constants_per_query: stress.constants_per_query,
                    allow_join_vertex: stress.allow_join_vertex,
                },
                query_count_per_template: stress.query_count,
                use_bwrap: ready.use_bwrap,
            },
            out_dir: target.out_dir,
            bench_name: target.bench_name,
            tag: target.tag,
            spec_hash: target.spec_hash,
        };
        let meta = run_pipeline(&inputs)
            .map_err(|e| anyhow::anyhow!("watdiv pipeline failed: {e}"))?;
        Ok(summary(&meta))
    }
}

/// The WatDiv Basic Testing workload (`benchmarks/watdiv-basic.yml`, `bench gen watdiv-basic`).
pub(crate) struct WatdivBasic;

impl BenchmarkKind for WatdivBasic {
    type Ready = WatdivReady;
    type Spec = WatdivBasicSpec;
    type Tools = WatdivTools;

    const KIND: &'static str = "watdiv-basic";

    fn bench_name(spec: &WatdivBasicSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("watdiv-basic-{}-{tag}", spec.scale))
    }

    fn preflight(_spec: &WatdivBasicSpec, tools: WatdivTools) -> anyhow::Result<WatdivReady> {
        locate(tools)
    }

    fn generate(
        spec: &WatdivBasicSpec, ready: &WatdivReady, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let files = ready.vendor.join("files");
        let model = ready.vendor.join("MODEL.txt");
        let testsuite = ready.vendor.join("testsuite");
        let inputs = PipelineInputs {
            driver: DriverInputs {
                watdiv_bin: &ready.bin,
                vendor_files: &files,
                model_file: &model,
                scale: spec.scale,
                // Basic templates ignore stress params; defaults are recorded in
                // meta.json only for provenance.
                stress: StressParams::default(),
                // One concrete query per template -> the 20 canonical L/S/F/C
                // queries.
                query_count_per_template: 1,
                use_bwrap: ready.use_bwrap,
            },
            out_dir: target.out_dir,
            bench_name: target.bench_name,
            tag: target.tag,
            spec_hash: target.spec_hash,
        };
        let meta = run_basic_pipeline(&inputs, &testsuite)
            .map_err(|e| anyhow::anyhow!("watdiv basic pipeline failed: {e}"))?;
        Ok(summary(&meta))
    }
}
```

In `kermit/src/materialize.rs`, make four edits.

1. Add `Watdiv` and `WatdivBasic` to the `crate::kinds` import Story 4 added.

2. In `dispatch`, replace the `GeneratorSpec::Watdiv` and `GeneratorSpec::WatdivBasic` arms (the two that call `clear()` and then `run_watdiv(...)` / `run_watdiv_basic(...)`; before Story 2 they read `GeneratorSpec::Watdiv { scale, stress } => run_watdiv(*scale, stress, bench_name, out_dir, spec_hash)` and `GeneratorSpec::WatdivBasic { scale } => run_watdiv_basic(*scale, bench_name, out_dir, spec_hash)`) with:

```rust
        | GeneratorSpec::Watdiv(spec) => {
            regenerate::<Watdiv>(spec, clear, bench_name, out_dir, spec_hash)
        },
        | GeneratorSpec::WatdivBasic(spec) => {
            regenerate::<WatdivBasic>(spec, clear, bench_name, out_dir, spec_hash)
        },
```

Every arm of `dispatch` is a `regenerate::<K>` line now, and the `clear()`-then-old-function shape is gone. If a `dispatch` arm still calls an old `run_<kind>`, a story before this one left it: stop and report.

3. In `kind_name`, replace the two literal arms Story 4 wrote for the WatDiv kinds, which read

```rust
        | GeneratorSpec::Watdiv { .. } => "watdiv",
        | GeneratorSpec::WatdivBasic { .. } => "watdiv-basic",
```

with

```rust
        | GeneratorSpec::Watdiv { .. } => Watdiv::KIND,
        | GeneratorSpec::WatdivBasic { .. } => WatdivBasic::KIND,
```

(`BenchmarkKind` is already imported there, which `Watdiv::KIND` needs in scope.) If a story before this one has already changed either arm, keep its pattern and return the marker's `KIND`.

4. Delete the functions `run_watdiv` and `run_watdiv_basic`, from `fn run_watdiv(` through the closing brace of `run_watdiv_basic` (the one after `.map_err(|e| anyhow::anyhow!("watdiv basic pipeline failed: {e}"))?;` and `Ok(())`). Both read `std::env::var_os("KERMIT_NO_BWRAP")` and `std::env::var_os("KERMIT_WATDIV_BIN")`, which now live in `WatdivTools`. Leave `vendored_watdiv_root` where it is: `kinds/watdiv.rs` and `bench/gen.rs` use it. Then make these two import edits. In the top-level `use kermit_bench::{…}`, remove `WatdivBasicSpec`, `WatdivSpec` and `WatdivStressSpec` (whichever of them Story 2 left there): after the arms above, nothing outside `mod tests` names them, so each would be an unused import. In `mod tests`'s own `use`, add `WatdivSpec` and `WatdivStressSpec` to its `kermit_bench::{…}` list (the three tests Story 2 changed build `GeneratorSpec::Watdiv(WatdivSpec { scale, stress: WatdivStressSpec::default() })`, and they reached those names through `use super::*`, which no longer carries them; `WatdivBasicSpec` is not used there). Then remove any other import the compiler flags as unused.

Run `direnv exec . cargo fmt --all` before committing.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::watdiv`

Expected: the four `kinds::watdiv::tests` tests pass.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit --all-targets -- -D warnings`

Expected: no warnings (an unused import left in `materialize.rs` fails here).

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit materialize`

Expected: the `materialize` unit tests still pass.

- [ ] **Step 5: Commit**

```bash
git add -N kermit/src/kinds/watdiv.rs
git commit -m "refactor(kermit): the WatDiv kinds on the kind layer, materialize through regenerate" -- kermit/src/kinds/watdiv.rs kermit/src/kinds/mod.rs kermit/src/materialize.rs
```

### Task 8.2: `bench gen watdiv` and `bench gen watdiv-basic` through `gen::<K>`

**Files:**
- Modify: `kermit/src/kinds/mod.rs`
- Modify: `kermit/src/bench/gen.rs`
- Modify: `kermit/tests/cli_gen_scale_range.rs`
- Test: `kermit/src/bench/gen.rs`, `kermit/tests/cli_gen_scale_range.rs`

- [ ] **Step 1: Write the failing test**

In `kermit/tests/cli_gen_scale_range.rs`, add after `watdiv_scale_zero_is_a_usage_error`:

```rust
#[test]
fn watdiv_basic_scale_zero_is_a_usage_error() { assert_scale_zero_rejected("watdiv-basic"); }
```

and replace the first two lines of the module doc

```rust
//! Issue #78 row 7: `bench gen watdiv|lubm --scale 0` is a usage error,
//! rejected by the CLI before anything runs. It used to reach the
```

with

```rust
//! Issue #78 row 7: `bench gen watdiv|watdiv-basic|lubm --scale 0` is a usage
//! error, rejected by the CLI before anything runs. It used to reach the
```

In the `#[cfg(test)] mod tests` of `kermit/src/bench/gen.rs`, Story 3's `parse_gen` ends in the arm for `Watdiv` that Story 7 left panicking. Replace that arm, which reads:

```rust
            | GenSubcommand::Watdiv { .. } => {
                panic!("`bench gen {args:?}` does not carry a spec yet")
            },
```

with arms for both WatDiv subcommands, so no arm panics any more (the compiler checks the match is exhaustive):

```rust
            | GenSubcommand::Watdiv {
                spec, ..
            } => spec.into(),
            | GenSubcommand::WatdivBasic {
                spec, ..
            } => spec.into(),
```

Then, in Story 3's `required_flags_parse_as_required_yaml_keys`, add two cases to `cases`, after the last case already there (Story 7's `lubm` one, else the `job` one), before the `];` that closes the vector. A command line with only its required flags must give the spec a YAML block with only its required keys gives, so clap's defaults and serde's cannot drift apart:

```rust
            (
                vec!["watdiv", "--scale", "7", "--tag", "t"],
                "kind: watdiv\nscale: 7\n".to_string(),
            ),
            (
                vec!["watdiv-basic", "--scale", "7", "--tag", "t"],
                "kind: watdiv-basic\nscale: 7\n".to_string(),
            ),
```

Last, add a test after `required_flags_parse_as_required_yaml_keys` that the stress flags and the tool flags reach the subcommand. It uses `parse_gen` for the spec, and `Cli::try_parse_from` for the tools, which `parse_gen` does not return:

```rust
    /// A stress flag reaches the `watdiv` spec and leaves the others at their defaults, and the
    /// tool flags reach `watdiv-basic`'s tools.
    #[test]
    fn watdiv_stress_and_tool_flags_reach_the_subcommand() {
        use kermit_bench::{GeneratorSpec, WatdivSpec, WatdivStressSpec};

        let GeneratorSpec::Watdiv(WatdivSpec { scale, stress }) = parse_gen(&[
            "watdiv", "--scale", "7", "--tag", "t", "--max-query-size", "9", "--allow-join-vertex",
        ]) else {
            panic!("`bench gen watdiv` did not give a watdiv spec");
        };
        assert_eq!(scale, 7);
        assert_eq!(stress.max_query_size, 9);
        assert!(stress.allow_join_vertex);
        assert_eq!(
            stress.query_count,
            WatdivStressSpec::default().query_count,
            "an unset flag keeps its default"
        );

        let cli = Cli::try_parse_from([
            "kermit", "bench", "gen", "watdiv-basic", "--scale", "7", "--tag", "t", "--watdiv-bin",
            "/x/watdiv", "--no-bwrap",
        ])
        .expect("the flags parse");
        let Commands::Bench {
            subcommand:
                BenchSubcommand::Gen {
                    subcommand:
                        GenSubcommand::WatdivBasic {
                            tools, ..
                        },
                },
            ..
        } = cli.command
        else {
            panic!("not a `bench gen watdiv-basic` command");
        };
        assert_eq!(tools.watdiv_bin, Some(PathBuf::from("/x/watdiv")));
        assert!(tools.no_bwrap);
    }
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_gen_scale_range watdiv_basic`

Expected: `watdiv_basic_scale_zero_is_a_usage_error` fails on `the error must name the flag and the value`: clap exits 2 with `unrecognized subcommand 'watdiv-basic'`, which names neither `'0'` nor `--scale`.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit watdiv`

Expected: the build fails with `error[E0026]: variant GenSubcommand::Watdiv does not have a field named spec` and `error[E0599]: no variant named WatdivBasic found for enum GenSubcommand`.

- [ ] **Step 3: Implement**

In `kermit/src/bench/gen.rs`:

0. In `kermit/src/kinds/mod.rs`, change `pub(crate) use watdiv::{Watdiv, WatdivBasic};` to `pub(crate) use watdiv::{Watdiv, WatdivBasic, WatdivTools};`.

1. Add `Watdiv`, `WatdivBasic` and `WatdivTools` to the `crate::kinds` import Story 4 added, and drop `vendored_watdiv_root` from the `crate::materialize` import on the first `use` (`workspace_root` stays: `GenTarget::refuse_workspace_name` reads it). Remove whatever else the compiler flags as unused.

2. Replace the `Watdiv` variant of `GenSubcommand`, which reads

```rust
    /// Generate a fresh watdiv benchmark on the fly
    Watdiv {
        /// Scale factor passed to watdiv -d (>= 1)
        #[arg(
            long,
            value_name = "N",
            required = true,
            value_parser = clap::value_parser!(u32).range(1..)
        )]
        scale: u32,

        /// Tag appended to the benchmark name; must contain a non-numeric
        /// character so it cannot collide with committed snapshot names
        #[arg(long, value_name = "STRING", required = true)]
        tag: String,

        /// max-query-size for stress templates (default 5)
        #[arg(long, value_name = "N", default_value = "5")]
        max_query_size: u32,

        /// concrete queries per template (default 20)
        #[arg(long, value_name = "N", default_value = "20")]
        query_count: u32,

        /// constants per query (default 2)
        #[arg(long, value_name = "N", default_value = "2")]
        constants_per_query: u32,

        /// allow join-vertex (default false)
        #[arg(long)]
        allow_join_vertex: bool,

        /// Override the watdiv binary path (default: vendored)
        #[arg(long, value_name = "PATH", env = "KERMIT_WATDIV_BIN")]
        watdiv_bin: Option<PathBuf>,

        /// Override the cache dir parent (default: ~/.cache/kermit/benchmarks).
        /// NOTE: benchmarks generated outside the default cache are NOT
        /// auto-discovered by `bench list/fetch/run`; mainly useful for tests.
        #[arg(long, value_name = "PATH")]
        output_dir: Option<PathBuf>,

        /// Skip bwrap sandbox; require host /usr/share/dict/words
        #[arg(long)]
        no_bwrap: bool,
    },
```

with these two variants. `WatdivSpec` (Story 3) carries `--scale` (`range(1..)`) and the three stress flags, `WatdivBasicSpec` carries `--scale` alone, and `GenTarget` carries `--tag` and `--output-dir`:

```rust
    /// Generate a fresh watdiv benchmark on the fly
    Watdiv {
        #[command(flatten)]
        spec: kermit_bench::WatdivSpec,
        #[command(flatten)]
        tools: WatdivTools,
        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate a fresh WatDiv Basic Testing benchmark on the fly: the 20 canonical L/S/F/C
    /// queries
    WatdivBasic {
        #[command(flatten)]
        spec: kermit_bench::WatdivBasicSpec,
        #[command(flatten)]
        tools: WatdivTools,
        #[command(flatten)]
        target: GenTarget,
    },
```

3. In `run`, replace the `Watdiv` arm, which reads

```rust
        | GenSubcommand::Watdiv {
            scale,
            tag,
            max_query_size,
            query_count,
            constants_per_query,
            allow_join_vertex,
            watdiv_bin,
            output_dir,
            no_bwrap,
        } => run_gen_watdiv(
            scale,
            tag,
            max_query_size,
            query_count,
            constants_per_query,
            allow_join_vertex,
            watdiv_bin,
            output_dir,
            no_bwrap,
        ),
```

with

```rust
        | GenSubcommand::Watdiv {
            spec,
            tools,
            target,
        } => gen::<Watdiv>(spec, tools, target),

        | GenSubcommand::WatdivBasic {
            spec,
            tools,
            target,
        } => gen::<WatdivBasic>(spec, tools, target),
```

4. Delete `run_gen_watdiv` with its doc comment and `#[allow(clippy::too_many_arguments)]`: from `/// Handler for \`bench gen watdiv\`: materialise a fresh WatDiv benchmark on` through the closing brace after the `[gen watdiv] wrote {} (triples={}, relations={}, queries={})` `eprintln!` and `Ok(())`. The generic driver prints that line now, from `Watdiv::generate`'s summary.

5. Rewrite the module doc, the last place that says a kind has its own output flags. Story 4 left it reading

```rust
//! [`GenSubcommand`] is the clap subtree and [`run`] hands it to one handler
//! per kind. A kind on the kind layer (`h2o`; the rest move over kind by kind)
//! goes through the one generic driver [`gen`] over
//! [`crate::kinds::BenchmarkKind`], with [`GenTarget`]'s output flags; the
//! others keep their own handlers. No handler records a `spec_hash`, which is
//! what marks a generation as imperative rather than a workspace YAML's.
```

(at REV 870daae0 the sentence read "`watdiv` and `lubm` drive `kermit-rdf`'s pipelines and take their own output flags; `snap`, `h2o` and `job` are `kermit_generate::Generator`s and share [`GenTarget`]'s", which Story 4 already replaced; if the file still holds that older wording, replace it instead.) Replace those lines with

```rust
//! [`GenSubcommand`] is the clap subtree and [`run`] hands it to the one generic
//! driver [`gen`] over [`crate::kinds::BenchmarkKind`], once per kind. Every
//! subcommand takes its spec's flags, its kind's tool flags and [`GenTarget`]'s
//! `--tag` and `--output-dir`. No kind records a `spec_hash`, which is what
//! marks a generation as imperative rather than a workspace YAML's.
```

Run `direnv exec . cargo fmt --all` before committing.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- required_flags_parse_as_required_yaml_keys watdiv_stress_and_tool_flags`

Expected: `bench::gen::tests::required_flags_parse_as_required_yaml_keys` (with its `watdiv` and `watdiv-basic` cases) and `watdiv_stress_and_tool_flags_reach_the_subcommand` pass.

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_gen_scale_range`

Expected: the four tests pass, `watdiv_basic_scale_zero_is_a_usage_error` among them.

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit && cargo test -p kermit --test cli_watdiv_gen --test watdiv_correctness'`

Expected: all pass; `cli_watdiv_gen` skips itself with a stderr line on a host without `bwrap` or the vendored binary's dynamic dependencies, and otherwise generates `watdiv-stress-1-smoke` through `gen::<Watdiv>`.

- [ ] **Step 5: Commit**

```bash
git commit -m "refactor(kermit): bench gen watdiv through gen::<Watdiv>, and add bench gen watdiv-basic" -- kermit/src/kinds/mod.rs kermit/src/bench/gen.rs kermit/tests/cli_gen_scale_range.rs
```

## Story 9: The shared hook, and SNAP and H2O onto it

- **Developer:** intermediate-dev
- **Files:** `kermit/tests/common/generated.rs`, `kermit/tests/common/mod.rs`, `kermit/tests/snap_generate.rs`, `kermit/tests/h2o_generate.rs`
- **Interfaces:** exposes `bench_dir`, `assert_every_cell_answers_expected`; uses `common::cli::{kermit_bin, reports_of}`
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test snap_generate --test h2o_generate`
- **Review:** deep (a correctness check that must not pass vacuously)

Adds `kermit/tests/common/generated.rs`, the one hook every generated benchmark's end-to-end test calls. `assert_every_cell_answers_expected(cache_home, bench)` first reads the generated cache's `benchmark.yml` and fails, naming the query, when a query lacks `expected` (`bench probe` skips verification for such a query, so the hook would otherwise pass without checking anything). It then runs `bench probe <bench> -i all -a all --optimiser <o>` once per `Optimiser::value_variants()` through the binary, with `XDG_CACHE_HOME` at `cache_home`, `KERMIT_WORKSPACE` at an empty temporary workspace and `CRITERION_HOME` in a temporary directory, and requires exit 0, `verified: true` on every report row, and every query under every `(data_structure, algorithm)` pair the report holds (at least four pairs, kermit's four valid cells). `-i all -a all` expands to every valid cell, so a cell added to `Execution`, like an optimiser added to `Optimiser`, reaches every generator's test with no edit. Off Linux, where `dirs` ignores `XDG_CACHE_HOME`, the probe step skips with a stderr line. `snap_generate.rs` and `h2o_generate.rs` generate into `bench_dir(…)` instead of a bare temp directory and call the hook once per fixture; their `cell_mismatches` helpers, hand-listed cells and cell aliases are deleted, and their kind-specific checks stay. This closes the `HashIndex` / `BinaryHashJoin` gap, which both files' headers say they leave. Two new tests in `snap_generate.rs` pin the hook itself: one with every `expected` removed from the emitted YAML, one with every `expected` raised by one.

### Task 9.1: The hook, with the tests that pin it

**Files:**
- Create: `kermit/tests/common/generated.rs`
- Modify: `kermit/tests/common/mod.rs:5-9`
- Modify: `kermit/tests/snap_generate.rs`
- Test: `kermit/tests/snap_generate.rs`

- [ ] **Step 1: Write the failing tests**

In `kermit/tests/snap_generate.rs`, import the hook. Replace

```rust
    common::{
        snap::{fixture_text, gzip, MINI_COUNTS},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
```

with

```rust
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        snap::{fixture_text, gzip, MINI_COUNTS},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
```

Make `Generation` write into the cache layout the hook reads. Replace

```rust
/// A generation of the fixture into `<root>/snap-mini`.
struct Generation {
    /// Keeps the temp dir alive.
    _root: tempfile::TempDir,
    /// The output directory (a cache subdirectory in all but location).
    dir: PathBuf,
```

with

```rust
/// A generation of the fixture into `<root>/kermit/benchmarks/snap-mini`,
/// where a `bench` command run with `XDG_CACHE_HOME=<root>` finds it.
struct Generation {
    /// The cache home: a temp dir standing in for `XDG_CACHE_HOME`.
    root: tempfile::TempDir,
    /// The benchmark's directory in it.
    dir: PathBuf,
```

In `generate_mini`, replace

```rust
    let dir = root.path().join(BENCH_NAME);
```

with

```rust
    let dir = bench_dir(root.path(), BENCH_NAME);
```

and, in the `Generation { … }` it returns, replace `_root: root,` with `root,`.

Add the two hook tests at the end of the file, after `a_query_subset_is_emitted_in_the_order_given`:

```rust
/// Rewrites each query's `expected` in the `benchmark.yml` under `dir`.
fn rewrite_expected(dir: &Path, rewrite: impl Fn(Option<u64>) -> Option<u64>) {
    let mut bench = emitted_benchmark(dir);
    for query in &mut bench.queries {
        query.expected = rewrite(query.expected);
    }
    fs::write(
        dir.join("benchmark.yml"),
        serde_yaml::to_string(&bench).expect("serialise benchmark.yml"),
    )
    .expect("rewrite benchmark.yml");
}

/// `bench probe` skips verifying a query with no `expected`, so a hook that
/// let one through would pass without checking anything.
#[test]
#[should_panic(expected = "has no `expected`")]
fn the_hook_refuses_a_query_without_an_expected_count() {
    let generation = generate_mini(None);
    rewrite_expected(&generation.dir, |_| None);
    assert_every_cell_answers_expected(generation.root.path(), BENCH_NAME);
}

/// A count that differs from `expected` aborts `bench probe`, and the hook
/// must surface that instead of reading a partial report.
#[cfg(target_os = "linux")]
#[test]
#[should_panic(expected = "verification failed")]
fn the_hook_fails_on_a_count_that_differs_from_expected() {
    let generation = generate_mini(None);
    rewrite_expected(&generation.dir, |expected| expected.map(|count| count + 1));
    assert_every_cell_answers_expected(generation.root.path(), BENCH_NAME);
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test snap_generate`

Expected: the build fails with `error[E0432]: unresolved import `common::generated``, since `common/generated.rs` does not exist yet.

- [ ] **Step 3: Implement**

Register the module. In `kermit/tests/common/mod.rs`, replace

```rust
#[allow(dead_code)]
pub mod cli;
#[allow(dead_code)]
pub mod job;
```

with

```rust
#[allow(dead_code)]
pub mod cli;
#[allow(dead_code)]
pub mod generated;
#[allow(dead_code)]
pub mod job;
```

Create `kermit/tests/common/generated.rs`:

```rust
//! The one check every generated benchmark's end-to-end test calls: a
//! benchmark generated into a cache directory is run through the binary on
//! every valid (structure, algorithm) cell under every optimiser, and every
//! query must return the count the generator recorded as `expected`.
//!
//! It goes through the binary (`bench probe -i all -a all`), not in-process,
//! because `Execution` is a binary-only module: an in-process test could only
//! list the cells by hand, as the tests this replaces did. A cell added to
//! `Execution`, like an optimiser added to `Optimiser`, reaches every
//! generator's test with no edit. It runs default Layouts only and no
//! engine: Layouts are the join suite's job, engines `engine_oracle.rs`'s.

use {
    super::cli::{kermit_bin, reports_of},
    clap::ValueEnum,
    kermit_algos::Optimiser,
    kermit_bench::BenchmarkDefinition,
    std::{
        collections::BTreeSet,
        fs,
        path::{Path, PathBuf},
        process::Command,
    },
    tempfile::NamedTempFile,
};

/// Kermit's valid (structure, algorithm) cells at default Layouts: `TreeTrie`
/// and `ColumnTrie` under LFTJ, `HashTrie` under Hash Triejoin and `HashIndex`
/// under the binary hash join. A sweep that reports fewer has silently lost a
/// cell, which is the vacuity this hook exists to rule out.
const MIN_CELLS: usize = 4;

/// Where a generator writes benchmark `bench` when `XDG_CACHE_HOME` is
/// `cache_home`: `<cache_home>/kermit/benchmarks/<bench>`, the directory
/// `kermit bench run` reads a cached benchmark from.
pub fn bench_dir(cache_home: &Path, bench: &str) -> PathBuf {
    cache_home.join("kermit").join("benchmarks").join(bench)
}

/// Runs `bench probe <bench> -i all -a all --optimiser <o>` for every
/// optimiser over a generated cache under `cache_home`, and asserts every
/// (query, cell) row was verified against its `expected`.
///
/// Panics, naming the query, when a query of `<cache_home>/kermit/benchmarks/
/// <bench>/benchmark.yml` lacks `expected` (`bench probe` skips verification
/// for it), when the binary fails (a count that differs from `expected`
/// aborts it), and when a report row is unverified or a query lacks a row
/// under some cell. Like the other tests that set `XDG_CACHE_HOME` it runs on
/// Linux only (`dirs` honours the variable only there); elsewhere it checks
/// the YAML and skips the probe with a stderr line.
pub fn assert_every_cell_answers_expected(cache_home: &Path, bench: &str) {
    let yml = bench_dir(cache_home, bench).join("benchmark.yml");
    let text = fs::read_to_string(&yml).unwrap_or_else(|e| panic!("{}: {e}", yml.display()));
    let definition: BenchmarkDefinition =
        serde_yaml::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", yml.display()));
    assert!(!definition.queries.is_empty(), "{bench} has no queries");
    for query in &definition.queries {
        assert!(
            query.expected.is_some(),
            "{bench}: query {} has no `expected`, so `bench probe` would skip verifying it",
            query.name
        );
    }

    if cfg!(not(target_os = "linux")) {
        eprintln!("skipping the bench probe of {bench}: XDG_CACHE_HOME needs Linux");
        return;
    }

    // An empty workspace, so nothing but the cache names a benchmark.
    let workspace = tempfile::tempdir().expect("create the empty workspace");
    fs::create_dir(workspace.path().join("benchmarks")).expect("create benchmarks/");
    let criterion = tempfile::tempdir().expect("create CRITERION_HOME");

    for &optimiser in Optimiser::value_variants() {
        let label = optimiser.axis_value();
        let report = NamedTempFile::new().expect("create the report file");
        let output = Command::new(kermit_bin())
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .env("XDG_CACHE_HOME", cache_home)
            .env("KERMIT_WORKSPACE", workspace.path())
            .env("CRITERION_HOME", criterion.path())
            .arg("bench")
            .arg("--report-json")
            .arg(report.path())
            .args(["probe", bench, "-i", "all", "-a", "all", "--optimiser", label])
            .output()
            .expect("failed to execute the kermit binary");
        assert!(
            output.status.success(),
            "{bench} / {label}: bench probe exited with {}:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );

        let mut cells: BTreeSet<(String, String)> = BTreeSet::new();
        let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();
        for row in reports_of(&report) {
            let axes = &row["axes"];
            let field = |key: &str| {
                axes[key]
                    .as_str()
                    .unwrap_or_else(|| panic!("{bench} / {label}: a report row has no `{key}`"))
                    .to_string()
            };
            let (query, data_structure, algorithm) =
                (field("query"), field("data_structure"), field("algorithm"));
            assert_eq!(axes["benchmark"], bench, "{bench} / {label}: {query}");
            assert_eq!(axes["optimiser"], label, "{bench} / {label}: {query}");
            assert!(
                axes["verified"] == true,
                "{bench} / {label}: {query} on {data_structure}/{algorithm} was not verified \
                 against its `expected`"
            );
            cells.insert((data_structure.clone(), algorithm.clone()));
            seen.insert((query, data_structure, algorithm));
        }
        assert!(
            cells.len() >= MIN_CELLS,
            "{bench} / {label}: the probe reported {} (structure, algorithm) cells, fewer than \
             {MIN_CELLS}: {cells:?}",
            cells.len()
        );
        for query in &definition.queries {
            for (data_structure, algorithm) in &cells {
                assert!(
                    seen.contains(&(
                        query.name.clone(),
                        data_structure.clone(),
                        algorithm.clone()
                    )),
                    "{bench} / {label}: no verified row for {} on {data_structure}/{algorithm}",
                    query.name
                );
            }
        }
    }
}
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test snap_generate`

Expected: `test result: ok. 9 passed; 0 failed`. The two new tests pass because they expect their panics; the second one stops at the first optimiser's aborted `bench probe`. `cell_mismatches` is still used by the old cell test until Task 9.2, so there are no warnings.

- [ ] **Step 5: Commit**

```bash
git add -N kermit/tests/common/generated.rs
git commit -m "test(kermit): a shared hook that runs a generated benchmark on every cell and optimiser" -- kermit/tests/common/generated.rs kermit/tests/common/mod.rs kermit/tests/snap_generate.rs
```

### Task 9.2: SNAP onto the hook

**Files:**
- Modify: `kermit/tests/snap_generate.rs:1-67,109-173,288-328`
- Test: `kermit/tests/snap_generate.rs`

- [ ] **Step 1: Write the failing test**

Replace the whole of `every_cell_and_optimiser_returns_the_expected_counts` (from its doc comment, which starts `/// Every query returns its `expected` count on every cell, under every`, through its closing brace) with

```rust
/// Every query returns its `expected` count on every cell, under every
/// optimiser.
///
/// The hook (`common/generated.rs`) runs `bench probe -i all -a all` over the
/// generated cache once per optimiser, so a cell or an optimiser added later
/// reaches this test with no edit here. The plan an optimiser picks changes
/// the join's descent order and so the columns each index lists first, never
/// the answer.
#[test]
fn every_cell_and_optimiser_returns_the_expected_counts() {
    let generation = generate_mini(None);
    let bench = emitted_benchmark(&generation.dir);
    assert_eq!(bench.queries.len(), SnapQuery::ALL.len());
    assert!(
        bench
            .queries
            .iter()
            .all(|q| q.expected.is_some_and(|count| count > 0)),
        "a zero expected count would make the comparison vacuous: {:?}",
        emitted_counts(&bench)
    );
    assert_every_cell_answers_expected(generation.root.path(), BENCH_NAME);
}
```

- [ ] **Step 2: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test snap_generate every_cell`

Expected: `test every_cell_and_optimiser_returns_the_expected_counts ... ok`, `1 passed`. This is a move of an existing check, so it passes at once; rustc now warns `function cell_mismatches is never used` and `unused import` for the helpers' imports, which Step 3 removes. The hook's own failure paths were pinned in Task 9.1.

- [ ] **Step 3: Implement**

Delete what the hook replaced.

Delete the cell aliases and their comment, these lines:

```rust
// The three cells' relation types. `TreeTrie` and `ColumnTrie` default to
// `GallopingSeek`; the alias names it so no inference fallback is needed.
type Tree = TreeTrie<GallopingSeek>;
type Column = ColumnTrie<GallopingSeek>;
type Hash = HashTrie<SipHashStrategy>;
```

Delete the function `cell_mismatches`, from its doc comment (`/// Loads the generated `edge` relation flat into a catalog gathered at what`) through its closing brace (the one after `    mismatches\n`), with the blank line that follows it.

Replace the imports

```rust
use {
    clap::ValueEnum,
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        snap::{fixture_text, gzip, MINI_COUNTS},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
    kermit_algos::{HashTriejoin, JoinQuery, LeapfrogTriejoin, Optimiser, Planner},
    kermit_bench::{
        cache::sha256_hex, discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec,
        SnapGraph, SnapQuery, SnapSpec,
    },
    kermit_ds::{
        read_parquet, Cardinality, ColumnTrie, GallopingSeek, HashTrie, Relation, TreeTrie,
    },
    kermit_generate::{
        snap::{SnapExtras, SnapGenerator, SnapSource},
        GeneratedMeta,
    },
    kermit_iters::SipHashStrategy,
    kermit_rdf::generator::Target,
```

with

```rust
use {
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        snap::{fixture_text, gzip, MINI_COUNTS},
    },
    kermit_bench::{
        cache::sha256_hex, discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec,
        SnapGraph, SnapQuery, SnapSpec,
    },
    kermit_ds::read_parquet,
    kermit_generate::{
        snap::{SnapExtras, SnapGenerator, SnapSource},
        GeneratedMeta,
    },
    kermit_rdf::generator::Target,
```

Replace the module's first paragraphs, from `//! End-to-end SNAP check (#96)` through the line `//! `JoinEntry` driver in `common/utils.rs` hosts every family.`, with

```rust
//! End-to-end SNAP check (#96): the committed miniature graph goes through
//! `kermit_generate::run` into a cache directory, then the shared hook
//! (`common/generated.rs`) runs `bench probe -i all -a all` over it under every
//! optimiser, and every query on every cell must return the count the
//! generator recorded as `expected`.
//!
//! It lives in the `kermit` crate because only this crate has both the
//! generator and the binary the hook runs.
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test snap_generate`

Expected: `test result: ok. 9 passed; 0 failed`, with no warnings.

- [ ] **Step 5: Commit**

```bash
git commit -m "test(kermit): SNAP's end-to-end check runs on the shared hook, so every cell and optimiser is covered" -- kermit/tests/snap_generate.rs
```

### Task 9.3: H2O onto the hook

**Files:**
- Modify: `kermit/tests/h2o_generate.rs:1-96,119-153,205-250`
- Test: `kermit/tests/h2o_generate.rs`

- [ ] **Step 1: Write the failing test**

Replace the whole of `every_cell_and_optimiser_returns_the_expected_counts` (from its doc comment, which starts `/// Every query returns its `expected` count on every cell, under every`, through its closing brace at the end of the file) with

```rust
/// Every query returns its `expected` count on every cell, under every
/// optimiser, in both row orders.
///
/// The hook (`common/generated.rs`) runs `bench probe -i all -a all` over the
/// generated cache once per optimiser, so a cell or an optimiser added later
/// reaches this test with no edit here. The plan an optimiser picks changes
/// the join's descent order and so the columns each index lists first, never
/// the answer.
#[test]
fn every_cell_and_optimiser_returns_the_expected_counts() {
    for order in H2oOrder::ALL {
        let generation = generate_reference(order);
        let bench = emitted_benchmark(&generation.dir);
        assert_eq!(bench.queries.len(), REFERENCE_COUNTS.len());
        assert!(
            bench
                .queries
                .iter()
                .all(|q| q.expected.is_some_and(|count| count > 0)),
            "a zero expected count would make the comparison vacuous: {:?}",
            emitted_counts(&bench)
        );
        // The harness shows this line only for a failure, naming the order.
        eprintln!("h2o {} rows:", order.name());
        assert_every_cell_answers_expected(generation.root.path(), BENCH_NAME);
    }
}
```

Make `Generation` write into the cache layout the hook reads. Replace

```rust
/// A generation of the reference plan into `<root>/h2o-test`.
struct Generation {
    /// Keeps the temp dir alive.
    _root: tempfile::TempDir,
    /// The output directory (a cache subdirectory in all but location).
    dir: PathBuf,
}
```

with

```rust
/// A generation of the reference plan into `<root>/kermit/benchmarks/h2o-test`,
/// where a `bench` command run with `XDG_CACHE_HOME=<root>` finds it.
struct Generation {
    /// The cache home: a temp dir standing in for `XDG_CACHE_HOME`.
    root: tempfile::TempDir,
    /// The benchmark's directory in it.
    dir: PathBuf,
}
```

In `generate_reference`, replace `let dir = root.path().join(BENCH_NAME);` with `let dir = bench_dir(root.path(), BENCH_NAME);`, and in the `Generation { … }` it returns replace `_root: root,` with `root,`. Import the hook: replace the single line `    common::utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},` with

```rust
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
```

replacing the single line `    common::utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},`.

- [ ] **Step 2: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test h2o_generate`

Expected: `test result: ok. 3 passed; 0 failed`. This is a move of an existing check, so it passes at once; rustc warns `function cell_mismatches is never used` and unused imports, which Step 3 removes.

- [ ] **Step 3: Implement**

Delete the cell aliases and their comment:

```rust
// The three cells' relation types. `TreeTrie` and `ColumnTrie` default to
// `GallopingSeek`; the alias names it so no inference fallback is needed.
type Tree = TreeTrie<GallopingSeek>;
type Column = ColumnTrie<GallopingSeek>;
type Hash = HashTrie<SipHashStrategy>;
```

Delete the function `cell_mismatches`, from its doc comment (`/// Loads the generated relations flat into a catalog gathered at what`) through its closing brace, with the blank line that follows it.

Replace the imports

```rust
use {
    clap::ValueEnum,
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
    kermit_algos::{HashTriejoin, JoinQuery, LeapfrogTriejoin, Optimiser, Planner},
    kermit_bench::{
        discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec,
    },
    kermit_ds::{Cardinality, ColumnTrie, GallopingSeek, HashTrie, Relation, TreeTrie},
    kermit_generate::h2o::{H2oGenerator, KeyPlan},
    kermit_iters::SipHashStrategy,
    kermit_rdf::generator::Target,
```

with

```rust
use {
    common::generated::{assert_every_cell_answers_expected, bench_dir},
    kermit_bench::{
        discovery::load_benchmark, BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec,
    },
    kermit_generate::h2o::{H2oGenerator, KeyPlan},
    kermit_rdf::generator::Target,
```

Replace the module's first paragraphs, from `//! End-to-end H2O check (#95)` through the line `//! `common/utils.rs` hosts every family.`, with

```rust
//! End-to-end H2O check (#95): the reference plan goes through
//! `kermit_generate::run` in both row orders into a cache directory, then the
//! shared hook (`common/generated.rs`) runs `bench probe -i all -a all` over it
//! under every optimiser, and every query on every cell must return the count
//! the generator recorded as `expected`.
//!
//! It lives in the `kermit` crate for the reason `snap_generate.rs` does: only
//! this crate has both the generator and the binary the hook runs. The 1e7
//! floor stops any small `bench gen h2o`, so the data comes from
//! `kermit_generate::run` directly; the hook's `bench probe` then takes
//! `bench run`'s loading path over it at 2,000 rows, and the manual `--verify`
//! acceptance at 1e7 covers the full scale.
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test snap_generate --test h2o_generate`

Expected: both binaries `ok` (`9 passed` and `3 passed`), no warnings.

- [ ] **Step 5: Commit**

```bash
git commit -m "test(kermit): H2O's end-to-end check runs on the shared hook, so every cell and optimiser is covered" -- kermit/tests/h2o_generate.rs
```

## Story 10: JOB and LUBM onto the hook

- **Developer:** intermediate-dev
- **Files:** `kermit/tests/job_generate.rs`, `kermit/tests/lubm_mini_oracle.rs`
- **Interfaces:** uses Story 9's `bench_dir` and `assert_every_cell_answers_expected`
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test job_generate --test lubm_mini_oracle`
- **Review:** deep (LUBM's first run on the hash cells may surface a real finding)

`job_generate.rs` generates each template into `bench_dir(…)` and calls Story 9's hook, so every JOB query runs on every cell the binary sweeps under every optimiser; its private `mismatches`, hand-listed `cells()` and cell aliases go, and the DuckDB skip, the hand-derived relations, the hand-count check against DuckDB's `expected` and the other tests stay. `lubm_mini_oracle.rs` passes its hand-counted answers as each `LubmQuerySpec`'s `expected_cardinality`, so the emitted `benchmark.yml` carries them, generates into `bench_dir(…)` and calls the hook; its seek-strategy loop over the sorted tries and the in-process hash cells stay, since the hook runs default Layouts only, and so does its derivation table, which remains the source of the numbers. If the hook fails on a hash cell because a repeated triple survives partitioning (`HashTrie` and `HashIndex` keep duplicates), the developer reports it as a finding (BLOCKED, with the counts) instead of changing a count or dropping a cell. The in-process loop in `lubm_mini_oracle.rs` already runs `HashTrie` and `HashIndex` cells over this data with these counts, so a disagreement would come from the binary's `bench run` path, not the joins.

### Task 10.1: JOB onto the hook

**Files:**
- Modify: `kermit/tests/job_generate.rs:1-62,325-345,448-540`
- Test: `kermit/tests/job_generate.rs`

- [ ] **Step 1: Write the failing test**

Add a method to `impl Fixture` that generates into the cache layout. After `generate` (the method whose doc comment starts `/// As [`Fixture::try_generate`], for a generation that must succeed.`), add

```rust
    /// Generates `template` into the cache directory the shared hook reads,
    /// `<cache_home>/kermit/benchmarks/job-<template>` (`bench_dir`).
    fn generate_in_cache(&self, template: u8, cache_home: &Path) -> GeneratedMeta<JobExtras> {
        let dir = bench_dir(cache_home, &format!("job-{template}"));
        self.generate(
            template,
            dir.parent().expect("a cache directory has a parent"),
        )
    }
```

Replace the whole test `counts_match_duckdb_on_every_cell` (from `#[test]` through its closing brace, which is followed by `#[test]\nfn regeneration_is_byte_identical`) with

```rust
/// Every query of templates 1 and 2 returns DuckDB's `COUNT(*)` on every cell,
/// under every optimiser.
///
/// The hook (`common/generated.rs`) runs `bench probe -i all -a all` over each
/// generated cache once per optimiser, so a cell or an optimiser added later
/// reaches this test with no edit here. Query `2b` selects no name, so its
/// `expected` is 0 and an empty relation must still verify.
#[test]
fn counts_match_duckdb_on_every_cell() {
    let Some(fixture) = Fixture::build("counts_match_duckdb_on_every_cell", false) else {
        return;
    };
    let cache = tempfile::tempdir().unwrap();
    for template in [1u8, 2] {
        fixture.generate_in_cache(template, cache.path());
        let name = format!("job-{template}");
        let bench = emitted_benchmark(&bench_dir(cache.path(), &name));
        // DuckDB's count is the oracle; it must itself equal the hand count.
        for query in &bench.queries {
            assert_eq!(
                query.expected,
                Some(expected_count(&query.name)),
                "query {}: DuckDB's COUNT(*) disagrees with the hand count",
                query.name
            );
        }
        assert_every_cell_answers_expected(cache.path(), &name);
    }
}
```

Import the hook: in the `use { … }` block replace

```rust
    common::{
        job::{build_raw_cache, csv_dir, fixture_dir, locate_or_skip},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
```

with

```rust
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        job::{build_raw_cache, csv_dir, fixture_dir, locate_or_skip},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
```

- [ ] **Step 2: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test job_generate counts_match_duckdb_on_every_cell -- --nocapture`

Expected: `test counts_match_duckdb_on_every_cell ... ok`; without DuckDB on `PATH` the test instead prints `skipping counts_match_duckdb_on_every_cell: no DuckDB (…)` and passes, so run it in the dev shell, where `direnv exec .` provides `duckdb`, and confirm the skip line is absent. This moves an existing check, so it passes at once; rustc warns `function mismatches is never used` and `function cells is never used`, which Step 3 removes.

- [ ] **Step 3: Implement**

Delete the hand-listed cells and what only they used.

Delete the aliases, these lines:

```rust
type HashTrieSip = HashTrie<SipHashStrategy>;
type HashTrieFx = HashTrie<FxHashStrategy>;
type HashTrieSipPruned = HashTrie<SipHashStrategy, SingletonPruning>;
type HashTrieFxPruned = HashTrie<FxHashStrategy, SingletonPruning>;
type HashTrieSipLazy = HashTrie<SipHashStrategy, NoPruning, LazyExpansion>;
type HashTrieFxLazy = HashTrie<FxHashStrategy, NoPruning, LazyExpansion>;
type HashTrieSipPrunedLazy = HashTrie<SipHashStrategy, SingletonPruning, LazyExpansion>;
type HashTrieFxPrunedLazy = HashTrie<FxHashStrategy, SingletonPruning, LazyExpansion>;
type TreeTrieLinear = TreeTrie<LinearSeek>;
type TreeTrieBinary = TreeTrie<BinarySeek>;
type TreeTrieGalloping = TreeTrie<GallopingSeek>;
type ColumnTrieLinear = ColumnTrie<LinearSeek>;
type ColumnTrieBinary = ColumnTrie<BinarySeek>;
type ColumnTrieGalloping = ColumnTrie<GallopingSeek>;
```

with the blank line after them.

Delete the function `mismatches` (from its doc comment `/// kermit's count of `bench`'s queries over the relations in `dir`, joined as` through its closing brace) and the function `cells` (from its doc comment `/// One sweep per (structure, algorithm) cell: the six sorted tries under` through its closing `}`), with the blank lines between and after them.

Replace the imports

```rust
use {
    clap::ValueEnum,
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        job::{build_raw_cache, csv_dir, fixture_dir, locate_or_skip},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
    kermit_algos::{HashTriejoin, JoinQuery, LeapfrogTriejoin, Optimiser, Planner},
    kermit_bench::{discovery::load_benchmark, BenchmarkDefinition},
    kermit_ds::{
        BinarySeek, Cardinality, ColumnTrie, GallopingSeek, HashTrie, LazyExpansion, LinearSeek,
        NoPruning, Relation, SingletonPruning, TreeTrie,
    },
    kermit_generate::{
```

with

```rust
use {
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        job::{build_raw_cache, csv_dir, fixture_dir, locate_or_skip},
    },
    kermit_bench::{discovery::load_benchmark, BenchmarkDefinition},
    kermit_generate::{
```

and delete the line `    kermit_iters::{FxHashStrategy, SipHashStrategy},` that follows the `kermit_generate::{ … }` item.

Replace the module doc's first paragraph

```rust
//! The JOB generator end to end on the committed IMDb-shaped fixture
//! (`kermit-generate/tests/fixtures/job/`): a raw cache built from it,
//! templates 1 and 2 generated through `kermit_generate::run`, the relation
//! files read back with `kermit_ds::read_parquet`, and every query joined on
//! every (structure, algorithm) cell and optimiser.
```

with

```rust
//! The JOB generator end to end on the committed IMDb-shaped fixture
//! (`kermit-generate/tests/fixtures/job/`): a raw cache built from it,
//! templates 1 and 2 generated through `kermit_generate::run` into a cache
//! directory, the relation files read back with `kermit_ds::read_parquet`,
//! and every query run on every (structure, algorithm) cell and optimiser by
//! the shared hook (`common/generated.rs`, `bench probe -i all -a all`).
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test job_generate`

Expected: `test result: ok. 9 passed; 0 failed`, with no warnings, and no `skipping` line in the output of `-- --nocapture` (DuckDB present).

- [ ] **Step 5: Commit**

```bash
git commit -m "test(kermit): JOB's end-to-end check runs on the shared hook, so every cell and optimiser is covered" -- kermit/tests/job_generate.rs
```

### Task 10.2: LUBM onto the hook

**Files:**
- Modify: `kermit/tests/lubm_mini_oracle.rs:1-16,95-100,114-165,210-300`
- Test: `kermit/tests/lubm_mini_oracle.rs`

- [ ] **Step 1: Write the failing test**

Import the hook. Replace the single line

```rust
    common::utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
```

with

```rust
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
```

Name the benchmark once. After the `EXPECTED` constant (the `const EXPECTED: &[(&str, u64)] = &[ … ];` item), add

```rust
/// The benchmark name every generation here uses, so a cache directory is
/// `<cache_home>/kermit/benchmarks/lubm-mini` (`bench_dir`).
const BENCH_NAME: &str = "lubm-mini";
```

Replace the function `generate_mini` (from its doc comment `/// Runs the post-driver LUBM pipeline over the committed mini ABox into a` through its closing brace) with

```rust
/// Runs the post-driver LUBM pipeline over the committed mini ABox into a
/// fresh temp dir, returning the dir and the `meta.json` it recorded.
fn generate_mini(specs: &[LubmQuerySpec]) -> (tempfile::TempDir, LubmMeta) {
    let out = tempfile::tempdir().expect("create temp dir");
    let meta = generate_mini_into(specs, out.path());
    (out, meta)
}

/// As [`generate_mini`], into `out_dir` (created if missing), so a test can
/// generate into a cache directory the shared hook reads.
fn generate_mini_into(specs: &[LubmQuerySpec], out_dir: &Path) -> LubmMeta {
    // Stand in for the driver: put the ABox where the jar's gunzipped output
    // would be. No jar runs, but `LubmMeta` records the jar's SHA-256, so
    // point `jar_path` at a placeholder file.
    let stage = LubmStagingDir::create().expect("create staging dir");
    let data_nt = stage.ntriples_output_path();
    fs::copy(abox_path(), &data_nt).expect("stage the ABox");
    let jar_placeholder = stage.root().join("no-jar-was-run");
    fs::write(&jar_placeholder, b"").expect("write jar placeholder");

    let inputs = LubmPipelineInputs {
        driver: LubmDriverInputs {
            jar_path: &jar_placeholder,
            scale: 1,
            seed: 0,
            start_index: 0,
            threads: 1,
            ontology_iri: DEFAULT_ONTOLOGY_IRI,
        },
        out_dir,
        bench_name: BENCH_NAME,
        tag: "mini-oracle",
        queries: specs,
        spec_hash: None,
    };
    let raw = LubmRawArtifacts {
        data_nt,
        scale: 1,
        seed: 0,
        start_index: 0,
        ontology_iri: DEFAULT_ONTOLOGY_IRI.to_string(),
        stage,
    };
    process_artifacts(&inputs, &raw).expect("mini LUBM pipeline must succeed")
}
```

Replace the whole test `mini_lubm_abox_query_cardinalities_match_hand_derivation` (from its `#[test]` through its closing brace, which is followed by the doc comment `/// Every file a generation writes whose bytes depend only on the input: the`) with

```rust
#[test]
fn mini_lubm_abox_query_cardinalities_match_hand_derivation() {
    // The hand counts travel in the emitted `benchmark.yml` as each query's
    // `expected`, which the shared hook then verifies on every cell.
    let specs: Vec<LubmQuerySpec> = lubm_query_specs(false)
        .into_iter()
        .map(|spec| LubmQuerySpec {
            expected_cardinality: EXPECTED
                .iter()
                .find(|(name, _)| *name == spec.name)
                .map(|&(_, count)| count),
            ..spec
        })
        .collect();
    let expected: HashMap<&str, u64> = EXPECTED.iter().copied().collect();
    let spec_names: Vec<&str> = specs.iter().map(|s| s.name.as_str()).collect();
    let expected_names: Vec<&str> = EXPECTED.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        spec_names, expected_names,
        "every LUBM query needs a hand-counted cardinality"
    );

    let cache = tempfile::tempdir().expect("create the cache home");
    let out = bench_dir(cache.path(), BENCH_NAME);
    let meta = generate_mini_into(&specs, &out);
    let bench = emitted_benchmark(&out);
    assert_eq!(bench.queries.len(), EXPECTED.len());
    for q in &bench.queries {
        assert_eq!(
            q.expected,
            Some(expected[q.name.as_str()]),
            "{}: the emitted `expected` is not the hand count",
            q.name
        );
    }

    // All 14 queries on every cell the binary sweeps, under every optimiser:
    // `bench probe -i all -a all`, which stops at the first count that differs
    // from its `expected`.
    assert_every_cell_answers_expected(cache.path(), BENCH_NAME);

    // The plan an optimiser picks changes the join's descent order, never its
    // answer. Iterating the CLI enum covers every optimiser, including ones
    // added later, with no edit here. The hook runs default Layouts only, so
    // the Layouts it cannot reach are joined in-process.
    let optimisers = Optimiser::value_variants();
    let mut mismatches: Vec<String> = Vec::new();
    for &optimiser in optimisers {
        let planner = Planner::new(optimiser.instantiate());
        let label = optimiser.axis_value().to_string();
        // Every seek strategy must give every answer on both sorted
        // tries: the strategy changes how far a seek looks, never where
        // it lands (issue #80).
        mismatches.extend(cardinality_mismatches::<
            TreeTrie<LinearSeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            TreeTrie<BinarySeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            TreeTrie<GallopingSeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            ColumnTrie<LinearSeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            ColumnTrie<BinarySeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            ColumnTrie<GallopingSeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            HashTrie<SipHashStrategy>,
            HashTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<HashTrieSipKeys, HashTriejoin>(
            &bench, &out, &planner, &label, &expected,
        ));
        mismatches.extend(cardinality_mismatches::<
            HashTrieSipPrunedLazyKeys,
            HashTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        // The keyed family: the binary join over `HashIndex`, which keeps
        // duplicates like `HashTrie`, so its counts are the same.
        mismatches.extend(cardinality_mismatches::<
            HashIndex<SipHashStrategy>,
            BinaryHashJoin,
        >(&bench, &out, &planner, &label, &expected));
    }
    assert!(
        mismatches.is_empty(),
        "mini LUBM cardinality mismatches ({} across {} queries x {} optimisers x (2 sorted tries \
         x 3 seek strategies + 3 HashTrie cells + 1 HashIndex cell)):\n{}",
        mismatches.len(),
        bench.queries.len(),
        optimisers.len(),
        mismatches.join("\n"),
    );

    // 58 input lines, 57 of them distinct; `derived_triple_count` must count
    // against the distinct triples.
    assert_eq!(meta.triple_count_pre_entailment, 58);
    assert_eq!(meta.derived_triple_count, 51);
    assert_eq!(meta.triple_count_post_entailment, 108);
}
```

Replace the module doc's second paragraph

```rust
//! `lubm_cardinalities.rs` checks the paper's LUBM(1, 0) counts but needs the
//! vendored jar and `java`, so it skips on CI. This test runs the same
//! post-driver path — Univ-Bench entailment, partition, translate, emit
//! (`kermit_rdf::lubm::pipeline::process_artifacts`), then
//! `kermit::db::lftj_join` under every optimiser — on the committed
//! `tests/fixtures/lubm-mini/abox.nt`, with no external tool. It lives in the
//! `kermit` crate for the same reason as `lubm_cardinalities.rs`: only the
//! binary depends on both `kermit-rdf` and the join engine.
```

with

```rust
//! `lubm_cardinalities.rs` checks the paper's LUBM(1, 0) counts but needs the
//! vendored jar and `java`, so it skips on CI. This test runs the same
//! post-driver path — Univ-Bench entailment, partition, translate, emit
//! (`kermit_rdf::lubm::pipeline::process_artifacts`) into a cache directory,
//! with the hand counts as each query's `expected` — on the committed
//! `tests/fixtures/lubm-mini/abox.nt`, with no external tool. The shared hook
//! (`common/generated.rs`) then runs `bench probe -i all -a all` over it under
//! every optimiser, so the 14 queries run on all four cells; the sorted tries'
//! three seek strategies and the `KeyLevels` HashTrie cells, which the hook's
//! default Layouts do not reach, are joined in-process. It lives in the
//! `kermit` crate for the same reason as `lubm_cardinalities.rs`: only the
//! binary depends on both `kermit-rdf` and the join engine.
```

- [ ] **Step 2: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test lubm_mini_oracle`

Expected: `test result: ok. 3 passed; 0 failed`. The hook's `bench probe` runs 14 queries on four cells under three optimisers, so this takes a few seconds longer than before. If it instead fails with `verification failed: benchmark 'lubm-mini' query 'q<n>' on <cell> returned <got> tuples, expected <want>` on a `HashTrie` or `HashIndex` cell, the cause is a repeated triple surviving partitioning (those structures keep duplicates), and that is a finding: stop, report BLOCKED with the query, the cell and both counts, and do not change `EXPECTED` or drop the cell. A failure on a sorted-trie cell, or a `bench probe` error that names neither, is also reported, not worked around.

- [ ] **Step 3: Implement**

Nothing remains to add: Step 1 holds the whole change, and `generate_mini` is still used by the two other tests (`mini_lubm_generation_is_byte_reproducible` and `regenerating_a_cache_from_before_the_variable_mapping_keeps_its_encoding`), which keep their temp-dir layout. Confirm there are no warnings:

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit --test lubm_mini_oracle --test job_generate -- -D warnings`

Expected: `Finished` with no warnings.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test job_generate --test lubm_mini_oracle`

Expected: both binaries `ok` (`9 passed` and `3 passed`).

- [ ] **Step 5: Commit**

```bash
git commit -m "test(kermit): the mini LUBM oracle passes its hand counts as expected and runs on the shared hook, so all four cells are covered" -- kermit/tests/lubm_mini_oracle.rs
```

## Story 11: The cross-kind tests and Decision 9's CLI test

- **Developer:** intermediate-dev
- **Files:** `kermit/src/kinds/mod.rs`, `kermit/tests/cli_gen_kinds.rs`
- **Interfaces:** uses `kind_name`, `Cli`, every kind's `Tools`
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit kinds && cargo test -p kermit --test cli_gen_kinds'`
- **Review:** deep

This story adds tests only, over code Stories 4 to 8 landed, so its tests pass the first time they run; each task therefore proves its test can fail by breaking the production code on purpose, checking the break applied, and restoring it. Task 11.1 appends a `#[cfg(test)] mod tests` to `kermit/src/kinds/mod.rs` with the two cross-kind tests: `kinds_agree_across_yaml_cli_and_dispatch` (the `kind` values of the committed `benchmarks/*.yml`, the `bench gen` subcommand names read from `Cli::command()` and the markers' `KIND` constants are one set, and `kind_name` of each committed spec is that YAML's own `kind`) and `tool_flags_name_their_environment_variables` (every `Tools` argument of every kind names its variable, read with `Arg::get_env` from the `Command`, never by setting a variable in the test process). Task 11.2 adds `kermit/tests/cli_gen_kinds.rs`, which pins Decision 9: with a drifted cache on disk, `bench run --force` and a missing tool (`KERMIT_LUBM_JAR`, then `KERMIT_WATDIV_BIN`, set to `/nonexistent`) exits 1 in `preflight` and leaves the cache directory byte-identical, where before Story 4 `--force` removed the cache first and then found the tool missing. Neither test needs Java, the WatDiv binary or the network.

### Task 11.1: The kinds agree across the YAMLs, the CLI and dispatch

**Files:**
- Modify: `kermit/src/kinds/mod.rs` (append the `tests` module at the end of the file; no existing line changes)
- Test: `kermit/src/kinds/mod.rs`

- [ ] **Step 1: Write the failing test**

Append this to the end of `kermit/src/kinds/mod.rs`. It names only the contract's items: the markers `H2o`, `Snap`, `Job`, `Lubm`, `Watdiv` and `WatdivBasic` re-exported from `kinds`, the trait `BenchmarkKind` with its `KIND` and `Tools`, `crate::materialize::kind_name` and the binary's private `crate::Cli`.

```rust
#[cfg(test)]
mod tests {
    use {
        super::{BenchmarkKind, H2o, Job, Lubm, Snap, Watdiv, WatdivBasic},
        crate::{materialize::kind_name, Cli},
        clap::{Args, CommandFactory},
        kermit_bench::{BenchmarkDefinition, GeneratorSpec},
        std::{
            collections::{BTreeMap, BTreeSet},
            fs,
            path::Path,
        },
    };

    /// Every committed `benchmarks/*.yml` with a `generator:` block: its file
    /// name, the `kind` its YAML writes (read from the raw YAML, so it does not
    /// pass through the typed spec under test) and the spec it parses to.
    fn committed_generators() -> Vec<(String, String, GeneratorSpec)> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("the kermit crate is inside the workspace")
            .join("benchmarks");
        let mut files: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "yml"))
            .collect();
        files.sort();
        let mut found = Vec::new();
        for path in files {
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = fs::read_to_string(&path).unwrap();
            let yaml: serde_yaml::Value =
                serde_yaml::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"));
            let Some(generator) = yaml.get("generator") else {
                continue;
            };
            let kind = generator
                .get("kind")
                .and_then(|kind| kind.as_str())
                .unwrap_or_else(|| panic!("{file}: its generator block has no kind"))
                .to_string();
            let definition: BenchmarkDefinition =
                serde_yaml::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"));
            let spec = definition
                .generator
                .unwrap_or_else(|| panic!("{file}: a generator block that parsed to no spec"));
            found.push((file, kind, spec));
        }
        found
    }

    #[test]
    fn kinds_agree_across_yaml_cli_and_dispatch() {
        let committed = committed_generators();
        assert!(!committed.is_empty(), "no committed benchmark has a generator block");
        let yaml_kinds: BTreeSet<String> =
            committed.iter().map(|(_, kind, _)| kind.clone()).collect();

        let cli = Cli::command();
        let generate = cli
            .find_subcommand("bench")
            .and_then(|bench| bench.find_subcommand("gen"))
            .expect("`bench gen` is a subcommand");
        let cli_kinds: BTreeSet<String> = generate
            .get_subcommands()
            .map(|subcommand| subcommand.get_name().to_string())
            .filter(|name| name != "help")
            .collect();
        assert!(!cli_kinds.is_empty(), "`bench gen` has no subcommands");

        let marker_kinds: BTreeSet<String> = [
            H2o::KIND,
            Snap::KIND,
            Job::KIND,
            Lubm::KIND,
            Watdiv::KIND,
            WatdivBasic::KIND,
        ]
        .into_iter()
        .map(str::to_string)
        .collect();

        assert_eq!(
            yaml_kinds, cli_kinds,
            "the `kind` values of the committed benchmarks/*.yml and the `bench gen` subcommands \
             differ: a kind needs a subcommand and a committed YAML (recipe steps 5 and 6)"
        );
        assert_eq!(
            marker_kinds, cli_kinds,
            "the `KIND` constants and the `bench gen` subcommands differ"
        );
        for (file, kind, spec) in &committed {
            assert_eq!(
                kind_name(spec),
                kind,
                "{file}: `kind_name` of its spec is not the `kind` its YAML writes"
            );
        }
    }

    /// `K`'s tool arguments as `--flag` (without dashes) to environment
    /// variable. Reads the `Command` clap builds from `K::Tools`; sets nothing.
    fn tool_env<K: BenchmarkKind>() -> BTreeMap<String, String> {
        <K::Tools as Args>::augment_args(clap::Command::new("kermit"))
            .get_arguments()
            .map(|arg| {
                let flag = arg
                    .get_long()
                    .unwrap_or_else(|| panic!("{}: a tool argument has no long flag", K::KIND))
                    .to_string();
                let variable = arg
                    .get_env()
                    .unwrap_or_else(|| {
                        panic!("{}: --{flag} names no environment variable", K::KIND)
                    })
                    .to_string_lossy()
                    .into_owned();
                (flag, variable)
            })
            .collect()
    }

    fn table(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(flag, variable)| (flag.to_string(), variable.to_string()))
            .collect()
    }

    #[test]
    fn tool_flags_name_their_environment_variables() {
        let watdiv = table(&[
            ("watdiv-bin", "KERMIT_WATDIV_BIN"),
            ("no-bwrap", "KERMIT_NO_BWRAP"),
        ]);
        assert_eq!(tool_env::<Watdiv>(), watdiv);
        assert_eq!(tool_env::<WatdivBasic>(), watdiv);
        assert_eq!(
            tool_env::<Lubm>(),
            table(&[("lubm-jar", "KERMIT_LUBM_JAR")])
        );
        // The kinds with no external tool to override have no tool argument.
        assert_eq!(tool_env::<H2o>(), table(&[]));
        assert_eq!(tool_env::<Snap>(), table(&[]));
        assert_eq!(tool_env::<Job>(), table(&[]));
    }
}
```

- [ ] **Step 2: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds`

Expected: it compiles and both new tests pass, with the kind modules' own tests beside them:

```
test kinds::tests::kinds_agree_across_yaml_cli_and_dispatch ... ok
test kinds::tests::tool_flags_name_their_environment_variables ... ok
```

A compile error naming `Cli`, `kind_name`, a marker or `Tools` means a name of Stories 4 to 8 differs from the contract: stop and report it, do not rename it here.

- [ ] **Step 3: Prove each test can fail**

Break the production code, check each break applied, run, and restore. `kermit/src/kinds/snap.rs` and `kermit/src/kinds/lubm.rs` carry no uncommitted work in this task, so `git checkout` restores them.

```bash
sed -i 's/const KIND: &'"'"'static str = "snap";/const KIND: \&'"'"'static str = "snapx";/' kermit/src/kinds/snap.rs
git diff --numstat -- kermit/src/kinds/snap.rs      # must print: 1  1  kermit/src/kinds/snap.rs
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::tests::kinds_agree
git checkout -- kermit/src/kinds/snap.rs

sed -i 's/"KERMIT_LUBM_JAR"/"KERMIT_LUBM_JARX"/' kermit/src/kinds/lubm.rs
git diff --numstat -- kermit/src/kinds/lubm.rs      # must print a changed line count of at least 1
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::tests::tool_flags
git checkout -- kermit/src/kinds/lubm.rs
```

If `git diff --numstat` prints nothing, the `sed` pattern did not match the file's actual spelling: adjust the pattern to the line `grep -n 'KIND\|KERMIT_LUBM_JAR' kermit/src/kinds/snap.rs kermit/src/kinds/lubm.rs` shows, and do not go on until a break has applied. Expected failures: the first run fails `kinds_agree_across_yaml_cli_and_dispatch` with `the `KIND` constants and the `bench gen` subcommands differ` (and `kind_name` disagreeing with `snap` if the arm reads the constant); the second fails `tool_flags_name_their_environment_variables` with a left/right map showing `KERMIT_LUBM_JARX`. If a test passes under its break, it checks nothing: fix the test before going on. After the restores, `git status --short` shows only `kermit/src/kinds/mod.rs` modified.

- [ ] **Step 4: Run it again**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo fmt --all && cargo test -p kermit --bin kermit kinds'`

Expected: `cargo fmt` rewrites nothing outside `kermit/src/kinds/mod.rs` (check `git status --short`), and the tests pass:

```
test kinds::tests::kinds_agree_across_yaml_cli_and_dispatch ... ok
test kinds::tests::tool_flags_name_their_environment_variables ... ok
```

- [ ] **Step 5: Commit**

```bash
git commit -m "test(kermit): the kinds agree across the YAMLs, the CLI and dispatch, and the tool flags name their variables" -- kermit/src/kinds/mod.rs
```

### Task 11.2: `--force` with a missing tool keeps the drifted cache

**Files:**
- Create: `kermit/tests/cli_gen_kinds.rs`
- Test: `kermit/tests/cli_gen_kinds.rs`

- [ ] **Step 1: Write the failing test**

Create `kermit/tests/cli_gen_kinds.rs`. A workspace under `KERMIT_WORKSPACE` holds one generator YAML; the cache under `XDG_CACHE_HOME` holds a directory for it whose `meta.json` records another spec's hash (so `materialize` classifies it as drift) beside two stand-in data files, one in a subdirectory. Each test first runs without `--force` to prove the cache is read as drift (a `meta.json` that was not would let the `--force` run pass without removing anything), then with `--force` and the tool variable set to `/nonexistent`.

```rust
//! Decision 9 of the generated-benchmark recipe: `materialize` runs a kind's
//! `preflight` before `--force` removes a drifted cache, so a missing tool
//! leaves the cache as it was. A workspace YAML declares the benchmark, and a
//! cache under `XDG_CACHE_HOME` holds a `meta.json` whose `spec_hash` is not
//! the YAML's. `bench run --force` with `KERMIT_LUBM_JAR` (then
//! `KERMIT_WATDIV_BIN`) set to a path that does not exist fails in
//! `preflight`; neither test needs Java or the WatDiv binary.
//!
//! Linux only, as the other tests that set `XDG_CACHE_HOME`.

mod common;

use {
    common::cli::kermit_bin,
    std::{
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
        process::{Command, Output},
    },
    tempfile::TempDir,
};

fn skip_unsupported() -> bool {
    if cfg!(not(target_os = "linux")) {
        eprintln!("skipping cli_gen_kinds test: XDG_CACHE_HOME needs Linux");
        return true;
    }
    false
}

/// A directory's files by path relative to it (`Some(bytes)`), and its
/// subdirectories (`None`).
type Snapshot = BTreeMap<PathBuf, Option<Vec<u8>>>;

fn snapshot(root: &Path) -> Snapshot {
    fn walk(root: &Path, dir: &Path, out: &mut Snapshot) {
        let entries = fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{} is gone or unreadable: {e}", dir.display()));
        for entry in entries {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if path.is_dir() {
                out.insert(relative, None);
                walk(root, &path, out);
            } else {
                out.insert(relative, Some(fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Snapshot::new();
    walk(root, root, &mut out);
    out
}

/// A workspace with `benchmarks/<name>.yml` (a `kind: <kind>` generator at
/// scale 1) and a cache for `<name>` that records a spec hash the YAML does
/// not have.
struct Sandbox {
    workspace: TempDir,
    cache_home: TempDir,
    name: String,
    kind: String,
}

impl Sandbox {
    fn new(name: &str, kind: &str) -> Self {
        let workspace = TempDir::new().unwrap();
        let cache_home = TempDir::new().unwrap();
        let benchmarks = workspace.path().join("benchmarks");
        fs::create_dir_all(&benchmarks).unwrap();
        fs::write(
            benchmarks.join(format!("{name}.yml")),
            format!(
                "name: {name}\ndescription: a drifted generated cache\ngenerator:\n  kind: \
                 {kind}\n  scale: 1\n"
            ),
        )
        .unwrap();
        let sandbox = Self {
            workspace,
            cache_home,
            name: name.to_string(),
            kind: kind.to_string(),
        };
        let cache = sandbox.cache();
        fs::create_dir_all(cache.join("partitions")).unwrap();
        fs::write(
            cache.join("meta.json"),
            format!(
                "{{\"schema_version\": 4, \"kind\": \"{kind}\", \"spec_hash\": \
                 \"a-hash-the-yaml-does-not-have\"}}"
            ),
        )
        .unwrap();
        fs::write(cache.join("dict.parquet"), b"stand-in dictionary bytes").unwrap();
        fs::write(cache.join("partitions/p0.parquet"), b"\x00\x01\x02 stand-in partition").unwrap();
        sandbox
    }

    /// `<XDG_CACHE_HOME>/kermit/benchmarks/<name>`, where `bench run` looks.
    fn cache(&self) -> PathBuf {
        self.cache_home
            .path()
            .join("kermit/benchmarks")
            .join(&self.name)
    }

    /// `bench run <name> -i tree-trie -a leapfrog-triejoin <extra>` with the
    /// tool variable `tool_variable` set to a path that does not exist.
    fn bench_run(&self, tool_variable: &str, extra: &[&str]) -> Output {
        let work = self.workspace.path();
        Command::new(kermit_bin())
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .env("KERMIT_WORKSPACE", work)
            .env("XDG_CACHE_HOME", self.cache_home.path())
            .env("CRITERION_HOME", work.join("criterion"))
            .env_remove("KERMIT_LUBM_JAR")
            .env_remove("KERMIT_WATDIV_BIN")
            .env_remove("KERMIT_NO_BWRAP")
            .env(tool_variable, "/nonexistent")
            .current_dir(work)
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
            .arg(work.join("report.json"))
            .args(["run", &self.name, "-i", "tree-trie", "-a", "leapfrog-triejoin"])
            .args(extra)
            .output()
            .unwrap()
    }

    /// Without `--force` the run refuses the cache as drifted; with it and a
    /// tool that is missing the run fails in `preflight`. Both leave the
    /// cache byte-identical, and the second's message names each of
    /// `mentions`.
    fn assert_force_keeps_the_drifted_cache(&self, tool_variable: &str, mentions: &[&str]) {
        let before = snapshot(&self.cache());
        assert!(
            before.len() >= 4,
            "the fixture cache is meant to hold meta.json, dict.parquet, partitions/ and its file: \
             {before:?}"
        );

        let plain = self.bench_run(tool_variable, &[]);
        let stderr = String::from_utf8_lossy(&plain.stderr).into_owned();
        assert_eq!(plain.status.code(), Some(1), "stderr: {stderr}");
        assert!(
            stderr.contains(&format!("spec drift for benchmark '{}'", self.name)),
            "the fixture cache must read as drift, or the --force run below proves nothing: \
             {stderr}"
        );
        assert_eq!(snapshot(&self.cache()), before, "a refused run changed the cache");

        let forced = self.bench_run(tool_variable, &["--force"]);
        let stderr = String::from_utf8_lossy(&forced.stderr).into_owned();
        assert_eq!(forced.status.code(), Some(1), "stderr: {stderr}");
        for mention in mentions {
            assert!(
                stderr.contains(mention),
                "the {} preflight error should name `{mention}`: {stderr}",
                self.kind
            );
        }
        assert_eq!(
            snapshot(&self.cache()),
            before,
            "`--force` with a missing tool must keep the drifted cache (stderr: {stderr})"
        );
    }
}

#[test]
fn force_with_a_missing_lubm_jar_keeps_the_drifted_cache() {
    if skip_unsupported() {
        return;
    }
    Sandbox::new("lubm-drifted", "lubm")
        .assert_force_keeps_the_drifted_cache("KERMIT_LUBM_JAR", &["KERMIT_LUBM_JAR"]);
}

#[test]
fn force_with_a_missing_watdiv_binary_keeps_the_drifted_cache() {
    if skip_unsupported() {
        return;
    }
    Sandbox::new("watdiv-drifted", "watdiv")
        .assert_force_keeps_the_drifted_cache("KERMIT_WATDIV_BIN", &["--watdiv-bin", "KERMIT_WATDIV_BIN"]);
}
```

- [ ] **Step 2: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_gen_kinds`

Expected, after Stories 4 to 8:

```
test force_with_a_missing_lubm_jar_keeps_the_drifted_cache ... ok
test force_with_a_missing_watdiv_binary_keeps_the_drifted_cache ... ok
```

A failure on `the fixture cache must read as drift` means `meta.json` is not read as drift: check `meta.json`'s three fields against `MetaHeader` (`kermit-rdf/src/generator.rs`). A failure on a missing name in stderr means a preflight message differs from the names contract's "Preflight messages": report it, do not weaken the assertion.

- [ ] **Step 3: Prove the test can fail**

Swap the order of `K::preflight(...)` and `clear()` in `regenerate::<K>` in `kermit/src/materialize.rs`, so the cache is removed before the tool is looked for, which is what `--force` did before Story 4. `materialize.rs` carries no uncommitted work in this task, so `git checkout` restores it.

```bash
grep -n 'preflight\|clear()' kermit/src/materialize.rs
```

Edit the two lines it shows inside `fn regenerate` (the one `K::preflight(` call and the one `clear()` call that follow `tools_from_env`) so `clear()` comes first, then check the break applied and run:

```bash
git diff --numstat -- kermit/src/materialize.rs     # must print a non-zero change
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_gen_kinds
git checkout -- kermit/src/materialize.rs
git diff --numstat -- kermit/src/materialize.rs     # must print nothing
```

Expected under the break: both tests fail, with `` `--force` with a missing tool must keep the drifted cache `` and a `... is gone or unreadable` panic or a snapshot that lacks `meta.json`. If either passes under the break, it checks nothing: fix the test before going on.

- [ ] **Step 4: Run it again**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo fmt --all && cargo test -p kermit --test cli_gen_kinds'`

Expected: `git status --short` shows only the new test file (and Task 11.1's already-committed file nowhere), and:

```
test force_with_a_missing_lubm_jar_keeps_the_drifted_cache ... ok
test force_with_a_missing_watdiv_binary_keeps_the_drifted_cache ... ok
```

- [ ] **Step 5: Commit**

```bash
git add -N kermit/tests/cli_gen_kinds.rs
git commit -m "test(kermit): --force with a missing tool keeps a drifted generated cache" -- kermit/tests/cli_gen_kinds.rs
```

## Story 12: The recipe and the documentation

- **Developer:** intermediate-dev
- **Files:** `CLAUDE.md`, `benchmarks/README.md`, `docs/benchmarks/README.md`, `docs/benchmarks/WATDIV.md`, `docs/benchmarks/LUBM.md`, `docs/benchmarks/H2O.md`, `docs/benchmarks/SNAP.md`, `docs/specs/benchmarking-architecture.md`, `USAGE.md`, `ARCHITECTURE.md`, `README.md`, `kermit-rdf/README.md`
- **Interfaces:** documents every name of Stories 1–11
- **Verify:** `bash -c 'grep -q "^### Adding a generated benchmark" CLAUDE.md && grep -q "^### Adding a static benchmark" CLAUDE.md && ! grep -n "generator-driven RDF" docs/benchmarks/README.md'`
- **Review:** light (docs only; checked against the spec's recipe)

Writes the recipe into CLAUDE.md's "Extending the System": "Adding a new benchmark" becomes "Adding a static benchmark" (today's YAML text) and "Adding a generated benchmark" (the spec's steps 0-9). It also adds the Build Commands lines for `bench gen watdiv-basic` and `bench gen lubm --queries`, the kind layer in the `kermit` architecture entry, and rewrites the declarative-generator gotcha to name `kermit/src/kinds/` instead of `materialize.rs`'s per-kind functions. It then makes every edit of the spec's "Documentation" section in `benchmarks/README.md`, `docs/benchmarks/README.md`, `docs/benchmarks/WATDIV.md`, `docs/benchmarks/LUBM.md` and `docs/specs/benchmarking-architecture.md`. Docs only: no code, no test and no landmine marker is touched, and the story gates are unaffected. A "test" step here is a `grep` check, run before the edit (it fails) and after it (it passes). The names it documents (`BenchmarkKind`, `gen::<K>`, `regenerate::<K>`, `kind_name`, `assert_every_cell_answers_expected`, `NoTools`, `WatdivTools`, `LubmTools`) are the names contract's, so a name that Stories 4-9 spell otherwise is a finding to report, not one to fix here. Task 12.2 also rewrites CLAUDE.md's JOB-generation gotcha, which cites `run_gen_job`, deleted by Story 6. Task 12.7 rewrites the old summary line quoted in `docs/benchmarks/H2O.md` and `docs/benchmarks/SNAP.md` to the driver's `[gen <kind>] wrote <dir> (<summary>)`, and updates their Tests-table rows for the tests Stories 3-5 delete or move. Task 12.8 updates `USAGE.md`, `ARCHITECTURE.md` and `README.md`.

### Task 12.1: CLAUDE.md, the recipe

**Files:**
- Modify: `CLAUDE.md:328-330`

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -q "^### Adding a static benchmark" CLAUDE.md && grep -q "^### Adding a generated benchmark" CLAUDE.md && grep -q "assert_every_cell_answers_expected" CLAUDE.md'
```

- [ ] **Step 2: Run it to see it fail**

Run the command from Step 1 in the worktree root. It prints nothing and exits 1 (CLAUDE.md has `### Adding a new benchmark`, and neither new heading).

- [ ] **Step 3: Implement**

In `CLAUDE.md`, replace this block (the whole "Adding a new benchmark" subsection, lines 328-330):

```text
### Adding a new benchmark

Add a YAML file in `benchmarks/`. For static benchmarks: declare `relations` (with download URLs) and Datalog `queries` (see `benchmarks/triangle.yml`). For declarative generators: declare a `generator: { kind: watdiv|lubm|snap|h2o|job, ... }` block (`scale` is per-kind: `watdiv`, `lubm` and `h2o` require it, `h2o` at least 10000000, and `snap` and `job` have none; `job` takes `template: N`) — `bench run <name>` will materialise the data on demand via `kermit-rdf` (`kermit-generate` for `snap`, `h2o` and `job`) (see `benchmarks/README.md` and `kermit/src/materialize.rs::materialize`).
```

with:

```text
### Adding a static benchmark

Add a YAML file in `benchmarks/`: declare `relations` (with download URLs) and Datalog `queries` (see `benchmarks/triangle.yml` and the schema in `benchmarks/README.md`). A benchmark whose relations a generator writes is a generated benchmark, below: its YAML carries a `generator:` block instead of `relations` and `queries`.

### Adding a generated benchmark

A generated benchmark declares a `generator:` block in a `benchmarks/<name>.yml`, and `bench run <name>` materialises its data on demand (`kermit/src/materialize.rs`); `bench gen <kind>` writes the same cache imperatively. Each of the six kinds (`watdiv`, `watdiv-basic`, `lubm`, `snap`, `h2o`, `job`) has one spec struct in `kermit-bench` (`kermit-bench/src/definition.rs`), which is both its YAML block and its `bench gen` flag set, and one `BenchmarkKind` impl in `kermit/src/kinds/` that `bench gen` and `materialize` share (design: `docs/specs/2026-11-10-generated-benchmark-recipe-design.md`). Follow the steps in order; the compiler or a test names a missed site.

0. **Classify.** Relations downloaded or committed: a static benchmark, a YAML file alone. A generator that writes its relations itself: `kermit-generate`. A generator that runs an external RDF tool and partitions its N-Triples: `kermit-rdf`, which never gains a `kermit-ds` dependency.
1. **Spec.** `<Kind>Spec` in `kermit-bench/src/definition.rs`: a `GeneratorSpec` variant and a `From`, serde defaults, `validate`, clap attributes behind the `clap` feature (the binary enables it; `kermit-bench` must still build without it), value enums deriving `ValueEnum`. Every clap default equals its serde default, and a flag keeps the spelling of its YAML key. Add its committed YAMLs and its omitted-defaults form to `kermit-bench/tests/spec_hashes.rs`, so no spec hash moves.
2. **Generator.** `kermit-generate/src/<kind>/` implementing `kermit_generate::Generator`, with `pub mod <kind>;` in `lib.rs` and its own dependencies in `kermit-generate/Cargo.toml`; or a `kermit_rdf::generator::Generator` over `process_artifacts`.
3. **Answer counts.** Every query's `expected` comes from code that shares nothing with the joins: a counting module (SNAP's `counts.rs`), a bitmap (H2O), an independent system (JOB's DuckDB `COUNT(*)`) or a published reference (LUBM(1, 0)). A kind without one says why in its doc (WatDiv).
4. **Reproducibility.** The output is a pure function of the spec: no dependence on the clock, thread order or hash-map order; random numbers from an in-repo generator (`rand`'s values change between versions); downloads through `kermit_bench::cache::download_verified` with a pinned SHA-256; external queries with a pinned row order (`ORDER BY`); golden digests of a small plan as the pin.
5. **Kind.** `kermit/src/kinds/<kind>.rs`: a marker type and its `BenchmarkKind` impl (`KIND`, `Spec`, `Tools`, `Ready`, `bench_name`, `preflight`, `generate`; `NoTools` for a kind with no external tool; `preflight` creates and deletes no file), re-exported from `kinds/mod.rs`, then one line each in `GenSubcommand` (the spec, the tools and `GenTarget`, flattened), `bench::gen::run` (`gen::<K>`), `materialize::dispatch` (`regenerate::<K>`), `materialize::kind_name` and `validate_generator`. The compiler and `kinds_agree_across_yaml_cli_and_dispatch` name a missed site.
6. **YAML.** At least one committed `benchmarks/<name>.yml` with a `generator:` block.
7. **Tests.** `kermit-generate/tests/<kind>.rs` (what `run` leaves: files, `benchmark.yml`, `meta.json`; golden digests); `kermit/tests/<kind>_generate.rs` (a small fixture generated into `bench_dir(…)`, then `assert_every_cell_answers_expected`, which runs `bench probe -i all -a all` under every optimiser and requires every query verified against its `expected` on every cell); `kermit/tests/cli_<kind>_gen.rs` (`XDG_CACHE_HOME`, `KERMIT_WORKSPACE`, `CRITERION_HOME`, a loopback HTTP server for downloads). A test that needs an external tool skips with a stderr line when it is absent, and the doc's Tests table says so.
8. **Afterwards.** When the output changes for an unchanged spec, bump `META_SCHEMA_VERSION` and add the kind's floor to `OUTDATED_BEFORE`, so old caches show as `stale` instead of passing as hits.
9. **Docs.** `docs/benchmarks/<NAME>.md` in the layout `docs/benchmarks/README.md` defines; its index entry and a comparison-matrix column with every row filled; the kind's field table in `benchmarks/README.md`; in CLAUDE.md, a `bench gen <kind>` line in Build Commands, an entry in Benchmark Reference Docs, and the kind lists (the `kermit-generate` architecture entry, the declarative-generator gotcha).

Do **not** change other kinds' generators while adding one (Priorities item 6).
```

- [ ] **Step 4: Run it to see it pass**

Re-run the Step 1 command. It prints nothing and exits 0. Then run `grep -c "^### Adding a new benchmark" CLAUDE.md`, which prints `0`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(claude): split the benchmark recipe into static and generated, with the kind layer's steps" -- CLAUDE.md
```

### Task 12.2: CLAUDE.md, Build Commands, the architecture entry and the gotcha

**Files:**
- Modify: `CLAUDE.md:58`
- Modify: `CLAUDE.md:154-155`
- Modify: `CLAUDE.md:171-172`
- Modify: `CLAUDE.md` (the "Declarative generator YAMLs" gotcha, three spots)
- Modify: `CLAUDE.md:409` (the "JOB generation" gotcha, one spot)

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -q "bench gen watdiv-basic --scale" CLAUDE.md && grep -q "bench gen lubm --scale 1 --queries" CLAUDE.md && grep -q "gen \[watdiv|watdiv-basic|lubm|snap|h2o|job\]" CLAUDE.md && grep -q "kermit/src/kinds/" CLAUDE.md && grep -q "regenerate::<K>" CLAUDE.md && ! grep -q "kind: watdiv|lubm|snap|h2o|job" CLAUDE.md && ! grep -q "run_gen_job" CLAUDE.md'
```

- [ ] **Step 2: Run it to see it fail**

Run it in the worktree root. It prints nothing and exits 1 (the Build Commands lines are absent).

- [ ] **Step 3: Implement**

Five edits to `CLAUDE.md`.

(a) Build Commands: after the `bench gen lubm` line,

```text
cargo run -- bench gen lubm --scale 1 --tag dev                    # Generate LUBM benchmark on the fly (imperative)
```

insert two lines (the first line is quoted only as the anchor, and stays):

```text
cargo run -- bench gen lubm --scale 1 --queries q2,q9 --tag dev    # Generate LUBM with a subset of its 14 queries (comma-delimited; an unknown name is an error)
cargo run -- bench gen watdiv-basic --scale 100 --tag dev          # Generate the WatDiv Basic Testing workload on the fly (20 fixed templates, no stress flags; named watdiv-basic-{scale}-{tag})
```

(b) The `kermit` architecture entry, subcommand list. Replace

```text
                  gen [watdiv|lubm|snap|h2o|job]).
```

with

```text
                  gen [watdiv|watdiv-basic|lubm|snap|h2o|job]).
```

(c) The same entry, its end. Replace

```text
                  default; `bench/engine.rs` wraps an engine as a `Cell` beside the four
                  structure cells (`--engine`).
```

with

```text
                  default; `bench/engine.rs` wraps an engine as a `Cell` beside the four
                  structure cells (`--engine`).
                  `kermit/src/kinds/` is the kind layer of the generated benchmarks (spec
                  `docs/specs/2026-11-10-generated-benchmark-recipe-design.md`): the
                  `BenchmarkKind` trait (`KIND`, `Spec`, `Tools`, `Ready`, `bench_name`,
                  `preflight`, `generate`) has one impl per kind (`H2o`, `Snap`, `Job`,
                  `Lubm`, `Watdiv`, `WatdivBasic`, one file each, `watdiv.rs` holding both
                  WatDiv ones), and two generic drivers run it: `bench::gen::gen::<K>` for
                  `bench gen` and `materialize::regenerate::<K>` for `bench run`'s
                  regeneration, so a kind's naming, tool lookup (`NoTools`, `WatdivTools`,
                  `LubmTools`: a flag with an environment fallback) and generation are
                  written once. Each kind's spec struct (`WatdivSpec`, `WatdivBasicSpec`,
                  `LubmSpec`, `SnapSpec`, `H2oSpec`, `JobSpec`, wrapped by `GeneratorSpec`
                  in kermit-bench) is both its YAML block and its `bench gen` flag set
                  (`clap::Args` behind kermit-bench's `clap` feature, which only this crate
                  enables). `kermit/tests/common/generated.rs` runs every generated
                  benchmark that has `expected` counts on every cell under every optimiser
                  (`assert_every_cell_answers_expected`).
```

(d) The "Declarative generator YAMLs" gotcha, three replacements inside it. First,

```text
`generator: { kind: watdiv|lubm|snap|h2o|job, ... }` instead of `relations`/`queries` (`scale` is per-kind: `watdiv`, `lubm` and `h2o` require it, `snap` and `job` have none, and `job` takes `template: N`)
```

becomes

```text
`generator: { kind: watdiv|watdiv-basic|lubm|snap|h2o|job, ... }` instead of `relations`/`queries` (`scale` is per-kind: `watdiv`, `watdiv-basic`, `lubm` and `h2o` require it, `snap` and `job` have none, and `job` takes `template: N`)
```

Second,

```text
or invokes the underlying `kermit-rdf` pipeline (`kermit-generate` for `snap`, `h2o` and `job`). **Spec drift never auto-regenerates**
```

becomes

```text
or regenerates through the kind layer: `kermit/src/kinds/` holds one `BenchmarkKind` impl per kind, which `materialize::dispatch` reaches through `regenerate::<K>` and `bench gen` through `gen::<K>`, so both paths run the same naming, tool lookup and generation (the `kermit-rdf` pipeline, or `kermit-generate` for `snap`, `h2o` and `job`). A kind's `preflight` runs before `--force` removes a drifted or outdated cache, so a missing tool (`KERMIT_LUBM_JAR`, `KERMIT_WATDIV_BIN`, DuckDB) fails with the old cache still in place. **Spec drift never auto-regenerates**
```

Third,

```text
The imperative `bench gen watdiv|lubm` CLIs are unchanged: they keep their CLI-flag-only surface, do not accept YAML names, and write into the same cache layout.
```

becomes

```text
The imperative `bench gen <kind>` CLIs keep their CLI-flag-only surface, do not accept YAML names, and write into the same cache layout; a kind's spec struct in `kermit-bench` is both its YAML block and its flag set, so a flag and the YAML key it mirrors cannot drift apart, and `--tag` is what `meta.json` records where the YAML path records the benchmark name. `KERMIT_NO_BWRAP` is a boolean on both paths (clap's `FalseyValueParser`: unset, `0`, `false`, `no`, `off` or empty keep bwrap, anything else disables it, as `--no-bwrap` does).
```

(e) The "JOB generation" gotcha, its first sentence. Replace

```text
`bench gen job --template N --tag STR` (`run_gen_job` in `kermit/src/bench/gen.rs`), or `bench run job-N` on a committed `benchmarks/job-N.yml`, shells out to DuckDB
```

with

```text
`bench gen job --template N --tag STR` (`bench::gen::gen::<Job>` over `kermit/src/kinds/job.rs`, whose `preflight` is the DuckDB lookup), or `bench run job-N` on a committed `benchmarks/job-N.yml` (`materialize::regenerate::<Job>` over the same impl), shells out to DuckDB
```

- [ ] **Step 4: Run it to see it pass**

Re-run the Step 1 command. It prints nothing and exits 0.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(claude): bench gen lines, the kind layer and the generator gotcha" -- CLAUDE.md
```

### Task 12.3: `benchmarks/README.md`

**Files:**
- Modify: `benchmarks/README.md:255-262`
- Modify: `benchmarks/README.md:73` (the `watdiv-basic` paragraph)

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -q "Adding a generated benchmark" benchmarks/README.md && grep -q "KERMIT_NO_BWRAP" benchmarks/README.md'
```

- [ ] **Step 2: Run it to see it fail**

Run it in the worktree root. It prints nothing and exits 1.

- [ ] **Step 3: Implement**

(a) After the `watdiv-basic` paragraph, which reads

```text
When `kind: watdiv-basic`, the generator runs the WatDiv Basic Testing workload — the 20 canonical L/S/F/C query templates (`kermit_rdf::pipeline::run_basic_pipeline`). The templates are fixed, so there is no `stress` block; `scale` is the only field. See `benchmarks/watdiv-basic.yml`.
```

insert a paragraph (the quoted paragraph stays):

```text
Both WatDiv kinds run the vendored binary inside a `bwrap` sandbox (see [`docs/benchmarks/WATDIV.md`](../docs/benchmarks/WATDIV.md)). The sandbox is skipped by `--no-bwrap` on `bench gen watdiv` and `bench gen watdiv-basic`, and by the environment variable `KERMIT_NO_BWRAP` on both paths (`bench gen` and `bench run`): unset, `0`, `false`, `no`, `off` or empty keep it, anything else skips it. `KERMIT_WATDIV_BIN` names the binary on both paths too, and `KERMIT_LUBM_JAR` names LUBM's jar.
```

(b) Replace the section

```text
## Adding a new benchmark

1. Create `benchmarks/<name>.yml` with the schema above.
2. Run `cargo run -- bench list` to confirm discovery.
3. Run `cargo run -- bench fetch <name>` to pre-download the relations.
4. Run `cargo run -- bench run <name>` to execute the benchmark.
```

with

```text
## Adding a new benchmark

A static benchmark:

1. Create `benchmarks/<name>.yml` with the schema above.
2. Run `cargo run -- bench list` to confirm discovery.
3. Run `cargo run -- bench fetch <name>` to pre-download the relations.
4. Run `cargo run -- bench run <name>` to execute the benchmark.

A new generator kind is a different job (a spec struct, a generator, a `BenchmarkKind` impl, tests and docs): follow "Adding a generated benchmark" in `CLAUDE.md`. A YAML file for an existing kind needs only steps 1, 2 and 4: `bench run <name>` materialises its data on first use (`bench fetch` has no relations to download for it).
```

The line that follows (`Because \`load_all_benchmarks\` sorts entries by filename, …`) is unchanged.

- [ ] **Step 4: Run it to see it pass**

Re-run the Step 1 command. It prints nothing and exits 0.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): link the generated-benchmark recipe and state KERMIT_NO_BWRAP" -- benchmarks/README.md
```

### Task 12.4: `docs/benchmarks/README.md`

**Files:**
- Modify: `docs/benchmarks/README.md:3-4`
- Modify: `docs/benchmarks/README.md:62-64`
- Modify: `docs/benchmarks/README.md:72`
- Modify: `docs/benchmarks/README.md:122-130`

- [ ] **Step 1: Write the failing check**

```bash
bash -c '! grep -n "generator-driven RDF" docs/benchmarks/README.md && grep -q "kermit-generate. stages" docs/benchmarks/README.md && grep -q "Adding a generated benchmark" docs/benchmarks/README.md'
```

- [ ] **Step 2: Run it to see it fail**

Run it in the worktree root. It prints the two `generator-driven RDF` lines (3 and 63) and exits 1.

- [ ] **Step 3: Implement**

(a) Line 3. Replace

```text
This directory contains reference docs for Kermit's generator-driven RDF
benchmarks.
```

with

```text
This directory contains reference docs for Kermit's generator-driven
benchmarks.
```

(b) Lines 62-64. Replace

```text
serves two purposes: it makes the docs uniform enough to skim quickly, and
it gives contributors a checklist when adding a new generator-driven RDF
benchmark.
```

with

```text
serves two purposes: it makes the docs uniform enough to skim quickly, and
it gives contributors a checklist when adding a new generator-driven
benchmark.
```

(c) The `## Pipeline` row of the required-sections table. Replace

```text
| 3 | `## Pipeline` | ASCII diagram: generator on the left, kermit-rdf stages on the right, arrows down. 1–2 sentences flagging pipeline-specific quirks. |
```

with

```text
| 3 | `## Pipeline` | ASCII diagram: generator on the left, `kermit-rdf` or `kermit-generate` stages on the right, arrows down. 1–2 sentences flagging pipeline-specific quirks. |
```

(d) The "Adding a new benchmark" steps at the end of the file. Replace

```text
### Adding a new benchmark

1. Add a row to the [comparison matrix](#cross-benchmark-comparison) above.
   Adding new dimensions (rows) requires filling them in for *every* existing
   benchmark in the same change.
2. Add an entry to the [Index](#index) above.
3. Create `docs/benchmarks/<NAME>.md` following the schema. Required sections
   in canonical order; applicable-when-relevant sections only when their
   triggers apply. Use the existing LUBM and WatDiv docs as worked examples.
```

with

```text
### Adding a new benchmark

This is step 9 ("Docs") of "Adding a generated benchmark" in `CLAUDE.md`, whose
steps 0-8 build the spec, the generator, the kind and the tests. A new kind
changes these documents, in the same change as its code:

1. Create `docs/benchmarks/<NAME>.md` following the schema. Required sections
   in canonical order; applicable-when-relevant sections only when their
   triggers apply. Use the existing LUBM and WatDiv docs as worked examples.
2. Add an entry to the [Index](#index) above.
3. Add a column to the [comparison matrix](#cross-benchmark-comparison) above,
   with every row filled in. Adding new dimensions (rows) requires filling
   them in for *every* existing benchmark in the same change.
4. Add the kind's field table to `benchmarks/README.md`.
5. In `CLAUDE.md`, add a `bench gen <kind>` line to Build Commands, an entry to
   Benchmark Reference Docs, and the kind to the kind lists (the
   `kermit-generate` architecture entry, the declarative-generator gotcha).
```

- [ ] **Step 4: Run it to see it pass**

Re-run the Step 1 command. It prints nothing and exits 0.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): the doc layout covers kermit-generate kinds, and its checklist is the recipe's step 9" -- docs/benchmarks/README.md
```

### Task 12.5: `docs/benchmarks/WATDIV.md` and `docs/benchmarks/LUBM.md`

**Files:**
- Modify: `docs/benchmarks/WATDIV.md:101-130` (the usage block, the flag table, a `watdiv-basic` subsection)
- Modify: `docs/benchmarks/WATDIV.md:365-368` (the Sandboxing paragraph)
- Modify: `docs/benchmarks/LUBM.md:19-37` (the usage block and the flag table)

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -q "bench gen watdiv-basic" docs/benchmarks/WATDIV.md && grep -q "KERMIT_NO_BWRAP" docs/benchmarks/WATDIV.md && grep -q -- "--queries" docs/benchmarks/LUBM.md'
```

- [ ] **Step 2: Run it to see it fail**

Run it in the worktree root. It prints nothing and exits 1.

- [ ] **Step 3: Implement**

(a) `docs/benchmarks/WATDIV.md`, the usage block. Replace

```text
    [--output-dir PATH] \
    [--no-bwrap]
```

with (the anchor is these two lines in the first `bash` block under "On-the-fly generation"; the preceding lines stay)

```text
    [--output-dir PATH] \
    [--no-bwrap | env KERMIT_NO_BWRAP]
```

(b) The flag table row. Replace

```text
| `--no-bwrap` | false | Skip the bubblewrap sandbox; requires host `/usr/share/dict/words` |
```

with

```text
| `--no-bwrap` | false | Skip the bubblewrap sandbox; requires host `/usr/share/dict/words`; also reads `KERMIT_NO_BWRAP` (unset, `0`, `false`, `no`, `off` or empty keep the sandbox; anything else skips it) |
```

(c) The `watdiv-basic` command. Replace

```text
End-to-end runtime is dominated by query generation; SF=100 with default
stress params completes in roughly 30 s on a developer laptop.
```

with (the quoted paragraph stays, and the new text follows it)

```text
End-to-end runtime is dominated by query generation; SF=100 with default
stress params completes in roughly 30 s on a developer laptop.

`kermit bench gen watdiv-basic --scale N --tag STR` does the same for the Basic
Testing workload, the 20 fixed L/S/F/C templates of `benchmarks/watdiv-basic.yml`,
and writes `watdiv-basic-{N}-{tag}`. It takes `--scale` (≥ 1), `--tag`,
`--watdiv-bin` (also `KERMIT_WATDIV_BIN`), `--output-dir` and `--no-bwrap` (also
`KERMIT_NO_BWRAP`), with the meanings above, and none of the four stress flags:
the templates are fixed.
```

(d) The Sandboxing paragraph. Replace

```text
`--no-bwrap` skips the sandbox entirely and requires the host to provide
`/usr/share/dict/words` directly. Useful in tightly-sandboxed CI runners
```

with

```text
`--no-bwrap` skips the sandbox entirely and requires the host to provide
`/usr/share/dict/words` directly; `KERMIT_NO_BWRAP` does the same on both
paths (`bench gen` and the regeneration `bench run` starts), as a boolean
(unset, `0`, `false`, `no`, `off` or empty keep the sandbox). Useful in tightly-sandboxed CI runners
```

(e) `docs/benchmarks/LUBM.md`, the usage block. Replace

```text
    [--lubm-jar PATH | env KERMIT_LUBM_JAR] \
    [--ontology URL] \
    [--output-dir PATH]
```

with

```text
    [--lubm-jar PATH | env KERMIT_LUBM_JAR] \
    [--ontology URL] \
    [--queries q1,q2,...] \
    [--output-dir PATH]
```

(f) The flag table. Replace

```text
| `--ontology` | canonical Univ-Bench URL | Base IRI for generated entity URIs |
```

with

```text
| `--ontology` | canonical Univ-Bench URL | Base IRI for generated entity URIs |
| `--queries` | all 14 | Comma-separated subset to emit (`q2,q9`), the YAML `queries:` key; an unknown or repeated name is refused before anything runs (`lubm generator query 'q99' is not one of q1..q14`) |
```

- [ ] **Step 4: Run it to see it pass**

Re-run the Step 1 command. It prints nothing and exits 0.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): watdiv-basic's gen command, KERMIT_NO_BWRAP and lubm's --queries" -- docs/benchmarks/WATDIV.md docs/benchmarks/LUBM.md
```

### Task 12.6: `docs/specs/benchmarking-architecture.md`

**Files:**
- Modify: `docs/specs/benchmarking-architecture.md:24-25`
- Modify: `docs/specs/benchmarking-architecture.md:35`
- Modify: `docs/specs/benchmarking-architecture.md:176-179`

- [ ] **Step 1: Write the failing check**

```bash
bash -c '! grep -q "generator-driven (watdiv/lubm)" docs/specs/benchmarking-architecture.md && ! grep -q "bench gen \[watdiv|lubm\]" docs/specs/benchmarking-architecture.md && grep -q "kind layer" docs/specs/benchmarking-architecture.md'
```

- [ ] **Step 2: Run it to see it fail**

Run it in the worktree root. It prints nothing and exits 1.

- [ ] **Step 3: Implement**

(a) The `bench gen` bullet. Replace

```text
- **`bench gen [watdiv|lubm]`** — Generate a fresh benchmark on the fly
  (materialises generator-driven data via `kermit-rdf`).
```

with

```text
- **`bench gen [watdiv|watdiv-basic|lubm|snap|h2o|job]`** — Generate a fresh
  benchmark on the fly (materialises generator-driven data through the kind
  layer, `kermit/src/kinds/`: `kermit-rdf` for the RDF kinds, `kermit-generate`
  for `snap`, `h2o` and `job`).
```

(b) The diagram line. Replace

```text
kermit bench gen [watdiv|lubm]  Materialise a generator benchmark (CLI)
```

with

```text
kermit bench gen <kind>     Materialise a generator benchmark (CLI): watdiv, watdiv-basic, lubm, snap, h2o, job
```

(c) Flow step 2 of `bench run`. Replace

```text
2. Materialise each workload via `materialize::materialize` — for
   generator-driven (watdiv/lubm) benchmarks this generates the data on
   demand and enforces spec-hash drift detection (erroring unless
   `--force`); static workloads pass through unchanged.
```

with

```text
2. Materialise each workload via `materialize::materialize` — for
   generator-driven benchmarks (every generator kind: watdiv, watdiv-basic,
   lubm, snap, h2o, job) this generates the data on demand, through the same
   `BenchmarkKind` impl in the kind layer that `bench gen` runs, and enforces
   spec-hash drift detection (erroring unless `--force`; the kind's tool
   check runs before `--force` removes a drifted cache); static workloads
   pass through unchanged.
```

- [ ] **Step 4: Run it to see it pass**

Re-run the Step 1 command. It prints nothing and exits 0. Then run the story's Verify command:
`bash -c 'grep -q "^### Adding a generated benchmark" CLAUDE.md && grep -q "^### Adding a static benchmark" CLAUDE.md && ! grep -n "generator-driven RDF" docs/benchmarks/README.md'`. It prints nothing and exits 0.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(specs): the benchmarking architecture names every generator kind and the kind layer" -- docs/specs/benchmarking-architecture.md
```

### Task 12.7: `docs/benchmarks/H2O.md` and `docs/benchmarks/SNAP.md`, the summary line and the Tests tables

Story 4 and Story 5 make `bench gen h2o` and `bench gen snap` print the driver's summary line `[gen <kind>] wrote <dir> (<summary>)`; the two docs still quote the old line.

**Files:**
- Modify: `docs/benchmarks/H2O.md:30-31`
- Modify: `docs/benchmarks/SNAP.md:28-29`
- Modify: `docs/benchmarks/H2O.md:340` (the Tests-table row for `kermit/src/bench/gen.rs`)
- Modify: `docs/benchmarks/SNAP.md:293` (the Tests-table row for `kermit/src/bench/gen.rs`)
- Modify: `docs/benchmarks/SNAP.md:294` (the Tests-table row for `kermit/src/materialize.rs`)

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -q "\[gen h2o\] wrote" docs/benchmarks/H2O.md && grep -q "\[gen snap\] wrote" docs/benchmarks/SNAP.md && ! grep -n "benchmark written to" docs/benchmarks/H2O.md docs/benchmarks/SNAP.md && ! grep -n "h2o_clap_names_match_the_spec_names\|h2o_bench_name_is_scale_and_tag" docs/benchmarks/H2O.md && ! grep -n "snap_clap_names_match_the_spec_names\|snap_bench_name_follows_the_graph_or_the_url_stem\|run_snap_without_a_source_is_an_error" docs/benchmarks/SNAP.md && grep -q "preflight_without_a_source_is_an_error" docs/benchmarks/SNAP.md'
```

- [ ] **Step 2: Run it to see it fail**

Run it in the worktree root. It prints nothing and exits 1.

- [ ] **Step 3: Implement**

(a) `docs/benchmarks/H2O.md`. Replace

```text
Writes `~/.cache/kermit/benchmarks/h2o-<N>-<tag>/` and prints
`h2o benchmark written to <dir>` on stderr. Run it with the unmodified `kermit bench run`:
```

with

```text
Writes `~/.cache/kermit/benchmarks/h2o-<N>-<tag>/` and prints
`[gen h2o] wrote <dir> (relations=…, queries=…)` on stderr. Run it with the unmodified `kermit bench run`:
```

(b) `docs/benchmarks/SNAP.md`. Replace

```text
`~/.cache/kermit/benchmarks/snap-<name>-<tag>/`, and prints
`snap benchmark written to <dir>`. Run it with the unmodified `kermit bench run`:
```

with

```text
`~/.cache/kermit/benchmarks/snap-<name>-<tag>/`, and prints
`[gen snap] wrote <dir> (relations=…, queries=…)`. Run it with the unmodified `kermit bench run`:
```

(c) `docs/benchmarks/H2O.md`, the Tests table. Story 3 deletes `h2o_clap_names_match_the_spec_names` (the clap names are pinned once, for every value enum, by `kermit-bench`'s `value_enum_names_are_the_spec_names`, which runs under `--features clap`) and Story 4 moves `h2o_bench_name_is_scale_and_tag` to `kinds/h2o.rs` as `bench_name_is_scale_and_tag`. Replace the row

```text
| `kermit/src/bench/gen.rs` (`h2o_clap_names_match_the_spec_names`, `h2o_flags_default_and_enforce_the_floor`, `h2o_bench_name_is_scale_and_tag`) | The CLI's order names equal the spec's serde names; `--seed` and `--order` default as documented and `--scale` enforces the floor; the benchmark name is `h2o-<scale>-<tag>` | always |
```

with

```text
| `kermit-bench/src/definition.rs` (`clap_tests::value_enum_names_are_the_spec_names`) | The CLI's order names (and SNAP's graph and query names) equal the spec's serde names | always; runs under `--features clap`, which the workspace `cargo test` turns on (the binary enables it); `cargo test -p kermit-bench` alone does not |
| `kermit/src/bench/gen.rs` (`h2o_flags_default_and_enforce_the_floor`) | `--seed` and `--order` default as documented and `--scale` enforces the floor | always |
| `kermit/src/kinds/h2o.rs` (`bench_name_is_scale_and_tag`) | The benchmark name is `h2o-<scale>-<tag>` | always |
```

(d) `docs/benchmarks/SNAP.md`, the Tests table. Story 3 deletes `snap_clap_names_match_the_spec_names` (see (c)) and Story 5 moves `snap_bench_name_follows_the_graph_or_the_url_stem` to `kinds/snap.rs` as `bench_name_follows_the_graph_or_the_url_stem`. Replace the row

```text
| `kermit/src/bench/gen.rs` (`snap_clap_names_match_the_spec_names`, `snap_flags_conflict_and_require_as_documented`, `snap_bench_name_follows_the_graph_or_the_url_stem`) | The CLI's value names equal the spec's serde names; `--graph` and `--url`/`--sha256` conflict and require as documented; the benchmark name follows the graph or the URL's stem | always |
```

with

```text
| `kermit-bench/src/definition.rs` (`clap_tests::value_enum_names_are_the_spec_names`) | The CLI's value names equal the spec's serde names | always; runs under `--features clap`, which the workspace `cargo test` turns on (the binary enables it); `cargo test -p kermit-bench` alone does not |
| `kermit/src/bench/gen.rs` (`snap_flags_conflict_and_require_as_documented`) | `--graph` and `--url`/`--sha256` conflict and require as documented | always |
| `kermit/src/kinds/snap.rs` (`bench_name_follows_the_graph_or_the_url_stem`) | The benchmark name follows the graph or the URL's stem | always |
```

(e) `docs/benchmarks/SNAP.md`, the next Tests-table row. Story 5 deletes `run_snap_without_a_source_is_an_error` from `kermit/src/materialize.rs`; its check is now `preflight_without_a_source_is_an_error` in `kermit/src/kinds/snap.rs`. Replace the row

```text
| `kermit/src/materialize.rs` (`run_snap_without_a_source_is_an_error`, `generator_failure_keeps_the_context_chain`) | A `snap` spec with neither source fails cleanly; a generator's `anyhow` context chain reaches the error message | always |
```

with

```text
| `kermit/src/kinds/snap.rs` (`preflight_without_a_source_is_an_error`) | A `snap` spec with neither source fails cleanly in `preflight` | always |
| `kermit/src/materialize.rs` (`generator_failure_keeps_the_context_chain`) | A generator's `anyhow` context chain reaches the error message | always |
```

- [ ] **Step 4: Run it to see it pass**

Re-run the Step 1 command. It prints nothing and exits 0.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): h2o and snap quote the driver's summary line and the tests' new homes" -- docs/benchmarks/H2O.md docs/benchmarks/SNAP.md
```

### Task 12.8: `USAGE.md`, `ARCHITECTURE.md` and `README.md`

**Files:**
- Modify: `USAGE.md:402-405` (the generator-YAML paragraph)
- Modify: `USAGE.md:439-497` (the `bench gen watdiv` and `bench gen lubm` sections, and a new `bench gen watdiv-basic` section)
- Modify: `ARCHITECTURE.md:426` (the generator-driven kind list: add `watdiv-basic`, the `kermit-rdf` pipelines being `watdiv`, `watdiv-basic` and `lubm`)
- Modify: `ARCHITECTURE.md:449`
- Modify: `ARCHITECTURE.md:492`
- Modify: `README.md:94`
- Modify: `USAGE.md:443-445` and `USAGE.md:471` (the unenforced "`--tag` must contain a non-numeric character" rule: replace with what `bench gen` enforces, that a tag making the name of a workspace benchmark is refused)
- Modify: `kermit-rdf/README.md:5` (`bench gen watdiv|lubm` becomes `bench gen watdiv|watdiv-basic|lubm`, dispatched through `kermit/src/kinds/` rather than `kermit/src/materialize.rs`)

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -q "bench gen watdiv-basic" USAGE.md && grep -q "KERMIT_NO_BWRAP" USAGE.md && grep -q -- "--queries" USAGE.md && ! grep -q "bench gen watdiv|lubm" USAGE.md && grep -q "watdiv-basic" ARCHITECTURE.md && grep -q "kermit/src/kinds/" ARCHITECTURE.md && grep -q "bench gen watdiv-basic" README.md'
```

- [ ] **Step 2: Run it to see it fail**

Run it in the worktree root. It prints nothing and exits 1.

- [ ] **Step 3: Implement**

(a) `USAGE.md`, the generator-YAML paragraph (lines 402-405). Replace

```text
`~/.cache/kermit/benchmarks/watdiv-100/`, and either reuses the cached
data on a `spec_hash` match or invokes the underlying `kermit-rdf`
pipeline (the same one `bench gen watdiv|lubm` uses) on first run.
```

with

```text
`~/.cache/kermit/benchmarks/watdiv-100/`, and either reuses the cached
data on a `spec_hash` match or generates it on first run through the same
code `bench gen <kind>` runs (the kind layer, `kermit/src/kinds/`).
```

(b) `USAGE.md`, the `bench gen watdiv` tunables. Replace

```text
`bench list/fetch/run`), and `--no-bwrap` to skip the bwrap sandbox
(requires host `/usr/share/dict/words`).
```

with

```text
`bench list/fetch/run`), and `--no-bwrap` to skip the bwrap sandbox
(requires host `/usr/share/dict/words`). `KERMIT_NO_BWRAP` does the same
on `bench gen` and on the regeneration `bench run` starts; it is a boolean:
unset, `0`, `false`, `no`, `off` or empty keep bwrap, anything else skips it.
```

(c) `USAGE.md`, a new section. Directly before the heading `### Generate a fresh LUBM benchmark (`bench gen lubm`)` (the heading stays), insert

````text
### Generate a WatDiv Basic Testing benchmark (`bench gen watdiv-basic`)

The same vendored `watdiv` binary, run for the Basic Testing workload: the 20
fixed L/S/F/C query templates of `benchmarks/watdiv-basic.yml`, so there are no
stress flags. The benchmark is named `watdiv-basic-<scale>-<tag>`; a tag that makes
the name of a workspace benchmark is refused.

```sh
kermit bench gen watdiv-basic --scale 10 --tag dev
# → ~/.cache/kermit/benchmarks/watdiv-basic-10-dev/
kermit bench run watdiv-basic-10-dev -i tree-trie -a leapfrog-triejoin
```

Tunables (all optional): `--watdiv-bin <PATH>` (also `KERMIT_WATDIV_BIN`),
`--output-dir <PATH>` and `--no-bwrap` (also `KERMIT_NO_BWRAP`, with the meaning
above).
````

(d) `USAGE.md`, the `bench gen lubm` tunables. Replace

```text
Univ-Bench TBox URL (only useful if you've mirrored the ontology), and
`--output-dir <PATH>` to write outside the default cache (generated
```

with

```text
Univ-Bench TBox URL (only useful if you've mirrored the ontology),
`--queries q1,q2,...` to emit a comma-delimited subset of the 14 queries
(an unknown name is an error; the default is all 14), and
`--output-dir <PATH>` to write outside the default cache (generated
```

(e) `ARCHITECTURE.md:449`. Replace

```text
On `bench run <name>`, `kermit/src/materialize.rs::materialize` compares the cached
```

with

```text
On `bench run <name>`, `kermit/src/materialize.rs::materialize` (which regenerates through the kind layer, `kermit/src/kinds/`, whose `BenchmarkKind` impls `bench gen` runs too) compares the cached
```

(f) `ARCHITECTURE.md:492`. Replace

```text
  - `bench gen { watdiv | lubm | snap | h2o | job }` — imperative on-the-fly generation, bypassing YAML; writes into the same cache layout under a user-supplied `--tag`.
```

with

```text
  - `bench gen { watdiv | watdiv-basic | lubm | snap | h2o | job }` — imperative on-the-fly generation, bypassing YAML; writes into the same cache layout under a user-supplied `--tag`.
```

(g) `README.md:94`. After the line

```text
kermit bench gen watdiv --scale 10 --tag dev   # → watdiv-stress-10-dev
```

insert (the quoted line stays)

```text
kermit bench gen watdiv-basic --scale 10 --tag dev   # → watdiv-basic-10-dev (the 20 fixed Basic Testing templates)
```

- [ ] **Step 4: Run it to see it pass**

Re-run the Step 1 command. It prints nothing and exits 0.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs: bench gen watdiv-basic, lubm's --queries, KERMIT_NO_BWRAP and the kind layer in USAGE, ARCHITECTURE and README" -- USAGE.md ARCHITECTURE.md README.md
```
