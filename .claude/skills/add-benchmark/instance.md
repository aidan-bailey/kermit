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
file to its doc comment's list. The printer writes each entry on one line;
format with nightly rustfmt (`SKILL.md`, Toolchain) to get the table's layout.
Then `cargo test -p kermit-bench --test spec_hashes` passes.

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
