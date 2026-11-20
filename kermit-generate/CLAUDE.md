# kermit-generate

The non-RDF benchmark generators (`h2o`, `snap`, `job`, `lsqb`, `rmat`) and the layer they share: `Generator`, `RelationSink`, `run`, `GeneratedMeta`, `output_dir`. `README.md` maps the modules; `ARCHITECTURE.md` ("Non-RDF Generators") and each kind's `docs/benchmarks/<KIND>.md` describe them. To add a kind, use the `add-benchmark` skill. This file holds the rules.

## Rules

- **A generator that writes its relations itself lives here, never in `kermit-rdf`**, because writing relations needs `kermit-ds`'s `ParquetWriter`, which `kermit-rdf` must not take. It implements `kermit_generate::Generator`, not `kermit_rdf::generator::Generator` (which drives external RDF tools and partitions their N-Triples).
- **A generator's runtime dependencies (`flate2`, `sqlparser`, …) go in this crate's `Cargo.toml`**, never in `kermit`'s `[dependencies]`; a `kermit` test that builds its fixture with one may take it as a dev-dependency.
- **A generator's output is a pure function of its spec**: no clock, thread order or hash-map order; random numbers from the in-repo `rng`; downloads pinned by digest (`kermit_bench::cache::download_verified`).
- **Every `expected` comes from code that shares nothing with the joins** (an oracle, a bitmap, an independent system, a published count), never from kermit's own output.
- **`run` is the cache contract**: it deletes any old `meta.json`, checks the extras and the queries, writes each relation as `<name>.parquet.part` renamed on `finish`, writes `benchmark.yml` (`file://` URLs and each relation's sha256), and writes `meta.json` last as the commit marker. It rejects `Extras` keys that collide with `GeneratedMeta`'s common fields (`serde(flatten)` would let them through), and `RelationSink` takes only names matching `[a-z][a-z0-9_]*`.
- **A change that alters a generator's output under a fixed spec bumps `META_SCHEMA_VERSION` and adds a floor for the kind to `OUTDATED_BEFORE`** (both in `kermit-rdf/src/generator.rs`), so old caches show as `stale` instead of passing as hits. Golden digests (H2O's, R-MAT's `the_reference_plan_matches_its_golden_digests`) follow the same rule: if they must change, bump and add the floor.

## H2O

- **Random numbers are in-repo, one stream per step.** `src/rng.rs` (crate-private, shared with R-MAT) is SplitMix64 with Lemire bounded draws and Fisher–Yates, because `rand`'s `StdRng` and its sampling algorithms are not value-stable across versions; never draw a generator's data from `rand`. Every (column, step) pair (`id1`/`id2`/`id3` × `Pool`/`Pad`/`LeftShuffle`/`RightShuffle`, `src/h2o/rng.rs`) has its own stream, seeded by SplitMix64's output function applied to `seed << 32 | (column × 4 + step)`, so a relation depends only on `(plan, seed, order)`, never on generation order; renumbering a column or a step is an output change.
- `tests/h2o.rs`'s golden digests pin each relation's data (not its file bytes) for the 2,000 / 20 / 200 plan at seed 108 in both orders.
- **The spec's floor is `scale >= 10000000` (`H2O_MIN_SCALE`)**: below it `small` has no left-only or right-only key.
- **The three queries read per-query projections of `x` (`x_id1`, `x_id2`, `x_id3`)**, because a `_` is still a trie level, and each carries `id3`, unique per row, so no relation holds a duplicate and HashTrie's multiset count equals the sorted tries'.

## JOB

- **JOB shells out to DuckDB** (`KERMIT_DUCKDB_BIN`, else `duckdb` on `PATH`; the dev shell provides it, CI has none, so the DuckDB-gated tests skip there). Every template reads one shared raw cache, `~/.cache/kermit/imdb/`, which `job::raw::ensure` builds once from the 114 pinned query files (`gregrahn/join-order-benchmark@a396036`) and the 1.26 GB IMDb dump, each through `download_verified` against `src/job/pins.rs`. The query repository has no licence: never commit its text.
- **`ensure` never deletes anything**: before any download it refuses a cache built from other pins (naming the field and both values), an `imdb` directory without `provenance.json`, or an unreadable one, each naming the directory to delete by hand. `bench clean --all` leaves the raw cache, which sits beside `benchmarks/`.
- **`spec_hash` covers only `template`**, so a pin change, or any change to the translator's or filter stage's output, bumps `META_SCHEMA_VERSION` and adds a `job` floor.
- **Each relation is a DuckDB `COPY (SELECT … ORDER BY id) TO '/dev/stdout'`** streamed into a `RelationWriter` in 65,536-row batches. `ORDER BY id` is load-bearing: DuckDB's parallel scan promises no order, and build cost and byte-identical regeneration depend on one.
- **Every DuckDB call spills into its own `duckdb.tmp/<pid>-<seq>`**: DuckDB deletes every spill file in its directory on exit, so a shared one corrupts a concurrent call.
- **Translation**: an alias's relation is its join columns in variable order, then its `id` carried as `_` unless `id` is itself a join column (so sets and multisets agree on `expected`); a query's variables are ordered by first appearance among its join conditions. `expected` is DuckDB's `COUNT(*)` of the original query with every identifier double-quoted (DuckDB reserves `at`, JOB's alias in 15a–15d).
- `kermit/tests/job_translate.rs` fetches the 114 pinned files at test time (CI too) and skips only when its first fetch cannot connect; a digest mismatch fails it. The 33 templates give 465 relation files. See `docs/benchmarks/JOB.md`.
