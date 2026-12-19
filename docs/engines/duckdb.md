# `DuckDB`

> **Status:** experimental · **CLI:** `--engine duckdb` · **Feature:** `engine-duckdb` (dev shell), `engine-duckdb-bundled` (CI) · **Implementation:** [`kermit::engine::duckdb`](../../kermit/src/engine/duckdb.rs)

DuckDB, run in process through the `duckdb` crate, is the production binary-join engine kermit's
structures are compared against. It is already kermit's JOB oracle (a JOB query's `expected` is its
`COUNT(*)`), and the engine that Free Join and the Linear-Chained work measure against. It runs
exactly the query kermit's cells run: it reads `Prepared` after `prepare` has validated, rewritten,
extracted accesses and planned, and never parses Datalog. The thesis question it serves is RQ1.4: a
bounded sanity baseline against an established peer, not a head-to-head claim.

## Phase mapping

| Phase | What DuckDB does | Timed | Notes |
|---|---|---|---|
| `load` | An in-memory database, `PRAGMA threads = N`, a private spill directory on disk, and one table `rel_<name>` (columns `c0…`, `UBIGINT`) per relation the query reads, appended from the catalog's flat tuples. Then the join statement is written and prepared, which is DuckDB's planning, and left in the connection's statement cache | no | Loaded once per query: the preflight's load is the one the describe step and every timed sample build from. Planning is untimed here as kermit's `prepare` is |
| `planning` | The join statement prepared afresh, past the cache: parsed, bound, optimised and turned into a physical plan. Nothing runs it | yes, opt-in | The counterpart of a kermit cell's `planning` (parse and `plan_query`). Median 0.44 ms on the thesis sweep's 275 shared queries, 1.1 ms on JOB, at most 15 ms; a ColumnTrie cell's own `planning` there has a median of 0.13 ms, and 0.57 ms on LUBM and WatDiv, where it scans relations for its statistics (dev host, single runs, 2026-12-19) |
| `build` | The prepared statement, taken from the connection's cache | yes | DuckDB keeps no index, so it copies nothing and builds nothing: its `build` is a few microseconds (geometric mean 2.4 µs on the thesis sweep's queries, at most 22 µs). Up to report v8 it was one `CREATE TEMP TABLE` per `IndexSpec` and the preparation |
| `iteration` | The prepared join over the loaded relations, each spec an inlined subquery, streamed as Arrow batches whose rows are counted | yes | DuckDB applies each spec's filter and builds its hash tables here, inside the query |
| `materialize` | The same statement, each batch's columns copied into kermit `Tuples` (row-major), then the sort and distinct count that kermit's own cells use (`kermit::db::materialize_count`) | yes, opt-in | Every sample builds nothing new: `materialize_mutates` is false |
| `space` | Not reported | | DuckDB keeps no index; its hash tables exist only inside a query. The note `{label} reports no space` is printed |

Capabilities (`EngineKind::Duckdb.capabilities()`, which `DuckDb::CAPABILITIES` is): `name` is
`"duckdb"`, `threaded` true, `streams` true, `plans` true, `keeps_duplicates` true,
`materialize_mutates` false, `has_space` false.

A build takes the statement out of the cache and its drop puts it back. The measure layer keeps one
build alive at a time while it times `build` and `end_to_end`, so no timed build plans. A second
build made while another is alive finds the cache empty and prepares the statement again: it
answers the same, and that one build pays the planning.

## Translation

The shared SQL translator (`kermit/src/engine/sql.rs`) reads the executed query and its specs, whose
shape `extract_accesses` and `plan_indexes` guarantee: every atom names an index id, has one
variable per column in index-column order, repeats no variable and holds no constant. The whole
query is one statement. Each spec `#k` is a subquery over its base relation (`spec_select`): the
spec's columns under its `Filter` (constants as `c{c} = v`, equalities as `c{a} = c{b}`), each
re-aliased to its position in the index. Each atom reads its spec's subquery under the alias
`a{i}`, with column `c{j}` bound to the atom's `j`-th variable; every variable is selected once, at
its first binding, in canonical order; every later binding is an equality with the first; an atom
that shares no variable with the atoms before it joins by `CROSS JOIN`; identifiers are
double-quoted. For the triangle under the plan `X, Y, Z`, where all three atoms read the merged
spec `#0`, whose subquery is written once per atom:

```sql
SELECT a0."c0" AS "X", a0."c1" AS "Y", a1."c1" AS "Z"
FROM (SELECT "rel_e"."c0" AS "c0", "rel_e"."c1" AS "c1" FROM "rel_e") AS a0
JOIN (SELECT "rel_e"."c0" AS "c0", "rel_e"."c1" AS "c1" FROM "rel_e") AS a1 ON a1."c0" = a0."c1"
JOIN (SELECT "rel_e"."c0" AS "c0", "rel_e"."c1" AS "c1" FROM "rel_e") AS a2 ON a2."c0" = a0."c0" AND a2."c1" = a1."c1"
```

For a ternary `r` read as `r(Y, X, c42)` under the plan `X, Y`, the atom's subquery is:

```sql
(SELECT "rel_r"."c1" AS "c0", "rel_r"."c0" AS "c1" FROM "rel_r" WHERE "rel_r"."c2" = 42) AS a0
```

A spec is never copied into a table of its own. DuckDB needs no index, so a copy would be work
only the driver asks for; inlined, the filter sits beside the join where DuckDB's optimiser can
push it into the scan.

## Fairness caveats

- **Compare DuckDB with kermit on `end_to_end` only.** DuckDB's index work (its hash tables) sits in
  its `iteration`, while kermit's sits in `build`, so only the sum is the same work. `kl.engines()`
  draws exactly that pair.
- **`end_to_end` holds no planning on either side.** kermit plans in its untimed `prepare` and
  DuckDB in its untimed `load`. For a time from the query's text to its answer, add each side's
  `planning` to its `end_to_end`. A kermit cell's `planning` parses the Datalog text and runs
  `plan_query`, which scans each filtered relation for the planner's statistics; DuckDB's parses
  its SQL, binds, optimises and makes the physical plan. Neither includes writing the SQL, which is
  the driver's work.
- **DuckDB numbers from report v8 and earlier are not comparable with these.** Until v9 DuckDB's
  timed `build` copied every index's rows into a temporary table and prepared the statement, which
  a kermit cell's `end_to_end` never paid for planning and DuckDB never needed for its join. On
  the thesis sweep's 275 shared queries that made DuckDB's `build` plus `iteration` 4.0 times what
  it is now (geometric mean of the lowest of three single runs, dev host, 2026-12-19): 11.4 times
  on JOB, 3.2 on LUBM, 3.0 on WatDiv, 2.7 on H2O, 1.6 on the Oxford graphs, and no different on
  R-MAT and SNAP, whose queries read whole relations. KERMI-11 and KERMI-18 hold the measurement.
- **DuckDB estimates what kermit counts.** kermit's planner reads exact row counts of each filtered
  relation; DuckDB plans from its own table statistics and estimates each filter's selectivity.
  The copies it joined up to v8 gave it exact counts too, so on a few queries the inlined join
  runs a worse plan than the copied one did: 7 of the 275 queries were more than 10% slower
  without the copy, the worst 2.3 times (WatDiv), against 246 that were more than 10% faster.
- **DuckDB's `iteration` copies every result row once more than kermit's.** The streamed count
  converts each result chunk into Arrow arrays (`stream_arrow`), one copy per row and column, and
  then counts the rows; kermit's `iteration` counts rows it lends without copying. The cost grows
  with the result, not the inputs, so it is negligible on most queries but a real share of
  `iteration` on very large results (SNAP dblp's `path3`, 1.45·10⁹ rows of 4 columns). It is not
  measured separately, and the counting form is kept: wrapping the join in `SELECT count(*)` would
  let DuckDB skip the columns, which no kermit cell can.
- **DuckDB chooses its own join order.** The statement fixes the query, not the order: kermit's
  variable order is the plan of its own cells, and DuckDB's optimiser plans the joins itself.
- **A zero all-constant count skips the engine's build.** On a query with an all-constant atom whose
  count is 0 the result is known to be empty, so the engine cell skips its `build` entirely, while
  kermit's `build` still builds every index. The engine's `build` there is near zero and is not
  like-for-like.
- **The `plan` axis is kermit's order, DuckDB ignores it.** Engine rows carry the `plan` axis, which
  is kermit's variable order; DuckDB plans its own join order and does not follow it, so `plan` only
  says which query ran.
- **Bag semantics.** DuckDB counts duplicate rows, as `HashTrie` does (`keeps_duplicates`), so on
  duplicate-free inputs its count equals kermit's and the benchmark's `expected`. On inputs with
  duplicate rows DuckDB matches `HashTrie` (bag) and not the sorted tries or Nemo (set):
  `oxford-uniform-s3`'s triangle is 7433 for `HashTrie` and DuckDB against 7430 for `TreeTrie`,
  `ColumnTrie` and Nemo.
- **One thread by default** (`PRAGMA threads = 1`), the same parallelism as kermit's joins and
  serial builds. `--engine-threads N` raises it; reports carry `engine_threads`.
- **Memory.** Every connection sets `memory_limit`, by default `8GB` (8,000,000,000 bytes, about
  7.45 GiB), under the sweep tiers' 14 GiB cap (DuckDB's own default is 80% of RAM);
  `--engine-memory-limit SIZE` raises it, and DuckDB's rows record it as `engine_memory_limit`, in
  bytes. Past it DuckDB spills into a private directory on disk (see Settings and limits), never
  the system's temporary directory, which on the sweep host is a tmpfs. A DuckDB number at a scale
  that spills is not comparable with one that does not: raise the limit for such scales, and give
  runs that differ only in the limit their own `--name` (the cell label stays `duckdb-t1`).
- **Probes are single cold runs.** A probe's `build`, `iteration` and `materialize` are one run
  each: compare them with other single runs, never with a Criterion estimate.

## Version pin

- The crate is `duckdb = "~1.4"` in `kermit/Cargo.toml`: DuckDB 1.4.x, matching the flake's DuckDB
  1.4.4, which computes JOB's `expected`. The newest crate line (1.20000.x) is DuckDB 2.0.
- `engine-duckdb` links the system `libduckdb`, found through `DUCKDB_LIB_DIR` and
  `DUCKDB_INCLUDE_DIR`, which the dev shell exports from Nix's `duckdb.lib` and `duckdb.dev`
  outputs (`flake.nix`). A dev-shell build compiles no C++, and `kermit/build.rs` adds an rpath to
  `DUCKDB_LIB_DIR` so a binary built in the shell also runs outside it. Without `DUCKDB_LIB_DIR` and
  without bundling, the build fails with `engine-duckdb needs DUCKDB_LIB_DIR (the nix dev shell sets
  it) or the engine-duckdb-bundled feature`.
- `engine-duckdb-bundled` adds `duckdb/bundled`, which compiles DuckDB's C++ amalgamation. It is for
  CI (no Nix). **Never build it on a host that cannot spare several GB for the compiler process.**
- Every report's `engine_version` records the library that actually ran (`pragma_version()`), so a
  report says which DuckDB it measured whatever the pin.

To move the pin:
1. Change the `duckdb` requirement in `kermit/Cargo.toml` (and `cargo update -p duckdb`, which
   rewrites `Cargo.lock`), and `[profile.dev.package.libduckdb-sys]` in the root `Cargo.toml` if the
   `-sys` crate is renamed.
2. Make the dev shell's `duckdb` the same minor line: `nix flake update nixpkgs` moves it, and
   `duckdb --version` in `nix develop` shows it. The JOB generator drives the same library
   (`kermit-generate/src/job/duckdb.rs`), so a move that changes any JOB `expected` count is a
   regeneration question for the JOB caches, not only for this page.
3. Run `cargo test -p kermit --features engine-duckdb --test engine_oracle` and the acceptance
   probes below, and record the new version here.

## Settings and limits

- `DuckDbSettings { threads, memory_limit, spill_parent }`. `threads` is `--engine-threads N`,
  default 1, range `1..=available_parallelism()`; outside it the error reads
  `--engine-threads must be between 1 and {available_parallelism}`.
- `memory_limit` is `--engine-memory-limit SIZE` in bytes, default `DUCKDB_DEFAULT_MEMORY_LIMIT`
  (8,000,000,000). `SIZE` is a whole number and a unit: `B`, `KB`, `MB`, `GB`, `TB` (powers of
  1000, DuckDB's meaning) or `KiB`, `MiB`, `GiB`, `TiB` (powers of 1024), between 1 MiB and 1 TiB,
  parsed before anything loads. The connection sets `memory_limit = '<bytes>B'`, so DuckDB reads
  exactly the bytes kermit parsed and records.
- A private spill directory `kermit-duckdb-<pid>-<n>` under
  `spill_parent`, removed when the connection drops. DuckDB deletes every spill file in its
  directory on exit, so two connections sharing one would corrupt each other's spills; the JOB
  generator guards against the same hazard.
- `spill_parent` defaults to `default_spill_parent()`: `<platform cache>/kermit/duckdb.tmp`
  (`~/.cache/kermit/duckdb.tmp` on Linux, following `XDG_CACHE_HOME`), beside the benchmark cache
  and the JOB raw cache's own `duckdb.tmp`. Not `std::env::temp_dir()`: on the sweep host `/tmp` is
  a 15 GiB tmpfs, so a spill there would be memory charged to the run's own memory cap, and a
  killed run's spill would stay resident. The temporary directory is the fallback only on a
  platform with no cache directory.
- A process killed outright (earlyoom's SIGKILL) never removes its spill directory, so each one
  holds a `kermit.lock`, locked while its connection lives. The OS frees a dead process's locks, so
  making a spill directory first removes every `kermit-duckdb-*` sibling whose lock can be taken. A
  live directory, one still being made (no lock file yet) and one of another name are never
  touched, and a name already taken is skipped, not deleted.
- `--engine-threads` applies to `--engine duckdb` only (the one engine whose capabilities are
  `threaded`), and `--engine-memory-limit` likewise (the one that is `memory_limited`): either,
  given with no DuckDB engine selected, is a usage error.
- An engine cell's preflight (untimed, inside `Cell::subject`, before the describe step) names the
  benchmark, the query and the engine in its error. `bench join --engine` runs the 64-byte Criterion group-name clash check
  over its kermit and engine cells, as `bench run` does.
- kermit sets no timeout of its own; the sweep harness's per-step timeout and memory cap apply. An
  engine that fails ends its cell with an error, and nothing is retried.

## Tests

- `kermit/tests/engine_oracle.rs` checks DuckDB's counts and contents against the nested-loop oracle
  over the shared query shapes (`kermit/tests/common/shapes.rs`), on bag semantics.
- Unit tests in `kermit/src/engine/sql.rs` pin the translator's statements.
- The `engines` job of `.github/workflows/engines.yml` runs both (bundled, since CI has no Nix), on
  every pull request into master and every push to it. The
  profile's gates build no cargo features, so a change to the engine is checked with
  `--features engine-duckdb`.

## Acceptance probes (2026-11-02)

These rows predate report v9: their `build` column is the old build (one copy per index and the
statement's preparation) and their `iteration` ran over those copies.

`bench probe <benchmark> [-q <query>] -i all -a all --engine duckdb,nemo --materialize` on one query
of every benchmark family: three kermit cells and both engines; a probe verifies each cell's count
against `expected` where the benchmark has one (watdiv and oxford have none), and the Cells agree
column compares the cells' counts. Times are single cold runs in milliseconds: compare them with
other single runs, never with Criterion estimates. `-` means the engine does not offer the phase.

| Benchmark | Query | Cells | `answer_rows` | Cells agree | `build` ms | `iteration` ms | `materialize` ms | `space` bytes | `engine_version` |
|---|---|---|---|---|---|---|---|---|---|
| triangle | triangle | 5 | 4 | yes | 0.360 | 0.381 | 0.272 | - | v1.4.4 |
| lubm-reference | q1 | 5 | 4 | yes | 0.632 | 0.185 | 0.139 | - | v1.4.4 |
| watdiv-stress-100-test-1 | q0001 | 5 | 0 | yes | 6.610 | 0.379 | 0.311 | - | v1.4.4 |
| oxford-uniform-s3 | triangle | 5 | 7430, 7433 | NO | 0.925 | 1.790 | 2.402 | - | v1.4.4 |
| sw-snap-amazon-pre | triangle | 5 | 4002774 | yes | 26.908 | 875.905 | 1107.739 | - | v1.4.4 |
| sw-h2o-pre | q1 | 5 | 8999658 | yes | 152.436 | 59.051 | 464.643 | - | v1.4.4 |
| sw-job-1-pre | 1a | 5 | 142 | yes | 52.320 | 3.889 | 2.934 | - | v1.4.4 |

The oxford row disagrees by set against bag semantics, not by a fault: `R` and `S` of
`oxford-uniform-s3` each hold one duplicate row (2744 rows, 2743 distinct, counted with DuckDB over
the cache), so the bag cells (`HashTrie` and DuckDB) count 7433 and the set cells (`TreeTrie`,
`ColumnTrie`, Nemo) 7430. See Fairness caveats, bag semantics.

## See also

- [`nemo.md`](nemo.md) and [`TEMPLATE.md`](TEMPLATE.md).
- The design:
  [`docs/specs/2026-11-02-external-engines-design.md`](../specs/2026-11-02-external-engines-design.md).
- The report schema's v8 axes and v9's change to DuckDB's metrics:
  [`docs/specs/bench-report-schema.md`](../specs/bench-report-schema.md).
