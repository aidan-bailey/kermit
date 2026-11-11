# LSQB as a Generator Benchmark (`kind: lsqb`)

**Date:** 2026-11-11
**Status:** Design approved in conversation (2026-11-11). The user decided Q5/Q6 (drop
them, decision 1) and the committed scale factors (0.1, 1, 10 and 100, decision 2), then
approved the whole design. The written spec was approved by the user on 2026-11-11
(at 452fa4be); the archive pins, the vendored example's digest and the documentation
sites were added after. Execution is supervised: the plan skeleton is
`docs/superpowers/plans/2026-11-11-lsqb-benchmark.md`, for `/flow:draft`.
**Scope:** A `kind: lsqb` generator that downloads an LDBC LSQB social-network archive,
streams its CSV tables into binary relations through `kermit-generate`, and emits LSQB's
Q1–Q4 with LSQB's published counts as `expected`. Committed YAMLs for SF 0.1, 1, 10 and
100. Follows "Adding a generated benchmark" in `CLAUDE.md` and
`docs/specs/2026-11-10-generated-benchmark-recipe-design.md`.
**Related:**
- `docs/specs/2026-10-15-snap-benchmark-design.md`: the download precedent
  (`download_verified`, a pinned digest per named source).
- `docs/specs/2026-10-15-job-benchmark-design.md`: the other workload whose counts come
  from outside kermit.
- Paper: Mhedhbi, Lissandrini, Kuiper, Waudby, Szárnyas, "LSQB: A Large-Scale Subgraph
  Query Benchmark", GRADES-NDA 2021 (`kermit-msc-thesis/background/markdown/`).
- Upstream: <https://github.com/ldbc/lsqb> (Apache-2.0), queries and counts at commit
  `3e455f6255cbbf017f0bcb0144b50d3f1b582f58`.

## Summary

kermit has no cyclic workload at a large scale. SNAP is cyclic but each graph has one
fixed size; the Oxford datasets are small enough to sit in cache. LSQB is a subgraph
query benchmark over the LDBC SNB social network, published at scale factors from 0.1 to
1000, with reference counts for every query at every scale factor. Its Q2 is a 4-cycle,
Q3 a triangle of `knows` edges inside one country, Q1 a 9-join path and Q4 a star.

The generator downloads `social-network-sf{SF}-merged-fk.tar.zst`, checks it against a
pinned SHA-256, and makes one streaming pass over it (zstd, then tar, then pipe-delimited
CSV) that writes every relation the selected queries read. Ids are LDBC's own, stored as
`usize`. Each query's `expected` is LSQB's published count. The `example` scale factor
is vendored (under 1 KB), so CI generates and runs LSQB without a download.

## Decisions

1. **Q1–Q4 only** (user, decision 1, option A). Q5 and Q6 need `!=`, which kermit's
   Datalog does not have; running them without it would change what they count, so they
   are dropped rather than redefined. Q7–Q9 are out of scope.
2. **Committed YAMLs for SF 0.1, 1, 10 and 100; SF 100 runs Q2–Q4 only** (user,
   decision 2, option B). Q1 at SF 100 lists 38.3 billion answers (2–4 h per run on one
   cell), so its YAML sets `queries: [q2, q3, q4]`. SF 100 fits in one 384 GB socket of
   the thesis node; SF 300 (TreeTrie and HashTrie Q4 near 400–500 GB) does not.
3. **The merged-fk layout.** It is 1.45× smaller than projected-fk (13.1 GB against
   18.9 GB at SF 300) and is the layout LSQB's own loaders read. Foreign keys are
   columns of the entity tables (`Comment.replyof_post`, `Post.forum_containerof`).
4. **Binary relations, one per edge label, plus LSQB's message views as unions.** The
   paper (§2.3.4) allows a system to preprocess the data into its own model, including
   new ids and unique edge labels. `knows` is symmetrised, as LSQB's loaders do.
5. **LDBC ids, not renumbered.** Renumbering needs an id map in memory (billions of
   entries at SF 300). Every id is at most `i64::MAX`, the Parquet column type, which
   `ParquetWriter` already enforces.
6. **One streaming pass, every writer open at once** (approach S4). Needs one additive
   method on the shared sink, `RelationSink::open_many`. Rejected: one archive pass per
   relation (no sink change, but about 17 decompressions of the archive, minutes at
   SF 100) and extracting to disk (about 42 GB of CSV at SF 100).
7. **Only the relations the selected queries read are written.** SF 100 without Q1
   writes about a third fewer rows.
8. **`example` is vendored.** LDBC does not host it (the URL returns 404). The committed
   archive is built from upstream's `data/social-network-sfexample-merged-fk/` in the
   layout of the hosted archives, and goes through the same decompress, parse and write
   path. Apache-2.0 requires the licence and NOTICE beside it.
9. **A mirror setting.** `--lsqb-mirror <base-url>` (fallback `KERMIT_LSQB_MIRROR`)
   replaces the LDBC host for the loopback CLI test and for a node that cannot reach
   LDBC. The pinned digest is checked either way, so a mirror cannot change the data.
10. **Every scale factor from 0.1 to 300 is pinned**, so `bench gen lsqb --scale 30` works
    without a YAML. SF 1000 is excluded: its largest relation (about 4 billion rows) is
    near kermit's `RowId::MAX` (4.29 billion rows per relation).

## Measured facts (2026-11-11)

Archive sizes (merged-fk): SF 0.1 4.0 MB, 0.3 12.3 MB, 1 43.9 MB, 3 130.7 MB, 10 432 MB,
30 1.31 GB, 100 4.25 GB, 300 13.13 GB. Extracted CSV is about 10× the archive (SF 1:
411 MB, SF 10: 4.1 GB). Each archive holds one top directory
`social-network-sf{SF}-merged-fk/` with 21 CSV files, plus a `.gitignore`. Files are in
Datagen order (not sorted), so a duplicate cannot be detected row by row.

Headers, identical at SF 0.1, 1 and 10 (pipe-delimited, one header line, an empty field
is NULL):

| File | Header |
|---|---|
| `Comment.csv` | `id\|hascreator_person\|islocatedin_country\|replyof_post\|replyof_comment` |
| `Post.csv` | `id\|hascreator_person\|forum_containerof\|islocatedin_country` |
| `Person.csv` | `id\|islocatedin_city` |
| `City.csv` | `id\|ispartof_country` |
| `Country.csv` | `id\|ispartof_continent` |
| `Forum.csv` | `id\|hasmoderator_person` |
| `Tag.csv` | `id\|hastype_tagclass` |
| `TagClass.csv` | `id\|issubclassof_tagclass` |
| `Forum_hasMember_Person.csv` | `id\|hasmember_person` |
| `Comment_hasTag_Tag.csv` | `id\|hastag_tag` |
| `Post_hasTag_Tag.csv` | `id\|hastag_tag` |
| `Person_likes_Comment.csv` | `id\|likes_comment` |
| `Person_likes_Post.csv` | `id\|likes_post` |
| `Person_knows_Person.csv` | `person1id\|person2id` |

A prototype (relations exported by DuckDB from the merged-fk CSVs, run by the kermit
binary at `d8e9d9d2`) reproduced the published Q1–Q4 counts at SF 0.1, 1 and 10 on every
cell it ran, and DuckDB's own `count(*)` over the same relations agreed. Rows over the 17
relations: SF 0.1 2.35 M, SF 1 26.2 M, SF 10 259.6 M. Peak memory of `bench probe`: SF 1,
all four cells in one process, 2.3 GB; SF 10, Q2–Q4, ColumnTrie 5.3 GB and TreeTrie
13.5 GB; SF 10, HashTrie Q2–Q3, 9.5 GB; SF 10, ColumnTrie Q1 alone, 2.9 GB. ColumnTrie
under `cost-based`: SF 1 Q1 48.5 s (222 M answers), every other query under 1 s; SF 10 Q1
820.7 s (3.11 B answers, 3.8 M answers/s), Q2 5.7 s, Q3 15.4 s, Q4 2.6 s. HashTrie at
SF 10: Q2 5.6 s, Q3 12.9 s.

## Workload

### Relations

| Relation | Source | Read by |
|---|---|---|
| `country(id)` | `Country[id]` | q1 |
| `forum(id)` | `Forum[id]` | q1 |
| `tagclass(id)` | `TagClass[id]` | q1 |
| `city_ispartof_country(city, country)` | `City[id, ispartof_country]` | q1, q3 |
| `person_islocatedin_city(person, city)` | `Person[id, islocatedin_city]` | q1, q3 |
| `forum_hasmember_person(forum, person)` | `Forum_hasMember_Person[id, hasmember_person]` | q1 |
| `forum_containerof_post(forum, post)` | `Post[forum_containerof, id]` | q1 |
| `comment_replyof_post(comment, post)` | `Comment[id, replyof_post]`, rows where it is set | q1, q2 |
| `comment_hastag_tag(comment, tag)` | `Comment_hasTag_Tag[id, hastag_tag]` | q1 |
| `tag_hastype_tagclass(tag, tagclass)` | `Tag[id, hastype_tagclass]` | q1 |
| `person_knows_person(person1, person2)` | `Person_knows_Person`, each row then its reverse | q2, q3 |
| `comment_hascreator_person(comment, person)` | `Comment[id, hascreator_person]` | q2 |
| `post_hascreator_person(post, person)` | `Post[id, hascreator_person]` | q2 |
| `message_hastag_tag(message, tag)` | `Comment_hasTag_Tag` ∪ `Post_hasTag_Tag` | q4 |
| `message_hascreator_person(message, person)` | `Comment[id, hascreator_person]` ∪ `Post[id, hascreator_person]` | q4 |
| `comment_replyof_message(comment, message)` | `Comment[id, replyof_post]` ∪ `Comment[id, replyof_comment]`, rows where set | q4 |
| `person_likes_message(person, message)` | `Person_likes_Comment` ∪ `Person_likes_Post` | q4 |

Column names are the ones in parentheses. Relations are written in this table's order,
filtered to those the selected queries read. Within a relation, rows follow the archive:
for a union, the rows of whichever source file comes first in the archive come first;
for `person_knows_person`, each input row `(a, b)` is followed by `(b, a)`.

Every relation is duplicate-free, so kermit's bag count equals LSQB's `count(*)` on every
structure: entity ids are unique, edge files hold each pair once, `knows` stores each
unordered pair once with `person1id < person2id` (checked while streaming), and comment
ids and post ids are disjoint, so the unions add no duplicate. The order check on
`knows` runs while streaming; the disjointness of comment and post ids, and the absence
of exact duplicates in every file (`knows` included), are checked once per committed
scale factor with DuckDB (§ Measurements owed), since a check while streaming would need
memory proportional to the data.

### Queries

Variables are named in the order the SQL (`sql/q{1..4}.sql` at `3e455f62`) first
mentions them, and every variable is in the head, so a count is the number of
homomorphisms.

```
q1: Q(Co, Ci, P, F, Po, Cm, T, Tc) :- country(Co), city_ispartof_country(Ci, Co), person_islocatedin_city(P, Ci), forum_hasmember_person(F, P), forum(F), forum_containerof_post(F, Po), comment_replyof_post(Cm, Po), comment_hastag_tag(Cm, T), tag_hastype_tagclass(T, Tc), tagclass(Tc).
q2: Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).
q3: Q(CiA, Co, CiB, CiC, PA, PB, PC) :- city_ispartof_country(CiA, Co), city_ispartof_country(CiB, Co), city_ispartof_country(CiC, Co), person_islocatedin_city(PA, CiA), person_islocatedin_city(PB, CiB), person_islocatedin_city(PC, CiC), person_knows_person(PA, PB), person_knows_person(PB, PC), person_knows_person(PC, PA).
q4: Q(M, T, P, Cm, L) :- message_hastag_tag(M, T), message_hascreator_person(M, P), comment_replyof_message(Cm, M), person_likes_message(L, M).
```

The unary atoms of q1 (`country`, `forum`, `tagclass`) mirror the SQL's joins with the
entity tables, which LSQB keeps although every foreign key is valid.

### Published counts (`expected-output/expected-output.csv` at `3e455f62`)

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

## Design

### The spec (kermit-bench)

```rust
/// The fields of `kind: lsqb`.
pub struct LsqbSpec {
    /// The scale factor; YAML `scale: 0.1` or `scale: "0.1"`.
    pub scale: LsqbScale,
    /// Optional subset of q1–q4, in the order to emit them; `None` = all four.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queries: Option<Vec<LsqbQuery>>,
}

pub enum LsqbScale { Example, Sf0_1, Sf0_3, Sf1, Sf3, Sf10, Sf30, Sf100, Sf300 }
pub enum LsqbQuery { Q1, Q2, Q3, Q4 }   // kebab-case: q1 … q4
```

- `LsqbScale::as_str()` is the canonical text: `example`, `0.1`, `0.3`, `1`, `3`, `10`,
  `30`, `100`, `300`; it is the clap value name (`#[value(name = "0.1")]`), the text in
  the upstream file name and in the bench name.
- Deserialisation accepts a string or a YAML number. A number is formatted with Rust's
  shortest round-trip `Display` (`1.0` → `1`, `0.1` → `0.1`) and matched against the
  canonical texts; anything else is an error listing the accepted values. Serialisation
  always writes the canonical string, so `scale: 0.1` and `scale: "0.1"` hash alike.
- `validate`: `queries`, when given, is non-empty and has no repeats (SNAP's rule).
- A `GeneratorSpec::Lsqb` variant with its `From`, and a `validate_generator` arm.
- clap: `--scale <SF>` (required, value enum) and `--queries q1,q2` (value delimiter
  `,`), behind the `clap` feature like every spec.

### Pins (`kermit-generate/src/lsqb/pins.rs`)

- `LDBC_BASE = "https://datasets.ldbcouncil.org/lsqb"`.
- For each remote scale factor: the archive's SHA-256 (64 lowercase hex), measured by
  downloading each archive once (2026-11-11, from `LDBC_BASE`):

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
- For each scale factor, `example` included: the four published counts in the table
  above, and `COUNTS_SOURCE`, the upstream file and commit, recorded in `meta.json`.
- The vendored archive's SHA-256,
  `33a580e99d74841f9d607f55668a743306daab66d6da8cfdb190f90c68dd90f9`, checked by a unit
  test against the embedded bytes.

### The vendored example (`kermit-generate/vendor/lsqb/`)

Committed by the design session, beside this spec, since the committed bytes are the
pin and another tar or zstd could produce different ones:

- `social-network-sfexample-merged-fk.tar.zst` (879 bytes, SHA-256 above): upstream's
  `data/social-network-sfexample-merged-fk/` at `3e455f62` under the top directory
  `social-network-sfexample-merged-fk/` (a directory entry, then the 21 CSV files),
  made from upstream's `data/` directory with GNU tar 1.35 and zstd 1.5.7:
  `tar --sort=name --owner=0 --group=0 --numeric-owner --mtime=@0 -cf -
  social-network-sfexample-merged-fk | zstd -19 -o social-network-sfexample-merged-fk.tar.zst`.
- `LICENSE.txt` and `NOTICE.txt` copied from upstream, and a `README.md` naming the
  source, the commit, the digest and the command above.
- Embedded with `include_bytes!`, so `scale: example` reads no file at run time.

The example satisfies every check of § The generator: its headers are the ones in §
Measured facts, `knows` holds each pair once with `person1id < person2id`, each comment
replies to exactly one message, and comment ids (1–6) are disjoint from post ids (10,
20). The hosted archives share its layout: a directory entry for the top directory,
then `<top>/<Table>.csv` entries, among others the generator reads past (SF 0.1 has 27
entries: the directory, a `.gitignore` and 25 files).

### The source

```rust
pub enum LsqbSource {
    /// The embedded example archive.
    Vendored,
    /// An archive to download, checked against its pinned digest.
    Remote { url: String, sha256: String },
}

impl LsqbSource {
    /// `Vendored` for `example`; otherwise `<base>/social-network-sf{SF}-merged-fk.tar.zst`,
    /// where `<base>` is `mirror` without trailing `/`, or `LDBC_BASE`.
    pub fn for_scale(scale: LsqbScale, mirror: Option<&str>) -> Self;
}
```

A mirror is ignored for `example`. Tests build `Remote` sources with their own digests
to exercise the download on loopback.

### The generator (`kermit-generate/src/lsqb/`)

- `mod.rs`: `LsqbGenerator { target, scale, source, queries }` implementing
  `kermit_generate::Generator` with `KIND = "lsqb"`; `LsqbExtras`; the streaming pass.
- `schema.rs`: the relation table above as data (name, columns, sources, queries that
  read it), the four rules, and each source file's expected header.
- `csv.rs`: the row parser.
- `pins.rs`: as above.

`generate`:

1. Resolve the archive: `Vendored` reads the embedded bytes; `Remote` calls
   `kermit_bench::cache::download_verified(url, raw_dir/<file name>, sha256)`.
2. Choose the relations the selected queries read, in table order, and open them all
   with `sink.open_many`.
3. Stream the archive: `zstd::Decoder` → `tar::Archive::entries()`. For each regular
   file `social-network-sf{SF}-merged-fk/<Table>.csv` that feeds a chosen relation,
   check its header, then parse it line by line and append each row's output tuples to
   the per-relation buffer of every relation it feeds, flushing a buffer through
   `write_batch` at 65,536 rows. Other entries (`.gitignore`, unused tables) are read
   past.
4. Fail if a needed table never appeared. Flush the buffers and `finish` the writers.
5. Delete a downloaded archive (never the embedded one). A failed generation leaves it
   for inspection; `run` writes no `meta.json` then, so the cache never counts as
   generated.
6. Return the queries (rule text and published `expected`), a description, and the
   extras.

Checks, each an error naming the file and line (#78: a malformed input is never
skipped):

- a header that differs from the expected one;
- a row with a field count other than the header's;
- an id field that is empty where required, or does not parse as a `u64`; the bound to
  `i64::MAX` and to `RowId::MAX` rows per relation is `ParquetWriter`'s, whose error
  `write_batch` passes on with the relation's name;
- a `Person_knows_Person` row with `person1id >= person2id`;
- a `Comment` row with both or neither of `replyof_post` and `replyof_comment` set;
- a needed table that appears twice, or not at all.

Lines end with `\n`; any other byte where a digit is expected (a `\r` included) fails the
parse. Columns no relation reads (`Comment.islocatedin_country`, say) are counted but not
parsed.

`LsqbExtras` (`meta.json`, flattened beside the common fields):

```rust
pub struct LsqbExtras {
    pub scale: String,                      // canonical text
    pub source: String,                     // the URL fetched, or "vendored"
    pub archive_sha256: String,
    pub input_rows: BTreeMap<String, u64>,  // data rows per CSV file read
    pub counts_source: String,
}
```

None of these keys collides with `GeneratedMeta`'s common fields, which `run` checks.

Expected memory: at most one row group per open writer (`ROW_GROUP_ROWS = 2^20` rows)
plus a 65,536-row buffer per relation, about 0.3–0.6 GB at any scale factor; measured
per committed scale factor (§ Measurements owed).

### The sink: `RelationSink::open_many` (kermit-generate, additive)

```rust
impl RelationSink {
    /// Starts every relation `headers` names, all open at once.
    pub fn open_many(&mut self, headers: &[RelationHeader]) -> anyhow::Result<RelationWriters<'_>>;
}

pub struct RelationWriters<'a> { /* the sink, and one (header, ParquetWriter, path) per relation */ }

impl RelationWriters<'_> {
    /// Appends `batch` to `headers[relation]`.
    pub fn write_batch(&mut self, relation: usize, batch: &Tuples) -> anyhow::Result<()>;
    /// Finishes, hashes and records every relation, in header order.
    pub fn finish(self) -> anyhow::Result<()>;
}
```

It fails before creating any file on a bad name, a name already written, or a name
repeated within `headers`, as `open` does for one. Dropped without `finish`, it records
nothing and leaves no file, as `RelationWriter` does. `open` and `write` keep their
behaviour; the name checks move into one private helper both paths call. No other
generator changes.

### The kind (`kermit/src/kinds/lsqb.rs`)

```rust
pub(crate) struct Lsqb;

#[derive(clap::Args, Debug, Clone, Default)]
pub(crate) struct LsqbTools {
    /// Download LSQB archives from this base URL instead of LDBC's (digest still checked)
    #[arg(long, value_name = "URL", env = "KERMIT_LSQB_MIRROR")]
    pub(crate) lsqb_mirror: Option<String>,
}
```

- `KIND = "lsqb"`, `Spec = LsqbSpec`, `Tools = LsqbTools`, `Ready = LsqbSource`.
- `bench_name`: `lsqb-sf{scale}-{tag}` (`lsqb-sf0.1-dev`, `lsqb-sfexample-dev`).
- `preflight`: a mirror that is not `http://` or `https://` is an error naming
  `--lsqb-mirror`; otherwise `LsqbSource::for_scale`. It touches no file.
- `generate`: builds an `LsqbGenerator` and calls `kermit_generate::run`.
- Wiring, per the recipe: `kinds/mod.rs`, `GenSubcommand` (spec, tools, `GenTarget`),
  `bench::gen::run` (`gen::<Lsqb>`), `materialize::dispatch` (`regenerate::<Lsqb>`),
  `materialize::kind_name`, and a line in each of
  `kinds_agree_across_yaml_cli_and_dispatch` and
  `tool_flags_name_their_environment_variables`.

### Dependencies (`kermit-generate/Cargo.toml`)

- `zstd = "0.13"`, already in the tree through `parquet` (0.13.3).
- `tar = { version = "0.4", default-features = false }`: entries are only read as
  streams, never unpacked, so the `xattr` feature is not needed.

### Committed YAMLs

```yaml
# benchmarks/lsqb-sf0.1.yml (likewise lsqb-sf1.yml, lsqb-sf10.yml)
name: lsqb-sf0.1
description: LSQB Q1–Q4 over the LDBC SNB social network at SF 0.1
generator:
  kind: lsqb
  scale: 0.1

# benchmarks/lsqb-sf100.yml
name: lsqb-sf100
description: LSQB Q2–Q4 at SF 100 (Q1 lists 38.3 billion answers)
generator:
  kind: lsqb
  scale: 100
  queries: [q2, q3, q4]
```

All four go into `kermit-bench/tests/spec_hashes.rs`, with the omitted-`queries` form.
A `bench run --all` materialises `lsqb-sf100` too (a 4.25 GB download and 20–40 GB of
Parquet); the doc says so.

## Testing

| Test | What it checks | Gate |
|---|---|---|
| `kermit-bench` unit tests | `scale` from a number and from a string, canonical serialisation, an unknown scale names the accepted values; `queries` empty or repeated is refused | — |
| `kermit-bench/tests/spec_hashes.rs` | the four committed YAMLs and the omitted-`queries` form keep their spec hashes | — |
| `kermit-generate` unit tests (`lsqb/csv.rs`, `lsqb/mod.rs`) | field splitting, NULL, field count, bad and oversized ids, header mismatch; `LsqbSource::for_scale` with and without a mirror and a trailing `/`; the embedded archive's digest equals its pin | — |
| `kermit-generate/tests/lsqb.rs` | `example`: the 17 relation files, `benchmark.yml` with q1–q4 and `expected` 8, 3, 6, 8, `meta.json` extras, golden SHA-256 digests of each relation's data; a `queries` subset writes only the relations it reads; `knows` holds each pair both ways | — |
| `kermit-generate/tests/lsqb_errors.rs` | each check in § The generator fails on a small malformed archive built in the test and served on loopback; a `Remote` source on a loopback server generates and its archive is deleted afterwards; a wrong digest fails with `BenchError::Integrity` and leaves no `meta.json` | — |
| `kermit/tests/lsqb_generate.rs` | `example` generated into `bench_dir(…)`, then `assert_every_cell_answers_expected`: every query verified on every cell under every optimiser | — |
| `kermit/tests/cli_lsqb_gen.rs` | `bench gen lsqb --scale example` end to end (`XDG_CACHE_HOME`, `KERMIT_WORKSPACE`, `CRITERION_HOME`); `--scale 0.1 --lsqb-mirror http://127.0.0.1:…` serving wrong bytes fails on the digest, requests `/social-network-sf0.1-merged-fk.tar.zst`, and leaves no cache; `KERMIT_LSQB_MIRROR` does the same; a non-http mirror is refused | — |
| `kinds` unit tests | the marker lists of the two hand-written tests | — |

CI downloads nothing: every LSQB test runs on the vendored example or on bytes a test
serves itself.

## Measurements owed

Measurement 1 is the design session's, before the plan is drafted: its digests are
facts the plan's `pins.rs` copies, never values a developer measures or invents.
Measurements 2–4 need the finished generator and run after the plan, by the design
session or a follow-up one, through `loom job` with a scratch `XDG_CACHE_HOME`, never
the shared cache:

1. Download every remote archive once and record its size and SHA-256 in § Pins (done
   2026-11-11).
2. For SF 0.1, 1, 10 and 100, with DuckDB over the generated Parquet: no relation holds
   a duplicate row; `Comment` and `Post` ids are disjoint; every `knows` pair is stored
   once; each query's `count(*)` equals the published count (SF 100: q2–q4).
3. For SF 0.1, 1, 10 and 100: generation wall time, peak RSS, Parquet size and rows,
   recorded in `docs/benchmarks/LSQB.md`.
4. `bench probe lsqb-sf1 -i all -a all` under `lexicographic` and `cost-based`, every
   query verified on every cell; and `lsqb-sf10` on ColumnTrie, every query verified.

## Documentation

- `docs/benchmarks/LSQB.md` in the layout `docs/benchmarks/README.md` defines, with the
  optional "Practical scale ceiling" section holding the per-SF table (download, Parquet,
  rows, generator and bench peak memory, Q1 answers).
- `docs/benchmarks/README.md`: an index entry and a comparison-matrix column with every
  row filled.
- `benchmarks/README.md`: the `kind: lsqb` field table, a bullet for the four committed
  YAMLs, `lsqb` in the `generator.kind` row, and its scale values (`example`, `0.1` to
  `300`) in the `generator.scale` row.
- `CLAUDE.md`: a `bench gen lsqb` line in Build Commands, an entry in Benchmark Reference
  Docs, `lsqb` in the kind lists (the `kermit-generate` architecture entry, the
  declarative-generator gotcha, the "six kinds" count in the recipe).
- `ARCHITECTURE.md`: `lsqb` in its kind lists (the crate tree's `kermit-generate` line,
  the `kermit-generate` paragraphs, the generator-driven YAML bullet, the `bench gen`
  list and the "adding a benchmark" step).
- `docs/specs/benchmarking-architecture.md`: `lsqb` in its `bench gen` lists.
- `kermit-generate/src/lib.rs`: `lsqb` in the module doc's generator list.

`docs/benchmarks/LSQB.md`'s scale-ceiling table is first written from § Measured facts,
and the generator's own columns (time, peak memory, Parquet size) are added once
Measurements owed 3 is done, after the plan.

## Findings recorded, not fixed

LSQB is the first benchmark here that combines long join chains with small dimension
tables, and it exposes two planner weaknesses. Both lie outside this change (Priorities
item 6) and go into LSQB.md's Future work.

- **`cardinality` on q1.** `order_by_rank` (`kermit-algos/src/optimiser/ordering.rs`)
  ranks a variable by the smallest relation that carries it and never asks whether it
  joins the variables already bound. On q1 it binds `T` (16,080 tags) before the
  forum–post–comment path that links tags to people, so every person–forum–post path is
  enumerated once per tag. q1 under `cardinality` did not finish at SF 1 in 30 minutes;
  `lexicographic` takes about 45 s.
- **The binary hash join on q2 under `cost-based`.** `join_order`
  (`kermit-algos/src/join_order.rs:79`) breaks a tie between atoms that could bind the
  next variable by body position. With the plan P2, Po, Cm, P1 it binds `Cm` through
  `comment_hascreator_person` (by person) rather than `comment_replyof_post` (by post),
  forming posts × comments per `knows` edge before the reply filter. SF 1 took 68
  minutes, against 58 s under `lexicographic`.
- **Hypothesis H3** (ColumnTrie's descent locality as tries deepen) cannot rest on LSQB:
  every relation is binary, so every trie has two levels.

## Out of scope

- Q5–Q9, and any query with `!=`.
- SF 1000, and YAMLs for SF 0.3, 3, 30 and 300 (each is pinned and generated on demand).
- The projected-fk layout, and dense renumbering of ids.
- Fixing the two planner findings above.

## Acceptance

1. The CI gates pass: `cargo test`, `cargo clippy --all-targets` with `-Dwarnings`,
   `cargo fmt --check`, `cargo doc` with `-Dwarnings`.
2. Every remote scale factor's digest in `pins.rs` was measured from its download.
3. Measurements owed 2–4 are done and recorded in `docs/benchmarks/LSQB.md`.
4. From a clean scratch cache, `bench run lsqb-sf0.1` materialises the benchmark
   through its YAML (the declarative path), and `bench probe lsqb-sf0.1 -i all -a all`
   verifies every query on every cell under `lexicographic` and `cost-based`.
