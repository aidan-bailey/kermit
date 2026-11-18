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
| `kermit/tests/cli_lsqb_gen.rs` (`bench_gen_lsqb_example_writes_a_cache`) | `bench gen lsqb --scale example` end to end (`XDG_CACHE_HOME`, `KERMIT_WORKSPACE`, `CRITERION_HOME`) | Linux |
| `kermit/tests/cli_lsqb_gen.rs` (`a_mirror_serving_the_wrong_bytes_fails_on_the_digest`) | `--scale 0.1 --lsqb-mirror http://127.0.0.1:…` serving wrong bytes requests `/social-network-sf0.1-merged-fk.tar.zst`, fails on the digest and leaves no cache | Linux; loopback only, no internet |
| `kermit/tests/cli_lsqb_gen.rs` (`the_mirror_environment_variable_is_read`) | `KERMIT_LSQB_MIRROR` does the same as `--lsqb-mirror` | Linux; loopback only, no internet |
| `kermit/tests/cli_lsqb_gen.rs` (`a_mirror_that_is_not_http_is_refused`) | A non-`http(s)` mirror is refused, naming `--lsqb-mirror` | Linux |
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
- **The binary hash join on `q2` under `cost-based`.** The derived join order
  (`derived_order`, `kermit-algos/src/optimiser/join_order/derived.rs`) breaks a tie between atoms that could bind the next
  variable by body position. With the plan P2, Po, Cm, P1 it binds `Cm` through
  `comment_hascreator_person` (by person) rather than `comment_replyof_post` (by post),
  forming posts times comments per `knows` edge before the reply filter. SF 1 took 68
  minutes, against 58 s under `lexicographic`. The `JoinOrderOptimiser` seam and `--join-order cost-based` (`docs/optimisers/cost-based-join-order.md`) are this finding's fix. With them, SF 1 `q2` takes 0.32 s (that page's Measurements). The rest of this entry is the history that motivated it.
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
