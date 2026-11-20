# kermit-algos

The join algorithms (LFTJ, Hash Triejoin, the binary hash join), the optimisers and planner, and the steps around planning (placeholder rewrite, access extraction, index planning, probe planning). `ARCHITECTURE.md` ("Algorithms", "Query Planning", "Index planning") describes them; this file holds the rules. Recipes: [`add-join-algorithm.md`](../docs/claude/add-join-algorithm.md), [`add-query-optimiser.md`](../docs/claude/add-query-optimiser.md), [`add-join-order-optimiser.md`](../docs/claude/add-join-order-optimiser.md) in `docs/claude/`. Do not touch a sibling algorithm or optimiser while working on one (Priorities item 6).

## Layout and dependencies

- **`src/` is split by iterator family** (`sorted/`, `hash/`, `keyed/`), and the families never reference each other. The facade in `src/lib.rs` is flat: consumers name `kermit_algos::HashTriejoin`, never the family path.
- **`kermit-ds` is a dev-dependency only**; there is no production edge from this crate to the structures, so an algorithm is generic over its iterator family.
- The canonical variable numbering planner and executor agree on lives in `src/analysis.rs`; `analyse` numbers head variables `0..head.len()` first, which the head projection in `kermit::db` relies on.

## Join algorithms

- **`join_for_each` streams**: pass each tuple to the sink as a borrowed slice and never collect, since the `iteration` metric times exactly this path. A caller that needs rows passes a sink that pushes into a flat `Tuples`.
- **An algorithm receives an `ExecutedQuery` (`src/executed.rs`) and its indexes as `&[DS]` in id order** (atom `j` reads `indexes[query.atom_indexes()[j]]`), each plain and unfiltered. The type guarantees one distinct variable per column, no constant or `_`, every head variable carried by an atom, and a plan already checked against the query. So validate nothing, call `join_algo::assert_index_count`, emit one empty row for an empty body, and emit every variable in canonical order; `kermit::db` projects to the head.
- **`BinaryHashJoin` reads the body left to right and derives nothing**; it asserts that the probe keys lead the columns (its panic message starts with `probe keys lead the columns`), which catches a query not planned under `ProbeKeys`.

## Optimisers and the planner

- **Every optimiser plans payload last**: the join keys (variables two or more atoms carry, `QueryAnalysis::join_keys`) first, then the payload. `order_by_rank` (`src/optimiser/ordering.rs`) does it, ranking within each group, with the canonical index as tie-break. `CostBasedOptimiser` searches the join keys only, so its 64-variable guard and its budget count join keys.
- **The planner is free**: no column order constrains a plan, so every variable order is valid and a policy can be slow, never wrong. There is no column-order policy; `kermit/tests/all_orders.rs` runs every pattern under every variable order instead.
- **An optimiser declares what it reads** (`required_statistics() -> StatisticsLevel`: `TupleCounts` by default, `ColumnDistinct` for cost-based). The `Catalog` gathers exactly that when it is built, `prepare` scans a filtered access for its own exact counts, and `prepare` returns `JoinError::MissingStatistics` rather than plan from less. Treat a missing statistic as "assume large".
- **Statistics are keyed by access id (`@<k>`)**: the `k`-th atom that keeps a column is access `@k`; an all-constant atom is a check instead.
- **An optimiser names its default join order** through the provided `default_join_ordering()` (`Derived`; `CostBasedOptimiser` overrides it to `CostBased`). `Planner::new(optimiser)` pairs the two; `Planner::with_join_order` overrides the pairing; `Planner::required_statistics()` is the larger of the two parts' levels.
- **`kermit::db::prepare` plans once per query, untimed, before any timer**, so a plan does not depend on the structure.

## Join orders

- **A `JoinOrderOptimiser` returns only the order** of the body's atoms (`JoinOrder`, a permutation checked by `JoinOrder::validate`); `src/probe_plan.rs` derives each atom's key and the reordered plan V′ from it, so an optimiser cannot state a wrong key.
- **`CostBasedJoinOrder`'s budget is 2¹⁴ reached atom sets or 64 atoms**; past it `search` returns `None` and the order is derived, silently in reports. A search with a bound falls back on `derived_order` and says so in a test, never in a report; `every_committed_query_fits_the_join_order_budget`, `every_job_template_fits_the_join_order_budget` and `every_lsqb_query_fits_the_join_order_budget` pin that no committed query reaches it. The estimate is shared with `CostBasedOptimiser` (`src/optimiser/estimate.rs`) and computed in log space here.
- **`prepare` asks for a join order under `TrieLevels::ProbeKeys` only**, so a join-order change reaches no other cell.

## Steps around planning

- **Placeholder rewrite** (`rewrite_placeholders`): every body `_` becomes its own fresh `K<n>`, because both executors need one variable per column and `analyse` skips placeholders. `_` therefore means an unused named variable: `Q(X) :- edge(X, _)` returns one row per edge (bag semantics).
- **Access extraction** (`extract_accesses`, `src/access.rs`): a variable's first occurrence in an atom is a kept column, a later one an equality with it, a constant `c<id>` a constant filter. The `Filter` is applied while the index is built, so no executor, structure or wrapper sees a constant or a repeated variable, and a new algorithm or family needs no view. `RewriteError` (`BadAtom`) becomes `JoinError::MalformedConstant`.
- **Index planning** (`plan_indexes`, `src/index_plan.rs`): identical `IndexSpec`s merge, and `levels` is part of the comparison, so under `JoinKeys` only identical tries are shared. Specs get ids `#<k>` in order of first appearance; the plan is translated by variable name, since `analyse` renumbers body-only variables. Access ids (`@`, `ACCESS_PREFIX`) and index ids (`#`, `INDEX_ID_PREFIX`) cannot collide with a relation name, since the parser admits only `[A-Za-z][A-Za-z0-9_]*`.
- **Index planning never reads data**, so a symmetric relation read reversed (SNAP's `edge` in the 4-cycle's `edge(D, A)`) builds a second, identical index; write the atom `edge(A, D)` instead.
- **Under `ProbeKeys`, planning reorders**: the join order comes from the planner (`plan_indexes_with_join_order`; `plan_indexes` under `ProbeKeys` uses `DerivedJoinOrder`'s), each spec's `levels` is its key length (`0` for the driver and across a cross product), the specs and the executed body follow the join order (`#0` the driver), and the executed plan, which the report's `plan` axis shows, is V′. `All` and `JoinKeys` do not reorder.

## Tests

A new optimiser is also checked on real data, in `kermit/tests/lubm_cardinalities.rs`: the breadth suite's 3–5 tuple fixtures never prune deeply enough to expose an executor bug that only some variable orders hit (see "A failed descent is atomic" in `docs/algorithms/leapfrog-triejoin.md`). `LeapfrogTriejoinIter` is `pub(crate)`, so its tests stay inline.
