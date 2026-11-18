# Cost-Based Join Order

> **Status:** experimental · **CLI:** `--join-order cost-based` (the default under `--optimiser cost-based`) · **Implementation:** [`kermit_algos::optimiser::CostBasedJoinOrder`](../../kermit-algos/src/optimiser/join_order/cost_based.rs)

It chooses the left-deep order in which the binary hash join ([`BinaryHashJoin`](../algorithms/binary-hash-join.md)) joins a query's atoms, by Selinger's dynamic programme over sets of atoms, minimising the estimated sizes of the intermediate results. The derived order ([`DerivedJoinOrder`](./derived-join-order.md)) never sees statistics and is the control arm (`--join-order derived`). Prefer this one on any query where two atoms could be probed next and one of them is far more selective, such as LSQB `q2`, where the derived order ran SF 1 in 68 minutes against 58 s under `lexicographic`.

## Plan space and cost

- The plan space is the left-deep orders of the body atoms, the only shape `BinaryHashJoin` executes. An atom extends a joined set only when it shares a variable with it (an atom whose variables are all bound joins as a filter); a Cartesian product is allowed only when no unjoined atom shares a variable with the joined ones, Selinger's rule, and Leis et al. report that ignoring cross products costs negligible performance. A disconnected query therefore joins each component whole.
- The cost of an order is C_out, the sum over its prefixes S₁ ⊂ S₂ ⊂ … ⊂ Sₙ of est(Sⱼ), with unit weights: Leis et al.'s C_mm (§5.4, which counts "the number of tuples that pass through each operator") for this shape.
- Why it is the join's work: atom j is probed once per partial result of step j−1, so the work is 2·Σⱼ₌₁ⁿ⁻¹ Pⱼ + Pₙ, where Pⱼ is the size of the first j atoms' join, and Pₙ, the output, is the same for every order. No probe-against-match weights: no measurement supports a ratio.

## The estimate

est(S) is the size of the full join of the atoms in S: the product of their tuple counts, divided, for each variable, by the distinct counts of every column it occupies within S except the smallest (containment of value sets; for a pair, Selinger's 1/max(d₁, d₂)). Atoms outside S do not count. An empty access estimates 0; distinct counts are clamped to at least 1 in the denominator; missing statistics are "assume large", as `AtomStats::of` treats them.

How it differs from [the variable search's](./cost-based.md#cost-function) estimate: that one is the size of the join *projected* onto the first k bound variables (a numerator of projection sizes, capped by independence), because Leapfrog Triejoin binds one variable at a time; this one is the size of the join of whole relations, because the binary join materialises whole tuples. Both read `AtomStats` and the containment denominator from `kermit-algos/src/optimiser/estimate.rs`.

**Log space:** est(S) is computed as `exp` of Σ ln tᵢ less `ln_containment_divisor`, the log form of `containment_divisor` that the join-order search alone uses, because the product of whole relation sizes overflows `f64` on a large query (45 atoms of 10⁷ rows) and every large prefix would then cost the same; the model is unchanged, and the variable search keeps its linear form. `the_log_estimate_matches_the_product` pins the two forms equal on random cases small enough not to overflow, and `a_long_chain_does_not_overflow` pins a finite estimate on the 45-atom chain.

**The remaining numeric limit:** log space removes the overflow of the product of relation sizes, not of the estimate itself. Once est of the whole body passes about 1.8e308 (`exp` of a log above `ln f64::MAX`, about 709.78, is `inf`), every complete order costs `inf`, `f64::total_cmp` ties them all, and the lexicographically smallest order wins, whatever the statistics say. No committed query is near it.

## Search

A forward dynamic programme over sets of atoms held as `u64` bitmasks. Layer k holds every reached k-atom set with its cheapest order and cost Σ est over its prefixes; est(S) depends only on S, so the search is exact for the model, and it is computed once per set. From the empty set any atom extends; from S, an atom not in S that shares a variable with the atoms in S, or any atom not in S when none does. Ties go to the lexicographically smaller sequence of body indices, so orders are deterministic. `search` returns `None` past the budget (below); `join_order` then returns `derived_order`'s order for the same query and plan. `the_search_finds_the_cheapest_join_order` compares the search with brute force over every cross-product-free left-deep order on random queries.

## Budget

`state_budget` defaults to `DEFAULT_STATE_BUDGET = 2¹⁴ = 16,384` reached sets. Past it, or for a body of more than 64 atoms (a set is a `u64`), `search` returns `None` and `CostBasedJoinOrder::join_order` returns `DerivedJoinOrder`'s order. The fallback is silent in reports, as the variable search's fall back to `cardinality` is: the `join_order` axis says `cost-based` either way. It is visible to tests, and three pins hold every committed query inside the budget, so no committed benchmark falls back:

- `every_committed_query_fits_the_join_order_budget` (`kermit-algos/tests/cost_based_watdiv_plans.rs`): every committed YAML that lists its queries (the WatDiv stress snapshots, the Oxford graphs, the triangle);
- `every_job_template_fits_the_join_order_budget` (`kermit/tests/job_translate.rs`): JOB's 33 templates, over its pinned query files;
- `every_lsqb_query_fits_the_join_order_budget` (`kermit/tests/lsqb_generate.rs`): LSQB's four rules, over the vendored example.

JOB and LSQB are committed as `generator:` blocks without query text, which is why they are pinned apart from the YAMLs. The reached-set counts (spec § Premises: a script applying the transition rule to 149,107 queries: every `query:` in `benchmarks/*.yml` and in the pilot's `sources/**/benchmark.yml`, plus LSQB's four rules, constants and `_` connecting nothing, all-constant atoms dropped): at most 13,248 (JOB template 29, 17 atoms); WatDiv at most 2,310; JOB template 28, 2,032; LSQB 284 (`q3`); none over 2¹⁴. A star of 17 atoms reaches 65,552 sets and falls back (`a_seventeen_atom_star_falls_back`); `past_the_budget_the_order_is_derived` pins budgets below a query's reached-set count (the search gives `None`, the order is `derived_order`'s), and `more_than_64_atoms_get_the_derived_order` pins the 65-atom case.

## Statistics consumed

`CatalogStats::tuples` and `CatalogStats::distinct` for every access, as the variable search; `required_statistics()` is `StatisticsLevel::ColumnDistinct`, so under `--join-order cost-based` the `Catalog` gathers distinct counts (`Planner::required_statistics` is the larger of its two parts' levels). A filtered access's counts are exact, from the scan `prepare` makes.

## Complexity

O(states × (n + n·a)) for n atoms of arity at most a, with states ≤ `state_budget`; it runs once per query in `prepare`, outside every timer, and only under `TrieLevels::ProbeKeys`. On JOB template 29, which holds the largest search of any committed query (17 atoms, 13,248 reached sets at most), it takes about 12 ms per query (see Measurements).

## Worked micro-example

The 4-cycle shaped like LSQB `q2`, as `worked_example_join_orders` (`kermit-algos/src/optimiser/join_order/cost_based.rs`) pins it. Query `Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).`, canonical variables P1, P2, Cm, Po and atoms 0 `person_knows_person` (1,000 tuples, distinct 100 and 100), 1 `comment_hascreator_person` (10,000; 10,000 and 100), 2 `comment_replyof_post` (2,000; 2,000 and 500), 3 `post_hascreator_person` (1,000; 1,000 and 100): 100 persons, 10,000 comments each with one creator, 2,000 of them replying to one of 500 posts, 1,000 posts each with one creator. The estimates, in full:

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

The derived order under the variable order P1, P2, Cm, Po is `[0, 1, 2, 3]`: it probes `comment_hascreator_person` by its person (key lengths `[0, 1, 1, 2]`) and costs 1,000 + 100,000 + 20,000 + 200 = 121,200. The search's order is `[3, 2, 1, 0]`: it drives from the posts, probes `comment_replyof_post` by its post (Po; key lengths `[0, 1, 1, 2]`, V′ = P2, Po, Cm, P1) and costs 1,000 + 2,000 + 2,000 + 200 = 5,200, the cheapest order without a Cartesian product.

A second example, pinned by `a_disconnected_query_joins_each_component_whole`: `Q(A, B, D) :- r(A), s(A, B), u(D).` with `r` 1 tuple, `s` 1,000 tuples (10 distinct A) and `u` 50 tuples joins `u`, then `r` across the cross product (key length 0), then `s` on A: order `[2, 0, 1]`, key lengths `[0, 0, 1]`, cost 50 + 50 + 5,000 = 5,100. The interleaved `[0, 2, 1]` (`r`, `u`, `s`) costs 5,051, but the extension rule forbids it, since a cross product is taken only when no unjoined atom shares a variable with the joined ones and `s` shares A with `r`.

## Index orders

The order only fixes the atoms' sequence; `probe_plan` (`kermit-algos/src/probe_plan.rs`) joins them one by one, each atom's key the variables already bound and its new variables appended to V′ in the variable plan's order, and `plan_indexes_with_join_order` sorts each access's columns by V′, sets each spec's `levels` to its key length (`0` for the driver and for an atom joined across a cross product) and lists the specs and the executed body in join order, `#0` the driver. The variable plan therefore still decides the order of an atom's new variables, and `--optimiser` still changes the binary hash join's plan even under `--join-order cost-based`.

## CLI

The two command lines and the axis:

```text
kermit bench run lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based
kermit bench run lsqb-sf1 -i hash-index -a binary-hash-join --optimiser cost-based --join-order derived
```

Bench-report axis `join_order: "cost-based"` (or `"derived"`), on hash-index rows only, with a `join order` metadata line; the Criterion group is `{prefix}/{workload}/{query}/cost-based/HashIndex/BinaryHashJoin`, so two runs under one `--name` that differ only in `--join-order` write separate directories whenever the cells themselves are told apart (`{prefix}/{workload}/{query}/` under 64 bytes, Criterion's name limit, which the leading join order survives). The flag is refused unless the sweep has a hash-index cell (#86's rule). The second line reproduces the slow plan, the ablation in one flag.

## Citations

- Selinger, Astrahan, Chamberlin, Lorie and Price, "Access Path Selection in a Relational Database Management System", SIGMOD 1979, pp. 23–34, doi:10.1145/582095.582099 (the n-way join as a sequence of two-way joins, dynamic programming over growing subsets, Cartesian products postponed, the equi-join selectivity 1/max of the two columns' distinct counts). The paper is not in the thesis repo's `background/`, and these points are from memory, to be checked against the PDF before the thesis cites them.
- Leis et al., "How Good Are Query Optimizers, Really?", PVLDB 9(3), 2015 (`Leis_2015` in the thesis bibliography; `background/markdown/`): §5.4's C_mm (for a hash join |T| + C_mm(T₁) + C_mm(T₂)) and its remark that "even quite simple cost models seem to be sufficient" (§1); §6.3's result that exhaustive dynamic programming beats Quickpick-1000 and GOO despite misestimates. **The Table 2 caveat:** §6.2's Table 2 restricts tree shapes, but Leis follows Garcia-Molina's naming, in which kermit's `BinaryHashJoin` (hash tables on every base relation but one, probed in a pipeline) is *right-deep*, while kermit, Free Join and Ramakrishnan and Gehrke call it left-deep, so Table 2 cannot be cited for this shape without stating the convention.
- Freitag et al., VLDB 2020, §4: hybrid plans are three independent steps (Umbra's dynamic programme picks the binary join order; Algorithm 4 refines the operator tree; each multi-way join's attribute order is optimised in isolation). This design gives kermit the first and the third as separate components, `JoinOrderOptimiser` and `QueryOptimiser`.

## Measurements

The acceptance probes of spec § Measurement and acceptance, run 2026-11-18 on the development host. The binary is a release build at `7abe8695` (jemalloc), and every number below is a single cold `bench probe` run of the hash-index cell. Scripts, logs and reports are kept outside the repo, in `kermit-bench-runs/join-order-accept-2026-11-18/`.

**LSQB.** Every count matches LSQB's published one. Times are `iteration`, the join alone.

| Scale | Query | Optimiser | Join order | Iteration | Driver, then the atoms in order |
|---|---|---|---|---:|---|
| SF 1 | `q2` | `cost-based` | `cost-based` | 0.32 s | `post_hascreator_person`, `comment_replyof_post`, `comment_hascreator_person`, `person_knows_person` |
| SF 1 | `q2` | `lexicographic` | `derived` | 57.3 s | `person_knows_person`, `comment_hascreator_person`, `comment_replyof_post`, `post_hascreator_person` |
| SF 0.1 | `q2` | `cost-based` | `cost-based` | 0.0096 s | `comment_replyof_post`, `post_hascreator_person`, `comment_hascreator_person`, `person_knows_person` |
| SF 0.1 | `q2` | `cost-based` | `derived` | 48.3 s | `person_knows_person`, `post_hascreator_person`, `comment_hascreator_person`, `comment_replyof_post` |

- **SF 1.** At SF 1 `q2` takes 0.32 s, about 180 times faster than `lexicographic`'s 57.3 s. Under the derived order it took 68 minutes, a figure recorded in `docs/benchmarks/LSQB.md` at `d8e9d9d2` and not rerun here.
- **SF 0.1, the ablation.** The ablation in one flag, `--join-order derived`, ran at SF 0.1 instead of SF 1 to keep it cheap. There the derived order is about 5,000 times slower on `q2`.
- **The other queries.**
  - SF 1 under `cost-based`: `q1` 32.6 s (222 M answers), `q3` 0.84 s, `q4` 0.27 s.
  - SF 0.1, derived against searched: `q3` 0.169 s against 0.022 s, and `q4` 0.031 s against 0.015 s. `q1` gets the same order from both, at 0.79 s against 0.83 s.

**JOB.** All 33 templates ran on the hash-index cell under `cost-based`, read from existing caches with nothing regenerated. All 113 queries verify against their `expected`. The slowest join is `8c` at 0.55 s, the median 2.2 ms, and the joins total 3.6 s against 57 s of builds. Peak RSS is 3.0 GB (`job-8`). The derived order was not probed on JOB.

**Planning time.** `prepare` was timed by a throwaway test calling `kermit::db::prepare` on template 29's cached relations (not committed): the median of 51 runs per query, with the variable optimiser `cost-based` in both arms. With `CostBasedJoinOrder` it takes 12.9 to 13.0 ms per query, and with `DerivedJoinOrder` 0.81 to 0.83 ms. The search therefore costs about 12 ms per query, for at most 13,248 reached sets. It is untimed in every report.

## See also

- [`derived-join-order.md`](./derived-join-order.md): the other join-order optimiser, the control arm and the budget fallback.
- [`cost-based.md`](./cost-based.md): the variable-order search whose estimator this shares.
- [`BinaryHashJoin`](../algorithms/binary-hash-join.md).
- [`docs/specs/2026-11-17-binary-join-order-design.md`](../specs/2026-11-17-binary-join-order-design.md).
- [`docs/benchmarks/LSQB.md`](../benchmarks/LSQB.md) (Future work: the `q2` timings).
- [`docs/specs/optimization-standard.md`](../specs/optimization-standard.md): the join order is its own benchmark dimension, with its own `join_order` report axis.
