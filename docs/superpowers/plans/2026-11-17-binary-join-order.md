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
| `kermit-algos/src/optimiser/estimate.rs` (new) | `AtomStats` (`of`, `projection_size`) and `containment_divisor`, moved from `cost_based.rs` | S1 |
| `kermit-algos/src/optimiser/cost_based.rs` | S1: uses `estimate.rs`; `DEFAULT_STATE_BUDGET`'s docstring corrected. S4: `default_join_ordering` override | S1, S4 |
| `kermit-algos/src/optimiser/mod.rs` | S1: `mod estimate;`. S2: `mod join_order;` and its re-exports. S3: re-exports `CostBasedJoinOrder`, `JoinOrdering`. S4: `QueryOptimiser::default_join_ordering` | S1–S4 |
| `kermit-algos/src/probe_plan.rs` (renamed from `join_order.rs`) | `Joiner`, `ProbePlan`, `probe_plan`; the `suite` test module | S2 |
| `kermit-algos/src/optimiser/join_order/mod.rs` (new) | S2: `JoinOrderOptimiser`, `JoinOrder`, `JoinOrderError`. S3: `JoinOrdering` | S2, S3 |
| `kermit-algos/src/optimiser/join_order/derived.rs` (new) | `DerivedJoinOrder`, `derived_order`; the tests moved from `join_order.rs` | S2 |
| `kermit-algos/src/optimiser/join_order/cost_based.rs` (new) | `CostBasedJoinOrder`, its search and unit tests | S3 |
| `kermit-algos/src/index_plan.rs` | `plan_indexes_with_join_order`; `plan_indexes` under `ProbeKeys` over it | S2 |
| `kermit-algos/src/lib.rs` | `mod probe_plan;`; the facade re-exports | S2, S3 |
| `kermit-algos/tests/cost_based_watdiv_plans.rs` | `every_committed_query_fits_the_join_order_budget` | S3 |
| `kermit-algos/src/optimiser/planner.rs` | `Planner`'s join-order part, `with_join_order`, `join_order`, the larger `required_statistics`; unit tests | S4 |
| `kermit/src/db/lifecycle.rs` | The `ProbeKeys` step in `prepare`; unit tests | S4 |
| `kermit/tests/common/orders.rs` | `FixedJoinOrder` | S4 |
| `kermit/tests/join_tests.rs` | `CostBasedDerivedJoins`, `LexicographicCostBasedJoins` and their four suite invocations | S4 |
| `kermit/tests/all_orders.rs` | `every_join_order_on_the_hash_index_matches_the_oracle` | S4 |
| `kermit/src/options.rs` | `PlannerArgs::join_order`, `join_ordering`, `instantiate`; `DsFlag::JoinOrder`; unit tests | S5 |
| `kermit/src/bench/run.rs` | The `join_order` axis and metadata line; `resolve_sweep` sees the flag | S5 |
| `kermit/tests/cli_join_order_choice.rs` (new) | The flag through the binary | S5 |
| `python/kermit-lab/kermit_lab/defaults.py`, `python/kermit-lab/tests/test_defaults.py` | The `derived` back-fill and its tests | S6 |
| `docs/optimisers/cost-based-join-order.md` (new), `docs/optimisers/derived-join-order.md` (new), `docs/optimisers/cost-based.md`, `docs/algorithms/binary-hash-join.md`, `docs/specs/bench-report-schema.md`, `docs/specs/2026-11-02-binary-hash-join-design.md`, `CLAUDE.md`, `ARCHITECTURE.md` | The documentation spec § Documentation lists | S7 |

## Names contract

Names one story defines and a later one uses. The design session wrote these; after it, only `/flow:draft`'s manager edits them.

**Estimator** (`kermit-algos/src/optimiser/estimate.rs`, Story 1; every item `pub(super)`, so visible throughout `optimiser`):

- `pub(super) struct AtomStats { pub(super) tuples: f64, pub(super) distinct: Vec<f64> }` (Story 1), moved unchanged.
- `pub(super) fn of(name: &str, arity: usize, stats: &CatalogStats) -> AtomStats`, an associated function `AtomStats::of` (Story 1), moved unchanged.
- `pub(super) fn projection_size(&self, columns: &[usize]) -> f64`, a method of `AtomStats` (Story 1), moved unchanged.
- `pub(super) fn containment_divisor(distinct_of: &mut [Vec<f64>], met: &[usize]) -> f64` (Story 1): the denominator loop of `CostModel::estimate` (`cost_based.rs:231-239`), extracted verbatim: for each variable in `met`, in that order, sort its counts with `f64::total_cmp` and multiply every count but the smallest, each clamped to at least 1.

**Join-order seam** (`kermit-algos/src/optimiser/join_order/mod.rs`, Story 2; re-exported from `kermit_algos::optimiser` and the crate root):

- `pub trait JoinOrderOptimiser` (Story 2) with `fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder` and the provided `fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::TupleCounts }`.
- `pub struct JoinOrder { atoms: Vec<usize> }` (Story 2), deriving `Clone, Debug, PartialEq, Eq`; `pub fn new(atoms: Vec<usize>) -> JoinOrder`; `pub fn atoms(&self) -> &[usize]`; `pub fn validate(&self, query: &JoinQuery) -> Result<(), JoinOrderError>` (a permutation of the body's atom indices, every index below `query.body.len()` exactly once; checked length first, then range, then repeats).
- `pub enum JoinOrderError { Length { atoms: usize, body: usize }, OutOfRange { atom: usize, body: usize }, Repeated { atom: usize } }` (Story 2), deriving `Clone, Debug, PartialEq, Eq`, with a hand-written `Display` and `impl std::error::Error`, as `PlanError` has: `the join order lists {atoms} atoms for a body of {body}`; `the join order names atom {atom}, but the body has {body}`; `the join order lists atom {atom} twice`.
- `pub struct DerivedJoinOrder` (opaque), a unit struct (Story 2, `kermit-algos/src/optimiser/join_order/derived.rs`), deriving `Clone, Copy, Debug, Default, PartialEq, Eq`; `impl JoinOrderOptimiser` calling `derived_order` and ignoring `stats`.
- `pub(crate) fn derived_order(query: &JoinQuery, plan: &QueryPlan) -> JoinOrder` (Story 2, `derived.rs`): the driver-choice loop of today's `join_order` (`kermit-algos/src/join_order.rs:68-87`), moved, returning only the atoms.
- `pub(crate) struct ProbePlan { pub(crate) atoms: Vec<usize>, pub(crate) key_lens: Vec<usize>, pub(crate) plan: QueryPlan }` (Story 2, `kermit-algos/src/probe_plan.rs`), today's `JoinOrder` of `join_order.rs`, renamed.
- `pub(crate) fn probe_plan(query: &JoinQuery, plan: &QueryPlan, order: &JoinOrder) -> ProbePlan` (Story 2, `probe_plan.rs`): joins `order`'s atoms one by one through `Joiner`, each atom's key the variables already bound, its new variables appended to V′ in `plan`'s order.
- `crate::probe_plan::suite::QUERIES` (Story 2): today's `crate::join_order::suite::QUERIES`, moved.
- `pub fn plan_indexes_with_join_order(accesses: &AccessQuery, plan: &QueryPlan, order: &JoinOrder) -> IndexPlan` (Story 2, `kermit-algos/src/index_plan.rs`, re-exported from the crate root): today's `ProbeKeys` planning, from `order`. On an order `JoinOrder::validate` refuses, it panics with `plan_indexes_with_join_order: {error}`. Under `TrieLevels::ProbeKeys`, `plan_indexes` returns exactly what `plan_indexes_with_join_order` returns for the same accesses and plan on the order `derived_order` gives for them.

**The search** (`kermit-algos/src/optimiser/join_order/cost_based.rs`, Story 3; re-exported from `kermit_algos::optimiser` and the crate root):

- `pub struct CostBasedJoinOrder { pub state_budget: usize }` (Story 3), deriving `Clone, Copy, Debug, PartialEq, Eq`; `pub const DEFAULT_STATE_BUDGET: usize = 1 << 14`; `impl Default` (`state_budget: DEFAULT_STATE_BUDGET`); `impl JoinOrderOptimiser` with `required_statistics` returning `StatisticsLevel::ColumnDistinct`, and `derived_order`'s order past the budget or past 64 atoms.
- `pub enum JoinOrdering { Derived, CostBased }` (Story 3, `join_order/mod.rs`), deriving `Copy, Clone, PartialEq, Eq, Debug, clap::ValueEnum` (value names `derived`, `cost-based`); `pub fn instantiate(self) -> Box<dyn JoinOrderOptimiser>`; `pub fn axis_value(self) -> &'static str` (`derived`, `cost-based`).
- Tests (Story 3): in `cost_based.rs`, `worked_example_join_orders`, `the_search_finds_the_cheapest_join_order`, `a_disconnected_query_joins_each_component_whole`, `ties_go_to_the_smaller_order`, `an_empty_access_estimates_zero`, `past_the_budget_the_order_is_derived`, `a_seventeen_atom_star_falls_back`; in `join_order/mod.rs`, `join_ordering_axis_values_match_clap_value_names`; in `kermit-algos/tests/cost_based_watdiv_plans.rs`, `every_committed_query_fits_the_join_order_budget`.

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
- `DsFlag::JoinOrder` (Story 5): `Display` `--join-order`; `structures()` `&[IndexStructure::HashIndex]`; given only when `--join-order` was passed explicitly. Its refusals are the existing messages with `--join-order` as `{flag}`: `--join-order is only valid with --indexstructure hash-index (or all); got --indexstructure {indexstructure:?}` and `--join-order applies only to hash-index, but --algorithm {algorithm:?} leaves this sweep no hash-index cell; it runs only {cells}. The flag would be silently ignored.` An `--engine`-only run refuses it too (Story 5 proposes the message).
- Report (Story 5, `kermit/src/bench/run.rs`): the axis key `join_order`, its value `PlannerArgs::join_ordering().axis_value()`, inserted only when the row's `Prepared` query was planned under `TrieLevels::ProbeKeys`; the metadata label `join order`, on the same rows only.
- Tests (Story 5): in `kermit/tests/cli_join_order_choice.rs`, `join_order_is_accepted_with_the_hash_index`, `join_order_is_refused_without_a_hash_index_cell`, `join_order_is_refused_when_the_algorithm_leaves_no_hash_index_cell`, `join_order_is_refused_on_an_engine_only_run`, `the_axis_follows_the_optimiser_when_unset`, `the_flag_overrides_the_optimisers_default`, `only_hash_index_rows_carry_the_axis`.

**kermit-lab** (Story 6): the entry `("join_order", "HashIndex"): "derived"` in `SCOPED_AXIS_DEFAULTS` (`python/kermit-lab/kermit_lab/defaults.py`), with a comment that every hash-index report before the axis ran the derived order; tests in `python/kermit-lab/tests/test_defaults.py`, `test_join_order_back_fills_derived_on_hash_index_rows` and `test_join_order_is_not_back_filled_on_other_structures`.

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

  Renames `kermit-algos/src/join_order.rs` to `probe_plan.rs` (its `JoinOrder` becoming `ProbePlan`, its `suite` test module moving with it), and adds `kermit-algos/src/optimiser/join_order/` with `mod.rs` (`JoinOrderOptimiser`, `JoinOrder`, `JoinOrderError`) and `derived.rs` (`DerivedJoinOrder`, `derived_order`, and today's `join_order` tests, moved), exactly as the names contract gives them. `probe_plan` replays an explicit order through `Joiner`, and `index_plan.rs` gains `plan_indexes_with_join_order`, with `plan_indexes` under `ProbeKeys` calling it on `derived_order`'s order, so every output is unchanged: `index_plan.rs`'s six existing tests and the moved `join_order` tests pass as they stand. The facade in `lib.rs` re-exports the new public names. New tests: `JoinOrder::validate` refuses a short order, an out-of-range index and a repeat, each with its contract message; `plan_indexes_with_join_order` under every permutation of every `suite::QUERIES` shape gives specs whose keys lead their columns, whose `levels` are the key lengths, and whose returned plan validates; `derived_order`'s order through `plan_indexes_with_join_order` equals `plan_indexes(…, ProbeKeys)` on every shape and variable order; a non-permutation panics with the `plan_indexes_with_join_order:` prefix. The module docs of `probe_plan.rs` and `derived.rs` split today's `join_order.rs` documentation between them: the rule goes to `derived.rs`, the key and V′ computation stays.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-algos/src/join_order.rs`, `kermit-algos/src/probe_plan.rs`, `kermit-algos/src/optimiser/join_order/mod.rs`, `kermit-algos/src/optimiser/join_order/derived.rs`, `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/index_plan.rs`, `kermit-algos/src/lib.rs`
  - **Interfaces:** exposes `JoinOrderOptimiser`, `JoinOrder`, `JoinOrderError`, `DerivedJoinOrder`, `plan_indexes_with_join_order` (public); `derived_order`, `ProbePlan`, `probe_plan`, `probe_plan::suite` (crate-private); uses nothing from other stories
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos && cargo build -p kermit'`
  - **Review:** deep (index planning decides every key the binary hash join probes on)
  - **Form:** brief (the trait and types are the contract's; the restructure's output is pinned by the existing `join_order` and `index_plan` tests)
  - **Reading:** spec § Decisions 2, 10, § Background: the join order today, § Design: `JoinOrderOptimiser`, `DerivedJoinOrder`, `probe_plan.rs`, Index planning; `kermit-algos/src/join_order.rs`; `kermit-algos/src/index_plan.rs:60-210,500-776`; `kermit-algos/src/optimiser/plan.rs:15-60`; `kermit-algos/src/lib.rs`

- **Story 3** — `CostBasedJoinOrder` and `JoinOrdering`.

  Adds `kermit-algos/src/optimiser/join_order/cost_based.rs` with `CostBasedJoinOrder`, the dynamic programme of spec § Design: `CostBasedJoinOrder` (states as `u64` atom bitmasks; extensions only by atoms sharing a variable with the joined ones unless none does; est(S) the full join of the atoms in S, over `AtomStats` and `containment_divisor`; cost Σ est over prefixes; ties to the lexicographically smaller sequence of body indices; `derived_order` past `state_budget` reached sets or past 64 atoms), and `JoinOrdering` in `join_order/mod.rs`, with the facade re-exports. Tests, by the names contract: `worked_example_join_orders` pins, for a 4-cycle shaped like LSQB `q2` with statistics where `derived_order` probes `comment_hascreator_person` by person, that the search probes `comment_replyof_post` by post, with every prefix's estimate and both orders' costs written out; `the_search_finds_the_cheapest_join_order` compares the search with brute force over every cross-product-free left-deep order on random queries, reusing `cost_based.rs`'s `random_case` and `Lcg` generator (make them `pub(super)` or move them to a shared test module rather than copy them); `a_disconnected_query_joins_each_component_whole` (the next component's first atom has key length 0 through `probe_plan`); `ties_go_to_the_smaller_order`; `an_empty_access_estimates_zero`; `past_the_budget_the_order_is_derived` (budget 1, and 65 atoms); `a_seventeen_atom_star_falls_back` (65,552 sets); `join_ordering_axis_values_match_clap_value_names`; and `every_committed_query_fits_the_join_order_budget` over the committed YAMLs, beside `every_committed_query_fits_the_budget`.

  - **Developer:** intermediate-dev
  - **Files:** `kermit-algos/src/optimiser/join_order/cost_based.rs`, `kermit-algos/src/optimiser/join_order/mod.rs`, `kermit-algos/src/optimiser/cost_based.rs`, `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/lib.rs`, `kermit-algos/tests/cost_based_watdiv_plans.rs`
  - **Interfaces:** exposes `CostBasedJoinOrder`, `CostBasedJoinOrder::DEFAULT_STATE_BUDGET`, `JoinOrdering` (`instantiate`, `axis_value`); uses `AtomStats`, `containment_divisor` (S1), `JoinOrderOptimiser`, `JoinOrder`, `derived_order`, `probe_plan` (S2)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos --lib optimiser && cargo test -p kermit-algos --test cost_based_watdiv_plans'`
  - **Review:** deep (an exhaustive search with a budget; its exactness is checked against brute force)
  - **Form:** full (invented search logic with a bound, and the estimate every hash-index plan rests on)
  - **Reading:** spec § Decisions 7–9, § Design: `CostBasedJoinOrder`, § Testing; `kermit-algos/src/optimiser/cost_based.rs:68-90,244-313,690-900`; `kermit-algos/tests/cost_based_watdiv_plans.rs:1-60,200-240`; `docs/optimisers/cost-based.md` § Search

- **Story 4** — Pairing, the planner and `prepare`.

  Adds `QueryOptimiser::default_join_ordering` (with `CostBasedOptimiser`'s override), `Planner`'s join-order part with `with_join_order`, `join_order` and the larger `required_statistics`, and `prepare`'s `ProbeKeys` step (spec § Design: `prepare`), exactly as the names contract gives them. No other `QueryOptimiser` implementation and no `Planner::new` call site changes. Tests, by the names contract: the planner pairs `CostBasedOptimiser` with `CostBasedJoinOrder` and `LexicographicOptimiser` with `DerivedJoinOrder` (observed through `required_statistics` and the order each plans on a query where the two differ), `with_join_order` overrides, and `required_statistics` is the larger level; in `lifecycle.rs`, under `ProbeKeys` with `cost-based` the executed body follows `CostBasedJoinOrder`'s order, `with_join_order(…, DerivedJoinOrder)` gives the derived order, and under `All` and `JoinKeys` a spy `JoinOrderOptimiser` records no call; `FixedJoinOrder`, and `every_join_order_on_the_hash_index_matches_the_oracle` in `all_orders.rs`, forcing every permutation of every shape's atoms on `HashIndex` under `BinaryHashJoin` against the nested-loop oracle; the two test-only optimisers and their four `define_multiway_join_test_suite!` invocations in `join_tests.rs`, beside the existing hash-index block. `lubm_mini_oracle.rs` and `lubm_cardinalities.rs` need no edit (spec § Testing).

  - **Developer:** intermediate-dev
  - **Files:** `kermit-algos/src/optimiser/mod.rs`, `kermit-algos/src/optimiser/cost_based.rs`, `kermit-algos/src/optimiser/planner.rs`, `kermit/src/db/lifecycle.rs`, `kermit/tests/common/orders.rs`, `kermit/tests/join_tests.rs`, `kermit/tests/all_orders.rs`
  - **Interfaces:** exposes `QueryOptimiser::default_join_ordering`, `Planner::with_join_order`, `Planner::join_order`; uses `JoinOrderOptimiser`, `JoinOrder`, `DerivedJoinOrder`, `plan_indexes_with_join_order` (S2), `CostBasedJoinOrder`, `JoinOrdering` (S3)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit-algos --lib optimiser && cargo test -p kermit --lib db && cargo test -p kermit --test join_tests --test all_orders --test lubm_mini_oracle'`
  - **Review:** deep (the pairing decides which planner every `Planner::new` site gets; a wrong default silently tests the old path)
  - **Form:** brief (a provided method, a struct field and one match in `prepare`; the tests carry the weight)
  - **Reading:** spec § Decisions 3, 5, 6, § Design: `QueryOptimiser` and `Planner`, `prepare`, § Testing; `kermit-algos/src/optimiser/mod.rs:37-60`; `kermit-algos/src/optimiser/planner.rs`; `kermit/src/db/lifecycle.rs:150-220,760-930`; `kermit/tests/common/orders.rs`; `kermit/tests/common/utils.rs:120-240`; `kermit/tests/join_tests.rs:910-930`; `kermit/tests/all_orders.rs:430-480`

- **Story 5** — The flag, its validation and the axis.

  Adds `--join-order` to `PlannerArgs`, `PlannerArgs::join_ordering`, `instantiate` over `with_join_order`, `DsFlag::JoinOrder` with its row in `DsFlag::structures`, the `join_order` axis and the `join order` metadata line in `kermit/src/bench/run.rs`, exactly as the names contract gives them; `resolve_sweep` sees the flag as it sees the `--ds-*` flags (#86). The flag is "given" only when passed explicitly, so a run that leaves it unset never errors. Unit tests in `options.rs` beside the existing `is only valid with --indexstructure` tests; `kermit/tests/cli_join_order_choice.rs` with the names contract's tests, modelled on `kermit/tests/cli_optimiser_choice.rs` and `kermit/tests/cli_bench_run_ds_flag_reach.rs`: accepted with `-i hash-index -a binary-hash-join`; refused with `-i tree-trie`, under `-i all -a leapfrog-triejoin`, and on an `--engine`-only run; under `--optimiser cost-based` with the flag unset the hash-index row's `join_order` is `cost-based`, under `lexicographic` `derived`, and an explicit flag wins; under `-i all -a all` only the hash-index rows carry the axis. Runs `triangle` only (no generator, no network).

  - **Developer:** intermediate-dev
  - **Files:** `kermit/src/options.rs`, `kermit/src/bench/run.rs`, `kermit/tests/cli_join_order_choice.rs`
  - **Interfaces:** exposes `--join-order`, `PlannerArgs::join_ordering`, `DsFlag::JoinOrder`, the `join_order` report axis; uses `JoinOrdering` (S3), `QueryOptimiser::default_join_ordering`, `Planner::with_join_order` (S4)
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cargo test -p kermit --bin kermit -- options bench::run && cargo test -p kermit --test cli_join_order_choice --test cli_optimiser_choice --test cli_bench_run_ds_flag_reach'`
  - **Review:** deep (a report must not name a join order that did not run, #56)
  - **Form:** brief (a flag, a table row and an axis, over existing validation and report paths)
  - **Reading:** spec § Decisions 5, 11, § CLI, reports and kermit-lab; `kermit/src/options.rs:20-125,220-245`; `kermit/src/bench/run.rs:600-660,830-875`; `kermit/tests/cli_optimiser_choice.rs`; `kermit/tests/cli_bench_run_ds_flag_reach.rs`

- **Story 6** — kermit-lab's back-fill.

  Adds `("join_order", "HashIndex"): "derived"` to `SCOPED_AXIS_DEFAULTS` in `python/kermit-lab/kermit_lab/defaults.py`, with its comment, and the two tests of the names contract in `python/kermit-lab/tests/test_defaults.py`: a frame of hash-index rows without the axis gets `derived`; a TreeTrie, ColumnTrie or HashTrie row, and an engine row, stay without it. No `AXIS_PHASES` entry (spec § CLI, reports and kermit-lab) and no `SCHEMA_VERSION` change.

  - **Developer:** junior-dev
  - **Files:** `python/kermit-lab/kermit_lab/defaults.py`, `python/kermit-lab/tests/test_defaults.py`
  - **Interfaces:** none; reads the `join_order` axis name and its `derived` value from the names contract
  - **Verify:** `direnv exec . env CARGO_INCREMENTAL=0 bash -c 'cd python/kermit-lab && uv run --locked --group test pytest -q tests/test_defaults.py'`
  - **Review:** light (one table entry and its tests)
  - **Form:** brief (one registry entry over the existing back-fill)
  - **Reading:** spec § CLI, reports and kermit-lab; `python/kermit-lab/kermit_lab/defaults.py:1-160`; `python/kermit-lab/tests/test_defaults.py`

- **Story 7** — Documentation.

  Writes `docs/optimisers/cost-based-join-order.md` and `docs/optimisers/derived-join-order.md` from `docs/optimisers/TEMPLATE.md`. The cost-based page covers the plan space, C_out and why it is the join's work, the estimate and how it differs from the variable search's, the search, the budget with the reached-set counts of spec § Premises, the worked example as `worked_example_join_orders` pins it, the citations (Selinger 1979, Leis et al. 2015 §5.4 and §6.3, and the Table 2 naming caveat), and an empty "Measurements" section that the acceptance probes fill after the plan. The derived page covers today's rule and its `q2` weakness. Updates every other site spec § Documentation lists: `docs/optimisers/cost-based.md` (the pairing, the shared estimator), `docs/algorithms/binary-hash-join.md` ("Where the join order comes from" and its line 11), `docs/specs/bench-report-schema.md` (the axis), decision 2 of `docs/specs/2026-11-02-binary-hash-join-design.md` (a one-line note pointing at the new spec), CLAUDE.md (the Key Trait Hierarchy's `QueryOptimiser` and `Planner` entries and a `JoinOrderOptimiser` entry, the index-planning gotcha's `join_order.rs`, a short "Adding a join-order optimiser" recipe after "Adding a new query optimiser", a Build Commands example with `--join-order`, the bench-report gotcha's axes, the Component Reference Docs list), and `ARCHITECTURE.md`'s planning paragraphs.

  - **Developer:** junior-dev
  - **Files:** `docs/optimisers/cost-based-join-order.md`, `docs/optimisers/derived-join-order.md`, `docs/optimisers/cost-based.md`, `docs/algorithms/binary-hash-join.md`, `docs/specs/bench-report-schema.md`, `docs/specs/2026-11-02-binary-hash-join-design.md`, `CLAUDE.md`, `ARCHITECTURE.md`
  - **Interfaces:** none; cites the names contract's types, flag, axis and test names
  - **Verify:** `bash -c 'test -f docs/optimisers/cost-based-join-order.md && test -f docs/optimisers/derived-join-order.md && grep -q "JoinOrderOptimiser" CLAUDE.md && grep -q "probe_plan.rs" CLAUDE.md && grep -q -- "--join-order" CLAUDE.md && grep -q "join_order" docs/specs/bench-report-schema.md && grep -q "2026-11-17-binary-join-order-design" docs/specs/2026-11-02-binary-hash-join-design.md && grep -q "JoinOrderOptimiser" ARCHITECTURE.md'`
  - **Review:** light (prose only; no code)
  - **Form:** brief (documentation of what Stories 2–6 built)
  - **Drafts after:** Story 2, Story 3, Story 4, Story 5, Story 6
  - **Reading:** spec § Summary, § Decisions, § Design: `CostBasedJoinOrder`, § Premises, § Documentation; `docs/optimisers/TEMPLATE.md`; `docs/optimisers/cost-based.md`; `docs/algorithms/binary-hash-join.md:1-60`; `ARCHITECTURE.md:405-416`; `docs/specs/2026-11-02-binary-hash-join-design.md:60-80`

<!-- plan_join: the stories below are generated from the drafts; edit the drafts, then re-join -->
