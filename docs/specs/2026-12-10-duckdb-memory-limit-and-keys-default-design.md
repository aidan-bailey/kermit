# DuckDB memory limit, the `keys` default, and the thesis sweep's harness fixes (KERMI-1)

Date: 2026-12-10. Approved by the user in conversation the same day: both kermit designs and
the harness fixes, then three corrections found while mapping the code (marked **Correction**,
each with the user's decision).

## Why

The pilot on the benchmark node (2026-12-08..10) showed two things kermit's thesis sweep
cannot carry as they are:

- **DuckDB at scale is memory-capped.** kermit hard-codes DuckDB's `memory_limit` at 8 GB
  (`kermit/src/engine/duckdb.rs`, sized under the tiers' 14 GiB cap). At H2O 1e9 every kermit
  cell scaled about 10x for 10x the rows, while DuckDB's join grew 13-71x: it spilled. A
  DuckDB number at scale is not a fair baseline until the limit can be raised.
- **`keys` beats `all` everywhere.** HashTrie with `--ds-layout-levels keys` (#116) was never
  worse beyond noise over 286 queries, end to end 0.39-0.89x of `all` in single runs and
  0.43-1.00x timed, with 0.38-0.44x the memory on WatDiv, JOB and H2O. #116 shipped `all` as
  the default "until measured"; this is that measurement.

The harness fixes come from the same pilot: a cross-structure skip rule that hid results, two
YouTube queries that only time out, a thread count to settle, and caches outside the run dir.

## Goals, non-goals

- Goals: a configurable DuckDB limit, recorded on every DuckDB row; `keys` as the CLI default;
  the harness changes the thesis sweep needs.
- Non-goals: the library's `HashTrie` type default stays `AllLevels`; the sorted tries are
  untouched; the JOB generator's own DuckDB limit (`kermit-generate/src/job/duckdb.rs`, 4 GB)
  is a sibling and stays; Nemo gets no memory setting; no report schema bump.
- Anti-goals: a report row whose DuckDB limit cannot be told; a `bench ds` (no query, so no
  join keys) that starts building `keys` tries; a thesis row that depends on kermit's default.

## Approaches (chosen by the user)

1. DuckDB limit. **A (chosen): make it configurable and raise it for the scale stages.**
   B: keep 8 GB and caveat the 1e9 numbers. C: drop DuckDB from the 1e9 stage.
   Within A, a CLI flag mirroring `--engine-threads` rather than an environment variable
   (my call: it is validated before anything loads and reaches the report like the thread
   count).
2. Levels default. **A (chosen): flip kermit's CLI default to `keys`.** B: leave kermit at
   `all` and have only the harness pass `keys`.

## kermit, part 1: `--engine-memory-limit <SIZE>`

- **Flag.** On `EngineChoices`, beside `--engine-threads`, so `bench run`, `bench probe` and
  `bench join` all take it (they share `EngineChoices::resolve` and `dispatch_engine_bench`).
  DuckDB only: given without a DuckDB engine it is a usage error with its own message, as
  `--engine-threads` is. Default 8 GB, today's value.
- **Value.** A whole number and a unit: `B`, `KB`, `MB`, `GB`, `TB` (powers of 1000, DuckDB's
  meaning: `'8GB'` reads back as about 7.45 GiB) or `KiB`, `MiB`, `GiB`, `TiB` (powers of
  1024). Parsed in Rust into a byte count (`u64`), so a bad value is a usage error before any
  relation loads and `EngineChoice` stays `Copy`. Bounds 1 MiB to 1 TiB, as
  `--materialize-max-bytes`.
- **Engine.** `DuckDbSettings` gains the byte count (default 8,000,000,000); the connection
  sets `memory_limit` from it in a form DuckDB accepts, and a test reads the setting back.
  The `Engine` trait gains a defaulted way to report a memory limit and the capability table
  a flag for engines that take one, so Nemo and the test engines do not change (the exact
  shape is the implementer's).
- **Report.** DuckDB rows carry `engine_memory_limit`, a number of bytes, beside
  `engine_threads`, plus a metadata line; Nemo and kermit rows do not. Additive, so the schema
  stays 8 (an "8 (no bump)" row). The cell label stays `duckdb-t1`: runs that differ only in
  the limit need their own `--name`, as runs that differ only in `--optimiser` do.
- **kermit-lab.** `engine_memory_limit` joins the integer axis keys; older DuckDB rows are
  back-filled with 8,000,000,000 (what they ran) through a new registry keyed by `system`,
  since engine rows have no `data_structure`.
- **Tests.** Unit: units and bounds, refusal without DuckDB, the default. `duckdb.rs`: a given
  limit reaches the connection, the default still reads about 7.45 GiB. `cli_engines.rs`: a bad
  value and a missing DuckDB engine are usage errors with an empty report; the v8 sweep test
  checks the axis on DuckDB and its absence on Nemo. kermit-lab: the back-fill.
- **Docs.** `docs/engines/duckdb.md`, `docs/engines/nemo.md`, `USAGE.md`, `BENCHMARKING.md`,
  `ARCHITECTURE.md`, `kermit/CLAUDE.md` (engine rows), `docs/specs/bench-report-schema.md`
  (catalogue row and the no-bump row), kermit-lab's README.

## kermit, part 2: `--ds-layout-levels` defaults to `keys`

- **The flip.** `LevelsChoice`'s default becomes `Keys`; the enum doc and the flag's help say
  so. The template is the 2026-10-05 seek switch (commit `49367e16`), minus its library part.
- **`bench ds` stays `all`, explicitly.** It has no query and so no join keys; today it gets
  `all` only because that is the default, and a debug assertion in `bench/ds.rs` would fire
  after the flip. Resolution pins it to `all`.
- **Unchanged.** `all` stays a value; the library `HashTrie` type default (`AllLevels`); the
  sorted and engine cells (always `All`); kermit-lab's back-fill of `all` on rows without the
  axis (they ran `all`). Every HashTrie row already records `ds_layout_levels` from its type,
  so rows from both sides of the switch stay labelled: no schema bump.
- **Tests.** A pin that the default is `Keys`; the two `execution.rs` pins that expected `All`
  from a defaulted `DsChoices`; `cli_hash_trie_layout_levels.rs` renames its default test to
  `keys` and switches its explicit cases to `all`, so a dropped flag fails; a test that
  `bench ds -i hash-trie` still records `all`.
- **Docs.** `docs/data-structures/hash-trie.md` (CLI default, the "measured" line),
  `docs/algorithms/hash-triejoin.md`, `ARCHITECTURE.md`, `docs/specs/bench-report-schema.md`
  (the axis entry and a no-bump row), `docs/claude/bench-commands.md` (an `all` example),
  kermit-lab's `defaults.py` comment, and `## Amendment 1 (2026-12-10)` at the end of
  `docs/specs/2026-11-02-join-key-levels-design.md` recording the flip and its evidence.

## The harness (kermit-bench-harness, its own repo)

1. **DuckDB's limit in the scale stages.** `scale_probe.sh` gives the DuckDB cell
   `--engine-memory-limit 320GB`; the arm stays `default`, the tiers keep 8 GB.
   **Correction** (first approved: 384 GB; the user agreed to 320 GB): every scale stage but H2O 1e9 binds memory to socket 0
   (384 GiB), and the process also holds kermit's loaded relations (about 64 GiB at H2O 1e9),
   so 384 GB would end in a kernel kill rather than a spill. 320 GB (298 GiB) fits under every
   placement and stays above kermit's largest structure at scale (HashTrie, 236 GB).
2. **Levels on every HashTrie cell.** The hash cell's arguments (`sweep.CELL_ARGS` and
   `run_bench.sh`'s copy) carry `--ds-layout-levels keys`; an arm's own `--ds-layout-levels`
   replaces it (clap refuses a repeated flag). The `ky` arm becomes `al`
   (`--ds-layout-levels all`, guard `all-levels`) wherever `ky` is declared, tiered and
   tested; analyse.py's arm table then reads `all` against the `keys` default.
3. **WatDiv 1000 expected counts: dropped. Correction** (the user agreed). The preprocessor's `expected.json`
   holds a permutation of 1..12,400 for each stress test file: WatDiv's stress `.desc` files
   list query numbers, not cardinalities (all 121 compared queries disagree; q0004 expects
   4,583 where all five systems found 0). WatDiv 1000 keeps the DuckDB cross-check
   (`check_scale.py`), and fix 4 lets DuckDB run every query. The preprocessor's misreading
   is a separate kermit issue.
4. **The cross-structure skip rule goes.** `probe.py` stops skipping a query on one cell
   because another cell timed out or was skipped; a cell skips only what it has already
   recorded. This restores results the rule hid (ColumnTrie fastest where TreeTrie timed out;
   HashTrie `incremental` never measured after ColumnTrie `incremental` timed out). Cost: such
   cells now run to their own watchdog.
5. **YouTube keeps triangle and clique4.** stage.py drops path3 and cycle4 from
   `sw-snap-youtube` (stage side, so already-generated data still stages).
6. **`PAPER_THREADS = 16`.** The paper config becomes `pp16`; `placement_for` then runs it on
   every logical CPU of both sockets with interleaved memory (placement `all`). The pilot's
   thread curve: presized:16 13.6 s, presized:4 on one socket 17.5 s, presized:8 across both
   20.5 s. **Correction** (the approved wording read as 4; the user chose 16, the fastest).
   The H2O build arms keep their own counts (`p8`, `ps8`, `r8`). The pilot's `paper8*`
   prescreen rows are renamed so the tier gate's estimates still find them.
7. **Caches in the run dir.** `lib.sh` and `gen_scale.sh` export `UV_CACHE_DIR=$W/cache/uv`;
   `build.sh` exports `CARGO_HOME=$W/cache/cargo`, seeded once from `~/.cargo` when present, so
   the build reuses the download the user chose to keep.
8. **The skipped-materialize estimate.** `query_seconds` adds nothing for a query whose probe
   skipped `materialize` at the probe's limit, even when the sweep's limit would run it. Such
   a query is estimated at twice its count time (the pilot: materialize 1.1-1.3x count, about
   2x on H2O and Oxford); a query the sweep's limit still skips adds nothing, as now.

Each harness change gets a test beside `scripts/tests/` where the code is Python, and the
README's narrative follows. Commits carry `[KERMI-1]` and never name the benchmark node.

## Left to the implementer

The `Engine` trait's exact addition, message wording, test names, analyse.py's label strings,
and how `query_seconds` learns a row's byte estimate.

## Separately, not in this change

- The WatDiv preprocessor reads stress `.desc` files as cardinalities: filed as a Weaver bug
  (the user's choice).
- `SCALE_EST_MIN`, the DEADLINE and the code-freeze commit belong to setting up the thesis
  sweep itself.
