# Derived Join Order

> **Status:** stable · **CLI:** `--join-order derived` (the default under `--optimiser lexicographic` and `cardinality`) · **Implementation:** [`kermit_algos::optimiser::DerivedJoinOrder`](../../kermit-algos/src/optimiser/join_order/derived.rs)

The join order the binary hash join read off the optimiser's variable order from its first commit, moved out of index planning unchanged and made one `JoinOrderOptimiser` among others. It never sees statistics, so it is the control arm against [`CostBasedJoinOrder`](./cost-based-join-order.md) and the fallback past that search's budget (`derived_order`, called directly by `plan_indexes` and by `CostBasedJoinOrder`'s fallback, so neither needs statistics it does not read).

## The rule

A variable order is a sequence of binding events: read left to right, each variable not yet bound is bound by joining an atom that carries it. The rule reads that sequence as a left-deep join order:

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

The rule reads only the atoms' variables and the plan, never data. `DerivedJoinOrder::join_order` calls `derived_order` and ignores `stats`; it requires tuple counts only (the provided `required_statistics`). The key and V′ computation is not part of the rule: it lives in [`kermit-algos/src/probe_plan.rs`](../../kermit-algos/src/probe_plan.rs) and is shared by every join-order optimiser (see [`binary-hash-join.md`](../algorithms/binary-hash-join.md), "Where the join order comes from").

## Statistics consumed

None (`StatisticsLevel::TupleCounts`, which the catalog holds for every optimiser).

## Complexity

The rule is polynomial in the atoms and the plan's variables and runs once per query in `prepare`, only under `TrieLevels::ProbeKeys`; it is not measurable next to the join.

## Worked micro-example

LSQB `q2`, the 4-cycle of the [cost-based page's worked example](./cost-based-join-order.md#worked-micro-example), under the variable order P1, P2, Cm, Po:

1. P1 joins atom 0 (`person_knows_person`), which binds P1 and P2.
2. Cm joins `comment_hascreator_person` (atom 1), which has P1 bound, ahead of `comment_replyof_post` (atom 2), which has none.
3. Po then joins atom 2 (Cm bound) over atom 3 (`post_hascreator_person`, P2 bound): a tie on one bound variable, which goes to the earlier atom.

The order is `[0, 1, 2, 3]`, key lengths `[0, 1, 1, 2]`, V′ = P1, P2, Cm, Po. The cost-based page prices it at 121,200 against 5,200 for the search's order.

## The q2 weakness

After `person_knows_person` and `post_hascreator_person` are joined, P1, P2 and Po are bound and Cm is the only variable left. Both comment atoms carry it with one bound variable each, so the rule's tie-break picks `comment_hascreator_person` (body position 1) under every variable order, and the order that probes `comment_replyof_post` by post is unreachable. Several join orders share one variable order, so a variable-order optimiser cannot encode them. This contradicts the expectation of decision 2 of [`2026-11-02-binary-hash-join-design.md`](../specs/2026-11-02-binary-hash-join-design.md) that "a later binary-join optimiser can be an ordinary `QueryOptimiser` whose variable order encodes its join order".

The cost: SF 1 of `q2` took 68 minutes under `--optimiser cost-based` (derived order), against 58 s under `lexicographic` ([`docs/benchmarks/LSQB.md`](../benchmarks/LSQB.md), Future work). Under `--join-order cost-based` the order is chosen with statistics.

## Index orders

The orders are turned into keys and V′ by `probe_plan`, as the [cost-based page's "Index orders"](./cost-based-join-order.md#index-orders) describes.

## CLI

`kermit bench run <bench> -i hash-index -a binary-hash-join --optimiser lexicographic` runs the derived order by default. `--join-order derived` forces it under `--optimiser cost-based`. The bench-report axis is `join_order: "derived"`, on hash-index rows only. Every hash-index report written before the axis ran the derived order, which is why kermit-lab back-fills `derived` on old hash-index rows.

## See also

- [`cost-based-join-order.md`](./cost-based-join-order.md): the statistics-driven alternative.
- [`binary-hash-join.md`](../algorithms/binary-hash-join.md): the join this order drives.
- [`docs/specs/2026-11-17-binary-join-order-design.md`](../specs/2026-11-17-binary-join-order-design.md).
- [`docs/specs/optimization-standard.md`](../specs/optimization-standard.md): the join order is its own benchmark dimension, with its own `join_order` report axis.
