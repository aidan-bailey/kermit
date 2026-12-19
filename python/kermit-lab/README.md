# kermit-lab

Notebook-first analysis of `kermit bench --report-json` output and the
Criterion JSON artefacts it points at. Pandas DataFrames are the primary
surface; a general `kl.plot(...)` engine plus named presets return
`matplotlib.figure.Figure` for inline display; pivot/comparison/stats helpers
are shipped. The CLI is preserved as a thin wrapper for headless thesis builds.

## Install

This project is managed with [uv](https://docs.astral.sh/uv/). From this
directory:

```bash
uv sync --group test     # creates .venv, installs deps + test extras
uv run kermit-lab --help
```

`uv sync` is deterministic — `uv.lock` is committed, so every contributor
gets identical resolved versions. Activate the venv with
`source .venv/bin/activate` if you prefer a shell over `uv run`.

On NixOS, run install and subsequent `kermit-lab` invocations from inside
`nix develop` — the dev shell exports an `LD_LIBRARY_PATH` covering
`libstdc++.so.6` / `libz.so.1` so numpy's C extensions load. Outside the dev
shell, set `LD_LIBRARY_PATH=/run/current-system/sw/share/nix-ld/lib` manually.

## Public API

```python
import kermit_lab as kl

df = kl.load("bench-runs/*.json")          # tidy summary frame (incl. ds_*/algo_* axes)
samples = kl.load_samples("bench-runs/*.json")

# General engine — bind any axis to any channel:
kl.plot(df, kind="bar", x="ds_config_singleton_pruning",
        y="time", colour="data_structure", facet="query", out="ablation.pdf")

# Presets (configurations of kl.plot):
kl.scaling(df)            # line: time vs tuples, colour=DS, style=algo
kl.bar_time(df, query="triangle")
kl.bar_space(df)
kl.tradeoff(df)
kl.dist(df, samples=samples)
kl.bar_queries(df, ds=["TreeTrie"])
kl.ablation(df, axis="ds_layout_hasher")   # time vs an optimization axis
kl.plot(df, kind="bar", x="data_structure", y="time",
        phase="build", estimator="single")      # bench probe's single runs
```

Optimization axes (`ds_layout_*`, `ds_config_*`, `ds_build_mode`) are loaded as
columns automatically; `kl.discover_opt_columns(df)` lists them.

## Notebook usage

```python
import kermit_lab as kl

kl.apply_style()  # once per notebook session
df = kl.load("bench-runs/*.json", criterion_root="target/criterion")

# General engine: bind any DataFrame column to any visual channel
fig = kl.plot(df, kind="line", x="tuples", y="time",
              colour="data_structure", style="algorithm", logx=True, logy=True)

# Presets are named configurations of kl.plot
fig = kl.scaling(df)
fig = kl.bar_queries(df, ds=["TreeTrie", "ColumnTrie"])

# Ablation: compare time across an optimization axis value
fig = kl.ablation(df, axis="ds_layout_hasher")

# Slice + pivot
kl.summary(df[df.phase == "iteration"], rows="data_structure", cols="tuples")

# Pairwise speedup with deterministic envelope
kl.compare(df, baseline="TreeTrie", target="ColumnTrie")

# Bootstrap CI on raw samples
samples = kl.load_samples("bench-runs/*.json", "target/criterion")
lo, hi = kl.bootstrap_ratio_ci(a, b, rng=42)
```

Eight worked examples ship in [`notebooks/`](notebooks/):

- `00_full_timeline.ipynb` — generate a LUBM-1 dataset, run the bench sweep, then load and plot. **Start here.**
- `01_quick_start.ipynb` — load a DataFrame and plot inline.
- `02_scaling.ipynb` — scaling plot + pivot of mean times by DS × scale.
- `03_compare_ds.ipynb` — `compare()` envelope + `bootstrap_ratio_ci()`.
- `04_watdiv_queries.ipynb` — multi-query bars across WatDiv stress runs.
- `05_distributions.ipynb` — violin plot from samples + Mann-Whitney U test.
- `06_ablation.ipynb` — plotting optimization axes (`ds_layout_*`/`ds_config_*`/`ds_build_mode`).
- `07_lubm_reference_comparison.ipynb` — reference end-to-end comparison of all three index structures on LUBM(1, 0).

## CLI workflow

1. Run `kermit bench …` one or more times, varying `(data_structure,
   algorithm, dataset)`. Pass `--report-json bench-runs/<name>.json` to each
   invocation. `bench-runs/` is gitignored at the workspace root.
2. Run `uv run kermit-lab <subcommand> bench-runs/*.json --out <path>`.

The reports point at `target/criterion/<group>/<dir>/{base,new}/...` artefacts
written by the same invocation. Don't `cargo clean` between bench runs and
plot generation.

```
kermit-lab plot        <report.json>... --kind {bar,line,scatter,violin} --out PATH ...
kermit-lab scaling     <report.json>... --out PATH
kermit-lab bar-time    <report.json>... --query QUERY --out PATH ...
kermit-lab bar-space   <report.json>... --out PATH ...
kermit-lab tradeoff    <report.json>... --out PATH ...
kermit-lab dist        <report.json>... --out PATH ...
kermit-lab bar-queries <report.json>... --ds DS --algo ALGO --out PATH ...
kermit-lab ablation    <report.json>... --axis COLUMN --out PATH ...
kermit-lab speedup     <report.json>... [--phase {build,insertion,copies,iteration,end_to_end}] --out PATH
kermit-lab render-all  <report.json>... --out-dir DIR [--format ...]
```

| Subcommand    | Shape                                          | Required axes in input set |
|---------------|------------------------------------------------|----------------------------|
| `plot`        | general engine: any kind, any axis bound to any channel | depends on `--kind`, `--x`, `--colour` etc. |
| `scaling`     | log-log line plot of time vs `tuples`          | ≥2 distinct `tuples` values |
| `bar-time`    | bar+CI for time across `(DS, algo)` for one query | `query` matches `--query` |
| `bar-space`   | bar of `heap_size_bytes()` across DS           | space metric measurements |
| `tradeoff`    | space-vs-time scatter, log-x linear-y          | both time and space metrics |
| `dist`        | violin / box of per-iter samples               | `sample.json` per group |
| `bar-queries` | bar across `query` for one `(DS, algo)`        | `--ds`, `--algo` matches |
| `ablation`    | bar of time vs an optimization axis            | `--axis` column present in frame |
| `speedup`     | build speedup over each structure's default single-threaded build (TreeTrie `serial`, ColumnTrie and HashTrie `bulk`) vs `threads` (log2 axes, ideal dashed); prints the speedup, efficiency and Karp–Flatt table | that baseline's and `parallel:N` / `presized:N` `ds_build_mode` rows of one case on `--phase` |

`render-all` emits every shape for which the input set has sufficient axes,
including one ablation figure per optimization axis (`ds_layout_*`,
`ds_config_*`, `ds_build_mode`) that carries ≥2 distinct values. Rows without
an axis belong to structures that do not have it and are left out of its
figure. An axis whose effect is confined to some phases is drawn only for them
(`AXIS_PHASES` in `kermit_lab/presets.py`): `ds_layout_seek` for `iteration` and
`end_to_end` (every seek strategy builds the same trie). `ds_build_mode` is drawn
for every phase: a build mode builds the same contents and capacities but may
place keys and allocations elsewhere, so it can move `iteration` too (the
optimization standard's Amendment 2). On any other phase its figure is skipped. The
CLI's `--phase` offers every time phase a report records: `build` (v5; `speedup`'s
default), `insertion` and `copies` (v4 and earlier), `iteration` (the default of
the other shapes) and `end_to_end`. Shapes that lack the necessary
axes are skipped with an info-level log message rather than erroring. Each
figure is closed once it is saved, so a large sweep does not accumulate open
figures.

## Contract test

`tests/test_contract.py` runs the real `kermit` binary and loads its output.
It is skipped unless `KERMIT_BIN` points at a built binary:

    cargo build -p kermit
    KERMIT_BIN=$PWD/target/debug/kermit uv run --project python/kermit-lab pytest

CI runs it on every pull request.

## Style

- Wong / Okabe-Ito 8-colour palette (colour-blind safe). See
  `kermit_lab/axis_mapping.py`.
- `data_structure` → colour; `algorithm` → linestyle (`scaling`, `dist`) /
  marker shape (`bar-time`, `tradeoff`, `bar-queries`).
- Default output format is **PDF** (vector, LaTeX-compatible). Override per
  invocation with `--format {pdf,png,svg,pgf}`.
- PGF is supported but never tested in CI (would require LaTeX on PATH);
  rendering PGF requires `xelatex` or `lualatex`.

## Schema

`kermit-lab` parses `BenchReport` JSON up to v6 (see
`docs/specs/bench-report-schema.md`). The loader refuses to parse unknown
major versions. It also refuses to mix reports from both sides of v3, of v4,
or of v5 in one load: at v3 `iteration` and `end_to_end` changed meaning, at
v4 `insertion`, `copies`, `end_to_end`, HashTrie's `space` and
lazy-expansion HashTrie's `iteration` did (#111), and at v5 each query builds,
and times, only the indexes it reads: `build` replaces `insertion` and
`copies`, and `iteration`, `end_to_end` and `space` are measured per query, so
no metric is comparable across v4 and v5. Pass
`allow_mixed_schema=True` to `kl.load` / `kl.load_samples` to override, for
example to compare `space` across v3. Fixed axis columns (`data_structure`, `algorithm`, `query`,
`tuples`, etc.) are listed in `kermit_lab/frame.py`; optimization axes
(`ds_layout_*`, `ds_config_*`, `ds_build_mode`) are discovered dynamically
from the reports and added as additional DataFrame columns. Use
`kl.discover_opt_columns(df)` to enumerate them. `verified` (nullable
boolean) is present when `bench run --verify` checked the query's answer
count. Every row carries its report's `schema_version`. A v5 report adds
`index_rows`, the rows the query's builds copied, and has no `column_orders`
axis: the `column_orders: stored` back-fill applies only to join rows of
reports older than v5, since a v5 report never ran that policy.

A v6 report carries a `values` list, the measurements made without
Criterion: the exact `space` (`estimator: exact`) and `bench probe`'s
single-run `build` / `iteration` times (`estimator: single`). `kl.load`
makes one row per entry, beside the Criterion rows, and every row has an
`estimator` column (`criterion`, `exact`, `single`). An exact row is its own
zero-width interval; a single row has NaN bounds. Plots and `speedup_table`
take Criterion time rows unless asked for `estimator="single"`; space rows
are taken whatever their estimator. v6 adds the `plan` and `answer_rows`
columns. No metric changed meaning at v6, so v5 and v6 reports load
together.

A v8 report adds the `system` axis (`kermit`, `duckdb`, `nemo`) to every report, the
`engine_version` axis (and DuckDB's `engine_threads` and `engine_memory_limit`, in bytes) to
engine rows, which have no
`data_structure`, `algorithm` or `ds_*` axis, and the `materialize` time phase.
`kl.load` back-fills `system = "kermit"` on rows that lack it, so v7 and v8 reports load
together (no metric changed meaning at v8), and `kermit_lab.analysis.cell_labels(df)` names a
row's cell for plots (`system`, plus the thread count, for an engine). `kl.engines(df)` draws only
the like-for-like pairs: DuckDB against kermit on `end_to_end`, Nemo against kermit on `build`,
`materialize` and `space`, and per pair only the kermit rows of the
(benchmark, query) the pair's engine ran. It raises `InsufficientAxesError` when one cell and query
hold more than one row (two optimisers, several HashTrie Layouts, two benchmarks sharing a query
name), so filter the frame first. `speedup_table` excludes engine rows.

A v9 report changes what DuckDB's time phases measure: its join reads the loaded relations
directly, so its `build` copies no index's rows and prepares no statement, and its `end_to_end`
holds no planning, as a kermit cell's never did. `kl.load` therefore refuses DuckDB rows from both
sides of v9 in one call (`allow_mixed_schema=True` overrides), and loads kermit and Nemo rows
across it, since none of their metrics changed. v9 also adds the opt-in `planning` time phase, on
kermit's cells and DuckDB: add it to `end_to_end` on both sides for a time that includes planning.

A `hash-index` join report carries the `join_order` axis (`derived` or `cost-based`, the binary
hash join's join-order optimiser; no schema bump). `kl.load` keeps it as a column and back-fills
`derived`, the order every earlier hash-index join ran, on `hash-index` join rows that lack it. A
`bench ds` row joins nothing and has no axis, so it keeps NaN, as do the other structures' rows.

The six structure figures (`scaling`, `bar_time`, `bar_space`, `tradeoff`, `dist` and `bar_queries`)
draw kermit rows only: they name kermit's data structures, and a generic figure never puts an engine
beside kermit on a metric that is not a like-for-like pair. Engines are drawn by `kl.engines()`, and
by `kl.plot`: with no `colour` and a frame holding non-kermit rows (`system` other than `kermit`) it
colours by the cell label (`duckdb-t1`, `nemo`, `data_structure/algorithm` for kermit), a kermit-only
frame is unchanged, and an explicit `colour` wins.
