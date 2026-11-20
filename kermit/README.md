# kermit

Top-level crate of the Kermit workspace. Ships two things:

- a small **library** surface re-exporting the most useful types from [`kermit-algos`](../kermit-algos) and [`kermit-ds`](../kermit-ds), plus the [`db`](src/db.rs) join entry points that bridge a parsed Datalog query to a relation store.
- the **`kermit` CLI** — a `clap`-based binary with two top-level subcommands (`join` and `bench`), backed by [Criterion](https://github.com/bheisler/criterion.rs) for benchmark execution.

See the workspace [`README.md`](../README.md) for a broader introduction and the [`ARCHITECTURE.md`](../ARCHITECTURE.md) for the design rationale.

## Library surface

- [`db::Catalog`](src/db/catalog.rs) — the loaded relations as flat `Tuples` plus the planner statistics gathered when it is built; no index structure is built at load. A join then runs three steps over it: [`db::prepare`](src/db/lifecycle.rs) (validate, plan and name the indexes the plan reads; untimed), [`db::build`](src/db/lifecycle.rs) (build one index per `IndexSpec`, each copied once from a filtered `TupleView` of the flat data, so a constant or a repeated variable filters rows while the index is built; timed as the `build` metric) and [`db::execute`](src/db/lifecycle.rs) (the join; timed as `iteration`).
- [`db::lftj_join_for_each`](src/db.rs) — sorted-family join over a `Catalog`, generic in the algorithm and in the `TrieIterable` index structure; runs `prepare`, `build` and `execute`, and passes each result tuple to a sink without materialising the result. [`db::lftj_join`](src/db.rs) collects it as a relation: the `RelationHeader` that `Prepared::answer_header` names and the rows in one flat `Tuples` batch, the pair a `Catalog` is built from.
- [`db::hash_join_for_each`](src/db.rs) — hash-family join over a `Catalog` under `HashTriejoin`, streaming the same way. [`db::hash_join`](src/db.rs) collects it the same way.
- [`db::binary_join_for_each`](src/db.rs) — keyed-family join over a `Catalog` under `BinaryHashJoin`, for a `KeyedIterable` structure such as `HashIndex`, streaming the same way; the query is prepared under `TrieLevels::ProbeKeys`, which puts the executed body in join order. [`db::binary_join`](src/db.rs) collects it the same way.
- Every entry point projects each row to the query head and returns `Result<_, db::JoinError>` instead of panicking on a query that cannot run; [`db::validate_query`](src/db/validation.rs) runs the same checks without joining, e.g. against relation headers before anything is read into the catalog.
- [`compute_join`](src/lib.rs) — helper that builds a `Catalog` from raw tuple vectors and runs a join end-to-end, returning the rows as one flat `Tuples` batch.
- [`engine`](src/engine/mod.rs) — external engines (DuckDB, Nemo) that run a join on a prepared query: the `Engine` trait, the shared SQL translator, and one module per engine behind the off-by-default cargo features `engine-duckdb` and `engine-nemo`. The binary's `--engine` flag wraps each as a benchmark cell.
- `algos::LeapfrogTriejoin` and `ds::{RelationFileExt, TreeTrie}` re-exports for downstream consumers.

## CLI

### Run a join

```sh
kermit join \
  --relations edge.csv \
  --query query.dl \
  --algorithm leapfrog-triejoin \
  --indexstructure tree-trie
```

Writes result tuples as CSV to stdout (or `--output` if given). Every valid cell runs from `kermit join`: `tree-trie` / `column-trie` with `leapfrog-triejoin`, `hash-trie` with `hash-triejoin`, and `hash-index` with `binary-hash-join`.

### Benchmarks

All benchmarking is driven through `kermit bench`:

- `kermit bench join ...` — Criterion-time a single join query.
- `kermit bench ds ...` — measure build, iteration, and heap-space for a specific index structure against a single relation file.
- `kermit bench run <NAME> ...` — run one of the YAML-declared benchmarks from [`benchmarks/`](../benchmarks).
- `kermit bench gen watdiv --scale N --tag STR ...` — synthesize a fresh WatDiv dataset and stress queries on the fly via the vendored generator.
- `kermit bench gen lubm --scale N --tag STR ...` — synthesize a fresh LUBM dataset on the fly (requires JDK 8 on `PATH` for the vendored UBA jar).
- `kermit bench list` — print available benchmark names.
- `kermit bench fetch [NAME]` — pre-download the data files for a benchmark.
- `kermit bench clean [NAME]` — remove cached data files.

Every `kermit bench` invocation also writes a machine-readable JSON report. By default it lands at `bench-runs/<kind>-<unix-millis>.json` (with `<kind>` one of `join`/`ds`/`run`); pass `--report-json <PATH>` on the `bench` subcommand to override. The on-disk layout is documented in [`../docs/specs/bench-report-schema.md`](../docs/specs/bench-report-schema.md), and the source of truth for the schema is [`src/bench_report.rs`](src/bench_report.rs).

On Linux the benchmark cache lives at `~/.cache/kermit/benchmarks/`.

Full help: `kermit --help`, or `kermit bench <subcommand> --help`. Deeper recipes live in [`../USAGE.md`](../USAGE.md).

## Generated-benchmark kinds

`src/kinds/` is the kind layer of the generated benchmarks (spec `docs/specs/2026-11-10-generated-benchmark-recipe-design.md`). The `BenchmarkKind` trait (`KIND`, `Spec`, `Tools`, `Ready`, `bench_name`, `preflight`, `generate`) has one impl per kind (`H2o`, `Snap`, `Job`, `Lsqb`, `Rmat`, `Lubm`, `Watdiv`, `WatdivBasic`, one file each, `watdiv.rs` holding both WatDiv ones). Two generic drivers run it: `bench::gen::gen::<K>` for `bench gen` and `materialize::regenerate::<K>` for `bench run`'s regeneration. Tool lookup is a type per kind (`NoTools`, `WatdivTools`, `LubmTools`, `LsqbTools`: a flag with an environment fallback). Each kind's spec struct (`WatdivSpec`, `WatdivBasicSpec`, `LubmSpec`, `SnapSpec`, `H2oSpec`, `JobSpec`, `LsqbSpec`, `RmatSpec`, wrapped by `GeneratorSpec` in `kermit-bench`) is both its YAML block and its `bench gen` flag set.

## Adding an index structure or algorithm

The full recipes are [`docs/claude/add-index-structure.md`](../docs/claude/add-index-structure.md) and [`docs/claude/add-join-algorithm.md`](../docs/claude/add-join-algorithm.md). In outline:

- **New data structure** — add the type in [`kermit-ds`](../kermit-ds), extend `IndexStructure`, and add its cell to `Execution::for_pair` in `src/execution.rs` and its arms in `dispatch_run_bench` / `dispatch_ds_bench` (`src/bench/{run,ds}.rs`).
- **New join algorithm** — add the type in [`kermit-algos`](../kermit-algos), extend `JoinAlgorithm`, and add its cell to `Execution::for_pair` in `src/execution.rs` (the compiler then flags every dispatch `match` to extend).
