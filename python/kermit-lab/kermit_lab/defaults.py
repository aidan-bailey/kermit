"""Documented default values for optimization axes.

The loader leaves a missing optimization axis as NaN (sparsity is meaningful).
These registries record the *one* exception the schema mandates: reports that
predate an axis ran a known value, so back-filling recovers ground truth
rather than inventing it. Each default is documented here in one place — the
parser (`frame.py`) stays generic.

Every optimization-axis default is scoped to the data structure that has the
axis (`SCOPED_AXIS_DEFAULTS`). A row of any other structure keeps NaN, which
is what lets `presets.ablation` leave those structures out. A
structure-blind fill once stamped HashTrie's axes on TreeTrie and ColumnTrie
rows, so the ablations charted the sorted tries as "sip" (#85). Four other
registries sit beside it. `JOIN_AXIS_DEFAULTS` is scoped to join rows: it
holds planner axes every structure's joins share, and a `bench ds` row, which
joins nothing, keeps NaN. `BINARY_AXIS_DEFAULTS` fills every row: it holds
properties of the binary that wrote the report, such as its allocator, which
were the same for every row a pre-axis binary wrote. A third,
`SCOPED_JOIN_AXIS_DEFAULTS`, is scoped to one structure's join rows: it holds
a join axis that every join of that structure ran under one value, the hash
index's `join_order`. A fourth, `SCOPED_SYSTEM_AXIS_DEFAULTS`, is scoped to
one engine's rows by `system`, since engine rows have no `data_structure`: it
holds an engine setting that every row before its axis ran under one value,
DuckDB's `engine_memory_limit`. A fifth, `RENAMED_AXIS_VALUES`, rewrites a
value a later change renamed; the loader applies it even without
back-filling.

See `docs/specs/bench-report-schema.md` ("Standard axis prefixes").
"""
from __future__ import annotations

import pandas as pd

from .loader import PER_QUERY_BUILD_SCHEMA

# (axis column, data_structure) -> value to substitute for NaN on rows of
# that structure only.
SCOPED_AXIS_DEFAULTS: dict[tuple[str, str], object] = {
    # HashTrie's historical hash function.
    ("ds_layout_hasher", "HashTrie"): "sip",
    # Pre-Layout HashTrie reports never pruned.
    ("ds_layout_pruning", "HashTrie"): "off",
    # Every HashTrie before issue #92 built all levels at construction.
    ("ds_layout_expansion", "HashTrie"): "eager",
    # Every HashTrie index had a level per column before `--ds-layout-levels`
    # (#116); a row without the axis ran `all`, though the CLI default is
    # `keys` since 2026-12-10 (every row since records the axis).
    ("ds_layout_levels", "HashTrie"): "all",
    # Pre-Config HashTrie reports used the historical load factor.
    ("ds_config_load_factor", "HashTrie"): 0.7,
    # Every HashTrie root grew from 4 buckets before issue #88.
    ("ds_config_root_capacity", "HashTrie"): "grow",
    # Every HashTrie child grew from 4 buckets before issue #107.
    ("ds_config_child_capacity", "HashTrie"): "grow",
    # ColumnTrie's build before issue #84 inserted tuple by tuple. Every
    # ColumnTrie report since carries the axis ("bulk" by default).
    ("ds_build_mode", "ColumnTrie"): "incremental",
    # HashTrie built one insert per tuple before issue #91: the build named
    # `serial` until #107 and `incremental` since. Every HashTrie report since
    # #91 carries the axis (`bulk`, Algorithm 2, by default since #107).
    ("ds_build_mode", "HashTrie"): "incremental",
    # TreeTrie built serially until #94 added `--ds-build
    # tree-trie=parallel:N`. Every TreeTrie report since carries the axis
    # ("serial" by default).
    ("ds_build_mode", "TreeTrie"): "serial",
    # ColumnTrie's seek has been a binary search (`partition_point`) since
    # 525c99f (2026-03-02), before the first JSON report writer (7dbdcaf,
    # 2026-04-26), so every ColumnTrie report without the axis ran `binary`.
    # TreeTrie has no entry: its seek was linear until 9604293 (#67) and
    # binary after, and a report cannot tell which side it came from (#80).
    ("ds_layout_seek", "ColumnTrie"): "binary",
}


# (axis column, data_structure) -> value to substitute for NaN on that
# structure's *join* rows only (rows with an `algorithm`). Every hash-index
# join before the `join_order` axis ran the derived order, which is what
# `DerivedJoinOrder` computes. A `bench ds` row has no algorithm, so it keeps
# NaN.
SCOPED_JOIN_AXIS_DEFAULTS: dict[tuple[str, str], object] = {
    # The hash index's join order before the axis was the derived one.
    ("join_order", "HashIndex"): "derived",
}


# (axis column, system) -> value to substitute for NaN on that engine's rows
# only. Engine rows have no `data_structure`, so the structure-scoped
# registries cannot reach them; a row of any other system keeps NaN.
SCOPED_SYSTEM_AXIS_DEFAULTS: dict[tuple[str, str], object] = {
    # Every DuckDB row before `--engine-memory-limit` (2026-12-10) ran under
    # DuckDB's `'8GB'`, 8,000,000,000 bytes.
    ("engine_memory_limit", "duckdb"): 8_000_000_000,
}


# Axis -> value to substitute for NaN on *join* rows only (rows with an
# `algorithm`) of reports older than schema v5: a `bench ds` row joins
# nothing and has no such axis, and a v5 report has no `column_orders` axis
# (the policy was retired), so labelling it would be false. Unlike the scoped
# registry this is structure-blind by design, because every structure's joins
# ran the same policy before the axis existed.
JOIN_AXIS_DEFAULTS: dict[str, object] = {
    # Every join before #93 read relations in their stored column order.
    "column_orders": "stored",
}


# Axis -> value to substitute for NaN on *every* row: properties of the binary
# that wrote the report, not of a structure or a join, so no row is exempt.
# Never an optimization axis (#85).
BINARY_AXIS_DEFAULTS: dict[str, object] = {
    # The binary linked no allocator of its own before #112, so every earlier
    # report ran on the system allocator (glibc on the hosts measured).
    "allocator": "system",
    # Every report before v8 came from one of kermit's own cells; the external engines
    # (DuckDB, Nemo) arrived with the `system` axis and always carry it.
    "system": "kermit",
}


# (axis column, data_structure, old value) -> new value, for an axis value a
# later change renamed. Unlike a default this rewrites a value the report
# carries, and the loader applies it whether or not it back-fills defaults:
# the old value named the same build, so the new name is ground truth.
RENAMED_AXIS_VALUES: dict[tuple[str, str, object], object] = {
    # HashTrie's per-tuple build was `serial` until #107, which made
    # Algorithm 2 (`bulk`) the default and renamed it `incremental`.
    ("ds_build_mode", "HashTrie", "serial"): "incremental",
}


def apply_renamed_axis_values(df: pd.DataFrame) -> pd.DataFrame:
    """Return ``df`` with every renamed axis value replaced by its new
    name, on rows of the structure that renamed it. Mutates a copy, leaving
    the caller's frame unchanged."""
    out = df.copy()
    if "data_structure" not in out.columns:
        return out
    for (col, data_structure, old), new in RENAMED_AXIS_VALUES.items():
        if col in out.columns:
            hit = out["data_structure"].isin([data_structure]) & out[col].isin([old])
            out[col] = out[col].mask(hit, new)
    return out


def _predates_per_query_build(df: pd.DataFrame) -> pd.Series:
    """Rows of reports older than schema v5. A frame without a
    ``schema_version`` column, or a row whose version is missing, has none to
    compare and counts as older, as it did before the column existed."""
    if "schema_version" not in df.columns:
        return pd.Series(True, index=df.index)
    older = df["schema_version"] < PER_QUERY_BUILD_SCHEMA
    return older.fillna(True).astype(bool)


def apply_axis_defaults(df: pd.DataFrame) -> pd.DataFrame:
    """Return ``df`` with documented axis defaults filled in for NaN cells.

    Each optimization-axis default fills only the rows of its data
    structure, and each join default (:data:`JOIN_AXIS_DEFAULTS`) only rows
    whose ``algorithm`` is set and whose ``schema_version`` is below 5, so a
    frame without the column a default keys
    on is left alone by it. A binary default (:data:`BINARY_AXIS_DEFAULTS`)
    fills every row. A scoped join default (:data:`SCOPED_JOIN_AXIS_DEFAULTS`)
    fills only the join rows of its structure. A system default
    (:data:`SCOPED_SYSTEM_AXIS_DEFAULTS`) fills only its engine's rows, after
    ``system`` itself is filled. Only columns present in ``df``
    are touched; absent columns are ignored. Mutates a copy, leaving the
    caller's frame unchanged.
    """
    out = df.copy()
    for col, default in BINARY_AXIS_DEFAULTS.items():
        if col in out.columns:
            out[col] = out[col].mask(out[col].isna(), default)
    if "algorithm" in out.columns:
        joined = out["algorithm"].notna() & _predates_per_query_build(out)
        for col, default in JOIN_AXIS_DEFAULTS.items():
            if col in out.columns:
                out[col] = out[col].mask(out[col].isna() & joined, default)
    if "system" in out.columns:
        for (col, system), default in SCOPED_SYSTEM_AXIS_DEFAULTS.items():
            if col in out.columns:
                on_system = out["system"].isin([system])
                out[col] = out[col].mask(out[col].isna() & on_system, default)
    if "data_structure" not in out.columns:
        return out
    for (col, data_structure), default in SCOPED_AXIS_DEFAULTS.items():
        if col in out.columns:
            # `isin`, not `==`: a missing data_structure must not match.
            on_structure = out["data_structure"].isin([data_structure])
            out[col] = out[col].mask(out[col].isna() & on_structure, default)
    if "algorithm" in out.columns:
        for (col, data_structure), default in SCOPED_JOIN_AXIS_DEFAULTS.items():
            if col in out.columns:
                # Join rows only: a `bench ds` row has no algorithm.
                on_structure = out["data_structure"].isin([data_structure])
                joined = out["algorithm"].notna()
                filled = out[col].isna() & on_structure & joined
                out[col] = out[col].mask(filled, default)
    return out
