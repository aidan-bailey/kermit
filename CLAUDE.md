# CLAUDE.md

Guidance for Claude Code in this repository. Each crate's own rules are in its `CLAUDE.md`; step-by-step procedures are in [`docs/claude/`](docs/claude/INDEX.md).

## Project

Kermit is a Rust library for relational algebra research and benchmarking, the platform for a Masters thesis on the Leapfrog Triejoin across data structures: a Cargo workspace of 9 crates plus the Python analysis package `python/kermit-lab`. All keys are `usize` (dictionary-encoded), and the workspace has no `unsafe`. `ARCHITECTURE.md` describes the algorithms, structures, data flow and query processing.

## Priorities

These govern every change, in this order, and override stylistic instincts when they conflict.

1. **Test coverage for every algorithm × index-structure pair.** A new algorithm, structure, Layout alias, Config value or BuildMode extends `define_multiway_join_test_suite!` (or its `_with_config!` / `_for_build_mode!` forms) so the 16 standard join patterns run on every compatible combination under every optimiser; each Layout combination on a structure is its own variant, and every BuildMode also gets a test that it builds an equivalent structure (same contents and capacities, hence the same `HeapSize`). A change that adds a structure or algorithm without extending the suite is rejected. The required cells are listed in [`docs/claude/testing.md`](docs/claude/testing.md); the standard is [`docs/specs/optimization-standard.md`](docs/specs/optimization-standard.md).
2. **Human-readable implementations.** Algorithms in `kermit-algos` and structures in `kermit-ds` read like the paper that defines them: names from the literature, control flow mirroring the published pseudocode. An optimization that obscures this carries a comment justifying the cost it saves.
3. **Per-component documentation.** Every algorithm has `docs/algorithms/<name>.md`, every index structure `docs/data-structures/<name>.md`, every optimiser `docs/optimisers/<name>.md` and every engine `docs/engines/<name>.md`, each from its directory's `TEMPLATE.md`: representation or pseudocode, invariants, complexity of the trait methods (`insert` / `seek` / `open` / `up` for tries; `join_for_each` for algorithms), and a worked micro-example. They are for humans and complement `ARCHITECTURE.md`. An optimization adds an "Optimizations" subsection to its component's page.
4. **Extensibility via recognizable patterns.** Adding an algorithm, structure, optimiser, engine or optimization follows its recipe in `docs/claude/` exactly: same file paths, trait order, CLI wiring and test hooks. The recipe is the contract; a deviation states its justification. Benchmarks follow the `add-benchmark` skill.
5. **Robustness.** Prefer total functions at public API boundaries. Encode invariants in types where practical (`HeapSize`, `TrieIterator`, `JoinAlgo<DS>`, `ExecutedQuery` are precedents). Internal panics on broken invariants are acceptable (LFTJ's ascent assertion, "Iterator depth tracks triejoin depth" in `docs/algorithms/leapfrog-triejoin.md`).
6. **Scope discipline.** When the task is "add/fix algorithm X" or "add/fix index structure Y", do not touch siblings; a bug found in a sibling is filed separately, and a cross-cutting refactor is a separate change with explicit scope. Thesis benchmarks compare structures against each other, so silently changing a sibling invalidates prior measurements.

## Conventions for CLAUDE.md files

- **Rules go in a CLAUDE.md**: what to do, why in one clause, and what breaks otherwise. A rule that binds one crate goes in that crate's `CLAUDE.md`; this file keeps what binds the workspace.
- **Procedures go in `docs/claude/<task>.md`**, each linked from [`docs/claude/INDEX.md`](docs/claude/INDEX.md) and named here by a one-line rule saying when to follow it.
- **Facts go in a README or `ARCHITECTURE.md`; history goes in git.** Do not record dates, incidents or past designs in a CLAUDE.md.
- **Budgets**: this file at most 150 lines and 16,000 B; any other `CLAUDE.md` at most 100 lines and 20,000 B; no line over 1,200 B. `scripts/check-claude-md.sh` enforces them, checks every local link in a CLAUDE.md or `docs/claude/*.md`, and checks that `docs/claude/INDEX.md` lists every guide; CI and the flow gates run it.

## Commands

Run every command in the dev shell (below), and builds and test runs through `loom job`.

```bash
cargo build                                  # the workspace; the kermit binary links jemalloc
cargo build --release -p kermit --no-default-features  # a glibc (system allocator) binary, for allocator comparisons
cargo test                                   # everything; -p <crate> for one crate, a name filter for one test
cargo clippy --all-targets                   # CI sets RUSTFLAGS=-Dwarnings
cargo fmt --all                              # CI checks with -- --check
cargo doc --workspace                        # CI sets RUSTDOCFLAGS=-Dwarnings
cargo run -- bench run triangle -i all -a all -m iteration --verify  # one benchmark on the four cells
bash scripts/check-claude-md.sh              # the CLAUDE.md lint
```

- **To run, screen or generate a benchmark by hand, follow [`docs/claude/bench-commands.md`](docs/claude/bench-commands.md)**, one example per flag and kind.
- **Analysis is Python**: from `python/kermit-lab/`, `uv sync --group test`, `uv run kermit-lab --help` (a thin CLI over `kl.load` / `kl.plot`, e.g. `uv run kermit-lab <subcommand> bench-runs/*.json --out <path>`), `uv run pytest`.

## Toolchain and dev shell

- **Rust nightly**, pinned in `rust-toolchain.toml` (components clippy, miri, rust-analyzer, rustfmt). `rustfmt.toml` sets `unstable_features=true`, so only nightly rustfmt works.
- **Enter the dev shell through direnv: `direnv exec . <command>`.** The Nix flake provides nightly Rust, `git-cliff`, `cargo-expand`, Python 3.13, JDK 8, DuckDB, bubblewrap, `MIRIFLAGS` and `RUST_BACKTRACE` as CI sets them, and an `LD_LIBRARY_PATH` covering `libstdc++.so.6` / `libz.so.1` so uv's wheels load on NixOS. nix-direnv caches the shell for the main checkout's untracked `.envrc` (`use flake`, listed in `.git/info/exclude`); a loom worktree has none and loads that one, so a branch that changes `flake.nix` runs on the main checkout's shell until it merges. With no `.envrc` above the working directory, direnv runs the command on the host's `PATH` (stable cargo) without a word.
- **Never run `nix develop --command`**: each run leaves a `/tmp/nix-shell.*` directory behind, where nix-direnv deletes its own.
- **Never run `cargo fmt` outside the dev shell**: stable rustfmt rewrites 30+ files instead of warning. `cargo +nightly fmt --all` works only with rustup's nightly.
- **The flake's nightly must track CI's**: the flake resolves `nightly` through the `rust-overlay` input pinned in `flake.lock`, while CI resolves it fresh (`dtolnay/rust-toolchain`), so a stale lock gives another rustfmt, and comment re-wrapping (`wrap_comments`, `comment_width=80`) is where they diverge: a green local `cargo fmt --check` beside a red CI. Run `nix flake update rust-overlay` before trusting a local fmt run, and expect a bump to surface new clippy lints.

## CI

The PR gate (`.github/workflows/pr.yml`; `build.yml` runs the same on push to master): `cargo test`, `cargo clippy --all-targets` and `cargo doc --workspace` with warnings as errors, `cargo fmt --all -- --check`, the `python` job (kermit-lab's pytest with `KERMIT_BIN` set, including the real-binary contract test) and the `claude-md` job. `engines.yml` builds the engine features. Every job sets `RUST_BACKTRACE=1`.

- **Doc comments are linted by clippy's `doc_markdown`** under `-Dwarnings`: backtick code-like identifiers (`CamelCase`, `snake_case`, paths) or clippy fails, which rustdoc does not catch. Verify a comment- or doc-only change with `cargo doc` (intra-doc links) and `cargo clippy`, not the full suite.
- **No Miri job**: the workspace has no `unsafe`. The first `unsafe` brings the Miri job back in the same change; until then nothing checks it. The `cfg_attr(miri, ignore = …)` gates in tests are inert but kept, and `MIRIFLAGS="-Zmiri-disable-isolation" cargo miri test -p <crate>` works by hand.
- **Not published**: `publish = false` is inherited by every crate. `release.yml` creates a `v<kermit version>` tag and a git-cliff release (`cliff.toml`, from conventional commits) whenever `kermit/Cargo.toml`'s version has none. The old crates.io copies are stale; never treat them as a baseline.

## Code style

- `rustfmt.toml` sets `max_width=100`, `trailing_comma="Vertical"`, `imports_granularity="One"`, `group_imports="StdExternalCrate"`, `match_arm_leading_pipes="Always"`. Run `cargo fmt --all` (in the dev shell) before committing.
- **Errors follow each crate's convention**: `thiserror` in `kermit-bench`, hand-written enums with manual `Display` / `Error` in `kermit-ds`, `anyhow::Result` in the binary.
- Unit tests live inline in `#[cfg(test)]` blocks, integration tests in each crate's `tests/`.

## Crates

| Crate | Holds | Rules |
|---|---|---|
| `kermit-iters` | iterator traits, `Tuples`, `TupleView` / `Filter`, `ChainLinks` | [CLAUDE.md](kermit-iters/CLAUDE.md) |
| `kermit-derive` | `#[derive(IntoTrieIter)]` | none of its own |
| `kermit-parser` | the Datalog parser (winnow); names match `[A-Za-z][A-Za-z0-9_]*` | none of its own |
| `kermit-ds` | `TreeTrie`, `ColumnTrie`, `HashTrie`, `HashIndex`, the `Relation` traits | [CLAUDE.md](kermit-ds/CLAUDE.md) |
| `kermit-algos` | LFTJ, Hash Triejoin, the binary hash join, optimisers, planning | [CLAUDE.md](kermit-algos/CLAUDE.md) |
| `kermit-bench` | benchmark YAML, discovery, downloads, cache | [CLAUDE.md](kermit-bench/CLAUDE.md) |
| `kermit-rdf` | WatDiv and LUBM pipelines, the generator cache contract | [CLAUDE.md](kermit-rdf/CLAUDE.md) |
| `kermit-generate` | H2O, SNAP, JOB, LSQB and R-MAT generators | [CLAUDE.md](kermit-generate/CLAUDE.md) |
| `kermit` | the CLI binary, `kermit::db`, bench runners, reports, engines | [CLAUDE.md](kermit/CLAUDE.md) |
| `python/kermit-lab` | analysis over the JSON reports | [CLAUDE.md](python/kermit-lab/CLAUDE.md) |

- **Keep the dependency flow**: `kermit-iters` / `kermit-derive` → `kermit-ds`; `kermit-iters` / `kermit-parser` → `kermit-algos`; `kermit-bench` → `kermit-rdf`; `kermit-ds` / `kermit-bench` / `kermit-rdf` / `kermit-parser` → `kermit-generate`; everything → `kermit`. `kermit-iters`, `kermit-parser` and `kermit-bench` stay leaves; `kermit-algos` takes `kermit-ds` as a dev-dependency only; `kermit-rdf` depends on `kermit-bench` alone.

## Guides

- **Adding an index structure**: follow [`docs/claude/add-index-structure.md`](docs/claude/add-index-structure.md).
- **Adding a join algorithm**: follow [`docs/claude/add-join-algorithm.md`](docs/claude/add-join-algorithm.md).
- **Adding a query (variable-order) optimiser**: follow [`docs/claude/add-query-optimiser.md`](docs/claude/add-query-optimiser.md).
- **Adding a join-order optimiser**: follow [`docs/claude/add-join-order-optimiser.md`](docs/claude/add-join-order-optimiser.md).
- **Adding an external engine**: follow [`docs/claude/add-external-engine.md`](docs/claude/add-external-engine.md).
- **Adding a Layout, Config or BuildMode**: follow [`docs/claude/add-optimization.md`](docs/claude/add-optimization.md).
- **Writing a test or adding a suite cell**: follow [`docs/claude/testing.md`](docs/claude/testing.md).
- **Adding a benchmark**: use the `add-benchmark` skill (`.claude/skills/add-benchmark/`; an agent that cannot run skills reads its `kind.md`, `instance.md` or `static.md` directly; `kermit/tests/skill_paths.rs` checks every path it cites). On every path: `kermit-rdf` never depends on `kermit-ds`; every `expected` comes from code that shares nothing with the joins; a generator's output is a pure function of its spec (no clock, thread order or hash-map order; in-repo random numbers; digest-pinned downloads).

## Workspace gotchas

- **Every `kermit bench` run writes a JSON report** to `bench-runs/{kind}-{unix-millis}.json` (gitignored; `--report-json <PATH>` overrides). The schema and every key are in `docs/specs/bench-report-schema.md`.
