# `add-benchmark` Skill Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Commit a project skill, `.claude/skills/add-benchmark/`, that classifies and walks every way of adding a benchmark to kermit, move the benchmark recipe out of CLAUDE.md into it, and guard its citations with a cargo test.

**Architecture:** A short router (`SKILL.md`) classifies the job and loads one of three path files (`static.md`, `instance.md`, `kind.md`); `kind.md` becomes the single home of the generated-benchmark recipe and runs it as a design note plus five resumable phases, with `design-note.md` as the note's template and `examples.md` as worked cases. CLAUDE.md keeps a pointer and three invariants. `kermit/tests/skill_paths.rs` checks every backticked repo path and `path::item` citation in the skill.

**Tech Stack:** Markdown (Claude Code project skill), Rust integration test (std + `tempfile`, already a dev-dependency of `kermit`).

**Spec:** `docs/specs/2026-11-11-add-benchmark-skill-design.md` (commit `f4225e83`).

**Execution:** inline (executing-plans), in the loom worktree `aidanb/rmat`. Builds and test runs go through `loom job` here; the commands themselves are plain cargo.

---

## File structure

| File | Responsibility | Task |
|---|---|---|
| `kermit/tests/skill_paths.rs` | the citation guard: every cited path and code item exists | 1 |
| `.claude/skills/add-benchmark/SKILL.md` | frontmatter; classify; rules for every path; pointers | 2 |
| `.claude/skills/add-benchmark/static.md` | path 1 | 3 |
| `.claude/skills/add-benchmark/instance.md` | path 2 | 4 |
| `.claude/skills/add-benchmark/kind.md` | path 3: phases, resuming, the recipe (steps 0–9) | 5 |
| `.claude/skills/add-benchmark/design-note.md` | path 3's note template | 5 |
| `.claude/skills/add-benchmark/examples.md` | H2O, LSQB, R-MAT worked cases | 6 |
| `CLAUDE.md` | recipe sections → pointer + invariants; Priorities item 4 clause | 7 |
| `benchmarks/README.md`, `docs/benchmarks/README.md`, `kermit/src/kinds/mod.rs` | references follow the recipe | 7 |

**Citation rule (all skill files):** a repo path is written workspace-relative in backticks (`kermit-bench/src/definition.rs`); a code item as `path/to/file.rs::item` or `path/to/file.rs::Type::item`. Placeholders use `<…>`. Sibling skill files are cited bare (`kind.md`), which the guard skips.

---

### Task 1: The citation guard (failing first)

**Files:**
- Create: `kermit/tests/skill_paths.rs`

- [ ] **Step 1: Write the test file**

```rust
//! The `add-benchmark` skill (`.claude/skills/add-benchmark/`) cites repo
//! paths and code items. This test checks that each still exists, so a
//! renamed file or function cannot leave the skill pointing at nothing.
//!
//! A backticked token is a repo path when its first `/`-separated segment is
//! a top-level entry of the workspace (`kermit-bench`, `docs`, `CLAUDE.md`,
//! …). A code item is cited as `path/to/file.rs::item` (or
//! `path/to/file.rs::Type::item`): the file must exist and every `::`
//! segment after it must occur in the file as a whole word. Tokens holding
//! whitespace, `<`, `*`, `{` or `YYYY` are commands or placeholders and are
//! skipped, as is anything inside a fenced code block.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the kermit crate sits in the workspace")
        .to_path_buf()
}

/// The names of `root`'s entries, without the build directory.
fn top_level_entries(root: &Path) -> BTreeSet<String> {
    fs::read_dir(root)
        .unwrap_or_else(|e| panic!("{}: {e}", root.display()))
        .map(|entry| entry.expect("a directory entry").file_name().to_string_lossy().into_owned())
        .filter(|name| name != "target")
        .collect()
}

/// A Markdown file's text outside fenced code blocks.
fn prose(markdown: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The text of every single-backtick span.
fn backticked(text: &str) -> impl Iterator<Item = &str> { text.split('`').skip(1).step_by(2) }

fn is_placeholder(token: &str) -> bool {
    token.is_empty()
        || token.chars().any(char::is_whitespace)
        || ["<", "*", "{", "YYYY"].iter().any(|mark| token.contains(mark))
}

/// Whether `word` occurs in `text` with no identifier character either side.
fn contains_word(text: &str, word: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

/// Every citation in `file` that names a missing path or item.
fn problems(root: &Path, top: &BTreeSet<String>, file: &Path) -> Vec<String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let mut found = Vec::new();
    for token in backticked(&prose(&text)) {
        if is_placeholder(token) {
            continue;
        }
        let (path, items) = match token.split_once(".rs::") {
            | Some((stem, items)) => (format!("{stem}.rs"), items.split("::").collect()),
            | None => (token.trim_end_matches('/').to_string(), Vec::new()),
        };
        if !top.contains(path.split('/').next().unwrap_or_default()) {
            continue;
        }
        let full = root.join(&path);
        if !full.exists() {
            found.push(format!("{}: `{token}`: {path} does not exist", file.display()));
            continue;
        }
        if items.is_empty() {
            continue;
        }
        let source = fs::read_to_string(&full).unwrap_or_else(|e| panic!("{path}: {e}"));
        for item in items {
            if !contains_word(&source, item) {
                found.push(format!("{}: `{token}`: `{item}` does not occur in {path}", file.display()));
            }
        }
    }
    found
}

#[test]
fn every_path_and_item_the_skill_cites_exists() {
    let root = workspace_root();
    let skill = root.join(".claude/skills/add-benchmark");
    let top = top_level_entries(&root);
    let mut files: Vec<PathBuf> = fs::read_dir(&skill)
        .unwrap_or_else(|e| panic!("{}: {e}", skill.display()))
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    assert!(
        files.iter().any(|file| file.ends_with("SKILL.md")),
        "{} has no SKILL.md",
        skill.display()
    );
    let found: Vec<String> = files.iter().flat_map(|file| problems(&root, &top, file)).collect();
    assert!(
        found.is_empty(),
        "the add-benchmark skill cites what does not exist:\n{}",
        found.join("\n")
    );
}

/// The checker itself: it reports a missing file and a missing item, and
/// skips commands, placeholders, fenced code and tokens outside the workspace.
#[test]
fn the_checker_reports_missing_paths_and_items_only() {
    let root = tempfile::tempdir().expect("a temporary directory");
    fs::create_dir(root.path().join("src")).unwrap();
    fs::write(root.path().join("src/lib.rs"), "pub fn present() {}\npub fn presently() {}\n")
        .unwrap();
    let skill = root.path().join("skill.md");
    fs::write(
        &skill,
        "`src/lib.rs` `src/lib.rs::present` `src/lib.rs::absent` `src/gone.rs`\n\
         `cargo test -p x` `src/<kind>.rs` `elsewhere/x.rs` `src/lib.rs::presen`\n\
         ```\n`src/fenced.rs`\n```\n",
    )
    .unwrap();
    let top: BTreeSet<String> = ["src".to_string()].into();

    let found = problems(root.path(), &top, &skill);

    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found[0].contains("`absent` does not occur in src/lib.rs"), "{found:#?}");
    assert!(found[1].contains("src/gone.rs does not exist"), "{found:#?}");
    assert!(found[2].contains("`presen` does not occur in src/lib.rs"), "{found:#?}");
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `loom job run -d "skill_paths red" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths`

Expected: `the_checker_reports_missing_paths_and_items_only` passes; `every_path_and_item_the_skill_cites_exists` FAILS with a panic naming `.claude/skills/add-benchmark: No such file or directory`.

No commit yet: the guard lands with `SKILL.md` in Task 2, so no commit carries a red test.

---

### Task 2: `SKILL.md`, the router

**Files:**
- Create: `.claude/skills/add-benchmark/SKILL.md`

- [ ] **Step 1: Write the file**

````markdown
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
- `CLAUDE.md`, Gotchas: query validation, the placeholder rewrite, access
  extraction, index planning and declarative generator YAMLs, which every
  benchmark is subject to.
- `examples.md`: three kinds that went through the recipe, by decision.
````

- [ ] **Step 2: Run the guard**

Run: `loom job run -d "skill_paths green" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths`

Expected: both tests PASS (`test result: ok. 2 passed`).

- [ ] **Step 3: Commit**

```bash
git add kermit/tests/skill_paths.rs .claude/skills/add-benchmark/SKILL.md
git commit -m "feat(skill): add-benchmark's router, guarded by a citation test" -- kermit/tests/skill_paths.rs .claude/skills/add-benchmark/SKILL.md
```

---

### Task 3: `static.md`, path 1

**Files:**
- Create: `.claude/skills/add-benchmark/static.md`

- [ ] **Step 1: Write the file**

````markdown
# Path 1: a static benchmark

A static benchmark is one YAML file in `benchmarks/` that names its relations
(files) and its queries (Datalog rules). The schema is in
`benchmarks/README.md`; the smallest working example is
`benchmarks/triangle.yml`.

## 1. Relations

- **Small files** (up to a few MB): commit them as CSV or Parquet under
  `benchmarks/data/<name>/` and read them with `path:`, which is
  workspace-relative and read in place, never copied. The file stem must match
  the relation's `name`. The benchmark then runs offline on a cold cache, as
  `benchmarks/triangle.yml` does. Add `sha256:` (64 lowercase hex, from
  `sha256sum`) so `bench fetch` can re-check the file.
- **Large files**: `url:` to a Parquet file and a pinned `sha256:`. Before
  relying on a URL, fetch it once under a scratch cache (section 4). Do not
  copy the ZivaHub host the Oxford YAMLs use: it answers non-browser clients
  with a challenge page instead of the file.

## 2. Queries

One `queries[]` entry per query: `name`, `description`, `query` (one Datalog
rule, `Q(X, Z) :- r(X, Y), s(Y, Z).`) and `expected`. Every rule is validated
before anything is read, and a rejected one exits 1 naming the benchmark and
the query. The rules:

- Head terms are distinct variables, and every head variable appears in the
  body.
- Each atom names a relation of this file, with one term per column.
- A constant is `c<digits>`, a dictionary id: it filters the relation while its
  index is built.
- `_` is an unused variable with bag semantics: `Q(X) :- edge(X, _)` returns one
  row per edge, not one per distinct `X`.
- Reading a symmetric relation reversed (`edge(D, A)` beside `edge(A, D)`)
  builds a second index of it; write the atoms the same way round.

CLAUDE.md's Gotchas give the detail: "Query validation and fallible entry
points", "Placeholder rewrite", "Access extraction" and "Index planning".

## 3. `expected`

Each count comes from something that shares no code with kermit's joins:
DuckDB over the same files, a figure the dataset publishes, or a count by hand
for tiny data. When there is no such source, leave `expected` out and say why
in the query's `description`; `bench probe` then reports the count unverified.

## 4. Check

```sh
export XDG_CACHE_HOME=$(mktemp -d)
cargo run --release -- bench list                         # the benchmark is listed
cargo run --release -- bench fetch <name>                 # downloads match their sha256
cargo run --release -- bench probe <name> -i all -a all   # every cell answers every expected
```

## 5. Docs and commit

- Add a line for the file to the file-layout list in `benchmarks/README.md`.
- A benchmark with a dataset of its own and several queries also gets
  `docs/benchmarks/<NAME>.md`, in the layout `docs/benchmarks/README.md`
  defines, and an entry in that file's index.
- Commit the YAML, any data files and the docs by path.
````

- [ ] **Step 2: Run the guard**

Run: `loom job run -d "skill_paths static" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths`

Expected: PASS.

- [ ] **Step 3: Commit**

```bash
git add .claude/skills/add-benchmark/static.md
git commit -m "feat(skill): add-benchmark path 1, a static YAML" -- .claude/skills/add-benchmark/static.md
```

---

### Task 4: `instance.md`, path 2

**Files:**
- Create: `.claude/skills/add-benchmark/instance.md`

- [ ] **Step 1: Write the file**

````markdown
# Path 2: a new YAML for an existing kind

Use this when an existing generator kind already produces the data at some
setting: a new scale, skew, seed, row order, template, scale factor or query
subset. No Rust changes except the spec-hash pin.

## 1. Read the kind

- Its spec struct in `kermit-bench/src/definition.rs` (`WatdivSpec`,
  `WatdivBasicSpec`, `LubmSpec`, `SnapSpec`, `H2oSpec`, `JobSpec`, `LsqbSpec`,
  `RmatSpec`): its fields, their defaults and what `validate` rejects. The
  flags of `kermit bench gen <kind> --help` spell the same keys.
- Its doc in `docs/benchmarks/`: cost per size (memory, disk, download, time),
  what is committed already, and whether queries carry `expected`.

## 2. Write the YAML

`benchmarks/<name>.yml`, whose file stem equals `name` and whose `name` is not
taken. Give only the keys that differ from the defaults: every key is part of
the spec's hash, and a default left out keeps the file short.

```yaml
name: rmat-uniform-s16
description: "R-MAT at scale 16 (2,097,152 rows), uniform skew, all four queries"
generator:
  kind: rmat
  scale: 16
  a: 0.25
  b: 0.25
  c: 0.25
```

`cargo run -- bench list` now shows it as `not generated`.

## 3. Pin its spec hash

Every committed generator YAML's spec hash is pinned, so a refactor of the spec
types cannot move one unnoticed. Print the table, never type a hash:

```sh
cargo test -p kermit-bench --test spec_hashes -- --ignored --nocapture
```

Copy the new file's `(file, hash)` entry into `COMMITTED` in
`kermit-bench/tests/spec_hashes.rs` (the table is sorted by file name), raise
`kermit-bench/tests/spec_hashes.rs::COMMITTED_SPEC_COUNT` by one and add the
file to its doc comment's list. Then `cargo test -p kermit-bench --test
spec_hashes` passes.

## 4. Generate and check

Ask the person first when the kind's doc says the generation downloads more
than about 100 MB or needs a tool (JOB: DuckDB and the 1.26 GB IMDb dump; LUBM:
JDK 8; WatDiv: its vendored binary and bubblewrap).

```sh
export XDG_CACHE_HOME=$(mktemp -d)
cargo run --release -- bench probe <name> -i all -a all
```

`bench probe` generates the data on first use and verifies every query against
the `expected` the generator wrote, on every cell. WatDiv writes no `expected`,
so its probe verifies nothing; its doc says why.

## 5. Docs and commit

- Add the file to the file-layout list in `benchmarks/README.md`.
- If the kind's doc in `docs/benchmarks/` lists its committed YAMLs, add the
  new one there.
- Commit the YAML, `kermit-bench/tests/spec_hashes.rs` and the docs by path,
  after the final checks in `SKILL.md`.

## Warnings

- **Editing a committed YAML** changes its spec hash: every cache of it then
  fails with `SpecDrift` until `bench run --force`, and its pin must move. Add a
  new file instead, unless the old one is wrong.
- **Names.** `bench gen` names its outputs `<kind>-<setting>-<tag>` and refuses
  a tag whose name matches a committed YAML. Name a YAML after what it measures
  (`rmat-uniform-s16`), not like a `bench gen` output.
````

- [ ] **Step 2: Run the guard**

Run: `loom job run -d "skill_paths instance" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths`

Expected: PASS.

- [ ] **Step 3: Commit**

```bash
git add .claude/skills/add-benchmark/instance.md
git commit -m "feat(skill): add-benchmark path 2, a YAML for an existing kind" -- .claude/skills/add-benchmark/instance.md
```

---

### Task 5: `kind.md` (the recipe) and `design-note.md`

**Files:**
- Create: `.claude/skills/add-benchmark/kind.md`
- Create: `.claude/skills/add-benchmark/design-note.md`

The recipe steps are CLAUDE.md's "Adding a generated benchmark" steps 0–9 as of `fc167300`, with each code site rewritten as a `path::item` citation. CLAUDE.md's copy is removed in Task 7.

- [ ] **Step 1: Write `kind.md`**

````markdown
# Path 3: a new generator kind

This file is the recipe for a generated benchmark, the contract every kind
follows (CLAUDE.md, Priorities item 4). Each kind has one spec struct in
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
fill it, let the person review it, and commit it. Its "Done" cell for step 0
gets that commit's hash.

### Phases 1–5

Each phase ends with its checks, a commit by path, the "Done" cells of its
steps set to the commit's short hash (committed with the note in the next
phase's first commit, or alone), and a pause for the person to review.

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
   field table in `benchmarks/README.md`; in `CLAUDE.md`, a `bench gen <kind>`
   line in Build Commands, an entry in Benchmark Reference Docs, and the kind
   lists (the `kermit-generate` architecture entry, the declarative-generator
   gotcha); this file's kind list (at the top); in `ARCHITECTURE.md`, the
   `kermit-generate` tree line and its two paragraphs, the generator-driven
   kind list and the `bench gen` kind lists; in
   `docs/specs/benchmarking-architecture.md`, its `bench gen` kind lists; a
   "Generate … (`bench gen <kind>`)" section in `USAGE.md`; a line in
   `README.md`'s `bench gen` block; and `kermit-generate/src/generator.rs`'s
   `KIND` doc when the kind is a `kermit-generate` one. Name the kinds rather
   than count them ("each kind", not "the eight kinds"): a count changes with
   every kind and is where two kinds landing in parallel collide.

Do **not** change other kinds' generators while adding one (CLAUDE.md,
Priorities item 6), except to move shared code out of them as step 2
describes.
````

- [ ] **Step 2: Write `design-note.md`**

````markdown
# Design-note template (path 3)

Copy this to `docs/specs/YYYY-MM-DD-<kind>-benchmark-design.md` in Phase 0 and
replace every `<…>`. The "Done" column is filled phase by phase; `kind.md`'s
"Resuming" section reads it.

---

# <Name> as a generated benchmark (`kind: <kind>`)

Status: design note for the `add-benchmark` skill, written YYYY-MM-DD.

## Summary

<Two to four sentences: the data, the queries, where `expected` comes from,
and what kermit's measurements gain from it.>

## Decisions

| # | Decision | Chosen | Why |
|---|---|---|---|
| D1 | Crate | <`kermit-generate` or `kermit-rdf`> | <why> |
| D2 | Answer counts | <oracle, bitmap, independent system, published figures, or none> | <why it shares no code with the joins> |
| D3 | Reproducibility | <pinned downloads, in-repo random streams, row order> | <why the output is a pure function of the spec> |
| D4 | Shared code | <none, or what moves from which kind into which module> | <why> |
| D5 | Spec, name and defaults | <fields and defaults; `bench_name` pattern; first committed YAML> | <why> |
| D6 | Costs | <memory, disk, download, time at the sizes worth running> | <how estimated> |

## Conformance

One row per step of `kind.md`'s recipe. "Where" names the files and items; a
step that does not apply says why. "Done" holds the short hash of the commit
that met the step.

| Step | Where it is met | Phase | Done |
|---|---|---|---|
| 0 Classify | <D1> | 0 | <this note's commit> |
| 1 Spec | <`kermit-bench/src/definition.rs`: …> | 2 | |
| 2 Generator | <module, shared-code move if any> | 1, 3 | |
| 3 Answer counts | <D2's code> | 3 | |
| 4 Reproducibility | <D3's code; golden test> | 3 | |
| 5 Kind | <`kermit/src/kinds/<kind>.rs` and the dispatch sites> | 4 | |
| 6 YAML | <`benchmarks/<name>.yml`> | 4 | |
| 7 Tests | <the three test files> | 3, 4 | |
| 8 Afterwards | <the golden test's doc comment> | 5 | |
| 9 Docs | <the doc sites of step 9> | 5 | |

## Out of scope

<What this kind deliberately leaves out, and why.>
````

- [ ] **Step 3: Run the guard**

Run: `loom job run -d "skill_paths kind" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths`

Expected: PASS. A failure names the citation; fix the citation (the code is the truth), not the test.

- [ ] **Step 4: Commit**

```bash
git add .claude/skills/add-benchmark/kind.md .claude/skills/add-benchmark/design-note.md
git commit -m "feat(skill): add-benchmark path 3, the generated-benchmark recipe and its design note" -- .claude/skills/add-benchmark/kind.md .claude/skills/add-benchmark/design-note.md
```

---

### Task 6: `examples.md`

**Files:**
- Create: `.claude/skills/add-benchmark/examples.md`

- [ ] **Step 1: Write the file**

````markdown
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
````

- [ ] **Step 2: Run the guard**

Run: `loom job run -d "skill_paths examples" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths`

Expected: PASS.

- [ ] **Step 3: Commit**

```bash
git add .claude/skills/add-benchmark/examples.md
git commit -m "feat(skill): add-benchmark's worked examples, H2O, LSQB and R-MAT" -- .claude/skills/add-benchmark/examples.md
```

---

### Task 7: CLAUDE.md and the references follow the recipe

**Files:**
- Modify: `CLAUDE.md` (Priorities item 4, line 19; the sections "Adding a static benchmark" and "Adding a generated benchmark", lines 359–379)
- Modify: `benchmarks/README.md:306`
- Modify: `docs/benchmarks/README.md:135-136`
- Modify: `kermit/src/kinds/mod.rs:290-291`

- [ ] **Step 1: Replace the two recipe sections in CLAUDE.md**

Run (a scratch script outside the worktree):

```bash
python3 - <<'EOF'
p = 'CLAUDE.md'
s = open(p).read()
start = s.index('### Adding a static benchmark\n')
end = s.index('## Benchmark Reference Docs\n')
new = '''### Adding a benchmark

Use the `add-benchmark` skill (`/add-benchmark` in Claude Code). It classifies the job and holds the recipes, which are this extension point's contract (Priorities item 4): `.claude/skills/add-benchmark/kind.md` for a new generator kind (steps 0–9, run as a design note and five phases), `.claude/skills/add-benchmark/instance.md` for a new YAML of an existing kind, and `.claude/skills/add-benchmark/static.md` for a static YAML. An agent that cannot run skills reads those files directly. Three invariants hold on every path:

- `kermit-rdf` never depends on `kermit-ds`: a generator that writes its relations itself belongs in `kermit-generate`.
- Every `expected` comes from code that shares nothing with the joins (an oracle, a bitmap, an independent system, a published count), never from kermit's own output.
- A generator's output is a pure function of its spec: no clock, thread order or hash-map order; in-repo random numbers; digest-pinned downloads.

`kermit/tests/skill_paths.rs` checks that every path and code item the skill cites exists.

'''
s = s[:start] + new + s[end:]
old4 = 'The recipe is the contract; deviations need justification.'
assert s.count(old4) == 1
s = s.replace(old4, old4 + ' The benchmark recipe lives in the `add-benchmark` skill (`.claude/skills/add-benchmark/`), not in this file.')
open(p, 'w').write(s)
EOF
grep -n "Adding a generated benchmark\|Adding a static benchmark\|this recipe's intro" CLAUDE.md
```

Expected: the `grep` prints nothing.

- [ ] **Step 2: Point the two READMEs at `kind.md`**

```bash
python3 - <<'EOF'
for p, old, new in [
    ('benchmarks/README.md',
     'follow "Adding a generated benchmark" in `CLAUDE.md`.',
     'follow the generated-benchmark recipe in `.claude/skills/add-benchmark/kind.md` (the `/add-benchmark` skill in Claude Code, whose `instance.md` covers a YAML for an existing kind).'),
    ('docs/benchmarks/README.md',
     'This is step 9 ("Docs") of "Adding a generated benchmark" in `CLAUDE.md`, whose',
     'This is step 9 ("Docs") of the generated-benchmark recipe in\n`.claude/skills/add-benchmark/kind.md`, whose'),
]:
    s = open(p).read()
    assert s.count(old) == 1, (p, old)
    open(p, 'w').write(s.replace(old, new))
EOF
```

- [ ] **Step 3: Name the recipe's file in the marker-test message**

In `kermit/src/kinds/mod.rs`, replace

```rust
            "the `kind` values of the committed benchmarks/*.yml and the `bench gen` subcommands \
             differ: a kind needs a subcommand and a committed YAML (recipe steps 5 and 6)"
```

with

```rust
            "the `kind` values of the committed benchmarks/*.yml and the `bench gen` subcommands \
             differ: a kind needs a subcommand and a committed YAML (recipe steps 5 and 6, \
             .claude/skills/add-benchmark/kind.md)"
```

- [ ] **Step 4: Check nothing else cites the old sections**

Run: `git grep -n 'Adding a generated benchmark\|Adding a static benchmark' -- ':!docs/specs' ':!docs/superpowers'`

Expected: no output (historical specs under `docs/specs/` keep their citations).

- [ ] **Step 5: Format, then run the guard and the kinds tests**

```bash
direnv exec . cargo fmt --all
loom job run -d "skill_paths" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths
loom job run -d "kinds unit tests" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit kinds::
```

Two runs, because a name filter applies to every target in one run and would filter out `skill_paths`'s tests. Expected: `skill_paths` 2 passed; the `kinds::` unit tests pass (more than zero run).

- [ ] **Step 6: Commit**

```bash
git add CLAUDE.md benchmarks/README.md docs/benchmarks/README.md kermit/src/kinds/mod.rs
git commit -m "docs: the benchmark recipe moves into the add-benchmark skill" -- CLAUDE.md benchmarks/README.md docs/benchmarks/README.md kermit/src/kinds/mod.rs
```

---

### Task 8: Prove the guard can fail

Everything is committed, so a mutant is restored with `git checkout -- <file>`.

- [ ] **Step 1: A renamed item**

```bash
sed -i 's|kermit/src/materialize.rs::kind_name`|kermit/src/materialize.rs::kind_names`|' .claude/skills/add-benchmark/kind.md
grep -c 'materialize.rs::kind_names`' .claude/skills/add-benchmark/kind.md   # expect 1: the mutant applied
loom job run -d "skill_paths mutant item" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths
```

Expected: FAIL, naming `kind.md`, the token `kermit/src/materialize.rs::kind_names` and "`kind_names` does not occur in kermit/src/materialize.rs".

- [ ] **Step 2: A moved file**

```bash
git checkout -- .claude/skills/add-benchmark/kind.md
sed -i 's|`kermit-bench/src/cache.rs::download_verified`|`kermit-bench/src/cached.rs::download_verified`|' .claude/skills/add-benchmark/examples.md
grep -c 'cached.rs::download_verified' .claude/skills/add-benchmark/examples.md   # expect 1
loom job run -d "skill_paths mutant path" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths
```

Expected: FAIL with "kermit-bench/src/cached.rs does not exist".

- [ ] **Step 3: Restore and re-run**

```bash
git checkout -- .claude/skills/add-benchmark/examples.md
git status --short .claude/   # expect no output
loom job run -d "skill_paths restored" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test skill_paths
```

Expected: PASS.

---

### Task 9: Exercise each path by hand

New project skills load at session start, so this session follows the files by reading them rather than through the `Skill` tool. Nothing in this task is committed.

- [ ] **Step 1: Classification.** Read `SKILL.md` section 1 and classify:
  - "add the Oxford uniform s7 dataset from these two Parquet files" → path 1;
  - "add an R-MAT YAML at scale 14 with mild skew" → path 2;
  - "add LDBC's Graphalytics datagen as a benchmark" → path 3.

  Expected: each lands on the path given, by the first question that answers yes.

- [ ] **Step 2: Path 2 end to end, then discard.** Following `instance.md`, write `benchmarks/rmat-trial.yml` (`kind: rmat`, `scale: 8`), then:

  ```bash
  export XDG_CACHE_HOME=$(mktemp -d)
  loom job run -d "rmat-trial probe" -- direnv exec . env CARGO_INCREMENTAL=0 XDG_CACHE_HOME=$XDG_CACHE_HOME cargo run -p kermit -- bench probe rmat-trial -i all -a all
  rm benchmarks/rmat-trial.yml; rm -rf "$XDG_CACHE_HOME"
  ```

  Expected: every report row verified (the probe exits 0 and prints each cell's verified count). Any step `instance.md` lacks, or a command it gives that fails, is fixed in `instance.md` and committed.

- [ ] **Step 3: Path 3, Phase 0 only, then discard.** Following `kind.md`'s Phase 0 for a throwaway kind (a 2-D grid graph generator), fill a copy of `design-note.md` in the scratchpad directory. Expected: every question in Phase 0 maps onto a row of the note's Decisions table, and every recipe step onto a row of its Conformance table. A mismatch is fixed in `kind.md` or `design-note.md` and committed.

---

### Task 10: Final gate

- [ ] **Step 1: Run CI's checks**

```bash
direnv exec . cargo fmt --all --check
loom job submit -d "skill: clippy + doc" -- direnv exec . sh -c 'CARGO_INCREMENTAL=0 RUSTFLAGS=-Dwarnings cargo clippy --all-targets && CARGO_INCREMENTAL=0 RUSTDOCFLAGS=-Dwarnings cargo doc --workspace --no-deps'
loom job submit --after N -d "skill: workspace tests" -- direnv exec . env CARGO_INCREMENTAL=0 cargo test --workspace
```

`N` is the job number the first `submit` prints. Expected: fmt prints nothing; both jobs exit 0; the test log has no `FAILED`.

- [ ] **Step 2: Confirm the tree**

Run: `git status --short` — expected: no output. `git log --oneline f4225e83..HEAD` — expected: the commits of Tasks 2–7 (plus any Task 9 fixes).
