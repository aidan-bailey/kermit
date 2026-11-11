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
| `kermit-generate/src/lsqb/pins.rs` | Digests, published counts, `COUNTS_SOURCE`, the embedded example; unit tests | S3 |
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
  - `pub(crate) enum Table { Comment, Post, Person, City, Country, Forum, Tag, TagClass, ForumHasMemberPerson, CommentHasTagTag, PostHasTagTag, PersonLikesComment, PersonLikesPost, PersonKnowsPerson }` (`Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord`); `pub(crate) const ALL: [Table; 14]`; `pub(crate) fn file_name(self) -> &'static str` (`Comment.csv`, …, `Person_knows_Person.csv`); `pub(crate) fn header(self) -> &'static str` (the exact header line of spec § Measured facts, without the newline); `pub(crate) fn width(self) -> usize` (its field count).
  - `pub(crate) struct RelationDef { pub(crate) name: &'static str, pub(crate) columns: &'static [&'static str], pub(crate) read_by: &'static [LsqbQuery] }` with `pub(crate) fn header(&self) -> RelationHeader`; `pub(crate) const RELATIONS: [RelationDef; 17]` in spec § Relations order, names and columns as that table gives them.
  - `pub(crate) enum Emit { Unary { column: usize }, Pair { from: usize, to: usize }, PairBothWays { from: usize, to: usize }, PairIfSet { from: usize, to: usize } }`, column indices into the table's header; `PairBothWays` emits `(from, to)` then `(to, from)`; `PairIfSet` emits only when the `to` field is non-empty.
  - `pub(crate) struct Feed { pub(crate) table: Table, pub(crate) relation: &'static str, pub(crate) emit: Emit }`; `pub(crate) const FEEDS: &[Feed]`, one entry per (source, relation) pair of spec § Relations (`comment_replyof_message` has two, `PairIfSet { from: 0, to: 3 }` and `PairIfSet { from: 0, to: 4 }`; `forum_containerof_post` is `Pair { from: 2, to: 0 }` over `Post`).
  - `pub(crate) fn rule(query: LsqbQuery) -> &'static str`: the rule of spec § Queries without its `qN: ` label, byte for byte.
  - `pub(crate) fn query_description(query: LsqbQuery) -> &'static str`: q1 `a 9-join path from a country to a tag class through a forum, a post, a reply and its tag`; q2 `a 4-cycle: a comment by one person replying to a post by a person they know`; q3 `a triangle of knows edges between people in cities of one country`; q4 `a star around a message: its tag, its creator, a reply and a like`.
  - `pub(crate) fn relations_read_by(queries: &[LsqbQuery]) -> Vec<&'static RelationDef>`: the relations any of `queries` reads, in `RELATIONS` order.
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

- `kermit-generate/tests/lsqb.rs` (S4): `the_example_writes_every_relation_and_the_four_queries`, `a_query_subset_writes_only_the_relations_it_reads`, `knows_holds_each_pair_both_ways`, `the_example_matches_its_golden_digests`, and the `#[ignore]` printer `print_example_digests`. Digests are SHA-256 of each relation's data read back with `kermit_ds::read_parquet`, as `kermit-generate/tests/h2o.rs`'s `digest` computes them, taken from the printer, never invented.
- `kermit-generate/tests/lsqb_errors.rs` (S5): `a_wrong_header_is_refused`, `a_wrong_field_count_is_refused`, `an_id_that_is_not_a_number_is_refused`, `an_empty_required_field_is_refused`, `knows_out_of_order_is_refused`, `a_comment_with_two_parents_or_none_is_refused`, `a_missing_table_is_refused`, `a_table_twice_is_refused`, `a_remote_archive_on_loopback_generates`, `a_wrong_digest_is_refused_and_leaves_no_meta`.
- `kermit/tests/lsqb_generate.rs` (S7): `every_cell_answers_the_example_counts`.
- `kermit/tests/cli_lsqb_gen.rs` (S7): `bench_gen_lsqb_example_writes_a_cache`, `a_mirror_serving_the_wrong_bytes_fails_on_the_digest`, `the_mirror_environment_variable_is_read`, `a_mirror_that_is_not_http_is_refused`.

## Stories

- **Story 1** — The lsqb spec.

  Adds `LsqbScale`, `LsqbQuery` and `LsqbSpec` to `kermit-bench/src/definition.rs`, with `GeneratorSpec::Lsqb`, `From`, `validate` and `validate_generator`'s arm, exactly as the names contract gives them, and re-exports them from `kermit-bench/src/lib.rs`. Unit tests beside SNAP's: `scale: 0.1`, `scale: "0.1"`, `scale: 1`, `scale: 1.0`, `scale: example` and `scale: 300` deserialise to their variants; `scale: 0.2` and `scale: 1000` fail with the message naming the accepted values; every variant serialises to its `as_str` text and round-trips; `scale: 0.1` and `scale: "0.1"` give the same `spec_hash`, and changing `scale` or `queries` changes it; `validate`'s two messages fire on their cases. A clap-gated test (beside `h2o_flags_default_to_the_serde_defaults`) checks `--scale 0.1 --queries q2,q3` parses to the spec its YAML gives. Adds the placeholder arms to `materialize.rs` so the binary compiles. `kermit-bench` must still build without the `clap` feature.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-bench/src/definition.rs`, `kermit-bench/src/lib.rs`, `kermit/src/materialize.rs`
  - **Interfaces:** exposes `LsqbScale`, `LsqbQuery`, `LsqbSpec`, `GeneratorSpec::Lsqb`; uses nothing from other stories
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-bench --features clap && cargo build -p kermit-bench && cargo clippy -p kermit-bench --all-targets --features clap -- -D warnings && RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-bench && cargo build -p kermit'`
  - **Review:** deep (the scale's serialised form feeds `spec_hash`, which every cache records)
  - **Reading:** spec § Decisions 1, 2, 10, § The spec (kermit-bench), § Committed YAMLs; `kermit-bench/src/definition.rs:55-80,205-266,400-468,505-640,1045-1060,1870-2060,2540-2660`; `kermit-bench/src/lib.rs:25-40`; `kermit/src/materialize.rs:285-345`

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
  - **Files:** `kermit-generate/src/lsqb/mod.rs`, `kermit-generate/tests/lsqb.rs`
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
