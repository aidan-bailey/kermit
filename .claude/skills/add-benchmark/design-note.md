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
that met the step, recorded by a commit of this note alone right after it.

| Step | Where it is met | Phase | Done |
|---|---|---|---|
| 0 Classify | <D1> | 0 | |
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
