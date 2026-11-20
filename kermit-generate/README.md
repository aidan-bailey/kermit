# kermit-generate

The non-RDF benchmark generators and the layer they share. A generator writes its relations itself through `kermit-ds`'s `ParquetWriter`, which is why this crate exists apart from `kermit-rdf` (see `ARCHITECTURE.md`, "Non-RDF Generators"). Rules for working here are in [`CLAUDE.md`](CLAUDE.md).

## The shared layer

- `generator.rs`: the `Generator` trait (`KIND`, `Extras`, `target`, `generate`).
- `sink.rs`: `RelationSink`, which writes each relation one-shot (`write`), streamed (`open` → `RelationWriter::write_batch` → `finish`) or with every relation open at once (`open_many` → `RelationWriters::write_batch` → `finish`, for one streaming pass over an archive), over `ParquetWriter` (`<name>.parquet.part`, renamed on finish; bytes independent of batching).
- `run.rs`: `run`, which deletes the old `meta.json`, checks the extras and the queries, writes `benchmark.yml` (`file://` URLs and each relation's sha256) and then `meta.json`.
- `meta.rs`: `GeneratedMeta<E>`, which implements `kermit-rdf`'s `GeneratorMeta`, so discovery, drift and `bench list` treat these caches like `kermit-rdf`'s.
- `output_dir.rs`: `output_dir`, which resolves `bench gen`'s `--output-dir`.
- `rng.rs` (crate-private): SplitMix64, which `h2o` and `rmat` draw from.
- `graph/`: SNAP's query layer and its count oracle (`graph/counts.rs`), which `snap` re-exports and `rmat` counts with.

## Generators

| Module | Files | Doc |
|---|---|---|
| `h2o` | `h2o/mod.rs` (the generator), `h2o/rng.rs` (its random streams), `h2o/keys.rs` (the key columns) | `docs/benchmarks/H2O.md` |
| `snap` | `snap.rs` (the parser and generator) | `docs/benchmarks/SNAP.md` |
| `job` | `job/mod.rs` (the generator), `job/translate.rs` (JOB's SQL to relations and rules over `sqlparser`), `job/duckdb.rs` (the DuckDB CLI), `job/raw.rs` (the shared raw IMDb cache), `job/pins.rs` (its pinned digests) | `docs/benchmarks/JOB.md` |
| `lsqb` | `lsqb/mod.rs` (the generator and its one streaming pass over a pinned LDBC archive), `lsqb/pins.rs` (the archive digests, the embedded example and LSQB's published counts), `lsqb/schema.rs` (the table-to-relation mapping and the four rules), `lsqb/csv.rs` (the row parser) | `docs/benchmarks/LSQB.md` |
| `rmat` | `rmat/mod.rs` (the generator), `rmat/plan.rs` (the validated plan), `rmat/draw.rs` (the R-MAT draw) | `docs/benchmarks/RMAT.md` |
