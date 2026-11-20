---
name: add-benchmark
description: Use when adding a benchmark to kermit - a new benchmark YAML, a dataset or workload, a new scale, skew, seed, template or scale factor of an existing generator (watdiv, watdiv-basic, lubm, snap, h2o, job, lsqb, rmat), or a new generator kind. Classifies the job, then follows the matching recipe; for a new kind it writes a design note and implements in phases that can be resumed.
---

<!-- Maintainers: cite repo paths workspace-relative and code items as
`path/to/file.rs::item`; kermit/tests/skill_paths.rs checks that each exists. -->

# Adding a benchmark to kermit

A benchmark is a `benchmarks/<name>.yml` file and, when it is generated, the
code that writes its relations. There are three jobs, which differ by days of
work, so classify before writing anything.

## 1. Classify

Ask these in order and stop at the first yes.

1. **Does an existing kind already produce this data at some setting?** The
   kinds are the variants of `kermit-bench/src/definition.rs::GeneratorSpec`:
   `watdiv`, `watdiv-basic`, `lubm`, `snap`, `h2o`, `job`, `lsqb`, `rmat`. A
   new scale, skew, seed, row order, template, scale factor or query subset is
   a new YAML for that kind: **path 2**, read `instance.md`.
2. **Are the relations fixed files** (CSV or Parquet) that can be committed or
   downloaded, with fixed queries? **Path 1**, read `static.md`.
3. Otherwise code has to produce the relations: **path 3**, read `kind.md`.

Tell the person which path and why, in a sentence or two, and wait for them to
agree before writing any file. If `docs/specs/` already holds a design note
for this kind (a `*-benchmark-design.md` with a conformance table whose "Done"
column is partly filled), path 3 is being resumed: read the "Resuming" section
of `kind.md`.

| Path | What lands | Rust changes |
|---|---|---|
| 1 static | a YAML, maybe data files, a README row | none |
| 2 instance | a YAML, a spec-hash pin, README rows | one test table |
| 3 kind | spec, generator, kind, YAML, tests, docs (R-MAT: about 4,600 lines over 31 files) | many |

## 2. Rules for every path

- **Answer counts.** Every query carries an `expected` count when a source that
  shares no code with kermit's joins exists, and the benchmark is checked with
  `kermit bench probe <name> -i all -a all`, which verifies every query on
  every (structure, algorithm) cell before one timed build and run. Never copy
  kermit's own output into `expected`.
- **The shared cache.** Trial generation and probes run under a scratch cache:
  `export XDG_CACHE_HOME=$(mktemp -d)`. Ask the person before writing their
  real cache (`~/.cache/kermit`) or before a download over about 100 MB (JOB's
  1.26 GB IMDb dump, LSQB at scale factor 10 and up).
- **Toolchain.** The workspace pins nightly Rust (`rust-toolchain.toml`).
  `rustfmt.toml` uses nightly-only options, so format with nightly rustfmt:
  `direnv exec . cargo fmt --all` where the Nix dev shell is set up, else
  `cargo +nightly fmt --all`. Stable rustfmt rewrites dozens of files.
- **Final checks.** CI's gate, run before the last commit whenever Rust
  changed (paths 2 and 3):

  ```sh
  cargo test --workspace
  RUSTFLAGS=-Dwarnings cargo clippy --all-targets
  cargo +nightly fmt --all --check
  RUSTDOCFLAGS=-Dwarnings cargo doc --workspace --no-deps
  ```

- **Commits.** Stage and commit by path (`git add <paths>`), never
  `git add -A` or `git commit -a`.
- **Other benchmarks.** Do not edit another benchmark's YAML, data or
  generator while adding one, except as step 2 of `kind.md` allows.

## 3. Where things are

- `benchmarks/README.md`: the YAML schema, field by field, and the list of
  committed YAMLs.
- `docs/benchmarks/README.md`: the layout every benchmark doc follows, the
  index and the cross-benchmark comparison matrix.
- `docs/benchmarks/`: one doc per benchmark family; read the one for the kind
  at hand.
- `kermit/CLAUDE.md` ("Entry points and validation", "Generated benchmarks")
  and `kermit-algos/CLAUDE.md` ("Steps around planning"): query validation,
  the placeholder rewrite, access extraction, index planning and declarative
  generator YAMLs, which every benchmark is subject to; `kermit-rdf/CLAUDE.md`
  and `kermit-generate/CLAUDE.md` for the generator cache rules.
- `examples.md`: three kinds that went through the recipe, by decision.
