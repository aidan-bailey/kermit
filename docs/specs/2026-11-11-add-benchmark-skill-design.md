# An `add-benchmark` Claude Code skill, committed to the repo

Status: design approved 2026-11-11.

## Summary

A project skill at `.claude/skills/add-benchmark/` that guides anyone using plain
Claude Code (no loom, no flow, no work queue, no plugins) through adding a
benchmark to kermit. It routes between three jobs (a static YAML, a new YAML for
an existing generator kind, a new generator kind) and becomes the single home of
the benchmark recipe that CLAUDE.md holds today. CLAUDE.md keeps a short pointer
and three invariants. A cargo test checks that every repo path and code item the
skill cites still exists.

## Motivation

- CLAUDE.md's "Adding a generated benchmark" recipe is a contract, not a
  procedure: it lists what must exist, not how to get there in a session. The
  R-MAT and LSQB specs each had to build that procedure themselves (a
  recipe-conformance table, phases, decision lists).
- A new YAML for an existing kind (the R-MAT grid YAMLs, `lsqb-sf10.yml`,
  `job-N.yml`) has rules of its own (spec-hash pins, `COMMITTED_SPEC_COUNT`,
  `SpecDrift`) and no written procedure at all; `benchmarks/README.md` covers it
  in one sentence.
- Static and generated benchmarks are told apart in prose; the classification is
  where people go wrong.
- The recipe goes stale silently: step 9 and the kind count were wrong within
  one merge (fixed in `fc167300`).

## Decisions

| # | Decision | Chosen | Why |
|---|---|---|---|
| D1 | Scope | **All three paths**, behind one classification step | One entry point; classification is the step people get wrong; path 2 is the most common job ahead and is undocumented as a procedure |
| D2 | Where the recipe lives | **In the skill**; CLAUDE.md keeps a pointer and three invariants | One home for the procedure; CLAUDE.md, loaded by every session, gets shorter |
| D3 | Audience | **Plain Claude Code**: no loom, flow, work queue or plugins | The skill must stand alone: plain `cargo`, no `loom job`, no superpowers skills |
| D4 | Path 3 workflow | **Design note, then phased implementation, resumable from a checklist** | A kind is ~4,600 lines across ~31 files (R-MAT); sessions run out of context; the person reviews each phase; skipped steps are visible |
| D5 | Drift guard | **A cargo test that every cited path and code item exists** | Same mechanism as the kermit-lab `SCHEMA_VERSION` pin; catches renamed files and items in CI |
| D6 | Layout | **One skill: a short router plus one file per path** | One name; progressive disclosure (a static YAML never loads the 10-step recipe); `kind.md` is the recipe's one home |

## Layout

```
.claude/skills/add-benchmark/
  SKILL.md          the router: classify, then pick a path; rules shared by every path
  static.md         path 1: a static YAML
  instance.md       path 2: a new YAML for an existing kind
  kind.md           path 3: the recipe (steps 0–9), the phases, resuming
  design-note.md    path 3's design-note template, with the conformance table
  examples.md       worked examples: H2O, LSQB, R-MAT
```

## `SKILL.md` (the router)

**Frontmatter.** `name: add-benchmark`. The description triggers on adding a
benchmark, dataset or workload; a new benchmark YAML; a new scale, skew or
template of an existing generator; a new generator kind. Invocable as
`/add-benchmark` and by Claude from the description.

**Body (about 80 lines), no recipe steps:**

1. **Classify** (the recipe's step 0), three questions in order:
   - Does an existing kind (`watdiv`, `watdiv-basic`, `lubm`, `snap`, `h2o`,
     `job`, `lsqb`, `rmat`) already produce this data at some setting? Path 2,
     `instance.md`.
   - Otherwise, are the relations fixed files to download or commit, with fixed
     queries? Path 1, `static.md`.
   - Otherwise code must produce the data: path 3, `kind.md`, which then splits
     `kermit-generate` (writes its relations itself) from `kermit-rdf` (runs an
     external RDF tool; never depends on `kermit-ds`).

   The skill states its classification and the reason, and waits for the person
   to confirm before writing anything.
2. **Rules every path shares:**
   - Every query carries an `expected` count when a source independent of the
     joins exists, verified with `kermit bench probe <name> -i all -a all`.
   - Trial generation runs under a scratch `XDG_CACHE_HOME`. The skill asks
     before writing `~/.cache/kermit` or starting a download over about 100 MB.
   - Nightly toolchain (`rust-toolchain.toml`); `cargo fmt` needs nightly
     rustfmt: `direnv exec . cargo fmt --all` where the dev shell exists, else
     `cargo +nightly fmt --all`.
   - Final checks, CI's gate: `cargo test`; `RUSTFLAGS=-Dwarnings cargo clippy
     --all-targets`; `cargo fmt --all --check`; `RUSTDOCFLAGS=-Dwarnings cargo
     doc --workspace`.
   - Stage and commit by path, never `git add -A`.
3. **Pointers** to `examples.md`, to `docs/benchmarks/README.md` (the layout of a
   benchmark doc) and to `benchmarks/README.md` (the YAML schema), linked rather
   than restated.

## `static.md` (path 1)

1. **Relations.** Small files are committed under `benchmarks/data/<name>/` and
   read through `path:` (as `benchmarks/triangle.yml`), so the benchmark runs
   offline on a cold cache. Large ones use `url:` with a pinned `sha256`. The
   skill checks that a URL actually downloads before relying on it.
2. **Queries.** Written in Datalog and checked against the query rules: head
   terms are distinct variables; constants are `c<digits>`; `_` keeps bag
   semantics (one row per match); a symmetric relation is read as `edge(A, D)`,
   not `edge(D, A)`, which would build a second index. The rules are stated
   briefly, with a pointer to CLAUDE.md's query-validation gotchas.
3. **`expected`.** From a source that shares no code with kermit's joins:
   DuckDB, a published figure, or a hand count for tiny data. Otherwise the
   field is omitted and the YAML's description says why. Kermit's own output is
   never copied into `expected`.
4. **Checks.** `kermit bench list` (discovered), `kermit bench fetch <name>`
   (digests), `kermit bench probe <name> -i all -a all` (every cell answers
   `expected`).
5. **Docs.** A row in `benchmarks/README.md`'s file list.

## `instance.md` (path 2)

1. **Spec.** Read the kind's spec struct in `kermit-bench/src/definition.rs`
   and its doc `docs/benchmarks/<KIND>.md`; write `benchmarks/<name>.yml` with a
   `generator:` block giving only the keys that differ from the defaults.
2. **Pins.** Raise `COMMITTED_SPEC_COUNT` in `kermit-bench/tests/spec_hashes.rs`
   and add the new hash to its `COMMITTED` table, printed by
   `print_committed_spec_hashes` (`cargo test -p kermit-bench --test
   spec_hashes -- --ignored --nocapture`), never typed by hand.
3. **Trial generation and checks.** Generate under a scratch `XDG_CACHE_HOME`
   (asking first for a large download), then `kermit bench probe <name> -i all
   -a all`. The generator supplies `expected`; a kind without counts (WatDiv)
   shows so in the probe.
4. **Docs.** A row in `benchmarks/README.md`; and, where
   `docs/benchmarks/<KIND>.md` lists its committed YAMLs (JOB, LSQB), the new
   one there.
5. **Warnings.** Changing a committed YAML's parameters makes every cache of it
   `SpecDrift`, refused without `--force`: prefer a new file. A name that
   collides with a `bench gen` output is refused at runtime.

## `kind.md` (path 3)

**The recipe.** CLAUDE.md's "Adding a generated benchmark" steps 0–9 move here
as they stand after `fc167300` (including step 2's rule for moving code out of
a sibling generator, and step 9's full list of doc sites), with the static
recipe's line on when no kind is needed. Step 9's "this recipe's intro" kind
list becomes `kind.md`'s own kind list. Step numbers do not change, since code
and docs cite them.

**Phase 0, the design note.** One question at a time, the skill settles: the
crate (`kermit-generate` or `kermit-rdf`); where `expected` comes from; what
keeps the output reproducible; whether code moves out of a sibling generator;
naming and defaults; a rough memory and disk estimate. It fills
`design-note.md` into `docs/specs/YYYY-MM-DD-<kind>-benchmark-design.md`; the
person reviews it; it is committed.

**The conformance table**, in the note, one row per recipe step:

| Step | Where it is met | Phase | Done |
|---|---|---|---|
| 1 Spec | `kermit-bench/src/definition.rs`: `FooSpec`, `GeneratorSpec::Foo`, … | 2 | `abc1234` |

A step that does not apply says why in its "Where" cell.

**Phases 1–5**, in recipe order. Each ends with its crate-scoped checks, a
commit by path, the row's "Done" cell filled with that commit's hash by a
commit of the note alone (a commit cannot hold its own hash, so the note is
never behind the branch), and a pause for the person.

| Phase | Recipe steps | Checks |
|---|---|---|
| 1 Shared code (only if Phase 0 found any) | step 2's move | the sibling kind's tests and golden digests pass unedited |
| 2 Spec | 1, with temporary `bail!` arms in `materialize`'s exhaustive matches | `cargo test -p kermit-bench` |
| 3 Generator | 2, 3, 4, and step 7's `kermit-generate/tests/<kind>.rs` | `cargo test -p kermit-generate` |
| 4 Kind, YAML, end-to-end | 5, 6, the rest of 7 (temporary arms replaced) | `cargo test -p kermit --test <kind>_generate --test cli_<kind>_gen`; `cargo test -p kermit-bench --test spec_hashes` |
| 5 Docs and gate | 9; step 8's rule written into the golden test's doc | the final checks of `SKILL.md` |

**Resuming.** On `/add-benchmark` when a note for the kind exists, or when the
person says "continue", the skill reads the note and starts at the first row
whose "Done" cell holds no commit. It first checks that every recorded commit is
in `git log`, so a reset branch is not mistaken for finished work.

## `design-note.md`

The template Phase 0 fills: a summary; the decisions (crate, answer counts,
reproducibility, shared code, naming and defaults, costs) each with its reason;
the conformance table with all ten rows present and "Done" empty; an
out-of-scope list.

## `examples.md`

Three short worked cases, each naming its Phase 0 decisions and the files where
they landed, without copying code:

- **H2O**, the smallest kind: in-repo SplitMix64 streams per step, `expected`
  from a bitmap count, golden digests.
- **LSQB**, a downloading kind: pinned archive digests, LSQB's published counts
  as `expected`, extending the shared layer additively
  (`RelationSink::open_many`), the proxy guard in download tests.
- **R-MAT**, a kind that takes code from others: SNAP's query layer and H2O's
  SplitMix64 moved unchanged into `graph` and `rng`, exact counts from the
  shared oracle cross-checked by an independent dense-matrix count.

## CLAUDE.md and other references

- "Adding a static benchmark" and "Adding a generated benchmark" become one
  section, "Adding a benchmark": the pointer to `/add-benchmark`; the file
  paths, for readers who cannot run a skill (`kind.md` is the contract for a new
  kind; `static.md` and `instance.md` for YAML-only benchmarks); and three
  invariants: `kermit-rdf` never depends on `kermit-ds`; `expected` comes from
  code that shares nothing with the joins; a generator's output is a pure
  function of its spec.
- Priorities item 4 gains one clause: the benchmark recipe lives in
  `.claude/skills/add-benchmark/kind.md`.
- The Gotchas, the Benchmark Reference Docs list and the `bench gen` Build
  Commands stay as they are.
- `benchmarks/README.md` ("Adding a new benchmark") and
  `docs/benchmarks/README.md` (its step-9 sentence) point at `kind.md`.
- The error in `kermit/src/kinds/mod.rs` that cites "recipe steps 5 and 6" keeps
  the step numbers and adds the path.
- Earlier specs that cite the CLAUDE.md recipe are historical records and stay.

## Guard test (`kermit/tests/skill_paths.rs`)

- Reads every `.md` file under `.claude/skills/add-benchmark/`.
- Extracts each backticked token that is a repo path, meaning its first segment
  is a top-level entry of the workspace (`kermit-bench/`, `docs/`,
  `benchmarks/`, …); each must exist.
- A code item is cited as `path/to/file.rs::item`; the file must exist and
  `item` must occur in it.
- Tokens containing `<` or `YYYY` are placeholders and are skipped.
- A failure names the skill file, the token, and what is missing.
- The skill's own text follows the citation rule: code sites are written as
  `path::item`, so the test can check them.

## Testing

- `skill_paths.rs` runs in `cargo test`, so CI gates the skill's citations.
- The skill is exercised by hand once per path before landing: classify three
  sample requests (an Oxford-style static file, an R-MAT grid YAML, a new kind);
  write a throwaway path-2 YAML under a scratch cache and run it to the probe,
  then discard it; start path 3 to the end of Phase 0 on a throwaway kind and
  check the note against `design-note.md`, then discard it.

## Out of scope

- Skills for adding index structures, algorithms or optimisers.
- Any loom, flow or `.claude/flow.toml` change.
- A scaffolding script or code generator: the skill writes files itself.
- Changing any benchmark, generator or test besides the reference updates above
  and the new guard test.
