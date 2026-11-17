# Binary Join-Order Optimiser Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the binary hash join a join order planned for itself: a `JoinOrderOptimiser` trait beside `QueryOptimiser`, with `DerivedJoinOrder` (today's rule, moved) and `CostBasedJoinOrder` (Selinger's left-deep dynamic programme over System R estimates), chosen by `--join-order` (which follows `--optimiser` when unset) and recorded in a `join_order` report axis.

**Architecture:** `kermit-algos` gains `optimiser/join_order/` (the trait, `JoinOrder`, `JoinOrderError`, `JoinOrdering`, the two implementations) and `optimiser/estimate.rs` (the System R estimator, moved out of `cost_based.rs`); the crate-root `join_order.rs` becomes `probe_plan.rs`, which turns an atom order into key lengths and V′; `plan_indexes_with_join_order` plans `ProbeKeys` indexes from an explicit order. `QueryOptimiser` gains a provided `default_join_ordering`, and `Planner` holds a join-order optimiser beside its optimiser. `kermit::db::prepare` asks for a join order under `ProbeKeys` only. The binary gains the flag, its #86-style validation and the axis; kermit-lab back-fills `derived` on older hash-index rows.

**Tech Stack:** Rust (nightly), clap 4 (`ValueEnum`, `Args`), cargo unit and integration tests through the `kermit` binary; Python 3.13 / pandas / pytest for kermit-lab.

**Spec:** `docs/specs/2026-11-17-binary-join-order-design.md`

**Budget:** draft $13; run $27 (estimate 2026-11-17)

Not in this plan, by design (spec § Measurement and acceptance): the acceptance probes (`bench probe` on `lsqb-sf1` and the JOB templates on the hash-index cell). They need the finished binary and run after the plan; their results go into `docs/optimisers/cost-based-join-order.md` then. No story changes a trie cell, an engine, `lexicographic`, `cardinality`, or a `cost-based` variable plan (spec § Out of scope).

---

## File structure

| File | Responsibility | Story |
|---|---|---|
| `kermit-algos/src/optimiser/estimate.rs` (new) | S1: `AtomStats` (`of`, `projection_size`) and `containment_divisor`, moved from `cost_based.rs`. S3: `ln_containment_divisor` | S1, S3 |
| `kermit-algos/src/optimiser/cost_based.rs` | S1: uses `estimate.rs`; `DEFAULT_STATE_BUDGET`'s docstring corrected. S3: its test helpers `pub(in crate::optimiser)`. S4: `default_join_ordering` override | S1, S3, S4 |
| `kermit-algos/src/optimiser/mod.rs` | S1: `mod estimate;`. S2: `mod join_order;` and its re-exports. S3: re-exports `CostBasedJoinOrder`, `JoinOrdering`. S4: `QueryOptimiser::default_join_ordering` | S1–S4 |
| `kermit-algos/src/probe_plan.rs` (renamed from `join_order.rs`) | `Joiner`, `ProbePlan`, `probe_plan`; the `suite` test module | S2 |
| `kermit-algos/src/optimiser/join_order/mod.rs` (new) | S2: `JoinOrderOptimiser`, `JoinOrder`, `JoinOrderError`. S3: `JoinOrdering` | S2, S3 |
| `kermit-algos/src/optimiser/join_order/derived.rs` (new) | `DerivedJoinOrder`, `derived_order`; the tests moved from `join_order.rs` | S2 |
| `kermit-algos/src/optimiser/join_order/cost_based.rs` (new) | `CostBasedJoinOrder`, its search and unit tests | S3 |
| `kermit-algos/src/index_plan.rs` | `plan_indexes_with_join_order`; `plan_indexes` under `ProbeKeys` over it | S2 |
| `kermit-algos/src/lib.rs` | `mod probe_plan;`; the facade re-exports | S2, S3 |
| `kermit-algos/tests/cost_based_watdiv_plans.rs` | `every_committed_query_fits_the_join_order_budget` | S3 |
| `kermit/tests/job_translate.rs`, `kermit/tests/lsqb_generate.rs` | `every_job_template_fits_the_join_order_budget`, `every_lsqb_query_fits_the_join_order_budget` | S3 |
| `kermit-algos/src/optimiser/planner.rs` | `Planner`'s join-order part, `with_join_order`, `join_order`, the larger `required_statistics`; unit tests | S4 |
| `kermit/src/db/lifecycle.rs` | The `ProbeKeys` step in `prepare`; unit tests | S4 |
| `kermit-algos/src/keyed/binary_hash_join.rs` | Its module doc: where the join order comes from (doc comment only) | S4 |
| `kermit/tests/common/orders.rs` | `FixedJoinOrder` | S4 |
| `kermit/tests/join_tests.rs` | `CostBasedDerivedJoins`, `LexicographicCostBasedJoins` and their four suite invocations | S4 |
| `kermit/tests/all_orders.rs` | `every_join_order_on_the_hash_index_matches_the_oracle` | S4 |
| `kermit/src/options.rs` | `PlannerArgs::join_order`, `join_ordering`, `instantiate`; `DsFlag::JoinOrder`; unit tests | S5 |
| `kermit/src/bench/run.rs` | The `join_order` axis and metadata line; the hash-index Criterion group's join-order segment; `sweep_cells`' refusal tail | S5 |
| `kermit/src/main.rs` | `validate_planner_choices` on the `join`, `bench join` and `bench run` / `bench probe` paths; `PlannerArgs::given` into the sweep's `given`; the run's `JoinOrdering` into the group-clash checks | S5 |
| `kermit/tests/cli_join_order_choice.rs` (new) | The flag through the binary | S5 |
| `kermit/tests/cli_bench_run_group_collision.rs` | Its clash filter matches the hash-index group's leading join order | S5 |
| `python/kermit-lab/kermit_lab/defaults.py`, `python/kermit-lab/kermit_lab/frame.py`, `python/kermit-lab/tests/test_defaults.py`, `python/kermit-lab/tests/test_frame.py` | The axis loaded, the join-scoped `derived` back-fill, and their tests | S6 |
| `docs/optimisers/cost-based-join-order.md` (new), `docs/optimisers/derived-join-order.md` (new), `docs/optimisers/cost-based.md`, `docs/algorithms/binary-hash-join.md`, `docs/specs/bench-report-schema.md`, `docs/specs/2026-11-02-binary-hash-join-design.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `kermit-algos/README.md`, `docs/benchmarks/LSQB.md`, `USAGE.md`, `docs/specs/benchmarking-architecture.md`, `docs/data-structures/hash-index.md` | The documentation spec § Documentation lists, the two pages naming `src/join_order.rs`, and the flag's user-facing docs | S7 |

## Names contract

Names one story defines and a later one uses. The design session wrote these; after it, only `/flow:draft`'s manager edits them.

**Estimator** (`kermit-algos/src/optimiser/estimate.rs`, Story 1; every item `pub(super)`, so visible throughout `optimiser`):

- `pub(super) struct AtomStats { pub(super) tuples: f64, pub(super) distinct: Vec<f64> }` (Story 1), moved unchanged.
- `pub(super) fn of(name: &str, arity: usize, stats: &CatalogStats) -> AtomStats`, an associated function `AtomStats::of` (Story 1), moved unchanged.
- `pub(super) fn projection_size(&self, columns: &[usize]) -> f64`, a method of `AtomStats` (Story 1), moved unchanged.
- `pub(super) fn containment_divisor(distinct_of: &mut [Vec<f64>], met: &[usize]) -> f64` (Story 1): the denominator loop of `CostModel::estimate` (`cost_based.rs:231-239`), extracted verbatim: for each variable in `met`, in that order, sort its counts with `f64::total_cmp` and multiply every count but the smallest, each clamped to at least 1.
- `pub(super) fn ln_containment_divisor(distinct_of: &mut [Vec<f64>], met: &[usize]) -> f64` (Story 3, added to `estimate.rs`): `containment_divisor`'s log form (spec § Design: `CostBasedJoinOrder`, answered in drafting): for each variable in `met`, in that order, sort its counts with `f64::total_cmp` and add `ln` of every count but the smallest, each clamped to at least 1 first, so the result is finite and at least 0. `containment_divisor` and the variable search are unchanged.

**Join-order seam** (`kermit-algos/src/optimiser/join_order/mod.rs`, Story 2; re-exported from `kermit_algos::optimiser` and the crate root):

- `pub trait JoinOrderOptimiser` (Story 2) with `fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder` and the provided `fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::TupleCounts }`.
- `pub struct JoinOrder { atoms: Vec<usize> }` (Story 2), deriving `Clone, Debug, PartialEq, Eq`; `pub fn new(atoms: Vec<usize>) -> JoinOrder`; `pub fn atoms(&self) -> &[usize]`; `pub fn validate(&self, query: &JoinQuery) -> Result<(), JoinOrderError>` (a permutation of the body's atom indices, every index below `query.body.len()` exactly once; checked length first, then range, then repeats).
- `pub enum JoinOrderError { Length { atoms: usize, body: usize }, OutOfRange { atom: usize, body: usize }, Repeated { atom: usize } }` (Story 2), deriving `Clone, Debug, PartialEq, Eq`, with a hand-written `Display` and `impl std::error::Error`, as `PlanError` has: `the join order lists {atoms} atoms for a body of {body}`; `the join order names atom {atom}, but the body has {body}`; `the join order lists atom {atom} twice`.
- `pub struct DerivedJoinOrder` (opaque), a unit struct (Story 2, `kermit-algos/src/optimiser/join_order/derived.rs`), deriving `Clone, Copy, Debug, Default, PartialEq, Eq`; `impl JoinOrderOptimiser` calling `derived_order` and ignoring `stats`.
- `pub(crate) fn derived_order(query: &JoinQuery, plan: &QueryPlan) -> JoinOrder` (Story 2, `derived.rs`): the driver-choice loop of today's `join_order` (`kermit-algos/src/join_order.rs:68-87`), moved, returning only the atoms. Re-exported `pub(crate)` from `join_order/mod.rs` and from `optimiser/mod.rs`, so it is reached as `super::derived_order` from `join_order/cost_based.rs` and as `crate::optimiser::derived_order` from `index_plan.rs`; no other module names `derived`.
- `pub(crate) struct ProbePlan { pub(crate) atoms: Vec<usize>, pub(crate) key_lens: Vec<usize>, pub(crate) plan: QueryPlan }` (Story 2, `kermit-algos/src/probe_plan.rs`, reached as `crate::probe_plan::ProbePlan`), today's `JoinOrder` of `join_order.rs`, renamed.
- `pub(crate) fn probe_plan(query: &JoinQuery, plan: &QueryPlan, order: &JoinOrder) -> ProbePlan` (Story 2, `probe_plan.rs`, reached as `crate::probe_plan::probe_plan`): joins `order`'s atoms one by one through `Joiner`, each atom's key the variables already bound, its new variables appended to V′ in `plan`'s order.
- `crate::probe_plan::suite::QUERIES` (Story 2): today's `crate::join_order::suite::QUERIES`, moved.
- `pub fn plan_indexes_with_join_order(accesses: &AccessQuery, plan: &QueryPlan, order: &JoinOrder) -> IndexPlan` (Story 2, `kermit-algos/src/index_plan.rs`, re-exported from the crate root): today's `ProbeKeys` planning, from `order`. On an order `JoinOrder::validate` refuses, it panics with `plan_indexes_with_join_order: {error}`. Under `TrieLevels::ProbeKeys`, `plan_indexes` returns exactly what `plan_indexes_with_join_order` returns for the same accesses and plan on the order `derived_order` gives for them.

**The search** (`kermit-algos/src/optimiser/join_order/cost_based.rs`, Story 3; re-exported from `kermit_algos::optimiser` and the crate root):

- `pub struct CostBasedJoinOrder { pub state_budget: usize }` (Story 3), deriving `Clone, Copy, Debug, PartialEq, Eq`; `pub const DEFAULT_STATE_BUDGET: usize = 1 << 14`; `impl Default` (`state_budget: DEFAULT_STATE_BUDGET`); `impl JoinOrderOptimiser` with `required_statistics` returning `StatisticsLevel::ColumnDistinct`, and `join_order` returning `search`'s order, or `derived_order`'s order for the same query and plan when `search` gives `None`.
- `pub fn search(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> Option<JoinOrder>`, a method of `CostBasedJoinOrder` (Story 3): the dynamic programme; `None` once it reaches more than `state_budget` sets, or when the body has more than 64 atoms (spec decision 9, answered in drafting). est(S) is computed in log space: `exp` of the sum of `ln` of the tuple counts of the atoms in S, less `ln_containment_divisor` over their distinct counts; it is 0 when an atom of S has no tuples.
- `pub enum JoinOrdering { Derived, CostBased }` (Story 3, `join_order/mod.rs`), deriving `Copy, Clone, PartialEq, Eq, Debug, clap::ValueEnum` (value names `derived`, `cost-based`); `pub fn instantiate(self) -> Box<dyn JoinOrderOptimiser>`; `pub fn axis_value(self) -> &'static str` (`derived`, `cost-based`).
- Test helpers (Story 3): `optimiser/cost_based.rs`'s `#[cfg(test)] mod tests` and the items the new tests share from it (`random_case`, `Lcg`, and the `stats_for`, `Relations` and `Counts` they need) become `pub(in crate::optimiser)`; `pub(super)` would not reach `optimiser::join_order::cost_based`.
- Tests (Story 3): in `cost_based.rs`, `worked_example_join_orders`, `the_search_finds_the_cheapest_join_order`, `a_disconnected_query_joins_each_component_whole`, `ties_go_to_the_smaller_order`, `an_empty_access_estimates_zero`, `past_the_budget_the_order_is_derived` (budgets below the reached-set count), `more_than_64_atoms_get_the_derived_order` (65 atoms), `a_seventeen_atom_star_falls_back`, `the_log_estimate_matches_the_product` (on random cases small enough not to overflow, est(S) equals the product of tuple counts over `containment_divisor` within a relative 1e-9), `a_long_chain_does_not_overflow` (on a 45-atom chain of 10⁷-row atoms with 10⁷ distinct values per column, every reached set's estimate is finite, as the product form's would not be, and `search` returns `Some`); in `join_order/mod.rs`, `join_ordering_axis_values_match_clap_value_names`; in `kermit-algos/tests/cost_based_watdiv_plans.rs`, `every_committed_query_fits_the_join_order_budget` (every query of every `benchmarks/*.yml` that lists `queries:`, `search` returning `Some`); in `kermit/tests/job_translate.rs`, `every_job_template_fits_the_join_order_budget` (every pinned query, translated, `search` returning `Some`); in `kermit/tests/lsqb_generate.rs`, `every_lsqb_query_fits_the_join_order_budget` (the four rules of the generated vendored example, `search` returning `Some`).

**Texts a later story quotes from an earlier one** (fixers leave each unchanged):

- Story 2's re-export lines in `kermit-algos/src/optimiser/join_order/mod.rs`, two separate lines: `pub use derived::DerivedJoinOrder;` and `pub(crate) use derived::derived_order;`. Story 3 adds `mod cost_based;` beside Story 2's `mod derived;` and its `pub use cost_based::CostBasedJoinOrder;` beside the first of these.

**Pairing and planner** (Story 4):

- `fn default_join_ordering(&self) -> JoinOrdering { JoinOrdering::Derived }`, a provided method of `QueryOptimiser` (Story 4, `kermit-algos/src/optimiser/mod.rs`); `CostBasedOptimiser` overrides it to return `JoinOrdering::CostBased` (Story 4, `cost_based.rs`).
- `Planner` (Story 4, `kermit-algos/src/optimiser/planner.rs`) holds `optimiser: Box<dyn QueryOptimiser>` and `join_order: Box<dyn JoinOrderOptimiser>`, both private:
  - `pub fn new(optimiser: Box<dyn QueryOptimiser>) -> Planner`: the join-order part is `optimiser.default_join_ordering().instantiate()`;
  - `pub fn with_join_order(optimiser: Box<dyn QueryOptimiser>, join_order: Box<dyn JoinOrderOptimiser>) -> Planner`;
  - `pub fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder`;
  - `pub fn required_statistics(&self) -> StatisticsLevel`: the larger of the two parts' levels.
- `pub struct FixedJoinOrder(pub Vec<usize>)` (Story 4, `kermit/tests/common/orders.rs`): a test-only `JoinOrderOptimiser` returning `JoinOrder::new(self.0.clone())`.
- Test-only optimisers (Story 4, `kermit/tests/join_tests.rs`), each a unit struct deriving `Default`: `CostBasedDerivedJoins` (plans and declares statistics as `CostBasedOptimiser::default()`, `default_join_ordering` → `Derived`) and `LexicographicCostBasedJoins` (plans as `LexicographicOptimiser`, `default_join_ordering` → `CostBased`). Invoked as `define_multiway_join_test_suite!(HashIndexSip, BinaryHashJoin, CostBasedDerivedJoins);` and likewise for `HashIndexFx` and for `LexicographicCostBasedJoins`.
- Tests (Story 4): in `planner.rs`, `the_planner_pairs_each_optimiser_with_its_join_ordering`, `with_join_order_overrides_the_default`, `the_planner_requires_the_larger_statistics_level`; in `lifecycle.rs`, `under_probe_keys_the_planner_chooses_the_join_order`, `with_join_order_overrides_the_optimisers_default`, `other_policies_never_ask_for_a_join_order`; in `kermit/tests/all_orders.rs`, `every_join_order_on_the_hash_index_matches_the_oracle`.

**CLI and report** (Story 5):

- `PlannerArgs` (Story 5, `kermit/src/options.rs`) gains `pub(crate) join_order: Option<JoinOrdering>`, `#[arg(long = "join-order", value_enum)]`, doc line `Join-order optimiser for the binary hash join (the hash-index cell). Unset, it follows --optimiser: cost-based for cost-based, derived otherwise.`
- `pub(crate) fn join_ordering(self) -> JoinOrdering`, a method of `PlannerArgs` (Story 5): the flag's value, else `self.optimiser.instantiate().default_join_ordering()`. `PlannerArgs::instantiate(self) -> Planner` builds `Planner::with_join_order(self.optimiser.instantiate(), self.join_ordering().instantiate())`.
- `DsFlag::JoinOrder` (Story 5): `Display` `--join-order`; `structures()` `&[IndexStructure::HashIndex]`; given only when `--join-order` was passed explicitly. Its refusals are the existing messages with `--join-order` as `{flag}`: `--join-order is only valid with --indexstructure hash-index (or all); got --indexstructure {indexstructure:?}` and `--join-order applies only to hash-index, but --algorithm {algorithm:?} leaves this sweep no hash-index cell; it runs only {cells}. The flag would be silently ignored.` An `--engine`-only run refuses it through `sweep_cells`'s existing message, whose tail becomes `--engine cells take no --ds-* flags or --join-order` (the old tail stays a substring, so the existing test's match holds).
- How the flag reaches the checks (Story 5): `pub(crate) fn given(&self) -> Vec<DsFlag>`, a method of `PlannerArgs`, is `[DsFlag::JoinOrder]` when `--join-order` was passed and empty otherwise; `pub(crate) fn validate_planner_choices(indexstructure: IndexStructureSelector, planner: &PlannerArgs) -> anyhow::Result<()>` (`kermit/src/options.rs`, beside `validate_layout_choices`) runs `validate_ds_flags` on `indexstructure` and the flags `PlannerArgs::given` returns. `kermit/src/main.rs` calls `validate_planner_choices` on the `kermit join`, `bench join` and `bench run` / `bench probe` paths, beside their `DsChoices::resolve` calls, and the `bench run` / `bench probe` path extends the `given` it hands `sweep_cells` and `resolve_sweep` with `PlannerArgs::given()`. `DsChoices::resolve` and `DsFlag::given` keep their signatures.
- Criterion group (Story 5, `kermit/src/bench/run.rs`; spec § CLI, reports and kermit-lab, answered in drafting, then moved to the front by the owner after the seams review): `pub(crate) fn group_segment(self, join_order: JoinOrdering) -> String`, a method of `SweepCell`, puts `{join_order.axis_value()}/` before today's segment when `self.trie_levels()` is `TrieLevels::ProbeKeys`, so the hash-index group is `{prefix}/{workload}/{query}/{derived|cost-based}/HashIndex/BinaryHashJoin`; every other cell's segment is unchanged. At the front the join order survives Criterion's 64-byte truncation whenever the cells themselves are told apart (`{prefix}/{workload}/{query}/` under 64 bytes); at the end it survived only up to 37 bytes. `criterion_group_name`, `query_groups`, `check_sweep_group_directories` and `check_join_group_directories` take the run's `JoinOrdering` (from `PlannerArgs::join_ordering()`) and pass it on, and `run_benchmark` writes the same name. The cell's `label()` is unchanged.
- Report (Story 5, `kermit/src/bench/run.rs`): the axis key `join_order`, its value `PlannerArgs::join_ordering().axis_value()`, inserted only when the row's `Prepared` query was planned under `TrieLevels::ProbeKeys`; the metadata label `join order`, on the same rows only.
- Tests (Story 5): in `kermit/tests/cli_join_order_choice.rs`, `join_order_is_accepted_with_the_hash_index`, `join_order_is_refused_without_a_hash_index_cell`, `join_order_is_refused_when_the_algorithm_leaves_no_hash_index_cell`, `join_order_is_refused_on_an_engine_only_run` (`#[cfg(feature = "engine-duckdb")]`: in a default build `--engine` fails first with the missing-feature error), `the_axis_follows_the_optimiser_when_unset`, `the_flag_overrides_the_optimisers_default`, `only_hash_index_rows_carry_the_axis`, `the_join_order_separates_criterion_groups` (two runs under one `--name` that differ only in `--join-order` report different `criterion_groups` for the hash-index row); in `kermit/src/bench/run.rs`, `sweep_cells_refuses_join_order_on_an_engine_only_run` and `the_hash_index_group_leads_with_the_join_order` (the hash-index segment begins with the join order, and every other cell's group is unchanged); in `kermit/src/options.rs`, the `validate_planner_choices` refusals beside the existing `is only valid with --indexstructure` tests.

**kermit-lab** (Story 6):

- `"join_order"` joins `_AXIS_STR_KEYS` (`python/kermit-lab/kermit_lab/frame.py`), without which `kl.load` drops the axis (skeleton review F1).
- `SCOPED_JOIN_AXIS_DEFAULTS: dict[tuple[str, str], object]` (new, `python/kermit-lab/kermit_lab/defaults.py`), holding `("join_order", "HashIndex"): "derived"` with a comment that every hash-index join before the axis ran the derived order. `apply_axis_defaults` fills an entry only on rows of its structure whose `algorithm` is set, with no schema floor: a `bench ds` row joins nothing, so it never carries the axis, old or new (spec decision 11). It is not an entry of `SCOPED_AXIS_DEFAULTS`, which fills `bench ds` rows too. The module docstring's count of registries follows.
- Tests: in `python/kermit-lab/tests/test_defaults.py`, `test_join_order_back_fills_derived_on_hash_index_rows` and `test_join_order_is_not_back_filled_on_other_structures` (TreeTrie, ColumnTrie and HashTrie rows, an engine row, and a `bench ds` HashIndex row, whose `algorithm` is unset, all keep NaN), with `"HashIndex"` added to the file's `STRUCTURES`; in `python/kermit-lab/tests/test_frame.py`, `test_join_order_axis_survives_load` (a report carrying `join_order` loads with the column).

**Design stage:** /flow:draft session 9394ade5-3072-4cb9-9d67-3310b2cca576, 2026-11-17T16:39:18Z to 2026-11-17T19:39:44Z UTC: $41.65 logged, $41.76 with estimated thinking; 3624 plan lines, $11.49 per 1,000 lines; skeleton review $2.91; plan review $4.84; budget $13; forms: full 1 story $3.82, mechanical 1 story $5.84, brief 5 stories $24.23; loom flow roster a71e5c0a4f9b.

**Plan review:** /flow:draft plan review; deep: 3; light: 1, 6, 7; full: 2, 4, 5

## Stories

- **Story 1** — The shared estimator.

  Moves `AtomStats` (with `of` and `projection_size`) out of `kermit-algos/src/optimiser/cost_based.rs` into a new `kermit-algos/src/optimiser/estimate.rs`, and extracts `CostModel::estimate`'s denominator loop into `containment_divisor`, exactly as the names contract gives them, with `mod estimate;` in `optimiser/mod.rs`. `CostModel::estimate` calls the helper; nothing else changes, so every `cost-based` plan is unchanged, which `worked_example_estimates`, `worked_example_plans`, `the_search_finds_the_cheapest_order` and `kermit-algos/tests/cost_based_watdiv_plans.rs` check as they stand. Also corrects `DEFAULT_STATE_BUDGET`'s docstring (`cost_based.rs:52-56`), which still counts variables (pre-#116): the budget bounds sets of join keys, so a query of up to 14 join keys is searched in full however many variables are payload, and the largest committed query (q0034) reaches 7 sets.

  - **Developer:** junior-dev
  - **Files:** `kermit-algos/src/optimiser/estimate.rs`, `kermit-algos/src/optimiser/cost_based.rs`, `kermit-algos/src/optimiser/mod.rs`
  - **Interfaces:** exposes `AtomStats`, `AtomStats::of`, `AtomStats::projection_size`, `containment_divisor` (`pub(super)`); uses nothing from other stories
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos --lib optimiser && cargo test -p kermit-algos --test cost_based_watdiv_plans'`
  - **Review:** light (a move and one extracted loop; the existing plan-pinning tests are the check)
  - **Form:** mechanical (moves `AtomStats` and extracts the divisor loop verbatim; no behaviour changes)
  - **Reading:** spec § Decisions 12, § Design: The shared estimator; `kermit-algos/src/optimiser/cost_based.rs:44-242`; `kermit-algos/src/optimiser/mod.rs:18-35`

- **Story 2** — The join-order seam.

  Renames `kermit-algos/src/join_order.rs` to `probe_plan.rs` (its `JoinOrder` becoming `ProbePlan`, its `suite` test module moving with it), and adds `kermit-algos/src/optimiser/join_order/` with `mod.rs` (`JoinOrderOptimiser`, `JoinOrder`, `JoinOrderError`) and `derived.rs` (`DerivedJoinOrder`, `derived_order`, and today's `join_order` tests, moved), exactly as the names contract gives them. `probe_plan` replays an explicit order through `Joiner`, and `index_plan.rs` gains `plan_indexes_with_join_order`, with `plan_indexes` under `ProbeKeys` calling it on `derived_order`'s order, so every output is unchanged: `index_plan.rs`'s existing tests and the moved `join_order` tests pass as they stand, except that the sweep test `under_probe_keys_every_suite_shape_under_every_order_plans_its_join_order` (`index_plan.rs:707`), which calls the removed `join_order`, calls `probe_plan(query, &plan, &derived_order(query, &plan))` instead, its assertions unchanged. The facade in `lib.rs` re-exports the new public names. New tests: `JoinOrder::validate` refuses a short order, an out-of-range index and a repeat, each with its contract message; `plan_indexes_with_join_order` under every permutation of every `suite::QUERIES` shape gives specs whose keys lead their columns, whose `levels` are the key lengths, and whose returned plan validates; `derived_order`'s order through `plan_indexes_with_join_order` equals `plan_indexes(…, ProbeKeys)` on every shape and variable order; a non-permutation panics with the `plan_indexes_with_join_order:` prefix. The module docs of `probe_plan.rs` and `derived.rs` split today's `join_order.rs` documentation between them: the rule goes to `derived.rs`, the key and V′ computation stays.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-algos/src/join_order.rs`, `kermit-algos/src/probe_plan.rs`, `kermit-algos/src/optimiser/join_order/mod.rs`, `kermit-algos/src/optimiser/join_order/derived.rs`, `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/index_plan.rs`, `kermit-algos/src/lib.rs`
  - **Interfaces:** exposes `JoinOrderOptimiser`, `JoinOrder`, `JoinOrderError`, `DerivedJoinOrder`, `plan_indexes_with_join_order` (public); `derived_order`, `ProbePlan`, `probe_plan`, `probe_plan::suite` (crate-private); uses nothing from other stories
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos && cargo build -p kermit'`
  - **Review:** deep (index planning decides every key the binary hash join probes on)
  - **Form:** brief (the trait and types are the contract's; the restructure's output is pinned by the existing `join_order` and `index_plan` tests; `JoinOrder::validate`'s bounds check (length, range, repeats) is the contract's and pinned by its three refusal tests, and the index-id allocation and spec merging of `plan_indexes_with_join_order` move unchanged from today's `ProbeKeys` path, pinned by `plan_indexes`'s equality test; owner, 2026-11-17)
  - **Reading:** spec § Decisions 2, 10, § Background: the join order today, § Design: `JoinOrderOptimiser`, `DerivedJoinOrder`, `probe_plan.rs`, Index planning; `kermit-algos/src/join_order.rs`; `kermit-algos/src/index_plan.rs:60-210,500-776`; `kermit-algos/src/optimiser/plan.rs:15-60`; `kermit-algos/src/lib.rs`

- **Story 3** — `CostBasedJoinOrder` and `JoinOrdering`.

  Adds `kermit-algos/src/optimiser/join_order/cost_based.rs` with `CostBasedJoinOrder`, the dynamic programme of spec § Design: `CostBasedJoinOrder` (states as `u64` atom bitmasks; extensions only by atoms sharing a variable with the joined ones unless none does; est(S) the full join of the atoms in S, over `AtomStats`, computed in log space through `ln_containment_divisor`, which this story adds to `estimate.rs`; cost Σ est over prefixes; ties to the lexicographically smaller sequence of body indices; `search` returning `None` past `state_budget` reached sets or past 64 atoms, and `join_order` then giving `derived_order`'s order), and `JoinOrdering` in `join_order/mod.rs`, with the facade re-exports. Tests, by the names contract: `worked_example_join_orders` pins, for a 4-cycle shaped like LSQB `q2` with statistics where `derived_order` probes `comment_hascreator_person` by person, that the search probes `comment_replyof_post` by post, with every prefix's estimate and both orders' costs written out; `the_search_finds_the_cheapest_join_order` compares the search with brute force over every cross-product-free left-deep order on random queries, reusing `optimiser/cost_based.rs`'s `random_case` and `Lcg` generator, not copying them: its `#[cfg(test)] mod tests` and the items the new tests share become `pub(in crate::optimiser)` (`pub(super)` does not reach `optimiser::join_order::cost_based`); `a_disconnected_query_joins_each_component_whole` (the next component's first atom has key length 0 through `probe_plan`); `ties_go_to_the_smaller_order`; `an_empty_access_estimates_zero`; `past_the_budget_the_order_is_derived` (budgets below the reached-set count); `more_than_64_atoms_get_the_derived_order` (65 atoms); `a_seventeen_atom_star_falls_back` (65,552 sets); `the_log_estimate_matches_the_product`; `a_long_chain_does_not_overflow`; `join_ordering_axis_values_match_clap_value_names`; and the budget pins, each asserting that `search` returns `Some` (spec decision 9, answered in drafting): `every_committed_query_fits_the_join_order_budget` over every `benchmarks/*.yml` that lists `queries:`, beside `every_committed_query_fits_the_budget`; `every_job_template_fits_the_join_order_budget` in `kermit/tests/job_translate.rs`, over the pinned query files its tests already fetch (it skips as they do when the first fetch cannot connect); and `every_lsqb_query_fits_the_join_order_budget` in `kermit/tests/lsqb_generate.rs`, over the four rules of the vendored example it already generates. JOB and LSQB are committed as `generator:` blocks without query text, so the YAML pin cannot see them, and JOB template 29 (13,248 of 16,384 sets) is the query nearest the budget.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-algos/src/optimiser/join_order/cost_based.rs`, `kermit-algos/src/optimiser/join_order/mod.rs`, `kermit-algos/src/optimiser/estimate.rs`, `kermit-algos/src/optimiser/cost_based.rs`, `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/lib.rs`, `kermit-algos/tests/cost_based_watdiv_plans.rs`, `kermit/tests/job_translate.rs`, `kermit/tests/lsqb_generate.rs`
  - **Interfaces:** exposes `CostBasedJoinOrder`, `CostBasedJoinOrder::DEFAULT_STATE_BUDGET`, `CostBasedJoinOrder::search`, `JoinOrdering` (`instantiate`, `axis_value`), `ln_containment_divisor` (`pub(super)`); uses `AtomStats`, `containment_divisor` (S1), `JoinOrderOptimiser`, `JoinOrder`, `derived_order`, `probe_plan` (S2)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos --lib optimiser && cargo test -p kermit-algos --test cost_based_watdiv_plans && cargo test -p kermit --test job_translate --test lsqb_generate'`
  - **Review:** deep (an exhaustive search with a budget; its exactness is checked against brute force)
  - **Form:** full (invented search logic with a bound, and the estimate every hash-index plan rests on)
  - **Reading:** spec § Decisions 7–9, § Design: `CostBasedJoinOrder`, § Testing; `kermit-algos/src/optimiser/cost_based.rs:68-90,244-313,690-900`; `kermit-algos/tests/cost_based_watdiv_plans.rs:1-60,200-240`; `kermit/tests/job_translate.rs:1-175`; `kermit/tests/lsqb_generate.rs:1-73`; `docs/optimisers/cost-based.md` § Search

- **Story 4** — Pairing, the planner and `prepare`.

  Adds `QueryOptimiser::default_join_ordering` (with `CostBasedOptimiser`'s override), `Planner`'s join-order part with `with_join_order`, `join_order` and the larger `required_statistics`, and `prepare`'s `ProbeKeys` step (spec § Design: `prepare`), exactly as the names contract gives them. No other `QueryOptimiser` implementation and no `Planner::new` call site changes. Tests, by the names contract: the planner pairs `CostBasedOptimiser` with `CostBasedJoinOrder` and `LexicographicOptimiser` with `DerivedJoinOrder` (observed through `required_statistics` and the order each plans on a query where the two differ), `with_join_order` overrides, and `required_statistics` is the larger level; in `lifecycle.rs`, under `ProbeKeys` with `cost-based` the executed body follows `CostBasedJoinOrder`'s order, `with_join_order(…, DerivedJoinOrder)` gives the derived order, and under `All` and `JoinKeys` a spy `JoinOrderOptimiser` records no call; `FixedJoinOrder`, and `every_join_order_on_the_hash_index_matches_the_oracle` in `all_orders.rs`, forcing every permutation of every shape's atoms on `HashIndex` under `BinaryHashJoin` against the nested-loop oracle; the two test-only optimisers and their four `define_multiway_join_test_suite!` invocations in `join_tests.rs`, beside the existing hash-index block. `lubm_mini_oracle.rs` and `lubm_cardinalities.rs` need no edit (spec § Testing). `kermit-algos/src/keyed/binary_hash_join.rs`'s module doc (`:26-30`), which says `plan_indexes` under `ProbeKeys` derives the join order from the optimiser's variable order, names the planner's join-order optimiser instead (`DerivedJoinOrder` by default, `CostBasedJoinOrder` under `cost-based`); a doc comment only, no code.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/optimiser/cost_based.rs`, `kermit-algos/src/optimiser/planner.rs`, `kermit-algos/src/keyed/binary_hash_join.rs`, `kermit/src/db/lifecycle.rs`, `kermit/tests/common/orders.rs`, `kermit/tests/join_tests.rs`, `kermit/tests/all_orders.rs`
  - **Interfaces:** exposes `QueryOptimiser::default_join_ordering`, `Planner::with_join_order`, `Planner::join_order`; uses `JoinOrderOptimiser`, `JoinOrder`, `DerivedJoinOrder`, `plan_indexes_with_join_order` (S2), `CostBasedJoinOrder`, `JoinOrdering` (S3)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos --lib optimiser && cargo test -p kermit --lib db && cargo test -p kermit --test join_tests --test all_orders --test lubm_mini_oracle'`
  - **Review:** deep (the pairing decides which planner every `Planner::new` site gets; a wrong default silently tests the old path)
  - **Form:** brief (a provided method, a struct field and one match in `prepare`; the tests carry the weight)
  - **Reading:** spec § Decisions 3, 5, 6, § Design: `QueryOptimiser` and `Planner`, `prepare`, § Testing; `kermit-algos/src/optimiser/mod.rs:37-60`; `kermit-algos/src/optimiser/planner.rs`; `kermit/src/db/lifecycle.rs:150-220,760-930`; `kermit/tests/common/orders.rs`; `kermit/tests/common/utils.rs:120-240`; `kermit/tests/join_tests.rs:900-928`; `kermit/tests/all_orders.rs:430-480`

- **Story 5** — The flag, its validation and the axis.

  Adds `--join-order` to `PlannerArgs`, `PlannerArgs::join_ordering`, `instantiate` over `with_join_order`, `DsFlag::JoinOrder` with its row in `DsFlag::structures`, the `join_order` axis and the `join order` metadata line in `kermit/src/bench/run.rs`, and the join order as the last segment of the hash-index cell's Criterion group (spec § CLI, reports and kermit-lab, answered in drafting), exactly as the names contract gives them; `PlannerArgs::given` and `validate_planner_choices` carry the flag to the #86 checks on every path in `kermit/src/main.rs`, and `sweep_cells` and `resolve_sweep` see it as they see the `--ds-*` flags. The flag is "given" only when passed explicitly, so a run that leaves it unset never errors. Unit tests in `options.rs` beside the existing `is only valid with --indexstructure` tests; `kermit/tests/cli_join_order_choice.rs` with the names contract's tests, modelled on `kermit/tests/cli_optimiser_choice.rs` and `kermit/tests/cli_bench_run_ds_flag_reach.rs`: accepted with `-i hash-index -a binary-hash-join`; refused with `-i tree-trie`, under `-i all -a leapfrog-triejoin`, and on an `--engine`-only run (that CLI test is gated on `engine-duckdb`; the `sweep_cells` unit test carries the check in a default build); under `--optimiser cost-based` with the flag unset the hash-index row's `join_order` is `cost-based`, under `lexicographic` `derived`, and an explicit flag wins; under `-i all -a all` only the hash-index rows carry the axis; two runs differing only in `--join-order` report different `criterion_groups`. The existing group-name tests in `run.rs` pass the new `JoinOrdering` argument, their expected names unchanged for every cell but the hash index. Runs `triangle` only (no generator, no network).

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/options.rs`, `kermit/src/bench/run.rs`, `kermit/src/main.rs`, `kermit/tests/cli_join_order_choice.rs`, `kermit/tests/cli_bench_run_group_collision.rs`
  - **Interfaces:** exposes `--join-order`, `PlannerArgs::join_ordering`, `PlannerArgs::given`, `validate_planner_choices`, `DsFlag::JoinOrder`, `SweepCell::group_segment`'s join-order argument, the `join_order` report axis; uses `JoinOrdering` (S3), `QueryOptimiser::default_join_ordering`, `Planner::with_join_order` (S4)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit -- options bench::run && cargo test -p kermit --test cli_join_order_choice --test cli_optimiser_choice --test cli_bench_run_ds_flag_reach --test cli_bench_run_group_collision'`
  - **Review:** deep (a report must not name a join order that did not run, #56)
  - **Form:** brief (a flag, a table row and an axis, over existing validation and report paths; the checks on the four `main.rs` paths reuse #86's `validate_ds_flags` through the contract's `PlannerArgs::given` and `validate_planner_choices`, the refusal messages are the contract's, and the group segment is the contract's one conditional suffix; owner, 2026-11-17)
  - **Reading:** spec § Decisions 5, 11, § CLI, reports and kermit-lab; `kermit/src/options.rs:20-125,220-245,600-620`; `kermit/src/bench/run.rs:40-140,400-420,600-660,765-875,940-1020`; `kermit/src/main.rs:760-780,860-880,980-1000`; `kermit/tests/cli_optimiser_choice.rs`; `kermit/tests/cli_bench_run_ds_flag_reach.rs`

- **Story 6** — kermit-lab's back-fill.

  Adds `"join_order"` to `_AXIS_STR_KEYS` in `python/kermit-lab/kermit_lab/frame.py`, so `kl.load` keeps the axis, and the join-scoped registry `SCOPED_JOIN_AXIS_DEFAULTS` with its one entry `("join_order", "HashIndex"): "derived"` in `python/kermit-lab/kermit_lab/defaults.py`, filled by `apply_axis_defaults` only on hash-index rows whose `algorithm` is set, exactly as the names contract gives them. Tests, by the names contract: a frame of hash-index join rows without the axis gets `derived`; TreeTrie, ColumnTrie and HashTrie rows, an engine row and a `bench ds` hash-index row keep NaN; a report carrying `join_order` loads with the column (`test_frame.py`). No `AXIS_PHASES` entry (spec § CLI, reports and kermit-lab) and no `SCHEMA_VERSION` change.

  - **Developer:** junior-dev
  - **Files:** `python/kermit-lab/kermit_lab/defaults.py`, `python/kermit-lab/kermit_lab/frame.py`, `python/kermit-lab/tests/test_defaults.py`, `python/kermit-lab/tests/test_frame.py`
  - **Interfaces:** none; reads the `join_order` axis name and its `derived` value from the names contract
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cd python/kermit-lab && uv run --locked --group test pytest -q tests/test_defaults.py tests/test_frame.py'`
  - **Review:** light (one axis key, one small registry and their tests)
  - **Form:** brief (one axis key and a one-entry registry over the existing back-fill)
  - **Reading:** spec § CLI, reports and kermit-lab; `python/kermit-lab/kermit_lab/defaults.py:1-156`; `python/kermit-lab/kermit_lab/frame.py:25-120`; `python/kermit-lab/tests/test_defaults.py`; `python/kermit-lab/tests/test_frame.py`

- **Story 7** — Documentation.

  Writes `docs/optimisers/cost-based-join-order.md` and `docs/optimisers/derived-join-order.md` from `docs/optimisers/TEMPLATE.md`. The cost-based page covers the plan space, C_out and why it is the join's work, the estimate and how it differs from the variable search's, the search, the budget with the reached-set counts of spec § Premises and the three pins (committed YAMLs, JOB, LSQB) that hold every committed query inside it, the log-space estimate and why, the worked example as `worked_example_join_orders` pins it, the citations (Selinger 1979, Leis et al. 2015 §5.4 and §6.3, and the Table 2 naming caveat), and an empty "Measurements" section that the acceptance probes fill after the plan. The derived page covers today's rule and its `q2` weakness. Updates every other site spec § Documentation lists: `docs/optimisers/cost-based.md` (the pairing, the shared estimator), `docs/algorithms/binary-hash-join.md` ("Where the join order comes from" and its line 11), `docs/specs/bench-report-schema.md` (the axis, and the hash-index group's join-order segment wherever it describes `criterion_groups`), decision 2 of `docs/specs/2026-11-02-binary-hash-join-design.md` (a one-line note pointing at the new spec), CLAUDE.md (the Key Trait Hierarchy's `QueryOptimiser` and `Planner` entries and a `JoinOrderOptimiser` entry, the index-planning gotcha's `join_order.rs`, a short "Adding a join-order optimiser" recipe after "Adding a new query optimiser", a Build Commands example with `--join-order`, the bench-report gotcha's axes, the bench `--name` semantics gotcha (the hash-index group ends with the join order; `--optimiser` still needs its own `--name`), the Component Reference Docs list), and `ARCHITECTURE.md`'s planning paragraphs. CLAUDE.md names `kermit-algos/src/join_order.rs` twice, in the Relation bullet of the Key Trait Hierarchy and in the index-planning gotcha, and both go. `USAGE.md` documents `--join-order` in its "Pick the query optimiser" section, in its `hash-index` paragraph (which lists the flags `hash-index` takes) and beside `--optimiser` in the `bench run` flags; `docs/specs/benchmarking-architecture.md` adds it to its selection-flag lists. `docs/data-structures/hash-index.md`'s join-order micro-example says the order it shows is the derived one. Two more pages name `kermit-algos/src/join_order.rs`, which Story 2 removes: `kermit-algos/README.md`'s tree line (now `probe_plan.rs` and `optimiser/join_order/`) and `docs/benchmarks/LSQB.md`'s Future work (the path only; the rest of that history stays).

  - **Developer:** junior-dev
  - **Files:** `docs/optimisers/cost-based-join-order.md`, `docs/optimisers/derived-join-order.md`, `docs/optimisers/cost-based.md`, `docs/algorithms/binary-hash-join.md`, `docs/specs/bench-report-schema.md`, `docs/specs/2026-11-02-binary-hash-join-design.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `kermit-algos/README.md`, `docs/benchmarks/LSQB.md`, `USAGE.md`, `docs/specs/benchmarking-architecture.md`, `docs/data-structures/hash-index.md`
  - **Interfaces:** none; cites the names contract's types, flag, axis and test names
  - **Verify:** `bash -c 'test -f docs/optimisers/cost-based-join-order.md && test -f docs/optimisers/derived-join-order.md && grep -q "JoinOrderOptimiser" CLAUDE.md && grep -q "probe_plan.rs" CLAUDE.md && grep -q -- "--join-order" CLAUDE.md && grep -q "join_order" docs/specs/bench-report-schema.md && grep -q "2026-11-17-binary-join-order-design" docs/specs/2026-11-02-binary-hash-join-design.md && grep -q "JoinOrderOptimiser" ARCHITECTURE.md && ! grep -q "src/join_order.rs" kermit-algos/README.md docs/algorithms/binary-hash-join.md docs/benchmarks/LSQB.md CLAUDE.md ARCHITECTURE.md'`
  - **Review:** light (prose only; no code)
  - **Form:** brief (documentation of what Stories 2–6 built)
  - **Drafts after:** Story 2, Story 3, Story 4, Story 5, Story 6
  - **Reading:** spec § Summary, § Decisions, § Design: `CostBasedJoinOrder`, § Premises, § Documentation; `docs/optimisers/TEMPLATE.md`; `docs/optimisers/cost-based.md`; `docs/algorithms/binary-hash-join.md:1-60`; `ARCHITECTURE.md:405-416`; `docs/specs/2026-11-02-binary-hash-join-design.md:60-80`; `kermit-algos/README.md:1-40`; `docs/benchmarks/LSQB.md:435-460`

<!-- plan_join: the stories below are generated from the drafts; edit the drafts, then re-join -->

## Story 1: The shared estimator

- **Developer:** junior-dev
- **Files:** `kermit-algos/src/optimiser/estimate.rs`, `kermit-algos/src/optimiser/cost_based.rs`, `kermit-algos/src/optimiser/mod.rs`
- **Interfaces:** exposes `AtomStats`, `AtomStats::of`, `AtomStats::projection_size`, `containment_divisor` (`pub(super)`); uses nothing from other stories
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos --lib optimiser && cargo test -p kermit-algos --test cost_based_watdiv_plans'`
- **Review:** light (a move and one extracted loop; the existing plan-pinning tests are the check)
- **Form:** mechanical (moves `AtomStats` and extracts the divisor loop verbatim; no behaviour changes)

This story moves the System R estimator's per-atom statistics out of `cost_based.rs` into a new shared module, `kermit-algos/src/optimiser/estimate.rs`, so that Story 3's `CostBasedJoinOrder` reads the same numbers the variable search does. `AtomStats` (with `of` and `projection_size`) moves unchanged, and the denominator loop of `CostModel::estimate` becomes the free function `containment_divisor`, extracted verbatim. It also corrects `DEFAULT_STATE_BUDGET`'s docstring, which still counts variables (pre-#116). No behaviour changes: every `cost-based` variable plan is as it was, which `worked_example_estimates`, `worked_example_plans`, `the_search_finds_the_cheapest_order` and `kermit-algos/tests/cost_based_watdiv_plans.rs` check as they stand. No landmine marker appears in this story's code.

Every task leaves the tree green: after each, `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser` passes. Commit messages follow the repo's conventional-commit style (`refactor(algos): …`).

### Task 1.1: Move `AtomStats` into `estimate.rs`

**Files:**
- Create: `kermit-algos/src/optimiser/estimate.rs`
- Modify: `kermit-algos/src/optimiser/cost_based.rs:112-153` (the struct and its `impl` leave; `use` list at `:3-15` gains one path)
- Modify: `kermit-algos/src/optimiser/mod.rs:18-24` (one `mod` line)

What moves, cut and pasted with its doc comments, bodies unchanged:

| Item | Path now | New path | New visibility |
|---|---|---|---|
| `struct AtomStats { tuples, distinct }` | `cost_based.rs:113-117` | `estimate.rs` | `pub(super)`, and `pub(super)` on both fields |
| `AtomStats::of(name, arity, stats)` | `cost_based.rs:123` | `estimate.rs`, the same `impl AtomStats` | `pub(super)` |
| `AtomStats::projection_size(&self, columns)` | `cost_based.rs:140` | `estimate.rs`, the same `impl AtomStats` | `pub(super)` |

- [ ] **Step 1: List the uses to rewrite**

```
grep -n 'AtomStats\|projection_size' kermit-algos/src/optimiser/cost_based.rs
```

At `6a08f302` it prints 6 lines: `113` (the struct), `119` (the `impl`), `140` (`projection_size`'s definition), `158` (`CostModel::atoms: Vec<AtomStats>`), `185` (`AtomStats::of(…)` in `CostModel::new`) and `220` (`atom.projection_size(…)` in `estimate`). The last three are uses and need no edit beyond the import below: a method call and a type name resolve through the `use`, and the fields `atom.tuples` / `atom.distinct` read through `pub(super)` fields.

- [ ] **Step 2: Create `estimate.rs`**

Cut `cost_based.rs:112-153` (from `/// One body atom's statistics, as the estimate reads them.` to the closing brace of `impl AtomStats`) into the new file below the header, and add the visibilities of the table. The header is the only new code:

```rust
//! The System R estimate's inputs, shared by the variable search
//! ([`CostBasedOptimiser`](crate::CostBasedOptimiser)) and the join-order
//! search: one body atom's statistics, and the containment divisor of a
//! join's size.

use crate::optimiser::CatalogStats;
```

One doc link in the moved text names `CardinalityOptimiser`, which this file does not import: in `AtomStats::of`'s doc comment, write ``[`CardinalityOptimiser`](crate::CardinalityOptimiser)`` for ``[`CardinalityOptimiser`]``. The item heads become:

```rust
pub(super) struct AtomStats {
    pub(super) tuples: f64,
    /// Distinct values per column.
    pub(super) distinct: Vec<f64>,
}
```

and `pub(super) fn of(` and `pub(super) fn projection_size(` on the two methods.

- [ ] **Step 3: Rewire the two parents**

In `kermit-algos/src/optimiser/mod.rs`, add `mod estimate;` between `mod cost_based;` and `mod lexicographic;` (`:19-20`). In `cost_based.rs`, extend the `optimiser::{ … }` group of the `use` at `:6-8` with `estimate::AtomStats` (`rustfmt` sorts it).

- [ ] **Step 4: Gate**

```
direnv exec . cargo fmt --all
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser
```

Expected: `test result: ok.`, the same number of tests as before the move (none added or removed), `worked_example_estimates` and `worked_example_plans` among them.

- [ ] **Step 5: Commit**

```
git add -N kermit-algos/src/optimiser/estimate.rs
git commit -m "refactor(algos): move the System R atom statistics into optimiser/estimate.rs" -- kermit-algos/src/optimiser/estimate.rs kermit-algos/src/optimiser/cost_based.rs kermit-algos/src/optimiser/mod.rs
```

### Task 1.2: Extract `containment_divisor`

**Files:**
- Modify: `kermit-algos/src/optimiser/estimate.rs` (append the function and its test)
- Modify: `kermit-algos/src/optimiser/cost_based.rs:231-240` (`CostModel::estimate`'s denominator loop; the `use` gains `containment_divisor`)
- Test: `kermit-algos/src/optimiser/estimate.rs`

| Item | Path now | New path | New visibility |
|---|---|---|---|
| the denominator loop of `CostModel::estimate` | `cost_based.rs:231-239` | `estimate.rs::containment_divisor(distinct_of: &mut [Vec<f64>], met: &[usize]) -> f64` | `pub(super)` |

- [ ] **Step 1: Write the failing test**

Append to `estimate.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::containment_divisor;

    /// A variable in `met` contributes every column's distinct count except
    /// its smallest; a variable not in `met` contributes nothing.
    #[test]
    fn the_divisor_skips_each_variables_smallest_count() {
        let mut distinct_of = vec![vec![40.0, 10.0], vec![30.0], vec![5.0, 0.0]];
        // Variable 0: 40 (10 is its smallest). Variable 2: 5 (0 is its smallest).
        assert_eq!(containment_divisor(&mut distinct_of, &[0, 2]), 40.0 * 5.0);
    }

    /// An empty column's count of 0 is clamped to 1, not divided by.
    #[test]
    fn an_empty_columns_count_is_clamped_to_one() {
        let mut distinct_of = vec![vec![0.0, 0.0]];
        assert_eq!(containment_divisor(&mut distinct_of, &[0]), 1.0);
    }
}
```

Fails without: `the_divisor_skips_each_variables_smallest_count`: the loop multiplying `counts[0..]` (the smallest included) gives `10 · 40 · 1 · 5 = 2000` (the smallest's 0 clamped to 1), not `200`; `an_empty_columns_count_is_clamped_to_one`: without `count.max(1.0)` the divisor is `0.0`, not `1.0`.

- [ ] **Step 2: Run it to see it fail**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser::estimate
```

Expected: a compile error, ``unresolved import `super::containment_divisor` `` (E0432).

- [ ] **Step 3: Extract**

The uses to rewrite: `grep -n 'denominator' kermit-algos/src/optimiser/cost_based.rs` prints 3 lines at `6a08f302` (`231`, `237`, `240`), all inside `CostModel::estimate`.

What moves: the loop at `cost_based.rs:231-239` (`let mut denominator = 1.0;` through the closing brace of `for v in met`), cut and pasted as the body of the new function appended to `estimate.rs` above the `tests` module, with two edits: its header takes `met: &[usize]` by reference, so `for v in met` reads `for &v in met`, and the body ends by returning `denominator`. The loop body (the `sort_by(f64::total_cmp)`, the `counts[1..]` walk, the `count.max(1.0)` clamp and its comment) is unchanged, so the multiplications happen in the same order and the result is bit-identical. The signature, with the doc comment it carries:

```rust
/// The divisor of the System R join-size estimate: for each variable in
/// `met`, the product of the distinct counts of every column it occupies
/// except the smallest (containment of value sets), each clamped to at least
/// 1. `distinct_of[v]` holds variable `v`'s column counts and is sorted in
/// place. `met` lists each variable once, and each has at least one count.
pub(super) fn containment_divisor(distinct_of: &mut [Vec<f64>], met: &[usize]) -> f64 {
```

In `cost_based.rs`, replace lines `:231-240` (the cut loop and the `numerator / denominator` line that follows it) with the one call, and extend the `use` of Task 1.1 to `estimate::{containment_divisor, AtomStats}`:

```rust
        numerator / containment_divisor(&mut distinct_of, &met)
```

- [ ] **Step 4: Run it to see it pass**

```
direnv exec . cargo fmt --all
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --test cost_based_watdiv_plans
```

Expected: `test result: ok.` for both, the two new `estimate::tests` among the first's, and the plan-pinning tests (`worked_example_plans`, `the_search_finds_the_cheapest_order`, the WatDiv templates) unchanged.

- [ ] **Step 5: Commit**

```
git commit -m "refactor(algos): extract the containment divisor of the System R estimate" -- kermit-algos/src/optimiser/estimate.rs kermit-algos/src/optimiser/cost_based.rs
```

### Task 1.3: Correct `DEFAULT_STATE_BUDGET`'s docstring

**Files:**
- Modify: `kermit-algos/src/optimiser/cost_based.rs:52-56`

- [ ] **Step 1: Replace the docstring**

Replace these lines (the `DEFAULT_STATE_BUDGET` doc comment, which counts variables and predates #116):

```rust
    /// The default [`state_budget`](Self::state_budget): 2¹⁴ = 16,384 sets,
    /// every subset of 14 variables. A query of up to 14 variables is always
    /// searched in full, since its 2ⁿ − 1 sets fit the budget; the budget only
    /// bounds the planning time of a query of more. The most any committed
    /// query has is 12 variables (4,095 sets).
```

with:

```rust
    /// The default [`state_budget`](Self::state_budget): 2¹⁴ = 16,384 sets,
    /// every subset of 14 join keys. The search orders the join keys only
    /// (#116), so a query of up to 14 join keys is always searched in full
    /// however many variables are payload, since its 2ᵏ − 1 sets fit the
    /// budget; the budget only bounds the planning time of a query of more.
    /// The largest committed query, WatDiv's q0034, has 12 variables but three
    /// join keys, so it reaches 7 sets.
```

- [ ] **Step 2: Gate**

```
direnv exec . cargo fmt --all
bash -c 'RUSTDOCFLAGS=-Dwarnings direnv exec . env CARGO_INCREMENTAL=0 cargo doc --no-deps -p kermit-algos'
direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit-algos --all-targets -- -D warnings
```

Expected: both finish with no warning (`doc_markdown` accepts the backticked identifiers; the doc is comment-only).

- [ ] **Step 3: Commit**

```
git commit -m "docs(algos): DEFAULT_STATE_BUDGET counts join keys, not variables" -- kermit-algos/src/optimiser/cost_based.rs
```

## Story 2: The join-order seam

- **Developer:** intermediate-dev
- **Files:** `kermit-algos/src/join_order.rs`, `kermit-algos/src/probe_plan.rs`, `kermit-algos/src/optimiser/join_order/mod.rs`, `kermit-algos/src/optimiser/join_order/derived.rs`, `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/index_plan.rs`, `kermit-algos/src/lib.rs`
- **Interfaces:** exposes `JoinOrderOptimiser`, `JoinOrder`, `JoinOrderError`, `DerivedJoinOrder`, `plan_indexes_with_join_order` (public); `derived_order`, `ProbePlan`, `probe_plan`, `probe_plan::suite` (crate-private); uses nothing from other stories
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos && cargo build -p kermit'`
- **Review:** deep (index planning decides every key the binary hash join probes on)
- **Form:** brief (the trait and types are the contract's; the restructure's output is pinned by the existing `join_order` and `index_plan` tests; `JoinOrder::validate`'s bounds check (length, range, repeats) is the contract's and pinned by its three refusal tests, and the index-id allocation and spec merging of `plan_indexes_with_join_order` move unchanged from today's `ProbeKeys` path, pinned by `plan_indexes`'s equality test; owner, 2026-11-17)

This story separates the binary hash join's join order from its variable order. Today `kermit-algos/src/join_order.rs` reads a variable order as a left-deep join order and, in the same function, turns that order into each atom's key length and the reordered plan V′. The story splits the two halves: `optimiser/join_order/derived.rs` keeps the driver-choice rule (`derived_order`, returning only the atoms, a `JoinOrder`), and `probe_plan.rs` (the old file, renamed) keeps the mechanical half (`probe_plan`, which replays any `JoinOrder` through `Joiner` into a `ProbePlan`). `optimiser/join_order/mod.rs` adds the seam itself, the `JoinOrderOptimiser` trait with `JoinOrder` and `JoinOrderError`, and `index_plan.rs` gains `plan_indexes_with_join_order`, which plans the `ProbeKeys` indexes from an explicit order. `plan_indexes` under `ProbeKeys` calls it on `derived_order`'s order, so every output is unchanged: the existing `index_plan.rs` tests and the moved `join_order.rs` tests pass as they stand, except that the sweep test `under_probe_keys_every_suite_shape_under_every_order_plans_its_join_order` (`index_plan.rs:707`) calls the removed `join_order` function at `index_plan.rs:716`, and calls `probe_plan(&accesses.query, &plan, &derived_order(&accesses.query, &plan))` instead, its assertions unchanged. Nothing outside `kermit-algos` changes, and no trie cell, engine or other optimiser moves. The story's code holds no landmine marker, and invents no logic for stores, concurrency, bounds beyond `JoinOrder::validate`'s permutation check, or auth: the driver-choice loop, the key computation and the index-id allocation and spec merging all move unchanged. Names are the names contract's (`JoinOrderOptimiser`, `JoinOrder`, `JoinOrderError`, `DerivedJoinOrder`, `derived_order`, `ProbePlan`, `probe_plan`, `suite::QUERIES`, `plan_indexes_with_join_order`); `Joiner`'s methods, `JoinOrder`'s file-local helpers and the test helpers are this story's own.

The commands below carry the profile prefix `direnv exec . env CARGO_INCREMENTAL=0`. `#![deny(missing_docs)]` is on in `kermit-algos`: every new `pub` item, and every field of a `pub` enum variant, carries a doc comment, and doc comments backtick code-like identifiers (clippy `doc_markdown`).

### Task 2.1: `JoinOrder`, `JoinOrderError` and the `JoinOrderOptimiser` trait

**Files:**
- Create: `kermit-algos/src/optimiser/join_order/mod.rs`
- Modify: `kermit-algos/src/optimiser/mod.rs` (the `mod` list at lines 18-24, before `mod lexicographic;`, and the `pub use` block at lines 26-34)

This task defines the three types of the contract's "Join-order seam" in `join_order/mod.rs`, with nothing else in the file yet (Story 3 later adds `JoinOrdering` here, and Task 2.2 adds `mod derived;`):

- `pub trait JoinOrderOptimiser`: `fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder`, and the provided `fn required_statistics(&self) -> StatisticsLevel`, returning `StatisticsLevel::TupleCounts`. Object safe, since `Planner` will hold `Box<dyn JoinOrderOptimiser>`. Its doc says it chooses the left-deep order in which a binary join joins a query's atoms, that `query` is the access query as `QueryOptimiser::plan` receives it, and that `plan` is its variable order.
- `pub struct JoinOrder { atoms: Vec<usize> }`, deriving `Clone, Debug, PartialEq, Eq`, the body atoms (indices into `query.body`) in join order, with `pub fn new(atoms: Vec<usize>) -> JoinOrder`, `pub fn atoms(&self) -> &[usize]` and `pub fn validate(&self, query: &JoinQuery) -> Result<(), JoinOrderError>`. `validate` accepts exactly the permutations of `0..query.body.len()`, and reports the first violation in this order: the length (`atoms.len() != query.body.len()` gives `Length { atoms: atoms.len(), body: query.body.len() }`), then the first atom, scanning left to right, that is `>= body` (`OutOfRange { atom, body }`), then the first atom that occurred earlier in the scan (`Repeated { atom }`).
- `pub enum JoinOrderError { Length { atoms: usize, body: usize }, OutOfRange { atom: usize, body: usize }, Repeated { atom: usize } }`, deriving `Clone, Debug, PartialEq, Eq`, with a hand-written `fmt::Display`, as `PlanError` has in `optimiser/plan.rs:36-59`, and `impl std::error::Error`. The messages are the contract's, exactly: `the join order lists {atoms} atoms for a body of {body}`; `the join order names atom {atom}, but the body has {body}`; `the join order lists atom {atom} twice`.

`optimiser/mod.rs` gets `mod join_order;` (between `mod estimate;`, which Story 1 adds, and `mod lexicographic;`) and `join_order::{JoinOrder, JoinOrderError, JoinOrderOptimiser}` in its `pub use` block. The imports of `join_order/mod.rs` are `super::{CatalogStats, QueryPlan, StatisticsLevel}`, `kermit_parser::JoinQuery` and `std::fmt`.

- [ ] **Step 1: Write the failing tests**

Add `#[cfg(test)] mod tests` to `join_order/mod.rs`, and the `mod join_order;` line and the `pub use` entry to `optimiser/mod.rs`, with the three types not yet defined. The module's fixture is `Q(X, Y, Z) :- R(X, Y), S(Y, Z), T(X, Z).` parsed as a `JoinQuery` (body of 3 atoms). The tests:

- `a_permutation_validates`: `JoinOrder::new(vec![0, 1, 2])` and `JoinOrder::new(vec![2, 0, 1])` validate to `Ok(())`.
- `a_short_or_long_order_is_refused_by_length`: `new(vec![0, 1])` gives `Err(JoinOrderError::Length { atoms: 2, body: 3 })`, `new(vec![0, 1, 2, 0])` gives `Err(Length { atoms: 4, body: 3 })` (the length check comes before the repeat check), and the first's `to_string()` is exactly `the join order lists 2 atoms for a body of 3`.
- `an_out_of_range_atom_is_refused`: `new(vec![0, 1, 3])` gives `Err(OutOfRange { atom: 3, body: 3 })` with `to_string()` exactly `the join order names atom 3, but the body has 3`, and `new(vec![0, 0, 5])` gives `OutOfRange { atom: 5, body: 3 }`, not `Repeated` (range is checked before repeats).
- `a_repeated_atom_is_refused`: `new(vec![0, 1, 1])` gives `Err(Repeated { atom: 1 })` with `to_string()` exactly `the join order lists atom 1 twice`, and `new(vec![2, 2, 0])` gives `Repeated { atom: 2 }` (the repeated atom is the later occurrence's value).
- `the_error_is_a_std_error`: a helper `fn is_error(_: &dyn std::error::Error) {}` accepts `&JoinOrderError::Repeated { atom: 0 }`.
- `required_statistics_defaults_to_tuple_counts`: a test-local unit struct implementing `JoinOrderOptimiser` with only `join_order` (returning `JoinOrder::new` of the identity over `query.body.len()`), used through `&dyn JoinOrderOptimiser`, has `required_statistics() == StatisticsLevel::TupleCounts`.

Fails without: a_permutation_validates: `validate` returning an error for a permutation (for example comparing `atoms` to the identity).
Fails without: a_short_or_long_order_is_refused_by_length: the length check removed (the long order would report `Repeated`, the short one `Ok`) or its message changed.
Fails without: an_out_of_range_atom_is_refused: the range check removed or moved after the repeat check.
Fails without: a_repeated_atom_is_refused: the repeat check removed (a length-3, in-range order with a repeat would validate).
Fails without: the_error_is_a_std_error: `impl std::error::Error for JoinOrderError` removed (a compile error).
Fails without: required_statistics_defaults_to_tuple_counts: the provided method removed (a compile error) or defaulting to `ColumnDistinct`.

- [ ] **Step 2: Run it to see it fail**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser::join_order
```

Expected: the build fails with `error[E0412]: cannot find type` for `JoinOrder`, `JoinOrderError` and `JoinOrderOptimiser`.

- [ ] **Step 3: Implement**

Define the three types as described above, with their doc comments (the variant fields of `JoinOrderError` documented: `atoms`, `body`, `atom`).

- [ ] **Step 4: Run it to see it pass**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser::join_order
```

Expected: the six tests above pass, and `cargo build -p kermit-algos` raises no `dead_code` or `unused` warning (the types are `pub` and re-exported from `optimiser`).

- [ ] **Step 5: Commit**

```
git add -N kermit-algos/src/optimiser/join_order/mod.rs
git commit -m "feat(algos): the JoinOrderOptimiser seam, JoinOrder and its validation" -- kermit-algos/src/optimiser/join_order/mod.rs kermit-algos/src/optimiser/mod.rs
```

### Task 2.2: `probe_plan.rs` and `derived.rs`: the split of `join_order.rs`

**Files:**
- Create: `kermit-algos/src/probe_plan.rs`
- Create: `kermit-algos/src/optimiser/join_order/derived.rs`
- Modify: `kermit-algos/src/lib.rs:36` (`mod join_order;` becomes `mod probe_plan;`, placed after `mod placeholder_rewrite;` at line 39 to keep the list alphabetical)
- Modify: `kermit-algos/src/optimiser/join_order/mod.rs` (`mod derived;`, and the two re-exports)
- Modify: `kermit-algos/src/optimiser/mod.rs` (the `pub use` block)
- Modify: `kermit-algos/src/index_plan.rs:21` (the import), `:110` (the one `join_order(source, plan)` call), `:214` (the test import of `join_order::suite`), `:716` (the sweep test's call)
- Test: `kermit-algos/src/probe_plan.rs`, `kermit-algos/src/optimiser/join_order/derived.rs`

The tree stays green only if the rename, the new `derived_order`, and `index_plan.rs`'s calls change together, so this is one task. Run `git mv kermit-algos/src/join_order.rs kermit-algos/src/probe_plan.rs` first.

**`probe_plan.rs`** keeps `Joiner`, the `suite` test module and the properties-check helpers, and changes as follows:

- `pub(crate) struct JoinOrder` becomes `pub(crate) struct ProbePlan` with the same three fields (`atoms`, `key_lens`, `plan`, all `pub(crate)`) and the same derives (`Clone, Debug, PartialEq, Eq`). Its field docs stay.
- `pub(crate) fn join_order(query, plan) -> JoinOrder` (lines 55-100) becomes `pub(crate) fn probe_plan(query: &JoinQuery, plan: &QueryPlan, order: &JoinOrder) -> ProbePlan` (the `JoinOrder` here is `crate::optimiser::JoinOrder`). It builds a `Joiner` over `analyse(query)` and `plan`, calls `Joiner::join` once per atom of `order.atoms()` in that order, and returns the joiner's `ProbePlan`. The driver-choice `while` loop (lines 68-87) is gone from this file: it moves to `derived.rs`. The assertion at lines 88-92 stays, here, with its message prefixed `probe_plan:` and ending `the plan names a variable that no atom carries`: after the last join, the `V′` the joiner built has as many variables as `plan`. `probe_plan` does not validate `order`; its callers (`plan_indexes_with_join_order`, which validates, and `derived_order`, a permutation by construction) do.
- `Joiner` (lines 102-142) becomes `pub(crate)` so that `derived.rs` can drive it, with these `pub(crate)` members, which are this story's own names: `Joiner::new(plan: &'a [usize], analysis: &'a QueryAnalysis) -> Joiner<'a>` (the field initialisation of lines 59-67, `bound` sized `analysis.num_vars`, `joined` and the vectors sized from `analysis.predicate_variables`), `bound_in(&self, atom) -> usize` (as today), `is_bound(&self, variable) -> bool`, `is_joined(&self, atom) -> bool`, `joined_count(&self) -> usize` (the number of atoms joined so far), `join(&mut self, atom)` (as today: key length is `bound_in(atom)`, the atom's unbound variables are bound in `plan` order, appended to the ordering), `atoms(&self) -> &[usize]` (the atoms joined so far, in order), and `finish(self) -> ProbePlan` (carrying lines 88-99, the assertion and the struct build). The fields themselves stay private.
- The module documentation (lines 1-28) is split. It keeps, for `probe_plan.rs`: that a join order is turned into each atom's key (its variables bound before it joins) and the reordered plan `V′` (for each atom in order, its variables not bound before it joined, each group in `V` order); that in `V′` every key variable precedes the atom's new variables, so an index whose columns follow `V′` has its key first; and that the first atom's key is empty, as is the key of an atom joined across a cross product, an empty key selecting every row. It says that the order itself comes from a `JoinOrderOptimiser` (naming `DerivedJoinOrder` for today's rule), that it reads only the atoms' variables and the plan, never data, belongs to no iterator family, and that index planning applies it under `TrieLevels::ProbeKeys` (`plan_indexes_with_join_order`). The pseudocode of lines 12-22 moves to `derived.rs`, apart from its last line (the `V′` rule), which stays here.
- The `suite` module (lines 144-215) is unchanged, and its doc comment says the module is shared by the tests of `probe_plan`, of `derived` and of `index_plan`.

New unit tests of `probe_plan` (in `probe_plan.rs`'s `tests` module, with the helpers `plan_of` and `expected` as the moved tests use them; the old `tests` module's contents all move to `derived.rs`):

- `an_explicit_order_is_replayed_with_growing_keys`: on `Q(A, B, C) :- R(A, B), S(B, C), T(A, C).` (`A`, `B`, `C` numbered 0, 1, 2) under the plan `[A, B, C]`, the order `[2, 0, 1]` (`T`, `R`, `S`) gives `ProbePlan { atoms: [2, 0, 1], key_lens: [0, 1, 2], plan: [0, 2, 1] }`: `T` binds `A` then `C`, `R` has `A` bound and binds `B`, `S` has both bound.
- `a_cross_product_order_has_empty_keys`: on `Q(A, B, C, D) :- R(A, B), S(C, D).` (numbered 0 to 3) under `[A, B, C, D]`, the order `[1, 0]` gives `ProbePlan { atoms: [1, 0], key_lens: [0, 0], plan: [2, 3, 0, 1] }`.
- `a_shared_variable_moves_ahead_in_the_reordered_plan`: on `Q(X, Y, Z) :- P(X, Z), S(Y, Z).` (0, 1, 2) under `[X, Y, Z]`, the order `[1, 0]` gives `ProbePlan { atoms: [1, 0], key_lens: [0, 1], plan: [1, 2, 0] }`.
- `an_empty_body_gives_the_empty_probe_plan`: the query of the moved test `a_query_with_no_accesses_has_the_empty_order` (no accesses, empty plan) with `JoinOrder::new(vec![])` gives `ProbePlan { atoms: [], key_lens: [], plan: [] }`.
- `a_plan_variable_no_atom_carries_panics`: `#[should_panic(expected = "the plan names a variable that no atom carries")]`; `Q(A, B) :- R(A, B).` with the plan `[0, 1, 2]` and order `[0]`.

Fails without: an_explicit_order_is_replayed_with_growing_keys: `probe_plan` ignoring `order` (joining in body order would give `[0, 1, 2]`).
Fails without: a_cross_product_order_has_empty_keys: `V′` listing variables in plan order instead of per joined atom (it would give `[0, 1, 2, 3]`).
Fails without: a_shared_variable_moves_ahead_in_the_reordered_plan: the key length fixed at 0 for every atom (it would give `[0, 0]`), or `V′` listing the variables in plan order (it would give `[0, 1, 2]`).
Fails without: an_empty_body_gives_the_empty_probe_plan: `probe_plan` indexing the first atom unconditionally.
Fails without: a_plan_variable_no_atom_carries_panics: the length assertion in `Joiner::finish` removed (`probe_plan` would return a `V′` shorter than the plan).

**`derived.rs`** holds the rule. Its module documentation carries the moved text: that a variable order is a sequence of binding events, read left to right, each variable not yet bound being bound by joining an atom that carries it; the pseudocode block (lines 12-22 of today's file, less its `V′` line); that the rule reads only the atoms' variables and the plan; and a note that `q2`-shaped queries can reach join orders it cannot (spec decision 2: the rule's tie-break picks the same comment atom under every variable order). Its items:

- `pub(crate) fn derived_order(query: &JoinQuery, plan: &QueryPlan) -> JoinOrder`: today's driver-choice loop (lines 68-87), moved. It builds a `Joiner` (`Joiner::new(&plan.variable_ordering, &analysis)`) and, while `joined_count()` is below the atom count, picks `u` as the first variable of the plan not bound (`is_bound`), picks `driver` as, among the unjoined atoms (`!is_joined`) carrying `u`, the one minimising `(Reverse(bound_in(a)), a)`, joins it, then joins, in body order, every unjoined atom whose variables are all bound. It returns `JoinOrder::new(joiner.atoms().to_vec())`, and never calls `finish`. The `expect` messages keep their text with the prefix `derived_order:` in place of `join_order:`. It panics as today when `plan` names no unbound variable for an unjoined atom.
- `pub struct DerivedJoinOrder`, a unit struct deriving `Clone, Copy, Debug, Default, PartialEq, Eq`, documented as today's rule (the join order the binary hash join has always read off the variable order), whose `impl JoinOrderOptimiser` has `join_order` call `derived_order(query, plan)` and ignore `stats`, and keeps the provided `required_statistics` (tuple counts).

`join_order/mod.rs` gets `mod derived;`, `pub use derived::DerivedJoinOrder;` and `pub(crate) use derived::derived_order;`. `optimiser/mod.rs` gets `DerivedJoinOrder` added to its `join_order::{…}` re-export and a new `pub(crate) use join_order::derived_order;`, so `index_plan.rs` reaches it as `crate::optimiser::derived_order` and Story 3 as `super::derived_order`.

The tests moved from `probe_plan.rs`'s old `tests` module into `derived.rs`'s `tests` module, by name, unchanged in assertions and expected values: `a_triangle_joins_in_body_order_with_growing_keys`, `a_shared_variable_is_bound_before_the_variable_that_precedes_it`, `atoms_that_share_nothing_join_as_a_cross_product`, `a_connected_atom_without_the_next_variable_loses_to_an_unconnected_one_with_it`, `the_atom_with_the_most_bound_variables_wins_over_an_earlier_one`, `a_complete_atom_is_probed_as_soon_as_its_key_is_bound`, `a_query_with_no_accesses_has_the_empty_order`, and `the_properties_hold_on_every_suite_shape_under_every_order` (still asserting 219 checked). Their helpers `plan_of`, `joined`, `expected` and `check` move with them; `joined(text, order)` now returns `probe_plan(&query, &plan, &derived_order(&query, &plan))` (a `ProbePlan`), `expected` builds a `ProbePlan`, and `check` reads the same `ProbePlan` fields. The imports are `crate::probe_plan::{probe_plan, suite::{accesses_of, permutations, QUERIES}, ProbePlan}`, `crate::{analyse, canonical_names}`, `super::*` and `std::collections::HashSet`.

Two new tests in `derived.rs`:

- `derived_order_is_a_permutation_on_every_suite_shape_under_every_order`: for every shape of `QUERIES` under every variable order of `permutations(analyse(query).num_vars)`, `derived_order(query, &plan).validate(query)` is `Ok(())`; the count of cases is 219.
- `the_derived_join_order_ignores_statistics`: `DerivedJoinOrder.join_order(query, plan, stats)` equals `derived_order(query, plan)` for the triangle under `[A, B, C]`, with `CatalogStats::default()` and with a `CatalogStats` holding `RelationStats::new(1_000_000, 2)` for `@0`, `RelationStats::new(1, 2)` for `@1` and `RelationStats::new(50, 2)` for `@2`; and `DerivedJoinOrder.required_statistics()` is `StatisticsLevel::TupleCounts`.

Fails without: derived_order_is_a_permutation_on_every_suite_shape_under_every_order: the `!is_joined` guard of the filter loop removed (an atom would be joined twice and validate would report `Length` or `Repeated`).
Fails without: the_derived_join_order_ignores_statistics: `join_order` reordering atoms by tuple count, or `required_statistics` overridden to `ColumnDistinct`.

**`index_plan.rs`** (rewiring only, in this task): the import `join_order::join_order` becomes `probe_plan::probe_plan` plus `optimiser::derived_order` (merged into the existing `optimiser::QueryPlan` import, the `use` group's `crate::{…}`), and the call at line 110, `matches!(levels, TrieLevels::ProbeKeys).then(|| join_order(source, plan))`, becomes a closure that computes `let order = derived_order(source, plan);` and returns `probe_plan(source, plan, &order)`. The test import at line 214 reads `probe_plan::suite::{permutations, QUERIES}`, and the sweep test's line 716 becomes `let join = probe_plan(&accesses.query, &plan, &derived_order(&accesses.query, &plan));` with `derived_order` and `probe_plan` imported through `super::*` or the test `use`. The doc comment of `plan_indexes` (lines 94-96) says `derived_order` and `probe_plan` where it says `join_order`.

- [ ] **Step 1: Write the failing tests**

Do the `git mv`, `mod probe_plan;` in `lib.rs`, and write the tests above: the five new tests of `probe_plan.rs`, the two new tests of `derived.rs` and the eight moved ones (rewired to `probe_plan(…, &derived_order(…))`), with `ProbePlan`, `probe_plan` and `derived_order` not yet written.

- [ ] **Step 2: Run it to see it fail**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib probe_plan optimiser::join_order::derived
```

Expected: the build fails with `error[E0425]: cannot find function` for `derived_order` and `probe_plan`, and `E0412` for `ProbePlan`.

- [ ] **Step 3: Implement**

Make the changes described above, in `probe_plan.rs`, `derived.rs`, the two `mod.rs` re-exports and `index_plan.rs`.

- [ ] **Step 4: Run it to see it pass**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos
```

Expected: everything passes, including the eight moved tests (now under `optimiser::join_order::derived::tests`), the sweep test with its unchanged assertions and 219 cases, and `index_plan.rs`'s other tests untouched. Then:

```
grep -rn 'crate::join_order\|join_order::suite\|join_order::join_order' kermit-algos/src
```

Expected: no output.

- [ ] **Step 5: Commit**

```
git add -N kermit-algos/src/probe_plan.rs kermit-algos/src/optimiser/join_order/derived.rs
git commit -m "refactor(algos): split join_order.rs into the derived rule and probe_plan" -- kermit-algos/src/join_order.rs kermit-algos/src/probe_plan.rs kermit-algos/src/optimiser/join_order/derived.rs kermit-algos/src/optimiser/join_order/mod.rs kermit-algos/src/optimiser/mod.rs kermit-algos/src/index_plan.rs kermit-algos/src/lib.rs
```

### Task 2.3: `plan_indexes_with_join_order`

**Files:**
- Modify: `kermit-algos/src/index_plan.rs:94-203` (`plan_indexes`'s body and its documentation), `:209-776` (the tests module)
- Test: `kermit-algos/src/index_plan.rs`

`pub fn plan_indexes_with_join_order(accesses: &AccessQuery, plan: &QueryPlan, order: &JoinOrder) -> IndexPlan` is today's `ProbeKeys` planning, from `order`:

- It first runs `order.validate(&accesses.query)` and, on an error, panics with the message `plan_indexes_with_join_order: {error}` (the error's `Display`).
- It then takes `let probe = probe_plan(&accesses.query, plan, order)` and plans exactly as the `ProbeKeys` arm of `plan_indexes` does today: the columns of each access follow `probe.plan` (`V′`), the accesses are visited in `probe.atoms` order, each spec's `levels` is `probe.key_lens[rank]`, spec ids are allocated by first appearance in the visit order with identical specs (`levels` included) merged, the executed body lists `#id` atoms over their variables in index column order, and the returned `ExecutedQuery`'s plan is `V′` translated to the executed query's numbering by name. The `JoinKeys` and `All` arms stay as they are. The shared body of the function (lines 105-203, from `names` to the `IndexPlan { … }` construction) moves into one private helper over `(accesses, ordering, visit, levels)` that `plan_indexes` calls for `All` and `JoinKeys` and `plan_indexes_with_join_order` calls for `ProbeKeys`, so the id allocation, the spec merging and the plan translation exist once; the helper's shape (a closure for the level count, or an enum) is the developer's. No output for `All` or `JoinKeys` changes.
- `plan_indexes(accesses, plan, TrieLevels::ProbeKeys)` becomes `plan_indexes_with_join_order(accesses, plan, &derived_order(&accesses.query, plan))`, and Task 2.2's closure at the old line 110 is gone.
- The documentation of both functions: `plan_indexes`'s `ProbeKeys` paragraph (lines 94-100) names `derived_order` and `plan_indexes_with_join_order` where it names `join_order`; the new function's doc states the contract (an order `JoinOrder::validate` refuses panics, quoting the message's prefix) and that it reads no data.

The new tests go in `index_plan.rs`'s `tests` module, beside the `ProbeKeys` tests (they use its helpers `accesses_of`, `plan_of`, `relations_of`, `levels_of`, `body_text` and `variables_of`, `JoinOrder::new` and `derived_order` imported from `crate::optimiser`):

- `an_explicit_join_order_is_planned_as_given`: on `Q(X, Y, Z) :- R(X, Y), S(Y, Z), T(X, Z).` under `[X, Y, Z]`, the order `[2, 0, 1]` gives `relations_of` `["T", "R", "S"]`; `levels_of` `[([0, 1], 0), ([0, 1], 1), ([1, 0], 2)]`; `body_text` `["#0(X, Z)", "#1(X, Y)", "#2(Z, Y)"]`; and `out.query.plan().variable_ordering` `[0, 2, 1]` (`V′ = [X, Z, Y]`, over the executed query's numbering, in which `X`, `Y`, `Z` are 0, 1, 2).
- `a_join_order_the_derived_rule_never_picks_is_planned_as_given`: the spec's `q2` shape, `Q(P1, P2, Cm, Po) :- knows(P1, P2), hascreator(Cm, P1), replyof(Cm, Po), postcreator(Po, P2).`, under `[P1, P2, Cm, Po]` with the order `[0, 3, 2, 1]` (`knows`, `postcreator`, `replyof`, `hascreator`): `derived_order` on the same plan gives atoms that differ from `[0, 3, 2, 1]` (its second atom is `hascreator`, index 1); `relations_of` is `["knows", "postcreator", "replyof", "hascreator"]`; the levels are `0, 1, 1, 2`; the column orders are `[0, 1]`, `[1, 0]`, `[1, 0]`, `[1, 0]`; and the returned plan is `[0, 1, 3, 2]`.
- `a_cross_product_order_levels_nothing_for_the_next_component`: on `Q(A, B, C, D) :- R(A, B), S(C, D).` under `[A, B, C, D]`, the order `[1, 0]` gives `relations_of` `["S", "R"]` and levels `0` and `0`, and the returned plan `[2, 3, 0, 1]`.
- `a_short_order_panics_with_the_prefix`, `an_out_of_range_atom_panics_with_the_prefix` and `a_repeated_atom_panics_with_the_prefix`: each `#[should_panic(expected = …)]` on the triangle (3 atoms) under `[X, Y, Z]`: the order `[0, 1]` expects `plan_indexes_with_join_order: the join order lists 2 atoms for a body of 3`; `[0, 1, 3]` expects `plan_indexes_with_join_order: the join order names atom 3, but the body has 3`; `[0, 1, 1]` expects `plan_indexes_with_join_order: the join order lists atom 1 twice`.
- `every_permutation_of_every_suite_shape_plans_its_keys_first`: for every shape of `QUERIES`, every variable order of `permutations(num_vars)` and every atom order of `permutations(body length)`, `plan_indexes_with_join_order` returns an `IndexPlan` whose plan validates against its executed query (`out.query.plan().validate(out.query.analysis()) == Ok(())`); whose body has one atom per access, atom `rank` reading the access `order[rank]` (same relation as `out.indexes[id]`); and, tracking the set of variables bound by the earlier atoms of the order, for each atom: `spec.levels` equals the number of its variables already bound, those variables are exactly the first `levels` terms of the executed atom (the key leads the columns), the remaining terms are all unbound, and the remaining terms are in the variable order's order; and the new variables of the atoms, concatenated in order, equal the returned plan read back by name. The independent check is the bound-set tracking, not `probe_plan`. The count of cases is the sum over the 16 shapes of (variables)! × (atoms)!, which is 3290 (1, 36, 144, 12, 12, 2, 12, 2, 2880, 12, 12, 144, 1, 4, 4, 12, in the order of `QUERIES`; recompute it from the shapes if `QUERIES` has changed).
- `derived_order_through_plan_indexes_with_join_order_equals_plan_indexes`: for every shape of `QUERIES` under every variable order (219 cases), `plan_indexes_with_join_order(&accesses, &plan, &derived_order(&accesses.query, &plan))` and `plan_indexes(&accesses, &plan, TrieLevels::ProbeKeys)` have equal `indexes`, equal `query.query()` (head and body), equal `query.plan()` and equal `query.atom_indexes()` (`IndexPlan` has no `PartialEq`).

Fails without: an_explicit_join_order_is_planned_as_given: the order ignored (the specs would come out `R`, `S`, `T`).
Fails without: a_join_order_the_derived_rule_never_picks_is_planned_as_given: `plan_indexes_with_join_order` re-deriving the order from the plan.
Fails without: a_cross_product_order_levels_nothing_for_the_next_component: a key length taken from shared names with the previous atom's index rather than the bound set (it would level `R`'s columns).
Fails without: a_short_order_panics_with_the_prefix: `order.validate` not called (the short order would plan two atoms of three, or panic in `probe_plan` with another message).
Fails without: an_out_of_range_atom_panics_with_the_prefix: `order.validate` not called (`probe_plan` would index `accesses.accesses` out of range with another message).
Fails without: a_repeated_atom_panics_with_the_prefix: `order.validate` not called (the body would list one atom twice and the executed query would be refused with another message).
Fails without: every_permutation_of_every_suite_shape_plans_its_keys_first: the columns sorted by the plan `V` instead of `V′`, or `levels` taken as the arity (the keys would not lead the columns on the cross-product and reversed orders).
Fails without: derived_order_through_plan_indexes_with_join_order_equals_plan_indexes: `plan_indexes` under `ProbeKeys` planning from any order but `derived_order`'s (for example the body order).

- [ ] **Step 1: Write the failing tests**

Add the tests above to `index_plan.rs`'s `tests` module.

- [ ] **Step 2: Run it to see it fail**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib index_plan
```

Expected: the build fails with `error[E0425]: cannot find function` for `plan_indexes_with_join_order`.

- [ ] **Step 3: Implement**

Write `plan_indexes_with_join_order`, the shared private helper, the `ProbeKeys` delegation and the documentation, as described above.

- [ ] **Step 4: Run it to see it pass**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib index_plan
```

Expected: the new tests pass, with the existing `index_plan` tests (the nine `ProbeKeys` ones among them, and `path3_shares_an_index_under_all_but_not_under_join_keys`) unchanged and passing. Then:

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos
```

Expected: all pass.

- [ ] **Step 5: Commit**

```
git commit -m "feat(algos): plan_indexes_with_join_order plans ProbeKeys indexes from an explicit order" -- kermit-algos/src/index_plan.rs
```

### Task 2.4: The facade and the module documentation

**Files:**
- Modify: `kermit-algos/src/lib.rs:8-18` (the Layout documentation), `:55` (the `index_plan::{…}` re-export), `:59-62` (the `optimiser::{…}` re-export), `:99-` (a new test module after `join_algorithm_tests`)
- Modify: `kermit-algos/src/optimiser/mod.rs:1-16` (the module documentation)
- Test: `kermit-algos/src/lib.rs`

Behaviour: the crate root re-exports, flat, `plan_indexes_with_join_order` (in the `index_plan::{…}` group, after `plan_indexes`) and `DerivedJoinOrder`, `JoinOrder`, `JoinOrderError` and `JoinOrderOptimiser` (in the `optimiser::{…}` group, alphabetically placed), so consumers name `kermit_algos::JoinOrder`, never the module path, as the facade's comment requires. The re-exports of `CostBasedJoinOrder` and `JoinOrdering` are Story 3's.

Documentation: the crate documentation's Layout paragraph (lines 8-18) says "the nine parts", and names `join_order`, "which reads a plan as a left-deep join order"; it names `probe_plan` instead, "which turns a left-deep join order into each atom's probe keys and the reordered plan V′", and says that `optimiser` plans a `QueryPlan` and, for the binary hash join, a `JoinOrder` (`JoinOrderOptimiser`); the part count stays nine. The `optimiser/mod.rs` module documentation gains one paragraph: a `JoinOrderOptimiser` consumes the same access query, the variable order a `QueryOptimiser` chose and `CatalogStats`, and produces a `JoinOrder`, the left-deep order in which the binary hash join joins the atoms; `DerivedJoinOrder` is the rule that has always read it off the variable order; `kermit::db::prepare` asks for one under `TrieLevels::ProbeKeys` only (Story 4 wires that; the paragraph says what the seam is for, not what is wired yet, so it states "the binary hash join's planning asks for one"). Intra-doc links name the types by path (`[`JoinOrder`]`), and `cargo doc` runs under `RUSTDOCFLAGS=-Dwarnings`.

- [ ] **Step 1: Write the failing test**

Add `#[cfg(test)] mod join_order_facade_tests` to `lib.rs`, after `join_algorithm_tests`, using only root paths (`crate::DerivedJoinOrder` and so on, which resolve through the facade). One test, `the_facade_names_the_join_order_seam`: on the access query of `Q(X, Y, Z) :- R(X, Y), S(Y, Z), T(X, Z).` (through `crate::rewrite_placeholders` and `crate::extract_accesses`), with the plan `[0, 1, 2]`: `DerivedJoinOrder.join_order(&accesses.query, &plan, &CatalogStats::default())` is a `JoinOrder` whose `atoms()` are `[0, 1, 2]`; `plan_indexes_with_join_order(&accesses, &plan, &order)` has three indexes with `levels` `0, 1, 2`; and `JoinOrder::new(vec![0]).validate(&accesses.query)` is `Err(JoinOrderError::Length { atoms: 1, body: 3 })`. The trait is used through `JoinOrderOptimiser` brought into scope from the root.

Fails without: the_facade_names_the_join_order_seam: any one of the five re-exports removed (a compile error naming it).

- [ ] **Step 2: Run it to see it fail**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib join_order_facade_tests
```

Expected: the build fails with `error[E0432]: unresolved import` or `E0433` naming `crate::DerivedJoinOrder` (and the other four).

- [ ] **Step 3: Implement**

Add the re-exports and edit the two documentation passages.

- [ ] **Step 4: Run it to see it pass**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos && direnv exec . env CARGO_INCREMENTAL=0 cargo build -p kermit && direnv exec . env CARGO_INCREMENTAL=0 bash -c 'RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps -p kermit-algos' && direnv exec . env CARGO_INCREMENTAL=0 cargo clippy -p kermit-algos --all-targets -- -D warnings
```

Expected: all four commands succeed: `kermit-algos`'s tests pass (the facade test among them), `kermit` builds unchanged against the renamed internals, and neither `cargo doc` nor clippy reports a warning.

- [ ] **Step 5: Commit**

```
git commit -m "feat(algos): re-export the join-order seam from the crate root" -- kermit-algos/src/lib.rs kermit-algos/src/optimiser/mod.rs
```

## Story 3: `CostBasedJoinOrder` and `JoinOrdering`

- **Developer:** intermediate-dev
- **Files:** `kermit-algos/src/optimiser/join_order/cost_based.rs`, `kermit-algos/src/optimiser/join_order/mod.rs`, `kermit-algos/src/optimiser/estimate.rs`, `kermit-algos/src/optimiser/cost_based.rs`, `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/lib.rs`, `kermit-algos/tests/cost_based_watdiv_plans.rs`, `kermit/tests/job_translate.rs`, `kermit/tests/lsqb_generate.rs`
- **Interfaces:** exposes `CostBasedJoinOrder`, `CostBasedJoinOrder::DEFAULT_STATE_BUDGET`, `CostBasedJoinOrder::search`, `JoinOrdering` (`instantiate`, `axis_value`), `ln_containment_divisor` (`pub(super)`); uses `AtomStats`, `containment_divisor` (S1), `JoinOrderOptimiser`, `JoinOrder`, `derived_order`, `probe_plan` (S2)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos --lib optimiser && cargo test -p kermit-algos --test cost_based_watdiv_plans && cargo test -p kermit --test job_translate --test lsqb_generate'`
- **Review:** deep (an exhaustive search with a budget; its exactness is checked against brute force)
- **Form:** full (invented search logic with a bound, and the estimate every hash-index plan rests on)

This story adds the binary hash join's own join-order search. `CostBasedJoinOrder` (`kermit-algos/src/optimiser/join_order/cost_based.rs`) is Selinger's left-deep dynamic programme over sets of body atoms, held as `u64` bitmasks: a set extends by an atom that shares a variable with the joined atoms, or by any atom when none does (a Cartesian product only across components); est(S), the System R estimate of the full join of the atoms in S, is computed in log space through `AtomStats` and the new `ln_containment_divisor`, because the product of whole relation sizes overflows `f64` on a 45-atom query; the cost of an order is the sum of est over its prefixes; ties go to the lexicographically smaller sequence of body indices. `search` returns `None` once more than `state_budget` sets are reached, or for a body of more than 64 atoms, and `join_order` then returns `derived_order`'s order. The search runs on the variable search's own layered loop: `layered_search`, extracted from `cheapest_order` in `optimiser/cost_based.rs` with no change to any variable plan, so `Partial` and its tie-break exist once. `JoinOrdering` (`join_order/mod.rs`) is the `--join-order` value enum. Story 2 created `join_order/mod.rs` and its `derived` module, and Story 1 created `estimate.rs`; this story appends to them and does not replace any of their lines. The code holds invented search logic with a bound (the state budget and the 64-atom guard), so its tasks are on the risk list. No landmine marker appears in it.

Every task leaves the tree green: after each, `direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser` passes. Commit messages follow the repo's conventional-commit style (`feat(algos): …`).

### Task 3.1: The search, its log-space estimate and the first tests

**Files:**
- Create: `kermit-algos/src/optimiser/join_order/cost_based.rs`
- Modify: `kermit-algos/src/optimiser/estimate.rs` (add `ln_containment_divisor` and its tests)
- Modify: `kermit-algos/src/optimiser/join_order/mod.rs` (declare the module, re-export)
- Modify: `kermit-algos/src/optimiser/mod.rs` (the `join_order::{…}` re-export Story 2 added)
- Modify: `kermit-algos/src/lib.rs` (the `optimiser::{…}` re-export)
- Modify: `kermit-algos/src/optimiser/cost_based.rs` (`bit`, `contains`, the `tests` module and `stats_for` become reachable from the new module; `cheapest_order`'s layered loop becomes the shared `layered_search`)
- Test: `kermit-algos/src/optimiser/join_order/cost_based.rs`, `kermit-algos/src/optimiser/estimate.rs`

- [ ] **Step 1: Write the failing tests**

First, in `estimate.rs`, extend Story 1's `tests` module. Change its first line `use super::containment_divisor;` to:

```rust
    use super::{containment_divisor, ln_containment_divisor};
```

and append these tests inside the module, after `an_empty_columns_count_is_clamped_to_one`:

```rust
    /// The log form is the log of the product form: on the data of
    /// `the_divisor_skips_each_variables_smallest_count`, `ln 200`.
    #[test]
    fn the_log_divisor_is_the_log_of_the_divisor() {
        let data = || vec![vec![40.0, 10.0], vec![30.0], vec![5.0, 0.0]];
        let ln = ln_containment_divisor(&mut data(), &[0, 2]);
        let product = containment_divisor(&mut data(), &[0, 2]);
        assert!((ln - product.ln()).abs() < 1e-12, "{ln} against ln {product}");
    }

    /// An empty column's count is 0, and `ln 0` is `-inf`: each count is
    /// clamped to 1 first, so the divisor is finite and at least 0 (`ln 1`).
    #[test]
    fn the_log_divisor_clamps_each_count_to_one() {
        let mut distinct_of = vec![vec![0.0, 0.0]];
        assert_eq!(ln_containment_divisor(&mut distinct_of, &[0]), 0.0);
    }
```

Fails without: `the_log_divisor_is_the_log_of_the_divisor`: a sum that includes each variable's smallest count (or one that skips none) gives `ln 2000`, not `ln 200`; `the_log_divisor_clamps_each_count_to_one`: without `count.max(1.0)` the sum is `ln 0 = -inf`, not `0.0`.

Second, in `kermit-algos/src/optimiser/cost_based.rs`, make the test helpers this story's tests share reachable from the new module (`pub(super)` would stop at `cost_based`; `pub(in crate::optimiser)` reaches `optimiser::join_order::cost_based`). Replace:

```rust
#[cfg(test)]
mod tests {
```

with:

```rust
#[cfg(test)]
pub(in crate::optimiser) mod tests {
```

and, inside it, replace the head of `stats_for`:

```rust
    fn stats_for(q: &JoinQuery, relations: &[(&str, usize, &[usize])]) -> CatalogStats {
```

with:

```rust
    pub(in crate::optimiser) fn stats_for(
        q: &JoinQuery, relations: &[(&str, usize, &[usize])],
    ) -> CatalogStats {
```

The search also needs the one-bit helpers this file already has, so make them reachable: replace `fn bit(b: usize) -> u64 { 1 << b }` with `pub(super) fn bit(b: usize) -> u64 { 1 << b }`, and `fn contains(set: u64, b: usize) -> bool { set & bit(b) != 0 }` with `pub(super) fn contains(set: u64, b: usize) -> bool { set & bit(b) != 0 }`. Their docs speak of variable sets; extend the doc of `bit` with one line: `/// The join-order search (`join_order/cost_based.rs`) uses it for sets of atoms.`

Third, create `kermit-algos/src/optimiser/join_order/cost_based.rs` holding only the tests, so the failure is the missing implementation. The worked example is a 4-cycle shaped like LSQB `q2` (`kermit-generate/src/lsqb/`), whose derived order probes `comment_hascreator_person` by person; its statistics make the cheapest order probe `comment_replyof_post` by post:

```rust
#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::{
            optimiser::{cost_based::tests::stats_for, LexicographicOptimiser, QueryOptimiser},
            probe_plan::probe_plan,
        },
    };

    /// `a` and `b` agree to a relative 1e-9 (est goes through `ln` and `exp`).
    fn close(a: f64, b: f64) -> bool { (a - b).abs() <= 1e-9 * a.abs().max(b.abs()) }

    /// The set of atoms `atoms`, as the search's bitmask.
    fn mask(atoms: &[usize]) -> u64 { atoms.iter().fold(0, |set, &a| set | bit(a)) }

    /// A valid plan of `q`, on no statistics: the search ignores it, and the
    /// derived fallback and `probe_plan` only read it.
    fn plan_of(q: &JoinQuery) -> QueryPlan {
        LexicographicOptimiser.plan(q, &CatalogStats::default())
    }

    /// `Σ est(S_k)` over the prefixes of `order`, summed in the order the
    /// search sums it, so equal orders give bit-equal costs.
    fn cost_of(model: &JoinModel, order: &[usize]) -> f64 {
        let mut joined = 0;
        order.iter().fold(0.0, |cost, &a| {
            joined |= bit(a);
            cost + model.estimate(joined)
        })
    }

    /// LSQB `q2`: a 4-cycle of two persons, a comment and a post. Canonical
    /// variables: P1 = 0, P2 = 1, Cm = 2, Po = 3. Atoms: 0 `person_knows_person`,
    /// 1 `comment_hascreator_person`, 2 `comment_replyof_post`,
    /// 3 `post_hascreator_person`.
    const Q2: &str = "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), \
                      comment_hascreator_person(Cm, P1), comment_replyof_post(Cm, Po), \
                      post_hascreator_person(Po, P2).";

    /// The statistics of the worked example: 100 persons, 10,000 comments each
    /// with one creator, 2,000 of them replying to one of 500 posts, and
    /// 1,000 posts each with one creator.
    fn q2_stats(q: &JoinQuery) -> CatalogStats {
        stats_for(q, &[
            ("person_knows_person", 1_000, &[100, 100]),
            ("comment_hascreator_person", 10_000, &[10_000, 100]),
            ("comment_replyof_post", 2_000, &[2_000, 500]),
            ("post_hascreator_person", 1_000, &[1_000, 100]),
        ])
    }

    /// The worked micro-example of `docs/optimisers/cost-based-join-order.md`.
    ///
    /// est(S) is the full join of the atoms in S: the product of their tuple
    /// counts, divided, for each variable, by the distinct counts of every
    /// column it occupies in S except the smallest. Atoms as above, with
    /// sizes `t`: 0 is 1,000, 1 is 10,000, 2 is 2,000, 3 is 1,000.
    ///
    /// | S | est(S) | working |
    /// |---|---|---|
    /// | {0}, {1}, {2}, {3} | 1,000; 10,000; 2,000; 1,000 | the tuple counts |
    /// | {0,1} | 100,000 | 1,000 · 10,000 / 100 (P1) |
    /// | {0,3} | 10,000 | 1,000 · 1,000 / 100 (P2) |
    /// | {1,2} | 2,000 | 10,000 · 2,000 / 10,000 (Cm) |
    /// | {2,3} | 2,000 | 2,000 · 1,000 / 1,000 (Po) |
    /// | {0,1,3} | 1,000,000 | 1,000 · 10,000 · 1,000 / (100 · 100) |
    /// | {0,1,2} | 20,000 | 1,000 · 10,000 · 2,000 / (100 · 10,000) |
    /// | {0,2,3} | 20,000 | 1,000 · 2,000 · 1,000 / (100 · 1,000) |
    /// | {1,2,3} | 2,000 | 10,000 · 2,000 · 1,000 / (10,000 · 1,000) |
    /// | {0,1,2,3} | 200 | 2e13 / (100 · 100 · 10,000 · 1,000) |
    ///
    /// The derived order, `[0, 1, 2, 3]` under the variable order P1, P2, Cm,
    /// Po, probes `comment_hascreator_person` by person (P1) and costs
    /// 1,000 + 100,000 + 20,000 + 200 = 121,200. The search's order,
    /// `[3, 2, 1, 0]`, drives from the posts, probes `comment_replyof_post` by
    /// post (Po) and costs 1,000 + 2,000 + 2,000 + 200 = 5,200: the cheapest
    /// order without a Cartesian product.
    #[test]
    fn worked_example_join_orders() {
        let q: JoinQuery = Q2.parse().unwrap();
        let stats = q2_stats(&q);
        let model = JoinModel::new(&q, &stats);
        for (atoms, want) in [
            (&[0][..], 1_000.0),
            (&[1][..], 10_000.0),
            (&[2][..], 2_000.0),
            (&[3][..], 1_000.0),
            (&[0, 1][..], 100_000.0),
            (&[0, 3][..], 10_000.0),
            (&[1, 2][..], 2_000.0),
            (&[2, 3][..], 2_000.0),
            (&[0, 1, 3][..], 1_000_000.0),
            (&[0, 1, 2][..], 20_000.0),
            (&[0, 2, 3][..], 20_000.0),
            (&[1, 2, 3][..], 2_000.0),
            (&[0, 1, 2, 3][..], 200.0),
        ] {
            let est = model.estimate(mask(atoms));
            assert!(close(est, want), "est({atoms:?}) = {est}, want {want}");
        }

        let plan = plan_of(&q);
        let derived = derived_order(&q, &plan);
        assert_eq!(derived.atoms(), &[0, 1, 2, 3][..], "derived");
        assert!(close(cost_of(&model, derived.atoms()), 121_200.0));
        // chc (atom 1) is probed second, by its person (P1): the plan V′ binds
        // P1, P2, then chc's new Cm, then crp's new Po.
        let probed = probe_plan(&q, &plan, &derived);
        assert_eq!(probed.key_lens, [0, 1, 1, 2]);
        assert_eq!(probed.plan.variable_ordering, [0, 1, 2, 3]);

        let searched = CostBasedJoinOrder::default()
            .search(&q, &plan, &stats)
            .expect("four atoms fit the budget");
        assert_eq!(searched.atoms(), &[3, 2, 1, 0][..], "search");
        assert!(close(cost_of(&model, searched.atoms()), 5_200.0));
        // crp (atom 2) is probed second, by its post (Po): V′ binds phc's P2
        // and Po, then crp's new Cm, then chc's new P1.
        let probed = probe_plan(&q, &plan, &searched);
        assert_eq!(probed.key_lens, [0, 1, 1, 2]);
        assert_eq!(probed.plan.variable_ordering, [1, 3, 2, 0]);
        assert_eq!(
            CostBasedJoinOrder::default().join_order(&q, &plan, &stats),
            searched
        );
    }

    /// An atom with no tuples makes every set it is in estimate 0, not NaN:
    /// `ln 0` is `-inf` and `exp(-inf)` is 0, as long as the divisor stays
    /// finite.
    #[test]
    fn an_empty_access_estimates_zero() {
        let q: JoinQuery = "Q(X) :- r(X), s(X).".parse().unwrap();
        let plan = plan_of(&q);
        // Both empty: the divisor sees two counts of 0.
        let stats = stats_for(&q, &[("r", 0, &[0]), ("s", 0, &[0])]);
        let model = JoinModel::new(&q, &stats);
        assert_eq!(model.estimate(mask(&[0])), 0.0);
        assert_eq!(model.estimate(mask(&[0, 1])), 0.0);
        // Every cost is 0, so the tie goes to the smaller order.
        let order = CostBasedJoinOrder::default()
            .search(&q, &plan, &stats)
            .expect("two atoms fit the budget");
        assert_eq!(order.atoms(), &[0, 1][..]);
        // One empty: every set with it is empty, the other alone is not.
        let stats = stats_for(&q, &[("r", 0, &[0]), ("s", 10, &[10])]);
        let model = JoinModel::new(&q, &stats);
        assert_eq!(model.estimate(mask(&[0, 1])), 0.0);
        assert!(close(model.estimate(mask(&[1])), 10.0));
        // `[r, s]` costs 0 + 0, `[s, r]` costs 10 + 0.
        let order = CostBasedJoinOrder::default()
            .search(&q, &plan, &stats)
            .expect("two atoms fit the budget");
        assert_eq!(order.atoms(), &[0, 1][..]);
    }

    /// Three interchangeable atoms: all six orders cost the same, bit for
    /// bit, so only the tie-break decides. The search meets tied candidates
    /// in `HashMap` order, which differs from map to map, so a lucky order
    /// could hide a missing tie-break: the search is repeated, each time with
    /// fresh maps.
    #[test]
    fn ties_go_to_the_smaller_order() {
        let q: JoinQuery = "Q(X) :- r(X), s(X), t(X).".parse().unwrap();
        let stats = stats_for(&q, &[("r", 10, &[10]), ("s", 10, &[10]), ("t", 10, &[10])]);
        let plan = plan_of(&q);
        for _ in 0..32 {
            let order = CostBasedJoinOrder::default()
                .search(&q, &plan, &stats)
                .expect("three atoms fit the budget");
            assert_eq!(order.atoms(), &[0, 1, 2][..]);
        }
    }

    /// Two components, `{r, s}` over A and B and `{u}` over D: the search
    /// joins one whole before it starts the other, since a Cartesian product
    /// is allowed only when no unjoined atom shares a variable with the joined
    /// ones. The statistics: `r` has 1 tuple, `s` 1,000 with 10 distinct
    /// values of A, `u` 50. So est({r}) = 1, est({u}) = 50, est({s}) = 1,000,
    /// est({r, s}) = 1 · 1,000 / 10 = 100, est({r, u}) = 50 (a product),
    /// est({s, u}) = 50,000 and est({r, s, u}) = 5,000. The cheapest order
    /// over every permutation, `[r, u, s]`, costs 1 + 50 + 5,000 = 5,051: it
    /// crosses to `u` while `s`, which shares A with `r`, is unjoined, so the
    /// search may not take it. The cheapest order it may take, `[u, r, s]`,
    /// costs 50 + 50 + 5,000 = 5,100 (from `{u}` no atom shares a variable, so
    /// `r` is a product, and `s` then joins on A); the others cost 5,101
    /// (`[r, s, u]`), 6,100 (`[s, r, u]`), 55,050 (`[u, s, r]`) and 56,000
    /// (`[s, u, r]`).
    #[test]
    fn a_disconnected_query_joins_each_component_whole() {
        let q: JoinQuery = "Q(A, B, D) :- r(A), s(A, B), u(D).".parse().unwrap();
        let stats = stats_for(&q, &[
            ("r", 1, &[1]),
            ("s", 1_000, &[10, 1_000]),
            ("u", 50, &[50]),
        ]);
        let plan = plan_of(&q);
        let model = JoinModel::new(&q, &stats);
        // The interleaved order is cheaper than any the search may take: the
        // test is not vacuous.
        assert!(close(cost_of(&model, &[0, 2, 1]), 5_051.0));
        let order = CostBasedJoinOrder::default()
            .search(&q, &plan, &stats)
            .expect("three atoms fit the budget");
        assert_eq!(order.atoms(), &[2, 0, 1][..]);
        assert!(close(cost_of(&model, order.atoms()), 5_100.0));
        // `r` follows `u` across a product, so it is probed whole; `s` joins
        // on A.
        assert_eq!(probe_plan(&q, &plan, &order).key_lens, [0, 0, 1]);
    }
}
```

Fails without: `worked_example_join_orders`: an estimate that skips the divisor, or a search that keeps the first order it meets, gives another table or `[0, 1, 2, 3]`'s cost; `an_empty_access_estimates_zero`: without the clamp in `ln_containment_divisor`, the two-empty case is `-inf - (-inf)`, NaN, so the second `assert_eq!` (`estimate({0, 1})`, the first set with a shared variable) fails; `estimate({0})` passes either way; `ties_go_to_the_smaller_order`: the shared `Partial::beats` (which `layered_search` calls) with its `Equal` arm keeping the first candidate, or the larger order, returns another order on some of the 32 runs, since the tied candidates arrive in `HashMap` order; `a_disconnected_query_joins_each_component_whole`: an extension rule that allows any atom (no connectivity test) finds the interleaved `[0, 2, 1]` at 5,051, so the order assertion fails; one that never allows a Cartesian product leaves `{u}` and `{r, s}` with no extension, so `search` is `None` and the `expect` fails.

- [ ] **Step 2: Run it to see it fail**

Add `mod cost_based;` beside Story 2's `mod derived;` declaration in `join_order/mod.rs` (Step 3 adds the re-exports) and run:

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser
```

Expected: compile errors, ``cannot find struct, variant or union type `JoinModel` `` and ``cannot find type `CostBasedJoinOrder` `` (E0422 / E0412), and ``cannot find function `ln_containment_divisor` `` in `estimate.rs` (E0432).

- [ ] **Step 3: Implement**

In `estimate.rs`, append above the `tests` module:

```rust
/// [`containment_divisor`]'s log: the sum of `ln` of the distinct counts the
/// divisor multiplies, so a long query's estimate can be formed in log space
/// without the product overflowing. For each variable in `met`, in that order,
/// the counts are sorted with `f64::total_cmp` and `ln` of every count but the
/// smallest is added, each clamped to at least 1 first: the result is finite
/// and at least 0, and an empty relation cannot make it `-inf`.
///
/// `met` lists each variable once, and each has at least one count.
pub(super) fn ln_containment_divisor(distinct_of: &mut [Vec<f64>], met: &[usize]) -> f64 {
    let mut ln_denominator = 0.0;
    for &v in met {
        let counts = &mut distinct_of[v];
        counts.sort_by(f64::total_cmp);
        for &count in &counts[1..] {
            ln_denominator += count.max(1.0).ln();
        }
    }
    ln_denominator
}
```

In `optimiser/cost_based.rs`, share the layered loop. Replace, in `cheapest_order` (after its `if keys.len() > 64 { return None; }` guard, which stays), these lines:

```rust
    let mut layer = HashMap::from([(0u64, Partial {
        cost: 0.0,
        order: Vec::new(),
    })]);
    let mut reached = 0usize;
    for _ in 0..keys.len() {
        let mut next: HashMap<u64, Partial> = HashMap::new();
        let mut estimates: HashMap<u64, f64> = HashMap::new();
        for (&bound, partial) in &layer {
            for b in (0..keys.len()).filter(|&b| !contains(bound, b)) {
                let extended = bound | bit(b);
                let estimate = *estimates
                    .entry(extended)
                    .or_insert_with(|| model.estimate(extended));
                let mut order = partial.order.clone();
                order.push(keys[b]);
                let candidate = Partial {
                    cost: partial.cost + estimate,
                    order,
                };
                match next.entry(extended) {
                    | Entry::Vacant(slot) => {
                        reached += 1;
                        if reached > budget {
                            return None;
                        }
                        slot.insert(candidate);
                    },
                    | Entry::Occupied(mut slot) => {
                        if candidate.beats(slot.get()) {
                            slot.insert(candidate);
                        }
                    },
                }
            }
        }
        layer = next;
    }
    layer.into_values().next().map(|partial| partial.order)
}
```

with:

```rust
    layered_search(
        keys.len(),
        budget,
        move |bound| {
            (0..keys.len())
                .filter(move |&b| !contains(bound, b))
                .map(move |b| (b, keys[b]))
        },
        |bound| model.estimate(bound),
    )
}

/// The cheapest order through `layers` layers of sets, by the forward dynamic
/// programme of `cheapest_order` (over sets of join keys) and of
/// `CostBasedJoinOrder::search` (`join_order/cost_based.rs`, over sets of
/// atoms), which share this loop and so `Partial`'s tie-break. Layer k holds
/// the k-element sets reached, each with its cheapest order. `extensions(set)`
/// lists the ways `set` grows as `(bit, item)`: the bit the new element has in
/// a set, and the item the order records for it. `estimate_of(set)` is est of
/// a set, one term of the cost of every order through it. Ties go to the
/// lexicographically smaller order.
///
/// `None` once more than `budget` sets have been reached, and when a layer
/// has no extension (no order completes).
pub(super) fn layered_search<I: Iterator<Item = (usize, usize)>>(
    layers: usize, budget: usize, extensions: impl Fn(u64) -> I, estimate_of: impl Fn(u64) -> f64,
) -> Option<Vec<usize>> {
    let mut layer = HashMap::from([(0u64, Partial {
        cost: 0.0,
        order: Vec::new(),
    })]);
    let mut reached = 0usize;
    for _ in 0..layers {
        let mut next: HashMap<u64, Partial> = HashMap::new();
        let mut estimates: HashMap<u64, f64> = HashMap::new();
        for (&set, partial) in &layer {
            for (b, item) in extensions(set) {
                let extended = set | bit(b);
                let estimate = *estimates
                    .entry(extended)
                    .or_insert_with(|| estimate_of(extended));
                let mut order = partial.order.clone();
                order.push(item);
                let candidate = Partial {
                    cost: partial.cost + estimate,
                    order,
                };
                match next.entry(extended) {
                    | Entry::Vacant(slot) => {
                        reached += 1;
                        if reached > budget {
                            return None;
                        }
                        slot.insert(candidate);
                    },
                    | Entry::Occupied(mut slot) => {
                        if candidate.beats(slot.get()) {
                            slot.insert(candidate);
                        }
                    },
                }
            }
        }
        layer = next;
    }
    layer.into_values().next().map(|partial| partial.order)
}
```

Every variable plan is as before (same sets, same estimates, same tie-break), which `worked_example_plans`, `the_search_finds_the_cheapest_order` and the WatDiv pins check as they stand.

In `join_order/mod.rs`, add `mod cost_based;` beside Story 2's `mod derived;` declaration, and `pub use cost_based::CostBasedJoinOrder;` beside Story 2's `pub use derived::DerivedJoinOrder;` line (`pub(crate) use derived::derived_order;` stays as it is). In `optimiser/mod.rs`, add `CostBasedJoinOrder` to the `join_order::{ … }` entry of the `pub use { … }` block Story 2 wrote (rustfmt sorts it); in `lib.rs`, add `CostBasedJoinOrder` to the `optimiser::{ … }` list of the facade's `pub use`.

Then put the implementation at the top of `join_order/cost_based.rs`, above `#[cfg(test)] mod tests`:

```rust
//! The cost-based join order: the cheapest left-deep order of a query's atoms,
//! by dynamic programming over sets of atoms.
//!
//! A binary hash join joins one atom at a time, probing each against a hash
//! index of the atoms before it, so its work is the sum of the sizes of the
//! intermediate results: the `C_out` cost (Leis et al., "How Good Are Query
//! Optimizers, Really?", PVLDB 2015, §5.4), here with unit weights. The size
//! of the intermediate result after a set of atoms S depends only on S, not
//! on the order that joined them, so the cheapest order is a shortest path
//! over sets of atoms: the dynamic programme of Selinger et al., "Access Path
//! Selection in a Relational Database Management System" (SIGMOD 1979),
//! restricted as there to left-deep orders, with Cartesian products postponed
//! until no unjoined atom shares a variable with the joined ones.
//!
//! est(S), the size of the full join of the atoms in S, is System R's:
//! the product of their tuple counts, divided, for each variable, by the
//! distinct counts of every column it occupies in S except the smallest (the
//! containment-of-value-sets assumption). It is formed in log space,
//! `exp(Σ ln tᵢ − Σ ln d)`, because the product of whole relation sizes
//! overflows `f64` on a query of a few dozen atoms.
//!
//! One limit remains. The cost of an order is the sum of est over every
//! prefix, the full set included, and log space protects only the numerator:
//! `exp` of a log above `ln f64::MAX` (about 709.78) is `inf`. Once est of the
//! whole body itself passes about 1.8e308, every complete order costs `inf`,
//! `f64::total_cmp` ties them all, and the lexicographically smallest order
//! wins whatever the statistics say. That needs a join estimated beyond 10³⁰⁸
//! tuples, and no committed query is near it.

use {
    super::{derived_order, JoinOrder, JoinOrderOptimiser},
    crate::{
        analysis::analyse,
        optimiser::{
            cost_based::{bit, contains, layered_search},
            estimate::{ln_containment_divisor, AtomStats},
            CatalogStats, QueryPlan, StatisticsLevel,
        },
    },
    kermit_parser::JoinQuery,
};

/// Chooses the left-deep join order with the lowest estimated work: the sum,
/// over the order's prefixes, of the estimated size of the join of the atoms
/// so far (`C_out`), found by dynamic programming over sets of atoms. See the
/// module documentation and `docs/optimisers/cost-based-join-order.md`.
///
/// A set of atoms extends by an atom that shares a variable with the joined
/// ones; when none does, by any atom, so a disconnected query joins each
/// component whole before it crosses to the next. Ties break towards the
/// lexicographically smaller sequence of body indices, so orders are
/// deterministic.
///
/// A query of more than 64 atoms, or whose search would reach more than
/// [`state_budget`](Self::state_budget) sets of atoms, gets
/// [`DerivedJoinOrder`](crate::DerivedJoinOrder)'s order, and nothing records
/// that it did; [`search`](Self::search) returns `None` there.
///
/// Reads per-column distinct counts, so it declares
/// [`StatisticsLevel::ColumnDistinct`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostBasedJoinOrder {
    /// The most sets of atoms the search may reach before it falls back to
    /// [`DerivedJoinOrder`](crate::DerivedJoinOrder)'s order.
    pub state_budget: usize,
}

impl CostBasedJoinOrder {
    /// The default [`state_budget`](Self::state_budget): 2¹⁴ = 16,384 sets of
    /// atoms, the variable search's default. The largest committed query,
    /// JOB's template 29 (17 atoms), reaches 13,248 of them; a query that
    /// reaches more is joined in the derived order.
    pub const DEFAULT_STATE_BUDGET: usize = 1 << 14;

    /// The cheapest left-deep order of `query`'s atoms, or `None` when the
    /// body has more than 64 atoms or the search reaches more than
    /// [`state_budget`](Self::state_budget) sets of atoms. `query` is the
    /// query of accesses (as `QueryOptimiser::plan` receives it): one
    /// variable per column. `plan` is the variable order, which the fallback
    /// reads and the search does not.
    ///
    /// The programme is `cost_based::layered_search`, the variable search's:
    /// layer k holds every reached k-atom set with its cheapest order and that
    /// order's cost, and a set grows by each atom `JoinModel::extensions`
    /// allows. Because est(S) depends only on S, the programme is exact for
    /// the model.
    pub fn search(
        &self, query: &JoinQuery, _plan: &QueryPlan, stats: &CatalogStats,
    ) -> Option<JoinOrder> {
        let atoms = query.body.len();
        if atoms > 64 {
            return None;
        }
        let model = &JoinModel::new(query, stats);
        layered_search(
            atoms,
            self.state_budget,
            move |joined| model.extensions(joined).map(|atom| (atom, atom)),
            move |joined| model.estimate(joined),
        )
        .map(JoinOrder::new)
    }
}

impl Default for CostBasedJoinOrder {
    fn default() -> Self {
        Self {
            state_budget: Self::DEFAULT_STATE_BUDGET,
        }
    }
}

impl JoinOrderOptimiser for CostBasedJoinOrder {
    fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder {
        self.search(query, plan, stats)
            .unwrap_or_else(|| derived_order(query, plan))
    }

    fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::ColumnDistinct }
}

/// `est(S)` for sets `S` of a query's atoms, and which atoms may follow a set.
/// Sets of atoms are `u64` bitmasks, atom `a` being bit `a`.
struct JoinModel {
    atoms: Vec<AtomStats>,
    /// Each atom's variables in column order, as `analyse` numbers them.
    atom_vars: Vec<Vec<usize>>,
    num_vars: usize,
    /// `neighbours[a]`: the atoms that share a variable with atom `a`.
    neighbours: Vec<u64>,
}

impl JoinModel {
    /// The model of `query`, which must be the query of accesses: one variable
    /// per column, so `atom_vars[a][c]` is the variable in atom `a`'s column
    /// `c`, and at most 64 atoms.
    fn new(query: &JoinQuery, stats: &CatalogStats) -> Self {
        let analysis = analyse(query);
        debug_assert!(
            query
                .body
                .iter()
                .zip(&analysis.predicate_variables)
                .all(|(atom, vars)| vars.len() == atom.terms.len()),
            "the join-order model reads the query of accesses: one variable per column"
        );
        let atoms = query
            .body
            .iter()
            .map(|atom| AtomStats::of(&atom.name, atom.terms.len(), stats))
            .collect();
        let mut carriers = vec![0u64; analysis.num_vars];
        for (a, vars) in analysis.predicate_variables.iter().enumerate() {
            for &v in vars {
                carriers[v] |= bit(a);
            }
        }
        let neighbours = analysis
            .predicate_variables
            .iter()
            .enumerate()
            .map(|(a, vars)| vars.iter().fold(0, |set, &v| set | carriers[v]) & !bit(a))
            .collect();
        Self {
            atoms,
            atom_vars: analysis.predicate_variables,
            num_vars: analysis.num_vars,
            neighbours,
        }
    }

    /// `est(joined)`: the System R estimate of the size of the full join of
    /// the atoms in `joined` (non-empty): the product of their tuple counts
    /// over [`ln_containment_divisor`]'s denominator, in log space. It is 0
    /// when an atom of the set has no tuples (`ln 0` is `-inf`, and the
    /// divisor is finite).
    fn estimate(&self, joined: u64) -> f64 {
        let mut ln_numerator = 0.0;
        // Each variable's column distinct counts within the set, and the order
        // the variables were first met in: atoms in body order, an atom's
        // columns in order.
        let mut distinct_of: Vec<Vec<f64>> = vec![Vec::new(); self.num_vars];
        let mut met: Vec<usize> = Vec::new();
        for a in (0..self.atoms.len()).filter(|&a| contains(joined, a)) {
            let atom = &self.atoms[a];
            ln_numerator += atom.tuples.ln();
            for (column, &v) in self.atom_vars[a].iter().enumerate() {
                if distinct_of[v].is_empty() {
                    met.push(v);
                }
                distinct_of[v].push(atom.distinct[column]);
            }
        }
        (ln_numerator - ln_containment_divisor(&mut distinct_of, &met)).exp()
    }

    /// The atoms that may follow the set `joined`: any atom from the empty
    /// set; otherwise the unjoined atoms that share a variable with a joined
    /// one (one whose variables are all bound joins as a filter), and when
    /// none does, any unjoined atom (a Cartesian product, only across
    /// components).
    fn extensions(&self, joined: u64) -> impl Iterator<Item = usize> + '_ {
        let n = self.atoms.len();
        let everything = if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
        let touching = (0..n)
            .filter(|&a| contains(joined, a))
            .fold(0, |set, a| set | self.neighbours[a])
            & !joined;
        let candidates = if joined == 0 || touching == 0 {
            everything & !joined
        } else {
            touching
        };
        (0..n).filter(move |&a| contains(candidates, a))
    }
}
```


- [ ] **Step 4: Run it to see it pass**

```
direnv exec . cargo fmt --all
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser
```

Expected: `test result: ok.`, with `worked_example_join_orders`, `an_empty_access_estimates_zero`, `ties_go_to_the_smaller_order`, `a_disconnected_query_joins_each_component_whole`, and `estimate::tests::the_log_divisor_*` among the passes, and every earlier `optimiser` test (the variable search's) unchanged.

- [ ] **Step 5: Commit**

```
git add -N kermit-algos/src/optimiser/join_order/cost_based.rs
git commit -m "feat(algos): CostBasedJoinOrder, Selinger's left-deep search over System R estimates" -- kermit-algos/src/optimiser/join_order/cost_based.rs kermit-algos/src/optimiser/join_order/mod.rs kermit-algos/src/optimiser/estimate.rs kermit-algos/src/optimiser/cost_based.rs kermit-algos/src/optimiser/mod.rs kermit-algos/src/lib.rs
```

### Task 3.2: The log estimate against the product, and no overflow

**Files:**
- Modify: `kermit-algos/src/optimiser/cost_based.rs` (the generator's items become `pub(in crate::optimiser)`; the borrowed-slice conversion of `search_and_enumerate` becomes the shared `stats_of`)
- Test: `kermit-algos/src/optimiser/join_order/cost_based.rs`

- [ ] **Step 1: Make the random-case generator reachable**

In `optimiser/cost_based.rs`'s `tests` module, replace each of these heads (the generator is reused, not copied):

```rust
    struct Lcg(u64);
```
with `pub(in crate::optimiser) struct Lcg(pub(in crate::optimiser) u64);`

```rust
        fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
```
with `pub(in crate::optimiser) fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }`

```rust
    type Relations = Vec<(String, usize, Vec<usize>)>;
```
with `pub(in crate::optimiser) type Relations = Vec<(String, usize, Vec<usize>)>;`

```rust
    #[derive(Debug, Clone, Copy)]
    enum Counts {
```
with `#[derive(Debug, Clone, Copy)]` and `pub(in crate::optimiser) enum Counts {`

```rust
    fn random_case(rng: &mut Lcg, counts: Counts) -> (String, Relations) {
```
with `pub(in crate::optimiser) fn random_case(rng: &mut Lcg, counts: Counts) -> (String, Relations) {`

(`next` stays private: only `random_case` calls it. `rustfmt` wraps the long lines.)

The new tests also turn a `Relations` value into statistics, which `search_and_enumerate` does inline. Share the conversion: above the doc comment `/// The search's plan for one random case and what brute force finds.` add

```rust
    /// The statistics of `relations` for `q`: `stats_for` over the borrowed
    /// slice it takes.
    pub(in crate::optimiser) fn stats_of(q: &JoinQuery, relations: &Relations) -> CatalogStats {
        let borrowed: Vec<(&str, usize, &[usize])> = relations
            .iter()
            .map(|(name, tuples, distinct)| (name.as_str(), *tuples, distinct.as_slice()))
            .collect();
        stats_for(q, &borrowed)
    }
```

and in `search_and_enumerate` replace

```rust
        let relations: Vec<(&str, usize, &[usize])> = relations
            .iter()
            .map(|(name, tuples, distinct)| (name.as_str(), *tuples, distinct.as_slice()))
            .collect();
        let stats = stats_for(q, &relations);
```

with `        let stats = stats_of(q, relations);`.

- [ ] **Step 2: Write the failing tests**

In `join_order/cost_based.rs`, change the `use` of the `tests` module to:

```rust
    use {
        super::*,
        crate::{
            optimiser::{
                cost_based::tests::{random_case, stats_for, stats_of, Counts, Lcg},
                estimate::containment_divisor,
                LexicographicOptimiser, QueryOptimiser,
            },
            probe_plan::probe_plan,
        },
    };
```

and append inside the module:

```rust
    /// The seeds each random-query test plans.
    const JOIN_ORDER_SEEDS: u64 = 300;

    /// est(S) in the product form: the tuple counts' product over
    /// [`containment_divisor`], as the variable search's `CostModel::estimate`
    /// forms it, with no log. Valid only where the product does not overflow.
    fn product_estimate(q: &JoinQuery, stats: &CatalogStats, joined: u64) -> f64 {
        let analysis = analyse(q);
        let mut numerator = 1.0;
        let mut distinct_of: Vec<Vec<f64>> = vec![Vec::new(); analysis.num_vars];
        let mut met: Vec<usize> = Vec::new();
        for (a, atom) in q.body.iter().enumerate().filter(|&(a, _)| contains(joined, a)) {
            let atom_stats = AtomStats::of(&atom.name, atom.terms.len(), stats);
            numerator *= atom_stats.tuples;
            for (column, &v) in analysis.predicate_variables[a].iter().enumerate() {
                if distinct_of[v].is_empty() {
                    met.push(v);
                }
                distinct_of[v].push(atom_stats.distinct[column]);
            }
        }
        numerator / containment_divisor(&mut distinct_of, &met)
    }

    /// The log form is the product form: for every non-empty set of atoms of
    /// 300 random queries whose counts span orders of magnitude (small enough
    /// that the product does not overflow), est(S) agrees with the tuple
    /// counts' product over `containment_divisor` to a relative 1e-9.
    #[test]
    fn the_log_estimate_matches_the_product() {
        for seed in 0..JOIN_ORDER_SEEDS {
            let (text, relations) = random_case(&mut Lcg(seed), Counts::Wide);
            let q: JoinQuery = text.parse().unwrap();
            let stats = stats_of(&q, &relations);
            let model = JoinModel::new(&q, &stats);
            for joined in 1..(1u64 << q.body.len()) {
                let log = model.estimate(joined);
                let product = product_estimate(&q, &stats, joined);
                assert!(
                    close(log, product),
                    "seed {seed}: {text}: est({joined:#b}) = {log}, the product form {product}"
                );
            }
        }
    }

    /// A 45-atom chain of 10⁷-row atoms, each column with 10⁷ distinct values:
    /// the product of the tuple counts alone is 10³¹⁵, past `f64`'s 10³⁰⁸, so
    /// a product-form estimate is infinite for every long prefix and every
    /// such prefix costs the same. In log space every interval of the chain
    /// (the sets the search reaches) estimates 10⁷, and the search returns a
    /// permutation.
    #[test]
    fn a_long_chain_does_not_overflow() {
        let body: Vec<String> = (0..45).map(|i| format!("r(V{i}, V{})", i + 1)).collect();
        let q: JoinQuery = format!("Q(V0) :- {}.", body.join(", ")).parse().unwrap();
        let stats = stats_for(&q, &[("r", 10_000_000, &[10_000_000, 10_000_000])]);
        assert!(
            (0..45).map(|_| 1e7_f64).product::<f64>().is_infinite(),
            "the product form would overflow"
        );
        let model = JoinModel::new(&q, &stats);
        for first in 0..45 {
            for last in first..45 {
                let atoms: Vec<usize> = (first..=last).collect();
                let est = model.estimate(mask(&atoms));
                assert!(
                    est.is_finite() && close(est, 1e7),
                    "est({first}..={last}) = {est}, want 1e7"
                );
            }
        }
        let order = CostBasedJoinOrder::default()
            .search(&q, &plan_of(&q), &stats)
            .expect("a 45-atom chain reaches 1,035 sets");
        assert_eq!(order.validate(&q), Ok(()));
    }
```

Fails without: `the_log_estimate_matches_the_product`: a log-space estimate that drops `ln_containment_divisor` (or adds it) differs from the product form on every case with a shared variable; `a_long_chain_does_not_overflow`: an estimate formed as `product / divisor` has an infinite numerator, so `est.is_finite()` fails on the long intervals.

- [ ] **Step 3: Run them**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser::join_order::cost_based
```

Expected: both new tests pass (the implementation exists from Task 3.1; without Step 1's visibility edit the build fails with ``struct `Lcg` is private`` or ``module `tests` is private`` (E0603)). To see the first fail, temporarily delete `- ln_containment_divisor(&mut distinct_of, &met)` from `JoinModel::estimate`: `the_log_estimate_matches_the_product` reports a mismatch on seed 0; restore it before the commit.

- [ ] **Step 4: Commit**

```
git commit -m "test(algos): the log estimate equals the product form and survives a 45-atom chain" -- kermit-algos/src/optimiser/cost_based.rs kermit-algos/src/optimiser/join_order/cost_based.rs
```

### Task 3.3: The search is exact: brute force over every cross-product-free order

**Files:**
- Modify: `kermit-algos/src/optimiser/cost_based.rs` (`every_order` becomes `pub(in crate::optimiser)`)
- Test: `kermit-algos/src/optimiser/join_order/cost_based.rs`

- [ ] **Step 1: Make the enumerator reachable**

In `optimiser/cost_based.rs`'s `tests` module, replace `    fn every_order(num_vars: usize) -> Vec<Vec<usize>> {` with `    pub(in crate::optimiser) fn every_order(num_vars: usize) -> Vec<Vec<usize>> {` (it lists every permutation of `0..n`, here the atoms).

- [ ] **Step 2: Write the test**

In `join_order/cost_based.rs`'s `tests` module, extend the `cost_based::tests::{…}` import with `every_order`, and append:

```rust
    /// Whether `order` is a left-deep order without a needless Cartesian
    /// product: each atom shares a variable with an earlier one, or no unjoined
    /// atom does. Read from the atoms' variables, independently of the model's
    /// bitmasks.
    fn cross_product_free(atom_vars: &[Vec<usize>], order: &[usize]) -> bool {
        let shares = |a: usize, joined: &[usize]| {
            joined
                .iter()
                .any(|&b| atom_vars[a].iter().any(|v| atom_vars[b].contains(v)))
        };
        (1..order.len()).all(|i| {
            let joined = &order[..i];
            shares(order[i], joined) || !order[i..].iter().any(|&a| shares(a, joined))
        })
    }

    /// The search is exact for its cost model: on 300 random queries whose
    /// statistics span orders of magnitude, its order is cross-product-free
    /// and costs what the cheapest such order does, as brute force over every
    /// permutation of the atoms finds it. Exactly, although `f64` rounds: the
    /// search and `cost_of` sum an order's estimates in the same order, and
    /// rounding is monotonic, so no order can come out cheaper than the
    /// search's. (Equal-cost orders may differ in their last bit, so the test
    /// compares costs, not orders; `ties_go_to_the_smaller_order` pins the
    /// tie-break where the costs are bit-equal.)
    #[test]
    #[cfg_attr(
        miri,
        ignore = "enumerates every order, minutes under Miri; the tests above run the search there"
    )]
    fn the_search_finds_the_cheapest_join_order() {
        let mut nontrivial = 0;
        for seed in 0..JOIN_ORDER_SEEDS {
            let (text, relations) = random_case(&mut Lcg(seed), Counts::Wide);
            let q: JoinQuery = text.parse().unwrap();
            let stats = stats_of(&q, &relations);
            let model = JoinModel::new(&q, &stats);
            let atom_vars = analyse(&q).predicate_variables;
            let costs: Vec<f64> = every_order(q.body.len())
                .iter()
                .filter(|order| cross_product_free(&atom_vars, order))
                .map(|order| cost_of(&model, order))
                .collect();
            let least = costs.iter().copied().min_by(f64::total_cmp).expect("an order");
            let most = costs.iter().copied().max_by(f64::total_cmp).expect("an order");
            let order = CostBasedJoinOrder::default()
                .search(&q, &plan_of(&q), &stats)
                .expect("four atoms fit the budget");
            assert!(
                cross_product_free(&atom_vars, order.atoms()),
                "seed {seed}: {text}: {:?} joins across a product",
                order.atoms()
            );
            assert_eq!(
                cost_of(&model, order.atoms()),
                least,
                "seed {seed}: {text}: searched {:?}",
                order.atoms()
            );
            if most > least {
                nontrivial += 1;
            }
        }
        // A case whose valid orders all cost the same tests nothing. Two atoms
        // of different relations already differ, so most seeds count; the
        // floor fails the test if `random_case` degenerates into queries the
        // search plans trivially.
        assert!(
            nontrivial >= 150,
            "only {nontrivial} of {JOIN_ORDER_SEEDS} random cases have orders of different cost"
        );
    }
```

Fails without: `the_search_finds_the_cheapest_join_order`: a search that keeps the first candidate instead of the cheaper one, or sums an estimate twice, or lets a Cartesian product through when an atom shares a variable, returns an order whose cost is above `least` (or that `cross_product_free` refuses) on some seed.

- [ ] **Step 3: Run it**

```
direnv exec . cargo fmt --all
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser::join_order::cost_based::tests::the_search_finds_the_cheapest_join_order
```

Expected: `test result: ok. 1 passed`. To see it fail, temporarily change `candidate.beats(slot.get())` to `!candidate.beats(slot.get())` in `layered_search` (`optimiser/cost_based.rs`): the test reports a cost above `least` on an early seed; restore it before the commit.

- [ ] **Step 4: Commit**

```
git commit -m "test(algos): CostBasedJoinOrder equals brute force over every cross-product-free order" -- kermit-algos/src/optimiser/cost_based.rs kermit-algos/src/optimiser/join_order/cost_based.rs
```

### Task 3.4: The budget and the 64-atom guard

**Files:**
- Test: `kermit-algos/src/optimiser/join_order/cost_based.rs`

- [ ] **Step 1: Write the tests**

Append inside `join_order/cost_based.rs`'s `tests` module:

```rust
    /// A chain `r(A, B), s(B, C), t(C, D)` whose tiny `t` makes the search
    /// start at the far end: it costs 1 + 1 + 1 = 3 against the derived
    /// order's 1,000 + 1,000 + 1 = 2,001.
    fn chain_with_a_tiny_end() -> (JoinQuery, CatalogStats) {
        let q: JoinQuery = "Q(A, B, C, D) :- r(A, B), s(B, C), t(C, D).".parse().unwrap();
        let stats = stats_for(&q, &[
            ("r", 1_000, &[1_000, 1_000]),
            ("s", 1_000, &[1_000, 1_000]),
            ("t", 1, &[1, 1]),
        ]);
        (q, stats)
    }

    /// The budget counts every set reached: the chain's search reaches three
    /// singletons, then `{r, s}` and `{s, t}`, then the whole, 6 in all. At 6
    /// it searches; at 5 (and at 1 and 0) it gives the derived order.
    #[test]
    fn past_the_budget_the_order_is_derived() {
        let (q, stats) = chain_with_a_tiny_end();
        let plan = plan_of(&q);
        let derived = derived_order(&q, &plan);
        assert_eq!(derived.atoms(), &[0, 1, 2][..], "derived");
        let search = |state_budget| {
            CostBasedJoinOrder {
                state_budget,
            }
            .search(&q, &plan, &stats)
        };
        assert_eq!(search(6).expect("6 sets fit").atoms(), &[2, 1, 0][..]);
        for state_budget in [5, 1, 0] {
            assert_eq!(search(state_budget), None, "budget {state_budget}");
            assert_eq!(
                CostBasedJoinOrder {
                    state_budget
                }
                .join_order(&q, &plan, &stats),
                derived,
                "budget {state_budget}"
            );
        }
        assert_eq!(
            CostBasedJoinOrder::default().join_order(&q, &plan, &stats).atoms(),
            &[2, 1, 0][..]
        );
    }

    /// A chain of `atoms` atoms `r(V0, V1), r(V1, V2), …`.
    fn chain_of(atoms: usize) -> (JoinQuery, CatalogStats) {
        let body: Vec<String> = (0..atoms).map(|i| format!("r(V{i}, V{})", i + 1)).collect();
        let q: JoinQuery = format!("Q(V0) :- {}.", body.join(", ")).parse().unwrap();
        let stats = stats_for(&q, &[("r", 10, &[10, 10])]);
        (q, stats)
    }

    /// Past 64 atoms a `u64` cannot index the sets: `search` gives `None`
    /// and `join_order` the derived order. At exactly 64 it searches (a chain
    /// of 64 reaches 2,080 sets).
    #[test]
    fn more_than_64_atoms_get_the_derived_order() {
        let (q, stats) = chain_of(65);
        let plan = plan_of(&q);
        let search = CostBasedJoinOrder::default();
        assert_eq!(search.search(&q, &plan, &stats), None);
        assert_eq!(
            search.join_order(&q, &plan, &stats),
            derived_order(&q, &plan)
        );

        let (q, stats) = chain_of(64);
        let order = search
            .search(&q, &plan_of(&q), &stats)
            .expect("64 atoms are searched");
        assert_eq!(order.validate(&q), Ok(()));
    }

    /// A star of 17 atoms: `c(V1, …, V16)` and a leaf `l(Vi)` on each of its
    /// variables. The leaves meet only through `c`, so the search reaches
    /// every subset that holds `c` (2¹⁶ = 65,536) and each leaf alone (16):
    /// 65,552 sets, past the default budget of 16,384. At exactly 65,552 it
    /// searches, at 65,551 it gives the derived order.
    #[test]
    #[cfg_attr(miri, ignore = "reaches 65,552 sets, minutes under Miri")]
    fn a_seventeen_atom_star_falls_back() {
        let centre: Vec<String> = (1..=16).map(|i| format!("V{i}")).collect();
        let leaves: Vec<String> = (1..=16).map(|i| format!("l(V{i})")).collect();
        let text = format!("Q(V1) :- c({}), {}.", centre.join(", "), leaves.join(", "));
        let q: JoinQuery = text.parse().unwrap();
        let stats = stats_for(&q, &[("c", 10, &[10usize; 16][..]), ("l", 10, &[10usize][..])]);
        let plan = plan_of(&q);
        let derived = derived_order(&q, &plan);

        let default = CostBasedJoinOrder::default();
        assert_eq!(default.search(&q, &plan, &stats), None);
        assert_eq!(default.join_order(&q, &plan, &stats), derived);

        let search = |state_budget| {
            CostBasedJoinOrder {
                state_budget,
            }
            .search(&q, &plan, &stats)
        };
        assert_eq!(search(65_551), None, "one set short");
        let order = search(65_552).expect("65,552 sets fit exactly");
        assert_eq!(order.validate(&q), Ok(()));
    }
```

Fails without: `past_the_budget_the_order_is_derived`: the `reached > budget` test of `layered_search` written as `>=`, or a count that skips a layer, moves the 6/5 boundary; `join_order` that returns the search's order unconditionally has no derived fallback, so the `derived` comparisons fail; `more_than_64_atoms_get_the_derived_order`: without the `atoms > 64` guard, `bit(64)` overflows the shift (a panic in debug), and with `>= 64` the 64-atom chain is refused; `a_seventeen_atom_star_falls_back`: an extension rule that offers every unjoined atom (not only neighbours) reaches `2¹⁷ − 1 = 131,071` sets, so `search(65_552)` is `None`.

- [ ] **Step 2: Run them**

```
direnv exec . cargo fmt --all
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser::join_order::cost_based
```

Expected: `test result: ok.`; each of the three new tests passes (the implementation is Task 3.1's; the 17-atom star takes a few seconds in a debug build).

- [ ] **Step 3: Commit**

```
git commit -m "test(algos): the join-order search's budget, its 64-atom guard and the derived fallback" -- kermit-algos/src/optimiser/join_order/cost_based.rs
```

### Task 3.5: `JoinOrdering`

**Files:**
- Modify: `kermit-algos/src/optimiser/join_order/mod.rs` (append after its last non-test item)
- Modify: `kermit-algos/src/optimiser/mod.rs` (the `join_order::{…}` re-export)
- Modify: `kermit-algos/src/lib.rs` (the `optimiser::{…}` re-export)
- Test: `kermit-algos/src/optimiser/join_order/mod.rs`

- [ ] **Step 1: Write the failing tests**

Append to `join_order/mod.rs`, after Story 2's items and its own test module if it has one (a new module, so no existing line is touched):

```rust
#[cfg(test)]
mod join_ordering_tests {
    use {super::*, crate::optimiser::StatisticsLevel, clap::ValueEnum};

    /// Pins `axis_value` to clap's derived kebab-case value name, so a variant
    /// rename cannot silently desync the CLI value from the bench-report
    /// `join_order` axis.
    #[test]
    fn join_ordering_axis_values_match_clap_value_names() {
        for v in JoinOrdering::value_variants() {
            assert_eq!(v.axis_value(), v.to_possible_value().unwrap().get_name());
        }
        assert_eq!(JoinOrdering::Derived.axis_value(), "derived");
        assert_eq!(JoinOrdering::CostBased.axis_value(), "cost-based");
    }

    /// Each join ordering declares exactly the statistics it reads.
    #[test]
    fn each_join_ordering_declares_the_statistics_it_reads() {
        assert_eq!(
            JoinOrdering::Derived.instantiate().required_statistics(),
            StatisticsLevel::TupleCounts
        );
        assert_eq!(
            JoinOrdering::CostBased.instantiate().required_statistics(),
            StatisticsLevel::ColumnDistinct
        );
    }
}
```

Fails without: `join_ordering_axis_values_match_clap_value_names`: an `axis_value` arm that returns `cost_based` (underscore) or `costbased`; `each_join_ordering_declares_the_statistics_it_reads`: an `instantiate` that boxes `CostBasedJoinOrder` for `Derived` (or the reverse) reports the wrong level.

- [ ] **Step 2: Run it to see it fail**

```
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser::join_order
```

Expected: a compile error, ``cannot find type `JoinOrdering` in this scope`` (E0412).

- [ ] **Step 3: Implement**

Insert after Story 2's last non-test item and before any `#[cfg(test)]` module of the file (clippy's `items_after_test_module`), so above Story 2's test module if it has one:

```rust
/// The available join-order optimisers.
///
/// Used as a CLI argument (`--join-order`) to select which
/// [`JoinOrderOptimiser`] orders the binary hash join's atoms, and as the
/// bench-report `join_order` axis. Distinct from [`crate::Optimiser`], which
/// chooses the variable order; unset, `--join-order` follows that choice
/// through `QueryOptimiser::default_join_ordering`.
#[derive(Copy, Clone, PartialEq, Eq, Debug, clap::ValueEnum)]
pub enum JoinOrdering {
    /// The order read off the variable order, which never sees statistics;
    /// see [`crate::DerivedJoinOrder`].
    Derived,
    /// The cheapest left-deep order under System R estimates, by dynamic
    /// programming over sets of atoms; see [`crate::CostBasedJoinOrder`].
    CostBased,
}

impl JoinOrdering {
    /// Boxes the corresponding [`JoinOrderOptimiser`] implementation.
    pub fn instantiate(self) -> Box<dyn JoinOrderOptimiser> {
        match self {
            | Self::Derived => Box::new(derived::DerivedJoinOrder),
            | Self::CostBased => Box::new(CostBasedJoinOrder::default()),
        }
    }

    /// The bench-report axis value for this join ordering (the `join_order`
    /// key).
    pub fn axis_value(self) -> &'static str {
        match self {
            | Self::Derived => "derived",
            | Self::CostBased => "cost-based",
        }
    }
}
```

Add `JoinOrdering` to the same two re-export lists as `CostBasedJoinOrder` (the `join_order::{ … }` entry of `optimiser/mod.rs`'s `pub use` block, and the `optimiser::{ … }` list in `lib.rs`; rustfmt sorts them).

- [ ] **Step 4: Run it to see it pass**

```
direnv exec . cargo fmt --all
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser
bash -c 'RUSTDOCFLAGS=-Dwarnings direnv exec . env CARGO_INCREMENTAL=0 cargo doc --no-deps -p kermit-algos'
```

Expected: `test result: ok.`, both new tests among the passes; `cargo doc` prints no warning (the intra-doc links `crate::DerivedJoinOrder`, `crate::CostBasedJoinOrder` and `crate::Optimiser` resolve through the facade).

- [ ] **Step 5: Commit**

```
git commit -m "feat(algos): JoinOrdering, the --join-order value enum" -- kermit-algos/src/optimiser/join_order/mod.rs kermit-algos/src/optimiser/mod.rs kermit-algos/src/lib.rs
```

### Task 3.6: Every committed YAML query fits the join-order budget

**Files:**
- Test: `kermit-algos/tests/cost_based_watdiv_plans.rs`

- [ ] **Step 1: Write the test**

In `cost_based_watdiv_plans.rs`, extend the `use` of `kermit_algos` (`:23-27`, whose list ends `…CardinalityOptimiser, CatalogStats, CostBasedOptimiser, QueryOptimiser, RelationStats, ACCESS_PREFIX,`) with `CostBasedJoinOrder` and `LexicographicOptimiser`, and the `std` import `std::{collections::HashMap, path::Path}` with `collections::HashSet` and `fs` (`std::{collections::{HashMap, HashSet}, fs, path::Path}`). Append at the end of the file:

```rust
/// Every query of every committed benchmark that lists its queries (the
/// WatDiv stress snapshots, the Oxford graphs and the triangle) is joined by
/// `CostBasedJoinOrder`'s search, not its derived fallback: `search` returns
/// `Some` at the default budget. The reached sets depend on which atoms share
/// a variable, not on the statistics, so each distinct access query is
/// searched once, on no statistics. JOB and LSQB are committed as `generator:`
/// blocks without query text, so their pins are in `kermit/tests`
/// (`every_job_template_fits_the_join_order_budget`,
/// `every_lsqb_query_fits_the_join_order_budget`).
#[test]
#[cfg_attr(
    miri,
    ignore = "parses every committed benchmark; safe Rust, so Miri adds nothing"
)]
fn every_committed_query_fits_the_join_order_budget() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../benchmarks");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .expect("the benchmarks directory")
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "yml"))
        .collect();
    paths.sort();
    let search = CostBasedJoinOrder::default();
    let (mut files, mut searched) = (0, HashSet::new());
    for path in paths {
        let text = fs::read_to_string(&path).expect("a committed benchmark");
        let benchmark: serde_yaml::Value = serde_yaml::from_str(&text).expect("benchmark YAML");
        // A `generator:` benchmark lists no queries; indexing a missing key
        // gives `Null`.
        let Some(queries) = benchmark["queries"].as_sequence() else {
            continue;
        };
        files += 1;
        for query in queries {
            let access_query = accesses(query["query"].as_str().expect("query text"));
            if !searched.insert(access_query.query.to_string()) {
                continue;
            }
            let stats = CatalogStats::default();
            let plan = LexicographicOptimiser.plan(&access_query.query, &stats);
            assert!(
                search.search(&access_query.query, &plan, &stats).is_some(),
                "{}: query {}: the join-order search falls back",
                path.display(),
                query["name"].as_str().unwrap_or("?")
            );
        }
    }
    assert!(files >= 25, "only {files} benchmarks list queries");
    assert!(!searched.is_empty());
}
```

Fails without: `every_committed_query_fits_the_join_order_budget`: a `CostBasedJoinOrder` whose `search` returns `None` for a committed query (a smaller default budget than 2¹⁴, a reached-set count that over-counts, or a 64-atom guard that fires early) fails the assertion naming the file and the query; the `files >= 25` floor fails if the directory scan skips every benchmark (a renamed extension, a changed `queries:` key).

- [ ] **Step 2: Run it**

```
direnv exec . cargo fmt --all
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --test cost_based_watdiv_plans
```

Expected: `test result: ok.`, `every_committed_query_fits_the_join_order_budget` and the existing `every_committed_query_fits_the_budget` among the passes (the new one parses the twelve 2.8 MB WatDiv files, so it takes a little longer than the old one).

- [ ] **Step 3: Commit**

```
git commit -m "test(algos): every committed query fits the join-order search budget" -- kermit-algos/tests/cost_based_watdiv_plans.rs
```

### Task 3.7: JOB's and LSQB's queries fit the join-order budget

**Files:**
- Modify: `kermit/tests/job_translate.rs`
- Modify: `kermit/tests/lsqb_generate.rs`
- Test: `kermit/tests/job_translate.rs`, `kermit/tests/lsqb_generate.rs`

- [ ] **Step 1: The JOB pin**

In `kermit/tests/job_translate.rs`, add to the top `use {` block, before `kermit::db::validate_query,`:

```rust
    kermit_algos::{
        extract_accesses, rewrite_placeholders, CatalogStats, CostBasedJoinOrder,
        LexicographicOptimiser, QueryOptimiser,
    },
```

and append after `pinned_templates_give_the_golden_counts` (before `template_12_shares_one_company_name_relation`'s doc comment, or at the end of the file):

```rust
/// Every rule of every template is joined by `CostBasedJoinOrder`'s search, not
/// its derived fallback: `search` returns `Some` at the default budget. A rule
/// is read as `prepare` reads it (each `_` a fresh variable, then one access
/// per atom), and the reached sets depend on which atoms share a variable, not
/// on the statistics. Template 29, with 17 atoms and 13,248 reached sets of
/// the 16,384 the budget allows, is the nearest to it. JOB is committed as a
/// `generator:` block without query text, so the committed-YAML pin
/// (`kermit-algos/tests/cost_based_watdiv_plans.rs`) cannot see it. Skips as
/// its siblings do when the first fetch cannot connect.
#[test]
#[cfg_attr(miri, ignore = "miri does not support network access")]
fn every_job_template_fits_the_join_order_budget() {
    let Some(queries) = pinned_queries() else {
        return;
    };
    let Translated {
        plans,
        problems,
    } = translate(queries);
    assert_no_problems(&problems);

    let search = CostBasedJoinOrder::default();
    let mut rules = 0;
    for (template, plan) in &plans {
        for rule in &plan.rules {
            let parsed: JoinQuery = rule
                .datalog
                .parse()
                .unwrap_or_else(|error| panic!("{}: `{}`: {error}", rule.query, rule.datalog));
            let accesses = extract_accesses(&rewrite_placeholders(parsed))
                .unwrap_or_else(|error| panic!("{}: {error:?}", rule.query));
            let stats = CatalogStats::default();
            let plan = LexicographicOptimiser.plan(&accesses.query, &stats);
            assert!(
                search.search(&accesses.query, &plan, &stats).is_some(),
                "template {template}, query {}: the join-order search falls back",
                rule.query
            );
            rules += 1;
        }
    }
    assert_eq!(rules, RULES, "rules searched");
}
```

Fails without: `every_job_template_fits_the_join_order_budget`: a smaller `DEFAULT_STATE_BUDGET` (template 29 needs 13,248), or an extension rule that reaches more sets than the transition rule, makes `search` return `None` and names the template; `assert_eq!(rules, RULES)` fails if a template's rules were skipped.

- [ ] **Step 2: The LSQB pin**

In `kermit/tests/lsqb_generate.rs`, the existing test inlines the generation. Extract it so the new test reuses it. Change the imports:

```rust
    kermit_bench::{BenchmarkDefinition, LsqbScale},
```
to
```rust
    kermit_algos::{
        extract_accesses, rewrite_placeholders, CatalogStats, CostBasedJoinOrder,
        LexicographicOptimiser, QueryOptimiser,
    },
    kermit_bench::{BenchmarkDefinition, LsqbScale},
```
(placed before `kermit_bench`, which rustfmt orders after `kermit_algos`), and `    std::fs,` to `    kermit_parser::JoinQuery,\n    std::{fs, path::Path},`.

Add above `every_cell_answers_the_example_counts`'s doc comment the helper, taking the lines the test used to hold:

```rust
/// Generates the vendored example into the cache `root` and returns its
/// `benchmark.yml`, parsed: 17 relations and 4 queries.
fn generate_example(root: &Path) -> BenchmarkDefinition {
    let dir = bench_dir(root, BENCH_NAME);
    let generator = LsqbGenerator::new(
        Target {
            out_dir: &dir,
            bench_name: BENCH_NAME,
            tag: "test",
            spec_hash: None,
        },
        LsqbScale::Example,
        LsqbSource::Vendored,
        None,
    );
    let meta = run(&generator).expect("the vendored example must generate");
    assert_eq!(meta.relation_count, 17);
    assert_eq!(meta.query_count, 4);

    let yaml = fs::read_to_string(dir.join("benchmark.yml")).expect("benchmark.yml is written");
    serde_yaml::from_str(&yaml).expect("benchmark.yml parses")
}
```

In the existing test, replace these lines (`:42-60`):

```rust
    let root = tempfile::tempdir().expect("create the cache home");
    let dir = bench_dir(root.path(), BENCH_NAME);
    let generator = LsqbGenerator::new(
        Target {
            out_dir: &dir,
            bench_name: BENCH_NAME,
            tag: "test",
            spec_hash: None,
        },
        LsqbScale::Example,
        LsqbSource::Vendored,
        None,
    );
    let meta = run(&generator).expect("the vendored example must generate");
    assert_eq!(meta.relation_count, 17);
    assert_eq!(meta.query_count, 4);

    let yaml = fs::read_to_string(dir.join("benchmark.yml")).expect("benchmark.yml is written");
    let bench: BenchmarkDefinition = serde_yaml::from_str(&yaml).expect("benchmark.yml parses");
```

with:

```rust
    let root = tempfile::tempdir().expect("create the cache home");
    let bench = generate_example(root.path());
```

(the rest of the test, from `let emitted: …` on, is unchanged). If `fs` is now unused in the file, drop it from the `std::{…}` import (the helper uses it, so it stays). Then append the new test at the end of the file:

```rust
/// Every rule of the example is joined by `CostBasedJoinOrder`'s search, not
/// its derived fallback: `search` returns `Some` at the default budget (LSQB's
/// largest, `q3`, reaches 284 sets). Read as `prepare` reads a rule, over no
/// statistics, since the reached sets depend on which atoms share a variable.
/// LSQB is committed as a `generator:` block without query text, so the
/// committed-YAML pin (`kermit-algos/tests/cost_based_watdiv_plans.rs`) cannot
/// see it.
#[test]
fn every_lsqb_query_fits_the_join_order_budget() {
    let root = tempfile::tempdir().expect("create the cache home");
    let bench = generate_example(root.path());
    assert_eq!(bench.queries.len(), 4);
    let search = CostBasedJoinOrder::default();
    for query in &bench.queries {
        let parsed: JoinQuery = query
            .query
            .parse()
            .unwrap_or_else(|error| panic!("{}: `{}`: {error}", query.name, query.query));
        let accesses = extract_accesses(&rewrite_placeholders(parsed))
            .unwrap_or_else(|error| panic!("{}: {error:?}", query.name));
        let stats = CatalogStats::default();
        let plan = LexicographicOptimiser.plan(&accesses.query, &stats);
        assert!(
            search.search(&accesses.query, &plan, &stats).is_some(),
            "{}: the join-order search falls back",
            query.name
        );
    }
}
```

Fails without: `every_lsqb_query_fits_the_join_order_budget`: a `search` that returns `None` for a cyclic four-atom query (a budget below 284, or an over-counting reached-set rule) names the query that falls back.

- [ ] **Step 3: Run them**

```
direnv exec . cargo fmt --all
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test job_translate --test lsqb_generate
```

Expected: `test result: ok.` for both targets; `every_job_template_fits_the_join_order_budget` passes, or prints `skipping: could not reach …` and passes when offline, like its siblings; `every_cell_answers_the_example_counts` still passes over the extracted helper.

- [ ] **Step 4: Commit**

```
git commit -m "test(kermit): JOB's and LSQB's queries fit the join-order search budget" -- kermit/tests/job_translate.rs kermit/tests/lsqb_generate.rs
```

## Story 4: Pairing, the planner and `prepare`

- **Developer:** intermediate-dev
- **Files:** `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/optimiser/cost_based.rs`, `kermit-algos/src/optimiser/planner.rs`, `kermit-algos/src/keyed/binary_hash_join.rs`, `kermit/src/db/lifecycle.rs`, `kermit/tests/common/orders.rs`, `kermit/tests/join_tests.rs`, `kermit/tests/all_orders.rs`
- **Interfaces:** exposes `QueryOptimiser::default_join_ordering`, `Planner::with_join_order`, `Planner::join_order`; uses `JoinOrderOptimiser`, `JoinOrder`, `DerivedJoinOrder`, `plan_indexes_with_join_order` (S2), `CostBasedJoinOrder`, `JoinOrdering` (S3)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos --lib optimiser && cargo test -p kermit --lib db && cargo test -p kermit --test join_tests --test all_orders --test lubm_mini_oracle'`
- **Review:** deep (the pairing decides which planner every `Planner::new` site gets; a wrong default silently tests the old path)
- **Form:** brief (a provided method, a struct field and one match in `prepare`; the tests carry the weight)

This story makes the join order a planned thing. `QueryOptimiser` gains a provided `default_join_ordering` (`Derived`, with `CostBasedOptimiser` returning `CostBased`), `Planner` gains a join-order optimiser beside its optimiser (`with_join_order`, `join_order`, and a `required_statistics` that is the larger of the two parts' levels), and `kermit::db::prepare` asks the planner for a join order under `TrieLevels::ProbeKeys` only, handing it to `plan_indexes_with_join_order` (Story 2). `All` and `JoinKeys` still go through `plan_indexes`. No other `QueryOptimiser` implementation and no `Planner::new` call site changes: 31 of the 38 sites pass a concrete optimiser, so the pairing lives on the optimiser and each of them gets the right join order without an edit. The story is brief: the code is a provided method, a field and one `match`, and the tests carry the weight. No task holds a landmine marker, so the developer runs at the default effort.

All the tests that must see the search choose differently from the derived rule share one scenario, the **pairing scenario**, so its numbers are written down once here and each test below cites it.

- Query (names are the relations'; the access query `prepare` builds reads the same way): `Q(A, B, C) :- tiny(C), mid(B, C), big(A, B).` Atoms: `0` = `tiny(C)`, `1` = `mid(B, C)`, `2` = `big(A, B)`. Canonical variables: `A`=0, `B`=1, `C`=2. `B` and `C` are join keys, `A` is payload, so every optimiser plans the join keys first, then `A`, but not every one plans them in the same order. The variable plans the three optimisers really make on the statistics below: `LexicographicOptimiser` `[1, 2, 0]` (the keys `B`, `C` in canonical order, then `A`); `CardinalityOptimiser` `[2, 1, 0]` (a variable ranks by the smallest tuple count among the atoms carrying it: `C` 1, `B` 8); `CostBasedOptimiser` `[2, 1, 0]` (its `CostModel` over the statistics below gives est{`B`} = 8, est{`C`} = 1, est{`B`, `C`} = 2, so `[B, C]` costs 8 + 2 = 10 and `[C, B]` costs 1 + 2 = 3). The planner unit tests (Task 4.2) call `join_order` with the plan `[1, 2, 0]` directly, whichever optimiser the planner holds, since `join_order` forwards the plan it is given; the lifecycle tests (Task 4.3) use the plans the optimisers really make.
- Statistics (tuples; distinct counts per column): `tiny` 1; `[1]`. `mid` 8; `[8, 4]`. `big` 40; `[5, 8]`. As data: `tiny` is the single row `[0]`; `mid` the rows `[b, b % 4]` for `b` in `0..8`; `big` the rows `[a, b]` for `a` in `0..5`, `b` in `0..8`.
- System R estimates (the product of the tuple counts, divided for each variable by the distinct counts of every column it occupies in the set but the smallest): `est{tiny}` = 1, `est{mid}` = 8, `est{big}` = 40, `est{tiny, mid}` = 1 * 8 / 4 = 2, `est{mid, big}` = 8 * 40 / 8 = 40, `est{tiny, mid, big}` = 1 * 8 * 40 / (8 * 4) = 10. (`tiny` and `big` share no variable, so neither is joined to the other directly.) The left-deep orders without a Cartesian product and their costs, the sum of the prefix estimates with the driver's own size counted (and, in brackets, without it): `[0, 1, 2]` = 1 + 2 + 10 = 13 (12); `[1, 0, 2]` = 8 + 2 + 10 = 20 (12); `[1, 2, 0]` = 8 + 40 + 10 = 58 (50); `[2, 1, 0]` = 40 + 40 + 10 = 90 (50). So the search picks `[0, 1, 2]` (`tiny`, `mid`, `big`) whether or not a driver's own size is counted (the two 12s tie and go to the smaller order).
- The derived rule on plan `[1, 2, 0]`: the first unbound variable is `B`; `mid` and `big` both carry it with no variable bound, and the earlier atom wins, so `mid` drives; it binds `B` and `C`, which makes `tiny` a filter, joined at once; `big` is last. Derived order: `[1, 0, 2]` (`mid`, `tiny`, `big`).
- The derived rule on plan `[2, 1, 0]` (what `CardinalityOptimiser` and `CostBasedOptimiser` plan): the first unbound variable is `C`; `tiny` and `mid` both carry it with no variable bound, and the earlier atom wins, so `tiny` drives and binds `C`; the next unbound variable is `B`, carried by `mid` (one variable bound, `C`) and `big` (none), and the one with more bound variables wins, so `mid`, then `big`. Derived order: `[0, 1, 2]`, which is also the search's. So the derived rule and the search differ only under `LexicographicOptimiser`'s plan `[1, 2, 0]`: `[1, 0, 2]` against `[0, 1, 2]`. The lifecycle tests therefore separate them with `LexicographicOptimiser`'s plan, never with the cost-based optimiser's own.
- Under `ProbeKeys` each spec's `levels` is its key length, so both orders give `levels` `[0, 1, 1]` in index order (`#0` the driver; each later atom is keyed on the one variable the earlier atoms bound).

### Task 4.1: `QueryOptimiser::default_join_ordering` and `CostBasedOptimiser`'s override

**Files:**
- Modify: `kermit-algos/src/optimiser/mod.rs` (the `QueryOptimiser` trait, `:37-60`, and the `optimiser_enum_tests` module at its end)
- Modify: `kermit-algos/src/optimiser/cost_based.rs:89` (the `required_statistics` line of `impl QueryOptimiser for CostBasedOptimiser`)
- Test: `kermit-algos/src/optimiser/mod.rs` (`optimiser_enum_tests`)

Behaviour. `QueryOptimiser` gets a provided method `fn default_join_ordering(&self) -> JoinOrdering { JoinOrdering::Derived }`, placed after `required_statistics`, with a doc comment: the join ordering `Planner::new` pairs with this optimiser for the binary hash join (which reads it under `TrieLevels::ProbeKeys` only); the derived rule unless the optimiser overrides it. `JoinOrdering` is Story 3's (`join_order/mod.rs`, re-exported in this file by Stories 2 and 3), so the trait's file needs no new `mod`. In `cost_based.rs`, `impl QueryOptimiser for CostBasedOptimiser` overrides it with `fn default_join_ordering(&self) -> JoinOrdering { JoinOrdering::CostBased }`, written on the line after `fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::ColumnDistinct }` (the only line of that text in the file), importing `JoinOrdering` through the file's existing `super::` import list. `LexicographicOptimiser`, `CardinalityOptimiser`, and every test optimiser and spy in the tree keep the provided method (the spec's premises list them: `FixedOrder`, the spies in `kermit/src/db.rs`, `kermit/src/db/lifecycle.rs` and `optimiser/planner.rs`); do not touch them.

- [ ] **Step 1: Write the failing test.** In `optimiser_enum_tests` beside `each_optimiser_declares_the_statistics_it_reads`, add:
  - `each_optimiser_names_its_default_join_ordering`: for every `Optimiser::value_variants()`, `instantiate().default_join_ordering()` is `JoinOrdering::CostBased` for `Optimiser::CostBased` and `JoinOrdering::Derived` for `Lexicographic` and `Cardinality` (a `match` with no wildcard arm, so a new variant forces a decision, as the sibling test does).

  Fails without: `each_optimiser_names_its_default_join_ordering`: `CostBasedOptimiser`'s override removed (it gets `Derived`), or the provided default inverted to `CostBased` (`Lexicographic` and `Cardinality` then get it).

- [ ] **Step 2: Run it to see it fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser_enum_tests
```

Expected: the lib test target does not compile, `error[E0599]: no method named `default_join_ordering` found for struct `Box<dyn QueryOptimiser>``.

- [ ] **Step 3: Implement** the provided method and the override as above.

- [ ] **Step 4: Run it to see it pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser
```

Expected: every `optimiser::` test passes, `each_optimiser_names_its_default_join_ordering` included.

- [ ] **Step 5: Commit** (no new file)

```bash
git commit -m "feat(optimiser): pair each query optimiser with a default join ordering" -- kermit-algos/src/optimiser/mod.rs kermit-algos/src/optimiser/cost_based.rs
```

### Task 4.2: `Planner`'s join-order part

**Files:**
- Modify: `kermit-algos/src/optimiser/planner.rs` (the module and `Planner` docs, the struct, `new`, `required_statistics`, a new `with_join_order` and `join_order`, the `tests` module)
- Modify: `kermit-algos/src/optimiser/mod.rs:1-17` (the module documentation's sentence "A [`Planner`] holds an optimiser; `kermit::db` passes one where it used to pass a bare optimiser.")
- Test: `kermit-algos/src/optimiser/planner.rs`

Behaviour, by the names contract (`Planner`, Story 4). `Planner` keeps `optimiser: Box<dyn QueryOptimiser>` and gains `join_order: Box<dyn JoinOrderOptimiser>`, both private.
- `Planner::new(optimiser)` takes the join-order part from `optimiser.default_join_ordering().instantiate()` (read before `optimiser` moves into the struct), and `Planner::with_join_order(optimiser, join_order)` takes both as given. Signatures exactly as the contract gives them.
- `Planner::join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder` forwards to the join-order optimiser, as `plan` forwards to the optimiser.
- `Planner::required_statistics` is the larger of `self.optimiser.required_statistics()` and `self.join_order.required_statistics()` (`StatisticsLevel` is `Ord`, so `max`).
- Docs: the `Planner` doc comment and the module line in `mod.rs` say a planner is a variable-order optimiser and a join-order optimiser, and that `kermit::db::prepare` asks the second under `ProbeKeys` only (Task 4.3). The sentence "so a planner is its optimiser and nothing else" goes. Item names in doc comments carry backticks (clippy's `doc_markdown`).
- `Debug for Planner` is unchanged (it prints the larger level through `required_statistics`).

- [ ] **Step 1: Write the failing tests.** In the `tests` module, add the imports it needs (`crate::optimiser::{CostBasedJoinOrder, CostBasedOptimiser, DerivedJoinOrder}`, `QueryPlan` and `JoinOrderOptimiser` from `super`'s imports) and two private helpers: `pairing_query()`, the pairing scenario's query parsed, and `pairing_stats(&JoinQuery) -> CatalogStats`, built with `CatalogStats::for_query` over `RelationStats::new(t, arity).with_column_distinct(…)` for the scenario's three relations; the plan passed to every `join_order` call is `QueryPlan { variable_ordering: vec![1, 2, 0] }`. Then:
  - `the_planner_pairs_each_optimiser_with_its_join_ordering`: `Planner::new(Box::new(CostBasedOptimiser::default()))` has `required_statistics()` `ColumnDistinct` and its `join_order` on the scenario is `[0, 1, 2]`; `Planner::new(Box::new(LexicographicOptimiser))` has `TupleCounts` and `[1, 0, 2]`; `Planner::new(Box::new(CardinalityOptimiser))` has `TupleCounts` and `[1, 0, 2]`. For the last two the order also equals `DerivedJoinOrder.join_order(&query, &plan, &stats)`, and for the first it equals `CostBasedJoinOrder::default().join_order(…)`. The scenario is also asserted to be one where the two differ: `assert_ne!` of the cost-based order and the derived one.
  - `with_join_order_overrides_the_default`: `Planner::with_join_order(Box::new(CostBasedOptimiser::default()), Box::new(DerivedJoinOrder))` gives `[1, 0, 2]`, and `Planner::with_join_order(Box::new(LexicographicOptimiser), Box::new(CostBasedJoinOrder::default()))` gives `[0, 1, 2]`; each planner's `plan` is still its optimiser's (the first plans like `CostBasedOptimiser::default().plan(&query, &stats)`, which is `[2, 1, 0]`, the second like `LexicographicOptimiser.plan(&query, &stats)`, which is `[1, 2, 0]`; the `join_order` calls pass `[1, 2, 0]` to both, so the two orders are comparable).
  - `the_planner_requires_the_larger_statistics_level`: with the existing `NeedsColumns` (plans like `lexicographic`, `ColumnDistinct`) and `DerivedJoinOrder` the level is `ColumnDistinct`; `LexicographicOptimiser` with `CostBasedJoinOrder::default()` is `ColumnDistinct`; `LexicographicOptimiser` with `DerivedJoinOrder` is `TupleCounts`.

  Fails without: `the_planner_pairs_each_optimiser_with_its_join_ordering`: `Planner::new` always instantiating `Derived` (cost-based then gets `[1, 0, 2]`), or always `CostBased` (lexicographic and cardinality then get `[0, 1, 2]`), or `CostBasedOptimiser`'s override missing.
  Fails without: `with_join_order_overrides_the_default`: `with_join_order` ignoring its second argument and pairing by default (both planners then return the other planner's order).
  Fails without: `the_planner_requires_the_larger_statistics_level`: `required_statistics` returning only the optimiser's level (the second case is `TupleCounts`), or only the join-order optimiser's (the first case is `TupleCounts`).

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser::planner
```

Expected: the lib test target does not compile, `error[E0599]: no function or associated item named `with_join_order` found for struct `Planner``, and `no method named `join_order``.

- [ ] **Step 3: Implement** the struct, the four methods and the docs as above.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit-algos --lib optimiser
```

Expected: every `optimiser::` test passes, the three new ones included and `the_planner_forwards_its_optimisers_required_statistics` and `debug_names_the_statistics` as they stand.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(optimiser): the planner holds a join-order optimiser beside its optimiser" -- kermit-algos/src/optimiser/planner.rs kermit-algos/src/optimiser/mod.rs
```

### Task 4.3: `prepare`'s `ProbeKeys` step

**Files:**
- Modify: `kermit/src/db/lifecycle.rs:9-12` (the `kermit_algos` import list), `:189-194` (the planning lines in `prepare`), and the `prepare` doc comment above it (`:150-160`, the "plan" step's description)
- Modify: `kermit-algos/src/keyed/binary_hash_join.rs:24-30` (the module doc's paragraph "Where the join order comes from"; a doc comment only)
- Test: `kermit/src/db/lifecycle.rs` (its `tests` module; its `kermit_algos` import list at `:484-488`)

Behaviour. In `prepare`, the lines

```rust
    let ordering = planner.plan(&access_query.query, &stats);

    let IndexPlan {
        query: executed,
        indexes,
    } = plan_indexes(&access_query, &ordering, levels);
```

become: `ordering` as before, then, under `TrieLevels::ProbeKeys` only, `let order = planner.join_order(&access_query.query, &ordering, &stats);` and `plan_indexes_with_join_order(&access_query, &ordering, &order)`; under any other policy `plan_indexes(&access_query, &ordering, levels)` as today, with no call to `planner.join_order` (a `match levels` with a `ProbeKeys` arm and a wildcard arm destructuring the same `IndexPlan { query: executed, indexes }`). `plan_indexes_with_join_order` is added to the `kermit_algos` import list; `plan_indexes` stays imported. Nothing else in `prepare` changes: the statistics check above reads `planner.required_statistics()`, which now covers the join-order optimiser (Task 4.2), so a planner whose join order needs distinct counts is refused on a catalog gathered without them, untimed, before anything is planned. The doc comment names the step: under `ProbeKeys` the planner also chooses the join order.

The module doc of `kermit-algos/src/keyed/binary_hash_join.rs` says the join order comes from the optimiser's variable order, which is no longer so. Replace its lines 24-30, which read

```rust
//! before it bind: `kermit_algos::plan_indexes` under
//! [`TrieLevels::ProbeKeys`](kermit_iters::TrieLevels::ProbeKeys) derives both
//! from the optimiser's variable order (the `join_order` rule of
//! `docs/algorithms/binary-hash-join.md`). This module derives nothing: step
//! `j` is body atom `j`.
```

with

```rust
//! before it bind: `plan_indexes_with_join_order` under
//! [`TrieLevels::ProbeKeys`](kermit_iters::TrieLevels::ProbeKeys) derives both
//! from the planner's join order (`Planner::join_order`:
//! [`DerivedJoinOrder`](crate::DerivedJoinOrder)'s by default,
//! [`CostBasedJoinOrder`](crate::CostBasedJoinOrder)'s under `cost-based`; see
//! `docs/algorithms/binary-hash-join.md`). This module derives nothing: step
//! `j` is body atom `j`.
```

and run `direnv exec . cargo fmt --all`, which may rewrap the comment. No code in that file changes.

- [ ] **Step 1: Write the failing tests.** In the `tests` module add `CostBasedJoinOrder`, `DerivedJoinOrder`, `JoinOrder` and `JoinOrderOptimiser` to the `kermit_algos` import list, a private `pairing_catalog(level: StatisticsLevel) -> Catalog` (the pairing scenario's three relations as data, through the existing `catalog_at`), a private `pairing_query()` (`parse` of the scenario's query), and a private `joined(prepared: &Prepared) -> Vec<(&str, usize)>` listing each index spec's `(relation, levels)` in index order (`#0` first), and a private optimiser `LexicographicCostBased` (a unit struct: `plan` is `LexicographicOptimiser.plan(query, stats)`, `required_statistics` is left at the default, `default_join_ordering` is `JoinOrdering::CostBased`; `JoinOrdering` joins the import list). It plans the scenario `[1, 2, 0]` and pairs with the search, the one combination on which the derived order (`[1, 0, 2]`) and the search (`[0, 1, 2]`) differ under a real planner's own plan. Then:
  - `under_probe_keys_the_planner_chooses_the_join_order`: over `pairing_catalog(StatisticsLevel::ColumnDistinct)`, `prepare` under `TrieLevels::ProbeKeys` gives `joined` as follows. `lexicographic()` (plan `[1, 2, 0]`, paired with the derived rule) gives `[("mid", 0), ("tiny", 1), ("big", 1)]`, the derived order `[1, 0, 2]`. `planner_of(LexicographicCostBased)` (the same plan, paired with the search) gives `[("tiny", 0), ("mid", 1), ("big", 1)]`, the search's `[0, 1, 2]` (cost 13 against the derived order's 20, by the scenario's numbers): the case that separates `planner.join_order` from the derived rule. `planner_of(CostBasedOptimiser::default())` (plan `[2, 1, 0]`, paired with the search) gives `[("tiny", 0), ("mid", 1), ("big", 1)]` too; the derived rule gives that order on its plan as well, so this case pins the pairing's result, not the mechanism. The executed body's atoms are named `#0`, `#1`, `#2` in that order, so `prepared.query().body` lists the same relations' indexes as `joined` does.
  - `with_join_order_overrides_the_optimisers_default`: over the same catalog, each override gives the order the default pairing of the same optimiser would not, on the plan `[1, 2, 0]` both optimisers make. `Planner::with_join_order(Box::new(LexicographicCostBased), Box::new(DerivedJoinOrder))` gives `[("mid", 0), ("tiny", 1), ("big", 1)]` (its default, the search, gives `[("tiny", 0), ...]`), and `Planner::with_join_order(Box::new(LexicographicOptimiser), Box::new(CostBasedJoinOrder::default()))` gives `[("tiny", 0), ("mid", 1), ("big", 1)]` (its default, the derived rule, gives `[("mid", 0), ...]`). Over `pairing_catalog(StatisticsLevel::TupleCounts)` the second planner is refused: `prepare` returns `JoinError::MissingStatistics { required: StatisticsLevel::ColumnDistinct, available: StatisticsLevel::TupleCounts }`, though `LexicographicOptimiser` reads only tuple counts.
  - `other_policies_never_ask_for_a_join_order`: a private spy `JoinOrderSpy` (`Rc<Cell<usize>>` call count; clones share it, as `StatsSpy` does) implements `JoinOrderOptimiser` by counting each call and returning `DerivedJoinOrder.join_order(query, plan, stats)`. A planner `Planner::with_join_order(Box::new(LexicographicOptimiser), Box::new(spy.clone()))` is prepared over `pairing_catalog(StatisticsLevel::TupleCounts)` under `TrieLevels::All` and under `TrieLevels::JoinKeys`: the count stays 0 each time; then under `TrieLevels::ProbeKeys` it is exactly 1 (a spy that is never reachable would pass the first two vacuously).

  Fails without: `under_probe_keys_the_planner_chooses_the_join_order`: `prepare` still calling `plan_indexes` under `ProbeKeys`, or its `ProbeKeys` arm calling `derived_order` instead of `planner.join_order` (the `LexicographicCostBased` case then gets `[("mid", 0), ("tiny", 1), ("big", 1)]`; the cost-based case would not notice, which is why the `LexicographicCostBased` case exists).
  Fails without: `with_join_order_overrides_the_optimisers_default`: `prepare` building the order from the optimiser's default pairing instead of the planner's join-order part (the two planners swap results: the first gets `[("tiny", 0), ...]`, the second `[("mid", 0), ...]`), or the statistics check reading only the optimiser's level (the `MissingStatistics` assertion).
  Fails without: `other_policies_never_ask_for_a_join_order`: `prepare` calling `planner.join_order` before the `match` on every policy (the `All` and `JoinKeys` counts become 1), or never calling it (the `ProbeKeys` count stays 0).

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --lib db::lifecycle
```

Expected: `under_probe_keys_the_planner_chooses_the_join_order` fails at its `LexicographicCostBased` case with `left: [("mid", 0), ("tiny", 1), ("big", 1)]`, `right: [("tiny", 0), ("mid", 1), ("big", 1)]` (its `lexicographic()` and cost-based cases already hold); `with_join_order_overrides_the_optimisers_default` passes its first planner and fails on its second the same way; `other_policies_never_ask_for_a_join_order` fails at the `ProbeKeys` count (`left: 0`, `right: 1`).

- [ ] **Step 3: Implement** the `match`, the import and the module-doc replacement in `binary_hash_join.rs` as above.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --lib db
```

Expected: every `db::` test passes, the existing `ProbeKeys` ones (`a_sorted_trie_refuses_a_query_prepared_for_probe_key_levels` and the all-constant ones) as they stand, since `lexicographic()` pairs with the derived order.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(db): prepare asks the planner for a join order under ProbeKeys" -- kermit/src/db/lifecycle.rs kermit-algos/src/keyed/binary_hash_join.rs
```

### Task 4.4: `FixedJoinOrder` and the every-join-order oracle test

**Files:**
- Modify: `kermit/tests/common/orders.rs` (a new item after `FixedOrder`'s `impl`, and the imports and module comment)
- Modify: `kermit/tests/all_orders.rs` (the imports, a new section after `hash_index_pinned_queries_under_every_order`, `:407-410`)
- Test: `kermit/tests/all_orders.rs`

Behaviour. `pub struct FixedJoinOrder(pub Vec<usize>)` in `orders.rs` (names contract, Story 4): a test-only `JoinOrderOptimiser` whose `join_order` returns `JoinOrder::new(self.0.clone())` and whose `required_statistics` is the provided default. It does not validate: `plan_indexes_with_join_order` does (Story 2), so a test that passes a non-permutation panics there. Its doc comment says what it forces and that it reads no statistics. The imports in `orders.rs` gain `JoinOrder`, `JoinOrderOptimiser` from `kermit_algos`; the file's module comment ("forces the variable order") also names the join order.

The new tests in `all_orders.rs` run on the `HashIndexSip` alias under `BinaryHashJoin`, with `Planner::with_join_order(Box::new(LexicographicOptimiser), Box::new(FixedJoinOrder(order)))`. The atoms a join order lists are the access query's atoms (one per body atom that keeps a column; an all-constant atom is a check, not an atom), so a case's atom count is `extract_accesses(&rewrite_placeholders(query.clone())).unwrap().accesses.len()`; both functions are re-exported from `kermit_algos` and `rewrite_placeholders` is already imported there. The permutations come from the existing `every_order` over the strings `"0"`, `"1"`, … (`n!` of them; none for no atoms but the empty order), parsed back to indices, so no second permutation helper exists. The imports in `all_orders.rs` gain `FixedJoinOrder` (from `common::orders`), `extract_accesses` and `LexicographicOptimiser` (from `kermit_algos`).

- [ ] **Step 1: Write the failing tests.**
  - `fixed_join_order_returns_its_atoms`: `FixedJoinOrder(vec![2, 0, 1]).join_order(&query, &plan, &CatalogStats::default()).atoms()` is `[2, 0, 1]` for a three-atom query and any plan (it ignores both), and `required_statistics()` is `StatisticsLevel::TupleCounts`.
  - `a_forced_join_order_reaches_the_index_specs`, beside `a_forced_order_reverses_the_index_columns`: for `Q(X, Y, Z) :- r0(X, Y), r1(Y, Z).` over a small catalog, `prepare` at `<HashIndexSip as Relation>::TRIE_LEVELS` with `FixedJoinOrder(vec![0, 1])` lists the specs `(relation, levels)` as `[("r0", 0), ("r1", 1)]`, with `FixedJoinOrder(vec![1, 0])` as `[("r1", 0), ("r0", 1)]`; for the disconnected `Q(X, Z) :- r0(X), r1(Z).` with `FixedJoinOrder(vec![1, 0])` as `[("r1", 0), ("r0", 0)]` (a Cartesian product: the second atom shares no variable, so its key length is 0).
  - `every_join_order_on_the_hash_index_matches_the_oracle` (the contract's name): a helper `agrees_in_every_join_order` modelled on `agrees_in_every_order`, taking the relations, a case label, the query text and the optional pinned rows. It parses the query, takes the oracle's answer through `oracle::<HashIndexSip>(relations, &query)`, asserts it equals `pinned` when given, builds `catalog_for(relations)`, and for every permutation of the access atoms prepares the query under the forced join order, asserts the first index (`#0`, the driver) reads the relation of the access the order lists first (`prepared.indexes()[0].relation` equals `accesses[order[0]].relation`; skipped when the query has no atom), builds, executes through `BinaryHashJoin` into a `Tuples` of the head's arity, sorts, and asserts equality with the oracle's rows, naming the case and the order on failure. It returns whether the answer has rows. The test runs it over every shape of `shapes()` for every seed of `SEEDS` (`Lcg(1000 * index as u64 + seed)`, `random_data`, as `run_shapes` does) and over every `pinned()` query with its rows, and asserts, as `run_shapes` does, that at least a quarter of the shape cases returned a row and that every pinned query did, so the comparison is never `[] == []`. Cross-product orders are included: nothing filters the permutations.

  Fails without: `fixed_join_order_returns_its_atoms`: `FixedJoinOrder::join_order` returning the atoms sorted, reversed or empty.
  Fails without: `a_forced_join_order_reaches_the_index_specs`: `prepare` ignoring `Planner::join_order` under `ProbeKeys` (Task 4.3), which gives the derived order for the first and third queries, `[("r0", 0), ("r1", 1)]` and `[("r0", 0), ("r1", 0)]`, whatever `FixedJoinOrder` holds.
  Fails without: `every_join_order_on_the_hash_index_matches_the_oracle`: the driver assertion fails in every order whose first atom is not the derived driver if the forced order is ignored; the oracle comparison fails if `plan_indexes_with_join_order` keys an atom on the wrong columns for an order the derived rule never produces (a cross product, an atom probed on every column), which is the path only this test reaches.

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test all_orders -- fixed_join_order forced_join_order every_join_order
```

Expected: the test target does not compile, `error[E0432]: unresolved import `common::orders::FixedJoinOrder``.

- [ ] **Step 3: Implement** `FixedJoinOrder`, then the helper and the tests, as above.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test all_orders
```

Expected: every `all_orders` test passes, the three new ones included.

- [ ] **Step 5: Commit** (no new file)

```bash
git commit -m "test(join-order): force every join order on the hash index against the oracle" -- kermit/tests/common/orders.rs kermit/tests/all_orders.rs
```

### Task 4.5: The test-only optimisers and their join suites

**Files:**
- Modify: `kermit/tests/join_tests.rs:1-12` (the `kermit_algos` import list) and the keyed-family block at its end (`:906-922`, after the `HashIndexFx ... CostBasedOptimiser` invocation)
- Test: `kermit/tests/join_tests.rs`

Behaviour. Two unit structs, each deriving `Default`, defined beside the hash-index block (names contract, Story 4), each implementing `QueryOptimiser` with `plan` delegating to the optimiser it stands for:
- `CostBasedDerivedJoins`: `plan` is `CostBasedOptimiser::default().plan(query, stats)`, `required_statistics` is `StatisticsLevel::ColumnDistinct`, `default_join_ordering` is `JoinOrdering::Derived`. It runs the search's variable plan with the old join order.
- `LexicographicCostBasedJoins`: `plan` is `LexicographicOptimiser.plan(query, stats)`, `required_statistics` is left at the default (the planner's larger level, `ColumnDistinct`, comes from the `CostBasedJoinOrder` it pairs with; `test_join` builds its catalog from `planner.required_statistics()`), `default_join_ordering` is `JoinOrdering::CostBased`. It runs the old variable plan with the search's join order.

The four invocations, beside the existing hash-index ones, are exactly `define_multiway_join_test_suite!(HashIndexSip, BinaryHashJoin, CostBasedDerivedJoins);`, `define_multiway_join_test_suite!(HashIndexFx, BinaryHashJoin, CostBasedDerivedJoins);`, `define_multiway_join_test_suite!(HashIndexSip, BinaryHashJoin, LexicographicCostBasedJoins);` and `define_multiway_join_test_suite!(HashIndexFx, BinaryHashJoin, LexicographicCostBasedJoins);`. The block's comment gains a line saying the two test-only optimisers pair each variable plan with the other join order, so every one of the four hash-index combinations of (variable plan, join order) runs the 16 patterns. The existing `CostBasedOptimiser` invocations on `HashIndexSip` / `HashIndexFx` now run the search (they pair `CostBasedJoinOrder`) and need no edit. The import list gains `CatalogStats`, `JoinOrdering`, `JoinQuery`, `Planner`, `QueryOptimiser`, `QueryPlan`, `StatisticsLevel` from `kermit_algos`.

- [ ] **Step 1: Write the failing tests.** Beside the structs, a plain test:
  - `the_test_only_optimisers_pair_as_named`: `CostBasedDerivedJoins.default_join_ordering()` is `Derived` and `LexicographicCostBasedJoins.default_join_ordering()` is `CostBased`; `Planner::new(Box::new(CostBasedDerivedJoins)).required_statistics()` and `Planner::new(Box::new(LexicographicCostBasedJoins)).required_statistics()` are both `ColumnDistinct`; and `Planner::new(Box::new(LexicographicOptimiser)).required_statistics()` is `TupleCounts`, so the second planner's `ColumnDistinct` can only come from its join order (the guard that keeps the new suites from silently running the derived path).

  Plus the four suite invocations, which are the tests of this task (each runs the 16 patterns through the real entry points).

  Fails without: `the_test_only_optimisers_pair_as_named`: either struct's `default_join_ordering` override removed or swapped, or `LexicographicCostBasedJoins` left on the derived ordering (its planner then needs only `TupleCounts`).
  Fails without: the `LexicographicCostBasedJoins` suites: `prepare` under `ProbeKeys` not reading the planner's join order, or `Planner::required_statistics` not covering it (the catalog then lacks the distinct counts `CostBasedJoinOrder` reads and `prepare` returns `MissingStatistics`, which `test_join` turns into a panic).

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test join_tests -- costbasedderivedjoins lexicographiccostbasedjoins the_test_only_optimisers
```

Expected: the test target does not compile, `error[E0412]: cannot find type `CostBasedDerivedJoins` in this scope` (the suite macros name the types before they are defined).

- [ ] **Step 3: Implement** the two structs and the four invocations as above.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --test join_tests -- costbasedderivedjoins lexicographiccostbasedjoins the_test_only_optimisers && cargo test -p kermit-algos --lib optimiser && cargo test -p kermit --lib db && cargo test -p kermit --test join_tests --test all_orders --test lubm_mini_oracle'
```

Expected: the 64 new suite tests (16 patterns x 2 hashers x 2 optimisers) and `the_test_only_optimisers_pair_as_named` pass, then every test of the story's Verify command passes (`lubm_mini_oracle` now checks the search's orders on its `HashIndex` cell with no edit).

- [ ] **Step 5: Commit** (no new file)

```bash
git commit -m "test(join-order): run the hash-index suites under each pairing of variable plan and join order" -- kermit/tests/join_tests.rs
```

## Story 5: The flag, its validation and the axis

- **Developer:** intermediate-dev
- **Files:** `kermit/src/options.rs`, `kermit/src/bench/run.rs`, `kermit/src/main.rs`, `kermit/tests/cli_join_order_choice.rs`, `kermit/tests/cli_bench_run_group_collision.rs`
- **Interfaces:** exposes `--join-order`, `PlannerArgs::join_ordering`, `PlannerArgs::given`, `validate_planner_choices`, `DsFlag::JoinOrder`, `SweepCell::group_segment`'s join-order argument, the `join_order` report axis; uses `JoinOrdering` (S3), `QueryOptimiser::default_join_ordering`, `Planner::with_join_order` (S4)
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit -- options bench::run && cargo test -p kermit --test cli_join_order_choice --test cli_optimiser_choice --test cli_bench_run_ds_flag_reach --test cli_bench_run_group_collision'`
- **Review:** deep (a report must not name a join order that did not run, #56)
- **Form:** brief (a flag, a table row and an axis, over existing validation and report paths; the checks on the four `main.rs` paths reuse #86's `validate_ds_flags` through the contract's `PlannerArgs::given` and `validate_planner_choices`, the refusal messages are the contract's, and the group segment is the contract's one conditional suffix; owner, 2026-11-17)

The planner pairs each optimiser with a join ordering (Stories 3 and 4); this story lets the user choose it and makes every report say which one ran. `PlannerArgs` gains `--join-order <derived|cost-based>` (an `Option<JoinOrdering>`), `PlannerArgs::join_ordering` resolves it (the flag, else the optimiser's own `default_join_ordering`), and `PlannerArgs::instantiate` builds `Planner::with_join_order` from the resolved value. The flag is a usage error wherever no hash-index cell runs, as a `--ds-*` flag whose structure `-i` does not select is (#86): `DsFlag::JoinOrder` has a row in `DsFlag::structures`, `PlannerArgs::given` returns it only when `--join-order` was passed explicitly (so a run that leaves it unset never errors), `validate_planner_choices` runs `-i`'s check, and `kermit/src/main.rs` calls it on the `kermit join`, `bench join` and `bench run` / `bench probe` paths and hands the `bench run` path's `given` list the flag, so `sweep_cells` (an `--engine`-only run) and `resolve_sweep` (`-a` narrowing) see it as they see the `--ds-*` flags. A report row gets the `join_order` axis and a `join order` metadata line only when its query was prepared under `TrieLevels::ProbeKeys`, from `PlannerArgs::join_ordering()`: the same planner arguments prepared the workload, so a row cannot name a join order that did not run (#56). The hash-index cell's Criterion group also leads its cell segment with the join order (`.../{derived|cost-based}/HashIndex/BinaryHashJoin`), so two runs under one `--name` that differ only in `--join-order` do not overwrite each other's results whenever `{prefix}/{workload}/{query}/` is under 64 bytes (Criterion truncates each directory name to 64 bytes: at the front the join order survives that cut, at the end it would be dropped once the prefix passes 37 bytes); every other cell's group is unchanged. The story's code holds no landmine marker.

### Task 5.1: `--join-order`, `join_ordering`, `instantiate`, `DsFlag::JoinOrder` and `validate_planner_choices`

**Files:**
- Modify: `kermit/src/options.rs:1-60` (imports, `PlannerArgs`), `:48-125` (`DsFlag`), `:225-245` (beside `validate_ds_flags`), `:1187-1190` (the tests module)
- Modify: `kermit/src/bench/run.rs:1098` (one test literal)
- Test: `kermit/src/options.rs`

Defines (names contract, Story 5):

- the field `PlannerArgs::join_order: Option<JoinOrdering>`, `pub(crate)`, declared `#[arg(long = "join-order", value_enum)]` with the doc line `Join-order optimiser for the binary hash join (the hash-index cell). Unset, it follows --optimiser: cost-based for cost-based, derived otherwise.`;
- `PlannerArgs::join_ordering(self) -> JoinOrdering`, `pub(crate)`: the flag's value, else `self.optimiser.instantiate().default_join_ordering()`;
- `PlannerArgs::instantiate(self) -> Planner`, now `Planner::with_join_order(self.optimiser.instantiate(), self.join_ordering().instantiate())`;
- `PlannerArgs::given(&self) -> Vec<DsFlag>`, `pub(crate)`: `[DsFlag::JoinOrder]` when `join_order` is `Some`, empty otherwise (the resolved default is never "given");
- `DsFlag::JoinOrder`: `Display` `--join-order`, `structures()` `&[IndexStructure::HashIndex]`;
- `validate_planner_choices(indexstructure: IndexStructureSelector, planner: &PlannerArgs) -> anyhow::Result<()>`, `pub(crate)`, beside `validate_layout_choices`: `validate_ds_flags(indexstructure, &planner.given())`, so the refusal is `--join-order is only valid with --indexstructure hash-index (or all); got --indexstructure {indexstructure:?}`.

Uses `JoinOrdering` (`kermit_algos::JoinOrdering`, Story 3: `ValueEnum`, `instantiate`, `axis_value`), `QueryOptimiser::default_join_ordering` (Story 4: the trait must be in scope in `options.rs`, so `kermit_algos::{JoinOrdering, Optimiser, Planner, QueryOptimiser}` are imported there) and `Planner::with_join_order` (Story 4).

Edits, each at its anchor:

- the `use` of `kermit_algos` in `options.rs` (`    kermit_algos::{Optimiser, Planner},`) gains `JoinOrdering` and `QueryOptimiser`;
- `PlannerArgs`'s doc (`/// How a join is planned: the optimiser. Flattened into ...`) says it holds the optimiser and the binary hash join's join order, and the module doc's second line (`//! \`--ds-config\`, \`--ds-build\`), the planner (\`--optimiser\`), and the`) names `--join-order` beside `--optimiser`; backtick every identifier (clippy `doc_markdown`);
- `DsFlag`'s doc says the join-order flag is the one variant that is not a `--ds-*` flag but is checked by the same two functions; `DsFlag::given` (layout, config, build) keeps its signature and does not yield it;
- the `structures` match gains `| Self::JoinOrder => &[IndexStructure::HashIndex],` and the `Display` match gains `| Self::JoinOrder => f.write_str("--join-order"),`; every match keeps the repo's leading-pipe style;
- the `PlannerArgs { optimiser: kermit_algos::Optimiser::Lexicographic, }` literal in `bench/run.rs`'s tests (`let planner = PlannerArgs {` at line 1098) gains `join_order: None,`, or the tree stops compiling.

- [ ] **Step 1: Write the failing tests**

In the `tests` module of `options.rs` (which already has `use super::*` and `clap::Parser`), beside the existing `is only valid with --indexstructure` tests, add:

- `join_order_flag_parses_its_two_values`: a local `#[derive(Parser)]` struct that flattens `PlannerArgs` (the pattern of the module's `EngineCli`) parses `--join-order derived` to `Some(JoinOrdering::Derived)`, `--join-order cost-based` to `Some(JoinOrdering::CostBased)`, no flag to `None` (with `optimiser` still `Optimiser::Lexicographic`), and `--join-order bogus` to an error.
  Fails without: `join_order_flag_parses_its_two_values`: the `#[arg(long = "join-order", value_enum)]` attribute removed from the field, so clap rejects the flag.
- `join_ordering_follows_the_optimiser_unless_the_flag_is_given`: for every `Optimiser::value_variants()` with `join_order: None`, `join_ordering()` is `JoinOrdering::CostBased` for `Optimiser::CostBased` and `JoinOrdering::Derived` for the others; `{CostBased, Some(Derived)}` gives `Derived` and `{Lexicographic, Some(CostBased)}` gives `CostBased`.
  Fails without: `join_ordering_follows_the_optimiser_unless_the_flag_is_given`: the fallback to `default_join_ordering()` replaced by a constant `Derived` (the cost-based row fails), or the flag's value ignored (the override rows fail).
- `instantiate_plans_with_the_resolved_join_ordering`: `PlannerArgs { optimiser: Lexicographic, join_order: None }.instantiate().required_statistics()` is `StatisticsLevel::TupleCounts`; with `join_order: Some(JoinOrdering::CostBased)` it is `StatisticsLevel::ColumnDistinct` (the planner holds the cost-based join order, whose level is the larger, Story 4); `{CostBased, Some(Derived)}` is `ColumnDistinct` too (the optimiser's own level).
  Fails without: `instantiate_plans_with_the_resolved_join_ordering`: `instantiate` still `Planner::new(self.optimiser.instantiate())` (the second assertion sees `TupleCounts`).
- `given_names_the_join_order_flag_only_when_it_was_passed`: `given()` is empty for `{Lexicographic, None}` and for `{CostBased, None}` (the resolved default is not a flag the user gave), and `[DsFlag::JoinOrder]` for `{Lexicographic, Some(Derived)}`.
  Fails without: `given_names_the_join_order_flag_only_when_it_was_passed`: `given` built from `join_ordering()` instead of `join_order.is_some()` (the `{CostBased, None}` row is non-empty).
- `the_join_order_flag_reaches_only_the_hash_index`: `DsFlag::JoinOrder.structures()` is `[IndexStructure::HashIndex]`, its `to_string()` is `--join-order`, its `structures_label()` is `hash-index`, and `unreached_flag(&[DsFlag::JoinOrder], &[IndexStructure::TreeTrie, IndexStructure::HashTrie])` is `Some(DsFlag::JoinOrder)` while `unreached_flag(&[DsFlag::JoinOrder], &[IndexStructure::HashIndex])` is `None`.
  Fails without: `the_join_order_flag_reaches_only_the_hash_index`: the `structures` arm listing another structure.
- `validate_planner_choices_refuses_join_order_without_a_hash_index`: with `join_order: Some(JoinOrdering::Derived)`, `IndexStructureSelector::HashIndex` and `::All` are `Ok`; `::TreeTrie`, `::ColumnTrie` and `::HashTrie` are errors whose message is exactly `--join-order is only valid with --indexstructure hash-index (or all); got --indexstructure {selector:?}`; with `join_order: None` every selector is `Ok`.
  Fails without: `validate_planner_choices_refuses_join_order_without_a_hash_index`: `validate_planner_choices` returning `Ok(())` without checking `planner.given()`.

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- options
```

Expected: the build fails: `no field join_order on type PlannerArgs`, `no variant named JoinOrder found for enum DsFlag`, `cannot find function validate_planner_choices`.

- [ ] **Step 3: Implement**

Add the field, the three methods, the `DsFlag` variant with its two arms, `validate_planner_choices` and the imports, as the behaviour above says; fix the `bench/run.rs` literal.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- options bench::run
```

Expected: every test of both modules passes (nothing calls the new fields yet, so no existing test changes; a `dead_code` warning for `validate_planner_choices` and `PlannerArgs::given` is cleared by Task 5.2, and the gate's `-D warnings` runs after the story, not after this task).

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(options): --join-order and the checks that read it" -- kermit/src/options.rs kermit/src/bench/run.rs
```

### Task 5.2: The checks on every path in `main.rs`, and `sweep_cells`'s message

**Files:**
- Modify: `kermit/src/main.rs:42-45` (the `options::{…}` import), `:766-780` (`run_join`), `:864-880` (`run_bench_join`), `:975-1000` (`run_bench_run_command`)
- Modify: `kermit/src/bench/run.rs:92-110` (`sweep_cells`'s message)
- Test: `kermit/src/bench/run.rs`

Uses `validate_planner_choices` and `PlannerArgs::given` (Task 5.1). Defines nothing new.

Behaviour, at each anchor:

- `run_join`: right after its `let choices = DsChoices::resolve(IndexStructureSelector::of(query_args.indexstructure), …)?;` call, call `validate_planner_choices(IndexStructureSelector::of(query_args.indexstructure), &query_args.planner)?;`. A concrete `-i` that is not `hash-index` with `--join-order` is then an error before anything is read.
- `run_bench_join`: right after `let choices = DsChoices::resolve(selector, &query_args.layout, &config, &build)?;`, call `validate_planner_choices(selector, &query_args.planner)?;`.
- `run_bench_run_command` (also `bench probe`'s path): right after its `DsChoices::resolve(indexstructure.unwrap_or(IndexStructureSelector::All), …)?` call, call `validate_planner_choices(indexstructure.unwrap_or(IndexStructureSelector::All), &planner)?;` (`planner` is the destructured `PlannerArgs`, `Copy`). Then replace `let given = DsFlag::given(&layout, &config, &build);` with a `let mut given` of the same call, followed by `given.extend(planner.given());`, so `resolve_sweep` and `sweep_cells` receive `DsFlag::JoinOrder` when the flag was passed.
- the `main.rs` import list gains `validate_planner_choices`.
- `sweep_cells`'s refusal: its message ends `--engine cells take no --ds-* flags` (the string literal `take no --ds-* flags",` in the `anyhow::bail!`); it becomes `--engine cells take no --ds-* flags or --join-order`. The old text is a substring of the new one.

- [ ] **Step 1: Write the failing tests**

In `bench/run.rs`'s `tests` module, beside `a_ds_flag_needs_a_kermit_cell_to_reach`:

- `sweep_cells_refuses_join_order_on_an_engine_only_run`: `sweep_cells(Vec::new(), &[DsFlag::JoinOrder], engines)` with one Nemo engine choice (the construction of the neighbouring test) is an error whose message contains `--join-order applies only to hash-index cells` and `--engine cells take no --ds-* flags or --join-order`; with `kermit = vec![Execution::for_structure(kermit_ds::IndexStructure::HashIndex, DsChoices::default())]` and the same flag, `sweep_cells` is `Ok` (a kermit cell exists, and `resolve_sweep` judges the flag).
  Fails without: `sweep_cells_refuses_join_order_on_an_engine_only_run`: the message tail left as `take no --ds-* flags` (the second `contains` fails), or the `given.first()` refusal not reached for the flag.
- in the existing `resolve_sweep_rejects_a_flag_the_algorithm_leaves_without_a_cell` table (the `rows` slice, whose `use DsFlag::*;` already makes `JoinOrder` nameable): add `JoinOrder` to the reached list of the `JoinAlgorithmSelector::BinaryHashJoin` row (`&[LayoutHasher]` becomes `&[LayoutHasher, JoinOrder]`) and of the `JoinAlgorithmSelector::All` row, and to the unreached list of the `LeapfrogTriejoin` and `HashTriejoin` rows.
  Fails without: `resolve_sweep_rejects_a_flag_the_algorithm_leaves_without_a_cell`: `DsFlag::JoinOrder`'s `structures()` row naming a structure other than `HashIndex`.
- `a_join_order_without_a_hash_index_cell_is_refused_with_the_contract_message`: `resolve_sweep(IndexStructureSelector::All, JoinAlgorithmSelector::LeapfrogTriejoin, DsChoices::default(), &[DsFlag::JoinOrder], BenchKind::Run)` is an error whose message contains `--join-order applies only to hash-index, but --algorithm LeapfrogTriejoin leaves this sweep no hash-index cell; it runs only` and `The flag would be silently ignored.`
  Fails without: `a_join_order_without_a_hash_index_cell_is_refused_with_the_contract_message`: the flag absent from `unreached_flag`'s reading of `DsFlag::structures`, so the sweep runs.

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- bench::run
```

Expected: `sweep_cells_refuses_join_order_on_an_engine_only_run` fails on the second `contains` (the old message tail); the table test and the new `resolve_sweep` test already pass (Task 5.1 supplied the variant).

- [ ] **Step 3: Implement**

Make the `main.rs` edits and the message edit above.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- options bench::run
```

Expected: both modules pass, including the existing `a_ds_flag_needs_a_kermit_cell_to_reach`, whose `--engine cells take no --ds-* flags` substring still matches.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(bench): check --join-order on every command path" -- kermit/src/main.rs kermit/src/bench/run.rs
```

### Task 5.3: The `join_order` axis, the `join order` metadata line and the group's leading join order

**Files:**
- Modify: `kermit/src/bench/run.rs:20-35` (imports), `:55-60` (`SweepCell::group_segment`), `:412-420` and `:620-625` (`run_benchmark`), `:430-445` (the metadata), `:633-655` (the axes), `:766-825` (`group_with_segment`, `criterion_group_name`, `query_groups`, `check_sweep_group_directories`, `check_join_group_directories`), and the group-name tests (`:940-1075`)
- Modify: `kermit/src/main.rs:889`, `:1039`, `:1065` (the three call sites)
- Modify: `kermit/tests/cli_bench_run_group_collision.rs:66` (the `named` filter)
- Test: `kermit/src/bench/run.rs`

Defines (names contract, Story 5): `SweepCell::group_segment(self, join_order: JoinOrdering) -> String`; `criterion_group_name`, `query_groups`, `check_sweep_group_directories` and `check_join_group_directories` each gain a `JoinOrdering` parameter, appended as the last argument: `check_sweep_group_directories(prefix, benchmarks, query_filter, cells, metrics, join_order)` and `check_join_group_directories(prefix, workload, cells, metrics, join_order)`; `criterion_group_name(prefix, workload, query, cell, join_order)`; `query_groups(prefix, workload, query, cells, metrics, join_order)`). One private helper of this task, `with_join_order(segment: String, levels: TrieLevels, join_order: JoinOrdering) -> String`, puts `{join_order.axis_value()}/` before `segment` when `levels` is `TrieLevels::ProbeKeys` and returns it unchanged otherwise; `SweepCell::group_segment` and `run_benchmark` both call it, so the clash check names the groups the runner writes. Uses `JoinOrdering::axis_value` (Story 3: `derived`, `cost-based`) and `PlannerArgs::join_ordering` (Task 5.1); `JoinOrdering` is added to the `kermit_algos::{IndexSpec, INDEX_ID_PREFIX}` import.

Behaviour:

- `SweepCell::group_segment(self, join_order)`: today's segment (`execution_segment` for a kermit cell, the engine's label for an engine), through `with_join_order(…, self.trie_levels(), join_order)`. Only the hash-index cell has `ProbeKeys` levels, so its segment becomes `derived/HashIndex/BinaryHashJoin` or `cost-based/HashIndex/BinaryHashJoin`, and its group `{prefix}/{workload}/{query}/{derived|cost-based}/HashIndex/BinaryHashJoin` (the axis values of `IndexStructure` and `JoinAlgorithm` are `HashIndex` and `BinaryHashJoin`); every other cell's is unchanged. The cell's label (the `Cell::label` of the family cells, and the stderr notes) is unchanged.
- `run_benchmark`: the existing `let group_segment = cell.group_segment();` becomes `with_join_order(cell.group_segment(), cell.trie_levels(), planner.join_ordering())` (`planner` is already destructured from `RunSettings`), so the Criterion group actually written leads its cell segment with the join order.
- the axis: in the `axes` map built for each query, after `axes.extend(subject_axes);`, insert `join_order` = `serde_json::json!(planner.join_ordering().axis_value())` when `prepared.trie_levels() == kermit_ds::TrieLevels::ProbeKeys`; the report's other rows get nothing. The doc comment of `RunSettings::planner` ("`--optimiser`, for the report's `optimiser` axis") now names `--join-order` and the `join_order` axis too.
- the metadata: after `metadata.extend(cell.metadata());` and before the `allocator` line, push `MetadataLine::new("join order", planner.join_ordering().axis_value())` under the same condition.
- `main.rs`: the `check_join_group_directories(prefix, &workload.workload, &cells, metrics)?` call in `run_bench_join` passes `query_args.planner.join_ordering()`; the `check_sweep_group_directories(prefix, &materialized, query.as_deref(), &cells, &metrics)?` call in `run_bench_run_command` passes `planner.join_ordering()`; and the error context's `cell.group_segment()` in the dispatch loop passes `planner.join_ordering()` too (the message then names the join order of a hash-index cell, which is useful there).
- `kermit/tests/cli_bench_run_group_collision.rs`: the `named` filter reads `.filter(|ds| stderr.contains(&format!("{prefix}/triangle/triangle/{ds}/")))`, which matches no hash-index group once the join order leads its segment. Replace that one line with the line below, and nothing else in the file (the prefix holds none of the four structure names, so the match is on the segment alone; the assertion `named.len() == 2` is unchanged):

  ```rust
              .filter(|ds| stderr.contains(&format!("/{ds}/")))
  ```
- The existing group-name tests in `run.rs` pass the new argument: `a_kermit_cells_group_is_prefix_workload_query_structure_algorithm`, `a_group_name_ends_in_the_cells_segment`, `engine_groups_share_a_criterion_directory_past_byte_64`, `a_cell_writes_a_group_only_for_a_timed_metric_it_supports` and `bench_joins_groups_clash_check_covers_its_kermit_cell_and_engines` call the changed functions, and each passes `JoinOrdering::Derived`; their expected names are unchanged because none uses the hash-index cell.

- [ ] **Step 1: Write the failing tests**

In `run.rs`'s `tests` module, after `a_group_name_ends_in_the_cells_segment`:

- `the_hash_index_group_leads_with_the_join_order`: with a local `hash_index()` cell (`SweepCell::Kermit(Execution::for_structure(kermit_ds::IndexStructure::HashIndex, DsChoices::default()))`):
  - `criterion_group_name("run", "triangle", "q0000", hash_index(), JoinOrdering::Derived)` is `run/triangle/q0000/derived/HashIndex/BinaryHashJoin`, and under `JoinOrdering::CostBased` `run/triangle/q0000/cost-based/HashIndex/BinaryHashJoin`;
  - `hash_index().group_segment(JoinOrdering::CostBased)` is `cost-based/HashIndex/BinaryHashJoin`;
  - for each of `tree_trie()`, a ColumnTrie cell, a HashTrie cell (`DsChoices::default()`), `duckdb(4)` and `nemo()`, `group_segment(JoinOrdering::Derived)` equals `group_segment(JoinOrdering::CostBased)` and does not start with `derived/` or `cost-based/`;
  - `query_groups("run", "triangle", "triangle", &[hash_index()], &[Metric::Build], JoinOrdering::CostBased)` collects to the one name `run/triangle/triangle/cost-based/HashIndex/BinaryHashJoin`.
  Fails without: `the_hash_index_group_leads_with_the_join_order`: `with_join_order` returning the segment unchanged (the hash-index names lack the join order), appending it instead of leading with it, or applying it for every `trie_levels` (the other cells' names gain one).
- `the_join_order_prefix_follows_the_trie_levels_not_the_structure_name`: `with_join_order("x".to_string(), kermit_ds::TrieLevels::ProbeKeys, JoinOrdering::Derived)` is `derived/x`, and for `TrieLevels::All` and `TrieLevels::JoinKeys` with either ordering it is `x`.
  Fails without: `the_join_order_prefix_follows_the_trie_levels_not_the_structure_name`: the condition inverted or dropped.

The axis and the metadata line are checked through the binary in Task 5.4 (`the_axis_follows_the_optimiser_when_unset`, `only_hash_index_rows_carry_the_axis`).

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- bench::run
```

Expected: the build fails (`this function takes 4 arguments but 5 were supplied`, `cannot find function with_join_order`).

- [ ] **Step 3: Implement**

Add the helper, thread the parameter through the five functions and their `main.rs` call sites, apply it in `run_benchmark`, and insert the axis and the metadata line, as above. Update the existing group-name tests' calls.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --bin kermit -- options bench::run
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_bench_run_group_collision
```

Expected: every test of both modules passes, and the collision test still passes. `cli_bench_run_group_collision.rs` still collides all four cells (its 69-byte prefix pushes every cell segment, the leading join order included, past byte 64), but its grep for `{prefix}/triangle/triangle/{ds}/` no longer matches the hash-index group (`{prefix}/triangle/triangle/derived/HashIndex/BinaryHashJoin`), and the cells expand in the `IndexStructure` order (`ColumnTrie`, `HashIndex`, `HashTrie`, `TreeTrie`), so the first clash names the hash-index group; the edit below to that file's `.filter(...)` line keeps it counting both groups.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(bench): report the join order and lead the hash-index group with it" -- kermit/src/bench/run.rs kermit/src/main.rs kermit/tests/cli_bench_run_group_collision.rs
```

### Task 5.4: The flag through the binary

**Files:**
- Create: `kermit/tests/cli_join_order_choice.rs`
- Test: `kermit/tests/cli_join_order_choice.rs`

Uses `--join-order`, the `join_order` axis and the `join order` metadata line (Tasks 5.1 to 5.3), `common::cli::{bench_run, reports_of}` (`mod common;`, as `cli_bench_run_ds_flag_reach.rs` does) and the fixtures `tests/fixtures/edge.csv` and `path_query.dl` (as `cli_optimiser_choice.rs` does). Every run is on the committed `triangle` benchmark or those fixtures: no generator, no network. Defines no name another story uses.

Helpers (private to the file):

- `run_triangle(extra: &[&str]) -> (Output, NamedTempFile)`: `bench_run("triangle", …)` with `-m space` and `extra` appended (a refusal and an axis need no timing).
- `hash_index_row(reports: &[serde_json::Value]) -> &serde_json::Value`: the one report whose `axes.data_structure` is `HashIndex`.
- `metadata_value(report, label) -> Option<&str>`: the `value` of the report's `metadata` entry (`{label, value}` objects) with that `label`.
- `timed(tmp: &TempDir, name: &str, extra: &[&str]) -> Vec<serde_json::Value>`: runs `kermit bench --name <name> --sample-size 10 --measurement-time 1 --warm-up-time 1 --report-json <tmp>/<name-and-extra-derived>.json run triangle -i hash-index -a binary-hash-join -m build` plus `extra`, with `CRITERION_HOME` and `XDG_CACHE_HOME` redirected into `tmp` (the pattern of `cli_engines.rs`'s `bench`), asserts success and returns the parsed report array.

- [ ] **Step 1: Write the failing tests**

Create the file with these tests; each is `#[test]`:

- `join_order_is_accepted_with_the_hash_index`: `run_triangle(&["-i", "hash-index", "-a", "binary-hash-join", "--join-order", "cost-based"])` succeeds; one report; its `axes.data_structure` is `HashIndex` and `axes.join_order` is `cost-based`; its `axes.algorithm` is still `BinaryHashJoin` (the axis extends the map).
  Fails without: `join_order_is_accepted_with_the_hash_index`: the `--join-order` arg removed from `PlannerArgs` (clap exits 2), or the axis insert removed.
- `join_order_is_refused_without_a_hash_index_cell`: for `-i tree-trie -a leapfrog-triejoin`, `-i column-trie -a leapfrog-triejoin` and `-i hash-trie -a hash-triejoin`, each with `--join-order derived`: a non-zero exit, stderr contains `--join-order is only valid with --indexstructure hash-index (or all)`, and the report file is empty (trimmed).
  Fails without: `join_order_is_refused_without_a_hash_index_cell`: the `validate_planner_choices` call removed from `run_bench_run_command` (the run succeeds).
- `join_order_is_refused_when_the_algorithm_leaves_no_hash_index_cell`: `-i all -a leapfrog-triejoin --join-order derived` and `-i all -a hash-triejoin --join-order cost-based`: non-zero exit, stderr contains `--join-order applies only to hash-index` and the `--algorithm` it names (`LeapfrogTriejoin`, `HashTriejoin`), empty report.
  Fails without: `join_order_is_refused_when_the_algorithm_leaves_no_hash_index_cell`: `PlannerArgs::given`'s flag not extended into the `given` that `resolve_sweep` receives (the sweep runs and exits 0).
- `join_order_is_refused_on_an_engine_only_run`, under `#[cfg(feature = "engine-duckdb")]` (in a default build `--engine` fails first with the missing-feature error, and `sweep_cells_refuses_join_order_on_an_engine_only_run` carries the check): `bench run triangle --engine duckdb --join-order derived -m space` exits non-zero and stderr contains `--engine cells take no --ds-* flags or --join-order`.
  Fails without: `join_order_is_refused_on_an_engine_only_run`: `given` not extended in the engine-only path, so the engine cell runs with a flag it ignores.
- `the_axis_follows_the_optimiser_when_unset`: `-i hash-index -a binary-hash-join --optimiser X` for `X` in `lexicographic` (`derived`), `cardinality` (`derived`) and `cost-based` (`cost-based`): the hash-index row's `axes.join_order` is the value in the parentheses, and its `metadata` has `join order` with the same value.
  Fails without: `the_axis_follows_the_optimiser_when_unset`: `join_ordering()` not falling back to `default_join_ordering()` (the `cost-based` row reads `derived`), or the metadata push removed.
- `the_flag_overrides_the_optimisers_default`: `--optimiser cost-based --join-order derived` gives `derived`, and `--optimiser lexicographic --join-order cost-based` gives `cost-based`, axis and metadata line; the `plan` axis is present on both rows (the join order changes no other axis).
  Fails without: `the_flag_overrides_the_optimisers_default`: `join_ordering()` ignoring `join_order`.
- `only_hash_index_rows_carry_the_axis`: `-i all -a all --optimiser cost-based`: four reports; the `HashIndex` row has `join_order` `cost-based` and a `join order` metadata line; the other three (`TreeTrie`, `ColumnTrie`, `HashTrie`) have no `join_order` key in `axes` and no `join order` metadata line.
  Fails without: `only_hash_index_rows_carry_the_axis`: the axis inserted unconditionally, not under `prepared.trie_levels() == ProbeKeys`.
- `the_join_order_separates_criterion_groups`: two `timed` runs in one `TempDir` under one `--name` (`order-groups`), the first with `--join-order derived`, the second with `--join-order cost-based`; the hash-index row of each has a non-empty `criterion_groups`; every `group` of the first ends with `/derived/HashIndex/BinaryHashJoin` and of the second with `/cost-based/HashIndex/BinaryHashJoin`, so the two sets of groups are disjoint. The bound: the cells themselves are told apart, here `order-groups/triangle/triangle/` (30 bytes, under 64), so Criterion's 64-byte truncation of the on-disk directory keeps the join order; a `--name` that pushes `{prefix}/{workload}/{query}/` to 64 bytes or more makes every cell of one query share a directory, which the sweep's clash check refuses, join order or not.
  Fails without: `the_join_order_separates_criterion_groups`: `run_benchmark`'s `with_join_order` call removed (the groups are equal and the second run overwrites the first's), or `with_join_order` appending instead of leading (the `ends_with` assertions fail).
- `join_order_is_checked_on_kermit_join_and_bench_join`: `kermit join --relations edge.csv --query path_query.dl -a leapfrog-triejoin -i tree-trie --join-order derived` and the same under `bench join` (the report-path arguments of `cli_optimiser_choice.rs`'s `run_bench_join`) exit non-zero with `--join-order is only valid with --indexstructure hash-index` in stderr and write no CSV rows to stdout; with `-a binary-hash-join -i hash-index --join-order cost-based` both succeed, and `kermit join`'s sorted stdout lines equal those of the same command with `--join-order derived` (the join order changes the plan, never the answer) and have more than the header row.
  Fails without: `join_order_is_checked_on_kermit_join_and_bench_join`: `validate_planner_choices` removed from `run_join` or from `run_bench_join` (the matching command exits 0).

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_join_order_choice
```

Expected: with Tasks 5.1 to 5.3 landed, every test already passes; to see each one red, apply its `Fails without` mutation (the developer removes the named code, reads the failure, and restores it) before committing. Run before Task 5.1 the file fails at `unexpected argument '--join-order' found`.

- [ ] **Step 3: Implement**

The file is the implementation; nothing outside it changes in this task.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 cargo test -p kermit --test cli_join_order_choice --test cli_optimiser_choice --test cli_bench_run_ds_flag_reach
```

Expected: all three files pass (the two existing files check that the optimiser axis and the #86 rejections are undisturbed).

- [ ] **Step 5: Commit**

```bash
git add -N kermit/tests/cli_join_order_choice.rs
git commit -m "test(cli): --join-order's validation, axis and Criterion group" -- kermit/tests/cli_join_order_choice.rs
```

## Story 6: kermit-lab's back-fill

- **Developer:** junior-dev
- **Files:** `python/kermit-lab/kermit_lab/defaults.py`, `python/kermit-lab/kermit_lab/frame.py`, `python/kermit-lab/tests/test_defaults.py`, `python/kermit-lab/tests/test_frame.py`
- **Interfaces:** none; reads the `join_order` axis name and its `derived` value from the names contract
- **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cd python/kermit-lab && uv run --locked --group test pytest -q tests/test_defaults.py tests/test_frame.py'`
- **Review:** light (one axis key, one small registry and their tests)
- **Form:** brief (one axis key and a one-entry registry over the existing back-fill)

Story 5 makes every hash-index row of a report carry a `join_order` axis; this story teaches kermit-lab to read it and to back-fill the value that every older hash-index join ran. Two things are needed. `kl.load` keeps only the axis keys listed in `_AXIS_STR_KEYS` (`python/kermit-lab/kermit_lab/frame.py`), so `"join_order"` joins that tuple, or the axis never reaches a frame. Then every hash-index join before the axis ran the derived order, so a new registry `SCOPED_JOIN_AXIS_DEFAULTS` (`python/kermit-lab/kermit_lab/defaults.py`) holds `("join_order", "HashIndex"): "derived"`, and `apply_axis_defaults` fills an entry only on rows of its structure whose `algorithm` is set, with no schema floor. A `bench ds` hash-index row joins nothing and never carries the axis, old or new (spec decision 11), which is why the entry is not in `SCOPED_AXIS_DEFAULTS`: that registry fills `bench ds` rows too. No `AXIS_PHASES` entry (the join order changes the index specs as well as the join, so every metric can move) and no `SCHEMA_VERSION` change. The story's code holds no landmine marker.

### Task 6.1: `kl.load` keeps the `join_order` axis

**Files:**
- Modify: `python/kermit-lab/kermit_lab/frame.py:30-41` (the `_AXIS_STR_KEYS` tuple)
- Test: `python/kermit-lab/tests/test_frame.py`

Defines the tuple entry `"join_order"` (names contract, Story 6). It is appended after `"plan"`, the last entry of `_AXIS_STR_KEYS` (`    "plan",` then `)`); `_SUMMARY_COLUMNS_CORE` spreads the tuple, so the column is created for every row (`pd.NA` where a report lacks the axis) with no other edit.

- [ ] **Step 1: Write the failing test**

In `python/kermit-lab/tests/test_frame.py`, after `test_plan_and_answer_rows_are_typed_columns` (the last test of the file), add `test_join_order_axis_survives_load(fixture_values_tree)`. It uses the `fixture_values_tree` fixture of `conftest.py`, whose two reports are one-element JSON arrays on disk (`fixture_values_tree["paths"]`):

- for each path in `fixture_values_tree["paths"]`, read the JSON array (`json.loads(path.read_text())`), set `report["axes"]["join_order"] = "cost-based"` on every element and write it back (`path.write_text(json.dumps(reports))`); `json` and `Path` are already imported by the file;
- `df = load(fixture_values_tree["paths"], fixture_values_tree["criterion_root"])`;
- assert `"join_order" in df.columns`, `set(df["join_order"].dropna().unique()) == {"cost-based"}` and `df["join_order"].notna().all()` (every row of both reports carries the value).

Fails without: `test_join_order_axis_survives_load`: the `"join_order"` entry removed from `_AXIS_STR_KEYS`, so the loader drops the axis and the column is missing.

- [ ] **Step 2: Run it to see it fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cd python/kermit-lab && uv run --locked --group test pytest -q tests/test_frame.py -k join_order'
```

Expected: `1 failed`, the assertion `"join_order" in df.columns` failing.

- [ ] **Step 3: Implement**

Append `"join_order",` to `_AXIS_STR_KEYS` in `frame.py`, after `"plan",`. The comment above the tuple already says unknown keys are dropped until listed; leave it.

- [ ] **Step 4: Run it to see it pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cd python/kermit-lab && uv run --locked --group test pytest -q tests/test_frame.py'
```

Expected: every test of the file passes (`test_summary_columns_present` checks a subset of the columns, so the new column breaks none).

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(kermit-lab): load the join_order axis" -- python/kermit-lab/kermit_lab/frame.py python/kermit-lab/tests/test_frame.py
```

### Task 6.2: The `derived` back-fill on hash-index join rows

**Files:**
- Modify: `python/kermit-lab/kermit_lab/defaults.py:5-20` (module docstring), `:60-70` (after `SCOPED_AXIS_DEFAULTS`), `:130-155` (`apply_axis_defaults` and its docstring)
- Test: `python/kermit-lab/tests/test_defaults.py`

Defines `SCOPED_JOIN_AXIS_DEFAULTS: dict[tuple[str, str], object]` (names contract, Story 6), a module-level dict beside `SCOPED_AXIS_DEFAULTS`. Uses the axis name `join_order` and its value `derived` (Stories 3 and 5), and the `data_structure` label `HashIndex` (`IndexStructure::axis_value`).

Behaviour of `apply_axis_defaults`:

- after the existing `if "data_structure" not in out.columns: return out` line (the new loop needs the column, like the scoped fill), and after the `SCOPED_AXIS_DEFAULTS` loop, loop over `SCOPED_JOIN_AXIS_DEFAULTS.items()`; for each `(col, data_structure), default`, when `col` is in `out.columns` and `"algorithm"` is in `out.columns`, mask the NaN cells of `col` that sit on a row whose `data_structure` is `data_structure` (`isin`, as the scoped fill does, so a missing structure never matches) and whose `algorithm` is set (`notna()`);
- a frame with no `algorithm` column is left alone by it, as the join fill is;
- nothing is created: only columns present are touched, and the caller's frame is unchanged (the function works on `df.copy()` already).

The new registry's comment says every hash-index join before the axis ran the derived order (`DerivedJoinOrder`'s rule, which the binary hash join's design fixed), and that a `bench ds` row has no `algorithm`, so it keeps NaN. The module docstring says "Three other registries sit beside it" and describes them in turn: it now says four and adds one sentence on `SCOPED_JOIN_AXIS_DEFAULTS` (scoped to a structure and to join rows). `apply_axis_defaults`' docstring gains the same clause.

- [ ] **Step 1: Write the failing tests**

In `python/kermit-lab/tests/test_defaults.py`:

1. Import `SCOPED_JOIN_AXIS_DEFAULTS` beside `SCOPED_AXIS_DEFAULTS`, and add `"HashIndex"` to `STRUCTURES` (the tuple of labels a report can carry; it now reads `("TreeTrie", "ColumnTrie", "HashTrie", "HashIndex")`). Change `test_every_default_names_a_known_structure` to loop over `[*SCOPED_AXIS_DEFAULTS, *SCOPED_JOIN_AXIS_DEFAULTS]` (the loop body is unchanged), so a misspelt structure in the new registry is caught too.
2. In `test_the_registries_are_scoped`, the asserted sorted list of registry names gains `"SCOPED_JOIN_AXIS_DEFAULTS"` as its last entry (after `"SCOPED_AXIS_DEFAULTS"`), and its docstring gains one clause saying the join-scoped registry is for structure-and-join axes.
3. New `test_join_order_back_fills_derived_on_hash_index_rows`: a frame with `data_structure` = `["HashIndex", "HashIndex", "HashIndex"]`, `algorithm` = `["BinaryHashJoin", "BinaryHashJoin", pd.NA]` and `join_order` = `[pd.NA, "cost-based", pd.NA]` (all `dtype="object"`), through `apply_axis_defaults`. Asserts: row 0 is `"derived"`; row 1 stays `"cost-based"` (an explicit value is never overwritten); row 2, the `bench ds` row, is NaN (`pd.isna`); the input frame's row 0 is still NaN (a copy was filled); and `SCOPED_JOIN_AXIS_DEFAULTS == {("join_order", "HashIndex"): "derived"}`.
4. New `test_join_order_is_not_back_filled_on_other_structures`: a frame with `data_structure` = `["TreeTrie", "ColumnTrie", "HashTrie", pd.NA]` and `algorithm` = `["LeapfrogTriejoin", "LeapfrogTriejoin", "HashTriejoin", pd.NA]` (the last row an engine row: no structure and no algorithm), plus a `system` column `["kermit", "kermit", "kermit", "duckdb"]`, and `join_order` all `pd.NA`; asserts `out["join_order"].isna().all()`. A second frame without an `algorithm` column and a `HashIndex` row asserts the fill leaves the cell NaN too (no `algorithm` means no join row).

Fails without:
- `test_join_order_back_fills_derived_on_hash_index_rows`: the `("join_order", "HashIndex")` entry removed from `SCOPED_JOIN_AXIS_DEFAULTS` (row 0 stays NaN), or the `algorithm.notna()` condition removed from the fill (row 2 gets `derived`).
- `test_join_order_is_not_back_filled_on_other_structures`: the fill keyed on the axis alone, ignoring `data_structure` (every row gets `derived`), or run when the frame has no `algorithm` column (the second frame's HashIndex row gets `derived`).
- `test_the_registries_are_scoped` and `test_every_default_names_a_known_structure`: the new registry absent (the sorted list lacks the name), or a misspelt structure in it (`"HashIndx"` is not in `STRUCTURES`).

- [ ] **Step 2: Run them to see them fail**

```bash
direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cd python/kermit-lab && uv run --locked --group test pytest -q tests/test_defaults.py'
```

Expected: collection fails with `ImportError: cannot import name 'SCOPED_JOIN_AXIS_DEFAULTS' from 'kermit_lab.defaults'`.

- [ ] **Step 3: Implement**

Add `SCOPED_JOIN_AXIS_DEFAULTS` with its one entry and comment, and the fill in `apply_axis_defaults`, as the behaviour above says; update the two docstrings.

- [ ] **Step 4: Run them to see them pass**

```bash
direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cd python/kermit-lab && uv run --locked --group test pytest -q tests/test_defaults.py tests/test_frame.py'
```

Expected: every test of both files passes. Then the gate's `pytest -q` over `python/kermit-lab` (a run of the whole suite: `tests/test_loader.py`, `tests/test_contract.py` and the presets read frames through `apply_axis_defaults`) passes too.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(kermit-lab): back-fill derived on old hash-index join rows" -- python/kermit-lab/kermit_lab/defaults.py python/kermit-lab/tests/test_defaults.py
```

## Story 7: Documentation

- **Developer:** junior-dev
- **Files:** `docs/optimisers/cost-based-join-order.md`, `docs/optimisers/derived-join-order.md`, `docs/optimisers/cost-based.md`, `docs/algorithms/binary-hash-join.md`, `docs/specs/bench-report-schema.md`, `docs/specs/2026-11-02-binary-hash-join-design.md`, `CLAUDE.md`, `ARCHITECTURE.md`, `kermit-algos/README.md`, `docs/benchmarks/LSQB.md`, `USAGE.md`, `docs/specs/benchmarking-architecture.md`, `docs/data-structures/hash-index.md`
- **Interfaces:** none; cites the names contract's types, flag, axis and test names
- **Verify:** `bash -c 'test -f docs/optimisers/cost-based-join-order.md && test -f docs/optimisers/derived-join-order.md && grep -q "JoinOrderOptimiser" CLAUDE.md && grep -q "probe_plan.rs" CLAUDE.md && grep -q -- "--join-order" CLAUDE.md && grep -q "join_order" docs/specs/bench-report-schema.md && grep -q "2026-11-17-binary-join-order-design" docs/specs/2026-11-02-binary-hash-join-design.md && grep -q "JoinOrderOptimiser" ARCHITECTURE.md && ! grep -q "src/join_order.rs" kermit-algos/README.md docs/algorithms/binary-hash-join.md docs/benchmarks/LSQB.md CLAUDE.md ARCHITECTURE.md'`
- **Review:** light (prose only; no code)
- **Form:** brief (documentation of what Stories 2–6 built)

This story documents what Stories 2 to 6 built: the `JoinOrderOptimiser` seam, `DerivedJoinOrder` and `CostBasedJoinOrder`, the `--join-order` flag, the `join_order` report axis and the join-order segment of the hash-index Criterion group. It writes two optimiser pages from `docs/optimisers/TEMPLATE.md`, updates every page that describes the old rule (the rule moved from `kermit-algos/src/join_order.rs` to `kermit-algos/src/optimiser/join_order/derived.rs`, and the key and V′ computation to `kermit-algos/src/probe_plan.rs`), adds the recipe and the registry lines CLAUDE.md and `ARCHITECTURE.md` carry, and documents `--join-order` in `USAGE.md` and `docs/specs/benchmarking-architecture.md`. It holds no code and no test: each task's check is a `grep` that fails before the task and passes after it. No landmine marker appears in it. Commit messages follow the repo's conventional-commit style (`docs(optimisers): …`).

Facts every page states the same way (the names are the contract's; the numbers are the spec's and the drafts'):

- The trait is `JoinOrderOptimiser` (`kermit-algos/src/optimiser/join_order/mod.rs`); its result `JoinOrder` carries only the atom order, and `kermit-algos/src/probe_plan.rs`'s `probe_plan` derives each atom's key (its variables bound by earlier atoms) and V′ from it, so no optimiser can state a wrong key.
- `JoinOrdering` is the `--join-order derived|cost-based` value enum; unset, it follows `--optimiser` through `QueryOptimiser::default_join_ordering` (`cost-based` gives `cost-based`, `lexicographic` and `cardinality` give `derived`); `Planner::new(optimiser)` takes that pairing, `Planner::with_join_order` overrides it.
- `kermit::db::prepare` asks the planner for a join order only under `TrieLevels::ProbeKeys`, and hands it to `plan_indexes_with_join_order`; `plan_indexes` under `ProbeKeys` is that function on `derived_order`'s order.
- The report axis is `join_order` (`derived` or `cost-based`), on hash-index rows only; the hash-index Criterion group leads its cell segment with it, `{prefix}/{workload}/{query}/{derived|cost-based}/HashIndex/BinaryHashJoin`, and every other cell's group and every cell's label are unchanged.

### Task 7.1: `docs/optimisers/cost-based-join-order.md`

**Files:**
- Create: `docs/optimisers/cost-based-join-order.md`

- [ ] **Step 1: Run the check to see it fail**

```bash
test -f docs/optimisers/cost-based-join-order.md && echo present || echo missing
```

Expected: `missing`.

- [ ] **Step 2: Write the page**

Start from `docs/optimisers/TEMPLATE.md`. Its sections for a variable-order policy (`Ranking function`, `Index orders`) become the ones below; keep its `Statistics consumed`, `Complexity`, `Worked micro-example`, `CLI` and `See also` headings. The header line is

```markdown
# Cost-Based Join Order

> **Status:** experimental · **CLI:** `--join-order cost-based` (the default under `--optimiser cost-based`) · **Implementation:** [`kermit_algos::optimiser::CostBasedJoinOrder`](../../kermit-algos/src/optimiser/join_order/cost_based.rs)
```

followed by a one-paragraph summary: it chooses the left-deep order in which the binary hash join ([`BinaryHashJoin`](../algorithms/binary-hash-join.md)) joins a query's atoms, by Selinger's dynamic programme over sets of atoms, minimising the estimated sizes of the intermediate results; the derived order ([`DerivedJoinOrder`](./derived-join-order.md)) never sees statistics and is the control arm (`--join-order derived`); prefer this one on any query where two atoms could be probed next and one of them is far more selective, such as LSQB `q2`, where the derived order ran SF 1 in 68 minutes against 58 s under `lexicographic`. Then these sections, in this order:

1. **`## Plan space and cost`.**
   - The plan space is the left-deep orders of the body atoms, the only shape `BinaryHashJoin` executes. An atom extends a joined set only when it shares a variable with it (an atom whose variables are all bound joins as a filter); a Cartesian product is allowed only when no unjoined atom shares a variable with the joined ones, Selinger's rule, and Leis et al. report that ignoring cross products costs negligible performance. A disconnected query therefore joins each component whole.
   - The cost of an order is C_out, the sum over its prefixes S₁ ⊂ S₂ ⊂ … ⊂ Sₙ of est(Sⱼ), with unit weights: Leis et al.'s C_mm (§5.4, which counts "the number of tuples that pass through each operator") for this shape.
   - Why it is the join's work: atom j is probed once per partial result of step j−1, so the work is 2·Σⱼ₌₁ⁿ⁻¹ Pⱼ + Pₙ, where Pⱼ is the size of the first j atoms' join, and Pₙ, the output, is the same for every order. No probe-against-match weights: no measurement supports a ratio.
2. **`## The estimate`.** est(S) is the size of the full join of the atoms in S: the product of their tuple counts, divided, for each variable, by the distinct counts of every column it occupies within S except the smallest (containment of value sets; for a pair, Selinger's 1/max(d₁, d₂)). Atoms outside S do not count. An empty access estimates 0; distinct counts are clamped to at least 1 in the denominator; missing statistics are "assume large", as `AtomStats::of` treats them. How it differs from [the variable search's](./cost-based.md#cost-function) estimate: that one is the size of the join *projected* onto the first k bound variables (a numerator of projection sizes, capped by independence), because Leapfrog Triejoin binds one variable at a time; this one is the size of the join of whole relations, because the binary join materialises whole tuples. Both read `AtomStats` and the containment denominator from `kermit-algos/src/optimiser/estimate.rs`. **Log space:** est(S) is computed as `exp` of Σ ln tᵢ less `ln_containment_divisor`, the log form of `containment_divisor` that the join-order search alone uses, because the product of whole relation sizes overflows `f64` on a large query (45 atoms of 10⁷ rows) and every large prefix would then cost the same; the model is unchanged, and the variable search keeps its linear form. `the_log_estimate_matches_the_product` pins the two forms equal on random cases small enough not to overflow, and `a_long_chain_does_not_overflow` pins a finite estimate on the 45-atom chain. **The remaining numeric limit:** log space removes the overflow of the product of relation sizes, not of the estimate itself. Once est of the whole body passes about 1.8e308 (`exp` of a log above `ln f64::MAX`, about 709.78, is `inf`), every complete order costs `inf`, `f64::total_cmp` ties them all, and the lexicographically smallest order wins, whatever the statistics say. No committed query is near it.
3. **`## Search`.** A forward dynamic programme over sets of atoms held as `u64` bitmasks. Layer k holds every reached k-atom set with its cheapest order and cost Σ est over its prefixes; est(S) depends only on S, so the search is exact for the model, and it is computed once per set. From the empty set any atom extends; from S, an atom not in S that shares a variable with the atoms in S, or any atom not in S when none does. Ties go to the lexicographically smaller sequence of body indices, so orders are deterministic. `search` returns `None` past the budget (below); `join_order` then returns `derived_order`'s order for the same query and plan. `the_search_finds_the_cheapest_join_order` compares the search with brute force over every cross-product-free left-deep order on random queries.
4. **`## Budget`.** `state_budget` defaults to `DEFAULT_STATE_BUDGET = 2¹⁴ = 16,384` reached sets. Past it, or for a body of more than 64 atoms (a set is a `u64`), `search` returns `None` and `CostBasedJoinOrder::join_order` returns `DerivedJoinOrder`'s order. The fallback is silent in reports, as the variable search's fall back to `cardinality` is: the `join_order` axis says `cost-based` either way. It is visible to tests, and three pins hold every committed query inside the budget, so no committed benchmark falls back:
   - `every_committed_query_fits_the_join_order_budget` (`kermit-algos/tests/cost_based_watdiv_plans.rs`): every committed YAML that lists its queries (the WatDiv stress snapshots, the Oxford graphs, the triangle);
   - `every_job_template_fits_the_join_order_budget` (`kermit/tests/job_translate.rs`): JOB's 33 templates, over its pinned query files;
   - `every_lsqb_query_fits_the_join_order_budget` (`kermit/tests/lsqb_generate.rs`): LSQB's four rules, over the vendored example.
   JOB and LSQB are committed as `generator:` blocks without query text, which is why they are pinned apart from the YAMLs. The reached-set counts (spec § Premises: a script applying the transition rule to 149,107 queries: every `query:` in `benchmarks/*.yml` and in the pilot's `sources/**/benchmark.yml`, plus LSQB's four rules, constants and `_` connecting nothing, all-constant atoms dropped): at most 13,248 (JOB template 29, 17 atoms); WatDiv at most 2,310; JOB template 28, 2,032; LSQB 284 (`q3`); none over 2¹⁴. A star of 17 atoms reaches 65,552 sets and falls back (`a_seventeen_atom_star_falls_back`); `past_the_budget_the_order_is_derived` pins budgets below a query's reached-set count (the search gives `None`, the order is `derived_order`'s), and `more_than_64_atoms_get_the_derived_order` pins the 65-atom case.
5. **`## Statistics consumed`.** `CatalogStats::tuples` and `CatalogStats::distinct` for every access, as the variable search; `required_statistics()` is `StatisticsLevel::ColumnDistinct`, so under `--join-order cost-based` the `Catalog` gathers distinct counts (`Planner::required_statistics` is the larger of its two parts' levels). A filtered access's counts are exact, from the scan `prepare` makes.
6. **`## Complexity`.** O(states × (n + n·a)) for n atoms of arity at most a, with states ≤ `state_budget`; it runs once per query in `prepare`, outside every timer, and only under `TrieLevels::ProbeKeys`. Planning time for JOB template 29 is recorded under Measurements once the acceptance probes run.
7. **`## Worked micro-example`.** The 4-cycle shaped like LSQB `q2`, as `worked_example_join_orders` (`kermit-algos/src/optimiser/join_order/cost_based.rs`) pins it. Query `Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).`, canonical variables P1, P2, Cm, Po and atoms 0 `person_knows_person` (1,000 tuples, distinct 100 and 100), 1 `comment_hascreator_person` (10,000; 10,000 and 100), 2 `comment_replyof_post` (2,000; 2,000 and 500), 3 `post_hascreator_person` (1,000; 1,000 and 100): 100 persons, 10,000 comments each with one creator, 2,000 of them replying to one of 500 posts, 1,000 posts each with one creator. The estimates, in full:

   | S | est(S) | working |
   |---|---|---|
   | {0}, {1}, {2}, {3} | 1,000; 10,000; 2,000; 1,000 | the tuple counts |
   | {0,1} | 100,000 | 1,000 · 10,000 / 100 (P1) |
   | {0,3} | 10,000 | 1,000 · 1,000 / 100 (P2) |
   | {1,2} | 2,000 | 10,000 · 2,000 / 10,000 (Cm) |
   | {2,3} | 2,000 | 2,000 · 1,000 / 1,000 (Po) |
   | {0,1,3} | 1,000,000 | 1,000 · 10,000 · 1,000 / (100 · 100) |
   | {0,1,2} | 20,000 | 1,000 · 10,000 · 2,000 / (100 · 10,000) |
   | {0,2,3} | 20,000 | 1,000 · 2,000 · 1,000 / (100 · 1,000) |
   | {1,2,3} | 2,000 | 10,000 · 2,000 · 1,000 / (10,000 · 1,000) |
   | {0,1,2,3} | 200 | 2·10¹³ / (100 · 100 · 10,000 · 1,000) |

   The derived order under the variable order P1, P2, Cm, Po is `[0, 1, 2, 3]`: it probes `comment_hascreator_person` by its person (key lengths `[0, 1, 1, 2]`) and costs 1,000 + 100,000 + 20,000 + 200 = 121,200. The search's order is `[3, 2, 1, 0]`: it drives from the posts, probes `comment_replyof_post` by its post (Po; key lengths `[0, 1, 1, 2]`, V′ = P2, Po, Cm, P1) and costs 1,000 + 2,000 + 2,000 + 200 = 5,200, the cheapest order without a Cartesian product. A second example, `a_disconnected_query_joins_each_component_whole`, may follow in two sentences: `Q(A, B, D) :- r(A), s(A, B), u(D).` with `r` 1 tuple, `s` 1,000 tuples (10 distinct A) and `u` 50 tuples joins `u`, then `r` across the cross product (key length 0), then `s` on A: order `[2, 0, 1]`, key lengths `[0, 0, 1]`, cost 50 + 50 + 5,000 = 5,100. The interleaved `[0, 2, 1]` (`r`, `u`, `s`) costs 5,051, but the extension rule forbids it, since a cross product is taken only when no unjoined atom shares a variable with the joined ones and `s` shares A with `r`.
8. **`## Index orders`.** The order only fixes the atoms' sequence; `probe_plan` (`kermit-algos/src/probe_plan.rs`) joins them one by one, each atom's key the variables already bound and its new variables appended to V′ in the variable plan's order, and `plan_indexes_with_join_order` sorts each access's columns by V′, sets each spec's `levels` to its key length (`0` for the driver and for an atom joined across a cross product) and lists the specs and the executed body in join order, `#0` the driver. The variable plan therefore still decides the order of an atom's new variables, and `--optimiser` still changes the binary hash join's plan even under `--join-order cost-based`.
9. **`## CLI`.** The two command lines and the axis:

   ```text
   kermit bench run lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based
   kermit bench run lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based --join-order derived
   ```

   Bench-report axis `join_order: "cost-based"` (or `"derived"`), on hash-index rows only, with a `join order` metadata line; the Criterion group is `{prefix}/{workload}/{query}/cost-based/HashIndex/BinaryHashJoin`, so two runs under one `--name` that differ only in `--join-order` write separate directories whenever the cells themselves are told apart (`{prefix}/{workload}/{query}/` under 64 bytes, Criterion's name limit, which the leading join order survives). The flag is refused unless the sweep has a hash-index cell (#86's rule). Say that the second line reproduces the slow plan, the ablation in one flag.
10. **`## Citations`.** Selinger, Astrahan, Chamberlin, Lorie and Price, "Access Path Selection in a Relational Database Management System", SIGMOD 1979, pp. 23–34, doi:10.1145/582095.582099 (the n-way join as a sequence of two-way joins, dynamic programming over growing subsets, Cartesian products postponed, the equi-join selectivity 1/max of the two columns' distinct counts); say plainly that the paper is not in the thesis repo's `background/` and these points are from memory, to be checked against the PDF before the thesis cites them. Leis et al., "How Good Are Query Optimizers, Really?", PVLDB 9(3), 2015 (`Leis_2015` in the thesis bibliography; `background/markdown/`): §5.4's C_mm (for a hash join |T| + C_mm(T₁) + C_mm(T₂)) and its remark that "even quite simple cost models seem to be sufficient" (§1); §6.3's result that exhaustive dynamic programming beats Quickpick-1000 and GOO despite misestimates. **The Table 2 caveat:** §6.2's Table 2 restricts tree shapes, but Leis follows Garcia-Molina's naming, in which kermit's `BinaryHashJoin` (hash tables on every base relation but one, probed in a pipeline) is *right-deep*, while kermit, Free Join and Ramakrishnan and Gehrke call it left-deep, so Table 2 cannot be cited for this shape without stating the convention. Freitag et al., VLDB 2020, §4: hybrid plans are three independent steps (Umbra's dynamic programme picks the binary join order; Algorithm 4 refines the operator tree; each multi-way join's attribute order is optimised in isolation); this design gives kermit the first and the third as separate components, `JoinOrderOptimiser` and `QueryOptimiser`.
11. **`## Measurements`.** Exactly this, and nothing else: a one-paragraph note that the acceptance probes of spec § Measurement and acceptance (`bench probe lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based`, its `--join-order derived` twin, and `bench probe` on the JOB templates from an existing cache, planning time for template 29) run after the implementation plan, with the sentence "No measurement is recorded yet." The probes fill this section.
12. **`## See also`.** Links to [`derived-join-order.md`](./derived-join-order.md), [`cost-based.md`](./cost-based.md) (the variable-order search whose estimator this shares), [`BinaryHashJoin`](../algorithms/binary-hash-join.md), [`docs/specs/2026-11-17-binary-join-order-design.md`](../specs/2026-11-17-binary-join-order-design.md), [`docs/benchmarks/LSQB.md`](../benchmarks/LSQB.md) (Future work: the `q2` timings), and [`docs/specs/optimization-standard.md`](../specs/optimization-standard.md) in the template's wording (the join order is its own benchmark dimension with its own `join_order` report axis).

- [ ] **Step 3: Run the check to see it pass**

```bash
grep -c 'worked_example_join_orders' docs/optimisers/cost-based-join-order.md
grep -q '5,200' docs/optimisers/cost-based-join-order.md && grep -q '121,200' docs/optimisers/cost-based-join-order.md && grep -q 'every_lsqb_query_fits_the_join_order_budget' docs/optimisers/cost-based-join-order.md && grep -q '^## Measurements' docs/optimisers/cost-based-join-order.md && echo ok
```

Expected: a count of at least `1`, then `ok`.

- [ ] **Step 4: Commit**

```bash
git add -N docs/optimisers/cost-based-join-order.md
git commit -m "docs(optimisers): the cost-based join order page" -- docs/optimisers/cost-based-join-order.md
```

### Task 7.2: `docs/optimisers/derived-join-order.md`

**Files:**
- Create: `docs/optimisers/derived-join-order.md`

- [ ] **Step 1: Run the check to see it fail**

```bash
test -f docs/optimisers/derived-join-order.md && echo present || echo missing
```

Expected: `missing`.

- [ ] **Step 2: Write the page**

From the same template, with the header

```markdown
# Derived Join Order

> **Status:** stable · **CLI:** `--join-order derived` (the default under `--optimiser lexicographic` and `cardinality`) · **Implementation:** [`kermit_algos::optimiser::DerivedJoinOrder`](../../kermit-algos/src/optimiser/join_order/derived.rs)
```

and a one-paragraph summary: today's rule, the join order the binary hash join read off the optimiser's variable order from its first commit, moved out of index planning unchanged and made one `JoinOrderOptimiser` among others; it never sees statistics, so it is the control arm against [`CostBasedJoinOrder`](./cost-based-join-order.md) and the fallback past that search's budget (`derived_order`, called directly by `plan_indexes` and by `CostBasedJoinOrder`'s fallback, so neither needs statistics it does not read). Then:

1. **`## The rule`.** The pseudocode of the old `join_order.rs` module documentation (now the module documentation of `derived.rs`), copied as a `text` block:

   ```text
   bound ← ∅;  order ← []
   while some atom is unjoined:
       u ← the first variable of V not in bound
       a ← among the unjoined atoms containing u, the one with the most
           variables in bound (ties: the earliest in the body)
       join a;  bound ← bound ∪ vars(a)
       join, in body order, every unjoined atom whose variables are all in
           bound (pure filters, probed as soon as their key is complete)
   ```

   With the sentence that a variable order is a sequence of binding events, read left to right, and that the rule reads only the atoms' variables and the plan, never data. `DerivedJoinOrder::join_order` calls `derived_order` and ignores `stats`; it requires tuple counts only (the provided `required_statistics`). The key and V′ computation is not part of the rule: it lives in `kermit-algos/src/probe_plan.rs` and is shared by every join-order optimiser (link [`binary-hash-join.md`](../algorithms/binary-hash-join.md#where-the-join-order-comes-from)).
2. **`## Statistics consumed`.** None (`StatisticsLevel::TupleCounts`, which the catalog holds for every optimiser).
3. **`## Complexity`.** The rule is polynomial in the atoms and the plan's variables and runs once per query in `prepare`, only under `TrieLevels::ProbeKeys`; it is not measurable next to the join. State it in those words and do not give a figure.
4. **`## Worked micro-example`.** LSQB `q2`, the 4-cycle of the cost-based page's worked example, under the variable order P1, P2, Cm, Po: P1 joins atom 0 (`person_knows_person`, which binds P1 and P2); Cm joins `comment_hascreator_person` (atom 1), which has P1 bound, ahead of `comment_replyof_post` (atom 2), which has none; Po then joins atom 2 (Cm bound) over atom 3 (`post_hascreator_person`, P2 bound), a tie on one bound variable that goes to the earlier atom. The order is `[0, 1, 2, 3]`, key lengths `[0, 1, 1, 2]`, V′ = P1, P2, Cm, Po. Give the order, and say that the cost-based page prices it at 121,200 against 5,200 for the search's order.
5. **`## The q2 weakness`.** The spec's account (decision 2), stated as the reason the join order needs a channel of its own: after `person_knows_person` and `post_hascreator_person` are joined, P1, P2 and Po are bound and Cm is the only variable left; both comment atoms carry it with one bound variable each, so the rule's tie-break picks `comment_hascreator_person` (body position 1) under every variable order, and the order that probes `comment_replyof_post` by post is unreachable. Several join orders share one variable order, so a variable-order optimiser cannot encode them; this contradicts the expectation of decision 2 of [`2026-11-02-binary-hash-join-design.md`](../specs/2026-11-02-binary-hash-join-design.md) that "a later binary-join optimiser can be an ordinary `QueryOptimiser` whose variable order encodes its join order". The cost: SF 1 of `q2` took 68 minutes under `--optimiser cost-based` (derived order), against 58 s under `lexicographic` ([`docs/benchmarks/LSQB.md`](../benchmarks/LSQB.md), Future work). Under `--join-order cost-based` the order is chosen with statistics.
6. **`## Index orders`.** One short paragraph: the orders are turned into keys and V′ by `probe_plan`, as the cost-based page's "Index orders" describes; link it.
7. **`## CLI`.** `kermit bench run <bench> -i hash-index -a binary-hash-join --optimiser lexicographic` (derived by default) and `--join-order derived` to force it under `--optimiser cost-based`; axis `join_order: "derived"`; hash-index rows only; every hash-index report written before the axis ran the derived order, which is why kermit-lab back-fills `derived` on old hash-index rows.
8. **`## See also`.** Links to the cost-based page, [`binary-hash-join.md`](../algorithms/binary-hash-join.md), the spec, and `optimization-standard.md` as on the other page.

- [ ] **Step 3: Run the check to see it pass**

```bash
grep -q 'the earliest in the body' docs/optimisers/derived-join-order.md && grep -q '121,200' docs/optimisers/derived-join-order.md && grep -q 'comment_replyof_post' docs/optimisers/derived-join-order.md && echo ok
```

Expected: `ok`.

- [ ] **Step 4: Commit**

```bash
git add -N docs/optimisers/derived-join-order.md
git commit -m "docs(optimisers): the derived join order page" -- docs/optimisers/derived-join-order.md
```

### Task 7.3: `cost-based.md`, `binary-hash-join.md`, `kermit-algos/README.md`, `LSQB.md`

**Files:**
- Modify: `docs/optimisers/cost-based.md`
- Modify: `docs/algorithms/binary-hash-join.md:11,49,103`
- Modify: `kermit-algos/README.md:20-21`
- Modify: `docs/benchmarks/LSQB.md:446-448`

- [ ] **Step 1: Run the check to see it fail**

```bash
grep -c 'src/join_order.rs' kermit-algos/README.md docs/algorithms/binary-hash-join.md docs/benchmarks/LSQB.md
grep -c 'join-order' docs/optimisers/cost-based.md
```

Expected: `kermit-algos/README.md:1`, `docs/algorithms/binary-hash-join.md:2`, `docs/benchmarks/LSQB.md:1` (as `<file>:<count>` lines, since `-c` over several files prefixes them), then `0`.

- [ ] **Step 2: `docs/optimisers/cost-based.md`**

Two edits.

(a) After the paragraph in "Cost function" that ends

```
An empty relation estimates 0. Distinct counts are clamped to at least 1 in
the denominator.
```

add a paragraph:

```markdown
`AtomStats` (the per-access tuple and distinct counts, with `of` and `projection_size`)
and the containment denominator (`containment_divisor`) live in
`kermit-algos/src/optimiser/estimate.rs`, shared with
[`CostBasedJoinOrder`](./cost-based-join-order.md), the join-order search for the binary
hash join, which prices whole joins of atoms rather than projections onto bound
variables. The move changed no plan here: `worked_example_estimates`,
`worked_example_plans`, `the_search_finds_the_cheapest_order` and
`kermit-algos/tests/cost_based_watdiv_plans.rs` pin them.
```

(b) Immediately before the line `## CLI`, add a section:

```markdown
## Pairing with the join order

`CostBasedOptimiser` plans the *variable* order. On the hash-index cell (`-i hash-index
-a binary-hash-join`) the binary hash join also needs a *join order*, chosen by a
`JoinOrderOptimiser`. `QueryOptimiser::default_join_ordering` names the pairing:
`CostBasedOptimiser` overrides it to `JoinOrdering::CostBased`, so under
`--optimiser cost-based` the hash-index cell's join order is searched with statistics
([`CostBasedJoinOrder`](./cost-based-join-order.md)); every other optimiser keeps
`JoinOrdering::Derived` ([`DerivedJoinOrder`](./derived-join-order.md)), so its hash-index cell
does not move. `--join-order derived|cost-based` overrides the pairing on that cell. No trie
cell, and no variable plan of this optimiser, changes.
```

- [ ] **Step 3: `docs/algorithms/binary-hash-join.md`**

Three edits.

Line 11. Replace the last sentence of the paragraph

```
Its join order comes from the optimiser's variable order, not from a binary-join optimiser (see "Where the join order comes from").
```

with

```
Its join order comes from a join-order optimiser (`--join-order`, which follows `--optimiser` when unset; see "Where the join order comes from").
```

Line 49. Replace the whole paragraph starting `**Where the join order comes from.**` (it runs to `... for an atom joined across a cross product.`) with:

```markdown
**Where the join order comes from.** `join_for_each` reads the executed body left to right and derives nothing. The order is chosen once per query, in `kermit::db::prepare`, under `TrieLevels::ProbeKeys` only: the `Planner` asks its [`JoinOrderOptimiser`](../../kermit-algos/src/optimiser/join_order/mod.rs) for a `JoinOrder` (the body atoms' sequence, nothing else) and hands it to [`plan_indexes_with_join_order`](../../kermit-algos/src/index_plan.rs). Two optimisers exist: [`DerivedJoinOrder`](../optimisers/derived-join-order.md), the rule the cell always used, which reads the optimiser's variable order as a sequence of binding events (each variable of the order that is not yet bound joins the unjoined atom containing it with the most variables already bound, ties to the earliest in the body; an atom whose variables are then all bound is probed at once), and [`CostBasedJoinOrder`](../optimisers/cost-based-join-order.md), Selinger's left-deep dynamic programme over estimated intermediate result sizes. `--join-order derived|cost-based` picks one; unset, it follows `--optimiser` (`cost-based` gives `cost-based`, the others `derived`). From the order, [`probe_plan`](../../kermit-algos/src/probe_plan.rs) computes each atom's key (its variables bound by the atoms before it) and the reordered plan `V′`, in which every joined atom's new variables follow its key variables, so an index whose columns follow `V′` has its key first, and `IndexSpec::levels` is the key length: `0` for the driver (the first atom) and for an atom joined across a cross product. No optimiser states a key, so none can state a wrong one.
```

Line 103. Replace

```
- `kermit_algos::plan_indexes` ([`index_plan.rs`](../../kermit-algos/src/index_plan.rs)) and `join_order.rs` ([`join_order.rs`](../../kermit-algos/src/join_order.rs)): the `ProbeKeys` planning that produces the executed query.
```

with

```
- `kermit_algos::plan_indexes` and `plan_indexes_with_join_order` ([`index_plan.rs`](../../kermit-algos/src/index_plan.rs)) and `probe_plan` ([`probe_plan.rs`](../../kermit-algos/src/probe_plan.rs)): the `ProbeKeys` planning that produces the executed query.
- [`cost-based-join-order.md`](../optimisers/cost-based-join-order.md) and [`derived-join-order.md`](../optimisers/derived-join-order.md): the two join-order optimisers.
```

- [ ] **Step 4: `kermit-algos/README.md` and `docs/benchmarks/LSQB.md`**

In `kermit-algos/README.md`, replace the two lines

```
  join_order.rs     turns a variable order into a left-deep join order (private;
                    index_plan.rs uses it under TrieLevels::ProbeKeys)
  optimiser/        planning: QueryOptimiser, QueryPlan, CatalogStats, the policies
```

with

```
  probe_plan.rs     turns a left-deep join order into each atom's probe key and the
                    reordered plan V′ (private; index_plan.rs uses it under
                    TrieLevels::ProbeKeys)
  optimiser/        planning: QueryOptimiser, QueryPlan, CatalogStats, the policies,
                    and join_order/, the JoinOrderOptimiser seam (DerivedJoinOrder,
                    CostBasedJoinOrder) the binary hash join's join order comes from
```

In `docs/benchmarks/LSQB.md`, Future work, replace the path only: in

```
- **The binary hash join on `q2` under `cost-based`.** `join_order`
  (`kermit-algos/src/join_order.rs`) breaks a tie between atoms that could bind the next
```

replace those two lines with

```
- **The binary hash join on `q2` under `cost-based`.** The derived join order
  (`derived_order`, `kermit-algos/src/optimiser/join_order/derived.rs`) breaks a tie between atoms that could bind the next
```

and add, after the paragraph's last sentence (`SF 1 took 68 minutes, against 58 s under `lexicographic`.`), the sentence ` The `JoinOrderOptimiser` seam and `--join-order cost-based` (`docs/optimisers/cost-based-join-order.md`) are this finding's fix; the rest of this entry is the history that motivated it.` Leave every other line of the entry as it is.

- [ ] **Step 5: Run the check to see it pass**

```bash
bash -c '! grep -q "src/join_order.rs" kermit-algos/README.md docs/algorithms/binary-hash-join.md docs/benchmarks/LSQB.md && grep -q "cost-based-join-order" docs/optimisers/cost-based.md docs/algorithms/binary-hash-join.md && grep -q "probe_plan.rs" kermit-algos/README.md && echo ok'
```

Expected: `ok`.

- [ ] **Step 6: Commit**

```bash
git commit -m "docs: the join-order seam in the cost-based, binary-hash-join, README and LSQB pages" -- docs/optimisers/cost-based.md docs/algorithms/binary-hash-join.md kermit-algos/README.md docs/benchmarks/LSQB.md
```

### Task 7.4: `bench-report-schema.md` and decision 2 of the binary hash join design

**Files:**
- Modify: `docs/specs/bench-report-schema.md:63,133,154,354`
- Modify: `docs/specs/2026-11-02-binary-hash-join-design.md:68-77`

- [ ] **Step 1: Run the check to see it fail**

```bash
grep -c 'join_order' docs/specs/bench-report-schema.md
grep -c '2026-11-17-binary-join-order-design' docs/specs/2026-11-02-binary-hash-join-design.md
```

Expected: `0` and `0`.

- [ ] **Step 2: `docs/specs/bench-report-schema.md`**

Four edits.

(a) The `group` row of the `CriterionGroupRef` table (line 63) gives `run/oxford-uniform-s1/triangle/TreeTrie/LeapfrogTriejoin` as its example. After the sentence ending `Don't compute it — resolve as below.` keep everything, and insert, before ` `bench run` refuses a sweep in which two groups would truncate to the same directory.`, the sentence:

```
The hash-index cell's group leads its cell segment with its join order (`join_order` axis), `run/<workload>/<query>/derived/HashIndex/BinaryHashJoin` or `…/cost-based/HashIndex/BinaryHashJoin`, so two runs under one `--name` that differ only in `--join-order` write separate directories whenever the cells themselves are told apart (`run/<workload>/<query>/` under 64 bytes); the value leads because Criterion keeps a group name's first 64 bytes, and at the front it survives that truncation where at the end it would not. Every other cell's group is unchanged. 
```

(b) After the `optimiser` row of the axes table (the line starting `| `optimiser`      | `join`, `run`            | string           | Query optimiser that planned the join's variable ordering.`), add the row:

```
| `join_order`     | `join`, `run`, `probe`   | string           | The join-order optimiser that chose the binary hash join's left-deep order: `"derived"` (today's rule, `DerivedJoinOrder`) or `"cost-based"` (`CostBasedJoinOrder`, Selinger's dynamic programme). The resolved value of `--join-order`, which follows `--optimiser` when unset (`cost-based` gives `"cost-based"`, the others `"derived"`). Present only on rows whose query was prepared under `TrieLevels::ProbeKeys`, that is the `HashIndex` × `BinaryHashJoin` cell's; absent from every other cell's rows, from engine rows and from `bench ds`. The same rows carry a `join order` metadata line beside `optimiser`, and the hash-index Criterion group leads its cell segment with the value. A budget fallback inside `cost-based` is not recorded: the axis says `"cost-based"` either way. kermit-lab back-fills `"derived"` on hash-index join rows written before the axis. |
```

(c) In the paragraph after the axes table that lists an engine row's axes (`An engine row sets `system`, … `optimiser`, `tuples`, `index_rows`, `plan`, …`), do not list `join_order` there; instead append at the end of that paragraph (after `are the run's, as for a kermit cell.`) the sentence: ` An engine row has no `join_order`: it is kermit's join-order axis, and no engine runs the binary hash join.`

(d) In the changelog table, after the row that begins `| 8 (no bump) | 2026-11-03 |` (the fourth kermit cell), add:

```
| 8 (no bump) | 2026-11-17 | The `join_order` axis (`--join-order derived\|cost-based`, which follows `--optimiser` when unset), on the `HashIndex` × `BinaryHashJoin` cell's rows only, and a `join order` metadata line beside `optimiser`. The hash-index cell's Criterion group now leads its cell segment with the join order (`…/{derived\|cost-based}/HashIndex/BinaryHashJoin`); every other cell's group is unchanged, so a hash-index group written before this change has no join-order segment. Additive: no metric changes meaning and no existing key changes type, so `schema_version` stays 8. kermit-lab back-fills `derived` on older hash-index join rows (`SCOPED_JOIN_AXIS_DEFAULTS`). |
```

- [ ] **Step 3: `docs/specs/2026-11-02-binary-hash-join-design.md`**

Decision 2 (lines 68-77) ends

```
   Accepted cost: the binary plan is only as good as a variable order chosen for WCOJ execution. A
   dedicated binary optimiser might choose better orders.
```

Add after it, as a final indented line of the decision:

```
   *Superseded in part (2026-11-17):* [`2026-11-17-binary-join-order-design.md`](2026-11-17-binary-join-order-design.md) adds a `JoinOrderOptimiser` beside `QueryOptimiser`; a variable order cannot encode a join order (LSQB `q2`), so the derived rule above is now one implementation, `DerivedJoinOrder`, and `--join-order cost-based` is the dedicated binary optimiser.
```

This line contains the string `2026-11-17-binary-join-order-design`, which Verify greps for. Change nothing else in the spec.

- [ ] **Step 4: Run the check to see it pass**

```bash
bash -c 'grep -q "join_order" docs/specs/bench-report-schema.md && grep -q "2026-11-17-binary-join-order-design" docs/specs/2026-11-02-binary-hash-join-design.md && grep -c "derived/HashIndex/BinaryHashJoin" docs/specs/bench-report-schema.md'
```

Expected: `1` (or more).

- [ ] **Step 5: Commit**

```bash
git commit -m "docs(specs): the join_order axis, the hash-index group's segment and a pointer from decision 2" -- docs/specs/bench-report-schema.md docs/specs/2026-11-02-binary-hash-join-design.md
```

### Task 7.5: CLAUDE.md

**Files:**
- Modify: `CLAUDE.md:13,51,115-118,219,224-225,241,245,279-288,397,419,433`

- [ ] **Step 1: Run the check to see it fail**

```bash
grep -c 'JoinOrderOptimiser' CLAUDE.md
grep -c 'src/join_order.rs' CLAUDE.md
grep -c 'CostBasedDerivedJoins' CLAUDE.md
```

Expected: `0`, `2` (the Relation bullet of the Key Trait Hierarchy and the index-planning gotcha) and `0`.

- [ ] **Step 2: Edit CLAUDE.md**

Thirteen edits; quote each anchor as it stands.

(a) Build Commands. After the line beginning `cargo run -- bench run triangle -i hash-index -a binary-hash-join  # The binary hash join baseline:` add:

```
cargo run -- bench run triangle -i hash-index -a binary-hash-join --optimiser cost-based --join-order derived  # The binary hash join's join order: --join-order derived|cost-based (hash-index cell only; unset, it follows --optimiser: cost-based gives cost-based, the others derived)
```

(b) Workspace Architecture, the `kermit-algos` entry. Replace

```
                  and `join_order` (private), which `index_plan` calls under
                  TrieLevels::ProbeKeys to turn the variable order into a left-deep join order.
```

with

```
                  and `probe_plan` (private), which `index_plan` calls under
                  TrieLevels::ProbeKeys to turn a left-deep join order into each atom's probe
                  key and the reordered plan V′. The join order itself comes from a
                  `JoinOrderOptimiser` (`optimiser/join_order/`), held by the Planner.
```

(c) Key Trait Hierarchy. In the `QueryOptimiser` bullet, append after `... and an all-constant atom is a check instead.`:

```
 It also names its default join order: the provided `default_join_ordering() -> JoinOrdering` is `Derived`, and `CostBasedOptimiser` overrides it to `CostBased`.
```

(the text starts with a space, to follow the bullet's last sentence).

Replace the first sentence of the `Planner` bullet, `a `QueryOptimiser` alone (`Planner::new(optimiser)`, `kermit-algos/src/optimiser/planner.rs`; `required_statistics()` forwards the optimiser's).`, with:

```
a `QueryOptimiser` and a `JoinOrderOptimiser` (`Planner::new(optimiser)` pairs the optimiser with `optimiser.default_join_ordering().instantiate()`; `Planner::with_join_order(optimiser, join_order)` overrides the pairing; `kermit-algos/src/optimiser/planner.rs`; `required_statistics()` is the larger of the two parts' levels, and `join_order(query, plan, stats)` forwards).
```

Add a new bullet after the `Planner` bullet:

```
- **JoinOrderOptimiser**: chooses the left-deep order in which the binary hash join joins a query's atoms, beside `QueryOptimiser`, which chooses the variable order (`kermit-algos/src/optimiser/join_order/mod.rs`; `docs/optimisers/derived-join-order.md`, `docs/optimisers/cost-based-join-order.md`). `join_order(query, plan, stats) -> JoinOrder` returns the body atoms in join order and nothing else: `kermit-algos/src/probe_plan.rs` derives each atom's key (its variables bound by earlier atoms) and V′ from it, so an optimiser cannot state a wrong key. `JoinOrder::validate` checks that it is a permutation of the body. Implementations, chosen by `--join-order derived|cost-based` (`JoinOrdering`, unset: follows `--optimiser`): `DerivedJoinOrder` (the rule the cell always used, which reads the variable order as binding events; `derived_order`, crate-private) and `CostBasedJoinOrder` (Selinger's left-deep dynamic programme over System R estimates, cost C_out, Cartesian products postponed; a budget of 2¹⁴ reached atom sets or 64 atoms, past which `search` returns `None` and the order is derived, silently in reports and pinned absent from every committed query by `every_committed_query_fits_the_join_order_budget`, `every_job_template_fits_the_join_order_budget` and `every_lsqb_query_fits_the_join_order_budget`). `kermit::db::prepare` asks for a join order under `TrieLevels::ProbeKeys` only, so no other cell changes. The estimate is shared with `CostBasedOptimiser` (`optimiser/estimate.rs`) and computed in log space here.
```

(d) After step 6 and the closing `Do **not** modify other optimisers, algorithms, or index structures during this work (Priorities item 6).` of "Adding a new query optimiser" (before `### Adding an external engine`), add a section:

```markdown
### Adding a join-order optimiser

1. **Module layout.** Create `kermit-algos/src/optimiser/join_order/<name>.rs`. Precedents: `derived.rs` (stats-free, today's rule) and `cost_based.rs` (a budgeted search).
2. **Implement `JoinOrderOptimiser`.** `join_order(query, plan, stats)` returns a `JoinOrder` of the body's atom indices, a permutation (`JoinOrder::validate`). Return only the order: `probe_plan` computes each atom's key and V′, so an optimiser cannot state a wrong key. If it reads more than tuple counts, override `required_statistics()`; `Planner::required_statistics` takes the larger of its two parts' levels, so the `Catalog` gathers it. A search with a bound falls back on `derived_order` and says so in a test, never in a report.
3. **Register the module.** `mod <name>;` and the re-exports in `kermit-algos/src/optimiser/join_order/mod.rs`, `kermit-algos/src/optimiser/mod.rs` and `kermit-algos/src/lib.rs`, and a variant on `JoinOrdering` in `join_order/mod.rs` with its `instantiate()` and `axis_value()` arms (`join_ordering_axis_values_match_clap_value_names` pins the names, so `--join-order` picks it up via `ValueEnum`). A `QueryOptimiser` that should use it by default overrides `default_join_ordering`.
4. **Wire the tests.** Unit tests in the module (a worked example pinned to the doc's, exactness against brute force where it searches, ties, the fallback); a test-only `QueryOptimiser` pairing it, as `CostBasedDerivedJoins` and `LexicographicCostBasedJoins` do in `kermit/tests/join_tests.rs`, with a `define_multiway_join_test_suite!` invocation per hasher alias (`HashIndexSip`, `HashIndexFx`) under `BinaryHashJoin`; `every_join_order_on_the_hash_index_matches_the_oracle` (`kermit/tests/all_orders.rs`, `FixedJoinOrder`) already runs every permutation, so it needs no edit; and, for a search with a budget, a pin that no committed query exceeds it, beside `every_committed_query_fits_the_join_order_budget`.
5. **Write the doc.** Create `docs/optimisers/<name>.md` from `docs/optimisers/TEMPLATE.md` (Priorities item 3).

Do **not** modify other join-order optimisers, the variable-order optimisers or any trie cell during this work (Priorities item 6).
```

(e) Component Reference Docs. After the line `- `docs/optimisers/cost-based.md` — cost-based DP over bound-variable sets (`--optimiser cost-based`).` add:

```
- `docs/optimisers/derived-join-order.md` — the binary hash join's derived join order (`--join-order derived`).
- `docs/optimisers/cost-based-join-order.md` — Selinger's left-deep dynamic programme over estimated intermediate sizes (`--join-order cost-based`).
```

(f) JSON bench reports gotcha. In the list `conventional keys: ... `optimiser`, `query`, ...`, insert `join_order` (hash-index rows only) after `optimiser`: replace ``` `algorithm`, `optimiser`, `query`, ``` with ``` `algorithm`, `optimiser`, `join_order` (on the hash-index cell's rows only: the resolved `--join-order`, `derived` or `cost-based`), `query`, ```.

(g) `bench --name` semantics gotcha. After `... (defaults `run` / `join`; `bench join`'s workload is `adhoc` and its query is the query file's stem), so workload identity stays in `target/criterion/{group}/`.` insert the sentence: ` The hash-index cell's group leads its cell segment with its join order, `{prefix}/{workload}/{query}/{derived|cost-based}/HashIndex/BinaryHashJoin`, so two runs that differ only in `--join-order` need no separate `--name` whenever the cells themselves are told apart (`{prefix}/{workload}/{query}/` under 64 bytes, Criterion's name limit); every other cell's group is unchanged. No group names `--optimiser` directly (the hash-index group names the join order it resolves to), so runs that differ only in `--optimiser` still need their own `--name`.`

(h) Index-planning gotcha. Replace

```
Under `TrieLevels::ProbeKeys` (`HashIndex`) the step also reorders: `kermit-algos/src/join_order.rs` (private, beside `access` and `index_plan`) turns the plan's variable order into a left-deep join order and a reordered plan V′ in which each atom's key variables (those bound by the atoms before it) precede its new ones.
```

with

```
Under `TrieLevels::ProbeKeys` (`HashIndex`) the step also reorders: the planner's `JoinOrderOptimiser` chooses a left-deep join order (`Planner::join_order`, called by `prepare`, which hands it to `plan_indexes_with_join_order`; `plan_indexes` under `ProbeKeys` is that function on `DerivedJoinOrder`'s order), and `kermit-algos/src/probe_plan.rs` (private, beside `access` and `index_plan`) turns it into a reordered plan V′ in which each atom's key variables (those bound by the atoms before it) precede its new ones.
```

(i) Key Trait Hierarchy, the `Relation` bullet. Replace

```
and returns the reordered plan V′ (`kermit-algos/src/join_order.rs`; see the index-planning gotcha).
```

with

```
and returns the reordered plan V′ (`kermit-algos/src/probe_plan.rs`, from the join order the planner's `JoinOrderOptimiser` chooses; see the index-planning gotcha).
```

(j) Testing Patterns, Priorities item 1, the `HashIndex` sentence. Replace

```
For `HashIndex` it is the hasher: `HashIndexSip` and `HashIndexFx`, each through the 16 patterns under `BinaryHashJoin` and the three optimisers.
```

with

```
For `HashIndex` it is the hasher: `HashIndexSip` and `HashIndexFx`, each through the 16 patterns under `BinaryHashJoin` and the three optimisers, and again under the two join-order pairings `CostBasedDerivedJoins` and `LexicographicCostBasedJoins` (test-only optimisers in `kermit/tests/join_tests.rs`, each pairing one optimiser's variable order with the other's join order).
```

(k) Testing Patterns, the `kermit/tests/all_orders.rs` bullet. Replace the sentence `and compares each result with the nested-loop oracle.` (the one that follows `and `HashIndex` under `BinaryHashJoin`)`) with:

```
and compares each result with the nested-loop oracle. `every_join_order_on_the_hash_index_matches_the_oracle` runs the `HashIndex` cell under every join order too: `FixedJoinOrder` (`kermit/tests/common/orders.rs`, a test-only `JoinOrderOptimiser`) forces each permutation of the query's atoms, whatever the variable order, so the cross-product and every-column-probe paths the derived rule never produces are checked against the oracle.
```

(l) Testing Patterns, the `keyed_index_test_suite!` bullet. Two replacements. Replace `and the three optimisers in `kermit/tests/join_tests.rs`, `JoinEntry` has a` with:

```
and the three optimisers in `kermit/tests/join_tests.rs`, and again under the two join-order pairings `CostBasedDerivedJoins` and `LexicographicCostBasedJoins` (test-only optimisers, one invocation per alias each), `JoinEntry` has a
```

and replace `each have a `HashIndex` cell. The keyed family` with:

```
each have a `HashIndex` cell, and `all_orders.rs` also runs every join order on it (`every_join_order_on_the_hash_index_matches_the_oracle`, forced by `FixedJoinOrder`). The keyed family
```

(m) "Adding a new query optimiser", step 2. After the sentence ending `and `prepare` for a filtered access, outside every timed step.` append:

```
 The optimiser also names the binary hash join's default join order: override the provided `default_join_ordering() -> JoinOrdering` (`Derived`; `CostBasedOptimiser` returns `CostBased`) only when its plan should pair with another one. `Planner::new` takes the pairing and `--join-order` overrides it per run; left alone, the hash-index cell's plan under the new optimiser is the derived one, as for `lexicographic` and `cardinality`.
```

(the text starts with a space, to follow the sentence).

- [ ] **Step 3: Run the check to see it pass**

```bash
bash -c 'grep -q "JoinOrderOptimiser" CLAUDE.md && grep -q "probe_plan.rs" CLAUDE.md && grep -q -- "--join-order" CLAUDE.md && ! grep -q "src/join_order.rs" CLAUDE.md && grep -q "CostBasedDerivedJoins" CLAUDE.md && grep -q "FixedJoinOrder" CLAUDE.md && grep -q "default_join_ordering" CLAUDE.md && grep -c "cost-based-join-order" CLAUDE.md'
```

Expected: `1` or more (the Component Reference Docs line and the JoinOrderOptimiser bullet).

- [ ] **Step 4: Commit**

```bash
git commit -m "docs(claude): the JoinOrderOptimiser seam, its recipe and the join_order axis" -- CLAUDE.md
```

### Task 7.6: `ARCHITECTURE.md`

**Files:**
- Modify: `ARCHITECTURE.md:409,415,575-588`

- [ ] **Step 1: Run the check to see it fail**

```bash
grep -c 'JoinOrderOptimiser' ARCHITECTURE.md
grep -c 'src/join_order.rs' ARCHITECTURE.md
```

Expected: `0` and `1`.

- [ ] **Step 2: Edit `ARCHITECTURE.md`**

Four edits.

(a) "Query Planning", the `Planner` parenthesis. Replace `the `Planner` (a `QueryOptimiser` alone; there is no column-order policy)` with `the `Planner` (a `QueryOptimiser` beside a `JoinOrderOptimiser`; there is no column-order policy)`.

(b) At the end of that same paragraph, after `... and `docs/optimisers/lexicographic.md` for what payload last changes.`, append a sentence: ` The binary hash join's join order is chosen separately, by the `Planner`'s `JoinOrderOptimiser`, and only under `TrieLevels::ProbeKeys`: `DerivedJoinOrder` reads it off the variable order, `CostBasedJoinOrder` searches it with the same System R estimates over whole joins of atoms (`--join-order derived|cost-based`, which follows `--optimiser` when unset; `docs/optimisers/cost-based-join-order.md`, `docs/optimisers/derived-join-order.md`).`

(c) "Index planning". Replace the sentences

```
Under `ProbeKeys` (`HashIndex`) the step first calls `join_order` (`kermit-algos/src/join_order.rs`, a private module beside `access` and `index_plan`), which reads the plan's variable order left to right as a sequence of binding events: each unbound variable joins the atom that binds it (the one with the most variables already bound, ties to the earliest in the body), and any atom whose variables are then all bound is probed at once. The result is a left-deep join order and a reordered plan V′ in which every atom's key variables (those bound by the atoms before it) precede its new ones.
```

with

```
Under `ProbeKeys` (`HashIndex`) the step starts from a left-deep join order that `prepare` obtains from the `Planner`'s `JoinOrderOptimiser` and passes to `plan_indexes_with_join_order` (`plan_indexes` under `ProbeKeys` is that function on `DerivedJoinOrder`'s order, which reads the plan's variable order left to right as a sequence of binding events: each unbound variable joins the atom that binds it, the one with the most variables already bound, ties to the earliest in the body, and any atom whose variables are then all bound is probed at once). `probe_plan` (`kermit-algos/src/probe_plan.rs`, a private module beside `access` and `index_plan`) joins the atoms in that order, giving each atom's key (the variables the atoms before it bound) and a reordered plan V′ in which every atom's key variables precede its new ones; the order carries only the atoms' sequence, so an optimiser cannot state a wrong key.
```

Keep the rest of that paragraph (`plan_indexes then sorts each access's columns by V′ ...`) unchanged.

(d) After the "### New Query Optimiser" section's step 5 (`5. **Write the doc** at `docs/optimisers/<name>.md` from the template.`) and before `### New External Engine`, add:

```markdown
### New Join-Order Optimiser

1. Create `kermit-algos/src/optimiser/join_order/<name>.rs` and implement `JoinOrderOptimiser`: `join_order(query, plan, stats)` returns a `JoinOrder`, a permutation of the body's atoms, and nothing else (`probe_plan` computes the keys and V′). Override `required_statistics()` when it reads more than tuple counts.
2. Register the module in `optimiser/join_order/mod.rs`, `optimiser/mod.rs` and `lib.rs`, and add a variant to `JoinOrdering` with its `instantiate()` and `axis_value()` arms (the `--join-order` value). A `QueryOptimiser` that should use it by default overrides `default_join_ordering`.
3. **Wire the tests.** Unit tests in the module, a test-only optimiser pairing it with a `define_multiway_join_test_suite!` invocation per hash-index hasher alias, and, for a search with a budget, a pin that no committed query exceeds it.
4. **Write the doc** at `docs/optimisers/<name>.md` from the template.
```

- [ ] **Step 3: Run the check to see it pass**

```bash
bash -c 'grep -q "JoinOrderOptimiser" ARCHITECTURE.md && ! grep -q "src/join_order.rs" ARCHITECTURE.md && grep -q "probe_plan.rs" ARCHITECTURE.md && echo ok'
```

Expected: `ok`.

- [ ] **Step 4: Commit**

```bash
git commit -m "docs(architecture): the join-order optimiser in the planning paragraphs and recipes" -- ARCHITECTURE.md
```

### Task 7.7: `USAGE.md` and `benchmarking-architecture.md`

**Files:**
- Modify: `USAGE.md:84-99,110-126,170-172,290-300`
- Modify: `docs/specs/benchmarking-architecture.md:112,168,244`

- [ ] **Step 1: Run the check to see it fail**

```bash
grep -c -- '--join-order' USAGE.md docs/specs/benchmarking-architecture.md
```

Expected: `USAGE.md:0` and `docs/specs/benchmarking-architecture.md:0`.

- [ ] **Step 2: `USAGE.md`**

Four edits.

(a) "Pick the index structure", the `hash-index` flags paragraph. After its last sentence

```
axis. `bench ds` has no query, so there a `hash-index` is keyed on every column.
```

append, on the same paragraph:

```
`--join-order derived|cost-based` is the one other flag `hash-index` takes, the binary hash
join's join-order optimiser (see "Pick the query optimiser"); it is refused on every other structure, and under
`-i all -a all` it reaches only the `hash-index` cell.
```

(b) "Pick the query optimiser". After the paragraph ending `[`docs/optimisers/`](docs/optimisers/) for the per-policy docs.` add a paragraph and an example:

````markdown
The binary hash join (`-i hash-index -a binary-hash-join`) has a second choice, the
left-deep order in which it joins the query's atoms, which a variable ordering cannot encode.
`--join-order derived|cost-based` picks it: `derived` reads the join order off the optimiser's
variable order (the rule the cell always used), and `cost-based` searches it with statistics
(Selinger's dynamic programme; see `docs/optimisers/cost-based-join-order.md`). Unset, it follows
`--optimiser`: `cost-based` gives `cost-based`, `lexicographic` and `cardinality` give `derived`.
It applies to the `hash-index` cell only (the flag is refused when the run has none, as the
`--ds-*` flags are) and changes no trie cell.

```sh
kermit bench run lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based
kermit bench run lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based --join-order derived
```
````

(c) "`bench run`", the paragraph about `--optimiser` and its two-command example. After the example's closing fence (the one that follows `kermit bench run triangle -i tree-trie -a leapfrog-triejoin --optimiser cardinality`), add the paragraph:

```markdown
For the `hash-index` cell the report also records `--join-order derived|cost-based` in its
`join_order` axis (unset, it follows `--optimiser`), and the cell's Criterion group leads its
cell segment with it (`{prefix}/{workload}/{query}/{derived|cost-based}/HashIndex/BinaryHashJoin`),
so two runs under one `--name` that differ only in `--join-order` write separate directories.
No group names `--optimiser` directly (the hash-index group names the join order it resolves to),
so runs that differ only in `--optimiser` still need their own `--name`.
```

(d) "Benchmark a join (`bench join`)", the paragraph about `--optimiser`. Replace

```
(useful for verifying correctness alongside the benchmark). `--optimiser
<lexicographic|cardinality|cost-based>` picks the query optimiser (default:
`lexicographic`); the choice lands in the JSON report's `optimiser` axis.
```

with

```
(useful for verifying correctness alongside the benchmark). `--optimiser
<lexicographic|cardinality|cost-based>` picks the query optimiser (default:
`lexicographic`); the choice lands in the JSON report's `optimiser` axis.
`--join-order <derived|cost-based>` picks the binary hash join's join order on a
`hash-index` cell (default: it follows `--optimiser`; the flag is refused when the
run has no such cell) and lands in the report's `join_order` axis.
```

- [ ] **Step 3: `docs/specs/benchmarking-architecture.md`**

Three edits, each putting `--join-order` on one line.

(a) Line 112. Replace

```
`--algorithm`, `--indexstructure`, optional `--optimiser` (query optimiser
planning the variable ordering; defaults to `lexicographic`), optional
```

with

```
`--algorithm`, `--indexstructure`, optional `--optimiser` (query optimiser
planning the variable ordering; defaults to `lexicographic`), optional
`--join-order` (`derived` or `cost-based`: the binary hash join's join order, the hash-index
cell only; unset, it follows `--optimiser`), optional
```

(b) Line 168. Replace

```
enumerate values per run), `--metrics`
```

with

```
enumerate values per run), optional
`--join-order` (as on `bench join`: the hash-index cell only, following `--optimiser` when
unset), `--metrics`
```

(c) Line 244. Replace `` `-i`, `-a`, `--optimiser`, `` with `` `-i`, `-a`, `--optimiser`, `--join-order`, ``.

- [ ] **Step 4: Run the check to see it pass**

```bash
grep -c -- '--join-order' USAGE.md docs/specs/benchmarking-architecture.md
```

Expected: `USAGE.md:` a count of at least `5`, and `docs/specs/benchmarking-architecture.md:3`.

- [ ] **Step 5: Commit**

```bash
git commit -m "docs: --join-order in the usage guide and the benchmarking architecture" -- USAGE.md docs/specs/benchmarking-architecture.md
```

### Task 7.8: `docs/data-structures/hash-index.md`

**Files:**
- Modify: `docs/data-structures/hash-index.md:29,56`

- [ ] **Step 1: Run the check to see it fail**

```bash
grep -c 'derived-join-order' docs/data-structures/hash-index.md
```

Expected: `0`.

- [ ] **Step 2: Edit the page**

Two edits. The micro-example's order is the derived one, not the only one the cell can run.

(a) Line 29. Replace

```
(`0` for the join order's first atom).
```

with

```
(`0` for the join order's first atom; the order itself comes from the planner's `JoinOrderOptimiser`, `--join-order derived|cost-based`, see [`derived-join-order.md`](../optimisers/derived-join-order.md) and [`cost-based-join-order.md`](../optimisers/cost-based-join-order.md)).
```

(b) Line 56. Replace

```
under the variable order `[A, B, C]` has the join order `R, S, T` (Free Join Example 2.2):
```

with

```
under the variable order `[A, B, C]` has the derived join order `R, S, T` (Free Join Example 2.2; the order `--join-order derived` gives, the default under `--optimiser lexicographic` and `cardinality`, see [`derived-join-order.md`](../optimisers/derived-join-order.md); `--join-order cost-based` searches it from statistics instead, see [`cost-based-join-order.md`](../optimisers/cost-based-join-order.md)):
```

- [ ] **Step 3: Run the check to see it pass**

```bash
grep -c 'derived-join-order' docs/data-structures/hash-index.md
```

Expected: `2` (one per edit), and `cost-based-join-order` likewise `2`.

- [ ] **Step 4: Commit, then run the story check**

```bash
git commit -m "docs(data-structures): the hash index's join order is the derived one or the cost-based one" -- docs/data-structures/hash-index.md
bash -c 'test -f docs/optimisers/cost-based-join-order.md && test -f docs/optimisers/derived-join-order.md && grep -q "JoinOrderOptimiser" CLAUDE.md && grep -q "probe_plan.rs" CLAUDE.md && grep -q -- "--join-order" CLAUDE.md && grep -q "join_order" docs/specs/bench-report-schema.md && grep -q "2026-11-17-binary-join-order-design" docs/specs/2026-11-02-binary-hash-join-design.md && grep -q "JoinOrderOptimiser" ARCHITECTURE.md && grep -q -- "--join-order" USAGE.md && grep -q -- "--join-order" docs/specs/benchmarking-architecture.md && ! grep -q "src/join_order.rs" kermit-algos/README.md docs/algorithms/binary-hash-join.md docs/benchmarks/LSQB.md CLAUDE.md ARCHITECTURE.md && grep -q "derived-join-order" docs/data-structures/hash-index.md && echo story-ok'
```

Expected: `story-ok`.
