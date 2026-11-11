# Worked examples

Three kinds that went through the recipe in `kind.md`, by the decision each
one shows. Read the cited files for the code; nothing is copied here.

## H2O: the smallest kind (`kind: h2o`)

- **Crate**: `kermit-generate`, in `kermit-generate/src/h2o/` (the generator,
  its random numbers, its key columns). No download and no tool, so its kind
  uses `kermit/src/kinds/mod.rs::NoTools`.
- **Answer counts**: a bitmap over the keys (`kermit-generate/src/h2o/keys.rs`),
  checked against a brute-force join by
  `kermit-generate/tests/h2o.rs::expected_counts_equal_a_brute_force_join`.
- **Reproducibility**: one SplitMix64 stream per (column, step), in
  `kermit-generate/src/h2o/rng.rs` over the shared `kermit-generate/src/rng.rs`;
  pinned by `kermit-generate/tests/h2o.rs::the_reference_plan_matches_its_golden_digests`.
- **Doc**: `docs/benchmarks/H2O.md`.

## LSQB: a downloading kind (`kind: lsqb`)

- **Crate**: `kermit-generate`, in `kermit-generate/src/lsqb/` (the generator,
  its pins, the table-to-relation schema, the row parser). Its kind takes a
  mirror flag with an environment fallback (`kermit/src/kinds/lsqb.rs`).
- **Answer counts**: LSQB's published counts, pinned in
  `kermit-generate/src/lsqb/pins.rs`, independent of kermit.
- **Reproducibility**: every archive's SHA-256 pinned in the same file and
  fetched through `kermit-bench/src/cache.rs::download_verified`; the smallest
  scale factor is vendored, so CI generates it offline.
- **Shared layer, extended additively**: one streaming pass over the archive
  feeds every relation through
  `kermit-generate/src/sink.rs::RelationSink::open_many`, added as its own step
  with its own tests.
- **Tests**: the closed-proxy guard, `kermit/tests/cli_lsqb_gen.rs::Sandbox`.
- **Doc**: `docs/benchmarks/LSQB.md`.

## R-MAT: a kind that takes code from others (`kind: rmat`)

- **Shared code moved first, unchanged**: SNAP's query layer and count oracle
  into `kermit-generate/src/graph/`, H2O's SplitMix64 into
  `kermit-generate/src/rng.rs`. SNAP's tests and H2O's golden digests passed
  unedited, which was the proof that neither benchmark's output changed.
- **Crate**: `kermit-generate`, in `kermit-generate/src/rmat/` (the generator,
  the validated plan, the draw).
- **Answer counts**: the shared oracle,
  `kermit-generate/src/graph/counts.rs::expected_counts`, checked against an
  independent dense-matrix count in `kermit-generate/tests/rmat.rs::dense_counts`.
- **Reproducibility**: integer quadrant thresholds (no floating point),
  deduplication by sort (never hash-map order), golden digests in
  `kermit-generate/tests/rmat.rs::the_reference_plan_matches_its_golden_digests`.
- **Design**: `docs/specs/2026-11-11-rmat-benchmark-design.md`, whose "Recipe
  conformance" table is the model for `design-note.md`.
- **Doc**: `docs/benchmarks/RMAT.md`.
