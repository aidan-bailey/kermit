# docs/claude: procedures for agents

Step-by-step guides that the CLAUDE.md files name by a one-line rule. Rules live in the CLAUDE.md files (the root one and each crate's), facts in the READMEs and `ARCHITECTURE.md`. `scripts/check-claude-md.sh` fails when a guide here is not listed below.

| Guide | Follow it when |
|---|---|
| [add-index-structure.md](add-index-structure.md) | adding an index structure to `kermit-ds` |
| [add-join-algorithm.md](add-join-algorithm.md) | adding a join algorithm to `kermit-algos` |
| [add-query-optimiser.md](add-query-optimiser.md) | adding a variable-order optimiser (`QueryOptimiser`) |
| [add-join-order-optimiser.md](add-join-order-optimiser.md) | adding a join-order optimiser (`JoinOrderOptimiser`) |
| [add-external-engine.md](add-external-engine.md) | adding an external engine to `kermit/src/engine/` |
| [add-optimization.md](add-optimization.md) | adding a Layout, Config or BuildMode to a structure or algorithm |
| [testing.md](testing.md) | writing a test, or adding a cell to a join or structure suite |
| [bench-commands.md](bench-commands.md) | running, screening or generating a benchmark by hand |

Adding a benchmark is the `add-benchmark` skill's job (`.claude/skills/add-benchmark/`), not a guide here.
