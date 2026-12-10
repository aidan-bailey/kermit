# DuckDB memory limit, the `keys` default, and the sweep's harness fixes: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A configurable, recorded DuckDB memory limit and `keys` as the CLI's HashTrie levels default in kermit, plus the seven harness changes the thesis sweep needs.

**Architecture:** kermit: one new engine option threaded from `EngineChoices` to `DuckDbSettings` and the report axes, and a one-line default flip guarded so `bench ds` stays `all`. Harness: Python and shell edits in the separate harness repo, each with a pytest beside `scripts/tests/`.

**Tech Stack:** Rust nightly (clap, duckdb-rs), Python 3 (kermit-lab: pandas, pytest; harness: pytest, pyyaml), bash.

**Spec:** `docs/specs/2026-12-10-duckdb-memory-limit-and-keys-default-design.md`

## Global Constraints

- Every commit message starts with `[KERMI-1]` and ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; stage and commit by path, never `-a` / `.`; push neither repo.
- Never name the benchmark node's hostname in either repo.
- Builds and tests go through `loom job run` inside the dev shell: `loom job run -d "<what>" -- direnv exec . <cmd>`; never `nix develop --command`; never build `engine-duckdb-bundled`. Engine code is checked with `--features engine-duckdb,engine-nemo`.
- `REPORT_SCHEMA_VERSION` stays 8; the library `HashTrie` type default stays `AllLevels`; `kermit-generate/src/job/duckdb.rs` is not touched.
- DuckDB default limit: 8,000,000,000 bytes. `--engine-memory-limit` units: `B`, `KB`, `MB`, `GB`, `TB` (powers of 1000) and `KiB`, `MiB`, `GiB`, `TiB` (powers of 1024), case-sensitive, no space; bounds 1 MiB (1,048,576 B) to 1 TiB (1,099,511,627,776 B) inclusive.
- Harness repo `H = /tb/Source/Academia/kermit-bench-runs/pilot-2026-11-10`; its tests: `cd $H && uv run --with pytest --with pyyaml pytest scripts/tests` (through `loom job run`).
- Harness values: scale-stage DuckDB limit `320GB`; `PAPER_THREADS = 16`; YouTube keeps `triangle` and `clique4`; the `ky` arm becomes `al` (`--ds-layout-levels all`, guard `all-levels`).

## Review Focus

- `--engine-memory-limit 320gb` or `"320 GB"`: a usage error that lists the accepted units, before any relation loads (Task 1).
- The exact bounds: `1MiB` and `1TiB` accepted, `1048575B` and `1099511627777B` refused (Task 1).
- `bench join --engine duckdb --engine-memory-limit 2GiB`: the join report's DuckDB row carries `engine_memory_limit: 2147483648` (Task 2).
- `bench run -i hash-trie` with no levels flag records `keys`, while an `-i all` sweep passing `--ds-layout-levels all` still reaches only the HashTrie cell and `bench ds -i hash-trie` records `all` (Task 4).
- A harness hash arm with `--ds-layout-levels all` reaches kermit with exactly one levels flag, on both the probe path and the timed `run_bench.sh` path (Task 7).

---

## kermit (this worktree)

### Task 1: parse and resolve `--engine-memory-limit`

**Files:**
- Modify: `kermit/src/engine/mod.rs` (`Capabilities`, the `capabilities()` table, a default constant)
- Modify: `kermit/src/options.rs:1132-1232` (`EngineChoices`, `EngineChoice`, `resolve_within`) and its tests from `:1235`
- Modify: every `EngineChoice { .. }` / `EngineChoices { .. }` / `Capabilities { .. }` literal (`bench/run.rs` tests, `bench/engine.rs` `Fake`, `engine/mod.rs` `RelationNames`)

**Interfaces:**
- Produces: `pub const DUCKDB_DEFAULT_MEMORY_LIMIT: u64 = 8_000_000_000;` in `kermit::engine`; `Capabilities::memory_limited: bool` (DuckDB `true`, Nemo `false`); `EngineChoice::memory_limit: u64` (bytes, carried for every engine like `threads`); `fn parse_memory_limit(text: &str) -> Result<u64, String>` in `options.rs`, the clap `value_parser` of `EngineChoices::engine_memory_limit: Option<u64>` (`#[arg(long, value_name = "SIZE")]`).

- [ ] **Step 1: Write the failing unit tests** in `options.rs`'s `mod tests`, mirroring the `engine_threads` ones:
  - `parse_memory_limit_reads_decimal_and_binary_units`: `"8GB"` → `8_000_000_000`, `"2GiB"` → `2_147_483_648`, `"320GB"` → `320_000_000_000`, `"1048576B"` → `1_048_576`, `"1TiB"` → `1_099_511_627_776`.
  - `parse_memory_limit_refuses_what_it_cannot_read`: each of `"320gb"`, `"320 GB"`, `"GB"`, `"1.5GB"`, `"320"`, `""` is `Err` whose text contains `B, KB, MB, GB, TB, KiB, MiB, GiB, TiB`.
  - `parse_memory_limit_is_bounded_to_one_mebibyte_through_one_tebibyte`: `"1048575B"` and `"1099511627777B"` are `Err` containing `--engine-memory-limit must be between 1 MiB and 1 TiB`.
  - `engine_memory_limit_without_a_duckdb_engine_is_refused`: engines `[]` and `[Nemo]` with `Some(2_000_000_000)` → error text `--engine-memory-limit applies to --engine duckdb only`.
  - `engine_memory_limit_defaults_to_eight_gigabytes` (both engine features): a DuckDB choice without the flag has `memory_limit == DUCKDB_DEFAULT_MEMORY_LIMIT`; with `Some(320_000_000_000)` it carries that.
- [ ] **Step 2: Run them to see them fail.** `loom job run -d "options tests" -- direnv exec . cargo test -p kermit --features engine-duckdb,engine-nemo --bin kermit memory_limit` → compile errors (no `parse_memory_limit`, no field).
- [ ] **Step 3: Implement.** The constant and `memory_limited` in `engine/mod.rs` (doc: the engine takes `--engine-memory-limit`, which fills `engine_memory_limit`); the field, parser and the refusal in `resolve_within` beside the `--engine-threads` check, its names derived from `memory_limited` the way the thread check derives from `threaded`; `unwrap_or(DUCKDB_DEFAULT_MEMORY_LIMIT)`. Add the field to every literal.
- [ ] **Step 4: Run the tests to see them pass**, same command, plus `cargo test -p kermit --bin kermit options` without features (the refusal tests run there too).
- [ ] **Step 5: Commit.** `git commit -m "[KERMI-1] feat(engine): parse and resolve --engine-memory-limit" -- <files>`

### Task 2: DuckDB applies the limit and reports it

**Files:**
- Modify: `kermit/src/engine/mod.rs` (`Engine` trait), `kermit/src/engine/duckdb.rs:58-83, 386, 405-412` and its tests `:529-668`
- Modify: `kermit/src/bench/run.rs:143-152`, `kermit/src/bench/engine.rs:187-221`, `kermit/tests/engine_oracle.rs:120-125`, `kermit/tests/cli_engines.rs`
- Docs: `docs/engines/duckdb.md`, `docs/engines/nemo.md`, `USAGE.md:371`, `BENCHMARKING.md:165, 473`, `ARCHITECTURE.md:552`, `kermit/CLAUDE.md` (Engines bullet), `docs/specs/bench-report-schema.md` (catalogue row after `engine_threads` `:142`, the engine-row paragraph `:153-156`, and a no-bump row after `:356`)

**Interfaces:**
- Consumes: Task 1's `DUCKDB_DEFAULT_MEMORY_LIMIT`, `EngineChoice::memory_limit`, `Capabilities::memory_limited`.
- Produces: `DuckDbSettings::memory_limit: u64`; `Engine::memory_limit(settings: &Self::Settings) -> Option<u64>` with default body `None`, DuckDB returns `Some(settings.memory_limit)`; report axis `engine_memory_limit` (JSON number, bytes) and metadata line `engine memory limit` on DuckDB rows only.

- [ ] **Step 1: Write the failing tests.**
  - `duckdb.rs`: `a_given_memory_limit_reaches_the_connection`: settings with `memory_limit: 2 * 1024u64.pow(3)` → `setting(&loaded, "memory_limit")` starts with `"2.0"` and ends with `"GiB"`; the existing default test keeps its 7.x GiB assertion.
  - `cli_engines.rs`: `engine_memory_limit_outside_its_range_is_a_usage_error` (`probe triangle --engine duckdb --engine-memory-limit` with `1048575B`, `320gb`; non-success, empty report, stderr has the Task 1 text); `engine_memory_limit_without_a_duckdb_engine_is_a_usage_error` (`--engine nemo` and a kermit-only `run`; stderr has `applies to --engine duckdb only`); in `with_both_engines`, extend `a_sweep_beside_the_engines_writes_a_v8_report`: `duckdb["axes"]["engine_memory_limit"] == 8_000_000_000` and Nemo's is absent; add `bench_join_carries_a_given_memory_limit`: `join … --engine duckdb --engine-memory-limit 2GiB` → `2147483648` on the DuckDB row.
- [ ] **Step 2: Run them to see them fail.** `loom job run -d "engine tests" -- direnv exec . cargo test -p kermit --features engine-duckdb,engine-nemo --lib engine::duckdb` and `… --test cli_engines`.
- [ ] **Step 3: Implement.** Replace `MEMORY_LIMIT` with the settings field; the connection's `SET memory_limit` takes the byte count as `'{n}B'` (the read-back test proves DuckDB's reading; if DuckDB refuses `B`, use the largest binary unit dividing `n` exactly). `bench/run.rs` passes `choice.memory_limit`; `EngineCell::axes`/`metadata` add the axis and line when `E::memory_limit` is `Some`. Update the docs listed above; the schema row reads: `| 8 (no bump) | 2026-12-10 | DuckDB rows carry \`engine_memory_limit\` (\`--engine-memory-limit\`, bytes, default 8,000,000,000). Additive: no metric changes meaning and no existing key changes type, so \`schema_version\` stays 8. kermit-lab back-fills 8,000,000,000 on older DuckDB rows. |`
- [ ] **Step 4: Run the tests to see them pass** (same commands, plus `--test engine_oracle`).
- [ ] **Step 5: Commit.** `"[KERMI-1] feat(engine): DuckDB's memory limit is a setting, recorded on its rows"`

### Task 3: kermit-lab reads and back-fills `engine_memory_limit`

**Files:**
- Modify: `python/kermit-lab/kermit_lab/frame.py:53-62` (`_AXIS_INT_KEYS`), `python/kermit-lab/kermit_lab/defaults.py` (docstring `:1-24`, new registry, `apply_axis_defaults` `:~144-176`), `python/kermit-lab/README.md:204-206`
- Test: `python/kermit-lab/tests/test_defaults.py`, `python/kermit-lab/tests/test_engines.py`

**Interfaces:**
- Produces: `SCOPED_SYSTEM_AXIS_DEFAULTS: dict[tuple[str, str], object] = {("engine_memory_limit", "duckdb"): 8_000_000_000}`, applied after the `system` fill and before the `data_structure` early return.

- [ ] **Step 1: Failing tests.** `test_defaults.py::test_older_duckdb_rows_get_the_eight_gigabyte_limit` (a DuckDB row without the axis → `8_000_000_000`; a DuckDB row with `2147483648` keeps it; a Nemo row and a kermit row stay NA); `test_engines.py`: the fixture's DuckDB row gains `"engine_memory_limit": 8000000000` and the frame column is `Int64`, NA on Nemo.
- [ ] **Step 2: Run them to fail.** `loom job run -d "kermit-lab tests" -- direnv exec . sh -c 'cd python/kermit-lab && uv run pytest tests/test_defaults.py tests/test_engines.py -q'`
- [ ] **Step 3: Implement** the key, the registry and its branch; README line.
- [ ] **Step 4: Run them to pass**, same command.
- [ ] **Step 5: Commit.** `"[KERMI-1] feat(kermit-lab): engine_memory_limit, back-filled on older DuckDB rows"`

### Task 4: `--ds-layout-levels` defaults to `keys`; `bench ds` stays `all`

**Files:**
- Modify: `kermit/src/options.rs:437-448, 560-566` (default, docs) and its tests; `kermit/src/main.rs:952-960` (`run_bench_ds` pins `levels` to `LevelsChoice::All` after `DsChoices::resolve`, with a one-line reason)
- Modify tests: `kermit/src/execution.rs:1031, 2091`; `kermit/tests/cli_hash_trie_layout_levels.rs`
- Docs: `docs/data-structures/hash-trie.md:385-390, 429-433`, `docs/algorithms/hash-triejoin.md:40`, `ARCHITECTURE.md:359`, `docs/specs/bench-report-schema.md:281-288` and a no-bump row, `docs/claude/bench-commands.md:10` (add an `all` line), `python/kermit-lab/kermit_lab/defaults.py:41-43` (comment only; value stays `"all"`), `kermit/CLAUDE.md:30` (`bench ds` pinned), and `## Amendment 1 (2026-12-10): the CLI default flips to keys` appended to `docs/specs/2026-11-02-join-key-levels-design.md` (the pilot's evidence from the spec's "Why"; the library default stays `AllLevels`)

**Interfaces:**
- Produces: `LevelsChoice::default() == LevelsChoice::Keys`.

- [ ] **Step 1: Failing tests.** `options.rs`: `assert_eq!(DsChoices::default().levels, LevelsChoice::Keys)` beside the seek pin (`:2485`); `cli_hash_trie_layout_levels.rs`: rename `cli_bench_run_default_levels_are_all` → `cli_bench_run_default_levels_are_keys` asserting `"keys"`; switch the explicit-flag cases (`:20-24`, `:53-76`) to `all`; add `cli_bench_ds_records_all_levels` (`bench ds -i hash-trie` → `ds_layout_levels == "all"`); update the header doc `:1-4`.
- [ ] **Step 2: Run them to fail.** `loom job run -d "levels tests" -- direnv exec . cargo test -p kermit --test cli_hash_trie_layout_levels` and `cargo test -p kermit --bin kermit default`.
- [ ] **Step 3: Implement** the flip, the `bench ds` pin, the two `execution.rs` pins (`All` → `Keys`), and the docs; the schema row: `| 8 (no bump) | 2026-12-10 | The CLI's HashTrie levels default becomes \`keys\` (it was \`all\`), after the KERMI-1 pilot. Every HashTrie report records \`ds_layout_levels\` from its type, so rows from either side of the switch stay labelled and \`schema_version\` stays 8; \`bench ds\` still records \`all\`. Earlier rows without the axis keep the \`all\` back-fill, which is what they ran. |`
- [ ] **Step 4: Run them to pass**, then the whole kermit suite: `loom job run -d "kermit suite" -- direnv exec . cargo test -p kermit` (many CLI tests now run HashTrie under `keys`).
- [ ] **Step 5: Commit.** `"[KERMI-1] feat(options): --ds-layout-levels defaults to keys"`

### Task 5: kermit gates

- [ ] **Step 1:** `loom job run -d "gates: test" -- direnv exec . cargo test` → all pass.
- [ ] **Step 2:** `loom job run -d "gates: engines" -- direnv exec . cargo test -p kermit --features engine-duckdb,engine-nemo` → pass.
- [ ] **Step 3:** `loom job run -d "gates: clippy" -- direnv exec . env RUSTFLAGS=-Dwarnings cargo clippy --all-targets` and with `--features engine-duckdb,engine-nemo` → clean.
- [ ] **Step 4:** `direnv exec . cargo fmt --all -- --check`; `loom job run -d "gates: doc" -- direnv exec . env RUSTDOCFLAGS=-Dwarnings cargo doc --workspace` → clean.
- [ ] **Step 5:** `loom job run -d "gates: kermit-lab" -- direnv exec . sh -c 'cd python/kermit-lab && uv sync --group test && uv run pytest -q'` (with `KERMIT_BIN` from the step-1 build) → pass; `bash scripts/check-claude-md.sh` → pass. Fix and commit anything found as `"[KERMI-1] fix: …"`.

## Harness (`H`)

### Task 6: drop the cross-structure skip rule

**Files:** Modify `H/scripts/probe.py:213-221, 255-258`; comments in `H/scripts/prescreen.sh:19-20`, `H/scripts/select_queries.py:13, 39`; `H/README.md:260, 280-283`. Test: `H/scripts/tests/test_probes.py`.

- [ ] **Step 1: Failing test** `test_a_cell_runs_queries_another_cell_timed_out_on`: records hold a `tree` `timeout` and a `column` `skipped` row for query `q1` under the same label/bench/optimiser/arm; running `probe.main` for `hash` (with `probe.invoke` stubbed as `test_probe_defaults_to_the_benchmarks_watchdog` does) invokes it for `q1` and writes no `skipped` row.
- [ ] **Step 2: Run to fail** (the harness test command, `-k another_cell`).
- [ ] **Step 3: Implement**: remove `timed_out_elsewhere` and its emit loop; a cell skips only queries already recorded under its own key. Update the comments and README to say so.
- [ ] **Step 4: Run to pass**; **Step 5: commit** in `H`: `"[KERMI-1] probe.py: a cell skips a query only on its own record"`

### Task 7: every HashTrie cell states its levels; `ky` becomes `al`

**Files:** Modify `H/scripts/sweep.py` (`CELL_ARGS` `:131-139`, new `cell_args`, CLI subcommand, `TIER2_ARMS` `:343`, `probes()` `:456-458`), `H/scripts/probe.py:118-120`, `H/scripts/run_bench.sh:50-57, 106-108`, `H/scripts/make_plan.py:110-149`; tests `test_probes.py` (reference `:17-54`), `test_tiers.py`, `test_select.py:31`; README.

**Interfaces:**
- Produces: `HASH_LEVELS = ["--ds-layout-levels", "keys"]`; `cell_args(cell: str, flags: list[str]) -> list[str]` = `CELL_ARGS[cell]`, plus `HASH_LEVELS` when `cell == "hash"` and `"--ds-layout-levels"` is not in `flags`; `python3 scripts/sweep.py cell-args CELL [FLAG ...]` prints `shlex.join(cell_args(...))`; `ALL_LEVELS = ("hash", "al", "--ds-layout-levels all")`, guard `"all-levels"`.

- [ ] **Step 1: Failing tests:** `test_the_hash_cell_defaults_to_keys` (`cell_args("hash", [])` ends with `HASH_LEVELS`); `test_an_arms_levels_replace_the_cells` (`cell_args("hash", ["--ds-layout-levels", "all"])` holds no `--ds-layout-levels`); `test_only_the_hash_cell_carries_levels`; `test_cell_args_subcommand` (subprocess, `cell-args hash --ds-layout-levels all` prints `-i hash-trie -a hash-triejoin`); `test_run_bench_takes_its_cell_args_from_sweep` (`run_bench.sh` text has `sweep.py cell-args` and no `declare -A CELL_ARGS`); the reference and tier tables expect `al`/`all-levels` where they had `ky`/`keys`.
- [ ] **Step 2: Run to fail.**
- [ ] **Step 3: Implement**: `probe.invoke` uses `cell_args(cell, flags)`; `run_bench.sh` reads a step's cell args from `$PY scripts/sweep.py cell-args "$cell" "${extra[@]}"` into an array (its `CELL_ARGS` table goes); rename `KEYS`/`KEYS_ARMS` to `ALL_LEVELS`/`LEVELS_ARMS` in `make_plan.py`, `GUARD["al"] = "all-levels"`, `TIER2_ARMS` holds `al`; check `analyse.py` for `ky`/`keys` labels and make its arm table read `all` against the `keys` default. README: the default hash cell is `keys`, `al` the comparison, and the pilot's `keys`-guard rows now correspond to the default cell.
- [ ] **Step 4: Run to pass**; **Step 5: commit** `"[KERMI-1] every HashTrie cell states its levels: keys by default, all as the al arm"`

### Task 8: DuckDB's scale-stage limit; YouTube keeps two queries

**Files:** Modify `H/scripts/scale_probe.sh:28`, `H/scripts/stage.py` (scale branch `:232-243`), `H/scripts/sweep.py` (`YOUTUBE_QUERIES = ("triangle", "clique4")`); tests in `test_probes.py`; README.

- [ ] **Step 1: Failing tests:** `test_scale_probes_raise_duckdbs_memory_limit_only` (`scale_probe.sh` passes `--engine-memory-limit 320GB` on the `duckdb` probe line and the other four cells' loop carries no such flag); `test_youtube_stages_triangle_and_clique4` (stage the scale `sw-snap-youtube` bench from a tmp generator `benchmark.yml` with triangle, path3, cycle4, clique4 → the written YAML has exactly triangle and clique4, `expected` kept; monkeypatch the module paths as the recon noted).
- [ ] **Step 2: Run to fail.**
- [ ] **Step 3: Implement**: DuckDB gets its own `probe "$b-pre" duckdb cost-based default "--engine-memory-limit 320GB"` after the four-cell loop, with a comment giving the 320 GB reason (socket-0 memory binding, the loaded relations); stage.py filters the YouTube queries by `YOUTUBE_QUERIES` and asserts both are present.
- [ ] **Step 4: Run to pass**; **Step 5: commit** `"[KERMI-1] scale stages: DuckDB at 320GB, YouTube triangle and clique4"`

### Task 9: `PAPER_THREADS = 16`; caches in the run dir

**Files:** Modify `H/scripts/sweep.py:108`, `H/scripts/lib.sh`, `H/scripts/gen_scale.sh:28`, `H/scripts/build.sh:22`; README `:62-70, 209, 296-321`; tests `test_probes.py` or a new `test_env.py`.

- [ ] **Step 1: Failing tests:** `test_the_paper_config_builds_on_sixteen_threads` (`PAPER[0] == "pp16"`, `PAPER_BUILD` holds `presized:16`); `test_every_uv_and_cargo_call_keeps_its_cache_in_the_run_dir` (`lib.sh` and `gen_scale.sh` export `UV_CACHE_DIR="$W/cache/uv"`; `build.sh` exports `CARGO_HOME="$W/cache/cargo"` and seeds it from `$HOME/.cargo`).
- [ ] **Step 2: Run to fail.**
- [ ] **Step 3: Implement**: the constant; the exports; in `build.sh`, before the build, copy `$HOME/.cargo/registry` and `$HOME/.cargo/git` (each only if present) into an empty `$CARGO_HOME`. README: pp16 runs on placement `all`, the `paper8*` → `paper16*` row rename for the tier gate, and the caches.
- [ ] **Step 4: Run to pass**; **Step 5: commit** `"[KERMI-1] the paper config on 16 threads; uv and cargo caches inside the run dir"`

### Task 10: estimate a materialize the probe skipped but the sweep will run

**Files:** Modify `H/scripts/sweep.py:258-292` (`query_seconds`, docstring); test `H/scripts/tests/test_query_seconds.py`.

**Interfaces:**
- Produces: `skipped_materialize_bytes(rec: dict) -> int | None` reads `rec["materialize_note"]` of the form `skipped: {bytes} bytes over {limit}` (kermit `bench/run.rs:568`).

- [ ] **Step 1: Failing tests:** a `materialize` estimate for a record with `materialize_s: None`, `count_s: 10.0`, `materialize_note: "skipped: 8000000000 bytes over 4294967296"` adds the M term with `M = 20.0` (8 GB fits under `MATERIALIZE_MAX_BYTES`, 64 GiB); with note `"skipped: 100000000000 bytes over 68719476736"` it adds nothing; a record with no note and no M adds nothing.
- [ ] **Step 2: Run to fail.**
- [ ] **Step 3: Implement**: when `m is None` and the note's bytes are at most `MATERIALIZE_MAX_BYTES`, `m = 2 * t`; docstring says why (the pilot: materialize 1.1-1.3x count, about 2x on H2O and Oxford).
- [ ] **Step 4: Run to pass**; **Step 5: commit** `"[KERMI-1] query_seconds: estimate a materialize the probe's limit skipped"`

### Task 11: harness suite and review

- [ ] **Step 1:** the full harness test command → all pass; `bash -n` on every edited `.sh`.
- [ ] **Step 2:** `git -C H log --oneline` shows Tasks 6-10; `git -C H grep -n -i "<the node's hostname>"` finds nothing.
- [ ] **Step 3:** One fresh reviewer (`superpowers:code-reviewer`) over both diffs (kermit `master..HEAD`, harness `9f304e0..HEAD`) against the spec; fix what it finds.
