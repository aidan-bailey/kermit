# LSQB Benchmark Kind Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add `kind: lsqb`, a `kermit-generate` generator that streams a pinned LDBC LSQB merged-fk archive into 17 binary and unary relations and emits LSQB's Q1–Q4 with LSQB's published counts, wired through the generated-benchmark recipe (spec struct, kind, `bench gen lsqb`, committed YAMLs for SF 0.1, 1, 10 and 100, tests, docs).

**Architecture:** `kermit-bench` gains `LsqbSpec` (with `LsqbScale`, whose YAML form is a number or a string and whose serialised form is one canonical string, and `LsqbQuery`). `kermit-generate`'s sink gains `RelationSink::open_many`, so one streaming pass (`download_verified` → zstd → tar → pipe-delimited CSV) can feed every relation at once. `kermit_generate::lsqb` holds the pins and the vendored `example` archive (`pins.rs`), the table-to-relation mapping and the rules as data (`schema.rs`), the row parser (`csv.rs`) and the generator (`mod.rs`). The binary gains the `Lsqb` kind with one tool flag, `--lsqb-mirror`.

**Tech Stack:** Rust (nightly, edition 2021), serde / serde_yaml, clap 4 behind `kermit-bench`'s `clap` feature, `zstd` 0.13 and `tar` 0.4 (default features off), sha2 for golden digests, std-only loopback HTTP servers in tests, cargo integration tests through the `kermit` binary.

**Spec:** `docs/specs/2026-11-11-lsqb-benchmark-design.md`

The vendored example (`kermit-generate/vendor/lsqb/`: the archive, `LICENSE.txt`, `NOTICE.txt`, `README.md`) is already committed by the design session; no story builds or edits it. Not in this plan, by design (spec § Measurements owed 2–4): the DuckDB invariant checks, the per-SF generation measurements and the probe runs at SF 1 and 10. They need the finished generator and run after the plan; their results go into `docs/benchmarks/LSQB.md` then.

A sibling session (R-MAT, `aidanb/rmat`) edits the same recipe sites (`definition.rs`, `gen.rs`, `materialize.rs`, `kinds/mod.rs`, `spec_hashes.rs`, the docs). Each edit here stays the few lines the recipe asks for, so whichever branch merges second resolves a line-level conflict (`COMMITTED_SPEC_COUNT` becomes 47 then).

---

## File structure

| File | Responsibility | Story |
|---|---|---|
| `kermit-bench/src/definition.rs` | `LsqbScale`, `LsqbQuery`, `LsqbSpec`, `GeneratorSpec::Lsqb`, `From`, `validate`, `validate_generator`'s arm; unit tests | S1 |
| `kermit-bench/src/lib.rs` | Re-exports `LsqbScale`, `LsqbQuery`, `LsqbSpec` | S1 |
| `kermit/src/materialize.rs` | S1: placeholder `dispatch` and `kind_name` arms so the binary compiles; S6: both become `Lsqb`'s | S1, S6 |
| `kermit-generate/src/sink.rs` | `RelationSink::open_many`, `RelationWriters`, the shared name-check helper; unit tests | S2 |
| `kermit-generate/src/lib.rs` | S2: re-exports `RelationWriters`; S3: `pub mod lsqb;` and the module doc's generator list | S2, S3 |
| `kermit-generate/Cargo.toml` | `zstd`, `tar` | S3 |
| `kermit-generate/src/lsqb/mod.rs` | S3: module doc, `LsqbSource`, `archive_name`, `top_dir`, re-exports; S4: `LsqbGenerator`, `LsqbExtras`, the streaming pass | S3, S4 |
| `kermit-generate/src/lsqb/pins.rs` | Digests, published counts, `COUNTS_SOURCE`, the embedded example; unit tests | S3, S4 (removes its `dead_code` allow) |
| `kermit-generate/src/lsqb/schema.rs` | `Table`, `RelationDef`, `RELATIONS`, `Emit`, `Feed`, `FEEDS`, `rule`, `query_description`, `relations_read_by`; unit tests | S3 |
| `kermit-generate/src/lsqb/csv.rs` | `check_header`, `split_row`, `parse_id`; unit tests | S3 |
| `kermit-generate/tests/lsqb.rs` | What `run` leaves for `example`, a query subset, golden digests | S4 |
| `kermit-generate/tests/lsqb_errors.rs` | Every streaming check on a malformed archive served on loopback; the download path | S5 |
| `kermit/src/kinds/lsqb.rs` (new), `kermit/src/kinds/mod.rs` | The `Lsqb` kind and `LsqbTools`; its re-export and the two marker lists | S6 |
| `kermit/src/bench/gen.rs` | `GenSubcommand::Lsqb`, its `run` arm, its cases in `required_flags_parse_as_required_yaml_keys` | S6 |
| `benchmarks/lsqb-sf0.1.yml`, `lsqb-sf1.yml`, `lsqb-sf10.yml`, `lsqb-sf100.yml` (new) | The committed YAMLs | S6 |
| `kermit-bench/tests/spec_hashes.rs` | The four YAMLs, lsqb's bare and fully-populated forms pinned | S6 |
| `kermit/tests/lsqb_generate.rs` (new) | `example` on every cell under every optimiser | S7 |
| `kermit/tests/cli_lsqb_gen.rs` (new) | `bench gen lsqb` through the binary, the mirror on loopback | S7 |
| `docs/benchmarks/LSQB.md` (new), `docs/benchmarks/README.md`, `benchmarks/README.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/specs/benchmarking-architecture.md` | The documentation spec § Documentation lists | S8 |

## Names contract

Names one story defines and a later one uses. The design session wrote these; after it, only `/flow:draft`'s manager edits them.

**Spec** (`kermit-bench/src/definition.rs`, S1; each public item re-exported from the crate root):

- `pub enum LsqbScale { Example, Sf0_1, Sf0_3, Sf1, Sf3, Sf10, Sf30, Sf100, Sf300 }`: derives `Debug, Clone, Copy, PartialEq, Eq, Hash`, and `clap::ValueEnum` behind the feature with `#[value(name = "example")]`, `"0.1"`, `"0.3"`, `"1"`, `"3"`, `"10"`, `"30"`, `"100"`, `"300"`. `pub const ALL: [LsqbScale; 9]` in that order; `pub fn as_str(self) -> &'static str` (the same nine texts); `impl Display` (writes `as_str`); `impl FromStr` (`Err = String`), whose error is `unknown LSQB scale factor {text:?}; expected one of example, 0.1, 0.3, 1, 3, 10, 30, 100, 300`. Hand-written `Serialize` (the `as_str` string) and `Deserialize` (a string, or a YAML integer or float: an integer is formatted with `{}`, a float with `f64`'s `{}` (`1.0` → `1`, `0.1` → `0.1`), then `FromStr`).
- `pub enum LsqbQuery { Q1, Q2, Q3, Q4 }`: derives `Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize`, `#[serde(rename_all = "kebab-case")]` (`q1` … `q4`), `clap::ValueEnum` behind the feature. `pub const ALL: [LsqbQuery; 4]`; `pub fn name(self) -> &'static str` (`q1` … `q4`).
- `pub struct LsqbSpec { pub scale: LsqbScale, pub queries: Option<Vec<LsqbQuery>> }`, deriving what `SnapSpec` derives (`clap::Args` behind the feature). `queries` takes `#[serde(default, skip_serializing_if = "Option::is_none")]`. Clap: `--scale <SF>` (value enum, required), `--queries` (value enum, `value_delimiter = ','`).
- `GeneratorSpec::Lsqb(LsqbSpec)` (YAML `kind: lsqb`), `impl From<LsqbSpec> for GeneratorSpec`, and `| GeneratorSpec::Lsqb(spec) => spec.validate()` in `validate_generator`.
- `LsqbSpec::validate(&self) -> Result<(), String>`: `lsqb generator queries list must be non-empty if provided (omit to run all four)`; `lsqb generator query '{name}' is listed twice`.

**Placeholder** (S1, replaced in S6): `materialize::dispatch`'s arm `| GeneratorSpec::Lsqb(_) => anyhow::bail!("the lsqb generator is not wired yet")`, and `kind_name`'s arm `| GeneratorSpec::Lsqb(_) => "lsqb"`.

**Sink** (`kermit-generate/src/sink.rs`, S2; `RelationWriters` re-exported from the crate root):

- `pub fn open_many(&mut self, headers: &[RelationHeader]) -> anyhow::Result<RelationWriters<'_>>` on `RelationSink`. Before creating any file it refuses a bad name (the existing `[a-z][a-z0-9_]*` message), a name already written (`the relation {name:?} was already written`) and a name repeated within `headers` (`the relation {name:?} is named twice`).
- `pub struct RelationWriters<'a>`; `pub fn write_batch(&mut self, relation: usize, batch: &Tuples) -> anyhow::Result<()>` (appends to `headers[relation]`; an index past the end is `no open relation at index {relation} ({count} open)`); `pub fn finish(self) -> anyhow::Result<()>` (finishes, hashes and records every relation, in header order). Dropped without `finish`, it records nothing and leaves no file. `open` and `write` keep their behaviour.

**LSQB layer** (`kermit_generate::lsqb`, S3):

- `pub enum LsqbSource { Vendored, Remote { url: String, sha256: String } }`, deriving `Debug, Clone, PartialEq, Eq`; `pub fn for_scale(scale: LsqbScale, mirror: Option<&str>) -> Self` (`Vendored` for `Example`, a mirror ignored there; otherwise `Remote { url: format!("{base}/{archive_name}"), sha256: archive_sha256(scale) }`, `base` = the mirror with trailing `/`s trimmed, or `LDBC_BASE`).
- `pub fn archive_name(scale: LsqbScale) -> String` = `social-network-sf{scale}-merged-fk.tar.zst`; `pub fn top_dir(scale: LsqbScale) -> String` = `social-network-sf{scale}-merged-fk` (`scale` by `as_str`).
- `pins.rs`, its public items re-exported from `lsqb`: `pub const LDBC_BASE: &str = "https://datasets.ldbcouncil.org/lsqb"`; `pub const VENDORED_SHA256: &str` (spec § Pins); `pub(crate) const VENDORED_EXAMPLE: &[u8] = include_bytes!("../../vendor/lsqb/social-network-sfexample-merged-fk.tar.zst")`; `pub fn archive_sha256(scale: LsqbScale) -> &'static str` (`VENDORED_SHA256` for `Example`; the § Pins digests otherwise, copied, never measured or invented); `pub fn published_count(scale: LsqbScale, query: LsqbQuery) -> u64` (spec § Published counts); `pub const COUNTS_SOURCE: &str = "ldbc/lsqb expected-output/expected-output.csv at 3e455f6255cbbf017f0bcb0144b50d3f1b582f58"`.
- `schema.rs`, crate-private:
  - `pub(crate) enum Table { Comment, Post, Person, City, Country, Forum, Tag, TagClass, ForumHasMemberPerson, CommentHasTagTag, PostHasTagTag, PersonLikesComment, PersonLikesPost, PersonKnowsPerson }` (`Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord`); `pub(crate) const ALL: [Table; 14]`, an associated const (`Table::ALL`), while `RELATIONS` and `FEEDS` are module-level; `pub(crate) fn file_name(self) -> &'static str` (`Comment.csv`, …, `Person_knows_Person.csv`); `pub(crate) fn header(self) -> &'static str` (the exact header line of spec § Measured facts, without the newline); `pub(crate) fn width(self) -> usize` (its field count).
  - `pub(crate) struct RelationDef { pub(crate) name: &'static str, pub(crate) columns: &'static [&'static str], pub(crate) read_by: &'static [LsqbQuery] }` with `pub(crate) fn header(&self) -> RelationHeader`; `pub(crate) const RELATIONS: [RelationDef; 17]` in spec § Relations order, names and columns as that table gives them.
  - `pub(crate) enum Emit { Unary { column: usize }, Pair { from: usize, to: usize }, PairBothWays { from: usize, to: usize }, PairIfSet { from: usize, to: usize } }`, column indices into the table's header; `PairBothWays` emits `(from, to)` then `(to, from)`; `PairIfSet` emits only when the `to` field is non-empty.
  - `pub(crate) struct Feed { pub(crate) table: Table, pub(crate) relation: &'static str, pub(crate) emit: Emit }`; `pub(crate) const FEEDS: &[Feed]`, one entry per (source, relation) pair of spec § Relations (`comment_replyof_message` has two, `PairIfSet { from: 0, to: 3 }` and `PairIfSet { from: 0, to: 4 }`; `forum_containerof_post` is `Pair { from: 2, to: 0 }` over `Post`).
  - `pub(crate) fn rule(query: LsqbQuery) -> &'static str`: the rule of spec § Queries without its `qN: ` label, byte for byte.
  - `pub(crate) fn query_description(query: LsqbQuery) -> &'static str`: q1 `a 9-join path from a country to a tag class through a forum, a post, a reply and its tag`; q2 `a 4-cycle: a comment by one person replying to a post by a person they know`; q3 `a triangle of knows edges between people in cities of one country`; q4 `a star around a message: its tag, its creator, a reply and a like`.
  - `pub(crate) fn relations_read_by(queries: &[LsqbQuery]) -> Vec<&'static RelationDef>`: the relations any of `queries` reads, in `RELATIONS` order.
- Until S4 uses them, S3 carries exactly three `#[allow(dead_code)]` attributes, each with a comment saying S4 removes it: on `mod csv;` and `mod schema;` in `lsqb/mod.rs`, and on `VENDORED_EXAMPLE` in `pins.rs`. S4 deletes all three in its change.
- `csv.rs`, crate-private. Lines are numbered from 1, the header being line 1; every error about a row starts `{entry}:{line}: `, where `entry` is the archive path (`social-network-sf0.1-merged-fk/Comment.csv`):
  - `pub(crate) fn check_header(entry: &str, table: Table, line: &str) -> anyhow::Result<()>`: `{entry}: header is {line:?}, expected {expected:?}`.
  - `pub(crate) fn split_row<'a>(entry: &str, line_no: u64, line: &'a str, width: usize, out: &mut Vec<&'a str>) -> anyhow::Result<()>`: clears `out`, fills it with the `|`-separated fields; `{entry}:{line_no}: {found} fields, expected {width}`.
  - `pub(crate) fn parse_id(entry: &str, line_no: u64, column: &str, field: &str) -> anyhow::Result<usize>`: `{entry}:{line_no}: column {column} is empty`; `{entry}:{line_no}: column {column} is {field:?}, not an id` (any non-digit, `\r` included, or a value past `u64::MAX`).

**Generator** (`kermit_generate::lsqb`, S4):

- `pub struct LsqbGenerator<'a>`; `pub fn new(target: Target<'a>, scale: LsqbScale, source: LsqbSource, queries: Option<&[LsqbQuery]>) -> Self` (`None` = `LsqbQuery::ALL`); `impl Generator` with `KIND = "lsqb"`, `Extras = LsqbExtras`. Queries are named `q1` … `q4` and carry `published_count(scale, query)` as `expected`. Description: `LSQB at SF {scale} over the LDBC SNB social network (merged-fk): {n} relations; each query counts homomorphisms`.
- `pub struct LsqbExtras { pub scale: String, pub source: String, pub archive_sha256: String, pub input_rows: BTreeMap<String, u64>, pub counts_source: String }`, `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`: `scale` by `as_str`; `source` the URL fetched or `vendored`; `input_rows` the data rows of each CSV file read, keyed by file name (`Comment.csv`).
- `pub(crate) const BATCH_ROWS: usize = 65_536`.
- Errors beyond `csv.rs`'s: `{entry}:{line}: person1id {a} is not below person2id {b}`; `{entry}:{line}: a comment replies to exactly one message, but replyof_post is {post:?} and replyof_comment is {comment:?}`; `the archive has no {top}/{file}`; `the archive holds {top}/{file} twice`.

**Kind and CLI** (S6):

- `kermit/src/kinds/lsqb.rs`: `pub(crate) struct Lsqb`; `#[derive(clap::Args, Debug, Clone, Default)] pub(crate) struct LsqbTools { pub(crate) lsqb_mirror: Option<String> }` with `#[arg(long, value_name = "URL", env = "KERMIT_LSQB_MIRROR")]` and the doc line `Download LSQB archives from this base URL instead of LDBC's (the pinned digest is still checked)`. `KIND = "lsqb"`, `Spec = LsqbSpec`, `Tools = LsqbTools`, `Ready = LsqbSource`; `bench_name` = `lsqb-sf{scale}-{tag}`; `preflight` refuses a mirror not starting `http://` or `https://` with `--lsqb-mirror {mirror:?} must start with http:// or https://`, else returns `LsqbSource::for_scale`; `generate` returns `relations={}, queries={}` as SNAP's does. `kinds/mod.rs` gains `mod lsqb;`, `lsqb::{Lsqb, LsqbTools}` in its `pub(crate) use` block, `Lsqb::KIND` in `kinds_agree_across_yaml_cli_and_dispatch`, and `assert_eq!(tool_env::<Lsqb>(), table(&[("lsqb-mirror", "KERMIT_LSQB_MIRROR")]))` in `tool_flags_name_their_environment_variables`.
- `GenSubcommand::Lsqb { #[command(flatten)] spec: kermit_bench::LsqbSpec, #[command(flatten)] tools: LsqbTools, #[command(flatten)] target: GenTarget }`, doc `Generate an LSQB subgraph-query benchmark (LDBC SNB social network)`, run by `gen::<Lsqb>`.
- YAMLs, `generator:` blocks exactly as spec § Committed YAMLs: `lsqb-sf0.1` (`scale: 0.1`), `lsqb-sf1`, `lsqb-sf10`, and `lsqb-sf100` (`scale: 100`, `queries: [q2, q3, q4]`). Descriptions: `LSQB q1 to q4 over the LDBC SNB social network at SF 0.1 (a 4.0 MB download)`, likewise `SF 1 (a 44 MB download)` and `SF 10 (a 432 MB download)`; SF 100: `LSQB q2 to q4 over the LDBC SNB social network at SF 100 (a 4.25 GB download); q1, with 38.3 billion answers, is left out`.
- `kermit-bench/tests/spec_hashes.rs`: `COMMITTED_SPEC_COUNT` goes from 42 to 46 and its doc names the four LSQB YAMLs; the four join `COMMITTED`; `KindForms { kind: "lsqb", omitted: "kind: lsqb\nscale: 1\n", written: "kind: lsqb\nscale: 1\n", changed: None }` joins `KIND_FORMS`; `("lsqb", "kind: lsqb\nscale: 0.1\nqueries: [q4, q2]\n")` joins `FULLY_POPULATED`. Every hash comes from `print_committed_spec_hashes`, never invented.

**Tests** (names later stories or docs cite):

- `kermit-generate/tests/lsqb.rs` (S4): `the_example_writes_every_relation_and_the_four_queries`, `a_query_subset_writes_only_the_relations_it_reads`, `knows_holds_each_pair_both_ways`, `the_example_matches_its_golden_digests`, and the `#[ignore]` printer `print_example_digests`. Digests are SHA-256 of each relation's data read back with `kermit_ds::read_parquet`, as `kermit-generate/tests/h2o.rs`'s `digest` computes them, computed by an independent model of the vendored CSVs that shares no code with the crate (never invented, never copied from the generator's output); the printer only refreshes them after a deliberate output change, and a failing digest test stops the story for a report.
- `kermit-generate/tests/lsqb_errors.rs` (S5): `the_baseline_archive_generates` (the unmodified q2 tables generate, so each refusal test fails for its own defect), `a_wrong_header_is_refused`, `a_wrong_field_count_is_refused`, `an_id_that_is_not_a_number_is_refused`, `an_empty_required_field_is_refused`, `knows_out_of_order_is_refused`, `a_comment_with_two_parents_or_none_is_refused`, `a_missing_table_is_refused`, `a_table_twice_is_refused`, `a_remote_archive_on_loopback_generates`, `a_wrong_digest_is_refused_and_leaves_no_meta`.
- `kermit/tests/lsqb_generate.rs` (S7): `every_cell_answers_the_example_counts`.
- `kermit/tests/cli_lsqb_gen.rs` (S7): `bench_gen_lsqb_example_writes_a_cache`, `a_mirror_serving_the_wrong_bytes_fails_on_the_digest`, `the_mirror_environment_variable_is_read`, `a_mirror_that_is_not_http_is_refused`.

**Design stage:** /flow:draft session 1c15894f-44b0-4f3d-904d-609caf072db0, 2026-11-11T08:46:32Z to 2026-11-11T09:02:43Z UTC: $14.30 logged, $14.34 with estimated thinking; 6911 plan lines, $2.07 per 1,000 lines.

## Stories

- **Story 1** — The lsqb spec.

  Adds `LsqbScale`, `LsqbQuery` and `LsqbSpec` to `kermit-bench/src/definition.rs`, with `GeneratorSpec::Lsqb`, `From`, `validate` and `validate_generator`'s arm, exactly as the names contract gives them, and re-exports them from `kermit-bench/src/lib.rs`. Unit tests beside SNAP's: `scale: 0.1`, `scale: "0.1"`, `scale: 1`, `scale: 1.0`, `scale: example` and `scale: 300` deserialise to their variants; `scale: 0.2` and `scale: 1000` fail with the message naming the accepted values; every variant serialises to its `as_str` text and round-trips; `scale: 0.1` and `scale: "0.1"` give the same `spec_hash`, and changing `scale` or `queries` changes it; `validate`'s two messages fire on their cases. A clap-gated test (beside `h2o_flags_default_to_the_serde_defaults`) checks `--scale 0.1 --queries q2,q3` parses to the spec its YAML gives. Adds the placeholder arms to `materialize.rs` so the binary compiles. `kermit-bench` must still build without the `clap` feature.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-bench/src/definition.rs`, `kermit-bench/src/lib.rs`, `kermit/src/materialize.rs`
  - **Interfaces:** exposes `LsqbScale`, `LsqbQuery`, `LsqbSpec`, `GeneratorSpec::Lsqb`; uses nothing from other stories
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --features clap && cargo build -p kermit-bench && cargo clippy -p kermit-bench --all-targets --features clap -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo build -p kermit'`
  - **Review:** deep (the scale's serialised form feeds `spec_hash`, which every cache records)
  - **Reading:** spec § Decisions 1, 2, 10, § The spec (kermit-bench), § Committed YAMLs; `kermit-bench/src/definition.rs:55-80,205-266,400-468,505-640,1045-1060,1870-2060,2540-2660`; `kermit-bench/src/lib.rs:25-36`; `kermit/src/materialize.rs:285-345`

- **Story 2** — `RelationSink::open_many`.

  Adds `open_many` and `RelationWriters` to `kermit-generate/src/sink.rs` and re-exports `RelationWriters` from `lib.rs`. The name checks `open` makes move into one private helper both paths call, so `open`'s behaviour and messages are unchanged. Unit tests beside the sink's own: three relations written in interleaved batches give files byte-identical to the same rows written one relation at a time through `open`, and records in header order; a repeated name within `headers`, a name already written and a bad name are each refused before any file exists; an index past the end is an error; a `RelationWriters` dropped without `finish` leaves no file and no record. No other generator changes.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-generate/src/sink.rs`, `kermit-generate/src/lib.rs`
  - **Interfaces:** exposes `RelationSink::open_many`, `RelationWriters::{write_batch, finish}`; uses nothing from other stories
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate --lib sink && cargo test -p kermit-generate --test run'`
  - **Review:** deep (the shared generator layer; every kind's output goes through the sink)
  - **Reading:** spec § Decisions 6, § The sink: `RelationSink::open_many`; `kermit-generate/src/sink.rs`; `kermit-ds/src/parquet_writer.rs:40-200`; `kermit-generate/src/lib.rs:60-80`

- **Story 3** — Pins, schema, source and the row parser.

  Adds `zstd = "0.13"` and `tar = { version = "0.4", default-features = false }` to `kermit-generate/Cargo.toml`, `pub mod lsqb;` and an `lsqb` entry in the module doc's generator list to `lib.rs`, and `kermit-generate/src/lsqb/` with `mod.rs` (module doc, `LsqbSource`, `archive_name`, `top_dir`, re-exports), `pins.rs`, `schema.rs` and `csv.rs`, exactly as the names contract gives them. The § Pins digests and § Published counts are copied from the spec. Unit tests: the SHA-256 of `VENDORED_EXAMPLE` equals `VENDORED_SHA256`; every scale has a 64-hex digest and four counts, and `published_count` matches spec § Published counts for SF 1 and SF 300; `for_scale` with no mirror, a mirror, and a mirror ending in `/`; every `rule` parses with `kermit-parser`, names only relations in `RELATIONS`, and each relation's `read_by` lists exactly the queries whose rules name it; every `FEEDS` entry's columns fit its table's `width`, and its relation's arity matches its `Emit`; every `Table` header has `width` fields; `relations_read_by(&[LsqbQuery::Q2])` is `comment_replyof_post`, `person_knows_person`, `comment_hascreator_person`, `post_hascreator_person`; each `csv.rs` error on its case, and a `\r`-terminated id refused.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-generate/Cargo.toml`, `kermit-generate/src/lib.rs`, `kermit-generate/src/lsqb/mod.rs`, `kermit-generate/src/lsqb/pins.rs`, `kermit-generate/src/lsqb/schema.rs`, `kermit-generate/src/lsqb/csv.rs`
  - **Interfaces:** exposes `LsqbSource`, `archive_name`, `top_dir`, the pins items (public); `Table`, `RelationDef`, `RELATIONS`, `Emit`, `Feed`, `FEEDS`, `rule`, `query_description`, `relations_read_by`, `check_header`, `split_row`, `parse_id` (crate-private); uses `LsqbScale`, `LsqbQuery` (S1)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib lsqb`
  - **Review:** deep (the table-to-relation mapping and the rules decide every count)
  - **Reading:** spec § Decisions 3–5, 8, 10, § Measured facts, § Workload, § Pins, § The vendored example, § The source, § Dependencies; `kermit-generate/vendor/lsqb/README.md`; `kermit-generate/src/snap.rs:1-60,145-215`; `kermit-generate/src/job/pins.rs:1-40`; `kermit-generate/src/lib.rs`; `kermit-generate/Cargo.toml`

- **Story 4** — The generator and its golden pins.

  Adds `LsqbGenerator`, `LsqbExtras` and the streaming pass to `lsqb/mod.rs`, following spec § The generator's six steps: resolve the archive (`VENDORED_EXAMPLE`, or `download_verified` into `sink.raw_dir()` under `archive_name`), open `relations_read_by(queries)` with `open_many`, stream `zstd::Decoder` → `tar::Archive::entries()`, route each needed `<top>/<Table>.csv` regular file's rows through `FEEDS` into per-relation buffers flushed at `BATCH_ROWS`, fail on a missing or repeated table, `finish`, delete a downloaded archive, return the queries and extras. Every check of § The generator, with the names contract's messages; required fields are every column an `Emit` reads except a `PairIfSet`'s `to`. `input_rows` is a `BTreeMap`, never a `HashMap` (output order). Adds `kermit-generate/tests/lsqb.rs` with the names contract's tests: for `example`, the 17 files and `benchmark.yml` relations in `RELATIONS` order, queries `q1`–`q4` with `expected` 8, 3, 6, 8 and their rule texts, the `meta.json` extras (`scale: example`, `source: vendored`, `archive_sha256` = `VENDORED_SHA256`, `input_rows` of the 14 tables as the vendored CSVs count them); `queries: [q2]` writes exactly its four relations; `person_knows_person` holds 12 rows, each input pair then its reverse; golden digests of every relation.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-generate/src/lsqb/mod.rs`, `kermit-generate/src/lsqb/pins.rs`, `kermit-generate/tests/lsqb.rs`
  - **Interfaces:** exposes `LsqbGenerator`, `LsqbExtras`; uses S3's layer, `RelationSink::open_many` (S2), `LsqbScale`, `LsqbQuery` (S1)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate --lib lsqb && cargo test -p kermit-generate --test lsqb'`
  - **Review:** deep (golden digests pin output; an invented or self-referential pin passes silently)
  - **Reading:** spec § Decisions 5–7, § Relations, § The generator; `kermit-generate/src/snap.rs:186-340`; `kermit-generate/src/generator.rs`; `kermit-generate/src/run.rs:1-120`; `kermit-generate/tests/h2o.rs:1-140,300-350`; `kermit-bench/src/cache.rs:440-480`

- **Story 5** — The streaming checks and the download, end to end.

  Adds `kermit-generate/tests/lsqb_errors.rs`. A helper builds a `.tar.zst` in memory from (entry, text) pairs with `tar::Builder` and `zstd::Encoder`; another serves bytes on a loopback `std::net::TcpListener` for one or more requests and records the paths requested (the shape of `kermit/tests/cli_snap_gen.rs`'s server). Each malformed-archive test serves its archive, generates with `LsqbScale::Sf0_1`, a `Remote` source whose digest is the served bytes' SHA-256 and `queries: [q2]` (so it needs only `Person_knows_Person.csv`, `Comment.csv` and `Post.csv`, taken from the vendored example's texts with one defect), and matches the names contract's message, naming the entry and the line. `a_remote_archive_on_loopback_generates` serves the vendored archive bytes for `LsqbScale::Example` and expects the same four counts as `Vendored`, and that the downloaded archive is deleted afterwards; `a_wrong_digest_is_refused_and_leaves_no_meta` expects `BenchError::Integrity` in the error chain and no `meta.json`.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-generate/tests/lsqb_errors.rs`
  - **Interfaces:** none exposed; uses `LsqbGenerator`, `LsqbSource`, `VENDORED_SHA256` (S3, S4)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test lsqb_errors`
  - **Review:** deep
  - **Reading:** spec § The generator (the checks), § Testing; `kermit/tests/cli_snap_gen.rs:1-100`; `kermit-generate/tests/run.rs:1-60`; `kermit-bench/src/error.rs:100-150`

- **Story 6** — The kind, `bench gen lsqb` and the YAMLs.

  Adds `kermit/src/kinds/lsqb.rs` and wires `Lsqb` everywhere the names contract lists: the `kinds/mod.rs` re-export and both marker lists, `GenSubcommand::Lsqb` and its `run` arm, the `GenSubcommand::Lsqb` arm of the spec-extracting match in `gen.rs`'s tests, and `materialize::dispatch` and `kind_name` (replacing S1's placeholders). Adds `required_flags_parse_as_required_yaml_keys` cases `["lsqb", "--scale", "0.1", "--tag", "t"]` ↔ `kind: lsqb\nscale: 0.1\n` and `["lsqb", "--scale", "100", "--queries", "q2,q3,q4", "--tag", "t"]` ↔ `kind: lsqb\nscale: 100\nqueries: [q2, q3, q4]\n`. Adds the four YAMLs and pins them in `spec_hashes.rs`. Unit tests in `kinds/lsqb.rs` as SNAP's: the bench name for `0.1` and `example`; preflight resolving `example` to `Vendored` and `1` to the LDBC URL, a mirror to its URL, and refusing an `ftp://` mirror with its message.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/kinds/lsqb.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`, `benchmarks/lsqb-sf0.1.yml`, `benchmarks/lsqb-sf1.yml`, `benchmarks/lsqb-sf10.yml`, `benchmarks/lsqb-sf100.yml`, `kermit-bench/tests/spec_hashes.rs`
  - **Interfaces:** exposes the `Lsqb` kind, `LsqbTools` and `bench gen lsqb`; uses `LsqbSpec` (S1), `LsqbSource`, `LsqbGenerator` (S3, S4)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --test spec_hashes && cargo test -p kermit --bin kermit -- kinds gen materialize'`
  - **Review:** light (one line per recipe site; `kinds_agree_across_yaml_cli_and_dispatch` checks the sites agree)
  - **Reading:** spec § The kind, § Committed YAMLs; `kermit/src/kinds/snap.rs`; `kermit/src/kinds/lubm.rs:1-30`; `kermit/src/kinds/mod.rs:1-65,190-345`; `kermit/src/bench/gen.rs:1-30,95-200,355-470`; `kermit/src/materialize.rs:285-345`; `kermit-bench/tests/spec_hashes.rs:1-30,195-340`; `benchmarks/snap-amazon.yml`

- **Story 7** — End-to-end and CLI tests.

  Adds `kermit/tests/lsqb_generate.rs`: it generates `example` with `kermit_generate::run` and `LsqbSource::Vendored` into `bench_dir(…)`, then runs `assert_every_cell_answers_expected`, so every query is verified against 8, 3, 6, 8 on every cell under every optimiser. Adds `kermit/tests/cli_lsqb_gen.rs`, running the binary under a scratch `XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME`: `bench gen lsqb --scale example --tag t` leaves `lsqb-sfexample-t` with `benchmark.yml` and `meta.json`; `--scale 0.1 --lsqb-mirror http://127.0.0.1:<port>` serving wrong bytes exits non-zero with a digest error, the server saw `/social-network-sf0.1-merged-fk.tar.zst`, and no `meta.json` exists; `KERMIT_LSQB_MIRROR` set in the environment does the same; `--lsqb-mirror ftp://x` exits 1 with the preflight message.

  - **Developer:** intermediate-dev
  - **Files:** `kermit/tests/lsqb_generate.rs`, `kermit/tests/cli_lsqb_gen.rs`
  - **Interfaces:** none exposed; uses `LsqbGenerator`, `LsqbSource` (S3, S4), `bench gen lsqb` (S6), `common::generated::{bench_dir, assert_every_cell_answers_expected}`
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test lsqb_generate --test cli_lsqb_gen`
  - **Review:** deep
  - **Reading:** spec § Testing; `kermit/tests/snap_generate.rs:1-125`; `kermit/tests/cli_snap_gen.rs`; `kermit/tests/common/generated.rs`

- **Story 8** — Documentation.

  Writes `docs/benchmarks/LSQB.md` in the layout `docs/benchmarks/README.md` defines: what LSQB is and why kermit uses it (spec § Summary), How to run (the `bench gen lsqb` flag table with `--scale`, `--queries`, `--lsqb-mirror` / `KERMIT_LSQB_MIRROR`, and the YAML keys), Pipeline, Output layout, an Inference / preprocessing section (the table-to-relation mapping of spec § Relations and Decision 4), Workload reference (the four rules, the published counts, the homomorphism semantics, Q5–Q9 left out and why), Determinism, a Practical scale ceiling section with spec § Measured facts' per-SF numbers (the generator's own columns are added after the plan), Vendored generator (the example archive and the pins), Tests (one row per test the names contract lists; no gate, since nothing needs a tool or the network), References, and Future work (spec § Findings recorded, not fixed, SF 1000, dense ids). Adds every other site spec § Documentation lists, each edit a few lines.

  - **Developer:** junior-dev
  - **Files:** `docs/benchmarks/LSQB.md`, `docs/benchmarks/README.md`, `benchmarks/README.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/specs/benchmarking-architecture.md`
  - **Interfaces:** none; cites the names contract's flags, YAML keys and test names
  - **Verify:** `bash -c 'grep -q "LSQB.md" docs/benchmarks/README.md && grep -q "kind: lsqb" benchmarks/README.md && grep -q "bench gen lsqb" CLAUDE.md && grep -q "lsqb" ARCHITECTURE.md && grep -q "lsqb" docs/specs/benchmarking-architecture.md && grep -q "Practical scale ceiling" docs/benchmarks/LSQB.md'`
  - **Review:** light (prose only; no code)
  - **Reading:** spec § Summary, § Decisions, § Measured facts, § Workload, § Documentation, § Findings recorded, not fixed; `docs/benchmarks/README.md`; `docs/benchmarks/SNAP.md`; `docs/benchmarks/JOB.md`; `benchmarks/README.md`; `ARCHITECTURE.md:20-60,420-500,600-606`; `docs/specs/benchmarking-architecture.md:20-40,175-185`

<!-- plan_join: the stories below are generated from the drafts; edit the drafts, then re-join -->

## Story 1: The lsqb spec

- **Developer:** intermediate-dev
- **Files:** `kermit-bench/src/definition.rs`, `kermit-bench/src/lib.rs`, `kermit/src/materialize.rs`
- **Interfaces:** exposes `LsqbScale`, `LsqbQuery`, `LsqbSpec`, `GeneratorSpec::Lsqb`; uses nothing from other stories
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --features clap && cargo build -p kermit-bench && cargo clippy -p kermit-bench --all-targets --features clap -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo build -p kermit'`
- **Review:** deep (the scale's serialised form feeds `spec_hash`, which every cache records)

Adds the `kind: lsqb` spec to `kermit-bench`: `LsqbScale` (nine scale factors; its YAML form is a number or a string and its serialised form is one canonical string, so `scale: 0.1` and `scale: "0.1"` hash alike), `LsqbQuery` (`q1` to `q4`) and `LsqbSpec` (`scale`, optional `queries`), with `GeneratorSpec::Lsqb`, its `From`, `validate` and `validate_generator`'s arm, and the crate-root re-exports. Task 1.1 writes the two enums and their serde and clap names; task 1.2 writes the spec struct, the `GeneratorSpec` wiring, the re-exports and the placeholder arms in `kermit/src/materialize.rs` that keep the binary compiling until story 6 replaces them. `kermit-bench` must still build without the `clap` feature, so every clap attribute sits behind `cfg_attr`. No landmine marker is in this code.

### Task 1.1: `LsqbScale` and `LsqbQuery`

**Files:**
- Modify: `kermit-bench/src/definition.rs` (insert the two enums before the doc comment `/// The smallest H2O scale: upstream's floor.`; add tests to `mod tests` and to `mod clap_tests`)
- Test: `kermit-bench/src/definition.rs`

- [ ] **Step 1: Write the failing tests**

In `mod tests` (it opens `use super::*;`), insert these tests immediately before the existing test whose first lines are

```rust
    #[test]
    fn h2o_order_names_match_their_serde_spelling() {
```

```rust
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
        // The text names the offending value, and `FromStr` gives the whole message.
        assert_eq!(
            "0.2".parse::<LsqbScale>().unwrap_err(),
            "unknown LSQB scale factor \"0.2\"; expected one of example, 0.1, 0.3, 1, 3, 10, \
             30, 100, 300"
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
            // A number-like text is quoted, so the YAML is always a string, and
            // it reads back as the same variant.
            assert_eq!(
                serde_yaml::from_str::<String>(&yaml).unwrap(),
                scale.as_str(),
                "{yaml}"
            );
            assert_eq!(serde_yaml::from_str::<LsqbScale>(&yaml).unwrap(), scale);
            assert_eq!(scale.to_string(), scale.as_str());
            assert_eq!(scale.as_str().parse::<LsqbScale>().unwrap(), scale);
        }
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
        assert_eq!(LsqbQuery::ALL.map(LsqbQuery::name), ["q1", "q2", "q3", "q4"]);
        assert!(serde_yaml::from_str::<LsqbQuery>("q5").is_err());
        assert!(serde_yaml::from_str::<LsqbQuery>("Q1").is_err());
    }

```

In `mod clap_tests`, in `value_enum_names_are_the_spec_names`, replace the last two lines

```rust
        let orders: Vec<String> = H2oOrder::ALL.iter().map(|o| o.name().to_string()).collect();
        assert_eq!(clap_names::<H2oOrder>(), orders);
```

with

```rust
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
```

Fails without: `lsqb_scales_parse_from_a_number_or_a_string`: the `visit_f64` arm of the deserialiser removed (`0.1` and `1.0` are refused), or the `visit_u64` arm removed (`1` is refused).
Fails without: `an_unknown_lsqb_scale_names_the_accepted_values`: `FromStr`'s error text changed, or the scale list in it built from fewer than all nine `ALL` entries.
Fails without: `lsqb_scales_serialise_to_their_canonical_text`: `Serialize` writing the derived variant name (`Sf0_1`) instead of `as_str`, or `ALL` in another order than the contract's.
Fails without: `lsqb_query_names_match_their_serde_spelling`: `#[serde(rename_all = "kebab-case")]` removed from `LsqbQuery` (it would then serialise as `Q1`).
Fails without: `value_enum_names_are_the_spec_names`: a `#[value(name = "0.1")]` removed from `LsqbScale` (clap's name would be `sf0-1`).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --features clap --lib -- lsqb value_enum_names`

Expected: the build fails with `error[E0433]: failed to resolve: use of undeclared type `LsqbScale`` and `error[E0433]: ... undeclared type `LsqbQuery``, pointing at the new tests.

- [ ] **Step 3: Implement**

In `kermit-bench/src/definition.rs`, insert this block immediately before the doc comment that starts `/// The smallest H2O scale: upstream's floor.` (the line after `SnapQuery`'s `impl`):

```rust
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
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.as_str()) }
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

```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --features clap --lib -- lsqb value_enum_names`

Expected: the five new tests and `value_enum_names_are_the_spec_names` pass (`test result: ok.`). Then `direnv exec . env CARGO_INCREMENTAL=0 cargo build -p kermit-bench` (no `clap` feature) finishes with no error.

- [ ] **Step 5: Commit**

```bash
direnv exec . cargo fmt --all
git commit -m "feat(kermit-bench): LsqbScale and LsqbQuery, the lsqb spec's scale factors and queries" -- kermit-bench/src/definition.rs
```

### Task 1.2: `LsqbSpec`, `GeneratorSpec::Lsqb` and the placeholder arms

**Files:**
- Modify: `kermit-bench/src/definition.rs` (the `GeneratorSpec` enum and its doc, `validate_generator`, a new struct, impl and `From`; tests in `mod tests` and `mod clap_tests`)
- Modify: `kermit-bench/src/lib.rs:29-36`
- Modify: `kermit/src/materialize.rs` (`dispatch` and `kind_name`)
- Test: `kermit-bench/src/definition.rs`

- [ ] **Step 1: Write the failing tests**

In `mod tests`, insert immediately before the test that starts

```rust
    #[test]
    fn h2o_order_names_match_their_serde_spelling() {
```

(after task 1.1's tests, which sit there already):

```rust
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
        def.validate()
            .unwrap_or_else(|e| panic!("{yaml:?}: {e}"));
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

```

(`snap_reason` is the existing helper above them in `mod tests`: it unwraps `validate_generator`'s `BenchError::Invalid` and returns its reason.)

In `mod clap_tests`, insert immediately before the test that starts

```rust
    #[test]
    fn watdiv_and_lubm_flags_default_to_the_serde_defaults() {
```

```rust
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

```

Fails without: `lsqb_numbers_and_strings_give_one_spec_hash`: `Serialize` for `LsqbScale` writing a number for a number-like scale (the two forms would then serialise alike only by luck), or `visit_f64` missing (`1.0` refused).
Fails without: `lsqb_spec_hash_moves_with_the_scale_and_the_queries`: `skip_serializing_if = "Option::is_none"` removed from `queries` (the YAML then holds `queries: null`).
Fails without: `lsqb_spec_rejects_an_empty_or_repeating_query_list`: the `| GeneratorSpec::Lsqb(spec) => spec.validate()` arm removed from `validate_generator`, or either message in `LsqbSpec::validate` changed.
Fails without: `lsqb_flags_parse_to_the_spec_its_yaml_gives`: `value_delimiter = ','` removed from `LsqbSpec::queries` (`q2,q3` is then one unknown value), or the `scale` field not required.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --features clap --lib -- lsqb`

Expected: the build fails with `error[E0433]: failed to resolve: use of undeclared type `LsqbSpec`` and `error[E0599]: no variant or associated item named `Lsqb` found for enum `GeneratorSpec``.

- [ ] **Step 3: Implement**

(a) In `kermit-bench/src/definition.rs`, replace the doc comment of `GeneratorSpec`

```rust
/// A declarative generator spec. Tagged on the `kind` field
/// (`kind: watdiv`, `kind: watdiv-basic`, `kind: lubm`, `kind: snap`,
/// `kind: h2o` or `kind: job`). Each variant wraps its kind's spec struct,
```

with

```rust
/// A declarative generator spec. Tagged on the `kind` field
/// (`kind: watdiv`, `kind: watdiv-basic`, `kind: lubm`, `kind: snap`,
/// `kind: h2o`, `kind: job` or `kind: lsqb`). Each variant wraps its kind's spec struct,
```

and replace the last variant

```rust
    /// Drives the Join Order Benchmark generator
    /// (`kermit_generate::job::JobGenerator`).
    Job(JobSpec),
}
```

with

```rust
    /// Drives the Join Order Benchmark generator
    /// (`kermit_generate::job::JobGenerator`).
    Job(JobSpec),
    /// Drives the LSQB generator (`kermit_generate::lsqb::LsqbGenerator`).
    Lsqb(LsqbSpec),
}
```

(b) Insert this struct immediately before the doc comment line `/// The fields of `kind: h2o`: the H2O generator`:

```rust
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

```

(c) Insert this impl immediately before the line `impl H2oSpec {`:

```rust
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
                return Err("lsqb generator queries list must be non-empty if provided (omit to \
                            run all four)"
                    .to_string());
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

```

(d) Replace

```rust
impl From<JobSpec> for GeneratorSpec {
    fn from(spec: JobSpec) -> Self { Self::Job(spec) }
}
```

with

```rust
impl From<JobSpec> for GeneratorSpec {
    fn from(spec: JobSpec) -> Self { Self::Job(spec) }
}

impl From<LsqbSpec> for GeneratorSpec {
    fn from(spec: LsqbSpec) -> Self { Self::Lsqb(spec) }
}
```

(e) In `validate_generator`, replace

```rust
        | GeneratorSpec::Job(spec) => spec.validate(),
    };
```

with

```rust
        | GeneratorSpec::Job(spec) => spec.validate(),
        | GeneratorSpec::Lsqb(spec) => spec.validate(),
    };
```

(f) In `kermit-bench/src/lib.rs`, replace

```rust
        BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec, JobSpec, LubmSpec, QueryDefinition,
        RelationSource, SnapGraph, SnapQuery, SnapSpec, WatdivBasicSpec, WatdivSpec,
        WatdivStressSpec, DEFAULT_H2O_SEED, DEFAULT_LUBM_ONTOLOGY, H2O_MIN_SCALE,
```

with

```rust
        BenchmarkDefinition, GeneratorSpec, H2oOrder, H2oSpec, JobSpec, LsqbQuery, LsqbScale,
        LsqbSpec, LubmSpec, QueryDefinition, RelationSource, SnapGraph, SnapQuery, SnapSpec,
        WatdivBasicSpec, WatdivSpec, WatdivStressSpec, DEFAULT_H2O_SEED, DEFAULT_LUBM_ONTOLOGY,
        H2O_MIN_SCALE,
```

(g) In `kermit/src/materialize.rs`, the exhaustive matches over `GeneratorSpec` need an arm so the binary compiles. In `dispatch`, replace

```rust
        | GeneratorSpec::Job(spec) => {
            regenerate::<Job>(spec, clear, bench_name, out_dir, spec_hash)
        },
    }
}
```

with

```rust
        | GeneratorSpec::Job(spec) => {
            regenerate::<Job>(spec, clear, bench_name, out_dir, spec_hash)
        },
        | GeneratorSpec::Lsqb(_) => anyhow::bail!("the lsqb generator is not wired yet"),
    }
}
```

and in `kind_name`, replace

```rust
        | GeneratorSpec::Job(_) => Job::KIND,
```

with

```rust
        | GeneratorSpec::Job(_) => Job::KIND,
        | GeneratorSpec::Lsqb(_) => "lsqb",
```

These two arms are temporary: story 6 replaces them with `regenerate::<Lsqb>` and `Lsqb::KIND`, when the kind exists.

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --features clap && cargo build -p kermit-bench && cargo clippy -p kermit-bench --all-targets --features clap -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo build -p kermit'`

Expected: every `kermit-bench` test passes (the four new `lsqb_*` tests in `lib` among them; `spec_hashes` is unchanged because no YAML carries `kind: lsqb` yet), clippy and rustdoc print no warning, and the `kermit` build finishes with no error.

- [ ] **Step 5: Commit**

```bash
direnv exec . cargo fmt --all
git commit -m "feat(kermit-bench): kind: lsqb spec (LsqbSpec, GeneratorSpec::Lsqb)" -- kermit-bench/src/definition.rs kermit-bench/src/lib.rs kermit/src/materialize.rs
```

## Story 2: `RelationSink::open_many`

- **Developer:** intermediate-dev
- **Files:** `kermit-generate/src/sink.rs`, `kermit-generate/src/lib.rs`
- **Interfaces:** exposes `RelationSink::open_many`, `RelationWriters::{write_batch, finish}`; uses nothing from other stories
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate --lib sink && cargo test -p kermit-generate --test run'`
- **Review:** deep (the shared generator layer; every kind's output goes through the sink)

LSQB's one streaming pass over the archive feeds seventeen relations at once, but `RelationSink::open` lends the sink to one writer at a time. This story adds `RelationSink::open_many`, which starts every relation a slice of headers names and returns a `RelationWriters` that appends a batch to relation `i` and finishes them all together, and re-exports `RelationWriters` from the crate root. The name checks `open` makes (a well-formed name, not already written) move into one private helper that both paths call, so `open`'s behaviour and messages do not change; `open_many` adds a third refusal, a name repeated within `headers`, and makes every check before it creates a file. A `RelationWriters` dropped without `finish` records nothing and leaves no file, because each `ParquetWriter` removes its own `.part` on drop. No other generator changes. The code holds no landmine marker.

### Task 2.1: `open_many` and `RelationWriters`

**Files:**
- Modify: `kermit-generate/src/sink.rs` (the name checks in `open`; a helper and `open_many` in `impl RelationSink`; `RelationWriters` after `RelationWriter`'s `Debug` impl; tests appended to `mod tests`)
- Modify: `kermit-generate/src/lib.rs` (the `sink::{…}` re-export)
- Test: `kermit-generate/src/sink.rs`

- [ ] **Step 1: Write the failing tests**

Append these inside `mod tests` of `kermit-generate/src/sink.rs`, after the last test (`a_relation_writer_debugs_its_relation`) and before the module's closing brace. They use the module's existing `header`, `pairs`, `fs`, `read_parquet` and `sha256_hex` (through `use super::*`).

```rust
    /// Row `i` of the relation whose salt is `salt`; two columns, so it
    /// fits `header`.
    fn row(salt: usize, i: usize) -> Vec<usize> { vec![i, (i * 7 + salt) % 1000] }

    /// Rows `start..start + count` of the relation whose salt is `salt`.
    fn rows(salt: usize, start: usize, count: usize) -> Tuples {
        Tuples::from(
            (start..start + count)
                .map(|i| row(salt, i))
                .collect::<Vec<_>>(),
        )
    }

    /// `(name, salt, rows in each of three batches)`. The totals straddle
    /// `ParquetWriter`'s 2^16-row chunk, and `beta`'s middle batch is empty.
    const SHAPES: [(&str, usize, [usize; 3]); 3] = [
        ("alpha", 1, [30_000, 30_000, 10_000]),
        ("beta", 2, [2, 0, 3]),
        ("gamma", 3, [50_000, 50_000, 40_001]),
    ];

    /// The names of the files in `dir`, sorted.
    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn open_many_matches_open_one_relation_at_a_time() {
        let many_dir = tempfile::tempdir().unwrap();
        let mut many = RelationSink::new(many_dir.path());
        let headers: Vec<RelationHeader> =
            SHAPES.iter().map(|(name, ..)| header(name)).collect();
        let mut writers = many.open_many(&headers).unwrap();
        let mut start = [0usize; 3];
        for step in 0..3 {
            for (index, (_, salt, sizes)) in SHAPES.iter().enumerate() {
                let batch = rows(*salt, start[index], sizes[step]);
                start[index] += sizes[step];
                writers.write_batch(index, &batch).unwrap();
            }
        }
        writers.finish().unwrap();

        let one_dir = tempfile::tempdir().unwrap();
        let mut one = RelationSink::new(one_dir.path());
        for (name, salt, sizes) in SHAPES {
            let mut writer = one.open(&header(name)).unwrap();
            writer
                .write_batch(&rows(salt, 0, sizes.iter().sum()))
                .unwrap();
            writer.finish().unwrap();
        }

        for (name, ..) in SHAPES {
            let file = format!("{name}.parquet");
            assert_eq!(
                fs::read(many_dir.path().join(&file)).unwrap(),
                fs::read(one_dir.path().join(&file)).unwrap(),
                "{file} differs between open_many and open"
            );
        }
        assert_eq!(many.records(), one.records());
        assert_eq!(
            many.records().iter().map(|r| r.rows).collect::<Vec<_>>(),
            [70_000, 5, 140_001]
        );
        assert_eq!(files(many_dir.path()).len(), 3, "a .part file was left");
    }
```

Fails without: `open_many_matches_open_one_relation_at_a_time`: `write_batch` appending to the wrong writer (say always `parts[0]`), or `finish` finishing fewer than all the writers, or recording them in another order, makes the records or a file differ.

```rust
    #[test]
    fn open_many_records_in_header_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let headers = [header("gamma"), header("alpha"), header("beta")];
        let mut writers = sink.open_many(&headers).unwrap();
        for (index, salt) in [(0usize, 3usize), (1, 1), (2, 2)] {
            writers.write_batch(index, &rows(salt, 0, 4)).unwrap();
        }
        // Nothing is recorded until `finish`.
        assert_eq!(
            files(dir.path()),
            ["alpha.parquet.part", "beta.parquet.part", "gamma.parquet.part"]
        );
        writers.finish().unwrap();

        let names: Vec<&str> = sink.records().iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["gamma", "alpha", "beta"]);
        for (record, (head, salt)) in sink.records().iter().zip([
            (&headers[0], 3usize),
            (&headers[1], 1),
            (&headers[2], 2),
        ]) {
            let file = dir.path().join(format!("{}.parquet", record.name));
            assert_eq!(record.rows, 4);
            assert_eq!(record.columns, head.attrs());
            assert_eq!(record.sha256, sha256_hex(&file).unwrap());
            assert_eq!(read_parquet(&file).unwrap(), (head.clone(), rows(salt, 0, 4)));
        }
        assert_eq!(
            files(dir.path()),
            ["alpha.parquet", "beta.parquet", "gamma.parquet"]
        );
    }
```

Fails without: `open_many_records_in_header_order`: `finish` pushing the records in another order (sorted by name, say) breaks the name list; `finish` skipping `sha256_hex` or the row count breaks the record fields; an `open_many` that records at open time instead of `finish` leaves the `.part`-only listing wrong.

```rust
    #[test]
    fn open_many_refuses_a_repeated_name_before_any_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let headers = [header("alpha"), header("beta"), header("alpha")];
        let Err(err) = sink.open_many(&headers) else {
            panic!("a repeated name was accepted");
        };
        assert_eq!(err.to_string(), "the relation \"alpha\" is named twice");
        assert!(files(dir.path()).is_empty(), "a file was created");
        assert!(sink.records().is_empty());
    }

    #[test]
    fn open_many_refuses_a_written_name_before_any_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        sink.write(&header("alpha"), &pairs()).unwrap();
        let Err(err) = sink.open_many(&[header("beta"), header("alpha")]) else {
            panic!("a name already written was accepted");
        };
        assert_eq!(err.to_string(), "the relation \"alpha\" was already written");
        assert_eq!(
            files(dir.path()),
            ["alpha.parquet"],
            "beta was created before alpha was refused"
        );
        assert_eq!(sink.records().len(), 1);
    }

    #[test]
    fn open_many_refuses_a_bad_name_before_any_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let Err(err) = sink.open_many(&[header("alpha"), header("Beta")]) else {
            panic!("an uppercase name was accepted");
        };
        assert!(err.to_string().contains("[a-z][a-z0-9_]*"), "{err}");
        assert!(
            files(dir.path()).is_empty(),
            "alpha was created before Beta was refused"
        );
    }
```

Fails without: `open_many_refuses_a_repeated_name_before_any_file`: the repeated-name check removed, so the second `alpha` truncates the first's `.part` and `open_many` succeeds. `open_many_refuses_a_written_name_before_any_file`: the `check_unwritten` call removed from `open_many` (or run inside the creating loop), so `beta.parquet.part` exists or the call succeeds. `open_many_refuses_a_bad_name_before_any_file`: the name check moved into the creating loop, which leaves `alpha.parquet.part` behind until the error drops it, or removed, which accepts `Beta`.

```rust
    #[test]
    fn a_failed_create_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        // A positional header passes the name checks and fails in
        // `ParquetWriter::create`, after `alpha`'s writer was opened.
        let positional = RelationHeader::new_positional("beta", 2);
        let Err(err) = sink.open_many(&[header("alpha"), positional]) else {
            panic!("a positional header was accepted");
        };
        let message = format!("{err:#}");
        assert!(message.contains("beta.parquet"), "{message}");
        assert!(files(dir.path()).is_empty(), "alpha's .part was left");
        assert!(sink.records().is_empty());
        sink.open_many(&[header("alpha")]).unwrap();
    }

    #[test]
    fn write_batch_past_the_end_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let mut writers = sink
            .open_many(&[header("alpha"), header("beta"), header("gamma")])
            .unwrap();
        let err = writers.write_batch(3, &pairs()).unwrap_err();
        assert_eq!(err.to_string(), "no open relation at index 3 (3 open)");
        // The error is not sticky: the writers still finish.
        writers.write_batch(2, &pairs()).unwrap();
        writers.finish().unwrap();
        assert_eq!(sink.records().len(), 3);
        assert_eq!(sink.records()[2].rows, 2);
    }

    #[test]
    fn dropped_relation_writers_record_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let mut writers = sink.open_many(&[header("alpha"), header("beta")]).unwrap();
        writers.write_batch(0, &pairs()).unwrap();
        writers.write_batch(1, &pairs()).unwrap();
        assert_eq!(files(dir.path()), ["alpha.parquet.part", "beta.parquet.part"]);
        drop(writers);
        assert!(files(dir.path()).is_empty(), "a dropped writer left a file");
        assert!(sink.records().is_empty());

        let mut again = sink.open_many(&[header("alpha"), header("beta")]).unwrap();
        again.write_batch(0, &pairs()).unwrap();
        again.write_batch(1, &pairs()).unwrap();
        again.finish().unwrap();
        assert_eq!(sink.records().len(), 2, "the names must be free again");
    }

    #[test]
    fn a_relation_writers_debugs_its_relations() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let writers = sink.open_many(&[header("alpha"), header("beta")]).unwrap();
        let shown = format!("{writers:?}");
        assert!(shown.contains("RelationWriters"), "{shown}");
        assert!(shown.contains("\"alpha\", \"beta\""), "{shown}");
    }
```

Fails without: `a_failed_create_leaves_no_file`: collecting the writers with `mem::forget`, or creating `alpha` outside the `parts` vector, so the early return does not drop it and `alpha.parquet.part` stays. `write_batch_past_the_end_is_an_error`: indexing `parts[relation]` directly panics instead of returning the error; a bounds check that poisons the writers makes the later `finish` fail. `dropped_relation_writers_record_nothing`: recording in `open_many`, or a `RelationWriters` that renames in `Drop`, makes the records or files non-empty after the drop. `a_relation_writers_debugs_its_relations`: no `Debug` impl fails to compile; one without the names fails the second assertion.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib sink`

Expected: the test build fails with `error[E0599]: no method named `open_many` found for struct `RelationSink` in the current scope` (once per test that calls it).

- [ ] **Step 3: Implement**

Edit 1, in `kermit-generate/src/sink.rs`: `open` calls the shared helper. Replace these exact lines in `RelationSink::open`:

```rust
        let name = header.name();
        check_relation_name(name)?;
        if self.records.iter().any(|record| record.name == name) {
            bail!("the relation {name:?} was already written");
        }
        let path = self.out_dir.join(format!("{name}.parquet"));
```

with:

```rust
        let name = header.name();
        self.check_unwritten(name)?;
        let path = self.out_dir.join(format!("{name}.parquet"));
```

Edit 2, in the same `impl RelationSink`: insert the helper and `open_many` between `open` and `write`, that is, directly after the `Ok(RelationWriter { … })` / closing brace of `open` and before the `/// Writes a whole relation:` doc comment of `write`:

```rust
    /// Checks that `name` is a well-formed relation name that no finished
    /// relation uses yet. The one set of checks `open` and `open_many` share.
    fn check_unwritten(&self, name: &str) -> anyhow::Result<()> {
        check_relation_name(name)?;
        if self.records.iter().any(|record| record.name == name) {
            bail!("the relation {name:?} was already written");
        }
        Ok(())
    }

    /// Starts every relation `headers` names, all open at once, so that one
    /// pass over a source can feed them all. `RelationWriters::write_batch`
    /// takes the index of the header whose relation a batch extends.
    ///
    /// # Errors
    ///
    /// Fails, before creating any file, on a name that does not match
    /// `[a-z][a-z0-9_]*`, a name already written, or a name repeated within
    /// `headers` (`the relation {name:?} is named twice`). It also fails if
    /// `ParquetWriter::create` does for any header, e.g. a positional one;
    /// the files already started are then removed.
    pub fn open_many(
        &mut self, headers: &[RelationHeader],
    ) -> anyhow::Result<RelationWriters<'_>> {
        for (index, header) in headers.iter().enumerate() {
            let name = header.name();
            self.check_unwritten(name)?;
            if headers[..index].iter().any(|earlier| earlier.name() == name) {
                bail!("the relation {name:?} is named twice");
            }
        }
        let mut parts = Vec::with_capacity(headers.len());
        for header in headers {
            let name = header.name();
            let path = self.out_dir.join(format!("{name}.parquet"));
            let writer = ParquetWriter::create(&path, header)
                .with_context(|| format!("creating the relation {name:?} at {}", path.display()))?;
            parts.push(OpenRelation {
                writer,
                header: header.clone(),
                path,
            });
        }
        Ok(RelationWriters { sink: self, parts })
    }

```

Edit 3: insert `RelationWriters` after `RelationWriter`'s `Debug` impl, directly before the `/// Checks \`name\` against \`[a-z][a-z0-9_]*\`, by hand` doc comment of `check_relation_name`:

```rust
/// One relation of a [`RelationWriters`]: its writer, its header and its
/// final path.
struct OpenRelation {
    writer: ParquetWriter,
    header: RelationHeader,
    path: PathBuf,
}

/// Several relations being written at once; see [`RelationSink::open_many`].
///
/// The writers are indexed by the position of their header in the slice
/// `open_many` was given. A `RelationWriters` dropped without
/// [`finish`](Self::finish) records nothing and leaves no file behind.
pub struct RelationWriters<'a> {
    sink: &'a mut RelationSink,
    parts: Vec<OpenRelation>,
}

impl RelationWriters<'_> {
    /// Appends `batch`'s rows to the relation `headers[relation]` named.
    /// Batch boundaries do not show in the file, and an empty batch is a
    /// no-op at any arity.
    ///
    /// # Errors
    ///
    /// Fails if `relation` is past the last header
    /// (`no open relation at index {relation} ({count} open)`), and as
    /// `RelationWriter::write_batch` does otherwise. After an error from a
    /// relation's writer that relation refuses further batches.
    pub fn write_batch(&mut self, relation: usize, batch: &Tuples) -> anyhow::Result<()> {
        let count = self.parts.len();
        let Some(part) = self.parts.get_mut(relation) else {
            bail!("no open relation at index {relation} ({count} open)");
        };
        part.writer.write_batch(batch).with_context(|| {
            format!(
                "writing the relation {:?} to {}",
                part.header.name(),
                part.path.display()
            )
        })
    }

    /// Finishes every file, hashes it, and records the relations in the
    /// sink in header order.
    ///
    /// # Errors
    ///
    /// Fails if any file cannot be finished or hashed. Nothing is recorded
    /// then, and the files of the relations after the failing one are
    /// removed; the ones already renamed stay on disk, unrecorded.
    pub fn finish(self) -> anyhow::Result<()> {
        let Self { sink, parts } = self;
        let mut records = Vec::with_capacity(parts.len());
        for OpenRelation {
            writer,
            header,
            path,
        } in parts
        {
            let rows = writer.finish().with_context(|| {
                format!("finishing the relation {:?} at {}", header.name(), path.display())
            })?;
            let sha256 = sha256_hex(&path).with_context(|| format!("hashing {}", path.display()))?;
            records.push(RelationRecord {
                name: header.name().to_string(),
                columns: header.attrs().to_vec(),
                rows,
                sha256,
            });
        }
        sink.records.extend(records);
        Ok(())
    }
}

/// Shows the relations' names, but not the writers or the sink they borrow.
impl std::fmt::Debug for RelationWriters<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RelationWriters")
            .field(
                "relations",
                &self
                    .parts
                    .iter()
                    .map(|part| part.header.name())
                    .collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

```

Edit 4, in `kermit-generate/src/lib.rs`: replace this line in the `pub use { … }` block

```rust
    sink::{RelationRecord, RelationSink, RelationWriter},
```

with

```rust
    sink::{RelationRecord, RelationSink, RelationWriter, RelationWriters},
```

Then run `direnv exec . cargo fmt --all` and keep what it reformats in these two files (the line wrapping above is a best guess at its output).

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate --lib sink && cargo test -p kermit-generate --test run'`

Expected: `test result: ok.` for the lib filter, with the nine new tests (`open_many_matches_open_one_relation_at_a_time`, `open_many_records_in_header_order`, the three `open_many_refuses_…`, `a_failed_create_leaves_no_file`, `write_batch_past_the_end_is_an_error`, `dropped_relation_writers_record_nothing`, `a_relation_writers_debugs_its_relations`) and the seven existing sink tests passing, then `test result: ok.` for `--test run`, whose tests drive `open` and `write` through `run` and so show their behaviour unchanged.

- [ ] **Step 5: Commit**

No new files, so no `git add -N`.

```bash
git commit -m "feat(generate): RelationSink::open_many feeds many relations in one pass" -- kermit-generate/src/sink.rs kermit-generate/src/lib.rs
```

## Story 3: Pins, schema, source and the row parser

- **Developer:** intermediate-dev
- **Files:** `kermit-generate/Cargo.toml`, `kermit-generate/src/lib.rs`, `kermit-generate/src/lsqb/mod.rs`, `kermit-generate/src/lsqb/pins.rs`, `kermit-generate/src/lsqb/schema.rs`, `kermit-generate/src/lsqb/csv.rs`
- **Interfaces:** exposes `LsqbSource`, `archive_name`, `top_dir`, the pins items (public); `Table`, `RelationDef`, `RELATIONS`, `Emit`, `Feed`, `FEEDS`, `rule`, `query_description`, `relations_read_by`, `check_header`, `split_row`, `parse_id` (crate-private); uses `LsqbScale`, `LsqbQuery` (S1)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib lsqb`
- **Review:** deep (the table-to-relation mapping and the rules decide every count)

This story lays the data layer of the LSQB generator and nothing that streams yet. It adds `zstd` and `tar` to `kermit-generate`, registers `pub mod lsqb;`, and builds `kermit-generate/src/lsqb/` from four small files: `pins.rs` (the pinned archive digests, the embedded example archive and the counts LSQB publishes, all copied from the spec, never measured here), `mod.rs` (the module doc, `LsqbSource`, `archive_name`, `top_dir`), `schema.rs` (the 14 source tables, the 17 relations, the table-to-relation feeds and the four rules, all as data) and `csv.rs` (the header check, the field splitter and the id parser, each error naming the archive entry and line). Each file is tested on its own: the embedded archive against its digest, the feeds against an independent copy of the spec's source columns, the rules by parsing them with `kermit-parser`, and every parser error by its exact message. Because the streaming pass that reads `schema` and `csv` arrives with `LsqbGenerator` in Story 4, those two modules are declared with a temporary `#[allow(dead_code)]` that Story 4 removes, as is the one on `VENDORED_EXAMPLE`. No landmine marker occurs in this story's code.

### Task 3.1: Dependencies, the module and the pins

**Files:**
- Modify: `kermit-generate/Cargo.toml`
- Modify: `kermit-generate/src/lib.rs`
- Create: `kermit-generate/src/lsqb/mod.rs`
- Create: `kermit-generate/src/lsqb/pins.rs`
- Test: `kermit-generate/src/lsqb/pins.rs`

- [ ] **Step 1: Write the failing test**

Wire the module and the two dependencies first. In `kermit-generate/Cargo.toml`, replace the line

```
sqlparser = { version = "0.63.0", features = ["visitor"] }
```

with

```toml
sqlparser = { version = "0.63.0", features = ["visitor"] }
tar = { version = "0.4", default-features = false }
zstd = "0.13"
```

In `kermit-generate/src/lib.rs`, replace the lines

```
//! - [`job`]: the Join Order Benchmark over IMDb (#97).
//! - [`snap`]: SNAP community graphs (#96).
```

with

```rust
//! - [`job`]: the Join Order Benchmark over IMDb (#97).
//! - [`lsqb`]: LSQB's subgraph queries over the LDBC SNB social network.
//! - [`snap`]: SNAP community graphs (#96).
```

and replace the lines

```
pub mod job;
mod meta;
```

with

```rust
pub mod job;
pub mod lsqb;
mod meta;
```

Create `kermit-generate/src/lsqb/mod.rs`:

```rust
//! LSQB, the large-scale subgraph query benchmark, over the LDBC SNB social
//! network.
//!
//! The generator reads one pinned `merged-fk` archive (LDBC's
//! `social-network-sf{SF}-merged-fk.tar.zst`, or the `example` archive that
//! kermit embeds) and writes the binary and unary relations LSQB's queries Q1
//! to Q4 read, each query with the count LSQB publishes for it.
//!
//! - `pins`: the digest of every archive, the embedded example, and the
//!   published counts. Nothing in it is fetched or computed at run time.
//! - `schema`: which CSV file feeds which relation, and the four rules, as
//!   data.
//! - `csv`: the row parser of the pipe-delimited files.
//! - [`LsqbSource`]: where the archive comes from.

mod pins;
```

Create `kermit-generate/src/lsqb/pins.rs` with only its module doc and tests:

```rust
//! What an LSQB run is checked against: where LDBC serves the archives, the
//! SHA-256 of each, the `example` archive kermit embeds, and the counts LSQB
//! publishes for each scale factor. Nothing here is fetched or computed at
//! run time.

#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_bench::{LsqbQuery, LsqbScale},
        sha2::{Digest, Sha256},
        std::collections::HashSet,
    };

    /// Lowercase hex, as `bench fetch` compares digests.
    fn hex(bytes: &[u8]) -> String {
        use std::fmt::Write as _;
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            write!(out, "{byte:02x}").expect("writing to a String never fails");
        }
        out
    }

    #[test]
    fn the_embedded_example_matches_its_pin() {
        let mut hasher = Sha256::new();
        hasher.update(VENDORED_EXAMPLE);
        assert_eq!(hex(&hasher.finalize()), VENDORED_SHA256);
    }

    #[test]
    fn every_scale_has_a_lowercase_hex_digest() {
        for scale in LsqbScale::ALL {
            let digest = archive_sha256(scale);
            assert_eq!(digest.len(), 64, "{scale}");
            assert!(
                digest
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                "{scale}: {digest}"
            );
        }
    }

    #[test]
    fn the_digests_are_all_different() {
        let digests: HashSet<&str> = LsqbScale::ALL.into_iter().map(archive_sha256).collect();
        assert_eq!(digests.len(), LsqbScale::ALL.len());
        assert_eq!(archive_sha256(LsqbScale::Example), VENDORED_SHA256);
    }

    #[test]
    fn published_counts_match_the_spec_table() {
        let row = |scale| LsqbQuery::ALL.map(|query| published_count(scale, query));
        assert_eq!(row(LsqbScale::Example), [8, 3, 6, 8]);
        assert_eq!(row(LsqbScale::Sf0_1), [8773828, 82990, 30456, 784511]);
        assert_eq!(row(LsqbScale::Sf1), [
            221636419, 1085627, 753570, 14836038
        ]);
        assert_eq!(row(LsqbScale::Sf300), [
            125171172305,
            339888678,
            888232530,
            7977229449
        ]);
    }

    #[test]
    fn counts_grow_with_the_scale_factor() {
        // A transposed row or a mistyped digit breaks the order of the real
        // scale factors (the example is a toy graph and comes first).
        for query in LsqbQuery::ALL {
            let counts: Vec<u64> = LsqbScale::ALL
                .into_iter()
                .map(|scale| published_count(scale, query))
                .collect();
            assert!(
                counts.windows(2).all(|pair| pair[0] < pair[1]),
                "{}: {counts:?}",
                query.name()
            );
        }
    }
}
```

Fails without: the_embedded_example_matches_its_pin: a changed byte in `kermit-generate/vendor/lsqb/social-network-sfexample-merged-fk.tar.zst`, or a changed digit in `VENDORED_SHA256`.
Fails without: every_scale_has_a_lowercase_hex_digest: a digest that is truncated, upper-cased or has a stray character.
Fails without: the_digests_are_all_different: `archive_sha256` returning one scale's digest for another (a pasted row), or `Example` not returning `VENDORED_SHA256`.
Fails without: published_counts_match_the_spec_table: any digit of the four checked rows changed in `published_count`.
Fails without: counts_grow_with_the_scale_factor: two scale factors' rows swapped, or a digit dropped, in any column of `published_count`.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib lsqb::pins`

Expected: it fails to compile. The errors are `error[E0425]: cannot find function \`archive_sha256\` in this scope`, the same for `published_count`, and `error[E0425]: cannot find value \`VENDORED_EXAMPLE\` in this scope` (and `VENDORED_SHA256`), all in `kermit-generate/src/lsqb/pins.rs`.

- [ ] **Step 3: Implement**

In `kermit-generate/src/lsqb/pins.rs`, insert the following between the module doc and `#[cfg(test)]` (the anchor is the line `#[cfg(test)]`, which occurs once):

```rust
use kermit_bench::{LsqbQuery, LsqbScale};

/// Where LDBC serves the archives:
/// `{LDBC_BASE}/social-network-sf{SF}-merged-fk.tar.zst`.
pub const LDBC_BASE: &str = "https://datasets.ldbcouncil.org/lsqb";

/// SHA-256 (lowercase hex) of the embedded `example` archive, checked against
/// the embedded bytes by a unit test. The bytes are the pin, not the command
/// in `vendor/lsqb/README.md`.
pub const VENDORED_SHA256: &str =
    "33a580e99d74841f9d607f55668a743306daab66d6da8cfdb190f90c68dd90f9";

/// The `example` archive, embedded so that `scale: example` reads no file at
/// run time. LDBC does not host this scale factor.
// Read by the generator's streaming pass (Story 4), which removes this allow.
#[allow(dead_code)]
pub(crate) const VENDORED_EXAMPLE: &[u8] =
    include_bytes!("../../vendor/lsqb/social-network-sfexample-merged-fk.tar.zst");

/// The upstream file and commit the published counts are read from;
/// `meta.json` records it.
pub const COUNTS_SOURCE: &str = "ldbc/lsqb expected-output/expected-output.csv at \
                                 3e455f6255cbbf017f0bcb0144b50d3f1b582f58";

/// The pinned SHA-256 (64 lowercase hex characters) of `scale`'s archive.
///
/// The remote digests were measured by downloading each archive once from
/// [`LDBC_BASE`] on 2026-11-11; `Example` is [`VENDORED_SHA256`].
pub fn archive_sha256(scale: LsqbScale) -> &'static str {
    match scale {
        | LsqbScale::Example => VENDORED_SHA256,
        | LsqbScale::Sf0_1 => "1b7a44c23b4adf7ddb0407cb194f33bf6f7c5ccc81b5e7fa1a67e88c1b2bcbd1",
        | LsqbScale::Sf0_3 => "b5468702e77502ff4949b48b5786274053a4c70ff96e32e747841bfd6a406e5b",
        | LsqbScale::Sf1 => "0d56264a388720addeb30cc6d5cd15f52c22505b87cc6cbff448ae4f30c2615d",
        | LsqbScale::Sf3 => "8ec285f7c1228739edce1c2abd8c506a76db1ddaba5b506d73d6cd1879523d31",
        | LsqbScale::Sf10 => "4f258746e0df49074edc6e79f41e6e2dbb3eef602714e2004c86b523553321bd",
        | LsqbScale::Sf30 => "25ed48bc0f6d99af8d277d23a29411d5ec1f8c142b409d7efff6c723793f89e1",
        | LsqbScale::Sf100 => "ecb5166b00de180d7697e083756c7053b7c02fbf7e8ae3a82b209a70d643b822",
        | LsqbScale::Sf300 => "5afded8874552162c88f1ffef01083be5901a2e01c5d80ee27671b619d674e8d",
    }
}

/// The count LSQB publishes for `query` at `scale`
/// (`expected-output/expected-output.csv`, see [`COUNTS_SOURCE`]).
pub fn published_count(scale: LsqbScale, query: LsqbQuery) -> u64 {
    let [q1, q2, q3, q4] = match scale {
        | LsqbScale::Example => [8, 3, 6, 8],
        | LsqbScale::Sf0_1 => [8773828, 82990, 30456, 784511],
        | LsqbScale::Sf0_3 => [45515831, 277454, 140736, 3461431],
        | LsqbScale::Sf1 => [221636419, 1085627, 753570, 14836038],
        | LsqbScale::Sf3 => [817102702, 3340333, 3186204, 50077955],
        | LsqbScale::Sf10 => [3113376721, 11407928, 15028644, 191214151],
        | LsqbScale::Sf30 => [10492206756, 34873120, 60722082, 654535635],
        | LsqbScale::Sf100 => [38292918372, 115430115, 255675126, 2428631485],
        | LsqbScale::Sf300 => [125171172305, 339888678, 888232530, 7977229449],
    };
    match query {
        | LsqbQuery::Q1 => q1,
        | LsqbQuery::Q2 => q2,
        | LsqbQuery::Q3 => q3,
        | LsqbQuery::Q4 => q4,
    }
}

```

Then, in `kermit-generate/src/lsqb/mod.rs`, replace the line

```
mod pins;
```

with

```rust
mod pins;

pub use pins::{archive_sha256, published_count, COUNTS_SOURCE, LDBC_BASE, VENDORED_SHA256};
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo fmt -p kermit-generate && cargo test -p kermit-generate --lib lsqb::pins'`

Expected: `running 5 tests`, the five `lsqb::pins::tests::*` tests `ok`, and `test result: ok. 5 passed`. (The first run fetches `tar`; it needs the network or a populated registry cache.)

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/src/lsqb/mod.rs kermit-generate/src/lsqb/pins.rs
git commit -m "feat(kermit-generate): LSQB pins: archive digests, published counts, the embedded example" -- kermit-generate/Cargo.toml kermit-generate/src/lib.rs kermit-generate/src/lsqb/mod.rs kermit-generate/src/lsqb/pins.rs
```

### Task 3.2: `LsqbSource`, `archive_name` and `top_dir`

**Files:**
- Modify: `kermit-generate/src/lsqb/mod.rs`
- Test: `kermit-generate/src/lsqb/mod.rs`

- [ ] **Step 1: Write the failing test**

Append to `kermit-generate/src/lsqb/mod.rs`:

```rust

#[cfg(test)]
mod tests {
    use {super::*, kermit_bench::LsqbScale};

    const ARCHIVE_SF0_1: &str = "social-network-sf0.1-merged-fk.tar.zst";

    #[test]
    fn example_is_vendored_and_a_mirror_is_ignored() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Example, None),
            LsqbSource::Vendored
        );
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Example, Some("http://127.0.0.1:1")),
            LsqbSource::Vendored
        );
    }

    #[test]
    fn a_remote_scale_reads_ldbcs_host_and_its_pinned_digest() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Sf0_1, None),
            LsqbSource::Remote {
                url: format!("https://datasets.ldbcouncil.org/lsqb/{ARCHIVE_SF0_1}"),
                sha256: archive_sha256(LsqbScale::Sf0_1).to_string(),
            }
        );
        for scale in LsqbScale::ALL.into_iter().skip(1) {
            let LsqbSource::Remote { url, sha256 } = LsqbSource::for_scale(scale, None) else {
                panic!("{scale} must be remote");
            };
            assert_eq!(url, format!("{LDBC_BASE}/{}", archive_name(scale)));
            assert_eq!(sha256, archive_sha256(scale));
        }
    }

    #[test]
    fn a_mirror_replaces_the_host_and_keeps_the_digest() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Sf1, Some("http://127.0.0.1:8080/lsqb")),
            LsqbSource::Remote {
                url: "http://127.0.0.1:8080/lsqb/social-network-sf1-merged-fk.tar.zst".to_string(),
                sha256: archive_sha256(LsqbScale::Sf1).to_string(),
            }
        );
    }

    #[test]
    fn trailing_slashes_on_a_mirror_are_trimmed() {
        for mirror in ["http://m:1/", "http://m:1//", "http://m:1"] {
            let LsqbSource::Remote { url, .. } =
                LsqbSource::for_scale(LsqbScale::Sf0_1, Some(mirror))
            else {
                panic!("SF 0.1 must be remote");
            };
            assert_eq!(url, format!("http://m:1/{ARCHIVE_SF0_1}"), "{mirror}");
        }
    }

    #[test]
    fn archive_and_top_dir_names_follow_the_scale() {
        assert_eq!(archive_name(LsqbScale::Sf0_1), ARCHIVE_SF0_1);
        assert_eq!(top_dir(LsqbScale::Sf0_1), "social-network-sf0.1-merged-fk");
        assert_eq!(
            archive_name(LsqbScale::Example),
            "social-network-sfexample-merged-fk.tar.zst"
        );
        assert_eq!(
            top_dir(LsqbScale::Sf300),
            "social-network-sf300-merged-fk"
        );
    }
}
```

Fails without: example_is_vendored_and_a_mirror_is_ignored: the `Example` early return in `for_scale` (the mirror would turn it into a `Remote`), or the mirror applied to it.
Fails without: a_remote_scale_reads_ldbcs_host_and_its_pinned_digest: `LDBC_BASE` or `archive_sha256(scale)` missing from `for_scale`, or the file name built from anything but `archive_name`.
Fails without: a_mirror_replaces_the_host_and_keeps_the_digest: the `mirror.unwrap_or(LDBC_BASE)` choice, or a digest other than the scale's pin.
Fails without: trailing_slashes_on_a_mirror_are_trimmed: the `trim_end_matches('/')` in `for_scale` (the URL would hold `//`).
Fails without: archive_and_top_dir_names_follow_the_scale: `archive_name` or `top_dir` formatting the scale by anything but `as_str`, or dropping `-merged-fk` / `.tar.zst`.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib lsqb::tests`

Expected: it fails to compile: `error[E0433]: failed to resolve: use of undeclared type \`LsqbSource\``, and `error[E0425]: cannot find function \`archive_name\` in this scope` (and `top_dir`).

- [ ] **Step 3: Implement**

In `kermit-generate/src/lsqb/mod.rs`, replace the lines

```
pub use pins::{archive_sha256, published_count, COUNTS_SOURCE, LDBC_BASE, VENDORED_SHA256};
```

with

```rust
pub use pins::{archive_sha256, published_count, COUNTS_SOURCE, LDBC_BASE, VENDORED_SHA256};
use kermit_bench::LsqbScale;

/// Where an LSQB archive comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LsqbSource {
    /// The `example` archive embedded in the binary.
    Vendored,
    /// An archive to download, checked against its pinned digest.
    Remote {
        /// Where to download the `.tar.zst` from.
        url: String,
        /// The archive's SHA-256, 64 lowercase hex characters.
        sha256: String,
    },
}

impl LsqbSource {
    /// The source of `scale`'s archive: `Vendored` for `example` (a mirror is
    /// ignored there), otherwise `{base}/{archive_name}` with its pinned
    /// digest, where `base` is `mirror` without trailing `/`s, or
    /// [`LDBC_BASE`].
    pub fn for_scale(scale: LsqbScale, mirror: Option<&str>) -> Self {
        if scale == LsqbScale::Example {
            return Self::Vendored;
        }
        let base = mirror.unwrap_or(LDBC_BASE).trim_end_matches('/');
        Self::Remote {
            url: format!("{base}/{}", archive_name(scale)),
            sha256: archive_sha256(scale).to_string(),
        }
    }
}

/// The archive's file name: `social-network-sf{scale}-merged-fk.tar.zst`.
pub fn archive_name(scale: LsqbScale) -> String {
    format!("social-network-sf{scale}-merged-fk.tar.zst")
}

/// The one top directory every entry of the archive sits under:
/// `social-network-sf{scale}-merged-fk`.
pub fn top_dir(scale: LsqbScale) -> String { format!("social-network-sf{scale}-merged-fk") }
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo fmt -p kermit-generate && cargo test -p kermit-generate --lib lsqb::tests'`

Expected: `running 5 tests`, five `lsqb::tests::*` tests `ok`, `test result: ok. 5 passed`.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(kermit-generate): LsqbSource, archive_name and top_dir" -- kermit-generate/src/lsqb/mod.rs
```

### Task 3.3: The schema: tables, relations, feeds, rules

**Files:**
- Modify: `kermit-generate/src/lsqb/mod.rs`
- Create: `kermit-generate/src/lsqb/schema.rs`
- Test: `kermit-generate/src/lsqb/schema.rs`

- [ ] **Step 1: Write the failing test**

In `kermit-generate/src/lsqb/mod.rs`, replace the line

```
mod pins;
```

with

```rust
mod pins;
// The table mapping is read by the generator's streaming pass (Story 4),
// which removes this allow; until then only its tests use it.
#[allow(dead_code)]
mod schema;
```

Create `kermit-generate/src/lsqb/schema.rs` with its module doc and tests only:

```rust
//! The LSQB workload as data: the 14 CSV tables of a `merged-fk` archive, the
//! 17 relations kermit writes from them, which table column feeds which
//! relation column, and the four query rules.
//!
//! The mapping is the spec's § Relations, and the rules are its § Queries
//! byte for byte, so a count here is a count of LSQB's homomorphisms.

#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_bench::LsqbQuery,
        kermit_parser::{JoinQuery, Term},
        std::collections::BTreeSet,
    };

    #[test]
    fn every_table_has_its_file_and_width() {
        let expected = [
            (Table::Comment, "Comment.csv", 5),
            (Table::Post, "Post.csv", 4),
            (Table::Person, "Person.csv", 2),
            (Table::City, "City.csv", 2),
            (Table::Country, "Country.csv", 2),
            (Table::Forum, "Forum.csv", 2),
            (Table::Tag, "Tag.csv", 2),
            (Table::TagClass, "TagClass.csv", 2),
            (
                Table::ForumHasMemberPerson,
                "Forum_hasMember_Person.csv",
                2,
            ),
            (Table::CommentHasTagTag, "Comment_hasTag_Tag.csv", 2),
            (Table::PostHasTagTag, "Post_hasTag_Tag.csv", 2),
            (Table::PersonLikesComment, "Person_likes_Comment.csv", 2),
            (Table::PersonLikesPost, "Person_likes_Post.csv", 2),
            (Table::PersonKnowsPerson, "Person_knows_Person.csv", 2),
        ];
        let listed: Vec<Table> = expected.iter().map(|&(table, ..)| table).collect();
        assert_eq!(Table::ALL.to_vec(), listed);
        for (table, file, width) in expected {
            assert_eq!(table.file_name(), file, "{table:?}");
            assert_eq!(table.width(), width, "{table:?}");
            assert_eq!(table.header().split('|').count(), width, "{table:?}");
            assert!(table.header().starts_with("id|") || table == Table::PersonKnowsPerson);
        }
        assert_eq!(
            Table::ALL.into_iter().collect::<BTreeSet<_>>().len(),
            14,
            "each table is listed once"
        );
    }

    #[test]
    fn relations_follow_the_spec_table() {
        let expected: [(&str, &[&str]); 17] = [
            ("country", &["id"]),
            ("forum", &["id"]),
            ("tagclass", &["id"]),
            ("city_ispartof_country", &["city", "country"]),
            ("person_islocatedin_city", &["person", "city"]),
            ("forum_hasmember_person", &["forum", "person"]),
            ("forum_containerof_post", &["forum", "post"]),
            ("comment_replyof_post", &["comment", "post"]),
            ("comment_hastag_tag", &["comment", "tag"]),
            ("tag_hastype_tagclass", &["tag", "tagclass"]),
            ("person_knows_person", &["person1", "person2"]),
            ("comment_hascreator_person", &["comment", "person"]),
            ("post_hascreator_person", &["post", "person"]),
            ("message_hastag_tag", &["message", "tag"]),
            ("message_hascreator_person", &["message", "person"]),
            ("comment_replyof_message", &["comment", "message"]),
            ("person_likes_message", &["person", "message"]),
        ];
        let actual: Vec<(&str, &[&str])> = RELATIONS
            .iter()
            .map(|relation| (relation.name, relation.columns))
            .collect();
        assert_eq!(actual, expected);
        let header = RELATIONS[3].header();
        assert_eq!(header.name(), "city_ispartof_country");
        assert_eq!(header.attrs(), ["city", "country"]);
        assert_eq!(header.arity(), 2);
    }

    fn parsed(query: LsqbQuery) -> JoinQuery { rule(query).parse().unwrap() }

    #[test]
    fn the_rules_are_the_specs_text() {
        let expected = [
            (
                LsqbQuery::Q1,
                "Q(Co, Ci, P, F, Po, Cm, T, Tc) :- country(Co), city_ispartof_country(Ci, Co), \
                 person_islocatedin_city(P, Ci), forum_hasmember_person(F, P), forum(F), \
                 forum_containerof_post(F, Po), comment_replyof_post(Cm, Po), \
                 comment_hastag_tag(Cm, T), tag_hastype_tagclass(T, Tc), tagclass(Tc).",
            ),
            (
                LsqbQuery::Q2,
                "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, \
                 P1), comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).",
            ),
            (
                LsqbQuery::Q3,
                "Q(CiA, Co, CiB, CiC, PA, PB, PC) :- city_ispartof_country(CiA, Co), \
                 city_ispartof_country(CiB, Co), city_ispartof_country(CiC, Co), \
                 person_islocatedin_city(PA, CiA), person_islocatedin_city(PB, CiB), \
                 person_islocatedin_city(PC, CiC), person_knows_person(PA, PB), \
                 person_knows_person(PB, PC), person_knows_person(PC, PA).",
            ),
            (
                LsqbQuery::Q4,
                "Q(M, T, P, Cm, L) :- message_hastag_tag(M, T), message_hascreator_person(M, P), \
                 comment_replyof_message(Cm, M), person_likes_message(L, M).",
            ),
        ];
        for (query, text) in expected {
            assert_eq!(rule(query), text, "{}", query.name());
        }
    }

    #[test]
    fn every_rule_parses_and_uses_relations_at_their_arity() {
        let atoms = [10, 4, 9, 4];
        for (query, atoms) in LsqbQuery::ALL.into_iter().zip(atoms) {
            let parsed = parsed(query);
            assert_eq!(parsed.head.name, "Q", "{}", query.name());
            assert_eq!(parsed.body.len(), atoms, "{}", query.name());
            for atom in &parsed.body {
                let relation = RELATIONS
                    .iter()
                    .find(|relation| relation.name == atom.name)
                    .unwrap_or_else(|| panic!("{}: unknown relation {}", query.name(), atom.name));
                assert_eq!(
                    atom.terms.len(),
                    relation.columns.len(),
                    "{}: {}",
                    query.name(),
                    atom
                );
            }
        }
    }

    #[test]
    fn every_rule_variable_is_in_the_head() {
        let variables = |terms: &[Term]| -> BTreeSet<String> {
            terms
                .iter()
                .map(|term| match term {
                    | Term::Var(name) => name.clone(),
                    | other => panic!("a rule term must be a variable, found {other:?}"),
                })
                .collect()
        };
        for query in LsqbQuery::ALL {
            let parsed = parsed(query);
            let head = variables(&parsed.head.terms);
            assert_eq!(head.len(), parsed.head.terms.len(), "{}", query.name());
            let body: BTreeSet<String> = parsed
                .body
                .iter()
                .flat_map(|atom| variables(&atom.terms))
                .collect();
            assert_eq!(head, body, "{}", query.name());
        }
    }

    #[test]
    fn each_relation_is_read_by_the_queries_whose_rules_name_it() {
        for relation in &RELATIONS {
            let naming: Vec<LsqbQuery> = LsqbQuery::ALL
                .into_iter()
                .filter(|&query| parsed(query).body.iter().any(|atom| atom.name == relation.name))
                .collect();
            assert!(!naming.is_empty(), "{} is read by no query", relation.name);
            assert_eq!(relation.read_by, naming, "{}", relation.name);
        }
    }

    /// The source columns of a feed, by index into its table's header.
    fn read_columns(emit: Emit) -> Vec<usize> {
        match emit {
            | Emit::Unary { column } => vec![column],
            | Emit::Pair { from, to }
            | Emit::PairBothWays { from, to }
            | Emit::PairIfSet { from, to } => vec![from, to],
        }
    }

    #[test]
    fn feeds_read_the_source_columns_the_spec_names() {
        let expected: [(&str, &str, &[&str]); 21] = [
            ("country", "Country.csv", &["id"]),
            ("forum", "Forum.csv", &["id"]),
            ("tagclass", "TagClass.csv", &["id"]),
            ("city_ispartof_country", "City.csv", &["id", "ispartof_country"]),
            ("person_islocatedin_city", "Person.csv", &["id", "islocatedin_city"]),
            (
                "forum_hasmember_person",
                "Forum_hasMember_Person.csv",
                &["id", "hasmember_person"],
            ),
            ("forum_containerof_post", "Post.csv", &["forum_containerof", "id"]),
            ("comment_replyof_post", "Comment.csv", &["id", "replyof_post"]),
            ("comment_hastag_tag", "Comment_hasTag_Tag.csv", &["id", "hastag_tag"]),
            ("tag_hastype_tagclass", "Tag.csv", &["id", "hastype_tagclass"]),
            (
                "person_knows_person",
                "Person_knows_Person.csv",
                &["person1id", "person2id"],
            ),
            ("comment_hascreator_person", "Comment.csv", &["id", "hascreator_person"]),
            ("post_hascreator_person", "Post.csv", &["id", "hascreator_person"]),
            ("message_hastag_tag", "Comment_hasTag_Tag.csv", &["id", "hastag_tag"]),
            ("message_hastag_tag", "Post_hasTag_Tag.csv", &["id", "hastag_tag"]),
            ("message_hascreator_person", "Comment.csv", &["id", "hascreator_person"]),
            ("message_hascreator_person", "Post.csv", &["id", "hascreator_person"]),
            ("comment_replyof_message", "Comment.csv", &["id", "replyof_post"]),
            ("comment_replyof_message", "Comment.csv", &["id", "replyof_comment"]),
            ("person_likes_message", "Person_likes_Comment.csv", &["id", "likes_comment"]),
            ("person_likes_message", "Person_likes_Post.csv", &["id", "likes_post"]),
        ];
        let actual: Vec<(&str, &str, Vec<&str>)> = FEEDS
            .iter()
            .map(|feed| {
                let header: Vec<&str> = feed.table.header().split('|').collect();
                let columns = read_columns(feed.emit)
                    .into_iter()
                    .map(|column| header[column])
                    .collect();
                (feed.relation, feed.table.file_name(), columns)
            })
            .collect();
        let expected: Vec<(&str, &str, Vec<&str>)> = expected
            .iter()
            .map(|&(relation, file, columns)| (relation, file, columns.to_vec()))
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn feeds_fit_their_table_and_their_relation() {
        for feed in FEEDS {
            let relation = RELATIONS
                .iter()
                .find(|relation| relation.name == feed.relation)
                .unwrap_or_else(|| panic!("{feed:?} feeds an unknown relation"));
            let columns = read_columns(feed.emit);
            assert_eq!(columns.len(), relation.columns.len(), "{feed:?}");
            assert!(
                columns.iter().all(|&column| column < feed.table.width()),
                "{feed:?} reads past its table's {} columns",
                feed.table.width()
            );
        }
    }

    #[test]
    fn emit_kinds_follow_the_relation_semantics() {
        for feed in FEEDS {
            let ok = match feed.relation {
                | "country" | "forum" | "tagclass" => {
                    matches!(feed.emit, Emit::Unary { column: 0 })
                },
                | "person_knows_person" => {
                    matches!(feed.emit, Emit::PairBothWays { from: 0, to: 1 })
                },
                | "comment_replyof_post" => {
                    matches!(feed.emit, Emit::PairIfSet { from: 0, to: 3 })
                },
                | "comment_replyof_message" => {
                    matches!(feed.emit, Emit::PairIfSet { from: 0, to: 3 | 4 })
                },
                | "forum_containerof_post" => matches!(feed.emit, Emit::Pair { from: 2, to: 0 }),
                | _ => matches!(feed.emit, Emit::Pair { from: 0, to: 1 }),
            };
            assert!(ok, "{feed:?}");
        }
    }

    #[test]
    fn every_relation_has_a_feed() {
        for relation in &RELATIONS {
            assert!(
                FEEDS.iter().any(|feed| feed.relation == relation.name),
                "{} has no feed",
                relation.name
            );
        }
    }

    #[test]
    fn relations_read_by_lists_in_relations_order() {
        let names = |queries: &[LsqbQuery]| -> Vec<&'static str> {
            relations_read_by(queries)
                .into_iter()
                .map(|relation| relation.name)
                .collect()
        };
        let q2 = [
            "comment_replyof_post",
            "person_knows_person",
            "comment_hascreator_person",
            "post_hascreator_person",
        ];
        assert_eq!(names(&[LsqbQuery::Q2]), q2);
        assert_eq!(names(&[LsqbQuery::Q4]), [
            "message_hastag_tag",
            "message_hascreator_person",
            "comment_replyof_message",
            "person_likes_message",
        ]);
        let q2_and_q3 = [
            "city_ispartof_country",
            "person_islocatedin_city",
            "comment_replyof_post",
            "person_knows_person",
            "comment_hascreator_person",
            "post_hascreator_person",
        ];
        assert_eq!(names(&[LsqbQuery::Q3, LsqbQuery::Q2]), q2_and_q3);
        assert_eq!(names(&[LsqbQuery::Q2, LsqbQuery::Q3]), q2_and_q3);
        assert_eq!(names(&LsqbQuery::ALL).len(), 17);
        assert!(names(&[]).is_empty());
    }

    #[test]
    fn query_descriptions_are_distinct() {
        let descriptions: BTreeSet<&str> = LsqbQuery::ALL.into_iter().map(query_description).collect();
        assert_eq!(descriptions.len(), 4);
        assert!(descriptions.iter().all(|text| !text.is_empty()));
        assert!(query_description(LsqbQuery::Q3).starts_with("a triangle"));
    }
}
```

Fails without: every_table_has_its_file_and_width: a misspelt file name, a header whose field count differs from its width, or a table missing from or repeated in `Table::ALL`.
Fails without: relations_follow_the_spec_table: any relation renamed, reordered or given other columns in `RELATIONS`, or `RelationDef::header` dropping the name or the columns.
Fails without: the_rules_are_the_specs_text: any character of a rule in `rule` changed.
Fails without: every_rule_parses_and_uses_relations_at_their_arity: a rule that does not parse, an atom naming a relation not in `RELATIONS`, an atom of the wrong arity, or an atom dropped from a rule.
Fails without: every_rule_variable_is_in_the_head: a body variable missing from a rule's head (the count would then not be the number of homomorphisms), or a repeated head variable.
Fails without: each_relation_is_read_by_the_queries_whose_rules_name_it: a `read_by` list that omits a query naming the relation, or names one that does not.
Fails without: feeds_read_the_source_columns_the_spec_names: a `from` and `to` swapped in a feed (for example `forum_containerof_post` reading `{ from: 0, to: 2 }`), a wrong table, or a union missing one of its sources.
Fails without: feeds_fit_their_table_and_their_relation: an `Emit` whose arity differs from its relation's, or a column index past the table's width.
Fails without: emit_kinds_follow_the_relation_semantics: `person_knows_person` fed with `Pair` (one direction only), a `comment_replyof_*` feed with `Pair` (it would emit rows for a NULL), or a unary feed as a pair.
Fails without: every_relation_has_a_feed: a relation in `RELATIONS` that no entry of `FEEDS` fills.
Fails without: relations_read_by_lists_in_relations_order: `relations_read_by` returning the order of its argument, repeating a relation read by two queries, or filtering on the wrong query.
Fails without: query_descriptions_are_distinct: two queries sharing one description, or an empty one.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib lsqb::schema`

Expected: it fails to compile: `error[E0433]: failed to resolve: use of undeclared type \`Table\``, `error[E0425]: cannot find value \`RELATIONS\` in this scope`, and the same for `FEEDS`, `rule`, `relations_read_by`, `query_description`, and `error[E0412]: cannot find type \`Emit\` in this scope`.

- [ ] **Step 3: Implement**

In `kermit-generate/src/lsqb/schema.rs`, insert the following between the module doc and `#[cfg(test)]` (the anchor is the line `#[cfg(test)]`, which occurs once):

```rust
use {kermit_bench::LsqbQuery, kermit_ds::RelationHeader};

/// A CSV file of a `merged-fk` archive that kermit reads: 14 of the 21.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Table {
    Comment,
    Post,
    Person,
    City,
    Country,
    Forum,
    Tag,
    TagClass,
    ForumHasMemberPerson,
    CommentHasTagTag,
    PostHasTagTag,
    PersonLikesComment,
    PersonLikesPost,
    PersonKnowsPerson,
}

impl Table {
    /// Every table, in declaration order.
    pub(crate) const ALL: [Table; 14] = [
        Table::Comment,
        Table::Post,
        Table::Person,
        Table::City,
        Table::Country,
        Table::Forum,
        Table::Tag,
        Table::TagClass,
        Table::ForumHasMemberPerson,
        Table::CommentHasTagTag,
        Table::PostHasTagTag,
        Table::PersonLikesComment,
        Table::PersonLikesPost,
        Table::PersonKnowsPerson,
    ];

    /// The file's name under the archive's top directory.
    pub(crate) fn file_name(self) -> &'static str {
        match self {
            | Table::Comment => "Comment.csv",
            | Table::Post => "Post.csv",
            | Table::Person => "Person.csv",
            | Table::City => "City.csv",
            | Table::Country => "Country.csv",
            | Table::Forum => "Forum.csv",
            | Table::Tag => "Tag.csv",
            | Table::TagClass => "TagClass.csv",
            | Table::ForumHasMemberPerson => "Forum_hasMember_Person.csv",
            | Table::CommentHasTagTag => "Comment_hasTag_Tag.csv",
            | Table::PostHasTagTag => "Post_hasTag_Tag.csv",
            | Table::PersonLikesComment => "Person_likes_Comment.csv",
            | Table::PersonLikesPost => "Person_likes_Post.csv",
            | Table::PersonKnowsPerson => "Person_knows_Person.csv",
        }
    }

    /// The file's header line, without its newline: the one the archives of
    /// SF 0.1, 1 and 10 share.
    pub(crate) fn header(self) -> &'static str {
        match self {
            | Table::Comment => {
                "id|hascreator_person|islocatedin_country|replyof_post|replyof_comment"
            },
            | Table::Post => "id|hascreator_person|forum_containerof|islocatedin_country",
            | Table::Person => "id|islocatedin_city",
            | Table::City => "id|ispartof_country",
            | Table::Country => "id|ispartof_continent",
            | Table::Forum => "id|hasmoderator_person",
            | Table::Tag => "id|hastype_tagclass",
            | Table::TagClass => "id|issubclassof_tagclass",
            | Table::ForumHasMemberPerson => "id|hasmember_person",
            | Table::CommentHasTagTag | Table::PostHasTagTag => "id|hastag_tag",
            | Table::PersonLikesComment => "id|likes_comment",
            | Table::PersonLikesPost => "id|likes_post",
            | Table::PersonKnowsPerson => "person1id|person2id",
        }
    }

    /// The number of fields in a row, which is the header's.
    pub(crate) fn width(self) -> usize { self.header().split('|').count() }
}

/// A relation kermit writes: its name, its columns, and the queries whose
/// rules name it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RelationDef {
    /// The relation's name, also its file stem and its name in the rules.
    pub(crate) name: &'static str,
    /// The attribute names, in column order.
    pub(crate) columns: &'static [&'static str],
    /// The queries that read the relation, in `q1` to `q4` order.
    pub(crate) read_by: &'static [LsqbQuery],
}

impl RelationDef {
    /// The header the relation is written under.
    pub(crate) fn header(&self) -> RelationHeader {
        RelationHeader::new(
            self.name,
            self.columns
                .iter()
                .map(|&column| column.to_string())
                .collect(),
        )
    }
}

const fn relation(
    name: &'static str, columns: &'static [&'static str], read_by: &'static [LsqbQuery],
) -> RelationDef {
    RelationDef {
        name,
        columns,
        read_by,
    }
}

/// The 17 relations, in the order they are written.
pub(crate) const RELATIONS: [RelationDef; 17] = [
    relation("country", &["id"], &[LsqbQuery::Q1]),
    relation("forum", &["id"], &[LsqbQuery::Q1]),
    relation("tagclass", &["id"], &[LsqbQuery::Q1]),
    relation("city_ispartof_country", &["city", "country"], &[LsqbQuery::Q1, LsqbQuery::Q3]),
    relation("person_islocatedin_city", &["person", "city"], &[LsqbQuery::Q1, LsqbQuery::Q3]),
    relation("forum_hasmember_person", &["forum", "person"], &[LsqbQuery::Q1]),
    relation("forum_containerof_post", &["forum", "post"], &[LsqbQuery::Q1]),
    relation("comment_replyof_post", &["comment", "post"], &[LsqbQuery::Q1, LsqbQuery::Q2]),
    relation("comment_hastag_tag", &["comment", "tag"], &[LsqbQuery::Q1]),
    relation("tag_hastype_tagclass", &["tag", "tagclass"], &[LsqbQuery::Q1]),
    relation("person_knows_person", &["person1", "person2"], &[LsqbQuery::Q2, LsqbQuery::Q3]),
    relation("comment_hascreator_person", &["comment", "person"], &[LsqbQuery::Q2]),
    relation("post_hascreator_person", &["post", "person"], &[LsqbQuery::Q2]),
    relation("message_hastag_tag", &["message", "tag"], &[LsqbQuery::Q4]),
    relation("message_hascreator_person", &["message", "person"], &[LsqbQuery::Q4]),
    relation("comment_replyof_message", &["comment", "message"], &[LsqbQuery::Q4]),
    relation("person_likes_message", &["person", "message"], &[LsqbQuery::Q4]),
];

/// What one row of a table contributes to a relation. Columns are indices
/// into the table's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Emit {
    /// One value: `(column)`.
    Unary { column: usize },
    /// `(from, to)`.
    Pair { from: usize, to: usize },
    /// `(from, to)` then `(to, from)`: a symmetric relation.
    PairBothWays { from: usize, to: usize },
    /// `(from, to)`, only when the `to` field is non-empty (a foreign key
    /// that is NULL in this row contributes nothing).
    PairIfSet { from: usize, to: usize },
}

/// One source of a relation: the table whose rows feed it and what each row
/// emits. A union relation has one `Feed` per source.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Feed {
    /// The table read.
    pub(crate) table: Table,
    /// The name of the relation fed, as in `RELATIONS`.
    pub(crate) relation: &'static str,
    /// What each row contributes.
    pub(crate) emit: Emit,
}

const fn feed(table: Table, relation: &'static str, emit: Emit) -> Feed {
    Feed {
        table,
        relation,
        emit,
    }
}

/// An entity table's id.
const ID: Emit = Emit::Unary { column: 0 };
/// The first two columns, in order.
const PAIR: Emit = Emit::Pair { from: 0, to: 1 };

/// Every (table, relation) pair, in `RELATIONS` order and, within a union,
/// in the order the sources are listed in the spec.
pub(crate) const FEEDS: &[Feed] = &[
    feed(Table::Country, "country", ID),
    feed(Table::Forum, "forum", ID),
    feed(Table::TagClass, "tagclass", ID),
    feed(Table::City, "city_ispartof_country", PAIR),
    feed(Table::Person, "person_islocatedin_city", PAIR),
    feed(Table::ForumHasMemberPerson, "forum_hasmember_person", PAIR),
    // `Post[forum_containerof, id]`: the forum is column 2, the post column 0.
    feed(Table::Post, "forum_containerof_post", Emit::Pair { from: 2, to: 0 }),
    feed(Table::Comment, "comment_replyof_post", Emit::PairIfSet { from: 0, to: 3 }),
    feed(Table::CommentHasTagTag, "comment_hastag_tag", PAIR),
    feed(Table::Tag, "tag_hastype_tagclass", PAIR),
    feed(Table::PersonKnowsPerson, "person_knows_person", Emit::PairBothWays { from: 0, to: 1 }),
    feed(Table::Comment, "comment_hascreator_person", PAIR),
    feed(Table::Post, "post_hascreator_person", PAIR),
    feed(Table::CommentHasTagTag, "message_hastag_tag", PAIR),
    feed(Table::PostHasTagTag, "message_hastag_tag", PAIR),
    feed(Table::Comment, "message_hascreator_person", PAIR),
    feed(Table::Post, "message_hascreator_person", PAIR),
    // A comment replies to a post (column 3) or to a comment (column 4).
    feed(Table::Comment, "comment_replyof_message", Emit::PairIfSet { from: 0, to: 3 }),
    feed(Table::Comment, "comment_replyof_message", Emit::PairIfSet { from: 0, to: 4 }),
    feed(Table::PersonLikesComment, "person_likes_message", PAIR),
    feed(Table::PersonLikesPost, "person_likes_message", PAIR),
];

/// The Datalog rule of `query`, the spec's § Queries without its label. Every
/// variable is in the head, so a count is the number of homomorphisms.
pub(crate) fn rule(query: LsqbQuery) -> &'static str {
    match query {
        | LsqbQuery::Q1 => concat!(
            "Q(Co, Ci, P, F, Po, Cm, T, Tc) :- country(Co), city_ispartof_country(Ci, Co), ",
            "person_islocatedin_city(P, Ci), forum_hasmember_person(F, P), forum(F), ",
            "forum_containerof_post(F, Po), comment_replyof_post(Cm, Po), ",
            "comment_hastag_tag(Cm, T), tag_hastype_tagclass(T, Tc), tagclass(Tc).",
        ),
        | LsqbQuery::Q2 => concat!(
            "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), ",
            "comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).",
        ),
        | LsqbQuery::Q3 => concat!(
            "Q(CiA, Co, CiB, CiC, PA, PB, PC) :- city_ispartof_country(CiA, Co), ",
            "city_ispartof_country(CiB, Co), city_ispartof_country(CiC, Co), ",
            "person_islocatedin_city(PA, CiA), person_islocatedin_city(PB, CiB), ",
            "person_islocatedin_city(PC, CiC), person_knows_person(PA, PB), ",
            "person_knows_person(PB, PC), person_knows_person(PC, PA).",
        ),
        | LsqbQuery::Q4 => concat!(
            "Q(M, T, P, Cm, L) :- message_hastag_tag(M, T), message_hascreator_person(M, P), ",
            "comment_replyof_message(Cm, M), person_likes_message(L, M).",
        ),
    }
}

/// What a query's `expected` counts, for `benchmark.yml`.
pub(crate) fn query_description(query: LsqbQuery) -> &'static str {
    match query {
        | LsqbQuery::Q1 => {
            "a 9-join path from a country to a tag class through a forum, a post, a reply and \
             its tag"
        },
        | LsqbQuery::Q2 => {
            "a 4-cycle: a comment by one person replying to a post by a person they know"
        },
        | LsqbQuery::Q3 => "a triangle of knows edges between people in cities of one country",
        | LsqbQuery::Q4 => "a star around a message: its tag, its creator, a reply and a like",
    }
}

/// The relations any of `queries` reads, in `RELATIONS` order.
pub(crate) fn relations_read_by(queries: &[LsqbQuery]) -> Vec<&'static RelationDef> {
    let all: &'static [RelationDef] = &RELATIONS;
    all.iter()
        .filter(|relation| relation.read_by.iter().any(|query| queries.contains(query)))
        .collect()
}

```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo fmt -p kermit-generate && cargo test -p kermit-generate --lib lsqb::schema'`

Expected: `running 12 tests`, every `lsqb::schema::tests::*` test `ok`, `test result: ok. 12 passed`.

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/src/lsqb/schema.rs
git commit -m "feat(kermit-generate): the LSQB schema: tables, relations, feeds and the four rules" -- kermit-generate/src/lsqb/mod.rs kermit-generate/src/lsqb/schema.rs
```

### Task 3.4: The row parser

**Files:**
- Modify: `kermit-generate/src/lsqb/mod.rs`
- Create: `kermit-generate/src/lsqb/csv.rs`
- Test: `kermit-generate/src/lsqb/csv.rs`

- [ ] **Step 1: Write the failing test**

In `kermit-generate/src/lsqb/mod.rs`, replace the lines

```
mod pins;
// The table mapping is read by the generator's streaming pass (Story 4),
// which removes this allow; until then only its tests use it.
#[allow(dead_code)]
mod schema;
```

with

```rust
// The row parser and the table mapping are read by the generator's streaming
// pass (Story 4), which removes these allows; until then only their tests use
// them.
#[allow(dead_code)]
mod csv;
mod pins;
#[allow(dead_code)]
mod schema;
```

Create `kermit-generate/src/lsqb/csv.rs` with its module doc and tests only:

```rust
//! The row parser of an archive's pipe-delimited files.
//!
//! A file has one header line, then one row per line, `|` between fields, an
//! empty field for NULL, and `\n` ending each line (a `\r` is not stripped:
//! it fails the parse where a digit is expected). Lines are numbered from 1,
//! the header being line 1, and every error about a row starts with
//! `{entry}:{line}: `, where `entry` is the archive path of the file
//! (`social-network-sf0.1-merged-fk/Comment.csv`). A malformed input is never
//! skipped (#78).

#[cfg(test)]
mod tests {
    use {super::*, crate::lsqb::schema::Table};

    const ENTRY: &str = "social-network-sf0.1-merged-fk/Comment.csv";

    #[test]
    fn every_table_accepts_its_own_header() {
        for table in Table::ALL {
            check_header(ENTRY, table, table.header()).unwrap();
        }
    }

    #[test]
    fn a_different_header_is_refused() {
        let cases = [
            (Table::Person, "id|city", "id|islocatedin_city"),
            (
                Table::Person,
                "id|islocatedin_city\r",
                "id|islocatedin_city",
            ),
            (Table::Person, "id|islocatedin_city|x", "id|islocatedin_city"),
            (Table::Person, "", "id|islocatedin_city"),
            (
                Table::PersonKnowsPerson,
                "id|hasmember_person",
                "person1id|person2id",
            ),
        ];
        for (table, line, expected) in cases {
            let err = check_header(ENTRY, table, line).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("{ENTRY}: header is {line:?}, expected {expected:?}")
            );
        }
    }

    #[test]
    fn split_row_keeps_empty_fields_and_clears_the_buffer() {
        let mut out = vec!["left", "over", "from", "a", "previous", "row"];
        split_row(ENTRY, 2, "1|2||4|", 5, &mut out).unwrap();
        assert_eq!(out, ["1", "2", "", "4", ""]);
        split_row(ENTRY, 3, "7|8", 2, &mut out).unwrap();
        assert_eq!(out, ["7", "8"]);
    }

    #[test]
    fn a_row_with_the_wrong_field_count_is_refused() {
        let mut out = Vec::new();
        let cases = [
            ("1|2", 3, 2),
            ("1|2|3|4", 3, 4),
            ("", 2, 1),
            ("1", 2, 1),
            ("1|2|", 2, 3),
        ];
        for (line, width, found) in cases {
            let err = split_row(ENTRY, 7, line, width, &mut out).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("{ENTRY}:7: {found} fields, expected {width}"),
                "{line:?}"
            );
        }
    }

    #[test]
    fn parse_id_reads_digits() {
        assert_eq!(parse_id(ENTRY, 2, "id", "0").unwrap(), 0);
        assert_eq!(parse_id(ENTRY, 2, "id", "00012").unwrap(), 12);
        assert_eq!(
            parse_id(ENTRY, 2, "id", "9223372036854775807").unwrap(),
            i64::MAX as usize
        );
        assert_eq!(
            parse_id(ENTRY, 2, "id", &u64::MAX.to_string()).unwrap() as u64,
            u64::MAX
        );
    }

    #[test]
    fn parse_id_refuses_an_empty_field_and_non_digits() {
        let err = parse_id(ENTRY, 9, "replyof_post", "").unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("{ENTRY}:9: column replyof_post is empty")
        );
        for field in ["12x", "-1", "+1", " 1", "1 ", "1.5", "0x10", "abc"] {
            let err = parse_id(ENTRY, 9, "id", field).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("{ENTRY}:9: column id is {field:?}, not an id"),
                "{field:?}"
            );
        }
    }

    #[test]
    fn a_carriage_return_is_refused() {
        let err = parse_id(ENTRY, 4, "person2id", "17\r").unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("{ENTRY}:4: column person2id is \"17\\r\", not an id")
        );
    }

    #[test]
    fn a_value_past_u64_max_is_refused() {
        let field = "18446744073709551616";
        let err = parse_id(ENTRY, 5, "id", field).unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("{ENTRY}:5: column id is {field:?}, not an id")
        );
    }
}
```

Fails without: every_table_accepts_its_own_header: `check_header` comparing against anything but `Table::header`.
Fails without: a_different_header_is_refused: the comparison in `check_header` (a header with a stray `\r`, an extra column or no text would pass), or the message losing either quoted text.
Fails without: split_row_keeps_empty_fields_and_clears_the_buffer: the `out.clear()` (the second call would append to the first row's fields), or empty fields dropped.
Fails without: a_row_with_the_wrong_field_count_is_refused: the field-count check in `split_row`, or the message naming the wrong count or line.
Fails without: parse_id_reads_digits: parsing through a signed type (`i64::MAX` and `u64::MAX` are both accepted ids) or mishandling leading zeros.
Fails without: parse_id_refuses_an_empty_field_and_non_digits: the empty check, or the all-digits check (`str::parse` alone would accept `+1`).
Fails without: a_carriage_return_is_refused: the all-digits check, if the field were trimmed before parsing.
Fails without: a_value_past_u64_max_is_refused: the overflow arm of `parse_id` (the failed `parse::<u64>` would be unwrapped or wrapped).

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --lib lsqb::csv`

Expected: it fails to compile: `error[E0425]: cannot find function \`check_header\` in this scope`, and the same for `split_row` and `parse_id`.

- [ ] **Step 3: Implement**

In `kermit-generate/src/lsqb/csv.rs`, insert the following between the module doc and `#[cfg(test)]` (the anchor is the line `#[cfg(test)]`, which occurs once):

```rust
use {crate::lsqb::schema::Table, anyhow::bail};

/// Checks that `line`, the first line of `entry` without its newline, is the
/// header `table` is expected to have.
pub(crate) fn check_header(entry: &str, table: Table, line: &str) -> anyhow::Result<()> {
    let expected = table.header();
    if line != expected {
        bail!("{entry}: header is {line:?}, expected {expected:?}");
    }
    Ok(())
}

/// Splits `line` (a data row without its newline, number `line_no`) into its
/// `|`-separated fields, which replace the contents of `out`. An empty field
/// is kept as an empty string. The row must have exactly `width` fields.
pub(crate) fn split_row<'a>(
    entry: &str, line_no: u64, line: &'a str, width: usize, out: &mut Vec<&'a str>,
) -> anyhow::Result<()> {
    out.clear();
    out.extend(line.split('|'));
    if out.len() != width {
        bail!("{entry}:{line_no}: {} fields, expected {width}", out.len());
    }
    Ok(())
}

/// Parses the id in column `column`. It must be non-empty and made only of
/// ASCII digits (a sign, a space or a `\r` fails), and fit a `u64`.
pub(crate) fn parse_id(
    entry: &str, line_no: u64, column: &str, field: &str,
) -> anyhow::Result<usize> {
    if field.is_empty() {
        bail!("{entry}:{line_no}: column {column} is empty");
    }
    let digits = field.bytes().all(|byte| byte.is_ascii_digit());
    let id = if digits {
        field.parse::<u64>().ok().and_then(|id| usize::try_from(id).ok())
    } else {
        None
    };
    match id {
        | Some(id) => Ok(id),
        | None => bail!("{entry}:{line_no}: column {column} is {field:?}, not an id"),
    }
}

```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo fmt -p kermit-generate && cargo test -p kermit-generate --lib lsqb'`

Expected: every `lsqb::` test passes: 5 in `pins`, 5 in `lsqb::tests`, 12 in `schema`, 8 in `csv`; `test result: ok. 30 passed`.

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/src/lsqb/csv.rs
git commit -m "feat(kermit-generate): the LSQB row parser: header check, field split, id parse" -- kermit-generate/src/lsqb/mod.rs kermit-generate/src/lsqb/csv.rs
```

## Story 4: The generator and its golden pins

- **Developer:** intermediate-dev
- **Files:** `kermit-generate/src/lsqb/mod.rs`, `kermit-generate/src/lsqb/pins.rs`, `kermit-generate/tests/lsqb.rs`
- **Interfaces:** exposes `LsqbGenerator`, `LsqbExtras`; uses S3's layer, `RelationSink::open_many` (S2), `LsqbScale`, `LsqbQuery` (S1)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate --lib lsqb && cargo test -p kermit-generate --test lsqb'`
- **Review:** deep (golden digests pin output; an invented or self-referential pin passes silently)

This story adds `LsqbGenerator`, `LsqbExtras`, `BATCH_ROWS` and the streaming pass to `kermit-generate/src/lsqb/mod.rs`, below what Story 3 left there (`LsqbSource`, `archive_name`, `top_dir`, the `mod` lines and re-exports), and the integration tests of `kermit-generate/tests/lsqb.rs`. `generate` follows spec § The generator's six steps: it resolves the archive (the embedded `pins::VENDORED_EXAMPLE`, or `download_verified` into `sink.raw_dir()` under `archive_name`), opens `relations_read_by(queries)` with `open_many`, streams `zstd::Decoder` into `tar::Archive::entries()`, routes each needed `<top>/<Table>.csv` regular file's rows through `FEEDS` into one buffer per relation (flushed at `BATCH_ROWS`), fails on a table that is missing or repeated, finishes the writers, deletes a downloaded archive, and returns the queries (rule text and published `expected`) and the extras. Every check of spec § The generator is an error naming `{entry}:{line}`. A line ends at `\n` only, so a `\r` stays in its last field and fails the id parse; required fields are every column an `Emit` reads except a `PairIfSet`'s `to`. `input_rows` is a `BTreeMap`, never a `HashMap`, so `meta.json` is byte-stable. The 17 golden digests below were computed by an independent model of the vendored CSVs that shares no code with this crate (never invented, never copied from the generator's output); the printer `print_example_digests` only refreshes them after a deliberate output change, and a failing digest test stops the story for a report. Lines are read as bytes and decoded with `String::from_utf8_lossy`, which is sound: U+FFFD is a non-digit, so an id field holding a non-UTF-8 byte fails `parse_id`, and a non-UTF-8 byte in a column that is counted but not parsed is accepted, as spec § The generator allows. It also deletes the three temporary `#[allow(dead_code)]` attributes, each with its comment, that Story 3 left: on `mod csv;` and `mod schema;` in `lsqb/mod.rs` and on `VENDORED_EXAMPLE` in `lsqb/pins.rs`, since this change is the first to use those items. No landmine marker appears in the code.

Premises from earlier stories (S2, S3) used by name: `RelationSink::open_many` and `RelationWriters::{write_batch, finish}`; `schema::{Table, Table::ALL, Table::file_name, Table::header, Table::width, RelationDef, Feed, Emit, FEEDS, relations_read_by, rule, query_description}`; `csv::{check_header, split_row, parse_id}`; `pins::{VENDORED_EXAMPLE, VENDORED_SHA256, COUNTS_SOURCE, published_count}`; `LsqbSource`, `archive_name`, `top_dir`.

### Task 4.1: The generator, its unit tests and its example tests

**Files:**
- Modify: `kermit-generate/src/lsqb/mod.rs` (append below `top_dir`; its `use` block gains the names below)
- Modify: `kermit-generate/src/lsqb/pins.rs` (the `VENDORED_EXAMPLE` attribute)
- Create: `kermit-generate/tests/lsqb.rs`

- [ ] **Step 1: Write the failing tests**

First the unit tests. Append this module at the end of `kermit-generate/src/lsqb/mod.rs`, after any `#[cfg(test)]` module Story 3 left (it is named `generate_tests`, so the two do not clash):

```rust
#[cfg(test)]
mod generate_tests {
    use {
        super::*,
        crate::sink::RelationSink,
        kermit_ds::{RelationHeader, Tuples},
        schema::{Emit, Feed, Table},
        std::fmt::Write as _,
    };

    /// Table `Person_knows_Person` feeding `person_knows_person` both ways.
    const KNOWS: Feed = Feed {
        table: Table::PersonKnowsPerson,
        relation: "person_knows_person",
        emit: Emit::PairBothWays {
            from: 0,
            to: 1,
        },
    };

    /// Reads `text` as `Person_knows_Person.csv` named `k.csv`. Returns the
    /// result, the rows still buffered, and the rows the relation holds once
    /// the buffer is flushed and the writer finished (0 after an error).
    fn read_knows(text: &str) -> (anyhow::Result<u64>, usize, u64) {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let header = RelationHeader::new(
            "person_knows_person",
            vec!["person1".to_string(), "person2".to_string()],
        );
        let mut writers = sink.open_many(std::slice::from_ref(&header)).unwrap();
        let feeds = [(0, &KNOWS)];
        let mut buffers = [Tuples::with_capacity(2, BATCH_ROWS)];
        let result = read_table(
            "k.csv",
            Table::PersonKnowsPerson,
            text.as_bytes(),
            &feeds,
            &mut buffers,
            &mut writers,
        );
        let buffered = buffers[0].len();
        if result.is_err() {
            return (result, buffered, 0);
        }
        flush(&mut writers, 0, &mut buffers[0]).unwrap();
        writers.finish().unwrap();
        let written = sink.records()[0].rows;
        (result, buffered, written)
    }

    fn knows_csv(rows: &str) -> String { format!("{}\n{rows}", Table::PersonKnowsPerson.header()) }

    #[test]
    fn a_batch_is_flushed_when_the_buffer_reaches_batch_rows() {
        let mut text = knows_csv("");
        for k in 1..=40_000_u64 {
            writeln!(text, "{k}|{}", k + 1).unwrap();
        }
        let (result, buffered, written) = read_knows(&text);
        assert_eq!(result.unwrap(), 40_000);
        // 32,768 rows give 65,536 tuples, one flush; the other 7,232 rows wait.
        assert_eq!(buffered, 14_464);
        assert_eq!(written, 80_000);
    }

    #[test]
    fn the_last_line_needs_no_newline_and_an_empty_table_has_no_rows() {
        let (result, buffered, written) = read_knows(&knows_csv("1|2\n3|4"));
        assert_eq!(result.unwrap(), 2);
        assert_eq!((buffered, written), (4, 4));
        let (result, buffered, written) = read_knows(&knows_csv(""));
        assert_eq!(result.unwrap(), 0);
        assert_eq!((buffered, written), (0, 0));
    }

    #[test]
    fn a_carriage_return_is_not_stripped() {
        let (result, ..) = read_knows(&knows_csv("1|2\r\n"));
        let message = result.unwrap_err().to_string();
        assert!(message.starts_with("k.csv:2: "), "{message}");
        assert!(message.contains("person2id"), "{message}");
    }

    #[test]
    fn an_empty_file_has_no_header() {
        let (result, ..) = read_knows("");
        let message = result.unwrap_err().to_string();
        assert!(message.starts_with("k.csv: header is \"\""), "{message}");
    }

    #[test]
    fn knows_must_list_each_pair_with_the_smaller_id_first() {
        for row in ["2|1", "3|3"] {
            let (result, ..) = read_knows(&knows_csv(&format!("{row}\n")));
            let (a, b) = row.split_once('|').unwrap();
            assert_eq!(
                result.unwrap_err().to_string(),
                format!("k.csv:2: person1id {a} is not below person2id {b}")
            );
        }
    }

    #[test]
    fn a_comment_replies_to_exactly_one_message() {
        let comment = |post: &str, reply: &str| {
            check_row("c.csv", Table::Comment, 7, &["1", "2", "3", post, reply])
        };
        assert!(comment("10", "").is_ok());
        assert!(comment("", "2").is_ok());
        assert_eq!(
            comment("10", "2").unwrap_err().to_string(),
            "c.csv:7: a comment replies to exactly one message, but replyof_post is \"10\" and \
             replyof_comment is \"2\""
        );
        assert_eq!(
            comment("", "").unwrap_err().to_string(),
            "c.csv:7: a comment replies to exactly one message, but replyof_post is \"\" and \
             replyof_comment is \"\""
        );
    }

    #[test]
    fn rows_of_other_tables_are_not_checked_for_replies() {
        assert!(check_row("p.csv", Table::Post, 2, &["10", "2", "1", ""]).is_ok());
    }

    #[test]
    fn emit_writes_what_each_kind_says() {
        let columns = ["id", "other"];
        let mut out = Tuples::new(2);
        let mut push = |emit: Emit, fields: &[&str]| {
            emit_row("e.csv", 5, &columns, fields, &emit, &mut out)
        };
        push(
            Emit::Pair {
                from: 1,
                to: 0,
            },
            &["7", "8"],
        )
        .unwrap();
        push(
            Emit::PairBothWays {
                from: 0,
                to: 1,
            },
            &["1", "2"],
        )
        .unwrap();
        push(
            Emit::PairIfSet {
                from: 0,
                to: 1,
            },
            &["3", ""],
        )
        .unwrap();
        push(
            Emit::PairIfSet {
                from: 0,
                to: 1,
            },
            &["4", "5"],
        )
        .unwrap();
        assert_eq!(out.to_vecs(), [vec![8, 7], vec![1, 2], vec![2, 1], vec![4, 5]]);

        let mut unary = Tuples::new(1);
        emit_row("e.csv", 5, &columns, &["9", ""], &Emit::Unary { column: 0 }, &mut unary)
            .unwrap();
        assert_eq!(unary.to_vecs(), [vec![9]]);
    }

    #[test]
    fn emit_refuses_an_empty_required_field_and_a_set_optional_one_that_is_no_id() {
        let columns = ["id", "other"];
        let mut out = Tuples::new(2);
        let mut push = |emit: Emit, fields: &[&str]| {
            emit_row("e.csv", 5, &columns, fields, &emit, &mut out)
        };
        let required = push(
            Emit::PairIfSet {
                from: 0,
                to: 1,
            },
            &["", "2"],
        );
        assert_eq!(required.unwrap_err().to_string(), "e.csv:5: column id is empty");
        let both = push(
            Emit::Pair {
                from: 0,
                to: 1,
            },
            &["1", ""],
        );
        assert_eq!(both.unwrap_err().to_string(), "e.csv:5: column other is empty");
        let optional = push(
            Emit::PairIfSet {
                from: 0,
                to: 1,
            },
            &["1", "x"],
        );
        assert_eq!(
            optional.unwrap_err().to_string(),
            "e.csv:5: column other is \"x\", not an id"
        );
        assert_eq!(out.len(), 0);
    }
}
```

Fails without: `a_batch_is_flushed_when_the_buffer_reaches_batch_rows`: the `if buffers[at].len() >= BATCH_ROWS` flush in `read_table` removed (`buffered` would be 80,000).
Fails without: `the_last_line_needs_no_newline_and_an_empty_table_has_no_rows`: `read_table`'s `read_until` loop made to drop a final line with no `\n` (the count would be 1), or the header read made to fail on an empty body.
Fails without: `a_carriage_return_is_not_stripped`: the `\r` stripped with the `\n` (the row would parse and the call succeed).
Fails without: `an_empty_file_has_no_header`: `read_table`'s header read skipping `check_header` when no byte was read (the call would return `Ok(0)`).
Fails without: `knows_must_list_each_pair_with_the_smaller_id_first`: the `a >= b` test in `check_row`'s `PersonKnowsPerson` arm removed or changed to `a > b` (the `3|3` case would pass).
Fails without: `a_comment_replies_to_exactly_one_message`: the `post.is_empty() == comment.is_empty()` test removed.
Fails without: `rows_of_other_tables_are_not_checked_for_replies`: `check_row`'s `Table::Comment` arm made a catch-all (a `Post` row would be refused).
Fails without: `emit_writes_what_each_kind_says`: `PairBothWays` pushing only `(from, to)`, `PairIfSet` ignoring an empty `to`, or `Pair` ignoring `from` and `to`.
Fails without: `emit_refuses_an_empty_required_field_and_a_set_optional_one_that_is_no_id`: `PairIfSet` not parsing `from`, or parsing a set `to` with a lenient parser.

Now the integration tests. Create `kermit-generate/tests/lsqb.rs`:

```rust
//! The LSQB generator through the layer's public API: `run` over an
//! `LsqbGenerator` on the vendored `example` archive, then the Parquet files,
//! `benchmark.yml` and `meta.json` it leaves behind, read back the way
//! `bench run` reads them.

use {
    kermit_bench::{BenchmarkDefinition, LsqbQuery, LsqbScale},
    kermit_ds::{read_parquet, Tuples},
    kermit_generate::{
        lsqb::{LsqbExtras, LsqbGenerator, LsqbSource, COUNTS_SOURCE, VENDORED_SHA256},
        run, GeneratedMeta,
    },
    kermit_rdf::generator::Target,
    sha2::{Digest, Sha256},
    std::{
        collections::{BTreeMap, HashMap},
        fs,
        path::{Path, PathBuf},
    },
};

/// The benchmark's name, which is also the last component of its directory.
const BENCH_NAME: &str = "lsqb-test";

/// The 17 relations in write order: name, columns and the rows `example`
/// gives.
const RELATIONS: [(&str, &[&str], u64); 17] = [
    ("country", &["id"], 2),
    ("forum", &["id"], 2),
    ("tagclass", &["id"], 3),
    ("city_ispartof_country", &["city", "country"], 3),
    ("person_islocatedin_city", &["person", "city"], 5),
    ("forum_hasmember_person", &["forum", "person"], 5),
    ("forum_containerof_post", &["forum", "post"], 2),
    ("comment_replyof_post", &["comment", "post"], 3),
    ("comment_hastag_tag", &["comment", "tag"], 6),
    ("tag_hastype_tagclass", &["tag", "tagclass"], 2),
    ("person_knows_person", &["person1", "person2"], 12),
    ("comment_hascreator_person", &["comment", "person"], 6),
    ("post_hascreator_person", &["post", "person"], 2),
    ("message_hastag_tag", &["message", "tag"], 8),
    ("message_hascreator_person", &["message", "person"], 8),
    ("comment_replyof_message", &["comment", "message"], 6),
    ("person_likes_message", &["person", "message"], 5),
];

/// The four queries: name, rule and LSQB's published count for `example`.
const QUERIES: [(&str, &str, u64); 4] = [
    (
        "q1",
        "Q(Co, Ci, P, F, Po, Cm, T, Tc) :- country(Co), city_ispartof_country(Ci, Co), \
         person_islocatedin_city(P, Ci), forum_hasmember_person(F, P), forum(F), \
         forum_containerof_post(F, Po), comment_replyof_post(Cm, Po), comment_hastag_tag(Cm, T), \
         tag_hastype_tagclass(T, Tc), tagclass(Tc).",
        8,
    ),
    (
        "q2",
        "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), \
         comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).",
        3,
    ),
    (
        "q3",
        "Q(CiA, Co, CiB, CiC, PA, PB, PC) :- city_ispartof_country(CiA, Co), \
         city_ispartof_country(CiB, Co), city_ispartof_country(CiC, Co), \
         person_islocatedin_city(PA, CiA), person_islocatedin_city(PB, CiB), \
         person_islocatedin_city(PC, CiC), person_knows_person(PA, PB), \
         person_knows_person(PB, PC), person_knows_person(PC, PA).",
        6,
    ),
    (
        "q4",
        "Q(M, T, P, Cm, L) :- message_hastag_tag(M, T), message_hascreator_person(M, P), \
         comment_replyof_message(Cm, M), person_likes_message(L, M).",
        8,
    ),
];

/// The data rows of each CSV file of the 14 tables, as the vendored archive
/// holds them (the header excluded).
const INPUT_ROWS: [(&str, u64); 14] = [
    ("City.csv", 3),
    ("Comment.csv", 6),
    ("Comment_hasTag_Tag.csv", 6),
    ("Country.csv", 2),
    ("Forum.csv", 2),
    ("Forum_hasMember_Person.csv", 5),
    ("Person.csv", 5),
    ("Person_knows_Person.csv", 6),
    ("Person_likes_Comment.csv", 3),
    ("Person_likes_Post.csv", 2),
    ("Post.csv", 2),
    ("Post_hasTag_Tag.csv", 2),
    ("Tag.csv", 2),
    ("TagClass.csv", 3),
];

/// One generated benchmark, read back from disk.
struct Output {
    /// Keeps the directory alive.
    _dir: tempfile::TempDir,
    out_dir: PathBuf,
    meta: GeneratedMeta<LsqbExtras>,
    definition: BenchmarkDefinition,
    /// Each relation as `read_parquet` returns it, by name.
    relations: HashMap<String, Tuples>,
}

impl Output {
    fn tuples(&self, name: &str) -> &Tuples { &self.relations[name] }

    /// The names of the `.parquet` files in the output directory, sorted.
    fn parquet_files(&self) -> Vec<String> { files_ending(&self.out_dir, ".parquet") }
}

/// The sorted names of the files in `dir` that end in `suffix`.
fn files_ending(dir: &Path, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(suffix))
        .collect();
    names.sort();
    names
}

/// Generates `example` over the vendored archive into `<tempdir>/lsqb-test`,
/// with tag `test` and no spec hash.
fn generate(queries: Option<&[LsqbQuery]>) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let out_dir = dir.path().join(BENCH_NAME);
    let target = Target {
        out_dir: &out_dir,
        bench_name: BENCH_NAME,
        tag: "test",
        spec_hash: None,
    };
    let generator = LsqbGenerator::new(target, LsqbScale::Example, LsqbSource::Vendored, queries);
    let meta = run(&generator).unwrap();
    let yaml = fs::read_to_string(out_dir.join("benchmark.yml")).unwrap();
    let definition: BenchmarkDefinition = serde_yaml::from_str(&yaml).unwrap();
    let relations = definition
        .relations
        .iter()
        .map(|relation| {
            let path = out_dir.join(format!("{}.parquet", relation.name));
            (relation.name.clone(), read_parquet(path).unwrap().1)
        })
        .collect();
    Output {
        _dir: dir,
        out_dir,
        meta,
        definition,
        relations,
    }
}

#[test]
fn the_example_writes_every_relation_and_the_four_queries() {
    let out = generate(None);

    // The 17 relations, in table order, on disk and in both records.
    let names: Vec<&str> = RELATIONS.iter().map(|(name, ..)| *name).collect();
    let mut sorted: Vec<String> = names.iter().map(|name| format!("{name}.parquet")).collect();
    sorted.sort();
    assert_eq!(out.parquet_files(), sorted);
    assert!(files_ending(&out.out_dir, ".part").is_empty());
    let yaml_names: Vec<&str> = out
        .definition
        .relations
        .iter()
        .map(|relation| relation.name.as_str())
        .collect();
    assert_eq!(yaml_names, names);
    let recorded: Vec<(&str, Vec<&str>, u64)> = out
        .meta
        .relations
        .iter()
        .map(|record| {
            (
                record.name.as_str(),
                record.columns.iter().map(String::as_str).collect(),
                record.rows,
            )
        })
        .collect();
    let expected: Vec<(&str, Vec<&str>, u64)> = RELATIONS
        .iter()
        .map(|&(name, columns, rows)| (name, columns.to_vec(), rows))
        .collect();
    assert_eq!(recorded, expected);
    for (name, _, rows) in RELATIONS {
        assert_eq!(out.tuples(name).len() as u64, rows, "{name}");
    }

    // The four queries, with LSQB's published counts for the example.
    assert_eq!(
        out.definition.description,
        "LSQB at SF example over the LDBC SNB social network (merged-fk): 17 relations; each \
         query counts homomorphisms"
    );
    let queries: Vec<(&str, &str, Option<u64>)> = out
        .definition
        .queries
        .iter()
        .map(|q| (q.name.as_str(), q.query.as_str(), q.expected))
        .collect();
    let expected: Vec<(&str, &str, Option<u64>)> = QUERIES
        .iter()
        .map(|&(name, rule, count)| (name, rule, Some(count)))
        .collect();
    assert_eq!(queries, expected);

    // meta.json's own fields.
    assert_eq!(out.meta.kind, "lsqb");
    assert_eq!(out.meta.relation_count, 17);
    assert_eq!(out.meta.query_count, 4);
    let extras = &out.meta.extras;
    assert_eq!(extras.scale, "example");
    assert_eq!(extras.source, "vendored");
    assert_eq!(extras.archive_sha256, VENDORED_SHA256);
    assert_eq!(extras.counts_source, COUNTS_SOURCE);
    let input_rows: BTreeMap<String, u64> = INPUT_ROWS
        .iter()
        .map(|&(file, rows)| (file.to_string(), rows))
        .collect();
    assert_eq!(extras.input_rows, input_rows);
}

#[test]
fn a_query_subset_writes_only_the_relations_it_reads() {
    let out = generate(Some(&[LsqbQuery::Q2]));

    assert_eq!(
        out.parquet_files(),
        [
            "comment_hascreator_person.parquet",
            "comment_replyof_post.parquet",
            "person_knows_person.parquet",
            "post_hascreator_person.parquet",
        ]
    );
    // Written in table order, not in the order the spec lists them above.
    let yaml_names: Vec<&str> = out
        .definition
        .relations
        .iter()
        .map(|relation| relation.name.as_str())
        .collect();
    assert_eq!(
        yaml_names,
        [
            "comment_replyof_post",
            "person_knows_person",
            "comment_hascreator_person",
            "post_hascreator_person",
        ]
    );
    assert_eq!(out.definition.queries.len(), 1);
    assert_eq!(out.definition.queries[0].name, "q2");
    assert_eq!(out.definition.queries[0].expected, Some(3));
    assert_eq!(
        out.definition.description,
        "LSQB at SF example over the LDBC SNB social network (merged-fk): 4 relations; each \
         query counts homomorphisms"
    );
    // Only the tables those relations read were read.
    let input_rows: BTreeMap<String, u64> = [
        ("Comment.csv", 6),
        ("Person_knows_Person.csv", 6),
        ("Post.csv", 2),
    ]
    .iter()
    .map(|&(file, rows)| (file.to_string(), rows))
    .collect();
    assert_eq!(out.meta.extras.input_rows, input_rows);
}

#[test]
fn knows_holds_each_pair_both_ways() {
    let out = generate(None);
    // Person_knows_Person.csv holds 1|2, 1|3, 1|4, 2|3, 3|4, 4|5.
    assert_eq!(
        out.tuples("person_knows_person").to_vecs(),
        [
            vec![1, 2],
            vec![2, 1],
            vec![1, 3],
            vec![3, 1],
            vec![1, 4],
            vec![4, 1],
            vec![2, 3],
            vec![3, 2],
            vec![3, 4],
            vec![4, 3],
            vec![4, 5],
            vec![5, 4],
        ]
    );
}

/// The SHA-256 of each relation's data (not of its file, which records the
/// `parquet` crate's version): every value of `as_flat()`, in order, as
/// `(v as u64).to_le_bytes()`.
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

/// The `example` archive's relations, in table order, with the SHA-256 of
/// each one's data.
const GOLDEN: [(&str, &str); 17] = [
    ("country", "fe6d3d3bb5dd778af1128cc7b2b33668d51b9a52dfc8f2342be37ddc06a0072d"),
    ("forum", "0c730b69905c5ef7a4ca5269f72365400bde2dd2c04eaf9bbb3d1c4a265a0131"),
    ("tagclass", "e2e2033ae7e19d680599d4eb0a1359a2b48ec5baac75066c317fbf85159c54ef"),
    ("city_ispartof_country", "8c70c372bf2ce66c260701d66f84bcb82cd3e5f2409d00224d9db3f06802cca3"),
    ("person_islocatedin_city", "018830c3299f74145edbf1e4100e336cd8838927b1210e24cc781853f67582d8"),
    ("forum_hasmember_person", "dd5a910c9f85c38af111f8a23e2b685bb52d434a064ed7e91ef50fcc7f77b01d"),
    ("forum_containerof_post", "9360c3018bdaf75ce7a4ae7d6034d04b03af22ed3349bfb2b99c630873d167b0"),
    ("comment_replyof_post", "852534ff701b6bc70c1b40629e627969b8b2f3adf4659c1cf1091584cead8eea"),
    ("comment_hastag_tag", "c42ccc6b0f99cf8165e23dab857ff80c6a79418158345a3c3b8d0fae6fc5e595"),
    ("tag_hastype_tagclass", "c323a0f168d63ec3e8b94a1f60cfc9e38a42fc746b9ff89f0f0696bad59c5e57"),
    ("person_knows_person", "cd223aa2fb3617d731bbbe76057aa41438e51239527d095f6ddd4ececcb24a52"),
    ("comment_hascreator_person", "f5d214d65f8dd515275ecc92b859c7726bec3fd4a415f0060eaa84cd21d8a740"),
    ("post_hascreator_person", "1a18d49cbc714ba10f1de90843dd371a320931d1f33f6a0077c2b0b2fb84a136"),
    ("message_hastag_tag", "882a5ca22806a058956925059944b2a69d92f178001aad64fcae60cbc81957ee"),
    ("message_hascreator_person", "2a3dffc075113f721a923539b66ad5fde4c40aec44860580a0ae4e932e01a3a0"),
    ("comment_replyof_message", "aada677b14121c33008481e554af185d0962577f85cea038e773e924ad1dc42e"),
    ("person_likes_message", "2c98345c9a81915d1b1e10aa9f32edfa0f510522be48f696c765879e4acb461c"),
];

/// Pins the `example` archive's relations to digests computed by an
/// independent model of the vendored CSVs that shares no code with this crate
/// (never invented, never copied from the generator's output). They also pin the order of every union: a source file's
/// rows come in archive order, `Comment_hasTag_Tag` before `Post_hasTag_Tag`.
///
/// A failure of this test stops the story for a report. After a deliberate
/// output change, bump `META_SCHEMA_VERSION` and add an `lsqb` floor to
/// `OUTDATED_BEFORE`, so that caches generated before the change are reported
/// as outdated rather than passing as hits; only then does the printer below
/// refresh the digests.
#[test]
fn the_example_matches_its_golden_digests() {
    let out = generate(None);
    for (name, expected) in GOLDEN {
        assert_eq!(digest(out.tuples(name)), expected, "{name}");
    }
}

/// Prints `GOLDEN`'s lines from the generator's own output. It only refreshes
/// the pins after a deliberate output change, never to make a failing test
/// pass:
/// `cargo test -p kermit-generate --test lsqb print_example_digests -- --ignored --nocapture`.
#[test]
#[ignore = "prints the golden digests; run by hand"]
fn print_example_digests() {
    let out = generate(None);
    for (name, ..) in RELATIONS {
        println!("    (\"{name}\", \"{}\"),", digest(out.tuples(name)));
    }
}
```

Fails without: `the_example_writes_every_relation_and_the_four_queries`: `open_many` fed `relations_read_by` in another order than `RELATIONS`, a query's `expected` taken from anywhere but `published_count`, `input_rows` left empty or keyed by anything but the file name, or `LsqbExtras.source` not `vendored`.
Fails without: `a_query_subset_writes_only_the_relations_it_reads`: `relations_read_by` not applied (all 17 files would appear) or `input_rows` recording tables no chosen relation reads.
Fails without: `knows_holds_each_pair_both_ways`: `Emit::PairBothWays` replaced by `Pair` (6 rows, not 12) or by reverse-then-forward order.
Fails without: `the_example_matches_its_golden_digests`: any change to a relation's rows or their order, such as a union read in another archive order, `forum_containerof_post` written as `(post, forum)`, or `comment_replyof_message` emitting only one of its two feeds.

- [ ] **Step 2: Run them to see them fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate --lib lsqb; cargo test -p kermit-generate --test lsqb'`

Expected: both fail to compile. The library tests print `error[E0425]: cannot find function \`read_table\` in this scope` (likewise `check_row`, `emit_row`, `flush`) and `cannot find value \`BATCH_ROWS\``; the integration test prints ``error[E0432]: unresolved imports `kermit_generate::lsqb::LsqbExtras`, `kermit_generate::lsqb::LsqbGenerator` ``.

- [ ] **Step 3: Implement**

In `kermit-generate/src/lsqb/mod.rs`, add these names to the module's `use` block (merge them into the block Story 3 wrote; a name it already imports, most likely `LsqbScale`, is not repeated). `schema`, `csv` and `pins` are the child modules Story 3 declared, reached by their paths:

```rust
use {
    crate::{
        generator::{Generated, Generator},
        sink::{RelationSink, RelationWriters},
    },
    anyhow::{bail, Context},
    kermit_bench::{cache::download_verified, LsqbQuery, LsqbScale, QueryDefinition},
    kermit_ds::{RelationHeader, Tuples},
    kermit_rdf::generator::Target,
    schema::{query_description, relations_read_by, rule, Emit, Feed, RelationDef, Table, FEEDS},
    serde::{Deserialize, Serialize},
    std::{
        collections::{BTreeMap, BTreeSet},
        fs::{self, File},
        io::{BufRead, BufReader, Read},
    },
};
```

Then remove Story 3's three temporary allows. In `kermit-generate/src/lsqb/mod.rs`, replace the lines

```
// The row parser and the table mapping are read by the generator's streaming
// pass (Story 4), which removes these allows; until then only their tests use
// them.
#[allow(dead_code)]
mod csv;
mod pins;
#[allow(dead_code)]
mod schema;
```

with

```rust
mod csv;
mod pins;
mod schema;
```

In `kermit-generate/src/lsqb/pins.rs`, replace the lines

```
// Read by the generator's streaming pass (Story 4), which removes this allow.
#[allow(dead_code)]
pub(crate) const VENDORED_EXAMPLE: &[u8] =
```

with

```rust
pub(crate) const VENDORED_EXAMPLE: &[u8] =
```

(its `///` doc comment above stays).

Then append this below `top_dir` and above the test modules:

```rust
/// Rows buffered per relation before a batch goes to its writer.
pub(crate) const BATCH_ROWS: usize = 65_536;

/// `Comment.csv`'s `replyof_post` and `replyof_comment` columns: a comment
/// replies to exactly one of a post and a comment.
const COMMENT_REPLYOF_POST: usize = 3;
const COMMENT_REPLYOF_COMMENT: usize = 4;

/// LSQB's own `meta.json` fields, flattened beside the common ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LsqbExtras {
    /// The scale factor, as `LsqbScale::as_str` writes it.
    pub scale: String,
    /// The URL the archive was fetched from, or `vendored`.
    pub source: String,
    /// The SHA-256 of the archive read, whichever its source.
    pub archive_sha256: String,
    /// The data rows of each CSV file read (the header excluded), by file
    /// name (`Comment.csv`). Only the tables a chosen relation reads appear.
    pub input_rows: BTreeMap<String, u64>,
    /// Where the published counts come from.
    pub counts_source: String,
}

/// Generates an LSQB benchmark: the binary and unary relations the selected
/// queries read, streamed in one pass over the archive, and up to four
/// queries, each with LSQB's published count as `expected`.
#[derive(Debug)]
pub struct LsqbGenerator<'a> {
    target: Target<'a>,
    scale: LsqbScale,
    source: LsqbSource,
    /// Already defaulted to all four when the caller gave none.
    queries: Vec<LsqbQuery>,
}

impl<'a> LsqbGenerator<'a> {
    /// `queries: None` means [`LsqbQuery::ALL`].
    pub fn new(
        target: Target<'a>, scale: LsqbScale, source: LsqbSource, queries: Option<&[LsqbQuery]>,
    ) -> Self {
        Self {
            target,
            scale,
            source,
            queries: queries.map_or_else(|| LsqbQuery::ALL.to_vec(), <[LsqbQuery]>::to_vec),
        }
    }

    /// Streams `archive` (a zstd-compressed tar) through the feeds of
    /// `relations`, with every relation's writer open at once, and finishes
    /// the writers. Returns the data rows read from each CSV file.
    ///
    /// A table is read only when a chosen relation reads it, and an entry
    /// that is not a regular file of the right path (the directory, a
    /// `.gitignore`, a table no chosen relation reads) is read past.
    fn stream<R: Read>(
        &self, archive: R, relations: &[&RelationDef], headers: &[RelationHeader],
        sink: &mut RelationSink,
    ) -> anyhow::Result<BTreeMap<String, u64>> {
        let top = top_dir(self.scale);

        // Every (relation index, feed) pair a chosen relation takes.
        let feeds: Vec<(usize, &Feed)> = FEEDS
            .iter()
            .filter_map(|feed| {
                relations
                    .iter()
                    .position(|relation| relation.name == feed.relation)
                    .map(|at| (at, feed))
            })
            .collect();
        let needed: BTreeSet<Table> = feeds.iter().map(|(_, feed)| feed.table).collect();
        let mut buffers: Vec<Tuples> = relations
            .iter()
            .map(|relation| Tuples::with_capacity(relation.columns.len(), BATCH_ROWS))
            .collect();

        let mut writers = sink.open_many(headers)?;
        let decoder = zstd::Decoder::new(archive).context("starting the zstd decompressor")?;
        let mut tar = tar::Archive::new(decoder);
        let mut seen = BTreeSet::new();
        let mut input_rows = BTreeMap::new();
        for entry in tar.entries().context("reading the archive")? {
            let mut entry = entry.context("reading an archive entry")?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry
                .path()
                .context("reading an archive entry's path")?
                .to_string_lossy()
                .into_owned();
            let Some(table) = table_at(&top, &path) else {
                continue;
            };
            if !needed.contains(&table) {
                continue;
            }
            if !seen.insert(table) {
                bail!("the archive holds {path} twice");
            }
            let table_feeds: Vec<(usize, &Feed)> = feeds
                .iter()
                .filter(|(_, feed)| feed.table == table)
                .copied()
                .collect();
            let rows = read_table(
                &path,
                table,
                BufReader::new(&mut entry),
                &table_feeds,
                &mut buffers,
                &mut writers,
            )?;
            input_rows.insert(table.file_name().to_string(), rows);
        }
        if let Some(missing) = needed.iter().find(|table| !seen.contains(table)) {
            bail!("the archive has no {top}/{}", missing.file_name());
        }

        for (at, buffer) in buffers.iter_mut().enumerate() {
            if !buffer.is_empty() {
                flush(&mut writers, at, buffer)?;
            }
        }
        writers.finish()?;
        Ok(input_rows)
    }
}

impl Generator for LsqbGenerator<'_> {
    type Extras = LsqbExtras;

    const KIND: &'static str = "lsqb";

    fn target(&self) -> Target<'_> { self.target }

    fn generate(&self, sink: &mut RelationSink) -> anyhow::Result<Generated<LsqbExtras>> {
        let relations = relations_read_by(&self.queries);
        let headers: Vec<RelationHeader> =
            relations.iter().map(|relation| relation.header()).collect();

        let (input_rows, source, archive_sha256) = match &self.source {
            | LsqbSource::Vendored => {
                let rows = self.stream(pins::VENDORED_EXAMPLE, &relations, &headers, sink)?;
                (rows, "vendored".to_string(), pins::VENDORED_SHA256.to_string())
            },
            | LsqbSource::Remote {
                url,
                sha256,
            } => {
                let dest = sink.raw_dir()?.join(archive_name(self.scale));
                download_verified(url, &dest, sha256)
                    .with_context(|| format!("downloading {url}"))?;
                let file =
                    File::open(&dest).with_context(|| format!("opening {}", dest.display()))?;
                let rows = self.stream(file, &relations, &headers, sink)?;
                // Only a finished generation deletes the archive: a failed one
                // leaves it for inspection, and `run` writes no `meta.json`.
                fs::remove_file(&dest).with_context(|| format!("deleting {}", dest.display()))?;
                (rows, url.clone(), sha256.clone())
            },
        };

        let queries = self
            .queries
            .iter()
            .map(|&query| QueryDefinition {
                name: query.name().to_string(),
                description: query_description(query).to_string(),
                query: rule(query).to_string(),
                expected: Some(pins::published_count(self.scale, query)),
            })
            .collect();

        Ok(Generated {
            description: format!(
                "LSQB at SF {} over the LDBC SNB social network (merged-fk): {} relations; each \
                 query counts homomorphisms",
                self.scale,
                relations.len()
            ),
            queries,
            extras: LsqbExtras {
                scale: self.scale.as_str().to_string(),
                source,
                archive_sha256,
                input_rows,
                counts_source: pins::COUNTS_SOURCE.to_string(),
            },
        })
    }
}

/// The table whose file is `<top>/<Table>.csv`, if `path` is one.
fn table_at(top: &str, path: &str) -> Option<Table> {
    let file = path.strip_prefix(top)?.strip_prefix('/')?;
    Table::ALL.into_iter().find(|table| table.file_name() == file)
}

/// Reads one table's CSV file, `entry` being its archive path: checks the
/// header, then parses each row, checks it and appends the tuples of every
/// feed to its relation's buffer, flushing a buffer at [`BATCH_ROWS`].
/// Returns the data rows read.
///
/// Lines end at `\n` only; a `\r` stays in its field, so an id that carries
/// one fails to parse. The last line needs no newline. Line numbers count
/// from 1, the header being line 1.
fn read_table<R: BufRead>(
    entry: &str, table: Table, mut reader: R, feeds: &[(usize, &Feed)], buffers: &mut [Tuples],
    writers: &mut RelationWriters<'_>,
) -> anyhow::Result<u64> {
    let columns: Vec<&str> = table.header().split('|').collect();
    let mut line = Vec::new();

    reader
        .read_until(b'\n', &mut line)
        .with_context(|| format!("{entry}:1: reading the header"))?;
    strip_newline(&mut line);
    // Lossy decoding is sound: U+FFFD is a non-digit, so it can only fail a
    // comparison or an id parse, never pass one.
    csv::check_header(entry, table, &String::from_utf8_lossy(&line))?;

    let mut line_no = 1;
    // The fields of one line borrow that line, which the next one overwrites,
    // so the vector's allocation is handed through `recycle` between lines.
    let mut spare: Vec<&'static str> = Vec::with_capacity(table.width());
    loop {
        line.clear();
        let read = reader
            .read_until(b'\n', &mut line)
            .with_context(|| format!("{entry}:{}: reading the line", line_no + 1))?;
        if read == 0 {
            break;
        }
        line_no += 1;
        strip_newline(&mut line);
        // A non-UTF-8 byte becomes U+FFFD, a non-digit: in an id field it fails
        // `parse_id`; in a column that is only counted it is accepted.
        let text = String::from_utf8_lossy(&line);
        let mut fields: Vec<&str> = spare;
        csv::split_row(entry, line_no, &text, table.width(), &mut fields)?;
        check_row(entry, table, line_no, &fields)?;
        for &(at, feed) in feeds {
            emit_row(entry, line_no, &columns, &fields, &feed.emit, &mut buffers[at])?;
            if buffers[at].len() >= BATCH_ROWS {
                flush(writers, at, &mut buffers[at])?;
            }
        }
        spare = recycle(fields);
    }
    Ok(line_no - 1)
}

/// Removes the one `\n` that ends a line, and nothing else.
fn strip_newline(line: &mut Vec<u8>) {
    if line.last() == Some(&b'\n') {
        line.pop();
    }
}

/// Empties `fields` and returns its allocation for the next line's borrows.
fn recycle(mut fields: Vec<&str>) -> Vec<&'static str> {
    fields.clear();
    fields
        .into_iter()
        .map(|_| -> &'static str { unreachable!("the vector is empty") })
        .collect()
}

/// The checks that depend on a row's table: a comment replies to exactly one
/// message, and `knows` lists each unordered pair once, smaller id first.
fn check_row(entry: &str, table: Table, line_no: u64, fields: &[&str]) -> anyhow::Result<()> {
    match table {
        | Table::Comment => {
            let post = fields[COMMENT_REPLYOF_POST];
            let comment = fields[COMMENT_REPLYOF_COMMENT];
            if post.is_empty() == comment.is_empty() {
                bail!(
                    "{entry}:{line_no}: a comment replies to exactly one message, but replyof_post \
                     is {post:?} and replyof_comment is {comment:?}"
                );
            }
        },
        | Table::PersonKnowsPerson => {
            let a = csv::parse_id(entry, line_no, "person1id", fields[0])?;
            let b = csv::parse_id(entry, line_no, "person2id", fields[1])?;
            if a >= b {
                bail!("{entry}:{line_no}: person1id {a} is not below person2id {b}");
            }
        },
        | _ => {},
    }
    Ok(())
}

/// Appends the tuples `emit` makes of one row. Every column it reads is
/// required, except the `to` of a `PairIfSet`, which is read only when set.
fn emit_row(
    entry: &str, line_no: u64, columns: &[&str], fields: &[&str], emit: &Emit, out: &mut Tuples,
) -> anyhow::Result<()> {
    let id = |column: usize| csv::parse_id(entry, line_no, columns[column], fields[column]);
    match *emit {
        | Emit::Unary {
            column,
        } => out.push(&[id(column)?]),
        | Emit::Pair {
            from,
            to,
        } => out.push(&[id(from)?, id(to)?]),
        | Emit::PairBothWays {
            from,
            to,
        } => {
            let (a, b) = (id(from)?, id(to)?);
            out.push(&[a, b]);
            out.push(&[b, a]);
        },
        | Emit::PairIfSet {
            from,
            to,
        } => {
            if !fields[to].is_empty() {
                out.push(&[id(from)?, id(to)?]);
            }
        },
    }
    Ok(())
}

/// Writes `buffer` to relation `at`'s writer and empties it.
fn flush(
    writers: &mut RelationWriters<'_>, at: usize, buffer: &mut Tuples,
) -> anyhow::Result<()> {
    writers.write_batch(at, buffer)?;
    *buffer = Tuples::with_capacity(buffer.arity(), BATCH_ROWS);
    Ok(())
}
```

- [ ] **Step 4: Run them to see them pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-generate --lib lsqb && cargo test -p kermit-generate --test lsqb'`

Expected: the `generate_tests` module's nine tests and Story 3's tests pass under `--lib lsqb`; the integration run prints `test the_example_matches_its_golden_digests ... ok`, `test knows_holds_each_pair_both_ways ... ok`, `test a_query_subset_writes_only_the_relations_it_reads ... ok`, `test the_example_writes_every_relation_and_the_four_queries ... ok`, `test print_example_digests ... ignored`, and `test result: ok. 4 passed; 0 failed; 1 ignored`.

If `the_example_matches_its_golden_digests` fails, stop and report to the supervisor with the printer's output (`direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test lsqb print_example_digests -- --ignored --nocapture`); never copy the printer's output into `GOLDEN`. The independent model's digests are the pin, so a difference means the generator is wrong until the supervisor says otherwise.

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/tests/lsqb.rs
git commit -m "feat(lsqb): stream the archive into relations, with golden digests of the example" -- kermit-generate/src/lsqb/mod.rs kermit-generate/src/lsqb/pins.rs kermit-generate/tests/lsqb.rs
```

## Story 5: The streaming checks and the download, end to end

- **Developer:** intermediate-dev
- **Files:** `kermit-generate/tests/lsqb_errors.rs`
- **Interfaces:** none exposed; uses `LsqbGenerator`, `LsqbSource`, `VENDORED_SHA256` (S3, S4)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test lsqb_errors`
- **Review:** deep

This story adds one integration test file for `kermit-generate` and changes no production code. It builds small `.tar.zst` archives in memory (`tar::Builder` over `zstd::encode_all`) from the texts of the vendored example's `Comment.csv`, `Post.csv` and `Person_knows_Person.csv`, each with at most one defect, serves them on a loopback `TcpListener` that records the request paths, and generates `LsqbScale::Sf0_1` from a `Remote` source whose digest is the served bytes' SHA-256, with `queries: [q2]` (which reads exactly those three tables). Each defect test matches the message of the names contract, naming the archive entry and the line, and checks that no `meta.json` was written. A baseline test with no defect keeps them from passing for the wrong reason (an archive the generator refuses for another reason would satisfy any "is refused" test). Two further tests serve the vendored archive for `LsqbScale::Example`: the download path generates what `Vendored` generates and deletes the archive afterwards, and a wrong digest is `BenchError::Integrity` and leaves no cache. No landmine marker appears in this code.

### Task 5.1: The harness, the baseline and the download path

**Files:**
- Create: `kermit-generate/tests/lsqb_errors.rs`
- Test: `kermit-generate/tests/lsqb_errors.rs`

- [ ] **Step 1: Write the failing test**

Create `kermit-generate/tests/lsqb_errors.rs`:

```rust
//! The LSQB generator's streaming checks and its download path, end to end.
//!
//! Each test builds a small `.tar.zst` in memory (the texts of the vendored
//! example's `Comment.csv`, `Post.csv` and `Person_knows_Person.csv`, with at
//! most one defect), serves it on a loopback port and generates `q2` at
//! SF 0.1 from that URL, so the whole path runs: download, digest check,
//! zstd, tar, header and row checks, `meta.json` written last. `q2` reads
//! exactly those three tables, so the archive holds no others but two the
//! generator must read past. A refused archive must leave no `meta.json`.

use {
    kermit_bench::{BenchError, BenchmarkDefinition, LsqbQuery, LsqbScale},
    kermit_generate::{
        lsqb::{published_count, LsqbExtras, LsqbGenerator, LsqbSource, VENDORED_SHA256},
        run, GeneratedMeta,
    },
    kermit_rdf::generator::Target,
    sha2::{Digest, Sha256},
    std::{
        fs,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        path::{Path, PathBuf},
        sync::{Arc, Mutex},
        thread,
    },
};

/// The vendored example archive, as `LsqbSource::Vendored` embeds it.
const VENDORED: &[u8] =
    include_bytes!("../vendor/lsqb/social-network-sfexample-merged-fk.tar.zst");

/// The top directory and file name of the SF 0.1 archives built here.
const TOP: &str = "social-network-sf0.1-merged-fk";
const ARCHIVE: &str = "social-network-sf0.1-merged-fk.tar.zst";

/// The benchmark name every generation here uses; `run` requires the output
/// directory to end in it.
const BENCH: &str = "lsqb-sf0.1-t";

/// The example's `Comment.csv`: comments 1, 2 and 6 reply to a post, 3 to 5
/// to a comment.
const COMMENT_HEADER: &str = "id|hascreator_person|islocatedin_country|replyof_post|replyof_comment";
const COMMENT_ROWS: &str = "1|3|3|10|\n2|1|3|10|\n3|3|3||2\n4|1|3||3\n5|4|3||4\n6|1|3|20|\n";

/// The example's `Post.csv`.
const POST_HEADER: &str = "id|hascreator_person|forum_containerof|islocatedin_country";
const POST_ROWS: &str = "10|2|1|3\n20|3|2|3\n";

/// The example's `Person_knows_Person.csv`: each pair once, the lower id
/// first.
const KNOWS_HEADER: &str = "person1id|person2id";
const KNOWS_ROWS: &str = "1|2\n1|3\n1|4\n2|3\n3|4\n4|5\n";

/// An archive's files: entry name under the top directory, and its text.
type Files = Vec<(&'static str, String)>;

/// The defect-free archive: the three tables `q2` reads, a `.gitignore` and
/// a `Tag.csv` with a header no table has, both of which the generator must
/// read past.
fn base_files() -> Files {
    vec![
        (".gitignore", "*\n".to_string()),
        ("Comment.csv", format!("{COMMENT_HEADER}\n{COMMENT_ROWS}")),
        (
            "Person_knows_Person.csv",
            format!("{KNOWS_HEADER}\n{KNOWS_ROWS}"),
        ),
        ("Post.csv", format!("{POST_HEADER}\n{POST_ROWS}")),
        ("Tag.csv", "this|is|not|a header\n".to_string()),
    ]
}

/// `files` with the first `from` in `name`'s text replaced by `to`.
fn edit(mut files: Files, name: &str, from: &str, to: &str) -> Files {
    let (_, text) = files
        .iter_mut()
        .find(|(file, _)| *file == name)
        .unwrap_or_else(|| panic!("the base archive has no {name}"));
    assert!(text.contains(from), "{name} holds no {from:?}");
    *text = text.replacen(from, to, 1);
    files
}

/// `files` without `name`.
fn without(mut files: Files, name: &str) -> Files {
    files.retain(|(file, _)| *file != name);
    files
}

/// `files` with `name` appended a second time.
fn twice(mut files: Files, name: &str) -> Files {
    let entry = files
        .iter()
        .find(|(file, _)| *file == name)
        .unwrap_or_else(|| panic!("the base archive has no {name}"))
        .clone();
    files.push(entry);
    files
}

/// A `.tar.zst` of a directory entry for `TOP`, then each of `files` under it.
fn archive(files: &Files) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    let mut directory = tar::Header::new_gnu();
    directory.set_entry_type(tar::EntryType::Directory);
    directory.set_size(0);
    directory.set_mode(0o755);
    builder
        .append_data(&mut directory, format!("{TOP}/"), std::io::empty())
        .unwrap();
    for (name, text) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        builder
            .append_data(&mut header, format!("{TOP}/{name}"), text.as_bytes())
            .unwrap();
    }
    let tar_bytes = builder.into_inner().unwrap();
    zstd::encode_all(&tar_bytes[..], 3).unwrap()
}

/// Lowercase hex SHA-256 of `bytes`, as the pins are written.
fn sha256_of(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let mut hex = String::new();
    for byte in hasher.finalize().iter() {
        write!(hex, "{byte:02x}").expect("writing to a String never fails");
    }
    hex
}

/// A loopback HTTP server that answers every request with the same body and
/// records each request's path.
struct Server {
    base: String,
    paths: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Binds a loopback port and serves `body` from detached threads that
    /// end with the test process.
    fn start(body: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&paths);
        let body: Arc<[u8]> = body.into();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = Arc::clone(&seen);
                let body = Arc::clone(&body);
                thread::spawn(move || respond(stream, &seen, &body));
            }
        });
        Self {
            base,
            paths,
        }
    }

    /// The URL of `file` on this server.
    fn url(&self, file: &str) -> String { format!("{}/{file}", self.base) }

    /// The paths requested so far, in arrival order.
    fn requested(&self) -> Vec<String> { self.paths.lock().unwrap().clone() }
}

/// Reads one request head, records its path, then answers `200 OK` with
/// `body` and closes.
fn respond(mut stream: TcpStream, seen: &Mutex<Vec<String>>, body: &[u8]) {
    let mut request = Vec::new();
    let mut buf = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buf) {
            | Ok(0) | Err(_) => return,
            | Ok(n) => request.extend_from_slice(&buf[..n]),
        }
    }
    // The request line is `GET /path HTTP/1.1`.
    let head = String::from_utf8_lossy(&request);
    if let Some(path) = head.split_whitespace().nth(1) {
        seen.lock().unwrap().push(path.to_string());
    }
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
    let _ = stream.write_all(body);
}

/// One generation from a served archive.
struct Generation {
    /// Keeps the output directory alive.
    _root: tempfile::TempDir,
    /// `<root>/<bench>`, the output directory.
    out: PathBuf,
    server: Server,
    result: anyhow::Result<GeneratedMeta<LsqbExtras>>,
}

/// Serves `bytes` and generates `scale` from a `Remote` source whose digest is
/// `sha256`, or the digest of `bytes` when `None`.
fn generate(
    scale: LsqbScale, bench: &str, bytes: Vec<u8>, sha256: Option<String>,
    queries: Option<&[LsqbQuery]>,
) -> Generation {
    let sha256 = sha256.unwrap_or_else(|| sha256_of(&bytes));
    let server = Server::start(bytes);
    let url = server.url(&format!("social-network-sf{scale}-merged-fk.tar.zst"));
    let root = tempfile::tempdir().unwrap();
    let out = root.path().join(bench);
    let generator = LsqbGenerator::new(
        Target {
            out_dir: &out,
            bench_name: bench,
            tag: "t",
            spec_hash: None,
        },
        scale,
        LsqbSource::Remote {
            url,
            sha256,
        },
        queries,
    );
    let result = run(&generator);
    Generation {
        _root: root,
        out,
        server,
        result,
    }
}

/// Each query's name and `expected` in the `benchmark.yml` under `out`.
fn expected_counts(out: &Path) -> Vec<(String, Option<u64>)> {
    let yaml = fs::read_to_string(out.join("benchmark.yml")).expect("benchmark.yml is written");
    let bench: BenchmarkDefinition = serde_yaml::from_str(&yaml).unwrap();
    bench
        .queries
        .into_iter()
        .map(|q| (q.name, q.expected))
        .collect()
}

/// The names in `dir`, empty when it does not exist.
fn file_names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// The example's four counts, from the published table.
fn example_counts() -> Vec<(String, Option<u64>)> {
    [("q1", 8), ("q2", 3), ("q3", 6), ("q4", 8)]
        .into_iter()
        .map(|(name, count)| (name.to_string(), Some(count)))
        .collect()
}

/// The defect-free archive generates `q2` with the published SF 0.1 count as
/// its `expected` (the generator writes that, not the count of the tiny
/// archive's rows) and requests the one path a download of that archive
/// asks for. It is what makes every "is refused" test below mean what it
/// says.
#[test]
fn the_baseline_archive_generates() {
    let generation = generate(
        LsqbScale::Sf0_1,
        BENCH,
        archive(&base_files()),
        None,
        Some(&[LsqbQuery::Q2]),
    );
    let meta = generation
        .result
        .as_ref()
        .unwrap_or_else(|e| panic!("the baseline archive must generate: {e:#}"));
    assert_eq!(meta.relation_count, 4);
    assert_eq!(expected_counts(&generation.out), [(
        "q2".to_string(),
        Some(published_count(LsqbScale::Sf0_1, LsqbQuery::Q2))
    )]);
    assert_eq!(meta.extras.input_rows.get("Comment.csv"), Some(&6));
    assert_eq!(
        meta.extras.input_rows.get("Person_knows_Person.csv"),
        Some(&6)
    );
    assert_eq!(meta.extras.input_rows.get("Post.csv"), Some(&2));
    assert_eq!(generation.server.requested(), [format!("/{ARCHIVE}")]);
    assert!(generation.out.join("meta.json").is_file());
}

/// A `Remote` source on a loopback server generates what `Vendored`
/// generates, relation for relation, and the downloaded archive is deleted
/// afterwards (a `.part` too would be a leak).
#[test]
fn a_remote_archive_on_loopback_generates() {
    let bench = "lsqb-sfexample-t";
    let file = "social-network-sfexample-merged-fk.tar.zst";
    let remote = generate(
        LsqbScale::Example,
        bench,
        VENDORED.to_vec(),
        Some(VENDORED_SHA256.to_string()),
        None,
    );
    let meta = remote
        .result
        .as_ref()
        .unwrap_or_else(|e| panic!("the remote example must generate: {e:#}"));
    assert_eq!(remote.server.requested(), [format!("/{file}")]);
    assert_eq!(meta.extras.source, remote.server.url(file));
    assert_eq!(meta.extras.archive_sha256, VENDORED_SHA256);
    assert_eq!(expected_counts(&remote.out), example_counts());
    let left = file_names(&remote.out.join("raw"));
    assert!(
        left.is_empty(),
        "the downloaded archive is deleted, and no .part is left: {left:?}"
    );

    let root = tempfile::tempdir().unwrap();
    let out = root.path().join(bench);
    let vendored = run(&LsqbGenerator::new(
        Target {
            out_dir: &out,
            bench_name: bench,
            tag: "t",
            spec_hash: None,
        },
        LsqbScale::Example,
        LsqbSource::Vendored,
        None,
    ))
    .unwrap();
    assert_eq!(vendored.extras.source, "vendored");
    assert_eq!(expected_counts(&out), example_counts());
    let digests = |meta: &GeneratedMeta<LsqbExtras>| {
        meta.relations
            .iter()
            .map(|r| (r.name.clone(), r.rows, r.sha256.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(digests(meta), digests(&vendored));
    assert_eq!(meta.extras.input_rows, vendored.extras.input_rows);
}

/// A digest that is not the served bytes' is `BenchError::Integrity`, the
/// error names both digests, and nothing a benchmark could be read from is
/// left: no `meta.json`, no `benchmark.yml`, no archive or `.part` in `raw/`.
#[test]
fn a_wrong_digest_is_refused_and_leaves_no_meta() {
    let wrong = "0".repeat(64);
    let generation = generate(
        LsqbScale::Example,
        "lsqb-sfexample-t",
        VENDORED.to_vec(),
        Some(wrong.clone()),
        None,
    );
    let error = match &generation.result {
        | Ok(_) => panic!("a wrong digest must be refused"),
        | Err(error) => error,
    };
    assert!(
        error.chain().any(|cause| matches!(
            cause.downcast_ref::<BenchError>(),
            Some(BenchError::Integrity { .. })
        )),
        "{error:#}"
    );
    let message = format!("{error:#}");
    assert!(message.contains(&wrong), "{message}");
    assert!(message.contains(VENDORED_SHA256), "{message}");
    assert_eq!(generation.server.requested().len(), 1);
    assert!(!generation.out.join("meta.json").exists());
    assert!(!generation.out.join("benchmark.yml").exists());
    let left = file_names(&generation.out.join("raw"));
    assert!(left.is_empty(), "raw/ holds {left:?}");
}
```

Fails without: `the_baseline_archive_generates`: the generator's selection of the relations `q2` reads (`relations_read_by`, S3) or its reading past an unused table (S4), either broken, makes the archive fail or write other than 4 relations.
Fails without: `a_remote_archive_on_loopback_generates`: `LsqbSource::Remote`'s `download_verified` call (S4) removed, or the deletion of the downloaded archive after generation, makes the request list or the empty `raw/` assertion fail.
Fails without: `a_wrong_digest_is_refused_and_leaves_no_meta`: the digest argument of `download_verified` (S4) ignored makes `generate` succeed and the test panic with "a wrong digest must be refused".

- [ ] **Step 2: Run it to see it fail**

The code under test is S3's and S4's, already in the tree, so a first run is green. To see a test go red, make the wrong digest the right one and run it:

```bash
sed -i 's/let wrong = "0".repeat(64);/let wrong = sha256_of(VENDORED);/' kermit-generate/tests/lsqb_errors.rs
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test lsqb_errors a_wrong_digest_is_refused_and_leaves_no_meta
```

Expected: `test a_wrong_digest_is_refused_and_leaves_no_meta ... FAILED`, panicking with `a wrong digest must be refused`. Then undo the edit:

```bash
sed -i 's/let wrong = sha256_of(VENDORED);/let wrong = "0".repeat(64);/' kermit-generate/tests/lsqb_errors.rs
```

- [ ] **Step 3: Implement**

Nothing to implement: the harness is the test file of Step 1, and the generator it exercises is S3's and S4's.

- [ ] **Step 4: Run it to see it pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test lsqb_errors
```

Expected: `running 3 tests`, `test the_baseline_archive_generates ... ok`, `test a_remote_archive_on_loopback_generates ... ok`, `test a_wrong_digest_is_refused_and_leaves_no_meta ... ok`, `test result: ok. 3 passed; 0 failed`. Then `direnv exec . cargo fmt --all`.

- [ ] **Step 5: Commit**

```bash
git add -N kermit-generate/tests/lsqb_errors.rs
git commit -m "test(kermit-generate): the LSQB download path and a baseline archive on loopback" -- kermit-generate/tests/lsqb_errors.rs
```

### Task 5.2: Every streaming check on a malformed archive

**Files:**
- Modify: `kermit-generate/tests/lsqb_errors.rs` (append after `a_wrong_digest_is_refused_and_leaves_no_meta`, the last function)
- Test: `kermit-generate/tests/lsqb_errors.rs`

- [ ] **Step 1: Write the failing test**

Add this helper and these tests at the end of `kermit-generate/tests/lsqb_errors.rs`, after the closing brace of `a_wrong_digest_is_refused_and_leaves_no_meta`:

```rust

/// Generates `q2` from the archive of `files` and returns the refusal's
/// message, panicking when the archive generates. A refused archive is not a
/// cache, so no `meta.json` may exist.
fn refusal(files: Files) -> String {
    let generation = generate(
        LsqbScale::Sf0_1,
        BENCH,
        archive(&files),
        None,
        Some(&[LsqbQuery::Q2]),
    );
    let message = match &generation.result {
        | Ok(_) => panic!("the archive generated, but its defect should have refused it"),
        | Err(error) => format!("{error:#}"),
    };
    assert!(
        !generation.out.join("meta.json").exists(),
        "a refused archive left a meta.json: {message}"
    );
    message
}

/// A header that is not the table's names the entry and shows both lines.
#[test]
fn a_wrong_header_is_refused() {
    let wrong = format!("{COMMENT_HEADER}x");
    let message = refusal(edit(base_files(), "Comment.csv", COMMENT_HEADER, &wrong));
    assert!(
        message.contains(&format!(
            "{TOP}/Comment.csv: header is {wrong:?}, expected {COMMENT_HEADER:?}"
        )),
        "{message}"
    );
}

/// A row with more or fewer fields than the header names its line (the header
/// is line 1) and both counts.
#[test]
fn a_wrong_field_count_is_refused() {
    let cases = [
        // (file, from, to, line, found, width)
        ("Post.csv", "\n10|2|1|3\n", "\n10|2|1\n", 2, 3, 4),
        (
            "Person_knows_Person.csv",
            "\n1|2\n",
            "\n1|2|9\n",
            2,
            3,
            2,
        ),
    ];
    for (file, from, to, line, found, width) in cases {
        let message = refusal(edit(base_files(), file, from, to));
        assert!(
            message.contains(&format!("{TOP}/{file}:{line}: {found} fields, expected {width}")),
            "{message}"
        );
    }
}

/// An id field that is a word, ends in `\r` (a CRLF file) or is past
/// `u64::MAX` is not an id.
#[test]
fn an_id_that_is_not_a_number_is_refused() {
    let cases = [
        // (file, from, to, line, the bad field)
        ("Comment.csv", "\n1|3|3|10|\n", "\nx1|3|3|10|\n", 2, "x1"),
        (
            "Person_knows_Person.csv",
            "\n1|2\n",
            "\n1|2\r\n",
            2,
            "2\r",
        ),
        (
            "Post.csv",
            "\n10|2|1|3\n",
            "\n18446744073709551616|2|1|3\n",
            2,
            "18446744073709551616",
        ),
    ];
    for (file, from, to, line, field) in cases {
        let message = refusal(edit(base_files(), file, from, to));
        assert!(
            message.contains(&format!("{TOP}/{file}:{line}: column ")),
            "{message}"
        );
        assert!(
            message.contains(&format!("is {field:?}, not an id")),
            "{message}"
        );
    }
}

/// A required id that is empty names its line. (An empty `replyof_post` or
/// `replyof_comment` is not an error: the baseline holds such rows.)
#[test]
fn an_empty_required_field_is_refused() {
    let cases = [
        // (file, from, to, line)
        ("Post.csv", "\n10|2|1|3\n", "\n10||1|3\n", 2),
        ("Comment.csv", "\n2|1|3|10|\n", "\n2||3|10|\n", 3),
    ];
    for (file, from, to, line) in cases {
        let message = refusal(edit(base_files(), file, from, to));
        assert!(
            message.contains(&format!("{TOP}/{file}:{line}: column ")),
            "{message}"
        );
        assert!(message.contains(" is empty"), "{message}");
    }
}

/// `knows` stores each unordered pair once with `person1id < person2id`; a
/// row that is reversed, or has both ids equal, is refused.
#[test]
fn knows_out_of_order_is_refused() {
    let cases = [
        // (from, to, line, person1id, person2id)
        ("\n1|3\n", "\n3|2\n", 3, 3, 2),
        ("\n2|3\n", "\n4|4\n", 5, 4, 4),
    ];
    for (from, to, line, a, b) in cases {
        let message = refusal(edit(base_files(), "Person_knows_Person.csv", from, to));
        assert!(
            message.contains(&format!(
                "{TOP}/Person_knows_Person.csv:{line}: person1id {a} is not below person2id {b}"
            )),
            "{message}"
        );
    }
}

/// A comment replies to exactly one message: both parents set, or neither,
/// is refused with both fields shown.
#[test]
fn a_comment_with_two_parents_or_none_is_refused() {
    let cases = [
        // (from, to, line, replyof_post, replyof_comment)
        ("\n1|3|3|10|\n", "\n1|3|3|10|2\n", 2, "10", "2"),
        ("\n6|1|3|20|\n", "\n6|1|3||\n", 7, "", ""),
    ];
    for (from, to, line, post, comment) in cases {
        let message = refusal(edit(base_files(), "Comment.csv", from, to));
        assert!(
            message.contains(&format!(
                "{TOP}/Comment.csv:{line}: a comment replies to exactly one message, but \
                 replyof_post is {post:?} and replyof_comment is {comment:?}"
            )),
            "{message}"
        );
    }
}

/// A table the selected queries read that never appears is refused.
#[test]
fn a_missing_table_is_refused() {
    let message = refusal(without(base_files(), "Post.csv"));
    assert!(
        message.contains(&format!("the archive has no {TOP}/Post.csv")),
        "{message}"
    );
}

/// A table that appears twice is refused, not read twice.
#[test]
fn a_table_twice_is_refused() {
    let message = refusal(twice(base_files(), "Comment.csv"));
    assert!(
        message.contains(&format!("the archive holds {TOP}/Comment.csv twice")),
        "{message}"
    );
}
```

Fails without: `a_wrong_header_is_refused`: `csv::check_header` (S3) not called by the streaming pass (S4), so the archive generates and `refusal` panics.
Fails without: `a_wrong_field_count_is_refused`: `csv::split_row`'s width check (S3) removed.
Fails without: `an_id_that_is_not_a_number_is_refused`: `csv::parse_id`'s digit and overflow checks (S3) loosened to accept `\r` or a value past `u64::MAX`.
Fails without: `an_empty_required_field_is_refused`: `csv::parse_id`'s empty-field check (S3) removed.
Fails without: `knows_out_of_order_is_refused`: the `person1id < person2id` comparison in the streaming pass (S4) removed or made `<=`-blind to equal ids.
Fails without: `a_comment_with_two_parents_or_none_is_refused`: the exactly-one-parent check on `Comment` rows (S4), or its running when only `q2` is selected, removed.
Fails without: `a_missing_table_is_refused`: the "needed table never appeared" check after the pass (S4) removed.
Fails without: `a_table_twice_is_refused`: the "appears twice" check (S4) removed.

- [ ] **Step 2: Run it to see it fail**

The checks are S3's and S4's, already in the tree, so a first run is green. To see a defect test go red, make its defect a no-op and run it:

```bash
sed -i 's/let wrong = format!("{COMMENT_HEADER}x");/let wrong = COMMENT_HEADER.to_string();/' kermit-generate/tests/lsqb_errors.rs
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test lsqb_errors a_wrong_header_is_refused
```

Expected: `test a_wrong_header_is_refused ... FAILED`, panicking with `the archive generated, but its defect should have refused it`. Then undo the edit:

```bash
sed -i 's/let wrong = COMMENT_HEADER.to_string();/let wrong = format!("{COMMENT_HEADER}x");/' kermit-generate/tests/lsqb_errors.rs
```

- [ ] **Step 3: Implement**

Nothing to implement: the checks are S3's (`csv.rs`) and S4's (`mod.rs`). A message that differs from the names contract's is a finding against that story, not an edit here.

- [ ] **Step 4: Run it to see it pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-generate --test lsqb_errors
```

Expected: `running 11 tests`, each `... ok`, `test result: ok. 11 passed; 0 failed`. Then `direnv exec . cargo fmt --all`.

- [ ] **Step 5: Commit**

```bash
git commit -m "test(kermit-generate): every LSQB streaming check refuses its malformed archive" -- kermit-generate/tests/lsqb_errors.rs
```

## Story 6: The kind, `bench gen lsqb` and the YAMLs

- **Developer:** intermediate-dev
- **Files:** `kermit/src/kinds/lsqb.rs`, `kermit/src/kinds/mod.rs`, `kermit/src/bench/gen.rs`, `kermit/src/materialize.rs`, `benchmarks/lsqb-sf0.1.yml`, `benchmarks/lsqb-sf1.yml`, `benchmarks/lsqb-sf10.yml`, `benchmarks/lsqb-sf100.yml`, `kermit-bench/tests/spec_hashes.rs`
- **Interfaces:** exposes the `Lsqb` kind, `LsqbTools` and `bench gen lsqb`; uses `LsqbSpec` (S1), `LsqbSource`, `LsqbGenerator` (S3, S4)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --test spec_hashes && cargo test -p kermit --bin kermit -- kinds gen materialize'`
- **Review:** light (one line per recipe site; `kinds_agree_across_yaml_cli_and_dispatch` checks the sites agree)

Adds the LSQB kind to the binary, following the generated-benchmark recipe's steps 5 and 6. Task 6.1 writes `kermit/src/kinds/lsqb.rs` (`Lsqb`, `LsqbTools` with the `--lsqb-mirror` flag and its `KERMIT_LSQB_MIRROR` fallback, bench name, preflight, generate) and replaces story 1's placeholder arms in `materialize.rs` with `regenerate::<Lsqb>` and `Lsqb::KIND`. Task 6.2 registers it everywhere else in one change, because `kinds_agree_across_yaml_cli_and_dispatch` compares the YAMLs, the `bench gen` subcommands and the marker list, so none of the three can land alone: `GenSubcommand::Lsqb` and its `run` arm, the two tests' marker lists, the four committed YAMLs and their pins in `spec_hashes.rs` (hashes taken from the test's own printer, never typed). No landmine marker is in this code.

### Task 6.1: The `Lsqb` kind and the `materialize` arms

**Files:**
- Create: `kermit/src/kinds/lsqb.rs`
- Modify: `kermit/src/kinds/mod.rs` (the `mod` list and the `pub(crate) use` block, near `mod lubm;`)
- Modify: `kermit/src/materialize.rs` (the `use` line, `dispatch`, `kind_name`)
- Test: `kermit/src/kinds/lsqb.rs`

- [ ] **Step 1: Write the failing test**

Create `kermit/src/kinds/lsqb.rs` holding only its test module for now:

```rust
#[cfg(test)]
mod tests {
    use {
        super::{Lsqb, LsqbTools},
        crate::kinds::BenchmarkKind,
        kermit_bench::{LsqbScale, LsqbSpec},
        kermit_generate::lsqb::{archive_sha256, LsqbSource},
    };

    fn spec(scale: LsqbScale) -> LsqbSpec {
        LsqbSpec {
            scale,
            queries: None,
        }
    }

    fn tools(mirror: Option<&str>) -> LsqbTools {
        LsqbTools {
            lsqb_mirror: mirror.map(str::to_string),
        }
    }

    /// The scale's canonical text names the benchmark: `0.1` and `example`
    /// keep their spelling.
    #[test]
    fn bench_name_follows_the_scale_and_the_tag() {
        assert_eq!(
            Lsqb::bench_name(&spec(LsqbScale::Sf0_1), "dev").unwrap(),
            "lsqb-sf0.1-dev"
        );
        assert_eq!(
            Lsqb::bench_name(&spec(LsqbScale::Example), "dev").unwrap(),
            "lsqb-sfexample-dev"
        );
        assert_eq!(
            Lsqb::bench_name(&spec(LsqbScale::Sf100), "t").unwrap(),
            "lsqb-sf100-t"
        );
    }

    /// The vendored example needs no download, and a mirror does not change
    /// that.
    #[test]
    fn preflight_resolves_the_example_to_the_vendored_archive() {
        assert_eq!(
            Lsqb::preflight(&spec(LsqbScale::Example), tools(None)).unwrap(),
            LsqbSource::Vendored
        );
        assert_eq!(
            Lsqb::preflight(&spec(LsqbScale::Example), tools(Some("http://127.0.0.1:1"))).unwrap(),
            LsqbSource::Vendored
        );
    }

    /// A scale resolves to LDBC's URL and its pinned digest; a mirror replaces
    /// the host (a trailing `/` trimmed) and leaves the digest alone.
    #[test]
    fn preflight_resolves_a_scale_to_its_url_and_pinned_digest() {
        assert_eq!(
            Lsqb::preflight(&spec(LsqbScale::Sf1), tools(None)).unwrap(),
            LsqbSource::Remote {
                url: "https://datasets.ldbcouncil.org/lsqb/social-network-sf1-merged-fk.tar.zst"
                    .to_string(),
                sha256: archive_sha256(LsqbScale::Sf1).to_string(),
            }
        );
        for (mirror, url) in [
            (
                "http://127.0.0.1:8080/lsqb",
                "http://127.0.0.1:8080/lsqb/social-network-sf0.1-merged-fk.tar.zst",
            ),
            (
                "https://m.invalid/lsqb/",
                "https://m.invalid/lsqb/social-network-sf0.1-merged-fk.tar.zst",
            ),
        ] {
            assert_eq!(
                Lsqb::preflight(&spec(LsqbScale::Sf0_1), tools(Some(mirror))).unwrap(),
                LsqbSource::Remote {
                    url: url.to_string(),
                    sha256: archive_sha256(LsqbScale::Sf0_1).to_string(),
                },
                "mirror {mirror}"
            );
        }
    }

    /// A mirror that is not http(s) is refused, naming the flag and the value.
    #[test]
    fn preflight_refuses_a_mirror_that_is_not_http() {
        for mirror in ["ftp://x", "/srv/lsqb", "127.0.0.1:8080"] {
            let err = Lsqb::preflight(&spec(LsqbScale::Sf1), tools(Some(mirror)))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                format!("--lsqb-mirror {mirror:?} must start with http:// or https://")
            );
        }
    }
}
```

Then in `kermit/src/kinds/mod.rs` replace

```rust
mod job;
mod lubm;
```

with

```rust
mod job;
mod lsqb;
mod lubm;
```

and, in the `pub(crate) use` block, replace

```rust
    job::Job,
    lubm::{Lubm, LubmTools},
```

with

```rust
    job::Job,
    lsqb::Lsqb,
    lubm::{Lubm, LubmTools},
```

(`LsqbTools` joins this list in task 6.2, when `gen.rs` first names it.)

Fails without: `preflight_refuses_a_mirror_that_is_not_http`: the `starts_with` check removed from `preflight`.
Fails without: `preflight_resolves_a_scale_to_its_url_and_pinned_digest`: `LsqbSource::for_scale` not passed the mirror (the mirror cases would resolve to LDBC's URL).
Fails without: `bench_name_follows_the_scale_and_the_tag`: the name built from `{:?}` of the scale (`Sf0_1`) instead of its canonical text.
Fails without: `preflight_resolves_the_example_to_the_vendored_archive`: `preflight` building a `Remote` source for `Example`.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- kinds::lsqb`

Expected: the build fails with `error[E0432]: unresolved import `lsqb::Lsqb`` in `kinds/mod.rs` and `unresolved imports `super::Lsqb`, `super::LsqbTools`` in the test module.

- [ ] **Step 3: Implement**

In `kermit/src/kinds/lsqb.rs`, insert this immediately above `#[cfg(test)]`:

```rust
//! `kind: lsqb` and `bench gen lsqb`: LSQB's four queries (Q1 to Q4) over the
//! LDBC SNB social network, with LSQB's published counts as `expected`.

use {
    super::BenchmarkKind,
    kermit_bench::LsqbSpec,
    kermit_generate::lsqb::{LsqbGenerator, LsqbSource},
    kermit_rdf::generator::Target,
};

/// The LSQB kind: one pinned `merged-fk` archive streamed into binary and
/// unary relations (`kermit_generate::lsqb::LsqbGenerator`), and the queries
/// the spec selects.
pub(crate) struct Lsqb;

/// The one setting LSQB takes from outside the spec: where the archives
/// come from, as a flag with an environment fallback. The pinned digest is
/// checked whatever the host, so a mirror cannot change the data.
#[derive(clap::Args, Debug, Clone, Default)]
pub(crate) struct LsqbTools {
    /// Download LSQB archives from this base URL instead of LDBC's (the
    /// pinned digest is still checked)
    #[arg(long, value_name = "URL", env = "KERMIT_LSQB_MIRROR")]
    pub(crate) lsqb_mirror: Option<String>,
}

impl BenchmarkKind for Lsqb {
    type Ready = LsqbSource;
    type Spec = LsqbSpec;
    type Tools = LsqbTools;

    const KIND: &'static str = "lsqb";

    /// `lsqb-sf<scale>-<tag>`, the scale in its canonical text
    /// (`lsqb-sf0.1-dev`, `lsqb-sfexample-dev`).
    fn bench_name(spec: &LsqbSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("lsqb-sf{}-{tag}", spec.scale))
    }

    /// Refuses a mirror that is not `http://` or `https://`, then resolves
    /// where the archive comes from. Nothing is downloaded or written here:
    /// the generator downloads inside `generate`.
    fn preflight(spec: &LsqbSpec, tools: LsqbTools) -> anyhow::Result<LsqbSource> {
        if let Some(mirror) = tools.lsqb_mirror.as_deref() {
            if !(mirror.starts_with("http://") || mirror.starts_with("https://")) {
                anyhow::bail!("--lsqb-mirror {mirror:?} must start with http:// or https://");
            }
        }
        Ok(LsqbSource::for_scale(
            spec.scale,
            tools.lsqb_mirror.as_deref(),
        ))
    }

    fn generate(
        spec: &LsqbSpec, source: &LsqbSource, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let generator =
            LsqbGenerator::new(target, spec.scale, source.clone(), spec.queries.as_deref());
        let meta = kermit_generate::run(&generator)?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}

```

In `kermit/src/materialize.rs`, replace the import

```rust
    crate::kinds::{tools_from_env, BenchmarkKind, H2o, Job, Lubm, Snap, Watdiv, WatdivBasic},
```

with

```rust
    crate::kinds::{tools_from_env, BenchmarkKind, H2o, Job, Lsqb, Lubm, Snap, Watdiv, WatdivBasic},
```

then replace story 1's placeholder in `dispatch`

```rust
        | GeneratorSpec::Lsqb(_) => anyhow::bail!("the lsqb generator is not wired yet"),
```

with

```rust
        | GeneratorSpec::Lsqb(spec) => {
            regenerate::<Lsqb>(spec, clear, bench_name, out_dir, spec_hash)
        },
```

and the placeholder in `kind_name`

```rust
        | GeneratorSpec::Lsqb(_) => "lsqb",
```

with

```rust
        | GeneratorSpec::Lsqb(_) => Lsqb::KIND,
```

- [ ] **Step 4: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- kinds materialize`

Expected: the four `kinds::lsqb::tests` pass, and so does every other test of `kinds` and `materialize` (`kinds_agree_across_yaml_cli_and_dispatch` is unchanged, since no YAML, subcommand or marker names `lsqb` yet).

- [ ] **Step 5: Commit**

```bash
direnv exec . cargo fmt --all
git add -N kermit/src/kinds/lsqb.rs
git commit -m "feat(kermit): the lsqb kind on the kind layer, with --lsqb-mirror" -- kermit/src/kinds/lsqb.rs kermit/src/kinds/mod.rs kermit/src/materialize.rs
```

### Task 6.2: `bench gen lsqb`, the marker lists, the YAMLs and their pins

**Files:**
- Create: `benchmarks/lsqb-sf0.1.yml`, `benchmarks/lsqb-sf1.yml`, `benchmarks/lsqb-sf10.yml`, `benchmarks/lsqb-sf100.yml`
- Modify: `kermit/src/bench/gen.rs:13-18,95-200,355-470` (imports, `GenSubcommand`, `run`, the two tests)
- Modify: `kermit/src/kinds/mod.rs` (the `pub(crate) use` block and the test module's lists)
- Modify: `kermit-bench/tests/spec_hashes.rs` (the count, `COMMITTED`, `OMITTED_DEFAULTS`, `FULLY_POPULATED_HASHES`, `KIND_FORMS`, `FULLY_POPULATED`)
- Test: `kermit/src/bench/gen.rs`, `kermit/src/kinds/mod.rs`, `kermit-bench/tests/spec_hashes.rs`

- [ ] **Step 1: Write the failing tests**

(a) In `kermit/src/bench/gen.rs`, in `mod tests`, the spec-extracting `match subcommand` of `parse_gen` ends with

```rust
            | GenSubcommand::WatdivBasic {
                spec, ..
            } => spec.into(),
        }
    }
```

Replace it with

```rust
            | GenSubcommand::WatdivBasic {
                spec, ..
            } => spec.into(),
            | GenSubcommand::Lsqb {
                spec, ..
            } => spec.into(),
        }
    }
```

(b) In `required_flags_parse_as_required_yaml_keys`, replace

```rust
            (
                vec!["watdiv-basic", "--scale", "7", "--tag", "t"],
                "kind: watdiv-basic\nscale: 7\n".to_string(),
            ),
        ];
```

with

```rust
            (
                vec!["watdiv-basic", "--scale", "7", "--tag", "t"],
                "kind: watdiv-basic\nscale: 7\n".to_string(),
            ),
            (
                vec!["lsqb", "--scale", "0.1", "--tag", "t"],
                "kind: lsqb\nscale: 0.1\n".to_string(),
            ),
            (
                vec![
                    "lsqb",
                    "--scale",
                    "100",
                    "--queries",
                    "q2,q3,q4",
                    "--tag",
                    "t",
                ],
                "kind: lsqb\nscale: 100\nqueries: [q2, q3, q4]\n".to_string(),
            ),
        ];
```

and, at the end of the same test, replace

```rust
        assert_ne!(
            parse_gen(&["job", "--template", "6", "--tag", "t"]),
            parse_gen(&["job", "--template", "7", "--tag", "t"])
        );
    }
```

with

```rust
        assert_ne!(
            parse_gen(&["job", "--template", "6", "--tag", "t"]),
            parse_gen(&["job", "--template", "7", "--tag", "t"])
        );
        assert_ne!(
            parse_gen(&["lsqb", "--scale", "0.1", "--tag", "t"]),
            parse_gen(&["lsqb", "--scale", "1", "--tag", "t"])
        );
    }
```

(c) In `kermit/src/kinds/mod.rs`, in the test module, replace

```rust
        super::{BenchmarkKind, H2o, Job, Lubm, Snap, Watdiv, WatdivBasic},
```

with

```rust
        super::{BenchmarkKind, H2o, Job, Lsqb, Lubm, Snap, Watdiv, WatdivBasic},
```

in `kinds_agree_across_yaml_cli_and_dispatch` replace

```rust
            Job::KIND,
            Lubm::KIND,
```

with

```rust
            Job::KIND,
            Lsqb::KIND,
            Lubm::KIND,
```

and in `tool_flags_name_their_environment_variables` replace

```rust
        assert_eq!(tool_env::<Job>(), table(&[]));
```

with

```rust
        assert_eq!(tool_env::<Job>(), table(&[]));
        assert_eq!(
            tool_env::<Lsqb>(),
            table(&[("lsqb-mirror", "KERMIT_LSQB_MIRROR")])
        );
```

(d) In `kermit-bench/tests/spec_hashes.rs`, replace

```rust
/// The `benchmarks/*.yml` files that carry a `generator:` block: 33 JOB
/// templates, two each of H2O, SNAP, LUBM and WatDiv, and `watdiv-basic`.
const COMMITTED_SPEC_COUNT: usize = 42;
```

with

```rust
/// The `benchmarks/*.yml` files that carry a `generator:` block: 33 JOB
/// templates, two each of H2O, SNAP, LUBM and WatDiv, `watdiv-basic`, and the
/// four LSQB scale factors (`lsqb-sf0.1`, `lsqb-sf1`, `lsqb-sf10`,
/// `lsqb-sf100`).
const COMMITTED_SPEC_COUNT: usize = 46;
```

In `KIND_FORMS`, replace

```rust
    KindForms {
        kind: "job",
        omitted: "kind: job\ntemplate: 6\n",
        written: "kind: job\ntemplate: 6\n",
        changed: None,
    },
];
```

with

```rust
    KindForms {
        kind: "job",
        omitted: "kind: job\ntemplate: 6\n",
        written: "kind: job\ntemplate: 6\n",
        changed: None,
    },
    KindForms {
        kind: "lsqb",
        omitted: "kind: lsqb\nscale: 1\n",
        written: "kind: lsqb\nscale: 1\n",
        changed: None,
    },
];
```

In `FULLY_POPULATED`, replace

```rust
    (
        "h2o",
        "kind: h2o\nscale: 10000001\nseed: 109\norder: sorted\n",
    ),
];
```

with

```rust
    (
        "h2o",
        "kind: h2o\nscale: 10000001\nseed: 109\norder: sorted\n",
    ),
    (
        "lsqb",
        "kind: lsqb\nscale: 0.1\nqueries: [q4, q2]\n",
    ),
];
```

Fails without: `committed_specs_keep_their_hashes`: any of the four YAMLs missing (the count is then below 46), or a YAML's `scale` or `queries` changed after it is pinned.
Fails without: `omitted_defaults_hash_as_written_defaults`: the `lsqb` row missing from `OMITTED_DEFAULTS` (the pin then holds 6 kinds, not 7), or its `KindForms` entry removed (7 pinned, 6 forms).
Fails without: `kinds_agree_across_yaml_cli_and_dispatch`: the `bench gen lsqb` subcommand, a committed `kind: lsqb` YAML or `Lsqb::KIND` missing.
Fails without: `tool_flags_name_their_environment_variables`: `env = "KERMIT_LSQB_MIRROR"` removed from `--lsqb-mirror`.
Fails without: `required_flags_parse_as_required_yaml_keys`: `GenSubcommand::Lsqb` not flattening `LsqbSpec` (`--scale` and `--queries` would not parse), or its clap defaults differing from serde's.

- [ ] **Step 2: Run it to see it fail**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --test spec_hashes; cargo test -p kermit --bin kermit -- kinds gen'`

Expected: `committed_specs_keep_their_hashes` fails with `the number of committed generator specs changed` (42 found, 46 expected); the second command fails to compile with `error[E0599]: no variant named `Lsqb` found for enum `GenSubcommand``.

- [ ] **Step 3: Implement**

(a) In `kermit/src/kinds/mod.rs`, replace

```rust
    lsqb::Lsqb,
    lubm::{Lubm, LubmTools},
```

with

```rust
    lsqb::{Lsqb, LsqbTools},
    lubm::{Lubm, LubmTools},
```

(b) In `kermit/src/bench/gen.rs`, replace the import

```rust
        kinds::{
            BenchmarkKind, H2o, Job, Lubm, LubmTools, NoTools, Snap, Watdiv, WatdivBasic,
            WatdivTools,
        },
```

with

```rust
        kinds::{
            BenchmarkKind, H2o, Job, Lsqb, LsqbTools, Lubm, LubmTools, NoTools, Snap, Watdiv,
            WatdivBasic, WatdivTools,
        },
```

add the variant after `Job`: replace

```rust
    /// Generate one Join Order Benchmark template on the fly (needs DuckDB)
    Job {
        #[command(flatten)]
        spec: kermit_bench::JobSpec,

        #[command(flatten)]
        tools: NoTools,

        #[command(flatten)]
        target: GenTarget,
    },
}
```

with

```rust
    /// Generate one Join Order Benchmark template on the fly (needs DuckDB)
    Job {
        #[command(flatten)]
        spec: kermit_bench::JobSpec,

        #[command(flatten)]
        tools: NoTools,

        #[command(flatten)]
        target: GenTarget,
    },

    /// Generate an LSQB subgraph-query benchmark (LDBC SNB social network)
    Lsqb {
        #[command(flatten)]
        spec: kermit_bench::LsqbSpec,

        #[command(flatten)]
        tools: LsqbTools,

        #[command(flatten)]
        target: GenTarget,
    },
}
```

and the `run` arm: replace

```rust
        | GenSubcommand::Job {
            spec,
            tools,
            target,
        } => gen::<Job>(spec, tools, target),
    }
}
```

with

```rust
        | GenSubcommand::Job {
            spec,
            tools,
            target,
        } => gen::<Job>(spec, tools, target),

        | GenSubcommand::Lsqb {
            spec,
            tools,
            target,
        } => gen::<Lsqb>(spec, tools, target),
    }
}
```

(c) Create the four YAMLs.

`benchmarks/lsqb-sf0.1.yml`:

```yaml
name: lsqb-sf0.1
description: "LSQB q1 to q4 over the LDBC SNB social network at SF 0.1 (a 4.0 MB download)"
generator:
  kind: lsqb
  scale: 0.1
```

`benchmarks/lsqb-sf1.yml`:

```yaml
name: lsqb-sf1
description: "LSQB q1 to q4 over the LDBC SNB social network at SF 1 (a 44 MB download)"
generator:
  kind: lsqb
  scale: 1
```

`benchmarks/lsqb-sf10.yml`:

```yaml
name: lsqb-sf10
description: "LSQB q1 to q4 over the LDBC SNB social network at SF 10 (a 432 MB download)"
generator:
  kind: lsqb
  scale: 10
```

`benchmarks/lsqb-sf100.yml`:

```yaml
name: lsqb-sf100
description: "LSQB q2 to q4 over the LDBC SNB social network at SF 100 (a 4.25 GB download); q1, with 38.3 billion answers, is left out"
generator:
  kind: lsqb
  scale: 100
  queries: [q2, q3, q4]
```

- [ ] **Step 4: Pin the hashes**

The pins are the test's own output, never typed. Run the printer:

Run: `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-bench --test spec_hashes -- --ignored --nocapture print_committed_spec_hashes`

It prints the three tables. In `kermit-bench/tests/spec_hashes.rs`, add only the new rows, each copied from the printed output unchanged:

- into `COMMITTED`, directly after the `"job-9.yml"` row and before `"lubm-example.yml"`, the four rows for `lsqb-sf0.1.yml`, `lsqb-sf1.yml`, `lsqb-sf10.yml`, `lsqb-sf100.yml`, in that order;
- into `OMITTED_DEFAULTS`, after the `"job"` row, the `"lsqb"` row;
- into `FULLY_POPULATED_HASHES`, after the `"h2o"` row, the `"lsqb"` row.

Every existing row must equal what the printer printed for it; if one differs, stop (a spec's serialisation moved, which this story must not do). Run `direnv exec . cargo fmt --all`, which lays the pasted `("name", "hash"),` rows out like their neighbours.

- [ ] **Step 5: Run it to see it pass**

Run: `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --test spec_hashes && cargo test -p kermit --bin kermit -- kinds gen materialize'`

Expected: the three `spec_hashes` tests pass, and `kinds_agree_across_yaml_cli_and_dispatch`, `tool_flags_name_their_environment_variables`, `required_flags_parse_as_required_yaml_keys` and the `kinds::lsqb` tests pass (`test result: ok.` for both commands).

- [ ] **Step 6: Commit**

```bash
git add -N benchmarks/lsqb-sf0.1.yml benchmarks/lsqb-sf1.yml benchmarks/lsqb-sf10.yml benchmarks/lsqb-sf100.yml
git commit -m "feat(kermit): bench gen lsqb, its four committed YAMLs and their spec-hash pins" -- kermit/src/bench/gen.rs kermit/src/kinds/mod.rs kermit-bench/tests/spec_hashes.rs benchmarks/lsqb-sf0.1.yml benchmarks/lsqb-sf1.yml benchmarks/lsqb-sf10.yml benchmarks/lsqb-sf100.yml
```

## Story 7: End-to-end and CLI tests

- **Developer:** intermediate-dev
- **Files:** `kermit/tests/lsqb_generate.rs`, `kermit/tests/cli_lsqb_gen.rs`
- **Interfaces:** none exposed; uses `LsqbGenerator`, `LsqbSource` (S3, S4), `bench gen lsqb` (S6), `common::generated::{bench_dir, assert_every_cell_answers_expected}`
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test lsqb_generate --test cli_lsqb_gen`
- **Review:** deep

This story adds two integration test files to the `kermit` crate and changes no production code. `lsqb_generate.rs` generates the vendored `example` archive with `kermit_generate::run` and `LsqbSource::Vendored` into a cache directory, pins the four emitted counts to the published 8, 3, 6, 8, then runs the shared hook `assert_every_cell_answers_expected`, which runs `bench probe -i all -a all` under every optimiser and requires every query verified against its `expected` on every cell. `cli_lsqb_gen.rs` drives the binary under a scratch `XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME`: `bench gen lsqb --scale example` writes a cache; a mirror (`--lsqb-mirror`, or `KERMIT_LSQB_MIRROR`) serving the wrong bytes fails on the pinned digest after one request for the archive's path and leaves no cache; a mirror that is not `http(s)` is refused by the preflight before any file exists. Nothing is downloaded from the network: the mirror is a loopback server. No landmine marker appears in this code.

### Task 7.1: The example on every cell

**Files:**
- Create: `kermit/tests/lsqb_generate.rs`
- Test: `kermit/tests/lsqb_generate.rs`

- [ ] **Step 1: Write the failing test**

Create `kermit/tests/lsqb_generate.rs`:

```rust
//! End-to-end LSQB check: the vendored `example` archive goes through
//! `kermit_generate::run` into a cache directory, then the shared hook
//! (`common/generated.rs`) runs `bench probe -i all -a all` over it under every
//! optimiser, and every query on every cell must return the count the
//! generator recorded as `expected`.
//!
//! It lives in the `kermit` crate because only this crate has both the
//! generator and the binary the hook runs.
//!
//! The four counts are pinned here to the published values for the example
//! (LSQB's `expected-output.csv`: 8, 3, 6, 8), so a generator that recorded
//! the joins' own answers as `expected` would still fail the first assertion.

mod common;

use {
    common::generated::{assert_every_cell_answers_expected, bench_dir},
    kermit_bench::{BenchmarkDefinition, LsqbScale},
    kermit_generate::{
        lsqb::{LsqbGenerator, LsqbSource},
        run,
    },
    kermit_rdf::generator::Target,
    std::fs,
};

/// The benchmark name the generation uses; `kermit_generate::run` requires the
/// output directory's last component to equal it.
const BENCH_NAME: &str = "lsqb-sfexample-test";

/// The example's published counts, in query order.
const EXAMPLE_COUNTS: [(&str, u64); 4] = [("q1", 8), ("q2", 3), ("q3", 6), ("q4", 8)];

/// Every query returns its `expected` count on every cell, under every
/// optimiser, over all 17 relations of the example.
///
/// The hook runs `bench probe -i all -a all` over the generated cache once per
/// optimiser, so a cell or an optimiser added later reaches this test with no
/// edit here.
#[test]
fn every_cell_answers_the_example_counts() {
    let root = tempfile::tempdir().expect("create the cache home");
    let dir = bench_dir(root.path(), BENCH_NAME);
    let generator = LsqbGenerator::new(
        Target {
            out_dir: &dir,
            bench_name: BENCH_NAME,
            tag: "test",
            spec_hash: None,
        },
        LsqbScale::Example,
        LsqbSource::Vendored,
        None,
    );
    let meta = run(&generator).expect("the vendored example must generate");
    assert_eq!(meta.relation_count, 17);
    assert_eq!(meta.query_count, 4);

    let yaml = fs::read_to_string(dir.join("benchmark.yml")).expect("benchmark.yml is written");
    let bench: BenchmarkDefinition = serde_yaml::from_str(&yaml).expect("benchmark.yml parses");
    let emitted: Vec<(String, Option<u64>)> = bench
        .queries
        .iter()
        .map(|q| (q.name.clone(), q.expected))
        .collect();
    let published: Vec<(String, Option<u64>)> = EXAMPLE_COUNTS
        .iter()
        .map(|&(name, count)| (name.to_string(), Some(count)))
        .collect();
    assert_eq!(emitted, published);

    assert_every_cell_answers_expected(root.path(), BENCH_NAME);
}
```

Fails without: `every_cell_answers_the_example_counts`: a wrong `published_count` or a wrong relation, rule or `Emit` in S3/S4 (the knows reversal, a union's second source, `comment_replyof_message`'s two feeds) changes either the emitted counts or a join's answer, so the pin or the probe's verification fails.

- [ ] **Step 2: Run it to see it fail**

The generator is S3's and S4's, already in the tree, so a first run is green. To see the pin go red, change a published count in the test and run it:

```bash
sed -i 's/("q1", 8)/("q1", 9)/' kermit/tests/lsqb_generate.rs
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test lsqb_generate
```

Expected: `test every_cell_answers_the_example_counts ... FAILED`, with `assertion `left == right` failed` showing `("q1", Some(8))` on the left and `("q1", Some(9))` on the right. Then undo the edit:

```bash
sed -i 's/("q1", 9)/("q1", 8)/' kermit/tests/lsqb_generate.rs
```

- [ ] **Step 3: Implement**

Nothing to implement: the test file of Step 1 is the whole change.

- [ ] **Step 4: Run it to see it pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test lsqb_generate
```

Expected: `running 1 test`, `test every_cell_answers_the_example_counts ... ok`, `test result: ok. 1 passed; 0 failed` (on a host that is not Linux the probe is skipped with a stderr line and the YAML checks still run). Then `direnv exec . cargo fmt --all`.

- [ ] **Step 5: Commit**

```bash
git add -N kermit/tests/lsqb_generate.rs
git commit -m "test(kermit): the LSQB example answers its published counts on every cell" -- kermit/tests/lsqb_generate.rs
```

### Task 7.2: `bench gen lsqb` through the binary

**Files:**
- Create: `kermit/tests/cli_lsqb_gen.rs`
- Test: `kermit/tests/cli_lsqb_gen.rs`

- [ ] **Step 1: Write the failing test**

Create `kermit/tests/cli_lsqb_gen.rs`:

```rust
//! CLI end-to-end for LSQB: `bench gen lsqb` on the vendored example, and its
//! `--lsqb-mirror` / `KERMIT_LSQB_MIRROR` against a loopback HTTP server. No
//! network is used.
//!
//! `XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME` point at temp
//! dirs, so the shared cache, the real `benchmarks/` and Criterion's output
//! are never touched. Linux only, as the other CLI tests that set
//! `XDG_CACHE_HOME`.
//!
//! The server records the path of every request, so a test can tell which
//! archive a mirror was asked for.

use {
    kermit_bench::{BenchmarkDefinition, LsqbScale},
    kermit_generate::lsqb::{archive_sha256, COUNTS_SOURCE, VENDORED_SHA256},
    std::{
        fs,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        path::{Path, PathBuf},
        process::{Command, Output},
        sync::{Arc, Mutex},
    },
    tempfile::TempDir,
};

/// The path a mirror is asked for at SF 0.1.
const ARCHIVE_PATH: &str = "/social-network-sf0.1-merged-fk.tar.zst";

fn kermit_bin() -> PathBuf { PathBuf::from(env!("CARGO_BIN_EXE_kermit")) }

fn skip_unsupported() -> bool {
    if cfg!(not(target_os = "linux")) {
        eprintln!("skipping cli_lsqb_gen test: XDG_CACHE_HOME needs Linux");
        return true;
    }
    false
}

/// A loopback HTTP server that answers every request with the same body and
/// records each request's path.
struct Server {
    base: String,
    paths: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Binds a loopback port and serves `body` from detached threads that end
    /// with the test process.
    fn start(body: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&paths);
        let body: Arc<[u8]> = body.into();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = Arc::clone(&seen);
                let body = Arc::clone(&body);
                std::thread::spawn(move || respond(stream, &seen, &body));
            }
        });
        Self {
            base,
            paths,
        }
    }

    /// The paths requested so far, in arrival order.
    fn requested(&self) -> Vec<String> { self.paths.lock().unwrap().clone() }
}

/// Reads one request head, records its path, then answers `200 OK` with
/// `body` and closes.
fn respond(mut stream: TcpStream, seen: &Mutex<Vec<String>>, body: &[u8]) {
    let mut request = Vec::new();
    let mut buf = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buf) {
            | Ok(0) | Err(_) => return,
            | Ok(n) => request.extend_from_slice(&buf[..n]),
        }
    }
    // The request line is `GET /path HTTP/1.1`.
    let head = String::from_utf8_lossy(&request);
    if let Some(path) = head.split_whitespace().nth(1) {
        seen.lock().unwrap().push(path.to_string());
    }
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
    let _ = stream.write_all(body);
}

/// Three temp dirs: the cache root, the workspace and Criterion's home.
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

    /// A `kermit` command inside the sandbox, with no mirror in its
    /// environment unless the test sets one.
    fn kermit(&self) -> Command {
        let mut command = Command::new(kermit_bin());
        command
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .env("XDG_CACHE_HOME", self.cache.path())
            .env("KERMIT_WORKSPACE", self.workspace.path())
            .env("CRITERION_HOME", self.criterion.path())
            .env_remove("KERMIT_LSQB_MIRROR")
            // Reach the loopback server directly, whatever proxy the host sets.
            .env("NO_PROXY", "127.0.0.1")
            .env("no_proxy", "127.0.0.1");
        command
    }

    /// `bench gen lsqb --scale <scale> --tag t <extra…>`.
    fn gen_lsqb(&self, scale: &str, extra: &[&str]) -> Output {
        self.kermit()
            .args(["bench", "gen", "lsqb", "--scale", scale, "--tag", "t"])
            .args(extra)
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

/// A mirror that served the wrong bytes: the run failed on the pinned SF 0.1
/// digest after one request for the archive's path, and left nothing a
/// benchmark could be read from (`prepare` created the directory, but there is
/// no `meta.json` and no `benchmark.yml`, and `raw/` holds no archive and no
/// `.part`).
fn assert_refused_on_the_digest(sandbox: &Sandbox, server: &Server, output: &Output) {
    let text = combined(output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("integrity check failed"), "{text}");
    assert!(
        text.contains(archive_sha256(LsqbScale::Sf0_1)),
        "the pinned digest is named: {text}"
    );
    assert_eq!(server.requested(), [ARCHIVE_PATH], "{text}");

    let dir = sandbox.cache_subdir("lsqb-sf0.1-t");
    assert!(
        !dir.join("meta.json").exists(),
        "a failed run is not a cache"
    );
    assert!(!dir.join("benchmark.yml").exists());
    let raw = file_names(&dir.join("raw"));
    assert!(
        raw.iter()
            .all(|name| !name.ends_with(".tar.zst") && !name.ends_with(".part")),
        "raw/ holds {raw:?}"
    );
}

/// `bench gen lsqb --scale example` reads the embedded archive (no network),
/// writes `lsqb-sfexample-t` with its 17 relations, `benchmark.yml` and
/// `meta.json`, and records the published counts and where they come from.
#[test]
fn bench_gen_lsqb_example_writes_a_cache() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();

    let output = sandbox.gen_lsqb("example", &[]);
    let text = combined(&output);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("[gen lsqb] wrote"), "{text}");
    assert!(text.contains("lsqb-sfexample-t"), "{text}");
    assert!(text.contains("relations=17, queries=4"), "{text}");

    let dir = sandbox.cache_subdir("lsqb-sfexample-t");
    for file in [
        "benchmark.yml",
        "meta.json",
        "country.parquet",
        "person_knows_person.parquet",
        "person_likes_message.parquet",
    ] {
        assert!(
            dir.join(file).is_file(),
            "{file} missing from {}",
            dir.display()
        );
    }
    let meta = read_json(&dir.join("meta.json"));
    assert_eq!(meta["kind"], "lsqb");
    assert_eq!(meta["tag"], "t");
    assert_eq!(meta["relation_count"], 17);
    assert_eq!(meta["scale"], "example");
    assert_eq!(meta["source"], "vendored");
    assert_eq!(meta["archive_sha256"], VENDORED_SHA256);
    assert_eq!(meta["counts_source"], COUNTS_SOURCE);
    assert!(
        meta.get("spec_hash").is_none_or(|hash| hash.is_null()),
        "an imperative run records no spec hash: {meta}"
    );

    let yaml = fs::read_to_string(dir.join("benchmark.yml")).unwrap();
    let bench: BenchmarkDefinition = serde_yaml::from_str(&yaml).unwrap();
    let counts: Vec<(String, Option<u64>)> = bench
        .queries
        .into_iter()
        .map(|q| (q.name, q.expected))
        .collect();
    let want: Vec<(String, Option<u64>)> = [("q1", 8), ("q2", 3), ("q3", 6), ("q4", 8)]
        .into_iter()
        .map(|(name, count)| (name.to_string(), Some(count)))
        .collect();
    assert_eq!(counts, want);
}

/// `--lsqb-mirror` redirects the download to the mirror, and the pinned digest
/// is still checked: a mirror serving other bytes fails on it.
#[test]
fn a_mirror_serving_the_wrong_bytes_fails_on_the_digest() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();
    let server = Server::start(b"these bytes are not an archive".to_vec());

    let output = sandbox.gen_lsqb("0.1", &["--lsqb-mirror", &server.base]);
    assert_refused_on_the_digest(&sandbox, &server, &output);
}

/// `KERMIT_LSQB_MIRROR` is the flag's environment fallback, and a trailing
/// `/` on the base does not double the slash in the requested path.
#[test]
fn the_mirror_environment_variable_is_read() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();
    let server = Server::start(b"these bytes are not an archive".to_vec());

    let output = sandbox
        .kermit()
        .env("KERMIT_LSQB_MIRROR", format!("{}/", server.base))
        .args(["bench", "gen", "lsqb", "--scale", "0.1", "--tag", "t"])
        .output()
        .unwrap();
    assert_refused_on_the_digest(&sandbox, &server, &output);
}

/// A mirror that is not `http://` or `https://` is refused by the preflight,
/// which exits 1 naming the flag before any file or directory exists.
#[test]
fn a_mirror_that_is_not_http_is_refused() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();

    let output = sandbox.gen_lsqb("0.1", &["--lsqb-mirror", "ftp://x"]);
    let text = combined(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(
        text.contains("--lsqb-mirror \"ftp://x\" must start with http:// or https://"),
        "{text}"
    );
    assert!(
        !sandbox.cache_subdir("lsqb-sf0.1-t").exists(),
        "the preflight creates no directory"
    );
}
```

Fails without: `bench_gen_lsqb_example_writes_a_cache`: `GenSubcommand::Lsqb` or its `gen::<Lsqb>` arm (S6) removed, so clap rejects `lsqb` and the run fails; the published counts or the `meta.json` extras (S4) changed.
Fails without: `a_mirror_serving_the_wrong_bytes_fails_on_the_digest`: `LsqbSource::for_scale`'s mirror base (S3) ignored, so the request never reaches the server and `requested()` is empty; the digest check (`download_verified`, S4) removed, so the run does not fail on the digest.
Fails without: `the_mirror_environment_variable_is_read`: `env = "KERMIT_LSQB_MIRROR"` on `LsqbTools::lsqb_mirror` (S6) removed, so the run reaches LDBC's host instead of the server; the trailing-`/` trim in `for_scale` (S3) removed, so the path is `//social-network-sf0.1-merged-fk.tar.zst`.
Fails without: `a_mirror_that_is_not_http_is_refused`: the scheme check in `Lsqb::preflight` (S6) removed, so the run tries `ftp://x/...` and fails with a download error, not exit 1 with the flag's message, or creates the directory first.

- [ ] **Step 2: Run it to see it fail**

The kind and the generator are S3's, S4's and S6's, already in the tree, so a first run is green. To see a test go red, ask the mirror test for the wrong path and run it:

```bash
sed -i 's#sf0.1-merged-fk.tar.zst";#sf0.1-merged-fk.tar.gz";#' kermit/tests/cli_lsqb_gen.rs
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_lsqb_gen a_mirror_serving_the_wrong_bytes_fails_on_the_digest
```

Expected: `test a_mirror_serving_the_wrong_bytes_fails_on_the_digest ... FAILED`, with `assertion `left == right` failed` showing `["/social-network-sf0.1-merged-fk.tar.zst"]` on the left and `["/social-network-sf0.1-merged-fk.tar.gz"]` on the right. Then undo the edit:

```bash
sed -i 's#sf0.1-merged-fk.tar.gz";#sf0.1-merged-fk.tar.zst";#' kermit/tests/cli_lsqb_gen.rs
```

- [ ] **Step 3: Implement**

Nothing to implement: the test file of Step 1 is the whole change.

- [ ] **Step 4: Run it to see it pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test lsqb_generate --test cli_lsqb_gen
```

Expected: `running 1 test` (`lsqb_generate`) and `running 4 tests` (`cli_lsqb_gen`), each `... ok`, with `test result: ok. 1 passed; 0 failed` and `test result: ok. 4 passed; 0 failed`. Then `direnv exec . cargo fmt --all`.

- [ ] **Step 5: Commit**

```bash
git add -N kermit/tests/cli_lsqb_gen.rs
git commit -m "test(kermit): bench gen lsqb, its mirror flag and its mirror variable, through the binary" -- kermit/tests/cli_lsqb_gen.rs
```

## Story 8: Documentation

- **Developer:** junior-dev
- **Files:** `docs/benchmarks/LSQB.md`, `docs/benchmarks/README.md`, `benchmarks/README.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `docs/specs/benchmarking-architecture.md`
- **Interfaces:** none; cites the names contract's flags, YAML keys and test names
- **Verify:** `bash -c 'grep -q "LSQB.md" docs/benchmarks/README.md && grep -q "kind: lsqb" benchmarks/README.md && grep -q "bench gen lsqb" CLAUDE.md && grep -q "lsqb" ARCHITECTURE.md && grep -q "lsqb" docs/specs/benchmarking-architecture.md && grep -q "Practical scale ceiling" docs/benchmarks/LSQB.md'`
- **Review:** light (prose only; no code)

This story documents `kind: lsqb`: it writes `docs/benchmarks/LSQB.md` in the layout `docs/benchmarks/README.md` defines, and adds the few lines each other site needs (the benchmark index and comparison matrix, the YAML field tables, `CLAUDE.md`, `ARCHITECTURE.md` and the benchmarking architecture spec). It is prose only: the flags, YAML keys, pins and test names it cites are the names contract's and spec § Pins, § Workload and § Testing's, copied as written. The generator's own columns of the scale-ceiling table (wall time, peak RSS, Parquet size) are measured after the plan, so the doc says they are not recorded yet. No code here holds a landmine marker. Each task's "test" is a `grep` that fails before its edit and passes after it; every pattern appears in the new text only. Run all commands from the repo root.

### Task 8.1: `docs/benchmarks/LSQB.md`

**Files:**
- Create: `docs/benchmarks/LSQB.md`
- Test: `docs/benchmarks/LSQB.md` (the checks below)

- [ ] **Step 1: Write the failing check** (nothing exists yet; three checks read the finished file against the spec, so a mistyped digest or count fails)

```bash
bash -c 'for h in "# LSQB (Large-Scale Subgraph Query Benchmark)" "## How to run" "### On-the-fly generation" "### Declarative YAML spec (commit-and-run)" "## Pipeline" "## Output layout" "## Inference / preprocessing" "## Workload reference" "## Determinism" "## Practical scale ceiling" "## Vendored generator" "## Tests" "## References" "## Future work"; do grep -qxF "$h" docs/benchmarks/LSQB.md 2>/dev/null || { echo "missing heading: $h"; exit 1; }; done; echo headings ok'
bash -c 'for d in $(grep -o "[0-9a-f]\{64\}" docs/specs/2026-11-11-lsqb-benchmark-design.md | sort -u); do grep -q "$d" docs/benchmarks/LSQB.md 2>/dev/null || echo "missing digest $d"; done; echo digests checked'
bash -c 'sed -n "/^### Published counts/,/^## Design/p" docs/specs/2026-11-11-lsqb-benchmark-design.md | grep "^|" | grep -oE "[0-9]{4,}" | sort -u | while read n; do grep -q "$n" docs/benchmarks/LSQB.md 2>/dev/null || echo "missing count $n"; done; echo counts checked'
```

Fails without: headings check: the file `docs/benchmarks/LSQB.md` (absent, so its first heading is missing).
Fails without: digests check: the nine digests of the pin table and the vendored example in the Vendored generator section (absent, every digest is reported).
Fails without: counts check: the published-counts table of the Workload reference section (absent, every count is reported).

- [ ] **Step 2: Run it to see it fail**

Run the three commands of Step 1. The first prints `missing heading: # LSQB (Large-Scale Subgraph Query Benchmark)` and exits 1. The second prints nine `missing digest <64 hex>` lines (eight archives and the vendored example) and then `digests checked`. The third prints one `missing count <n>` line per distinct count (32 of them) and then `counts checked`.

- [ ] **Step 3: Implement** (create the file with exactly this content)

````markdown
# LSQB (Large-Scale Subgraph Query Benchmark)

LSQB is a subgraph-query benchmark over the LDBC Social Network Benchmark's social
network, introduced by Mhedhbi, Lissandrini, Kuiper, Waudby and Szárnyas (GRADES-NDA
2021). It publishes nine queries at scale factors from 0.1 to 1000, with a reference
count for every query at every scale factor. Kermit runs its first four: `q1`, a 9-join
path from a country to a tag class through a forum, a post, a reply and its tag; `q2`,
a 4-cycle (a comment by one person replying to a post by a person they know); `q3`, a
triangle of `knows` edges between people in cities of one country; and `q4`, a star
around a message. Kermit had no cyclic workload at a large scale: SNAP is cyclic but
each graph has one fixed size, and the Oxford datasets are small enough to sit in
cache. LSQB gives a size ladder (2.35 million rows over its relations at SF 0.1, 259.6
million at SF 10) with the other shapes beside the cycles: long chains joined to small
dimension tables, and a star. Every query's `expected` is LSQB's published count, which
shares nothing with kermit's joins, so `--verify` checks real data.

The generator downloads LDBC's `social-network-sf{SF}-merged-fk.tar.zst`, checks it
against a pinned SHA-256 and makes one streaming pass over it that writes every
relation the selected queries read (`kermit-generate`, `kermit-generate/src/lsqb/`).
The smallest scale factor, `example`, is vendored, so CI generates and runs LSQB with no
download. For a side-by-side comparison with the other benchmarks in the suite, see
[`README.md`](README.md#cross-benchmark-comparison).

## How to run

### On-the-fly generation

```bash
kermit bench gen lsqb --scale <SF> --tag STR [--queries q1,q2,q3,q4] \
    [--lsqb-mirror URL] [--output-dir PATH]
```

Downloads the archive (checking its SHA-256 first), writes
`~/.cache/kermit/benchmarks/lsqb-sf<SF>-<tag>/`, and prints
`[gen lsqb] wrote <dir> (relations=…, queries=…)`. Run it with the unmodified
`kermit bench run`:

```bash
kermit bench gen lsqb --scale 0.1 --tag dev
kermit bench run lsqb-sf0.1-dev -i all -a all --verify
```

| Flag | Default | Notes |
|------|---------|-------|
| `--scale` | required | One of `example`, `0.1`, `0.3`, `1`, `3`, `10`, `30`, `100`, `300`; each remote scale factor has a pinned URL and digest. `example` is vendored and downloads nothing. SF 1000 is not offered (see [Future work](#future-work)) |
| `--queries` | all four | Comma-separated subset of `q1`, `q2`, `q3`, `q4`, in the order to emit them; only the relations they read are written |
| `--lsqb-mirror` | LDBC's host, `https://datasets.ldbcouncil.org/lsqb` | A base URL (`http://` or `https://`; trailing `/` ignored) to fetch `social-network-sf<SF>-merged-fk.tar.zst` from instead, for a node that cannot reach LDBC. The pinned digest is checked either way, so a mirror cannot change the data. Ignored for `example`. Falls back to the environment variable `KERMIT_LSQB_MIRROR` |
| `--tag` | required | Suffix on the bench name |
| `--output-dir` | `~/.cache/kermit/benchmarks` | Custom output dirs are NOT auto-discovered by `bench list/fetch/run` |

The bench name is `lsqb-sf<SF>-<tag>` (`lsqb-sf0.1-dev`, `lsqb-sfexample-dev`) and is
collision-checked against committed YAMLs at runtime. A digest mismatch fails before
anything is parsed (`BenchError::Integrity`) and leaves no cache: the directory stays,
but without `meta.json` it is not discovered, and `raw/` holds no archive or `.part`.
A mirror that is not `http://` or `https://` is refused by name (`--lsqb-mirror`)
before any file is touched.

### Declarative YAML spec (commit-and-run)

Four YAMLs are committed: `benchmarks/lsqb-sf0.1.yml`, `lsqb-sf1.yml`, `lsqb-sf10.yml`
and `lsqb-sf100.yml`. The first three have this shape, and `bench run lsqb-sf0.1`
downloads and generates on first invocation:

```yaml
# benchmarks/lsqb-sf0.1.yml
name: lsqb-sf0.1
description: LSQB q1 to q4 over the LDBC SNB social network at SF 0.1 (a 4.0 MB download)
generator:
  kind: lsqb
  scale: 0.1                  # a number or a string; `example` is a string
  # queries: [q2, q3, q4]     # optional; all four, in this order, by default
```

`lsqb-sf1.yml` and `lsqb-sf10.yml` say `scale: 1` and `scale: 10` (44 MB and 432 MB
downloads). `lsqb-sf100.yml` sets `scale: 100` and `queries: [q2, q3, q4]`: `q1` has
38.3 billion answers at SF 100 (two to four hours per run on one cell), so the YAML
leaves it out, and its description says so.

Required: `scale`. Optional: `queries`, which must be non-empty and free of duplicates.
`scale: 0.1` and `scale: "0.1"` are the same spec and hash alike, because the spec
serialises the canonical text. An unknown scale is a parse error that lists the
accepted values (`example, 0.1, 0.3, 1, 3, 10, 30, 100, 300`), and an unknown query
name is a parse error that lists `q1` to `q4`. Editing the YAML and re-running errors
with `SpecDrift`: pass `--force` to opt into regenerating. See `benchmarks/README.md`
for the full schema.

## Pipeline

```
social-network-sf<SF>-merged-fk.tar.zst      kermit-bench::cache::download_verified
(datasets.ldbcouncil.org/lsqb, pinned;               │  streamed into .part, SHA-256 checked,
 or the embedded example)                            │  renamed only on a match
                                                     ▼
                                    raw/social-network-sf<SF>-merged-fk.tar.zst
                                                     │
                                                     │ zstd::Decoder → tar::Archive::entries
                                                     │ one pass, pipe-delimited CSV, every
                                                     │ needed table checked and parsed
                                                     ▼
                         lsqb::csv + lsqb::schema (feeds) ──► row buffers, 65,536 rows each
                                                     │
                                                     │ RelationSink::open_many
                                                     │ → RelationWriters::write_batch
                                                     ▼
                              <relation>.parquet, every writer open at once
                                                     │
                                                     ▼
                  benchmark.yml (q1 to q4, `expected` = LSQB's published count) + meta.json
```

One pass feeds every relation at once, which needs `RelationSink::open_many`
(`kermit-generate/src/sink.rs`): one archive pass per relation would decompress the
archive about 17 times (minutes at SF 100), and extracting to disk would hold about 42
GB of CSV at SF 100. A downloaded archive is deleted once generation succeeds; a failed
generation leaves it in `raw/` for inspection, and `run` writes no `meta.json` then, so
the cache never counts as generated. The embedded example is never written or deleted.
Unlike SNAP, H2O and JOB, nothing here computes `expected`: the counts are LSQB's own,
copied into `kermit-generate/src/lsqb/pins.rs` from the upstream file named in
`COUNTS_SOURCE`.

## Output layout

```
~/.cache/kermit/benchmarks/lsqb-sf0.1-dev/
  meta.json                          kind = "lsqb"; written last, so its presence marks a finished cache
  benchmark.yml                      the relations read (file:// URL + SHA-256) and the selected queries, each with `expected`
  country.parquet                    country(id)
  city_ispartof_country.parquet      city_ispartof_country(city, country)
  …                                  one file per relation the selected queries read: 17 for all four queries
  raw/                               holds the archive only while generating, or after a failed generation
```

A declarative spec writes the same layout into a directory named after the YAML
(`lsqb-sf0.1`). `meta.json` has the fields every generated benchmark has (`kind`,
`tag`, `generated_at_utc`, `spec_hash` for a declarative run, and each relation's name,
columns, rows and SHA-256) plus LSQB's own:

| Field | Meaning |
|-------|---------|
| `scale` | The scale factor's canonical text (`example`, `0.1`, … `300`) |
| `source` | The URL fetched, or `vendored` |
| `archive_sha256` | SHA-256 of the archive (the pin that was checked) |
| `input_rows` | Data rows of each CSV file read, keyed by file name (`Comment.csv`) |
| `counts_source` | `ldbc/lsqb expected-output/expected-output.csv at 3e455f6255cbbf017f0bcb0144b50d3f1b582f58`, where `expected` comes from |

Queries that read fewer relations write fewer files: `q2` to `q4` (the SF 100 YAML)
write 10 of the 17, the 7 that only `q1` reads being left out (`country`, `forum`,
`tagclass`, `forum_hasmember_person`, `forum_containerof_post`, `comment_hastag_tag`,
`tag_hastype_tagclass`).

## Inference / preprocessing

LSQB's archives are LDBC's CSV tables in the merged-fk layout: foreign keys are columns
of the entity tables (`Comment.replyof_post`, `Post.forum_containerof`), which is 1.45
times smaller than the projected-fk layout and the one LSQB's own loaders read. Each
archive holds one top directory `social-network-sf<SF>-merged-fk/` with 21 CSV files and
a `.gitignore`; the generator reads 14 tables and reads past the rest. The paper (§2.3.4)
allows a system to preprocess the data into its own model, and kermit does: one binary
or unary relation per edge label, plus LSQB's message views as unions, with `knows`
symmetrised as LSQB's loaders do. Ids are LDBC's own, stored as `usize` and not
renumbered (renumbering would need an id map in memory, billions of entries at SF 300);
every id is at most `i64::MAX`, the Parquet column type.

| Rule kind | Examples | Required by |
|-----------|----------|-------------|
| A table's columns, as they are | `country(id)` from `Country[id]`; `person_islocatedin_city(person, city)` from `Person[id, islocatedin_city]` | `q1`, `q3` |
| A foreign-key column of an entity table, read as an edge | `forum_containerof_post(forum, post)` from `Post[forum_containerof, id]` (the columns swap); `comment_hascreator_person` from `Comment[id, hascreator_person]` | `q1`, `q2`, `q4` |
| A foreign key that may be NULL: only rows where it is set | `comment_replyof_post(comment, post)` from `Comment[id, replyof_post]` | `q1`, `q2` |
| Symmetrisation | `person_knows_person`: each input row `(a, b)` is followed by `(b, a)` | `q2`, `q3` |
| A union of a comment table and a post table | `message_hastag_tag`, `message_hascreator_person`, `person_likes_message`, and `comment_replyof_message` (`Comment[id, replyof_post]` ∪ `Comment[id, replyof_comment]`) | `q4` |

All 17 relations, in the order they are written (filtered to those the selected
queries read):

| Relation | Source | Read by |
|---|---|---|
| `country(id)` | `Country[id]` | `q1` |
| `forum(id)` | `Forum[id]` | `q1` |
| `tagclass(id)` | `TagClass[id]` | `q1` |
| `city_ispartof_country(city, country)` | `City[id, ispartof_country]` | `q1`, `q3` |
| `person_islocatedin_city(person, city)` | `Person[id, islocatedin_city]` | `q1`, `q3` |
| `forum_hasmember_person(forum, person)` | `Forum_hasMember_Person[id, hasmember_person]` | `q1` |
| `forum_containerof_post(forum, post)` | `Post[forum_containerof, id]` | `q1` |
| `comment_replyof_post(comment, post)` | `Comment[id, replyof_post]`, rows where it is set | `q1`, `q2` |
| `comment_hastag_tag(comment, tag)` | `Comment_hasTag_Tag[id, hastag_tag]` | `q1` |
| `tag_hastype_tagclass(tag, tagclass)` | `Tag[id, hastype_tagclass]` | `q1` |
| `person_knows_person(person1, person2)` | `Person_knows_Person`, each row then its reverse | `q2`, `q3` |
| `comment_hascreator_person(comment, person)` | `Comment[id, hascreator_person]` | `q2` |
| `post_hascreator_person(post, person)` | `Post[id, hascreator_person]` | `q2` |
| `message_hastag_tag(message, tag)` | `Comment_hasTag_Tag` ∪ `Post_hasTag_Tag` | `q4` |
| `message_hascreator_person(message, person)` | `Comment[id, hascreator_person]` ∪ `Post[id, hascreator_person]` | `q4` |
| `comment_replyof_message(comment, message)` | `Comment[id, replyof_post]` ∪ `Comment[id, replyof_comment]`, rows where set | `q4` |
| `person_likes_message(person, message)` | `Person_likes_Comment` ∪ `Person_likes_Post` | `q4` |

Within a relation, rows follow the archive; for a union, the rows of whichever source
file comes first in the archive come first. Columns no relation reads
(`Comment.islocatedin_country`, say) are counted but not parsed. Lines end with `\n`.

Every relation is duplicate-free, so kermit's bag count equals LSQB's `count(*)` on
every structure, `HashTrie` and `HashIndex` included: entity ids are unique, edge files
hold each pair once, `knows` stores each unordered pair once with `person1id <
person2id`, and comment ids and post ids are disjoint, so the unions add no duplicate.
The generator checks the `knows` order while streaming. The disjointness of comment and
post ids and the absence of exact duplicates in every file are checked once per
committed scale factor with DuckDB, since a check while streaming would need memory
proportional to the data (spec § Measurements owed).

A malformed input is an error naming the file and line, never skipped:

| Check | Error |
|-------|-------|
| A header that differs from the expected one | `<entry>: header is "…", expected "…"` |
| A row with a field count other than the header's | `<entry>:<line>: <n> fields, expected <w>` |
| A required id field that is empty, or is not a number (a `\r` included) or exceeds `u64::MAX` | `<entry>:<line>: column <c> is empty` / `is "…", not an id` |
| A `Person_knows_Person` row with `person1id >= person2id` | `<entry>:<line>: person1id <a> is not below person2id <b>` |
| A `Comment` row with both or neither of `replyof_post` and `replyof_comment` set | `<entry>:<line>: a comment replies to exactly one message, but replyof_post is … and replyof_comment is …` |
| A needed table that is missing, or appears twice | `the archive has no <top>/<file>` / `the archive holds <top>/<file> twice` |

Lines are numbered from 1, the header being line 1. The bound of `i64::MAX` per id and
of `RowId::MAX` rows per relation is `ParquetWriter`'s, whose error names the relation.

## Workload reference

### The four queries

Variables are named in the order the SQL (`sql/q{1..4}.sql` at upstream commit
`3e455f62`) first mentions them, and every variable is in the head, so a count is the
number of **homomorphisms**: no query forces its variables to be distinct, as LSQB's
own SQL does not. Nothing is projected away, so a duplicate-free input gives the same
count as LSQB's `count(*)`.

| # | Shape | Pre-materialisation needed | Reference cardinality |
|---|-------|----------------------------|-----------------------|
| `q1` | A 9-join path from a country to a tag class through a forum, a post, a reply and its tag | None | 8773828 at SF 0.1; 3113376721 at SF 10; 38292918372 at SF 100 |
| `q2` | A 4-cycle: a comment by one person replying to a post by a person they know | `comment_replyof_post` keeps only rows where the reply is to a post | 82990 at SF 0.1; 11407928 at SF 10 |
| `q3` | A triangle of `knows` edges between people in cities of one country | `knows` symmetrised | 30456 at SF 0.1; 15028644 at SF 10 |
| `q4` | A star around a message: its tag, its creator, a reply and a like | The four message views as unions | 784511 at SF 0.1; 191214151 at SF 10 |

The rules as the generator emits them:

```
q1: Q(Co, Ci, P, F, Po, Cm, T, Tc) :- country(Co), city_ispartof_country(Ci, Co), person_islocatedin_city(P, Ci), forum_hasmember_person(F, P), forum(F), forum_containerof_post(F, Po), comment_replyof_post(Cm, Po), comment_hastag_tag(Cm, T), tag_hastype_tagclass(T, Tc), tagclass(Tc).
q2: Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).
q3: Q(CiA, Co, CiB, CiC, PA, PB, PC) :- city_ispartof_country(CiA, Co), city_ispartof_country(CiB, Co), city_ispartof_country(CiC, Co), person_islocatedin_city(PA, CiA), person_islocatedin_city(PB, CiB), person_islocatedin_city(PC, CiC), person_knows_person(PA, PB), person_knows_person(PB, PC), person_knows_person(PC, PA).
q4: Q(M, T, P, Cm, L) :- message_hastag_tag(M, T), message_hascreator_person(M, P), comment_replyof_message(Cm, M), person_likes_message(L, M).
```

The unary atoms of `q1` (`country`, `forum`, `tagclass`) mirror the SQL's joins with
the entity tables, which LSQB keeps although every foreign key is valid. `q3` reads
`city_ispartof_country` and `person_islocatedin_city` three times each and
`person_knows_person` three times (self-joins through repeated relations, never a
repeated variable within an atom).

### Q5 to Q9 are left out

`q5` and `q6` need `!=`, which kermit's Datalog does not have; running them without it
would change what they count, so they are dropped rather than redefined. `q7` to `q9`
are out of scope for this change.

### Published counts

From `expected-output/expected-output.csv` at upstream commit
`3e455f6255cbbf017f0bcb0144b50d3f1b582f58`, written into each query's `expected`:

| SF | q1 | q2 | q3 | q4 |
|---|---|---|---|---|
| example | 8 | 3 | 6 | 8 |
| 0.1 | 8773828 | 82990 | 30456 | 784511 |
| 0.3 | 45515831 | 277454 | 140736 | 3461431 |
| 1 | 221636419 | 1085627 | 753570 | 14836038 |
| 3 | 817102702 | 3340333 | 3186204 | 50077955 |
| 10 | 3113376721 | 11407928 | 15028644 | 191214151 |
| 30 | 10492206756 | 34873120 | 60722082 | 654535635 |
| 100 | 38292918372 | 115430115 | 255675126 | 2428631485 |
| 300 | 125171172305 | 339888678 | 888232530 | 7977229449 |

A prototype (relations exported by DuckDB from the merged-fk CSVs, run by the kermit
binary at `d8e9d9d2`) reproduced the published counts at SF 0.1, 1 and 10 on every cell
it ran, and DuckDB's own `count(*)` over the same relations agreed. The same check on
the generator's output, with DuckDB over the Parquet files, is owed for each committed
scale factor (spec § Measurements owed).

## Determinism

The archive is pinned by its SHA-256 (the example by the committed bytes), and
generation is a pure function of it: one pass in archive order, no hash-map iteration
and no random numbers, so the same archive gives the same rows in the same order, and
the batching of `write_batch` calls does not change a file's bytes (`ParquetWriter`
re-chunks rows into fixed 2^16-row chunks). The Parquet bytes are identical when
regenerating with the same build; they can differ across builds, since the file's
footer records the Parquet writer's version. `meta.json` records the archive's SHA-256,
the data rows of each CSV file read, each relation's SHA-256 and the source of the
counts, so a cache can be identified after the fact. The golden digests of the
`example` relations pin the generator itself (see [Tests](#tests)). They come from an
independent model of the vendored CSVs that shares no code with the crate, never from
the generator's own output.

Input is read lossily as text: a non-UTF-8 byte in an id field fails as "not an id",
and one in a column that is counted but not parsed is accepted.

## Practical scale ceiling

The data is small beside its answers: the 17 relations hold 2.35 million rows at SF
0.1, 26.2 million at SF 1 and 259.6 million at SF 10, but `q1` lists 3.1 billion answers
at SF 10 and 38.3 billion at SF 100. The joins stream every answer to a counter and
never collect, but timing them still enumerates every row.

| Scale factor | Download | Rows over the 17 relations | `q1` answers | Peak memory of `bench probe` (prototype) |
|---|---|---|---|---|
| `example` | vendored, 879 bytes | — | 8 | — |
| 0.1 | 4.0 MB | 2.35 M | 8773828 | not measured |
| 0.3 | 12.3 MB | not measured | 45515831 | not measured |
| 1 | 43.9 MB | 26.2 M | 221636419 | 2.3 GB, all four cells in one process |
| 3 | 130.7 MB | not measured | 817102702 | not measured |
| 10 | 432 MB | 259.6 M | 3113376721 | `q2` to `q4`: ColumnTrie 5.3 GB, TreeTrie 13.5 GB; `q2`, `q3` on HashTrie 9.5 GB; `q1` alone on ColumnTrie 2.9 GB |
| 30 | 1.31 GB | not measured | 10492206756 | not measured |
| 100 | 4.25 GB | not measured | 38292918372 (left out of the committed YAML) | not measured |
| 300 | 13.13 GB | not measured | 125171172305 | TreeTrie and HashTrie `q4` near 400 to 500 GB (not committed) |

The extracted CSV is about ten times the archive (SF 1: 411 MB, SF 10: 4.1 GB). The
generator's own wall time, peak RSS and Parquet size per scale factor are not recorded
yet: they are measured once the generator exists (spec § Measurements owed) and join
this table then. Its memory is bounded by one row group per open writer
(`ROW_GROUP_ROWS` = 2^20 rows) plus a 65,536-row buffer per relation, expected near 0.3
to 0.6 GB at any scale factor.

Prototype timings of the ColumnTrie cell under `cost-based` (not the generator's
output; from the prototype run above): SF 1 `q1` 48.5 s (222 M answers), every other
query at SF 1 under 1 s; SF 10 `q1` 820.7 s (3.11 B answers, 3.8 M answers per second),
`q2` 5.7 s, `q3` 15.4 s, `q4` 2.6 s. HashTrie at SF 10: `q2` 5.6 s, `q3` 12.9 s.

- **SF 100 runs `q2` to `q4` only.** It fits in one 384 GB socket of the thesis node;
  SF 300 does not. `q1` there would take two to four hours per cell.
- **`bench run --all` includes `lsqb-sf100`**, as it does every workspace benchmark: it
  downloads a 4.25 GB archive and writes 20 to 40 GB of Parquet. Name the benchmarks
  you want when that is too much.
- **Never write a result to disk.** `kermit join` writes every row as CSV; `q1` at SF 10
  is 3.1 billion rows. `bench run` only counts.
- **Downloads** stream and fail only when they stall for 30 s; there is no total time
  limit.

## Vendored generator

Only the `example` archive is vendored; every other archive is downloaded and checked.

| Field | Value |
|---|---|
| Source | <https://github.com/ldbc/lsqb> (Apache-2.0); data hosted at `https://datasets.ldbcouncil.org/lsqb` |
| Version pin | upstream commit `3e455f6255cbbf017f0bcb0144b50d3f1b582f58` for the queries and counts; the archive SHA-256 per scale factor (below) |
| Build toolchain | none for the generator's input; the vendored archive was made with GNU tar 1.35 and zstd 1.5.7 |
| Vendor path | `kermit-generate/vendor/lsqb/`: `social-network-sfexample-merged-fk.tar.zst` (879 bytes), `LICENSE.txt`, `NOTICE.txt`, `README.md` |
| Committed vs fetched | the example is committed and embedded with `include_bytes!`, so `scale: example` reads no file at run time; the other eight archives are downloaded into `raw/` and deleted after generation |

LDBC does not host the `example` archive (its URL returns 404). The committed archive is
upstream's `data/social-network-sfexample-merged-fk/` at `3e455f62` under the top
directory `social-network-sfexample-merged-fk/`, in the layout of the hosted archives,
and goes through the same decompress, parse and write path. It was made with:

```bash
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime=@0 -cf - \
    social-network-sfexample-merged-fk | zstd -19 -o social-network-sfexample-merged-fk.tar.zst
```

The committed bytes are the pin, since another tar or zstd could produce different ones:
a unit test checks the embedded bytes against `VENDORED_SHA256`,
`33a580e99d74841f9d607f55668a743306daab66d6da8cfdb190f90c68dd90f9`. Apache-2.0 requires
the licence and NOTICE beside it.

The remote archives, measured by downloading each once (2026-11-11, from the LDBC host)
and pinned in `kermit-generate/src/lsqb/pins.rs` (`archive_sha256`):

| SF | Bytes | SHA-256 |
|---|---|---|
| 0.1 | 4025221 | `1b7a44c23b4adf7ddb0407cb194f33bf6f7c5ccc81b5e7fa1a67e88c1b2bcbd1` |
| 0.3 | 12261661 | `b5468702e77502ff4949b48b5786274053a4c70ff96e32e747841bfd6a406e5b` |
| 1 | 43893909 | `0d56264a388720addeb30cc6d5cd15f52c22505b87cc6cbff448ae4f30c2615d` |
| 3 | 130688937 | `8ec285f7c1228739edce1c2abd8c506a76db1ddaba5b506d73d6cd1879523d31` |
| 10 | 432215473 | `4f258746e0df49074edc6e79f41e6e2dbb3eef602714e2004c86b523553321bd` |
| 30 | 1307958261 | `25ed48bc0f6d99af8d277d23a29411d5ec1f8c142b409d7efff6c723793f89e1` |
| 100 | 4253351013 | `ecb5166b00de180d7697e083756c7053b7c02fbf7e8ae3a82b209a70d643b822` |
| 300 | 13132938060 | `5afded8874552162c88f1ffef01083be5901a2e01c5d80ee27671b619d674e8d` |

To regenerate, run `bench run --force <name>`, which re-downloads and re-parses the
archive, or delete the cache directory. A changed upstream file fails its pinned digest
instead of silently changing the data.

## Tests

Nothing here needs a tool or the network: CI downloads nothing, and every LSQB test runs
on the vendored example or on bytes a test serves itself on loopback.

| Test | What it validates | Gate |
|------|-------------------|------|
| `kermit-bench/src/definition.rs` (`lsqb_*` unit tests) | `scale` from a number and from a string, canonical serialisation, an unknown scale names the accepted values; `queries` empty or repeated is refused | always |
| `kermit-bench/tests/spec_hashes.rs` | The four committed YAMLs and the omitted-`queries` form keep their spec hashes | always |
| `kermit-generate/src/sink.rs` (`open_many` unit tests) | A bad name, a name already written and a name repeated within the headers are refused before any file is created; a writer dropped without `finish` leaves no file | always |
| `kermit-generate/src/lsqb/` unit tests (`csv.rs`, `pins.rs`, `schema.rs`, `mod.rs`) | Field splitting, NULL, field count, bad and oversized ids, header mismatch; the pins and the embedded archive's digest; the rules and the table-to-relation mapping; `LsqbSource::for_scale` with and without a mirror and a trailing `/` | always |
| `kermit-generate/tests/lsqb.rs` (`the_example_writes_every_relation_and_the_four_queries`) | `example`: the 17 relation files, `benchmark.yml` with `q1` to `q4` and `expected` 8, 3, 6, 8, and `meta.json`'s extras | always |
| `kermit-generate/tests/lsqb.rs` (`a_query_subset_writes_only_the_relations_it_reads`) | A `queries` subset writes only the relations those queries read | always |
| `kermit-generate/tests/lsqb.rs` (`knows_holds_each_pair_both_ways`) | `person_knows_person` holds each input pair and its reverse | always |
| `kermit-generate/tests/lsqb.rs` (`the_example_matches_its_golden_digests`) | SHA-256 digests of each relation's data, read back with `kermit_ds::read_parquet`, match the pinned ones | always |
| `kermit-generate/tests/lsqb.rs` (`print_example_digests`) | The `#[ignore]` printer that only refreshes the golden digests after a deliberate output change; the digests themselves come from an independent model of the vendored CSVs that shares no code with the crate, and a failing digest test stops for a report rather than a refresh | `--ignored`; prints, asserts nothing |
| `kermit-generate/tests/lsqb_errors.rs` (`the_baseline_archive_generates`) | The unmodified `q2` tables generate and write 4 relations, so each refusal test below fails for its own defect | always |
| `kermit-generate/tests/lsqb_errors.rs` (`a_wrong_header_is_refused`, `a_wrong_field_count_is_refused`) | A wrong header and a wrong field count each fail, naming the file and line, on a small malformed archive built in the test and served on loopback | always |
| `kermit-generate/tests/lsqb_errors.rs` (`an_id_that_is_not_a_number_is_refused`, `an_empty_required_field_is_refused`) | A non-numeric id and an empty required field each fail, naming the column | always |
| `kermit-generate/tests/lsqb_errors.rs` (`knows_out_of_order_is_refused`, `a_comment_with_two_parents_or_none_is_refused`) | `person1id >= person2id`, and a comment with both or neither of its two parents, each fail | always |
| `kermit-generate/tests/lsqb_errors.rs` (`a_missing_table_is_refused`, `a_table_twice_is_refused`) | A needed table that never appears, and one that appears twice, each fail | always |
| `kermit-generate/tests/lsqb_errors.rs` (`a_remote_archive_on_loopback_generates`) | A `Remote` source on a loopback server generates, and its downloaded archive is deleted afterwards | always; loopback only |
| `kermit-generate/tests/lsqb_errors.rs` (`a_wrong_digest_is_refused_and_leaves_no_meta`) | A wrong digest fails with `BenchError::Integrity` and leaves no `meta.json` | always; loopback only |
| `kermit/tests/lsqb_generate.rs` (`every_cell_answers_the_example_counts`) | `example`, generated into `bench_dir(…)`, then `assert_every_cell_answers_expected`: every query verified on every cell under every optimiser | always |
| `kermit/tests/cli_lsqb_gen.rs` (`bench_gen_lsqb_example_writes_a_cache`) | `bench gen lsqb --scale example` end to end (`XDG_CACHE_HOME`, `KERMIT_WORKSPACE`, `CRITERION_HOME`) | always |
| `kermit/tests/cli_lsqb_gen.rs` (`a_mirror_serving_the_wrong_bytes_fails_on_the_digest`) | `--scale 0.1 --lsqb-mirror http://127.0.0.1:…` serving wrong bytes requests `/social-network-sf0.1-merged-fk.tar.zst`, fails on the digest and leaves no cache | Linux; loopback only, no internet |
| `kermit/tests/cli_lsqb_gen.rs` (`the_mirror_environment_variable_is_read`) | `KERMIT_LSQB_MIRROR` does the same as `--lsqb-mirror` | Linux; loopback only, no internet |
| `kermit/tests/cli_lsqb_gen.rs` (`a_mirror_that_is_not_http_is_refused`) | A non-`http(s)` mirror is refused, naming `--lsqb-mirror` | always |
| `kermit/src/kinds/lsqb.rs` (`bench_name_follows_the_scale_and_the_tag`) | The bench name is `lsqb-sf<scale>-<tag>`, with the scale's canonical text (`lsqb-sf0.1-dev`, `lsqb-sfexample-dev`) | always |
| `kermit/src/kinds/lsqb.rs` (`preflight_resolves_the_example_to_the_vendored_archive`) | `example` resolves to the vendored archive, with or without a mirror | always |
| `kermit/src/kinds/lsqb.rs` (`preflight_resolves_a_scale_to_its_url_and_pinned_digest`) | A scale resolves to LDBC's URL and its pinned digest; a mirror replaces the host, a trailing `/` is trimmed and the digest is unchanged | always |
| `kermit/src/kinds/lsqb.rs` (`preflight_refuses_a_mirror_that_is_not_http`) | A mirror that is not `http://` or `https://` is refused, naming `--lsqb-mirror` and the value | always |
| `kermit/src/kinds/mod.rs` (`kinds_agree_across_yaml_cli_and_dispatch`, `tool_flags_name_their_environment_variables`) | The kind is listed beside the others, and `--lsqb-mirror` names `KERMIT_LSQB_MIRROR` | always |
| `kermit/src/bench/gen.rs` (`required_flags_parse_as_required_yaml_keys`) | `--scale` is required as the YAML key is | always |

## References

- A. Mhedhbi, M. Lissandrini, L. Kuiper, J. Waudby, G. Szárnyas. *LSQB: A Large-Scale
  Subgraph Query Benchmark.* GRADES-NDA 2021.
- O. Erling et al. *The LDBC Social Network Benchmark: Interactive Workload.* SIGMOD
  2015 (the social network the archives describe).
- LSQB: <https://github.com/ldbc/lsqb>
- Archives: <https://datasets.ldbcouncil.org/lsqb>
- Design: `docs/specs/2026-11-11-lsqb-benchmark-design.md`; the recipe it follows:
  `docs/specs/2026-11-10-generated-benchmark-recipe-design.md`
- The generator: `kermit-generate/src/lsqb/` (`mod.rs`, `pins.rs`, `schema.rs`,
  `csv.rs`), and `RelationSink::open_many` in `kermit-generate/src/sink.rs`
- The vendored example: `kermit-generate/vendor/lsqb/README.md`
- Sibling benchmark references: [`SNAP.md`](SNAP.md), [`H2O.md`](H2O.md),
  [`JOB.md`](JOB.md)

## Future work

- **`cardinality` on `q1`.** `order_by_rank` (`kermit-algos/src/optimiser/ordering.rs`)
  ranks a variable by the smallest relation that carries it and never asks whether it
  joins the variables already bound. On `q1` it binds `T` (16,080 tags) before the
  forum-post-comment path that links tags to people, so every person-forum-post path is
  enumerated once per tag. `q1` under `cardinality` did not finish at SF 1 in 30
  minutes; `lexicographic` takes about 45 s. A planner fix is a separate change.
- **The binary hash join on `q2` under `cost-based`.** `join_order`
  (`kermit-algos/src/join_order.rs`) breaks a tie between atoms that could bind the next
  variable by body position. With the plan P2, Po, Cm, P1 it binds `Cm` through
  `comment_hascreator_person` (by person) rather than `comment_replyof_post` (by post),
  forming posts times comments per `knows` edge before the reply filter. SF 1 took 68
  minutes, against 58 s under `lexicographic`.
- **Hypothesis H3 cannot rest on LSQB.** ColumnTrie's descent locality as tries deepen
  needs deep tries, and every relation here is binary, so every trie has two levels.
- **SF 1000.** Its largest relation (about 4 billion rows) is near kermit's
  `RowId::MAX` (4.29 billion rows per relation), so it is excluded.
- **Dense ids.** Ids are LDBC's own. Renumbering them densely would shrink the tries but
  needs an id map in memory, billions of entries at SF 300.
- **`q5` to `q9`, and the projected-fk layout.** `q5` and `q6` need `!=`; `q7` to `q9`
  are not implemented. The projected-fk layout is 1.45 times larger (18.9 GB against
  13.1 GB at SF 300) and is not used.
- **YAMLs for SF 0.3, 3, 30 and 300.** Each is pinned and generated on demand by
  `bench gen lsqb --scale <SF>`; none is committed.
````

Fails without: the three Step 1 checks: the created file (every heading, digest and count above comes from this content).

- [ ] **Step 4: Run it to see it pass**

Run the three commands of Step 1 again. Expected output: `headings ok`, then `digests checked` with no `missing digest` line, then `counts checked` with no `missing count` line.

Then run:

```bash
bash -c 'grep -c "Practical scale ceiling" docs/benchmarks/LSQB.md; grep -n "^## " docs/benchmarks/LSQB.md | cut -d: -f2'
```

Expected: `1` (the heading); the second command lists, in this order: `## How to run`, `## Pipeline`, `## Output layout`, `## Inference / preprocessing`, `## Workload reference`, `## Determinism`, `## Practical scale ceiling`, `## Vendored generator`, `## Tests`, `## References`, `## Future work`. 

- [ ] **Step 5: Commit**

```bash
git add -N docs/benchmarks/LSQB.md
git commit -m "docs(benchmarks): add the LSQB benchmark doc" -- docs/benchmarks/LSQB.md
```

### Task 8.2: `docs/benchmarks/README.md`, the index entry and the comparison column

**Files:**
- Modify: `docs/benchmarks/README.md:9-33` (the Index, after the JOB entry; the "How every benchmark is run" paragraph), `docs/benchmarks/README.md:41-53` (the comparison table)
- Test: `docs/benchmarks/README.md`

- [ ] **Step 1: Write the failing check** (the index links the doc, and every table row has a seventh cell)

```bash
bash -c 'grep -q "LSQB.md" docs/benchmarks/README.md || echo "no index entry"; sed -n "/^| Dimension/,/^| Pipeline command/p" docs/benchmarks/README.md | awk -F"|" "{ if (NF != 9) print \"row with \" NF-2 \" cells: \" substr(\$0,1,40) }"; grep -c "SNAP, H2O, JOB, LSQB" docs/benchmarks/README.md'
```

Fails without: index check: the `[LSQB](LSQB.md)` bullet in the Index.
Fails without: matrix check: the `LSQB` column on every row of the comparison table (a row without it has six cells, not seven).

- [ ] **Step 2: Run it to see it fail**

Run the command. It prints `no index entry`, then thirteen lines `row with 6 cells: …` (the header, the separator and the eleven body rows), then `0`.

- [ ] **Step 3: Implement** (seven edits to `docs/benchmarks/README.md`; each replaces the quoted text, which occurs once)

1. Index: add the LSQB entry after the JOB entry. Replace this text:

```text
  workload, and the natural evaluation of the cost-based optimiser and
  free per-query index orders.
```

with:

```text
  workload, and the natural evaluation of the cost-based optimiser and
  free per-query index orders.
- [LSQB](LSQB.md) — the Large-Scale Subgraph Query Benchmark over the LDBC
  social network: 17 binary and unary relations and four queries (`q1` to `q4`:
  a 9-join path, a 4-cycle, a triangle and a star) with LSQB's published counts
  as `expected`. The cyclic workload at a size ladder from 2 million to 260
  million rows (SF 0.1 to 10) and beyond.
```

2. The "How every benchmark is run" paragraph. Replace:

```text
one without them (SNAP, H2O, JOB) builds each relation whole, in plan order.
```

with:

```text
one without them (SNAP, H2O, JOB, LSQB) builds each relation whole, in plan order.
```

3. The comparison table's header and separator. Replace:

```text
| Dimension | LUBM | WatDiv | SNAP | H2O | JOB |
|---|---|---|---|---|---|
```

with:

```text
| Dimension | LUBM | WatDiv | SNAP | H2O | JOB | LSQB |
|---|---|---|---|---|---|---|
```

4. Rows 1 to 4 (query count, authoring, predicate arity, inference). Replace each of these four endings (each is the end of its row) with the same text plus the new cell:

```text
| 113 in 33 templates; one benchmark per template |
```

becomes

```text
| 113 in 33 templates; one benchmark per template | 4 per scale factor (`q1` to `q4`); one benchmark per scale factor |
```

```text
| Hand-written SQL (Leis et al. 2015), translated mechanically to Datalog |
```

becomes

```text
| Hand-written SQL (Leis et al. 2015), translated mechanically to Datalog | Four of LSQB's nine queries (Mhedhbi et al. 2021), written as rules over relations derived from an LDBC SNB export |
```

```text
| Mixed: an alias's join columns, plus a carried `id` unless `id` is itself a join column |
```

becomes

```text
| Mixed: an alias's join columns, plus a carried `id` unless `id` is itself a join column | Unary and binary: 17 relations, one per edge label or message view; only `country`, `forum` and `tagclass` are unary |
```

```text
| None — relational data; filters applied at generation |
```

becomes

```text
| None — relational data; filters applied at generation | None — a table-to-relation mapping: `knows` symmetrised, the message views as unions |
```

5. Rows 5 to 8 (triangles, self-joins, result oracle, reproducibility). Replace:

```text
| None designed — the workload targets join ordering over key/foreign-key joins |
```

with:

```text
| None designed — the workload targets join ordering over key/foreign-key joins | **`q3` explicit** (a triangle of `knows` edges inside one country); `q2` is a 4-cycle |
```

Replace:

```text
| Yes, through aliases (`info_type` under two aliases); no repeated variable within an atom |
```

with:

```text
| Yes, through aliases (`info_type` under two aliases); no repeated variable within an atom | Yes: `q3` reads `city_ispartof_country`, `person_islocatedin_city` and `person_knows_person` three times each; no repeated variable within an atom |
```

Replace:

```text
| **DuckDB `COUNT(*)` of each original query, independent of kermit** |
```

with:

```text
| **DuckDB `COUNT(*)` of each original query, independent of kermit** | **LSQB's published count for every query at every scale factor** (`expected-output.csv` at a pinned commit), independent of kermit |
```

Replace:

```text
byte-identical regeneration; Parquet bytes are stable per build |
```

with:

```text
byte-identical regeneration; Parquet bytes are stable per build | Deterministic: the archive is pinned by SHA-256 (the `example` by its committed bytes); Parquet bytes are stable per build |
```

6. Rows 9 to 11 (sandbox, vendored asset, pipeline command). Replace:

```text
| — (DuckDB runs unsandboxed, under a 4 GB memory limit) |
```

with:

```text
| — (DuckDB runs unsandboxed, under a 4 GB memory limit) | — |
```

Replace:

```text
| None — pinned by SHA-256, fetched on first use (1.26 GB dump) |
```

with:

```text
| None — pinned by SHA-256, fetched on first use (1.26 GB dump) | Only the 879-byte `example` archive (Apache-2.0); every other archive is downloaded (4 MB to 13 GB, SHA-256 checked) |
```

Replace:

```text
| `kermit bench gen job` |
```

with:

```text
| `kermit bench gen job` | `kermit bench gen lsqb` |
```

7. No other edit: the schema sections below the table stay as they are.

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 command again. Expected output: no `no index entry` line, no `row with` line, and `1` as the last line.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): add LSQB to the index and the comparison matrix" -- docs/benchmarks/README.md
```

### Task 8.3: `benchmarks/README.md`, the field table and the YAML bullet

**Files:**
- Modify: `benchmarks/README.md:9-15` (the file-layout bullets), `benchmarks/README.md:60-64` (the generator block's `kind` and `scale` rows), `benchmarks/README.md:111-120` (after the JOB fields)
- Test: `benchmarks/README.md`

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -c "kind: lsqb" benchmarks/README.md; grep -c "lsqb-sf0.1.yml" benchmarks/README.md; grep -c "| \`lsqb\` |" benchmarks/README.md; grep -c "h2o\` and \`lsqb\`" benchmarks/README.md'
```

Fails without: each count: the new text of its edit below (the four patterns occur nowhere today).

- [ ] **Step 2: Run it to see it fail**

Run the command. It prints `0`, `0`, `0`, `0`.

- [ ] **Step 3: Implement** (four edits to `benchmarks/README.md`)

1. The file-layout bullets: add the LSQB bullet after the JOB one. Replace:

```text
each with DuckDB's `COUNT(*)` as its `expected`); see [`docs/benchmarks/JOB.md`](../docs/benchmarks/JOB.md).
```

with:

```text
each with DuckDB's `COUNT(*)` as its `expected`); see [`docs/benchmarks/JOB.md`](../docs/benchmarks/JOB.md).
- `lsqb-sf0.1.yml`, `lsqb-sf1.yml`, `lsqb-sf10.yml` and `lsqb-sf100.yml` are generator-driven LSQB benchmarks over the LDBC social network (`kind: lsqb`: 17 relations, queries `q1` to `q4` with LSQB's published counts as `expected`; the SF 100 one runs `q2` to `q4` only, since `q1` has 38.3 billion answers there); see [`docs/benchmarks/LSQB.md`](../docs/benchmarks/LSQB.md).
```

2. The `generator.kind` row. Replace:

```text
`h2o` \| `job` | yes      | Selects the generator: a `kermit-rdf` pipeline, or for `snap`, `h2o` and `job` a `kermit-generate` module. |
```

with:

```text
`h2o` \| `job` \| `lsqb` | yes      | Selects the generator: a `kermit-rdf` pipeline, or for `snap`, `h2o`, `job` and `lsqb` a `kermit-generate` module. |
```

3. The `generator.scale` row. Replace:

```text
| for `watdiv`, `watdiv-basic`, `lubm` and `h2o` |
```

with:

```text
| for `watdiv`, `watdiv-basic`, `lubm`, `h2o` and `lsqb` |
```

and, in the same row, replace the end of its description:

```text
`snap` and `job` have no scale: `job`'s data is a fixed IMDb dump and `template` picks the queries. |
```

with:

```text
`snap` and `job` have no scale: `job`'s data is a fixed IMDb dump and `template` picks the queries. For `lsqb`, an LDBC scale factor, not a u32: a number or a string, one of `example`, `0.1`, `0.3`, `1`, `3`, `10`, `30`, `100`, `300`. |
```

4. The LSQB field table, before the line that closes the generator section. Replace:

```text
Structural invariants are checked at load time by `BenchmarkDefinition::validate`.
```

with:

````text
LSQB-specific fields (under `generator:` when `kind: lsqb`):

| Field                       | Type        | Default                                                     | Description |
|-----------------------------|-------------|-------------------------------------------------------------|-------------|
| `generator.scale`           | `example` \| `0.1` \| `0.3` \| `1` \| `3` \| `10` \| `30` \| `100` \| `300` | required      | The LDBC scale factor, written as a number or a string (`scale: 0.1` and `scale: "0.1"` hash alike). Each remote scale factor has a pinned archive URL and SHA-256; `example` is vendored. An unknown value is a parse error that lists the accepted ones. |
| `generator.queries`         | non-empty list of `q1`, `q2`, `q3`, `q4` | all four                                     | Subset of queries to emit, in that order; no duplicates. Only the relations they read are written. |

An `lsqb` benchmark downloads its archive on first use (4 MB at SF 0.1 to 13 GB at SF 300) and checks it against a pinned digest; the `--lsqb-mirror` flag of `bench gen lsqb` (or `KERMIT_LSQB_MIRROR`, which `bench run` reads too) fetches it from another base URL, with the digest still checked. See [`docs/benchmarks/LSQB.md`](../docs/benchmarks/LSQB.md) for the relations, the queries and the pins.

Structural invariants are checked at load time by `BenchmarkDefinition::validate`.
````

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 command again. Expected: `2`, `1`, `1`, `1` (`kind: lsqb` is on the field-table heading line and in the file-layout bullet).

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(benchmarks): add the lsqb field table and YAMLs to benchmarks/README.md" -- benchmarks/README.md
```

### Task 8.4: `CLAUDE.md`

**Files:**
- Modify: `CLAUDE.md:63` (Build Commands), `CLAUDE.md:140-157` (the `kermit-generate` and `kermit` architecture entries), `CLAUDE.md:181-188` (the kind-layer entry), `CLAUDE.md:352` and `CLAUDE.md:357` (the recipe), `CLAUDE.md:373` (Benchmark Reference Docs), `CLAUDE.md:439`, `CLAUDE.md:442` and `CLAUDE.md:452` (the gotchas)
- Test: `CLAUDE.md`

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -c "bench gen lsqb" CLAUDE.md; grep -c "docs/benchmarks/LSQB.md" CLAUDE.md; grep -c "Each of the seven kinds" CLAUDE.md; grep -c "LsqbTools" CLAUDE.md; grep -c "open_many" CLAUDE.md; grep -c "JOB, LSQB" CLAUDE.md'
```

Fails without: each count: the new text of its edit below.

- [ ] **Step 2: Run it to see it fail**

Run the command. It prints six lines, each `0`.

- [ ] **Step 3: Implement** (twelve edits to `CLAUDE.md`; each replaces text that occurs once)

1. Build Commands: add the `bench gen lsqb` line after the JOB one. Replace:

```text
downloads the 1.26 GB IMDb dump on first use)
```

with (the new line's comment starts in the same column as the other `bench gen` lines):

```text
downloads the 1.26 GB IMDb dump on first use)
cargo run -- bench gen lsqb --scale 0.1 --tag dev                  # Generate an LSQB benchmark on the fly (imperative; downloads and checks a 4.0 MB .tar.zst; `--scale example` is vendored and downloads nothing)
```

2. The `kermit-generate` entry: the sink's many-writer path. Replace:

```text
`RelationWriter::write_batch` → `finish`, over kermit-ds's
```

with:

```text
`RelationWriter::write_batch` → `finish`, or `open_many` →
                  `RelationWriters::write_batch` → `finish` (every relation open at
                  once, for one streaming pass over an archive), over kermit-ds's
```

3. The `kermit-generate` entry: the module list. Replace:

```text
the shared raw IMDb cache; `job/pins.rs`, its pinned digests).
```

with:

```text
the shared raw IMDb cache; `job/pins.rs`, its pinned digests), `lsqb`
                  (`lsqb/mod.rs`, the generator and its one streaming pass over a pinned
                  LDBC archive; `lsqb/pins.rs`, the archive digests, the embedded example
                  and LSQB's published counts; `lsqb/schema.rs`, the table-to-relation
                  mapping and the four rules; `lsqb/csv.rs`, the row parser).
```

4. The `kermit` entry's subcommand list. Replace:

```text
gen [watdiv|watdiv-basic|lubm|snap|h2o|job]).
```

with:

```text
gen [watdiv|watdiv-basic|lubm|snap|h2o|job|lsqb]).
```

5. The kind layer. Replace:

```text
has one impl per kind (`H2o`, `Snap`, `Job`,
```

with:

```text
has one impl per kind (`H2o`, `Snap`, `Job`, `Lsqb`,
```

Replace:

```text
`LubmTools`: a flag with an environment fallback)
```

with:

```text
`LubmTools`, `LsqbTools`: a flag with an environment fallback)
```

Replace:

```text
`LubmSpec`, `SnapSpec`, `H2oSpec`, `JobSpec`, wrapped by `GeneratorSpec`
```

with:

```text
`LubmSpec`, `SnapSpec`, `H2oSpec`, `JobSpec`, `LsqbSpec`, wrapped by `GeneratorSpec`
```

6. Adding a generated benchmark. Replace:

```text
Each of the six kinds (`watdiv`, `watdiv-basic`, `lubm`, `snap`, `h2o`, `job`)
```

with:

```text
Each of the seven kinds (`watdiv`, `watdiv-basic`, `lubm`, `snap`, `h2o`, `job`, `lsqb`)
```

Replace:

```text
or a published reference (LUBM(1, 0)).
```

with:

```text
or a published reference (LUBM(1, 0); LSQB's `expected-output.csv`).
```

7. Benchmark Reference Docs: add the LSQB entry after JOB's. Replace:

```text
disk and time, the per-template memory table.
```

with:

```text
disk and time, the per-template memory table.
- `docs/benchmarks/LSQB.md` — the Large-Scale Subgraph Query Benchmark (`kind: lsqb`): the 17 relations and their mapping from LDBC's merged-fk tables, queries q1–q4 with LSQB's published counts as `expected`, the pinned archives and the vendored `example`, the scale ladder and its memory, the two planner findings and what is left out (Q5–Q9, SF 1000).
```

8. Gotcha, declarative generator YAMLs. Replace:

```text
(`scale` is per-kind: `watdiv`, `watdiv-basic`, `lubm` and `h2o` require it, `snap` and `job` have none, and `job` takes `template: N`)
```

with:

```text
(`scale` is per-kind: `watdiv`, `watdiv-basic`, `lubm`, `h2o` and `lsqb` require it (`lsqb`'s is a number or a string, one of `example`, `0.1` … `300`), `snap` and `job` have none, and `job` takes `template: N`)
```

Replace (in the same gotcha):

```text
`kind: watdiv|watdiv-basic|lubm|snap|h2o|job, ... }` instead of `relations`/`queries`
```

with:

```text
`kind: watdiv|watdiv-basic|lubm|snap|h2o|job|lsqb, ... }` instead of `relations`/`queries`
```

Replace (in the same gotcha):

```text
or `kermit-generate` for `snap`, `h2o` and `job`).
```

with:

```text
or `kermit-generate` for `snap`, `h2o`, `job` and `lsqb`).
```

9. Gotcha, non-RDF generators. Replace:

```text
(H2O, SNAP, JOB) implements
```

with:

```text
(H2O, SNAP, JOB, LSQB) implements
```

10. Gotcha, downloads. Replace:

```text
SNAP's `.gz`, #96; JOB's IMDb dump, #97).
```

with:

```text
SNAP's `.gz`, #96; JOB's IMDb dump, #97; LSQB's `.tar.zst` archives).
```

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 command again. Expected: six lines, each `1`. Then check the replaced text no longer states the old counts:

```bash
bash -c 'grep -c "Each of the six kinds" CLAUDE.md'
```

Expected: `0`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs: add lsqb to CLAUDE.md's kind lists, build commands and reference docs" -- CLAUDE.md
```

### Task 8.5: `ARCHITECTURE.md`

**Files:**
- Modify: `ARCHITECTURE.md:25` (the crate tree), `ARCHITECTURE.md:57`, `ARCHITECTURE.md:426`, `ARCHITECTURE.md:470`, `ARCHITECTURE.md:492`, `ARCHITECTURE.md:604`
- Test: `ARCHITECTURE.md`

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -c "lsqb" ARCHITECTURE.md; grep -c "LSQB" ARCHITECTURE.md; grep -c "open_many" ARCHITECTURE.md'
```

Fails without: each count: the new text of its edit below (today `lsqb` occurs nowhere in the file).

- [ ] **Step 2: Run it to see it fail**

Run the command. It prints `0`, `0`, `0`.

- [ ] **Step 3: Implement** (seven edits to `ARCHITECTURE.md`; each replaces text that occurs once)

1. The crate tree. Replace:

```text
# Layer shared by the non-RDF generators (H2O #95, SNAP #96, JOB #97)
```

with:

```text
# Layer shared by the non-RDF generators (H2O #95, SNAP #96, JOB #97, LSQB)
```

2. The first `kermit-generate` paragraph. Replace:

```text
join: H2O (#95), SNAP (#96) and JOB (#97).
```

with:

```text
join: H2O (#95), SNAP (#96), JOB (#97) and LSQB.
```

3. The generator-driven YAML bullet. Replace:

```text
`generator: { kind: watdiv|watdiv-basic|lubm|snap|h2o|job, ... }` block instead (`scale: N` is required by `watdiv`, `watdiv-basic`, `lubm` and `h2o`; `snap` has none, and `job` takes `template: N` instead)
```

with:

```text
`generator: { kind: watdiv|watdiv-basic|lubm|snap|h2o|job|lsqb, ... }` block instead (`scale: N` is required by `watdiv`, `watdiv-basic`, `lubm` and `h2o`, and `lsqb` requires a scale factor (`example`, `0.1` … `300`); `snap` has none, and `job` takes `template: N` instead)
```

and, in the same bullet, replace:

```text
or a `kermit-generate` generator (`snap`, `h2o`, `job`).
```

with:

```text
or a `kermit-generate` generator (`snap`, `h2o`, `job`, `lsqb`).
```

4. The second `kermit-generate` paragraph. Replace:

```text
`h2o` (#95), `snap` (#96) and `job` (#97).
```

with:

```text
`h2o` (#95), `snap` (#96), `job` (#97) and `lsqb`.
```

and replace the end of the same paragraph:

```text
and `generate(&mut RelationSink)`, which writes every relation and returns the queries with their `expected` counts.
```

with:

```text
and `generate(&mut RelationSink)`, which writes every relation and returns the queries with their `expected` counts. `RelationSink::open_many` opens several relations at once, for a generator (`lsqb`) that feeds all of them from one streaming pass over a downloaded archive instead of one pass per relation.
```

5. The `bench gen` list. Replace:

```text
`bench gen { watdiv | watdiv-basic | lubm | snap | h2o | job }`
```

with:

```text
`bench gen { watdiv | watdiv-basic | lubm | snap | h2o | job | lsqb }`
```

6. The "New Benchmark" step. Replace:

```text
`generator: { kind: watdiv | watdiv-basic | lubm | snap | h2o | job, ... }` instead.
```

with:

```text
`generator: { kind: watdiv | watdiv-basic | lubm | snap | h2o | job | lsqb, ... }` instead.
```

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 command again. Expected: `4`, `2`, `1` (`lsqb` on the generator-driven bullet, the generator paragraph, the `bench gen` list and the New Benchmark step; `LSQB` on the crate tree and the first paragraph; `open_many` once).

- [ ] **Step 5: Commit**

```bash
git commit -m "docs: add lsqb to ARCHITECTURE.md's kind lists" -- ARCHITECTURE.md
```

### Task 8.6: `docs/specs/benchmarking-architecture.md`

**Files:**
- Modify: `docs/specs/benchmarking-architecture.md:24-27`, `docs/specs/benchmarking-architecture.md:37`, `docs/specs/benchmarking-architecture.md:179-180`
- Test: `docs/specs/benchmarking-architecture.md`

- [ ] **Step 1: Write the failing check**

```bash
bash -c 'grep -c "lsqb" docs/specs/benchmarking-architecture.md'
```

Fails without: the count: the three edits below (today `lsqb` occurs nowhere in the file).

- [ ] **Step 2: Run it to see it fail**

Run the command. It prints `0`.

- [ ] **Step 3: Implement** (three edits to `docs/specs/benchmarking-architecture.md`)

1. The subcommand list. Replace:

```text
- **`bench gen [watdiv|watdiv-basic|lubm|snap|h2o|job]`**
```

with:

```text
- **`bench gen [watdiv|watdiv-basic|lubm|snap|h2o|job|lsqb]`**
```

and replace:

```text
for `snap`, `h2o` and `job`).
```

with:

```text
for `snap`, `h2o`, `job` and `lsqb`).
```

2. The command diagram. Replace:

```text
Materialise a generator benchmark (CLI): watdiv, watdiv-basic, lubm, snap, h2o, job
```

with:

```text
Materialise a generator benchmark (CLI): watdiv, watdiv-basic, lubm, snap, h2o, job, lsqb
```

3. The materialise step. Replace:

```text
lubm, snap, h2o, job) this generates the data on demand
```

with:

```text
lubm, snap, h2o, job, lsqb) this generates the data on demand
```

- [ ] **Step 4: Run it to see it pass**

Run the Step 1 command again. Expected: `4` (the subcommand heading, its continuation line, the diagram and the materialise step).

Then run the story's own check, which reads every file of this story:

```bash
bash -c 'grep -q "LSQB.md" docs/benchmarks/README.md && grep -q "kind: lsqb" benchmarks/README.md && grep -q "bench gen lsqb" CLAUDE.md && grep -q "lsqb" ARCHITECTURE.md && grep -q "lsqb" docs/specs/benchmarking-architecture.md && grep -q "Practical scale ceiling" docs/benchmarks/LSQB.md && echo story ok'
```

Expected: `story ok`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(specs): add lsqb to the benchmarking architecture's bench gen lists" -- docs/specs/benchmarking-architecture.md
```
