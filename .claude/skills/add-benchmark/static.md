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

The rules give the detail: "Entry points and validation" in
`kermit/CLAUDE.md`, and "Steps around planning" (the placeholder rewrite,
access extraction and index planning) in `kermit-algos/CLAUDE.md`.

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
