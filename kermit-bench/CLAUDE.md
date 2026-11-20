# kermit-bench

Benchmark definitions (the YAML schema and each generator kind's spec struct), discovery, downloads and the cache. A leaf crate with no internal dependencies; Criterion execution lives in the `kermit` binary. `ARCHITECTURE.md` ("Benchmarking") and `benchmarks/README.md` describe the schema; this file holds the rules. To add a benchmark, use the `add-benchmark` skill.

## Rules

- **Stay a leaf**: no dependency on another kermit crate. `kermit-rdf` and `kermit-generate` depend on this crate, not the reverse.
- **A kind's spec struct is both its YAML block and its `bench gen` flag set** (`clap::Args` behind this crate's `clap` feature, which only `kermit` enables), so a flag and the YAML key it mirrors cannot drift apart; `GeneratorSpec` wraps them. Do not enable `clap` from another crate.
- **`GeneratorSpec::spec_hash` is what decides a cache hit**: every committed spec hash is pinned by `tests/spec_hashes.rs`, so a change to a spec struct's serialisation changes every hash and needs that test's pins moved on purpose.
- **Downloads stream.** Never read a download with `Response::bytes()`: reqwest's blocking `timeout` (30 s here) bounds the header wait and each body read, so a streamed download fails only when it stalls, while `bytes()` waits on the whole body under one 30 s timeout and fails mid-transfer on a large file.
- **A file pinned by its digest goes through `cache::download_verified(url, dest, sha256)`**: it streams into `<dest>.part` while hashing and renames onto `dest` only once the digest matches (SNAP's `.gz`, JOB's IMDb dump, LSQB's archives). `ensure_cached`'s relation downloads share the same core (`fetch_checked`) and add the Parquet `PAR1` check and their optional digest. A failed download removes its `.part` and leaves `dest` as it was.
- **Errors**: `thiserror`. A 4xx/5xx or a stalled body is `BenchError::Download`, a digest mismatch `BenchError::Integrity`, whose `subject` is `relation '<name>'` or `file '<name>'`.
- **Relation integrity**: `RelationSource.sha256` is optional. `ensure_cached` checks a declared digest before anything reaches the cache path, and `bench fetch` re-hashes cached and committed files (`cache::verify_integrity`); `bench run` never hashes, so a timed run pays no hashing.
- **Discovery treats a cache subdirectory as a generated benchmark only when it holds both `benchmark.yml` and `meta.json`** (`discovery::load_all_benchmarks_with_cache`); `meta.json` is written last as the commit marker, so a half-written cache is never a hit. A cache entry overrides a workspace YAML of the same name, which leaves the merged definition with `generator: None`.
