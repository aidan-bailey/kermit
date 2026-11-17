# A Join-Order Optimiser for the Binary Hash Join

**Date:** 2026-11-17
**Status:** Design approved in conversation: decision by decision, then section by section
(2026-11-17).
**Scope:** A second kind of optimiser, `JoinOrderOptimiser`, which chooses the left-deep join order
the binary hash join executes, beside `QueryOptimiser`, which chooses the variable order. Two
implementations: `DerivedJoinOrder` (today's rule, moved out of index planning unchanged) and
`CostBasedJoinOrder` (Selinger's dynamic programme over left-deep orders, minimising the estimated
intermediate result sizes). A new flag `--join-order derived|cost-based` picks one; left unset, it
follows `--optimiser` (`cost-based` gives `cost-based`, the others `derived`). A `join_order` report
axis on hash-index rows. No trie cell, no engine, no variable-order optimiser's plan and no metric
changes; the report schema stays at v8.
**Related:**
- Selinger, Astrahan, Chamberlin, Lorie and Price, "Access Path Selection in a Relational Database
  Management System", SIGMOD 1979, pp. 23–34, doi:10.1145/582095.582099 (checked against Crossref,
  2026-11-17). An n-way join as a sequence of two-way joins, each adding one relation; dynamic
  programming over growing subsets; join orders needing a Cartesian product postponed as late as
  possible; the equi-join selectivity 1/max of the two columns' distinct counts. The paper is not in
  the thesis repo's `background/`; these points are from memory and must be checked against the PDF
  before the thesis cites them.
- Leis et al., "How Good Are Query Optimizers, Really?", PVLDB 9(3), 2015 (`Leis_2015` in the thesis
  bibliography; `background/markdown/` holds it):
  - §5.4: the cost function C_mm counts "the number of tuples that pass through each operator";
    for a hash join it is |T| + C_mm(T₁) + C_mm(T₂). §1: "even quite simple cost models seem to be
    sufficient".
  - §6.3: exhaustive dynamic programming beats Quickpick-1000 and GOO despite misestimates.
  - §6.2, Table 2: tree-shape restrictions. Leis follows Garcia-Molina's naming, in which
    kermit's `BinaryHashJoin` (hash tables on every base relation but one, probed in a pipeline) is
    *right-deep*; kermit, Free Join and Ramakrishnan and Gehrke call it left-deep. Table 2 cannot be
    cited for this shape without stating the convention (see "Out of scope").
- Freitag et al., VLDB 2020, §4: hybrid plans are built from three independent steps. Umbra's
  dynamic programme picks the binary join order; Algorithm 4 refines "an optimized operator tree";
  each multi-way join's attribute order "is optimized in isolation", a step "entirely independent of
  both the actual join implementation … and the join tree refinement algorithm". This design
  gives kermit the first and the third as separate components.
- `docs/specs/2026-11-02-binary-hash-join-design.md`, decision 2, which derived the join order from
  the variable order and expected that "a later binary-join optimiser can be an ordinary
  `QueryOptimiser` whose variable order encodes its join order". Decision 2 below shows it cannot.
- `docs/optimisers/cost-based.md`, the variable-order search whose estimator this design shares.
- `docs/benchmarks/LSQB.md`, Future work: the binary hash join on `q2` under `cost-based` took 68
  minutes at SF 1, against 58 s under `lexicographic`.
- #110 (hybrid plans; option (a)) and its parent #105 (paper convergence). A hybrid planner would
  consume this design's join order. #110 stays open.
- #99, the next sweep, whose hash-index cell runs under `cost-based`.

## Summary

The binary hash join is the thesis's baseline for what worst-case optimal joins buy. Its join order
today is read off the variable order `cost-based` chose for Leapfrog Triejoin, by a rule that never
sees statistics: each variable of the plan, in turn, joins the unjoined atom carrying it with the
most bound variables, ties to the earliest in the body (`kermit-algos/src/join_order.rs:79`). On
LSQB `q2` that tie probes the comment atom by person instead of by post, and the query runs 70
times slower than under `lexicographic`. A baseline run on a plan chosen for another algorithm
overstates the gap it measures.

- **A binary-join optimiser.** `CostBasedJoinOrder` searches every left-deep order without a
  Cartesian product (one is allowed only when the join graph is disconnected) by dynamic programming
  over sets of atoms, and minimises C_out, the sum of the estimated intermediate result sizes. The
  estimate is System R's, from the tuple and per-column distinct counts `cost-based` already reads.
- **Its own component.** `JoinOrderOptimiser` is a trait beside `QueryOptimiser`, one per plan
  space, as Freitag's planner separates the binary order from the attribute order. Today's rule
  becomes `DerivedJoinOrder`, an implementation like any other.
- **Selection.** `--join-order derived|cost-based`; unset, it follows `--optimiser` through
  `QueryOptimiser::default_join_ordering`, so `lexicographic` and `cardinality` keep today's order
  and `cost-based` gets the search.
- **One new step in `prepare`.** Under `TrieLevels::ProbeKeys` only, `prepare` asks the planner for
  a join order and hands it to index planning, which derives each atom's key length and the reordered
  plan V′ as it does today. `BinaryHashJoin`, the index specs' shape and every other policy are
  unchanged.

## Decisions

1. **Plan the binary join for itself (option C).** A left-deep dynamic programme with a C_out cost.
   Rejected:
   - keeping the derived order (option A): the baseline's plan is chosen for a different algorithm,
     the first thing a reviewer would attack, and `q2`-shaped blow-ups enter the sweep;
   - a statistics-aware tie-break in the derived rule (option B): still greedy and still tied to the
     variable order (the driver is always an atom of the plan's first variable), and not a published
     algorithm the thesis can cite.
2. **A variable order cannot encode a join order.** The binary hash join design's expected route
   fails on LSQB `q2`:

   ```
   Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1),
                        comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).
   ```

   After `person_knows_person` and `post_hascreator_person`, `P1`, `P2` and `Po` are bound and `Cm`
   is the only variable left. Both comment atoms carry it with one bound variable each, so the
   derived rule's tie-break picks `comment_hascreator_person` (body position 1) under every variable
   order, and the order that probes `comment_replyof_post` by post is unreachable. Several join
   orders share one variable order, so the join order needs a channel of its own.
3. **Only `cost-based` uses the search by default (scope (a)).** `lexicographic` and `cardinality`
   keep the derived order, so their hash-index cells do not move (CLAUDE.md, Priorities item 6), and
   `--optimiser` still changes the binary hash join's plan. Rejected, (b): every optimiser always
   using the search. `--optimiser` would stop affecting the cell, and every optimiser would have to
   gather distinct counts under `ProbeKeys`.
4. **One trait per plan space (option 3).** `JoinOrderOptimiser` beside `QueryOptimiser`. Reasons:
   Freitag's planner is a pipeline of independent steps, and #110(a)'s refinement would consume a
   binary join order; today's rule becomes a named, documented component; the derived-against-search
   ablation is one flag. Rejected:
   - an optional `join_order` method on `QueryOptimiser` (option 1): cheaper now, but every further
     plan space adds another optional method most optimisers ignore;
   - a `join_order` field on `QueryPlan` (option 2): `plan()` does not know the trie-level policy,
     so the field would ride into every family's `ExecutedQuery` and `plan` axis, and 50
     `QueryPlan { … }` literals change. The binary hash join design rejected it too.
5. **`--join-order` follows `--optimiser` when unset.** Rejected:
   - unset meaning `derived`: an ad-hoc `--optimiser cost-based` run on the hash-index cell would
     quietly get the weak plan, and every sweep step would have to pass the flag;
   - a fixed pairing with no flag: a hidden second dimension, no ablation without a code change, and
     reports that show the join order only through `plan`.
6. **The pairing lives on the optimiser.** `QueryOptimiser::default_join_ordering`, provided as
   `Derived` and overridden by `CostBasedOptimiser`, is read by `Planner::new`. 31 of the 38
   `Planner::new` sites pass a concrete optimiser rather than `Optimiser::instantiate()`; with the
   pairing on the optimiser, each gets the right join order with no edit, and a test that builds
   `CostBasedOptimiser` directly cannot silently test the derived path. Rejected: `Planner::new`
   taking both (38 sites churn for no gain), and a mapping in the `Optimiser` enum (the 31 direct
   sites would bypass it).
7. **C_out with unit weights.** The cost of an order is Σⱼ est(Sⱼ) over its prefixes, Leis's C_mm
   for this shape. It is the join's real work up to a constant factor: atom j is probed once per
   partial result of step j−1, so the work is 2·Σⱼ₌₁ⁿ⁻¹ Pⱼ + Pₙ, and Pₙ, the output, is the same for
   every order. No probe-against-match weights: no measurement supports a ratio.
8. **Left-deep, Cartesian products postponed.** `BinaryHashJoin` executes only left-deep orders. A
   Cartesian product is allowed only when no unjoined atom shares a variable with the joined ones,
   Selinger's rule; Leis et al. report that ignoring cross products costs negligible performance.
9. **A budget with a silent fallback.** `state_budget` defaults to 2¹⁴ = 16,384 reached sets, the
   variable search's default. Past it, or past 64 atoms, the order is `DerivedJoinOrder`'s. The
   variable search falls back to `cardinality` the same way and records nothing; this design keeps
   that precedent, documents the gap, and pins that no committed query reaches it.
   *Answered in drafting (owner, 2026-11-17):* reports stay silent, but the fallback is visible to
   tests: `CostBasedJoinOrder::search` returns `None` past the budget or past 64 atoms, and
   `join_order` falls back on `None`. The pins cover every committed YAML that lists its queries
   (`kermit-algos/tests/cost_based_watdiv_plans.rs`), JOB's 33 templates
   (`kermit/tests/job_translate.rs`, over its pinned query files) and LSQB's four rules
   (`kermit/tests/lsqb_generate.rs`, over the vendored example), since JOB and LSQB are committed
   as `generator:` blocks without query text.
10. **`JoinOrder` carries only the atom order.** Each atom's key (its variables bound by earlier
    atoms) and V′ follow from the order mechanically, so index planning keeps computing them and no
    optimiser can state a wrong key. Within an atom, new variables are listed in the variable plan's
    order, exactly as today.
11. **The axis comes from the prepared query.** `join_order` appears on a row only when its query was
    prepared under `ProbeKeys`, holding the planner's resolved join ordering. No schema bump: the
    axis is additive and no metric changes meaning (#116's `ds_layout_levels` precedent).
12. **One estimator, moved without change.** `AtomStats` and the System R estimate move out of
    `cost_based.rs` into a shared module. The move must leave every `cost-based` variable plan as it
    is; the existing plan-pinning tests are the check.

## Background: the join order today

`kermit::db::prepare` (`kermit/src/db/lifecycle.rs:161`) validates, rewrites placeholders, extracts
accesses, gathers per-access statistics, plans the variable order and names the indexes:

```rust
let stats = CatalogStats::for_query(&access_query.query, |id| access_stats.get(id).cloned());
let ordering = planner.plan(&access_query.query, &stats);
let IndexPlan { query: executed, indexes } = plan_indexes(&access_query, &ordering, levels);
```

Under `TrieLevels::ProbeKeys`, `plan_indexes` (`kermit-algos/src/index_plan.rs:104`) calls
`join_order(query, plan)` (`kermit-algos/src/join_order.rs:55`), which picks each next atom from the
plan's next unbound variable, joins every fully bound atom at once as a filter, and returns the atoms
in join order, each atom's key length and V′. `plan_indexes` sorts each access's columns by V′, sets
each spec's `levels` to its key length, and lists the specs and the executed body in join order (`#0`
the driver). `BinaryHashJoin` reads the body left to right. `prepare` holds the statistics when it
calls `plan_indexes`, but `plan_indexes` never receives them.

## Design

### `JoinOrderOptimiser` (`kermit-algos/src/optimiser/join_order/mod.rs`, new)

```rust
/// Chooses the left-deep order in which a binary join joins a query's atoms.
pub trait JoinOrderOptimiser {
    /// A left-deep order of `query`'s body atoms (the access query, as
    /// `QueryOptimiser::plan` receives it), given its variable order `plan`.
    fn join_order(&self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats) -> JoinOrder;

    /// The statistics `join_order` reads.
    fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::TupleCounts }
}

/// Body atoms (indices into `query.body`) in join order.
pub struct JoinOrder { atoms: Vec<usize> }      // new(atoms), atoms(), validate(&JoinQuery)

/// The available join-order optimisers (`--join-order`).
#[derive(Copy, Clone, PartialEq, Eq, Debug, ValueEnum)]
pub enum JoinOrdering { Derived, CostBased }     // instantiate(), axis_value()
```

- `JoinOrder::validate(&self, query) -> Result<(), JoinOrderError>` checks that the order is a
  permutation of `0..query.body.len()`, as `QueryPlan::validate` checks a variable order.
- `JoinOrdering::axis_value()` gives `derived` and `cost-based`; a guard test pins it to clap's value
  names, as `axis_values_match_clap_value_names` does for `Optimiser`.
- The facade (`kermit-algos/src/lib.rs`) re-exports `JoinOrderOptimiser`, `JoinOrder`,
  `JoinOrderError`, `JoinOrdering`, `DerivedJoinOrder` and `CostBasedJoinOrder`, and
  `plan_indexes_with_join_order`.

### `DerivedJoinOrder` (`kermit-algos/src/optimiser/join_order/derived.rs`, new)

Today's rule: the driver-choice loop of `join_order.rs`, moved verbatim into a crate-private
`derived_order(query, plan) -> JoinOrder`, which tracks bound variables with `probe_plan.rs`'s
`Joiner` as it does today and returns only the atoms. `DerivedJoinOrder::join_order` calls it and
ignores `stats`; it requires tuple counts only. `plan_indexes` and `CostBasedJoinOrder`'s fallback
call `derived_order` directly, so neither needs statistics it does not read. Its unit tests move
with it.

### `CostBasedJoinOrder` (`kermit-algos/src/optimiser/join_order/cost_based.rs`, new)

```rust
pub struct CostBasedJoinOrder { pub state_budget: usize }   // default: 2¹⁴
```

`required_statistics()` is `ColumnDistinct`.

- **States** are `u64` bitmasks of joined atoms. From ∅ any atom extends; from S, an atom not in S
  that shares a variable with the atoms in S (one whose variables are all bound joins as a filter);
  when none does, any atom not in S.
- **est(S)**, the size of the full join of the atoms in S: the product of their tuple counts,
  divided, for each variable, by the distinct counts of every column it occupies within S except the
  smallest. For a pair this is Selinger's 1/max(d₁, d₂). Atoms outside S do not count. An empty
  access gives 0; distinct counts are clamped to at least 1 in the denominator; missing statistics
  are "assume large", as `AtomStats::of` treats them. *Answered in drafting (owner, 2026-11-17):*
  est(S) is computed in log space, ln est(S) = Σ ln tᵢ − ln divisor, then `exp`, through a log-form
  twin of `containment_divisor` in `estimate.rs`, because the product of whole relation sizes
  overflows `f64` on large queries (45 atoms of 10⁷ rows) and every large prefix would then cost the
  same. The model is unchanged, and the variable search keeps its linear form.
- **Search:** a forward dynamic programme, layer k holding every reached k-atom set with its cheapest
  order and cost Σ est over its prefixes. est(S) depends only on S, so the search is exact for the
  model. est(S) is computed once per set. Ties go to the lexicographically smaller sequence of body
  indices.
- **Fallback:** past `state_budget` reached sets, or past 64 atoms, `derived_order(query, plan)`;
  `search` returns `None` there (decision 9).
- **Complexity:** O(states × (n + n·a)) for n atoms of arity at most a. Across the 149,107 committed
  and pilot queries the most reached sets is 13,248 (JOB template 29, 17 atoms); WatDiv reaches at
  most 2,310, JOB template 28 2,032, LSQB 284 (`q3`).

### The shared estimator (`kermit-algos/src/optimiser/estimate.rs`, new)

`AtomStats` (`of`, `projection_size`) and the containment denominator, moved from `cost_based.rs`
and used by `CostBasedOptimiser` and `CostBasedJoinOrder`. Visibility `pub(super)`. The move changes
no plan. In passing, `DEFAULT_STATE_BUDGET`'s docstring (`cost_based.rs:52`), which still counts
variables rather than join keys (pre-#116), is corrected.

### `QueryOptimiser` and `Planner` (`kermit-algos/src/optimiser/{mod,planner}.rs`)

- `QueryOptimiser` gains `fn default_join_ordering(&self) -> JoinOrdering { JoinOrdering::Derived }`;
  `CostBasedOptimiser` returns `CostBased`. No other optimiser, test optimiser or spy changes.
- `Planner` holds `optimiser: Box<dyn QueryOptimiser>` and `join_order: Box<dyn JoinOrderOptimiser>`:
  - `Planner::new(optimiser)` instantiates `optimiser.default_join_ordering()`;
  - `Planner::with_join_order(optimiser, join_order: Box<dyn JoinOrderOptimiser>)` overrides it;
  - `Planner::join_order(query, plan, stats)` forwards;
  - `Planner::required_statistics()` is the larger of the two parts' levels.

### `probe_plan.rs` (renamed from `kermit-algos/src/join_order.rs`)

Keeps `Joiner` and the crate-private result, renamed `ProbePlan { atoms, key_lens, plan }`, computed
by `probe_plan(query, plan, &JoinOrder)`: join each atom in order, its key the variables already
bound, its new variables appended to V′ in `plan`'s order. The module documentation keeps the rule's
description for the derived order and points at `DerivedJoinOrder`. The `suite` test module (the 16
patterns) stays here, shared with `index_plan`'s tests.

### Index planning (`kermit-algos/src/index_plan.rs`)

- New `pub fn plan_indexes_with_join_order(accesses: &AccessQuery, plan: &QueryPlan, order:
  &JoinOrder) -> IndexPlan`: the `ProbeKeys` planning of today, from `order`. Panics, with a message
  naming `JoinOrder::validate`'s error, when `order` is not a permutation of the body.
- `plan_indexes(accesses, plan, ProbeKeys)` keeps its signature and output, as
  `plan_indexes_with_join_order(accesses, plan, &derived_order(&accesses.query, plan))`. `All` and
  `JoinKeys` are unchanged.

### `prepare` (`kermit/src/db/lifecycle.rs`)

```rust
let ordering = planner.plan(&access_query.query, &stats);
let IndexPlan { query: executed, indexes } = match levels {
    | TrieLevels::ProbeKeys => {
        let order = planner.join_order(&access_query.query, &ordering, &stats);
        plan_indexes_with_join_order(&access_query, &ordering, &order)
    },
    | _ => plan_indexes(&access_query, &ordering, levels),
};
```

The statistics check above it compares the catalog with `planner.required_statistics()`, which now
covers the join-order optimiser. All of it stays untimed, once per query and trie-level policy.

## CLI, reports and kermit-lab

- **Flag.** `PlannerArgs` (`kermit/src/options.rs:26`) gains `--join-order <derived|cost-based>`,
  an `Option<JoinOrdering>`, long-only. Every command flattening `PlannerArgs` takes it (`join`,
  `bench join`, `bench run`, `bench probe`); `bench ds` has no planner flags.
  `PlannerArgs::join_ordering()` resolves the flag or `optimiser.instantiate().default_join_ordering()`;
  `PlannerArgs::instantiate()` builds `Planner::with_join_order` from the resolved value.
- **Validation.** An explicit `--join-order` with no hash-index cell is a usage error, as a `--ds-*`
  flag whose structures `-i` does not select is (#86): a `DsFlag` row for the flag naming
  `hash-index`, read by `DsChoices::resolve` and `resolve_sweep`, so `-a` narrowing and an
  `--engine`-only run are refused too. Unset never errors.
- **Report.** `join_order` (`derived` | `cost-based`) on every row whose `Prepared` query was planned
  under `ProbeKeys`, from `PlannerArgs::join_ordering()`, written beside `optimiser`
  (`kermit/src/bench/run.rs:637`). Rows of other cells and engine rows omit it. The same rows, and
  only they, get a `join order` metadata line beside `optimiser` on stderr. Schema stays at v8;
  `docs/specs/bench-report-schema.md` lists the axis.
- **Criterion group.** *Answered in drafting (owner, 2026-11-17):* the cell segment of a cell
  planned under `ProbeKeys` begins with the resolved join order,
  `{prefix}/{workload}/{query}/{derived|cost-based}/HashIndex/BinaryHashJoin`, in the run and
  in the clash checks alike, so two runs under one `--name` that differ only in `--join-order`
  write separate `target/criterion/…` directories. The order goes first in the segment because
  Criterion keeps a group name's first 64 bytes: there it survives whenever the cells themselves
  are told apart (`{prefix}/{workload}/{query}/` under 64 bytes, which every multi-cell sweep's
  clash check already needs), where at the end of the segment it survived only up to 37 bytes
  (seams review, owner's second answer). The cell's label in messages stays
  `HashIndex/BinaryHashJoin`. `--optimiser` keeps needing its own `--name`.
- **kermit-lab.** `("join_order", "HashIndex"): "derived"` in the per-structure defaults
  (`python/kermit-lab/kermit_lab/defaults.py`): every hash-index row before this change ran the
  derived order. No `AXIS_PHASES` entry: the join order changes the index specs as well as the join,
  so every metric can move. Python's `SCHEMA_VERSION` is unchanged.

## Testing

| Where | What |
|---|---|
| `optimiser/join_order/cost_based.rs` (unit) | A worked example: a 4-cycle shaped like `q2` whose statistics make `derived` probe the comment atom by person and `cost-based` by post; estimates and costs pinned (it is the doc's micro-example). The search equals brute force over every cross-product-free left-deep order on random queries (reusing `random_case`). A disconnected query joins each component whole, the next component's first atom with key length 0. Ties go to the smaller order. An empty access estimates 0. Budget 1, more than 64 atoms, and a 17-atom star (65,552 sets) each give `DerivedJoinOrder`'s order on `plan`. |
| `optimiser/join_order/derived.rs` (unit) | `join_order.rs`'s tests, moved; outputs unchanged. |
| `optimiser/join_order/mod.rs` (unit) | `JoinOrder::validate` refuses a repeat, a gap and an out-of-range index. `JoinOrdering` axis values match clap's. |
| `optimiser/planner.rs` (unit) | `Planner::new(CostBasedOptimiser)` plans with `CostBasedJoinOrder`, `new(LexicographicOptimiser)` with `DerivedJoinOrder`; `with_join_order` overrides; `required_statistics` is the larger level. |
| `index_plan.rs` (unit) | The six existing tests unchanged. `plan_indexes_with_join_order` under every permutation of every suite shape: keys lead the columns, each spec's `levels` is its key length, the plan validates, and `DerivedJoinOrder`'s order reproduces `plan_indexes`. A non-permutation panics. |
| `kermit-algos/tests/cost_based_watdiv_plans.rs` | Unchanged and passing (the estimator move). A new `every_committed_query_fits_the_join_order_budget` over every committed YAML that lists its queries, through `CostBasedJoinOrder::search`. JOB's 33 templates (`kermit/tests/job_translate.rs`) and LSQB's four rules (`kermit/tests/lsqb_generate.rs`) pinned the same way (decision 9). |
| `kermit/src/db/lifecycle.rs` (unit) | Under `ProbeKeys` with `cost-based`, the executed body follows `CostBasedJoinOrder`; with `with_join_order(…, DerivedJoinOrder)`, the derived order. Under `All` and `JoinKeys` a spy records no `join_order` call. |
| `kermit/tests/join_tests.rs` | The existing `HashIndexSip` / `HashIndexFx` × `BinaryHashJoin` × `CostBasedOptimiser` invocations now run the search. Two test-only optimisers (each `Default`, overriding only `default_join_ordering`): `cost-based` with `derived`, and `lexicographic` with `cost-based`, each × both hasher aliases. |
| `kermit/tests/all_orders.rs` | A test-only `FixedJoinOrder` forces every permutation of each shape's atoms on the hash-index cell, cross-product orders included, against the nested-loop oracle. |
| `kermit/tests/lubm_mini_oracle.rs`, `lubm_cardinalities.rs` | No edit: both iterate the optimisers over a `HashIndex` cell, so `cost-based` now checks the search's orders (the second needs `java`). |
| CLI test (`kermit/tests/`) | `--join-order` accepted with `-i hash-index`; refused with `-i tree-trie`, under `-i all -a leapfrog-triejoin`, and on an `--engine`-only run. The axis is on hash-index rows only and holds the resolved value: `cost-based` under `--optimiser cost-based`, `derived` under `lexicographic`, the flag's value when given. The metadata line. |
| `python/kermit-lab` | The `derived` back-fill on old hash-index rows, and none on other structures. |

## Measurement and acceptance

- The gates: `cargo test`, `cargo clippy --all-targets` (warnings are errors), `cargo fmt --check`,
  `cargo doc`, and kermit-lab's pytest.
- `bench probe lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based`: every count
  verified; `q2` well under its 68 minutes under the derived order, near or below `lexicographic`'s
  58 s. The same run with `--join-order derived` reproduces the slow plan (the ablation in one flag).
- `bench probe` on the JOB templates, hash-index cell, `cost-based`, from an existing cache, with no
  regeneration and nothing written under `~/.cache/kermit`: every count verified, and planning time
  for template 29 recorded.
- Heavy runs go through `loom job`. Results go into `docs/optimisers/cost-based-join-order.md`.

## Out of scope

- A hybrid planner (#110(a)) and bushy or zig-zag plans; `BinaryHashJoin` runs left-deep only.
- Any change to `lexicographic`, `cardinality`, the `cost-based` variable search's plans, or the
  derived rule's choices.
- The sweep harness (dropping `cardinality`, the per-optimiser query sets), which lives in the run
  directory, not the repo.
- GitHub posts on #105 and #110, and the thesis bibliography (Selinger 1979 is not in it yet).
- The two other planner findings: `cardinality` on LSQB `q1`, and `cost-based` losing to
  `cardinality` on WatDiv in the 2026-10-24 sweep.
- Citing Leis's Table 2 for this shape (decided in the thesis text, not here).

## Premises (checked 2026-11-17)

- `prepare` plans at `kermit/src/db/lifecycle.rs:188–194`; `plan_indexes` has one production call,
  there, and six test calls in `index_plan.rs`.
- The derived tie-break is `kermit-algos/src/join_order.rs:79`:
  `.min_by_key(|&a| (Reverse(joiner.bound_in(a)), a))`.
- `QueryOptimiser` implementations: `LexicographicOptimiser`, `CardinalityOptimiser`,
  `CostBasedOptimiser`, `FixedOrder` (`kermit/tests/common/orders.rs:21`), and test spies in
  `kermit/src/db.rs`, `kermit/src/db/lifecycle.rs` and `optimiser/planner.rs`. All take the provided
  `default_join_ordering` unchanged.
- 38 `Planner::new` sites; 7 pass `Optimiser::instantiate()`, 31 a concrete optimiser.
- `define_multiway_join_test_suite!`'s optimiser parameter is a type bounded by `QueryOptimiser +
  Default + 'static` (`kermit/tests/common/utils.rs:192`), so the test-only optimisers plug in with
  no macro change.
- `PlannerArgs` (`kermit/src/options.rs:26–38`) is flattened into `join`, `bench join` and
  `bench run`'s arguments (`kermit/src/main.rs:145`, `:297`; `kermit/src/bench/run.rs:205`), which
  `bench probe` shares; the `optimiser` axis is written at `kermit/src/bench/run.rs:637`.
- kermit-lab's per-structure defaults table is in `python/kermit-lab/kermit_lab/defaults.py`; the
  hash-index rows' `data_structure` is `HashIndex`.
- Reached-set counts: a script applying the transition rule above to every `query:` in
  `benchmarks/*.yml` and in the pilot's `sources/**/benchmark.yml`, plus LSQB's four rules from
  `kermit-generate/src/lsqb/`, with constants and `_` connecting nothing and all-constant atoms
  dropped. 149,107 queries; 13,248 the most (JOB template 29); none over 2¹⁴.
- LSQB `q2`'s text is in `kermit-generate/src/lsqb/`; its timings are in `docs/benchmarks/LSQB.md`,
  Future work.

## Sequencing

1. The shared estimator, moved; every `cost-based` plan unchanged.
2. `JoinOrderOptimiser`, `JoinOrder`, `JoinOrdering`, `DerivedJoinOrder`; `probe_plan.rs`;
   `plan_indexes_with_join_order`, with `plan_indexes` over it. Behaviour unchanged.
3. `CostBasedJoinOrder` and its unit tests.
4. `QueryOptimiser::default_join_ordering`, `Planner`'s second part, the `prepare` step; the
   lifecycle, join-suite and all-orders tests.
5. The flag, its validation, the axis and metadata line, kermit-lab's default; the CLI test.
6. Documentation.
7. The acceptance probes.

## Documentation

- New `docs/optimisers/cost-based-join-order.md` and `docs/optimisers/derived-join-order.md` from
  `docs/optimisers/TEMPLATE.md`: the cost, the estimate, the search, the budget, the worked example
  (the `q2`-shaped 4-cycle), the reached-set counts, the acceptance results.
- `docs/optimisers/cost-based.md`: the pairing and the shared estimator.
- `docs/algorithms/binary-hash-join.md`: "Where the join order comes from" and its status line.
- `docs/specs/bench-report-schema.md`: the `join_order` axis.
- `docs/specs/2026-11-02-binary-hash-join-design.md`, decision 2: a note pointing here.
- CLAUDE.md: the Key Trait Hierarchy (`QueryOptimiser`, `Planner`, a `JoinOrderOptimiser` entry),
  the index-planning gotcha (`join_order.rs` is now `probe_plan.rs`, and the order comes from the
  planner), a short "Adding a join-order optimiser" recipe beside "Adding a new query optimiser", a
  Build Commands example (`--join-order`), the `join_order` axis in the bench-report gotcha, and the
  hash-index Criterion group's join-order segment in the bench `--name` semantics gotcha.
- `ARCHITECTURE.md`: the planning section.
