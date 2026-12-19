# Running benchmarks from the CLI

Follow this when you run, screen or generate a benchmark by hand. Every command runs in the dev shell (`direnv exec . …`, root `CLAUDE.md`), and a heavy one through `loom job`. Flags and reports are documented in `USAGE.md` and `BENCHMARKING.md`; this is the working set of examples, one per axis.

```bash
cargo run -- bench run triangle -i tree-trie -a leapfrog-triejoin  # Run a named benchmark
cargo run -- bench run triangle -i hash-trie -a hash-triejoin      # The hash-trie pairing (pairs only with hash-triejoin)
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-layout-pruning on  # Pruning Layout axis
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-layout-expansion lazy  # Lazy child expansion Layout axis
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-layout-levels keys  # Join-key levels Layout axis (#116): levels up to each index's last join key (the default)
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-layout-levels all   # A level per column (the default until 2026-12-10)
cargo run -- bench run triangle -i tree-trie -a leapfrog-triejoin --ds-layout-seek galloping  # Sorted-trie seek Layout axis
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-config load-factor=0.5  # Config axis
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-config root-capacity=tuples  # Config axis: root sized once from the tuple count (#88)
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-config root-capacity=tuples,child-capacity=tuples,load-factor=0.8  # Config axis: every table sized once, the paper's Algorithm 2 sizing (#107)
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-config root-capacity=tuples --ds-build hash-trie=presized:8  # BuildMode axis: the presized build (#94; hash partitioning as in the paper, regions and tail kermit's); requires the presized root (Amendment 3)
cargo run -- bench run triangle -i column-trie -a leapfrog-triejoin --ds-build column-trie=incremental  # BuildMode axis (the pre-#84 build)
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-build hash-trie=radix:8  # BuildMode axis (radix-partitioned build, #91)
cargo run -- bench run triangle -i hash-trie -a hash-triejoin --ds-build hash-trie=parallel:8  # BuildMode axis: HashTrie's parallel build (#94)
cargo run -- bench run triangle -i tree-trie -a leapfrog-triejoin --ds-build tree-trie=parallel:8  # BuildMode axis: TreeTrie's morsel-driven parallel build (#94)
cargo run -- bench run triangle -i all -a all -m iteration --verify  # Check answer counts against the YAML's expected before timing
cargo run -- bench run triangle -i hash-index -a binary-hash-join  # The binary hash join baseline: a left-deep pipelined join over a keyed hash index (pairs only with binary-hash-join; --ds-layout-hasher is its only --ds-* flag)
cargo run -- bench run triangle -i hash-index -a binary-hash-join --optimiser cost-based --join-order derived  # The binary hash join's join order: --join-order derived|cost-based (hash-index cell only; unset, it follows --optimiser: cost-based gives cost-based, the others derived)
cargo run -- bench run --all -i all -a all                         # Every benchmark × the 4 valid (structure, algorithm) cells; incompatible pairs are skipped with a stderr note
cargo run -- bench run watdiv-example -i tree-trie -a leapfrog-triejoin --force  # Force-regenerate a generator-driven benchmark
cargo run -- bench run triangle -i all -a all -m build iteration end-to-end planning  # The opt-in planning metric: the query from its text to its plan, which no other metric holds (DuckDB times its own; Nemo skips it with a note)
cargo run -- bench probe triangle -i all -a all                     # Screen a benchmark without Criterion: verify, one timed build, run and planning, exact space
cargo run -p kermit --features engine-duckdb,engine-nemo -- bench run triangle -i all -a all --engine duckdb,nemo --metrics build iteration space materialize end-to-end --verify  # External engines beside the four cells (features off by default; the dev shell links Nix's libduckdb)
cargo run -p kermit --features engine-duckdb,engine-nemo -- bench probe triangle -i all -a all --engine duckdb,nemo --materialize  # Screen engines too, and the opt-in materialize metric (single run)
cargo run -- bench gen watdiv --scale 100 --tag dev                # Generate WatDiv benchmark on the fly (imperative)
cargo run -- bench gen lubm --scale 1 --tag dev                    # Generate LUBM benchmark on the fly (imperative)
cargo run -- bench gen lubm --scale 1 --queries q2,q9 --tag dev    # Generate LUBM with a subset of its 14 queries (comma-delimited; an unknown name is an error)
cargo run -- bench gen watdiv-basic --scale 100 --tag dev          # Generate the WatDiv Basic Testing workload on the fly (20 fixed templates, no stress flags; named watdiv-basic-{scale}-{tag})
cargo run -- bench gen snap --graph com-amazon --tag dev           # Generate a SNAP community-graph benchmark on the fly (imperative; downloads and checks a 4.5 MB .gz)
cargo run -- bench gen h2o --scale 10000000 --tag dev              # Generate an H2O db-benchmark join benchmark on the fly (imperative; 10000000 is the floor, nothing is downloaded)
cargo run -- bench gen job --template 6 --tag dev                  # Generate JOB template 6 on the fly (imperative; needs DuckDB, downloads the 1.26 GB IMDb dump on first use)
cargo run -- bench gen lsqb --scale 0.1 --tag dev                  # Generate an LSQB benchmark on the fly (imperative; downloads and checks a 4.0 MB .tar.zst; `--scale example` is vendored and downloads nothing)
cargo run -- bench gen rmat --scale 16 --tag dev                   # Generate an R-MAT synthetic graph benchmark on the fly (imperative; scale 1 to 26, edge factor 16 and Graph500 skew by default; nothing is downloaded)
```
