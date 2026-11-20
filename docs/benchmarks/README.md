# Benchmark reference

This directory contains reference docs for Kermit's generator-driven
benchmarks. For each benchmark, see its dedicated doc; for cross-benchmark
comparison, see the matrix below. The schema at the bottom of this file is
the canonical template every benchmark doc follows.

## Index

- [LUBM](LUBM.md) — 14 hand-designed queries over a synthetic OWL-Lite
  university ontology, including two clean triangle joins (Q2, Q9). The
  named-query workload Veldhuizen 2014 designed Leapfrog Triejoin to
  dominate.
- [WatDiv](WATDIV.md) — ~12 400 mechanically-generated stress queries per
  workload spanning star, snowflake, and chain shapes. The distributional
  counterpart to LUBM.
- [SNAP](SNAP.md) — real community graphs (Amazon, DBLP, YouTube) as one
  symmetric `edge` relation, with four graph-pattern queries (`triangle`,
  `path3`, `cycle4`, `clique4`) whose counts are exact. Walk semantics; the
  cyclic workload on real, skewed data.
- [H2O](H2O.md) — the join task of H2O.ai's db-benchmark: one fact table and three
  right-hand tables joined on integer keys, with three queries (`q1`, `q2`, `q5`)
  whose counts are exact. Acyclic key/foreign-key joins, the relational baseline;
  the same data can be written shuffled or sorted.
- [JOB](JOB.md) — the Join Order Benchmark: 113 multi-join queries (33
  templates) over a real IMDb snapshot, with each alias's filters applied
  at generation so kermit runs JOB's real joins. The join-ordering
  workload, and the natural evaluation of the cost-based optimiser and
  free per-query index orders.
- [LSQB](LSQB.md) — the Large-Scale Subgraph Query Benchmark over the LDBC
  social network: 17 binary and unary relations and four queries (`q1` to `q4`:
  a 9-join path, a 4-cycle, a triangle and a star) with LSQB's published counts
  as `expected`. The cyclic workload at a size ladder from 2 million to 260
  million rows (SF 0.1 to 10) and beyond.
- [R-MAT](RMAT.md) — synthetic R-MAT graphs (Chakrabarti, Zhan and Faloutsos,
  SDM 2004) as one symmetric `edge` relation, with SNAP's four graph-pattern
  queries (`triangle`, `path3`, `cycle4`, `clique4`) and exact counts. Skew
  (`a`, `b`, `c`) and size (`scale`, `edge_factor`) are parameters, so one
  generator covers in-cache to DRAM sizes at uniform to Graph500 skew; the
  thesis's scale and skew workload, which supersedes Oxford DSI.

## How every benchmark is run

Every benchmark here runs the same way (report schema 5). `bench run` reads each relation a query names once into a flat catalog and builds no structure at load. Each query then builds, and times as `build`, only the indexes its plan reads: an index is a relation filtered by the query's constants and repeated variables, with its columns in plan order, copied once from the catalog. A constant is therefore a filter on a build, not a view in the join. A benchmark whose queries carry constants (LUBM, WatDiv) builds smaller indexes than the whole relation; one without them (SNAP, H2O, JOB, LSQB, R-MAT) builds each relation whole, in plan order. See [`docs/specs/2026-10-22-per-query-index-build-design.md`](../specs/2026-10-22-per-query-index-build-design.md) and [`benchmarking-architecture.md`](../specs/benchmarking-architecture.md).

## Cross-benchmark comparison

Rows cluster by purpose: workload-shape rows describe what the workload
looks like; verification rows describe how a run is checked for correctness;
operational rows describe how it actually runs.

| Dimension | LUBM | WatDiv | SNAP | H2O | JOB | LSQB | RMAT |
|---|---|---|---|---|---|---|---|
| Query count per dataset | 14 | ~12 400 per stress file (12 committed files) | 4 per graph (`triangle`, `path3`, `cycle4`, `clique4`) | 3 per scale (`q1`, `q2`, `q5`) | 113 in 33 templates; one benchmark per template | 4 per scale factor (`q1` to `q4`); one benchmark per scale factor | 4 per graph (`triangle`, `path3`, `cycle4`, `clique4`), or any subset through `queries` |
| Authoring | Hand-designed for specific OWL features | Mechanically generated from templates | Four hand-chosen graph patterns over a downloaded real graph | Three of db-benchmark's join questions, each over its own projection of one synthetic fact table | Hand-written SQL (Leis et al. 2015), translated mechanically to Datalog | Four of LSQB's nine queries (Mhedhbi et al. 2021), written as rules over relations derived from an LDBC SNB export | SNAP's four graph patterns over a synthetic R-MAT graph, drawn from the SDM 2004 model |
| Predicate arity | All binary + unary type lookups | All binary | One relation, `edge`, binary | Unary and binary: `small`, `medium`, `big` and `x_id3` hold one key column, `x_id1` and `x_id2` two | Mixed: an alias's join columns, plus a carried `id` unless `id` is itself a join column | Unary and binary: 17 relations, one per edge label or message view; only `country`, `forum` and `tagclass` are unary | One relation, `edge`, binary |
| Inference required | OWL-Lite (subClassOf, subPropertyOf, transitivity, inverseOf, realisation) | None — data is pre-materialised | None — the edge list is symmetrised and cleaned, not inferred over | None — the keys are integers already | None — relational data; filters applied at generation | None — a table-to-relation mapping: `knows` symmetrised, the message views as unions | None — the graph is drawn, symmetrised and ordered, not inferred over |
| Triangle queries | **Q2, Q9 — explicit hand-designed** | Incidental (e.g. q0010 sharing a country variable) | **`triangle` and `clique4` explicit**; `cycle4` counts closed 4-step walks | None — all three queries are acyclic key/foreign-key joins | None designed — the workload targets join ordering over key/foreign-key joins | **`q3` explicit** (a triangle of `knows` edges inside one country); `q2` is a 4-cycle | **`triangle` and `clique4` explicit**; `cycle4` counts closed 4-step walks, as in SNAP |
| Self-joins | None | Yes (e.g. `friendof(V_v2, V_v2)`) | **Every query** (all atoms are `edge`) | None | Yes, through aliases (`info_type` under two aliases); no repeated variable within an atom | Yes: `q3` reads `city_ispartof_country`, `person_islocatedin_city` and `person_knows_person` three times each; no repeated variable within an atom | **Every query** (all atoms are `edge`) |
| Result oracle | Paper Table 3, manually transcribed | None — vendored binary emits no `.desc` | **Generator-computed `expected` for every query**, by an oracle that shares no code with the joins | **Generator-computed `expected` for every query**, from a bitmap count that shares no code with the joins; the tests check it against a brute-force join | **DuckDB `COUNT(*)` of each original query, independent of kermit** | **LSQB's published count for every query at every scale factor** (`expected-output.csv` at a pinned commit), independent of kermit | **Generator-computed `expected` for every query**, by SNAP's oracle, which shares no code with the joins; the tests check it against a dense-matrix count |
| Reproducibility | Deterministic per `(seed, scale)` | Non-deterministic; tag-based snapshots | Deterministic: the `.gz` is pinned by SHA-256; Parquet bytes are stable per build | Deterministic per `(scale, seed, order)` from an in-repo random-number generator; the generator is pinned by golden digests of a small plan; Parquet bytes are stable per build | Deterministic per `(template, dump, query commit)`; byte-identical regeneration; Parquet bytes are stable per build | Deterministic: the archive is pinned by SHA-256 (the `example` by its committed bytes); Parquet bytes are stable per build | Deterministic per `(scale, edge_factor, a, b, c, seed, order)` from an in-repo random-number generator; pinned by golden digests of a small plan; Parquet bytes are stable per build |
| Sandbox | — | bwrap required (or `--no-bwrap`) | — | — | — (DuckDB runs unsandboxed, under a 4 GB memory limit) | — | — |
| Vendored asset | Committed (~2.9 MB jar) | Committed (~360 KB binary) | None — downloaded from snap.stanford.edu (4–11 MB, SHA-256 checked) | None — generated by kermit, nothing downloaded | None — pinned by SHA-256, fetched on first use (1.26 GB dump) | Only the 879-byte `example` archive (Apache-2.0); every other archive is downloaded (4 MB to 13 GB, SHA-256 checked) | None — generated by kermit, nothing downloaded |
| Pipeline command | `kermit bench gen lubm` | `kermit bench gen watdiv` | `kermit bench gen snap` | `kermit bench gen h2o` | `kermit bench gen job` | `kermit bench gen lsqb` | `kermit bench gen rmat` |

Cell conventions: `—` for "inapplicable"; `None` when the value is genuinely
zero/empty (e.g. LUBM has no self-joins by design); bold marks a row's most
distinguishing value.

## Schema for benchmark docs

Each benchmark doc in this directory follows the schema below. The schema
serves two purposes: it makes the docs uniform enough to skim quickly, and
it gives contributors a checklist when adding a new generator-driven
benchmark.

### Required sections (in canonical order)

| # | Heading | Content |
|---|---|---|
| 1 | `# <NAME> (<expansion>)` | 1–2 paragraphs (~80–150 words): what it is, who introduced it (paper cite), why kermit uses it. Closing sentence positions it vs. siblings and links to the comparison matrix above. |
| 2 | `## How to run` | 1–3 `###` subsections: **Committed snapshots** (when applicable), **On-the-fly generation** (always), **Declarative YAML spec (commit-and-run)** (always). On-the-fly subsection contains a `Flag \| Default \| Notes` CLI flag table. YAML subsection contains a code block showing every `generator:` key with required/optional notes below. |
| 3 | `## Pipeline` | ASCII diagram: generator on the left, `kermit-rdf` or `kermit-generate` stages on the right, arrows down. 1–2 sentences flagging pipeline-specific quirks. |
| 4 | `## Output layout` | Code block with the directory tree under `~/.cache/kermit/benchmarks/<bench-id>/` and one-line annotations. Short paragraph describing `meta.json` contents. |
| 5 | `## Workload reference` | Named-query benchmarks: `# \| Shape \| Pre-materialisation needed \| Reference cardinality` table (cite source). Mechanical workloads: `Parameter \| Effect` table for workload-shape params + distribution stats. Always include a representative emitted query so the reader sees what LFTJ consumes. |
| 6 | `## Determinism` | Whether the benchmark is deterministic and per what tuple of inputs. How reproducibility is achieved (or why it can't be). What `meta.json` records for post-hoc identification. |
| 7 | `## Vendored generator` | `Field \| Value` table: source URL, commit/tag, build toolchain, language level if relevant, vendor path, committed-vs-gitignored. Short paragraph on regeneration; link to `REGENERATE.md` if any. |
| 8 | `## Tests` | `Test \| What it validates \| Gate` table. Gate column lists platform/tooling preconditions (e.g. "`java` on PATH; not miri"). |
| 9 | `## References` | Bullet list. Required entries: original paper(s); upstream generator URL; sibling-benchmark doc link; pointers to relevant `kermit-rdf` module READMEs and `REGENERATE.md` files. Format: hanging-indent for academic cites, angle-bracketed bare URLs for upstream pointers, backticked relative paths for in-repo references. |
| 10 | `## Future work` | Bullet list. Each bullet: bold lead phrase, then 1–2 sentences explaining the gap and (if known) the load-bearing risk. |

### Applicable-when-relevant sections

Each has a fixed slot position — the section appears between the listed
required sections, never elsewhere. Skip the heading entirely when the
trigger doesn't apply (do not write "N/A").

| Heading | Slot | Trigger | Content |
|---|---|---|---|
| `## Inference / preprocessing` | Between §4 and §5 | Pipeline has a non-trivial step beyond partition + parquet (e.g. forward chaining, materialisation). | `Rule kind \| Examples \| Required by` table; convergence/termination notes; expansion factor at a representative scale. |
| `## Practical scale ceiling` | Between §6 and §7 | Memory or runtime is a meaningful constraint at thesis-relevant scales. | `Scale \| Output size \| Peak memory \| Notes` table; short paragraph naming the bottleneck with a forward-link to Future work. |
| `## Sandboxing` | Between §7 and §8 | Generator requires sandboxing or unusual host setup. | Short paragraph naming the requirement; bulleted list of bind-mount / setup steps the driver performs; how to disable; host-environment notes. |

### Heading conventions

- Heading text is **exact** at the `##` level. Descriptive `###` subheadings
  inside a section are free-form (e.g. `### The 14 queries` inside
  `## Workload reference`).
- Cell-level rules: `—` (em dash) for "inapplicable"; `None` for "the value
  is genuinely zero/empty"; bold marks a row's distinguishing value when
  meaningful.
- Table column headers across docs:
  - `Field | Value` for provenance / metadata tables.
  - `Flag | Default | Notes` for CLI flag tables.
  - `Parameter | Effect` for semantic parameter tables.
  - `Test | What it validates | Gate` for the Tests section.

### Parameter classes

Parameters appear in three places. Never duplicate without a cross-reference.

1. **CLI flags** (e.g. `--scale`, `--seed`) — in §2 "How to run / On-the-fly
   generation" as a `Flag | Default | Notes` table.
2. **Declarative YAML keys** (e.g. `generator.scale`) — in §2 "How to run /
   Declarative YAML spec" as a YAML code block followed by a required/optional
   list and any validation rules.
3. **Workload-shape parameters** (e.g. WatDiv stress params) — in §5
   "Workload reference" as `Parameter | Effect`. When these are also settable
   via class 1 (CLI flag) or class 2 (YAML key), include a one-line
   cross-reference from the Workload reference table back to the relevant
   subsection of How to run.

### Adding a new benchmark

This is step 9 ("Docs") of the generated-benchmark recipe in
`.claude/skills/add-benchmark/kind.md`, whose
steps 0-8 build the spec, the generator, the kind and the tests. A new kind
changes these documents, in the same change as its code:

1. Create `docs/benchmarks/<NAME>.md` following the schema. Required sections
   in canonical order; applicable-when-relevant sections only when their
   triggers apply. Use the existing LUBM and WatDiv docs as worked examples.
2. Add an entry to the [Index](#index) above.
3. Add a column to the [comparison matrix](#cross-benchmark-comparison) above,
   with every row filled in. Adding new dimensions (rows) requires filling
   them in for *every* existing benchmark in the same change.
4. Add the kind's field table to `benchmarks/README.md`.
5. Add a `bench gen <kind>` line to `docs/claude/bench-commands.md`, an entry to
   the benchmark list under "Reference documents" in `ARCHITECTURE.md`, and,
   for a `kermit-generate` kind, its row in `kermit-generate/README.md`.
