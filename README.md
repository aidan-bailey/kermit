# Kermit &emsp; [![Build Status]][actions] [![dependency status](https://deps.rs/repo/github/aidan-bailey/kermit/status.svg)](https://deps.rs/repo/github/aidan-bailey/kermit)

[Build Status]: https://img.shields.io/github/actions/workflow/status/aidan-bailey/kermit/build.yml?branch=master
[actions]: https://github.com/aidan-bailey/kermit/actions?query=branch%3Amaster

*Kermit* is a library containing data structures, iterators and algorithms related to [relational algebra](https://en.wikipedia.org/wiki/Relational_algebra), primarily for the purpose of research and benchmarking. It is currently in early stages of development and as such all builds and releases should be considered unstable.

It is being written primarily to provide a platform for my Masters thesis.
The scope of which (preliminarily) encompassing benchmarking the [Leapfrog Triejoin algorithm](https://arxiv.org/abs/1210.0481) over a variety of data structures.
I intend to design Kermit in an easily-extensible way, allowing for the possibility of benchmarking other algorithms and datastructures in the future.

Rust was chosen as the project language for two main reasons:
1. The [Knowledge-Based Systems group](https://iccl.inf.tu-dresden.de/web/Wissensbasierte_Systeme/en) at [TU Dresden](https://tu-dresden.de/) is developing a new Rust-based rule engine [Nemo](https://github.com/knowsys/nemo), which I'm hoping the knowledge and implementions developed during this Masters will prove useful for. I strongly recommend checking Nemo out. Not only is it a very promising project, it is one of most beautiful, pedantically managed repositories I've come across.
2. I wanted an excuse to write Rust with actual purpose.

My objective is to write entirely safe, stable, and hopefully idiomatic Rust the whole way through. I am very interested in how much one can maintain readibility (and sanity) while striving to achieve this.

## Usage

Given a relation stored as a CSV file (`edge.csv`):

```csv
src,dst
1,2
2,3
3,4
1,3
```

And a Datalog query file (`query.dl`):

```prolog
path(X, Y, Z) :- edge(X, Y), edge(Y, Z).
```

Run a join with the `kermit` CLI:

```sh
kermit join \
  --relations edge.csv \
  --query query.dl \
  --algorithm leapfrog-triejoin \
  --indexstructure tree-trie
```

Output (CSV to stdout):

```
1,2,3
1,3,4
2,3,4
```

Use `--output results.csv` to write to a file instead. Multiple relation files can be provided by repeating the `--relations` flag. `kermit join` accepts every valid cell: `tree-trie` / `column-trie` with `leapfrog-triejoin`, `hash-trie` with `hash-triejoin` (optionally `--ds-layout-hasher fxhash`), and `hash-index` with `binary-hash-join` (a left-deep pipelined binary hash join, the baseline for what worst-case optimal joins buy; `--ds-layout-hasher` is its only `--ds-*` flag); an incompatible pair is a usage error.

An optional `--optimiser <lexicographic|cardinality|cost-based>` flag picks the query optimiser that plans the join's variable ordering (default: `lexicographic`, which plans the canonical order, head variables first and then the body-only ones; `cardinality` binds variables from the smallest relations first; `cost-based` minimises an estimated cost from per-column distinct counts). See [`docs/optimisers/`](docs/optimisers/).

## Benchmarking

All benchmarking is driven through the CLI. Each `bench` subcommand wraps Criterion and writes its raw measurement JSON to `target/criterion/`.

### Named benchmarks (`bench run`)

Run benchmarks declared in `benchmarks/*.yml`. Each YAML defines one or more named queries and the relations they need. Some benchmarks are *declarative generators* (e.g. `watdiv-basic`, `lubm-reference`) — instead of pointing at downloadable files they declare a `generator:` block and `bench run` materialises the data on first invocation.

```sh
kermit bench run triangle \
  --indexstructure tree-trie \
  --algorithm leapfrog-triejoin

# Sweep every benchmark over every compatible (index, algorithm) cell.
# Only four pairings are valid — (tree-trie|column-trie, leapfrog-triejoin),
# (hash-trie, hash-triejoin) and (hash-index, binary-hash-join) — and `all`
# on either side skips the incompatible ones, announcing each skip on stderr.
kermit bench run --all -i all -a all
```

Useful flags:
- `--query <NAME>` — run a single named query from the benchmark (default: all queries).
- `--all` — run every benchmark in `benchmarks/`.
- `-i <ds>` / `-a <algo>` — pick the index structure / join algorithm. Only the four compatible pairings above are supported; `all` on either side expands to the valid cells and skips the rest, while naming a single incompatible pair is a usage error.
- `--metrics build iteration space` — pick which metrics to measure (default: all three), per query: `build` times constructing the indexes the query's plan reads (each one a relation filtered by the query's constants and repeated variables and copied once, in the plan's column order), `iteration` times the join over indexes built once, and `space` is those indexes' heap bytes. Relations are read once per benchmark, untimed, and no structure is built until a query asks for it. The opt-in `end-to-end` metric times one build plus K query executions per Criterion sample (`T = build + K × query`); it is never in the default set. The opt-in `materialize` metric times the join collecting every full assignment, sorted and counted distinct; it is not in the default set either. `--engine duckdb,nemo` adds DuckDB and Nemo cells beside the kermit cells (cargo features `engine-duckdb` and `engine-nemo`, off by default; see `BENCHMARKING.md`).
- `--queries-per-build <K>` — K for the `end-to-end` metric (default 1); recorded in the report's `queries_per_build` axis. Ignored by other metrics.
- `--optimiser <lexicographic|cardinality|cost-based>` — pick the query optimiser planning each join's variable ordering (default: `lexicographic`). The choice is recorded in the JSON report's `optimiser` axis, making optimiser comparisons a third benchmark dimension alongside `-i`/`-a`.
- `--join-order <derived|cost-based>` — pick the join-order optimiser of the binary hash join, the `hash-index` cell (default: follows `--optimiser`, `cost-based` for `cost-based` and `derived` otherwise). Only that cell has a join order, so naming the flag for any other `-i`, or for an `-a` that leaves no `hash-index` cell, is a usage error. The choice is recorded in the `join_order` axis of a `hash-index` report, and leads that cell's Criterion group.
- `--force` — regenerate a declarative-generator benchmark when its cached `meta.json` no longer matches the YAML's `spec_hash` (otherwise drift is a hard error).

Available benchmarks include `triangle`, the `oxford-uniform-s{1..6}` / `oxford-zipf-s{1..6}` Oxford DSI suites, and the `watdiv-stress-{100,1000}-{warmup,test-1..5}` WatDiv suites. Run `kermit bench list` for the full set.

### Generate fresh benchmarks

For ad-hoc data outside the committed YAMLs, `bench gen` drives the generators directly:

```sh
kermit bench gen watdiv --scale 10 --tag dev   # → watdiv-stress-10-dev
kermit bench gen watdiv-basic --scale 10 --tag dev   # → watdiv-basic-10-dev (the 20 fixed Basic Testing templates)
kermit bench gen lubm   --scale 1  --tag dev   # → lubm-1-dev (JDK 8 required)
kermit bench gen snap   --graph com-amazon --tag dev   # → snap-com-amazon-dev (downloads a 4.5 MB .gz, SHA-256 checked)
kermit bench gen h2o    --scale 10000000 --tag dev   # → h2o-10000000-dev (N = 1e7 is the floor; nothing is downloaded)
kermit bench gen job    --template 6 --tag dev   # → job-6-dev (JOB template 6; needs DuckDB, downloads the 1.26 GB IMDb dump on first use)
kermit bench gen lsqb   --scale 0.1 --tag dev   # → lsqb-sf0.1-dev (downloads a 4.0 MB .tar.zst, SHA-256 checked; --scale example downloads nothing)
kermit bench gen rmat   --scale 16 --tag dev   # → rmat-16-dev (a synthetic R-MAT graph; nothing is downloaded)
```

Each writes into `~/.cache/kermit/benchmarks/<name>/` and become discoverable to `bench run/list`. WatDiv uses the committed vendored binary at `kermit-rdf/vendor/watdiv/bin/Release/watdiv`; LUBM requires JDK 8 on PATH for the vendored jar; SNAP downloads a digest-pinned `.gz` from snap.stanford.edu and needs no external tool; H2O draws its data from a seeded generator in the repo and needs neither a download nor a tool; JOB needs DuckDB (`KERMIT_DUCKDB_BIN` or `duckdb` on PATH) and builds a shared IMDb cache once from a digest-pinned download; LSQB downloads a digest-pinned LDBC archive (its `example` scale factor is vendored); R-MAT draws its graph from a seeded generator in the repo likewise. See [`docs/benchmarks/WATDIV.md`](docs/benchmarks/WATDIV.md), [`docs/benchmarks/LUBM.md`](docs/benchmarks/LUBM.md), [`docs/benchmarks/SNAP.md`](docs/benchmarks/SNAP.md), [`docs/benchmarks/H2O.md`](docs/benchmarks/H2O.md), [`docs/benchmarks/JOB.md`](docs/benchmarks/JOB.md), [`docs/benchmarks/LSQB.md`](docs/benchmarks/LSQB.md), [`docs/benchmarks/RMAT.md`](docs/benchmarks/RMAT.md), and [`USAGE.md`](USAGE.md) for full flag listings.

### Manage benchmark cache

```sh
kermit bench list                # list all benchmarks (and which are cached)
kermit bench fetch [<NAME>]      # download a benchmark's data files (default: all) and verify any declared `sha256` digests
kermit bench clean [<NAME>]      # remove cached data files (default: all)
```

Data is cached in `~/.cache/kermit/benchmarks/` on Linux.

### Data structure benchmark (`bench ds`)

Benchmark a specific data structure against a single relation file:

```sh
kermit bench ds \
  --relation data.csv \
  --indexstructure tree-trie \
  --metrics build iteration space
```

`--metrics` defaults to `build iteration space`; the opt-in `end-to-end` metric (with `--queries-per-build <K>`) times one build plus K full-trie iterations per Criterion sample. (`bench ds` has no join, so it rejects the `materialize` metric.)

### Join benchmark (`bench join`)

Benchmark a join on data files (the relations are read once, untimed; each query then builds, and times, only the indexes its plan reads):

```sh
kermit bench join \
  --relations edge.csv \
  --query query.dl \
  --algorithm leapfrog-triejoin \
  --indexstructure tree-trie
```

Supported cells (for `bench join`): `tree-trie` / `column-trie` via `leapfrog-triejoin`, `hash-trie` via `hash-triejoin`, and `hash-index` via `binary-hash-join`. Supported metrics (on `bench run`; `bench ds` takes all but `materialize`): `build`, `iteration`, `space`, plus the opt-in `end-to-end` and `materialize`.

### JSON reports for tooling

Every `bench` invocation writes a machine-readable JSON summary alongside the human-readable stderr output and Criterion's per-function artefacts. The default path is `bench-runs/<kind>-<unix-millis>.json` (the directory is auto-created and gitignored at the workspace root). Pass `--report-json <PATH>` to override.

```sh
kermit bench run triangle -i tree-trie -a leapfrog-triejoin
# → writes bench-runs/run-1714828215123.json (timestamp varies)

kermit bench --report-json /tmp/triangle.json \
  run triangle -i tree-trie -a leapfrog-triejoin
# → writes /tmp/triangle.json
```

The schema (currently v5) is documented in `docs/specs/bench-report-schema.md`.

## Analysis and plotting

Criterion's auto-generated SVG/HTML output is disabled. Benchmark results are explored through [`python/kermit-lab/`](python/kermit-lab/), a [uv](https://docs.astral.sh/uv/)-managed notebook-first analysis library that loads `--report-json` output plus Criterion's per-function JSON into pandas DataFrames. Seven plot shapes return inline `matplotlib` Figures; pivot/comparison/stats helpers ship alongside. The CLI is preserved as a thin wrapper. Start with [`python/kermit-lab/notebooks/00_full_timeline.ipynb`](python/kermit-lab/notebooks/00_full_timeline.ipynb) for an end-to-end walkthrough that generates its own data, runs the bench sweep, and produces inline plots.

```sh
# one-time install
cd python/kermit-lab && uv sync

# notebook workflow (preferred)
uv run --with jupyter jupyter lab notebooks/

# CLI shortcut for headless renders
uv run kermit-lab render-all ../../bench-runs/*.json --out-dir ../../plots/
```

See [`python/kermit-lab/README.md`](python/kermit-lab/README.md) for the public Python API (`load`, `summary`, `compare`, `bootstrap_ratio_ci`, `mannwhitney_u`) and CLI subcommands (`plot`, `scaling`, `bar-time`, `bar-space`, `tradeoff`, `dist`, `bar-queries`, `ablation`, `render-all`).

## Contributing

Thanks for taking an interest! Perhaps after I've finished my thesis.

## License

This repository, as is customary with Rust projects, is duel-licensed under the [MIT](https://github.com/aidan-bailey/kermit/blob/master/LICENSE-MIT.txt) and [Apache-V2](https://github.com/aidan-bailey/kermit/blob/master/LICENSE-APACHE.txt) licenses.

