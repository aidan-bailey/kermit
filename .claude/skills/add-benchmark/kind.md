# Path 3: a new generator kind

This file is the recipe for a generated benchmark, the contract every kind
follows (`CLAUDE.md`, Priorities item 4). Each kind has one spec struct in
`kermit-bench/src/definition.rs`, which is both its YAML block and its
`bench gen` flag set, and one `kermit/src/kinds/mod.rs::BenchmarkKind` impl in
`kermit/src/kinds/` that `bench gen` and `bench run`'s regeneration share
(design: `docs/specs/2026-11-10-generated-benchmark-recipe-design.md`). The
kinds today: `watdiv`, `watdiv-basic`, `lubm`, `snap`, `h2o`, `job`, `lsqb`,
`rmat`.

Not this path: relations that are files to download or commit (`static.md`),
or data an existing kind already produces (`instance.md`).

## How to run it

A kind is thousands of lines, more than one session holds, so the work is a
design note and then five phases, each ending in a commit the next session can
find.

### Phase 0: the design note

Settle these with the person, one question at a time, before any code:

1. **Crate**: `kermit-generate` (the generator writes its relations) or
   `kermit-rdf` (it runs an external RDF tool and partitions N-Triples).
2. **Answer counts**: where every query's `expected` comes from (step 3).
3. **Reproducibility**: what makes the output a pure function of the spec
   (step 4): pinned downloads, in-repo random numbers, fixed row order.
4. **Shared code**: whether the generator needs code another kind's generator
   holds, and so moves it first (step 2).
5. **Name and defaults**: the spec's fields, their defaults, the
   `bench_name` (`<kind>-<setting>-<tag>`), the first committed YAML.
6. **Costs**: memory, disk, download and time at the sizes worth running.

Copy `design-note.md` to `docs/specs/YYYY-MM-DD-<kind>-benchmark-design.md`,
fill it, let the person review it, and commit it. Then write that commit's
short hash into step 0's "Done" cell and commit the note alone. A commit cannot
hold its own hash, so every hash is recorded by a small commit right after the
one it names, and the note is never behind the branch.

### Phases 1–5

Each phase ends with its checks, a commit by path, then the "Done" cells of its
steps set to that commit's short hash in a commit of the note alone, and a
pause for the person to review.

| Phase | Recipe steps | Checks |
|---|---|---|
| 1 Shared code, only if Phase 0 found any | step 2's move | the other kind's tests and golden digests pass unedited |
| 2 Spec | 1, with temporary `bail!` arms in the binary's exhaustive matches | `cargo test -p kermit-bench` |
| 3 Generator | 2, 3, 4, and step 7's `kermit-generate/tests/<kind>.rs` | `cargo test -p kermit-generate` |
| 4 Kind, YAML, end-to-end | 5, 6 and the rest of 7; the temporary arms replaced | `cargo test -p kermit --test <kind>_generate --test cli_<kind>_gen` and `cargo test -p kermit-bench --test spec_hashes` |
| 5 Docs and gate | 9, and step 8's rule written into the golden test's doc comment | the final checks in `SKILL.md` |

### Resuming

When `/add-benchmark` runs and a design note for the kind exists, or the person
says to continue:

1. Read the note.
2. Check that every hash in its "Done" column is in `git log`. A missing one
   means the branch was reset: tell the person and stop.
3. Start at the first step whose "Done" cell is empty, in its phase.

## The recipe

Follow the steps in order; the compiler or a test names a missed site.

0. **Classify.** A generator that writes its relations itself:
   `kermit-generate`. A generator that runs an external RDF tool and
   partitions its N-Triples: `kermit-rdf`, which never gains a `kermit-ds`
   dependency.
1. **Spec.** `<Kind>Spec` in `kermit-bench/src/definition.rs`: a
   `GeneratorSpec` variant and a `From`, serde defaults, `validate` (reached
   through `kermit-bench/src/definition.rs::validate_generator`), clap
   attributes behind the `clap` feature (the binary enables it; `kermit-bench`
   must still build without it), value enums deriving `ValueEnum`. Every clap
   default equals its serde default, and a flag keeps the spelling of its YAML
   key. Add its committed YAMLs and its omitted-defaults form to
   `kermit-bench/tests/spec_hashes.rs`, so no spec hash moves. The new variant
   breaks the binary's exhaustive matches on `GeneratorSpec`
   (`kermit/src/materialize.rs::dispatch`,
   `kermit/src/materialize.rs::kind_name`) until step 5 adds the kind: land
   steps 1 and 5 together, or give those matches temporary arms that step 5
   replaces (LSQB's first story bailed with "the lsqb generator is not wired
   yet").
2. **Generator.** `kermit-generate/src/<kind>/` implementing
   `kermit-generate/src/generator.rs::Generator`, with `pub mod <kind>;` in
   `kermit-generate/src/lib.rs` and its own dependencies in
   `kermit-generate/Cargo.toml`; or a `kermit-rdf/src/generator.rs::Generator`
   over `kermit-rdf/src/generator.rs::process_artifacts`. When the shared layer
   (`kermit-generate/src/sink.rs::RelationSink`,
   `kermit-generate/src/run.rs::run`) cannot serve the generator, extend it
   additively, as its own step with its own tests, leaving every other
   generator's calls and output unchanged (LSQB's one-pass stream needed
   `kermit-generate/src/sink.rs::RelationSink::open_many`). When the generator
   needs code a sibling generator holds, move that code into a shared
   crate-level module without changing it, as its own first step, with the
   sibling's own tests and golden digests passing unedited as the proof, and
   never import from the sibling's module (R-MAT moved SNAP's query layer and
   count oracle into `kermit-generate/src/graph/` and H2O's SplitMix64 into
   `kermit-generate/src/rng.rs`).
3. **Answer counts.** Every query's `expected` comes from code that shares
   nothing with the joins: a counting module
   (`kermit-generate/src/graph/counts.rs::expected_counts`, which SNAP and
   R-MAT share), a bitmap (H2O's, in `kermit-generate/src/h2o/keys.rs`), an
   independent system (JOB's DuckDB count of each original query) or a
   published reference (LUBM(1, 0); LSQB's published counts, pinned in
   `kermit-generate/src/lsqb/pins.rs`). A kind without one says why in its doc
   (WatDiv).
4. **Reproducibility.** The output is a pure function of the spec: no
   dependence on the clock, thread order or hash-map order; random numbers from
   an in-repo generator (`rand`'s values change between versions); downloads
   through `kermit-bench/src/cache.rs::download_verified` with a pinned
   SHA-256; external queries with a pinned row order (`ORDER BY`); golden
   digests of a small plan as the pin.
5. **Kind.** `kermit/src/kinds/<kind>.rs`: a marker type and its
   `BenchmarkKind` impl (`KIND`, `Spec`, `Tools`, `Ready`, `bench_name`,
   `preflight`, `generate`; `kermit/src/kinds/mod.rs::NoTools` for a kind with
   no external tool; `preflight` creates and deletes no file), re-exported from
   `kermit/src/kinds/mod.rs`, then one line each in
   `kermit/src/bench/gen.rs::GenSubcommand` (the spec, the tools and
   `kermit/src/bench/gen.rs::GenTarget`, flattened) and
   `kermit-bench/src/definition.rs::validate_generator`, and the three sites
   that name the marker: `kermit/src/bench/gen.rs::run` (its `gen` call),
   `kermit/src/materialize.rs::dispatch` (its `regenerate` call) and
   `kermit/src/materialize.rs::kind_name`; the two tests' hand-written marker
   lists
   (`kermit/src/kinds/mod.rs::kinds_agree_across_yaml_cli_and_dispatch`,
   `kermit/src/kinds/mod.rs::tool_flags_name_their_environment_variables`)
   take a line too. The compiler and `kinds_agree_across_yaml_cli_and_dispatch`
   name a missed site.
6. **YAML.** At least one committed `benchmarks/<name>.yml` with a
   `generator:` block, its spec hash pinned as in `instance.md`.
7. **Tests.** `kermit-generate/tests/<kind>.rs` (what `run` leaves: files,
   `benchmark.yml`, `meta.json`; golden digests); `kermit/tests/<kind>_generate.rs`
   (a small fixture generated into
   `kermit/tests/common/generated.rs::bench_dir`, then
   `kermit/tests/common/generated.rs::assert_every_cell_answers_expected`,
   which runs `bench probe -i all -a all` under every optimiser and requires
   every query verified against its `expected` on every cell);
   `kermit/tests/cli_<kind>_gen.rs` (`XDG_CACHE_HOME`, `KERMIT_WORKSPACE`,
   `CRITERION_HOME`, a loopback HTTP server for downloads). A test that
   downloads makes every other host unreachable: `HTTPS_PROXY` and
   `HTTP_PROXY` at a closed loopback port (`http://127.0.0.1:9`), with
   `NO_PROXY=127.0.0.1` when it serves the bytes itself
   (`kermit/tests/cli_lsqb_gen.rs::Sandbox`; JOB's
   `kermit/tests/cli_job_gen.rs::no_network`), so a broken URL or mirror
   setting fails at once and offline instead of fetching the real file, on CI
   too (`kermit/tests/cli_snap_gen.rs` predates the rule and has no proxy
   guard). The loopback server exists twice (`kermit/tests/cli_snap_gen.rs`,
   `kermit/tests/cli_lsqb_gen.rs`); a third downloading kind first moves it
   into `kermit/tests/common/`, as a change of its own. A test that needs an
   external tool skips with a stderr line when it is absent, and the doc's
   Tests table says so.
8. **Afterwards.** When the output changes for an unchanged spec, bump
   `kermit-rdf/src/generator.rs::META_SCHEMA_VERSION` and add the kind's floor
   to `kermit-rdf/src/generator.rs::OUTDATED_BEFORE`, so old caches show as
   `stale` instead of passing as hits.
9. **Docs.** `docs/benchmarks/<NAME>.md` in the layout
   `docs/benchmarks/README.md` defines; its index entry and a comparison-matrix
   column with every row filled in `docs/benchmarks/README.md`; the kind's
   field table in `benchmarks/README.md`; a `bench gen <kind>` line in
   `docs/claude/bench-commands.md`; for a `kermit-generate` kind, its row in
   `kermit-generate/README.md` and its name in the crate's line of the root
   `CLAUDE.md`'s crate table; this file's kind list (at the top); in
   `ARCHITECTURE.md`, the `kermit-generate` tree line and its two paragraphs,
   the generator-driven kind list, the `bench gen` kind lists and an entry in
   the benchmark list under "Reference documents"; in
   `docs/specs/benchmarking-architecture.md`, its `bench gen` kind lists; a
   "Generate … (`bench gen <kind>`)" section in `USAGE.md`; a line in
   `README.md`'s `bench gen` block; and `kermit-generate/src/generator.rs`'s
   `KIND` doc when the kind is a `kermit-generate` one. Name the kinds rather
   than count them ("each kind", not "the eight kinds"): a count changes with
   every kind and is where two kinds landing in parallel collide.

Do **not** change other kinds' generators while adding one (`CLAUDE.md`,
Priorities item 6), except to move shared code out of them as step 2
describes.
