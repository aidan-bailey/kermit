# kermit-rdf

The RDF/SPARQL pipelines that generate WatDiv and LUBM benchmarks on the fly, and the cache contract (`generator`, `META_SCHEMA_VERSION`, `OUTDATED_BEFORE`) every generator shares. `README.md` and `ARCHITECTURE.md` ("RDF/SPARQL Pipelines") describe the pipelines; `docs/benchmarks/WATDIV.md`, `docs/benchmarks/LUBM.md` and `src/lubm/README.md` the workloads. This file holds the rules.

## Boundaries

- **This crate depends on `kermit-bench` only. Never add `kermit-ds` or `kermit-parser`.** Its link to the query layer is textual: `sparql::translator` emits a Datalog string into the generated `benchmark.yml`, which the binary parses at `bench run` time, and it never constructs a relation. If a type seems to need either crate, the pipeline boundary has moved; a generator that writes relations itself belongs in `kermit-generate`.
- **Both pipelines are thin `generator::Generator` impls over one orchestrator, `generator::process_artifacts`**; a third RDF generator implements the trait rather than copying the sequence.
- `kermit/tests/translator_round_trip.rs` parses and validates every emitted rule (the 14 LUBM queries and adversarial names), since this crate cannot depend on `kermit-parser`.

## The cache contract

- **A generator change that alters output under a fixed spec bumps `generator::META_SCHEMA_VERSION` and adds a per-kind floor to `OUTDATED_BEFORE`**, so old caches show as `stale` (`MetaHeader::outdated_reason`) and `bench run` refuses them with `BenchError::OutdatedCache` instead of passing them as hits. A matching `spec_hash` alone is not a hit. `kermit-generate`'s generators follow the same rule.
- **`yaml_emit::write_benchmark_yaml` writes `generator: None` into the cache-side `benchmark.yml`**; provenance lives in `meta.json`'s `spec_hash`. Code reasoning about provenance reads the workspace YAML through `load_all_benchmarks(&root)` (as `describe_benchmark_status` in `kermit/src/main.rs` does), never the merged definition.
- **A generator's output is a pure function of its spec**: never iterate a `HashMap` or `HashSet` into output, or each generation gets its own dictionary ids, row order and query constants. LUBM's entailment emits the distinct input triples in input order, then the derived ones sorted.
- `yaml_emit` writes a query's `expected` only when the generator knows it from code that shares nothing with the joins.

## WatDiv

- **The 12 committed `benchmarks/watdiv-stress-{100,1000}-*.yml` snapshots are produced by `scripts/watdiv-preprocess/` (Python); never edit them by hand.** Their `c<dict-id>` constants are tied to one preprocessor run's dictionary, so the YAMLs, `dict.parquet` and every per-predicate parquet are regenerated and re-uploaded together, never mixed across runs. `watdiv-stress-default.yml` is a hand-written generator YAML, not a snapshot. `kermit/tests/watdiv_correctness.rs` loads a committed mini fixture, so no Python runs at test time.
- **SPARQL variable names**: `sparql::bindings::var_name` maps `?name` to `V_<escaped name>` (ASCII letters and digits as written, `_` → `__`, any other character → `_x<hex>_`), so the mapping is injective and always a parser variable; emitted queries and CSV headers read `V_x`. The Python preprocessor's `_var_name` (`scripts/watdiv-preprocess/watdiv_preprocess/sparql_translator.py`) mirrors it: change both together, then regenerate the committed snapshots, since `scripts/watdiv_stress_sample.py` requires the preprocessor's output to be byte-identical to them.
- **The vendored binary writes only to stdout in all three modes** (`-d <model> <scale>`, `-s <model> <data> <max-q-size> <q-count>`, `-q <model> <query-file> <count> <recurrence>`); `driver::invoke` captures it and splits on `#end` lines (`split_on_end_markers`). It emits no `.desc` cardinality sidecars, so WatDiv queries carry no `expected`.
- **Both WatDiv workloads seed an empty relation for any query predicate the generated data lacks** (`seed_missing_predicates`, `src/pipeline.rs`), because `-d` and `-q` are independent draws. WatDiv seeds from the clock at 1-second granularity, so back-to-back generations are byte-identical unless spaced more than 1 s apart.
- `tests/e2e_watdiv.rs` and `kermit/tests/cli_watdiv_gen.rs` skip on non-Linux / non-x86_64 hosts and where bwrap cannot bind `/usr/share/dict/words`; on NixOS run them in the dev shell, which provides `libstdc++` and bubblewrap. `KERMIT_NO_BWRAP` is a boolean (clap's `FalseyValueParser`: unset, `0`, `false`, `no`, `off` or empty keep bwrap).
- The vendor directory is committed: `vendor/watdiv/bin/Release/watdiv` (force-added past the inert `**/watdiv` ignore rule) with its `MODEL.txt`, `files/` and `VERSION`.

## LUBM

- **`bench gen lubm` runs the vendored `vendor/lubm-uba/lubm-uba.jar` with `-f NTRIPLES --consolidate Maximal --compress`**, gunzips `Universities.nt.gz`, then forward-chains the Univ-Bench TBox (`lubm::entailment`) before partitioning. JDK 8 must be on `PATH` (the flake provides it). `lubm/driver::gunzip` drops the two document-self triples (`<>` subject) per file that strict N-Triples parsers reject.
- **The entailment rule list is hard-coded to Univ-Bench** (subClassOf, subPropertyOf, `subOrganizationOf` transitivity, the `hasAlumnus` / `degreeFrom` inverse, `Chair` from `headOf`); it is not a general OWL reasoner. The entailed data is not byte-identical to anything UBA produces, but it is a pure function of the jar's output.
- **The 14 queries are committed verbatim** at `queries/lubm/q*.sparql` (paper Appendix A), embedded by `include_str!`; their LUBM(1, 0) reference cardinalities are written as `expected` only when `lubm_reference_applies(scale, seed, start_index)` (scale 1, seed 0, start index 0).
- **The vendored jar's SHA-256 is the authoritative pin** (recorded in `meta.json`); rebuild it only by `vendor/lubm-uba/REGENERATE.md`, since another JDK may shift its bytes.
