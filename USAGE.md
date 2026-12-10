# Kermit Usage

Practical examples for the `kermit` CLI and the companion `kermit-lab` Python
tool. All examples run from the workspace root.

## Build

```sh
cargo build --release
alias kermit=./target/release/kermit
```

Or run via cargo: `cargo run --release -- <args>`.

## Joins

### Single-relation self-join

```sh
kermit join \
  --relations kermit/tests/fixtures/edge.csv \
  --query kermit/tests/fixtures/path_query.dl \
  --algorithm leapfrog-triejoin \
  --indexstructure tree-trie
```

`edge.csv` holds `(src, dst)` pairs; `path_query.dl` is

```prolog
path(X, Y, Z) :- edge(X, Y), edge(Y, Z).
```

Output (CSV to stdout, header on first line):

```
X,Y,Z
1,2,3
1,3,4
2,3,4
```

### What a query may say

`kermit join` (and `bench join` / `bench run`) checks the query against the
relation files' headers before loading any data, and exits 1 with a message
naming the problem if it cannot run:

- every head term is a variable, and no variable names two head columns;
- every head variable appears in the body;
- each body atom names a relation passed with `--relations` (by file stem)
  and has one term per column — constants (`c<id>`) and `_` count;
- the atoms do not need a relation's columns in two orders at once
  (`edge(X, Y), edge(Y, X)` is a limitation of the trie joins, reported as
  such).

Each output row carries exactly the head's columns. Duplicates are kept: a
result has one row per satisfying assignment of all body variables, so
`Q(X) :- edge(X, Y).` repeats `X` once per out-edge. `_` matches any value
in its column and binds nothing — `Q(X) :- edge(X, _).` returns the same
rows as `Q(X) :- edge(X, Y).`.

### Multiple relations

Repeat `--relations` for each input file:

```sh
kermit join \
  --relations kermit/tests/fixtures/first.csv \
  --relations kermit/tests/fixtures/second.csv \
  --query kermit/tests/fixtures/intersect_query.dl \
  --algorithm leapfrog-triejoin \
  --indexstructure column-trie
```

### Write to a file instead of stdout

```sh
kermit join … --output results.csv
```

### Pick the index structure

`--indexstructure` accepts `tree-trie` (pointer-based), `column-trie`
(column-oriented), `hash-trie` (hash-based) or `hash-index` (a chained hash
table keyed on its leading columns). The two sorted tries implement
the same `Relation` + `TrieIterable` traits, pair with `-a leapfrog-triejoin`,
and are interchangeable from the CLI's perspective; benchmark to pick one.
`hash-trie` lives in a different trait family (`HashTrieIterable`) and pairs
only with `-a hash-triejoin`. `hash-index` lives in a third (`KeyedIterable`)
and pairs only with `-a binary-hash-join`, a left-deep pipelined binary hash
join: the baseline for what the worst-case optimal joins buy. Every command,
including the one-shot `kermit join` / `bench join`, accepts all four valid
pairs; an incompatible pair is rejected as a usage error.

`--ds-layout-hasher sip|fxhash` picks the hash function of `hash-trie` and of
`hash-index`, so a comparison between the two can hold the hasher fixed. It is
the only `--ds-*` flag `hash-index` takes: every other one is refused, and,
as above, under `-i all -a all` each flag reaches the cells that have its
axis. `bench ds` has no query, so there a `hash-index` is keyed on every column. `--join-order derived|cost-based` is the one other flag `hash-index` takes, the binary hash
join's join-order optimiser (see "Pick the query optimiser"); it is refused on every other structure, and under
`-i all -a all` it reaches only the `hash-index` cell.

The sorted tries also take `--ds-layout-seek linear|binary|galloping`
(default `galloping`), the search their iterators' `seek` uses. Every strategy
returns the same answers, so the flag changes only how fast a join runs; see
[`docs/data-structures/seek-strategies.md`](docs/data-structures/seek-strategies.md).
Like every `--ds-*` flag, it must reach a cell that runs (#86): `-i hash-trie`
rejects it, and so does `bench run … -i all -a hash-triejoin`, whose sweep
keeps only the hash cell, which has no seek. Under `-i all -a all` each flag
reaches the cells that have its axis and no others.

### Pick the query optimiser

`--optimiser` selects the policy that plans the join's variable ordering
(the global attribute order the algorithm descends). It accepts
`lexicographic` (the default — reproduces the historical hardcoded
ordering), `cardinality` (binds variables from the smallest relations
first) or `cost-based` (the plan with the lowest estimated cost, by dynamic
programming over per-column distinct counts; see
`docs/optimisers/cost-based.md`). Long-only: `-o` belongs to `--output`.

```sh
kermit join … --optimiser cardinality
```

Every valid ordering yields the same result tuples; the optimiser affects
only execution order and therefore runtime. See
[`docs/optimisers/`](docs/optimisers/) for the per-policy docs.

The binary hash join (`-i hash-index -a binary-hash-join`) has a second choice, the
left-deep order in which it joins the query's atoms, which a variable ordering cannot encode.
`--join-order derived|cost-based` picks it: `derived` reads the join order off the optimiser's
variable order (the rule the cell always used), and `cost-based` searches it with statistics
(Selinger's dynamic programme; see `docs/optimisers/cost-based-join-order.md`). Unset, it follows
`--optimiser`: `cost-based` gives `cost-based`, `lexicographic` and `cardinality` give `derived`.
It applies to the `hash-index` cell only (the flag is refused when the run has none, as the
`--ds-*` flags are) and changes no trie cell.

```sh
kermit bench run lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based
kermit bench run lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based --join-order derived
```

## Benchmarks

Every `bench` subcommand wraps Criterion. Each invocation writes:

- Per-function Criterion artefacts under `target/criterion/<group>/<dir>/{base,new}/`
  (`benchmark.json`, `estimates.json`, `sample.json`, `tukey.json`).
- A machine-readable JSON summary at `bench-runs/<kind>-<unix-millis>.json`
  (override with `--report-json <PATH>`). See
  `docs/specs/bench-report-schema.md`. It is rewritten after every cell, so a
  `bench run` sweep that fails or is interrupted partway still leaves a valid
  report holding every cell that finished first; the error names the file.

Parent-level options apply to all subcommands:

```sh
kermit bench \
  --name my-group \
  --sample-size 50 \
  --measurement-time 3 \
  --warm-up-time 2 \
  --report-json bench-runs/my-run.json \
  <subcommand> ...
```

`-n`/`--name` controls the Criterion group name. Semantics differ by
subcommand: for `bench ds` it is the full group name (default `ds`); for
`bench join` and `bench run` it is a *prefix* on the auto-generated
`{benchmark}/{query}/{ds}/{algo}` identity (defaults `join` / `run`).

### Benchmark a join (`bench join`)

Benchmark a Datalog query over ad-hoc relation files against a chosen DS + algorithm:

```sh
kermit bench join \
  --relations kermit/tests/fixtures/edge.csv \
  --query kermit/tests/fixtures/path_query.dl \
  --algorithm leapfrog-triejoin \
  --indexstructure tree-trie
```

Pass `-o`/`--output <PATH>` to also write the join's tuples to a CSV file
(useful for verifying correctness alongside the benchmark). `--optimiser
<lexicographic|cardinality|cost-based>` picks the query optimiser (default:
`lexicographic`); the choice lands in the JSON report's `optimiser` axis.
`--join-order <derived|cost-based>` picks the binary hash join's join order on a
`hash-index` cell (default: it follows `--optimiser`; the flag is refused when the
run has no such cell) and lands in the report's `join_order` axis.

`bench join` runs through the same runner as `bench run`: it records the
`build`, `iteration` and `space` metrics by default (`-m`
selects; `end-to-end` and `materialize` are opt-in, with `--queries-per-build K` setting the K
of `end-to-end`, default 1), accepts
`--ds-config` and `--ds-build` alongside the `--ds-layout-*` flags (including
`--ds-layout-seek linear|binary|galloping` for the sorted tries), and writes
its Criterion output under `{--name|join}/adhoc/{query-file-stem}/{ds}/{algo}`.
The report's `benchmark` axis is `adhoc` and `query` is the query file's stem.

`bench run` and `bench join` (report schema 5) read each relation a query names once, into
a flat catalog, and build nothing at load. A query then builds, and times as `build`, only
the indexes its plan reads: each is a relation filtered by the query's constants and
repeated variables, with its columns in plan order, so a query may use an order the file
does not store. There is no `--column-orders` flag any more. `space` is the heap bytes of
those indexes together, one function per query. See
[`docs/specs/benchmarking-architecture.md`](docs/specs/benchmarking-architecture.md) for
the lifecycle.

### Benchmark a data structure (`bench ds`)

Build / iteration / heap-size over a single relation file:

```sh
kermit bench ds \
  --relation kermit/tests/fixtures/edge.csv \
  --indexstructure tree-trie \
  --metrics build iteration space
```

`--metrics` defaults to all three. To benchmark a single metric:

```sh
kermit bench ds -r data.csv -i column-trie -m space
```

The opt-in `end-to-end` metric (not in the default set) times one build plus
K full-trie iterations in a single Criterion body; K comes from
`--queries-per-build` (default 1) and is stamped into the report's
`queries_per_build` axis:

```sh
kermit bench ds -r data.csv -i tree-trie -m end-to-end --queries-per-build 4
```

`--ds-build` chooses how each structure is built from its tuples, as
`structure=mode` pairs: `tree-trie=serial|parallel:<threads>` (default
`serial`; threads in 1..=1024, the calling thread included),
`column-trie=bulk|incremental` (default `bulk`) and
`hash-trie=bulk|incremental|radix:<bits>|parallel:<threads>|presized:<threads>`
(`hash-trie=bulk` is the default, Algorithm 2; `incremental` is the
per-tuple build, `serial` before #107, and requires `--ds-config
child-capacity=grow`; `hash-trie=serial` is rejected with a rename message;
bits in 1..=16, threads in 1..=1024; `presized:<threads>`, the partitioned
fill of a presized root, requires `--ds-config root-capacity=tuples`, and is
rejected without it). Every mode builds an equivalent structure
(the same contents and capacities), so answers and `space` never change; the
`build` and `end-to-end` timings do, and `iteration` may. The report
records it as `ds_build_mode`. A pair is valid only when `-i` selects its
structure (or `all`), and each structure takes only its own modes
(`tree-trie=bulk` is rejected). `bench run` and `bench join` accept it too.

```sh
kermit bench ds -r data.csv -i tree-trie -m build --ds-build tree-trie=parallel:4
kermit bench ds -r data.csv -i column-trie -m build --ds-build column-trie=incremental
kermit bench ds -r data.csv -i hash-trie -m build --ds-build hash-trie=radix:8
kermit bench ds -r data.csv -i hash-trie -m build --ds-build hash-trie=parallel:4
kermit bench run triangle -i hash-trie -a hash-triejoin --ds-config root-capacity=tuples --ds-build hash-trie=presized:8
```

See `BENCHMARKING.md` § "Scaling: measuring a parallel build" for the
`tree-trie=parallel:N`, `hash-trie=parallel:N` and `hash-trie=presized:N`
speedup workflow.

`--ds-layout-seek` is rejected here: none of `bench ds`'s metrics calls `seek`.

### Run a named benchmark (`bench run`)

Each YAML in `benchmarks/` declares one or more named queries plus the
relations they need. Run one:

```sh
kermit bench run triangle \
  --indexstructure tree-trie \
  --algorithm leapfrog-triejoin
```

Run a single query inside a benchmark:

```sh
kermit bench run oxford-uniform-s3 \
  --query triangle \
  -i tree-trie -a leapfrog-triejoin
```

Run every benchmark:

```sh
kermit bench run --all -i tree-trie -a leapfrog-triejoin
```

`bench run` also accepts `--metrics` (same shape as `bench ds`); defaults to
all three. To record only space (exact, read off one build; no Criterion run):

```sh
kermit bench run triangle -i tree-trie -a leapfrog-triejoin -m space
```

The opt-in `end-to-end` metric times one database build **plus K query
executions** per Criterion sample (`T = build + K × query`, fresh build every
sample). K comes from `--queries-per-build` (default 1) and lands in the
report's `queries_per_build` axis — see `BENCHMARKING.md` § "What you can
measure" for when to use it and why it is not the sum of `build` and
`iteration`:

```sh
kermit bench run triangle -i tree-trie -a leapfrog-triejoin \
  -m end-to-end --queries-per-build 4
```

It also accepts `--optimiser <lexicographic|cardinality|cost-based>` (default:
`lexicographic`), stamped into each report's `optimiser` axis — sweep it the
same way as the DS/algorithm axes to compare ordering policies:

```sh
kermit bench run triangle -i tree-trie -a leapfrog-triejoin --optimiser lexicographic
kermit bench run triangle -i tree-trie -a leapfrog-triejoin --optimiser cardinality
```

For the `hash-index` cell the report also records `--join-order derived|cost-based` in its
`join_order` axis (unset, it follows `--optimiser`), and the cell's Criterion group leads its
cell segment with it (`{prefix}/{workload}/{query}/{derived|cost-based}/HashIndex/BinaryHashJoin`),
so two runs under one `--name` that differ only in `--join-order` write separate directories.
No group names `--optimiser` directly (the hash-index group names the join order it resolves to),
so runs that differ only in `--optimiser` still need their own `--name`.

Pass `--verify` to check answers before timing them. For every cell, the
query is run once and its returned tuple count is compared with the
`expected` value declared in the benchmark YAML; a mismatch aborts the run
with `verification failed: ...` (reports already written for earlier cells
are kept), and a match stamps `verified: yes` into the stderr metadata and
`verified: true` into the report's `axes`. A query with no `expected` value
is still timed but noted on stderr as `not verified`. Without the flag
nothing is checked:

```sh
kermit bench run triangle -i all -a all -m iteration --verify
```

### Screen a benchmark (`bench probe`)

`bench probe` takes `bench run`'s selection flags and screens a benchmark
without Criterion. Per query and cell it builds the query's indexes once and
runs the query once, timing both, and records the exact `space`, the answer
count (`answer_rows`) and the plan (`plan`). Every query whose YAML declares
`expected` is verified, and a mismatch aborts. The report's `kind` is `probe`,
and its two times are `values` with estimator `single`:

```sh
kermit bench probe triangle -i all -a all
kermit bench --report-json /tmp/probe.json probe watdiv-stress-c1 -i hash-trie -a hash-triejoin --optimiser cost-based
```

`bench`'s Criterion settings (`--name`, `--sample-size`,
`--measurement-time`, `--warm-up-time`) don't apply to a probe. A single
run is cold, so compare it with other single runs, never with a Criterion
estimate.

Probe also runs external engines and the opt-in `materialize` metric. The engines are cargo
features that are off by default, so build with them (in the dev shell,
`--features engine-duckdb,engine-nemo`):

```sh
cargo run -p kermit --features engine-duckdb,engine-nemo -- bench probe triangle -i all -a all --engine duckdb,nemo --materialize
```

- `--engine duckdb,nemo` adds an engine cell per name beside the `-i`/`-a` cells; `-i`/`-a` are
  required only without it. Naming an engine whose feature is not compiled in is a usage error that
  names the feature.
- `--engine-threads N` sets DuckDB's threads (default 1, range `1..=available_parallelism()`);
  it applies to `--engine duckdb` only and is a usage error when no DuckDB engine is selected.
- `--engine-memory-limit SIZE` sets DuckDB's `memory_limit` (default `8GB`; units `B`, `KB`, `MB`,
  `GB`, `TB` in powers of 1000 or `KiB`, `MiB`, `GiB`, `TiB` in powers of 1024; range 1 MiB to
  1 TiB), recorded in bytes as `engine_memory_limit`; DuckDB only, like `--engine-threads`.
- `--materialize` adds a single-run `materialize` value to every cell. `--materialize-max-bytes B`
  (default 4294967296, range 1 MiB to 1 TiB) skips a `materialize` whose collected rows would
  exceed `B`, with a stderr note and a `materialize` metadata line.
- An engine cell gets the single-run `build`, `iteration` (DuckDB only: Nemo does not stream, and
  stderr says so) and, with `--materialize`, `materialize`. DuckDB reports no `space`.

### Sweep all index structures and algorithms

`-i` and `-a` accept `all` as a value (in addition to the concrete
variants). `bench ds` honours `-i all` as a sweep over every index
structure (it has no algorithm axis). `bench run` takes the Cartesian
product of both axes, but see the caveat below — the product is *not*
filtered for compatible (index structure, algorithm) pairs. `bench join`
does *not* support `all` — it shares its argument struct with the one-shot
`kermit join` command.

```sh
# Sweep the two sorted-family DS variants on a single benchmark + algorithm.
kermit bench run triangle -i tree-trie -a leapfrog-triejoin
kermit bench run triangle -i column-trie -a leapfrog-triejoin
```

`-i all` expands to all four index structures (`column-trie`, `hash-index`,
`hash-trie`, `tree-trie`) and `-a all` expands to all three concrete algorithms
(`binary-hash-join`, `hash-triejoin`, `leapfrog-triejoin`); the selectors are
wired up so adding a new `IndexStructure` or `JoinAlgorithm` variant
automatically joins the sweep. The cross product is
filtered to the four valid (structure, algorithm) cells, and each skipped pair
is announced on stderr, so `-i all -a all` runs exactly:

```sh
kermit bench run triangle -i tree-trie -a leapfrog-triejoin
kermit bench run triangle -i column-trie -a leapfrog-triejoin
kermit bench run triangle -i hash-trie -a hash-triejoin
kermit bench run triangle -i hash-index -a binary-hash-join
```

`-i all -a leapfrog-triejoin` runs the two sorted cells, and a single explicit
incompatible pair (`-i hash-trie -a leapfrog-triejoin`) is a usage error. A
`--ds-*` flag must reach at least one cell that runs, so `-i all -a
leapfrog-triejoin --ds-config load-factor=0.5`, which has no hash-trie cell, is
a usage error too (#86).

### Declarative generator benchmarks

A benchmark YAML may declare a `generator:` block instead of `relations:`
/ `queries:`:

```yaml
# benchmarks/watdiv-100.yml
name: watdiv-100
generator:
  kind: watdiv
  scale: 100
```

On `bench run watdiv-100`, kermit hashes the spec, looks under
`~/.cache/kermit/benchmarks/watdiv-100/`, and either reuses the cached
data on a `spec_hash` match or generates it on first run through the same
code `bench gen <kind>` runs (the kind layer, `kermit/src/kinds/`).

If the YAML's parameters change after a benchmark has been cached, the
next `bench run` aborts with a `SpecDrift` error rather than silently
spending minutes regenerating a multi-gigabyte dataset. Pass `--force`
to opt in:

```sh
kermit bench run watdiv-100 -i tree-trie -a leapfrog-triejoin --force
```

`bench list` distinguishes `not generated` / `cached` / `stale` for
generator benchmarks (vs. `cached` / `not cached` for static ones). See
[`benchmarks/README.md`](benchmarks/README.md) for the full schema.

### Manage cached data (`bench list` / `fetch` / `clean`)

```sh
kermit bench list                    # show all benchmarks; mark cached ones
kermit bench fetch oxford-uniform-s1 # download data files for one benchmark
kermit bench fetch                   # download every benchmark's data
kermit bench clean oxford-uniform-s1 # remove cached files for one benchmark
kermit bench clean                   # wipe all cached benchmark data
```

Cache lives at `~/.cache/kermit/benchmarks/` on Linux.

`bench fetch` also re-hashes every relation that declares a `sha256` in its
YAML (cached downloads and committed `path:` files alike) and reports
`Verified N relation(s).`, or `No integrity hashes declared.` when the
benchmark pins nothing. A download whose digest does not match is rejected
before anything is written to the cache. `bench run` never hashes relation files.

### Generate a fresh WatDiv benchmark (`bench gen watdiv`)

Drives the vendored `watdiv` binary to synthesize a new RDF dataset + stress
queries, dropped into the cache so subsequent `bench run` invocations pick it
up. The generated benchmark is named `watdiv-stress-<scale>-<tag>`; a `--tag`
that makes the name of a workspace benchmark under `benchmarks/` is refused.

```sh
kermit bench gen watdiv --scale 10 --tag dev
# → ~/.cache/kermit/benchmarks/watdiv-stress-10-dev/
kermit bench run watdiv-stress-10-dev -i tree-trie -a leapfrog-triejoin
```

Tunables (all optional): `--max-query-size` (default 5),
`--query-count` per template (20), `--constants-per-query` (2),
`--allow-join-vertex` (false), `--watdiv-bin <PATH>` to override the
vendored binary, `--output-dir <PATH>` to write outside the default cache
(generated benchmarks placed there are NOT auto-discovered by
`bench list/fetch/run`), and `--no-bwrap` to skip the bwrap sandbox
(requires host `/usr/share/dict/words`). `KERMIT_NO_BWRAP` does the same
on `bench gen` and on the regeneration `bench run` starts; it is a boolean:
unset, `0`, `false`, `no`, `off` or empty keep bwrap, anything else skips it.

On NixOS, run inside `nix develop` so the vendored binary's `libstdc++`
loader and `bubblewrap` are on PATH.

### Generate a WatDiv Basic Testing benchmark (`bench gen watdiv-basic`)

The same vendored `watdiv` binary, run for the Basic Testing workload: the 20
fixed L/S/F/C query templates of `benchmarks/watdiv-basic.yml`, so there are no
stress flags. The benchmark is named `watdiv-basic-<scale>-<tag>`; as for
`bench gen watdiv`, a `--tag` that makes the name of a workspace benchmark is
refused.

```sh
kermit bench gen watdiv-basic --scale 10 --tag dev
# → ~/.cache/kermit/benchmarks/watdiv-basic-10-dev/
kermit bench run watdiv-basic-10-dev -i tree-trie -a leapfrog-triejoin
```

Tunables (all optional): `--watdiv-bin <PATH>` (also `KERMIT_WATDIV_BIN`),
`--output-dir <PATH>` and `--no-bwrap` (also `KERMIT_NO_BWRAP`, with the meaning
above).

### Generate a fresh LUBM benchmark (`bench gen lubm`)

Drives the vendored `lubm-uba.jar` to synthesize an RDF dataset for a
given university scale, runs Univ-Bench TBox forward-chaining
entailment, and emits the 14 LUBM queries (paper Appendix A). Output
lands at `~/.cache/kermit/benchmarks/lubm-<scale>-<tag>/` where
subsequent `bench run` invocations pick it up. Pick a `--tag` value that
won't collide with any committed snapshot name.

```sh
kermit bench gen lubm --scale 1 --tag dev
# → ~/.cache/kermit/benchmarks/lubm-1-dev/
kermit bench run lubm-1-dev -i tree-trie -a leapfrog-triejoin
```

JDK 8 must be on PATH — the Nix dev shell provides `pkgs.jdk8`;
otherwise install `openjdk-8-jre` (or equivalent). The jar emits two
`<>` document-self triples per file that strict N-Triples parsers
reject; the pipeline filters them out at extraction time.

Tunables (all optional): `--seed N` (default 0, matches LUBM-UBA's
documented default), `--start-index N` (default 0), `--threads N`
(default 1, set higher to parallelise the jar at the cost of
reproducibility), `--lubm-jar <PATH>` to override the vendored jar
(also `KERMIT_LUBM_JAR`), `--ontology <URL>` to override the canonical
Univ-Bench TBox URL (only useful if you've mirrored the ontology),
`--queries q1,q2,...` to emit a comma-delimited subset of the 14 queries
(an unknown name is an error; the default is all 14), and
`--output-dir <PATH>` to write outside the default cache (generated
benchmarks placed there are NOT auto-discovered by
`bench list/fetch/run`).

LUBM(1, 0) reference cardinalities (paper Table 3) are written into the
generated `benchmark.yml` as each query's `expected` only for scale 1,
seed 0 and start index 0; at other settings the queries still run but
carry no `expected`, so `bench run --verify` reports them as not
verified.

### Generate a SNAP community-graph benchmark (`bench gen snap`)

Downloads a SNAP community graph (Yang and Leskovec, ICDM 2012), checks its
SHA-256, symmetrises it into one `edge(src, dst)` relation and emits four
queries, `triangle`, `path3`, `cycle4` and `clique4`, each with an exact
`expected` count. Output lands at
`~/.cache/kermit/benchmarks/snap-<name>-<tag>/`, where `<name>` is the graph or
the URL's file stem, so subsequent `bench run` invocations pick it up.

```sh
kermit bench gen snap --graph com-amazon --tag dev
# → ~/.cache/kermit/benchmarks/snap-com-amazon-dev/
kermit bench run snap-com-amazon-dev -i all -a all --verify
```

Give exactly one source: `--graph com-amazon|com-dblp|com-youtube` (each has a
pinned URL and digest), or `--url <URL> --sha256 <HEX>` for any SNAP edge-list
`.gz` (the digest is 64 lowercase hex, from `sha256sum`; the benchmark is
named `snap-<stem>-<tag>`, where the stem is the URL's last path segment up to
its first `.`). `--tag` is required. Tunables (optional): `--queries
triangle,clique4` for a subset (default all four) and `--output-dir <PATH>` to
write outside the default cache (generated benchmarks placed there are NOT
auto-discovered by `bench list/fetch/run`). A wrong digest fails before
anything is parsed and leaves no cache: the directory stays, but without
`meta.json` it is not discovered, and `raw/` holds no `.gz` or `.part`.

The queries count walks, not simple paths or cycles, and `com-dblp`'s `path3`
alone is 1.45 billion rows; see [`docs/benchmarks/SNAP.md`](docs/benchmarks/SNAP.md).
The committed `snap-amazon` and `snap-dblp` need no `bench gen`:
`kermit bench run snap-amazon -i all -a all --verify` generates on first use.

### Generate an H2O join benchmark (`bench gen h2o`)

Generates the data of H2O.ai's db-benchmark join task (J1) at N rows and emits three
queries, `q1`, `q2` and `q5`, each with an exact `expected` count. Nothing is downloaded
and no external tool runs: a seeded generator in the repo writes six relations (`x_id3`,
`big`, `x_id1`, `small`, `x_id2`, `medium`). Output lands at
`~/.cache/kermit/benchmarks/h2o-<scale>-<tag>/`, so subsequent `bench run` invocations
pick it up.

```sh
kermit bench gen h2o --scale 10000000 --tag dev
# → ~/.cache/kermit/benchmarks/h2o-10000000-dev/
kermit bench run h2o-10000000-dev -i all -a all --verify
```

`--scale N` (the rows of the fact table) and `--tag` are required. `--scale` must be at
least 10000000, upstream's floor, and a smaller value is a usage error. Tunables
(optional): `--seed S` (default 108, upstream's `set.seed(108)`), `--order
shuffled|sorted` (default `shuffled`; `sorted` writes every relation's rows in sorted
order, for #101's input-order axis) and `--output-dir <PATH>` to write outside the
default cache (generated benchmarks placed there are NOT auto-discovered by
`bench list/fetch/run`). Seed and order are recorded in `meta.json`, not in the name.

Generation holds about four words per row at its peak, and each loaded relation costs 8
bytes per column per row; see [`docs/benchmarks/H2O.md`](docs/benchmarks/H2O.md). The
committed `h2o` and `h2o-sorted` (N = 1e7) need no `bench gen`:
`kermit bench run h2o -i all -a all --verify` generates on first use.

### Generate a JOB benchmark (`bench gen job`)

Generates one template of the Join Order Benchmark (Leis et al., VLDB 2015): the 2–6
queries of template N over a real May 2013 IMDb snapshot, each alias's filters applied
once by DuckDB during generation, and each query's `expected` taken from DuckDB's
`COUNT(*)` of the original SQL. Output lands at
`~/.cache/kermit/benchmarks/job-<template>-<tag>/`, so subsequent `bench run` invocations
pick it up.

```sh
kermit bench gen job --template 6 --tag dev
# → ~/.cache/kermit/benchmarks/job-6-dev/   (queries 6a–6f)
kermit bench run job-6-dev -i all -a all --verify
```

`--template N` (1 to 33) and `--tag` are required; the only tunable is `--output-dir
<PATH>` to write outside the default cache (generated benchmarks placed there are NOT
auto-discovered by `bench list/fetch/run`). DuckDB is found through the environment, not
a flag: `KERMIT_DUCKDB_BIN` if set, else `duckdb` on `PATH` (the dev shell provides it).

The first generation builds the shared IMDb raw cache, `~/.cache/kermit/imdb/`, once for
every template: 114 pinned query files, then a 1.26 GB download, then a build into
`imdb.duckdb` of about 30 s, peaking near 6.5 GB on disk and leaving 2.65 GB. `bench clean
--all` leaves it in place. See [`docs/benchmarks/JOB.md`](docs/benchmarks/JOB.md) for the
translation rules and the memory each template needs. The 33 templates are committed as
`job-1` … `job-33` and need no `bench gen`: `kermit bench run job-6 -i all -a all
--verify` generates on first use.

### Generate an LSQB benchmark (`bench gen lsqb`)

Downloads an LDBC Social Network Benchmark archive at one scale factor, checks its SHA-256,
and makes one streaming pass over it that writes the relations of LSQB's first four
queries (`q1`, a 9-join path; `q2`, a 4-cycle; `q3`, a triangle; `q4`, a star), each with
LSQB's published count as `expected`. Output lands at
`~/.cache/kermit/benchmarks/lsqb-sf<SF>-<tag>/`, so subsequent `bench run` invocations pick
it up, and the command prints `[gen lsqb] wrote <dir> (relations=…, queries=…)` on stderr.

```sh
kermit bench gen lsqb --scale 0.1 --tag dev
# → ~/.cache/kermit/benchmarks/lsqb-sf0.1-dev/   (a 4.0 MB download)
kermit bench run lsqb-sf0.1-dev -i all -a all --verify
```

`--scale SF` and `--tag` are required. The scale factor is one of `example`, `0.1`, `0.3`,
`1`, `3`, `10`, `30`, `100` and `300`; `example` is vendored and downloads nothing.
Tunables (optional): `--queries q2,q3` for a subset (default all four; only the relations
they read are written), `--lsqb-mirror <URL>` to fetch the archive from another `http://`
or `https://` host (the pinned digest is checked either way; falls back to
`KERMIT_LSQB_MIRROR`) and `--output-dir <PATH>` to write outside the default cache
(generated benchmarks placed there are NOT auto-discovered by `bench list/fetch/run`). A
wrong digest fails before anything is parsed and leaves no cache.

The answers outgrow the data: `q1` has 3.1 billion answers at SF 10 and 38.3 billion at
SF 100, so time it with `bench run`, which only counts, and never with `kermit join`,
which writes every row. See [`docs/benchmarks/LSQB.md`](docs/benchmarks/LSQB.md) for the
download sizes and memory per scale factor. The committed `lsqb-sf0.1`, `lsqb-sf1`,
`lsqb-sf10` and `lsqb-sf100` (`q2` to `q4` only) need no `bench gen`: `kermit bench run
lsqb-sf0.1 -i all -a all --verify` generates on first use.

### Generate an R-MAT benchmark (`bench gen rmat`)

Generates a synthetic R-MAT graph (Chakrabarti, Zhan and Faloutsos, SDM 2004): one
symmetric `edge` relation of 2^`scale` vertices, with SNAP's four queries (`triangle`,
`path3`, `cycle4`, `clique4`), each with an exact `expected` count. Skew and size are
parameters. Nothing is downloaded and no external tool runs: a seeded generator in the
repo draws the graph. Output lands at `~/.cache/kermit/benchmarks/rmat-<scale>-<tag>/`, so
subsequent `bench run` invocations pick it up, and the command prints
`[gen rmat] wrote <dir> (relations=1, queries=N)` on stderr.

```sh
kermit bench gen rmat --scale 16 --tag dev
# → ~/.cache/kermit/benchmarks/rmat-16-dev/
kermit bench run rmat-16-dev -i all -a all --verify
```

`--scale N` (log₂ of the vertex count, 1 to 26) and `--tag` are required; a `--scale`
outside the range is a usage error. Tunables (optional): `--edge-factor F` (default 16:
m = F × 2^scale distinct undirected edges, so 2m rows), `--a`, `--b` and `--c` (the quadrant
probabilities, default 0.57, 0.19 and 0.19, Graph500's skew; `d` is 1 − a − b − c, each of
the four must be at least 0.000001, and each flag takes a whole number of millionths),
`--seed S` (default 1), `--order shuffled|sorted` (default `shuffled`), `--queries
triangle,clique4` for a subset (default all four) and `--output-dir <PATH>` to write
outside the default cache (generated benchmarks placed there are NOT auto-discovered by
`bench list/fetch/run`). Only `scale` is in the name: everything else is recorded in
`meta.json`, so two generations that differ only in skew, seed or order need different tags.

The queries count walks, and `path3` and `cycle4` can have far more answers than
`triangle` and `clique4` on a skewed graph; generation at scale 24 has an estimated peak
near 14–15 GiB (see [`docs/benchmarks/RMAT.md`](docs/benchmarks/RMAT.md); the measured
peak RSS replaces it after the grid measurement). The committed `rmat-example` (scale 10,
Graph500 skew, `triangle` and `clique4`) needs no `bench gen`:
`kermit bench run rmat-example -i all -a all --verify` generates on first use.

## JSON reports

The default report path is `bench-runs/<kind>-<unix-millis>.json` resolved
relative to the invocation's CWD. The directory is auto-created and
gitignored.

```sh
kermit bench run triangle -i tree-trie -a leapfrog-triejoin
# → bench-runs/run-1714828215123.json
```

Override the path:

```sh
kermit bench --report-json /tmp/triangle.json \
  run triangle -i tree-trie -a leapfrog-triejoin
```

The shape is always a JSON array of `BenchReport` objects (one per query for
`bench run`, exactly one for `bench join` / `bench ds`). Schema is documented
in [`docs/specs/bench-report-schema.md`](docs/specs/bench-report-schema.md);
the source of truth is `kermit/src/bench_report.rs`. From v6 each report also
carries `values`, the measurements made without Criterion: the exact `space`,
and a probe's single-run times.

## Analysis and plotting (`kermit-lab`)

The Rust CLI deliberately doesn't render plots — Criterion's auto-plots are
disabled. Benchmark exploration happens in `python/kermit-lab/`, a
notebook-first analysis library managed with [uv](https://docs.astral.sh/uv/)
that loads `--report-json` output and Criterion artefacts into pandas
DataFrames. `kl.load` surfaces every report axis as a column — including the
optimization axes `ds_layout_*` / `ds_config_*` / `ds_build_mode`, so any of
them can be plotted. A general `kl.plot(df, kind=…, x=…, colour=…, facet=…)`
engine binds any axis to any visual channel; the named shapes (`scaling`,
`bar_time`, `bar_space`, `tradeoff`, `dist`, `bar_queries`, `ablation`) are
presets over it, each returning an inline `matplotlib.figure.Figure`.
`summary` / `compare` / `bootstrap_ratio_ci` / `mannwhitney_u` provide pivots
and stats. The CLI subcommands listed below are thin wrappers over the same
Python API. For *which* comparison to run and how to read the results, see
[`BENCHMARKING.md`](BENCHMARKING.md).

### One-time setup

```sh
cd python/kermit-lab
uv sync --group test
```

This creates `.venv/` with all dependencies pinned to `uv.lock`. Run the CLI
via `uv run kermit-lab …` or activate the venv (`source .venv/bin/activate`)
to call `kermit-lab` directly.

### Render a single shape

```sh
uv run kermit-lab scaling     bench-runs/*.json --out plots/scaling.pdf
uv run kermit-lab bar-time    bench-runs/*.json --query triangle --out plots/bar-time.pdf
uv run kermit-lab bar-space   bench-runs/*.json --out plots/bar-space.pdf
uv run kermit-lab tradeoff    bench-runs/*.json --out plots/tradeoff.pdf
uv run kermit-lab dist        bench-runs/*.json --out plots/dist.pdf
uv run kermit-lab bar-queries bench-runs/*.json --ds TreeTrie --algo LeapfrogTriejoin --out plots/bar-queries.pdf
uv run kermit-lab ablation    bench-runs/*.json --axis ds_layout_hasher --out plots/ablation.pdf
```

The output format is determined by the `--out` suffix (`pdf`, `png`, `svg`,
or `pgf`).

### The general `plot` subcommand

The presets above are configurations of one engine. Drive it directly to bind
any axis — including an optimization axis — to any channel:

```sh
uv run kermit-lab plot bench-runs/*.json \
  --kind bar --y time \
  --x ds_config_singleton_pruning \
  --colour data_structure --facet query \
  --out plots/ablation-pruning.pdf
```

`--kind` is one of `bar`/`line`/`scatter`/`violin`; `--x`/`--colour`/`--style`/
`--facet` take column names (`tuples`, `data_structure`, `query`, or any
`ds_*`/`algo_*` optimization axis), `--y` is `time` or `space`, and repeatable
`--filter k=v` holds axes fixed. See [`BENCHMARKING.md`](BENCHMARKING.md) for
the ablation workflow.

### Render every applicable shape (`render-all`)

```sh
uv run kermit-lab render-all bench-runs/*.json --out-dir plots/
uv run kermit-lab render-all bench-runs/*.json --out-dir plots/ --format png
```

`render-all` does not take `--out` (it generates many files); pass
`--format {pdf,png,svg,pgf}` to pick the output format for every emitted
plot (default: `pdf`).

Shapes that lack the necessary axes (e.g. only one `tuples` value → no
`scaling.pdf`) are skipped with an info-level log.

### NixOS

The numpy / matplotlib wheels installed by uv expect a glibc-style runtime
loader. The Nix dev shell handles this — `nix develop` exports an
`LD_LIBRARY_PATH` covering `libstdc++.so.6` and `libz.so.1` so the `.venv/`
created by uv can load numpy's C extensions:

```sh
nix develop
cd python/kermit-lab
uv sync
uv run kermit-lab render-all ../../bench-runs/*.json --out-dir ../../plots/
```

If you're not using `nix develop`, set the env var manually before invoking uv:

```sh
export LD_LIBRARY_PATH=/run/current-system/sw/share/nix-ld/lib
```

## End-to-end: scaling plot from scratch

```sh
# 1. Build the CLI.
cargo build --release
alias kermit=./target/release/kermit

# 2. Fetch the Oxford uniform suite (six scale points).
for s in 1 2 3 4 5 6; do kermit bench fetch oxford-uniform-s$s; done

# 3. Run the triangle query at each scale, against the two sorted-family DS
#    implementations (tree-trie and column-trie); hash-trie and hash-index are
#    omitted because each requires its own algorithm (hash-triejoin and
#    binary-hash-join) rather than leapfrog-triejoin.
for s in 1 2 3 4 5 6; do
  for ds in tree-trie column-trie; do
    kermit bench run oxford-uniform-s$s \
      --query triangle \
      -i $ds -a leapfrog-triejoin \
      --report-json bench-runs/triangle-$ds-s$s.json
  done
done

# 4. Render the scaling plot. (Inside `nix develop` on NixOS — the dev
#    shell already exports the LD_LIBRARY_PATH that numpy needs.)
cd python/kermit-lab
uv sync
uv run kermit-lab scaling ../../bench-runs/triangle-*.json \
  --out ../../plots/triangle-scaling.pdf
```

The result is a log-log line plot with one line per `(data_structure,
algorithm)` over `tuples`, error bars, and the canonical Wong / Okabe-Ito
palette.
