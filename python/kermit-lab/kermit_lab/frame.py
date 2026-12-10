"""Build pandas DataFrames from ``BenchReport`` JSON + Criterion artefacts.

The primary public surface for notebook users: ``load()`` returns the
summary frame (one row per report+function), ``load_samples()`` returns the
per-iteration samples frame. Both are tidy long-form — call ``.groupby``,
``.pivot_table``, ``.query`` directly.

The dataclasses in :mod:`.loader` and :mod:`.criterion` are the internal
currency of the loading layer; ``frame`` exposes them as DataFrames, which
the plot modules consume.
"""
from __future__ import annotations

import glob
import re
from pathlib import Path
from typing import Iterable, Sequence

import pandas as pd

from .criterion import FunctionData
from .loader import (
    BenchReport,
    CriterionGroupRef,
    ValueEntry,
    iter_function_data,
    iter_values,
    load_reports,
    phase_of,
)

# Matches ds_layout_*, ds_config_*, ds_build_mode, and the algo_* analogues.
_OPT_AXIS_RE = re.compile(r"^(ds|algo)_(layout_|config_|build_mode\b)")

# Explicit include-list for axis columns: the three tuples below (str /
# int / bool) are the whole list. Unknown axis keys in the input JSON are
# silently dropped — when ``docs/specs/bench-report-schema.md`` adds a new
# key, extend the tuple matching its type here.
_AXIS_STR_KEYS: tuple[str, ...] = (
    "data_structure",
    "algorithm",
    "optimiser",
    "column_orders",
    "allocator",
    "system",
    "engine_version",
    "query",
    "benchmark",
    "relation_path",
    "plan",
    "join_order",
)
_AXIS_INT_KEYS: tuple[str, ...] = (
    "tuples",
    "arity",
    "relations",
    "relation_bytes",
    "queries_per_build",
    "index_rows",
    "answer_rows",
    "engine_threads",
    "engine_memory_limit",
)
_AXIS_BOOL_KEYS: tuple[str, ...] = (
    "verified",
)

# Fixed core columns (ordered). Optimization-axis tail and stat columns are
# appended dynamically in ``_summary_from_reports``.
_SUMMARY_COLUMNS_CORE: tuple[str, ...] = (
    "kind", "metric", "phase", "estimator",
    "schema_version",
    *_AXIS_STR_KEYS,
    *_AXIS_INT_KEYS,
    *_AXIS_BOOL_KEYS,
)
_SUMMARY_COLUMNS_STATS: tuple[str, ...] = (
    "mean_ns", "mean_lo", "mean_hi", "mean_se",
    "median_ns", "median_lo", "median_hi",
    "source_path", "criterion_group", "criterion_function",
)


def _axis_cells(report: BenchReport, opt_axes: Sequence[str]) -> dict:
    """The columns every row of ``report`` shares: its kind, schema version,
    axes and source."""
    row: dict = {"kind": report.kind, "schema_version": report.schema_version}
    for key in _AXIS_STR_KEYS:
        v = report.axis(key)
        row[key] = v if isinstance(v, str) else pd.NA
    for key in _AXIS_INT_KEYS:
        v = report.axis(key)
        row[key] = v if isinstance(v, int) and not isinstance(v, bool) else pd.NA
    for key in _AXIS_BOOL_KEYS:
        v = report.axis(key)
        row[key] = v if isinstance(v, bool) else pd.NA
    for key in opt_axes:
        v = report.axis(key)
        # Keep native type (str / bool / int); only None becomes NA. Booleans
        # (config flags) intentionally pass through — they render as True/False
        # categories when bound to a channel.
        row[key] = v if v is not None else pd.NA
    row["source_path"] = str(report.source_path)
    return row


def _summary_row(
    report: BenchReport,
    group_ref: CriterionGroupRef,
    data: FunctionData,
    opt_axes: Sequence[str],
) -> dict:
    """One summary row for a Criterion function: its estimates, labelled
    ``criterion``."""
    phase = phase_of(group_ref.function)
    row = _axis_cells(report, opt_axes)
    row["metric"] = group_ref.metric
    row["phase"] = phase if phase is not None else pd.NA
    row["estimator"] = "criterion"
    row["mean_ns"] = data.mean.point
    row["mean_lo"] = data.mean.lower
    row["mean_hi"] = data.mean.upper
    row["mean_se"] = data.mean.standard_error
    row["median_ns"] = data.median.point
    row["median_lo"] = data.median.lower
    row["median_hi"] = data.median.upper
    row["criterion_group"] = group_ref.group
    row["criterion_function"] = group_ref.function
    return row


def _value_row(report: BenchReport, entry: ValueEntry, opt_axes: Sequence[str]) -> dict:
    """One summary row for a ``values`` entry. An ``exact`` value is its own
    zero-width interval, as Criterion's deterministic space rows read; a
    ``single`` run has no interval, so its bounds and standard error are
    NaN."""
    phase = phase_of(entry.function)
    row = _axis_cells(report, opt_axes)
    row["metric"] = entry.metric
    row["phase"] = phase if phase is not None else pd.NA
    row["estimator"] = entry.estimator
    exact = entry.estimator == "exact"
    bound = entry.value if exact else float("nan")
    row["mean_ns"] = entry.value
    row["mean_lo"] = bound
    row["mean_hi"] = bound
    row["mean_se"] = 0.0 if exact else float("nan")
    row["median_ns"] = entry.value
    row["median_lo"] = bound
    row["median_hi"] = bound
    row["criterion_group"] = pd.NA
    row["criterion_function"] = pd.NA
    return row


def _discover_opt_axes(reports: Sequence[BenchReport]) -> list[str]:
    """Sorted union of every axes key matching the ds_*/algo_* optimization prefixes."""
    keys: set[str] = set()
    for r in reports:
        for k in r.axes:
            if _OPT_AXIS_RE.match(k):
                keys.add(k)
    return sorted(keys)


def discover_opt_columns(df: pd.DataFrame) -> list[str]:
    """Optimization-axis columns present in a loaded summary frame, sorted."""
    return sorted(c for c in df.columns if _OPT_AXIS_RE.match(c))


_THREADED_MODES = ("parallel:", "presized:")


def _threaded(build_mode: object) -> tuple[str, int] | None:
    """``(build, N)`` of a well-formed ``parallel:N`` / ``presized:N`` mode."""
    if isinstance(build_mode, str):
        for prefix in _THREADED_MODES:
            if build_mode.startswith(prefix):
                count = build_mode.removeprefix(prefix)
                # ASCII only: `"²".isdigit()` holds, but `int("²")` raises.
                if count.isascii() and count.isdigit():
                    return prefix.removesuffix(":"), int(count)
    return None


def threads_of(build_mode: object) -> int | None:
    """The thread count of a ``parallel:N`` or ``presized:N`` build mode, else ``None``.

    TreeTrie's ``serial``, ColumnTrie's and HashTrie's ``bulk`` /
    ``incremental``, a missing mode and a malformed threaded value are not
    thread counts, so they become ``<NA>`` in the ``threads`` column.
    ``presized:N`` is HashTrie's presized build, which requires
    ``root-capacity=tuples``.
    """
    threaded = _threaded(build_mode)
    return None if threaded is None else threaded[1]


def build_of(build_mode: object) -> str | None:
    """The build of a ``parallel:N`` or ``presized:N`` mode, ``"parallel"`` or
    ``"presized"``, else ``None``: exactly the modes :func:`threads_of` reads.

    A speedup curve runs over thread counts, so it is keyed by the build, not
    by ``ds_build_mode``, whose value carries ``N``. Reports written before
    2026-10-07 that carry ``parallel:N`` with ``ds_config_root_capacity:
    "tuples"`` timed the presized build (``bench-report-schema.md``'s
    2026-10-07 history row); reports carry no binary revision, so kermit-lab
    labels them ``parallel``.
    """
    threaded = _threaded(build_mode)
    return None if threaded is None else threaded[0]


def _summary_from_reports(
    reports: Sequence[BenchReport],
    criterion_root: Path | str,
    *,
    apply_defaults: bool = True,
) -> pd.DataFrame:
    """Build the summary DataFrame: fixed core columns, then the discovered
    optimization tail, then the stat/join columns."""
    from .defaults import apply_axis_defaults, apply_renamed_axis_values

    opt_axes = _discover_opt_axes(reports)
    rows = [
        _summary_row(report, gref, data, opt_axes)
        for report, gref, data in iter_function_data(reports, Path(criterion_root))
    ]
    rows += [_value_row(report, entry, opt_axes) for report, entry in iter_values(reports)]
    columns = [*_SUMMARY_COLUMNS_CORE, *opt_axes, *_SUMMARY_COLUMNS_STATS]
    df = pd.DataFrame(rows, columns=columns)
    df["schema_version"] = df["schema_version"].astype("Int64")
    for key in _AXIS_INT_KEYS:
        df[key] = df[key].astype("Int64")
    for key in _AXIS_BOOL_KEYS:
        df[key] = df[key].astype("boolean")
    for key in opt_axes:
        non_null = df[key].dropna()
        if len(non_null) and non_null.map(lambda v: isinstance(v, bool)).all():
            df[key] = df[key].astype("boolean")
    # A renamed value names the build that ran, so it is rewritten whether
    # or not defaults are back-filled.
    df = apply_renamed_axis_values(df)
    if apply_defaults:
        df = apply_axis_defaults(df)
    if "ds_build_mode" in df.columns:
        # Derived, not reported: `kl.speedup_table` and the `speedup` preset
        # want the thread count as a number (#94). Plotting against `threads`
        # directly needs the `<NA>` rows (serial, bulk, incremental) filtered
        # out first.
        df.insert(
            df.columns.get_loc("ds_build_mode") + 1,
            "threads",
            df["ds_build_mode"].map(threads_of).astype("Int64"),
        )
    return df


def _resolve_paths(paths: Iterable[Path | str] | Path | str) -> list[Path]:
    """Accept a single path, a glob pattern, or any iterable of paths.

    A bare string containing ``*`` / ``?`` / ``[`` is expanded with
    :func:`glob.glob`; a bare string without those characters is treated as a
    single path. Iterables are passed through unchanged.
    """
    if isinstance(paths, (str, Path)):
        s = str(paths)
        if any(ch in s for ch in "*?["):
            expanded = sorted(glob.glob(s))
            if not expanded:
                raise FileNotFoundError(f"no files match {s!r}")
            return [Path(p) for p in expanded]
        return [Path(s)]
    return [Path(p) for p in paths]


def load(
    paths: Iterable[Path | str] | Path | str,
    criterion_root: Path | str = "target/criterion",
    *,
    apply_defaults: bool = True,
    allow_mixed_schema: bool = False,
) -> pd.DataFrame:
    """Return the summary DataFrame for the given report JSON files.

    ``paths`` accepts a single path, a glob pattern (e.g.
    ``"bench-runs/*.json"``), or an iterable of paths. One row per
    ``(report × criterion_group)`` and per ``values`` entry. Columns:
    ``kind``, ``metric``, ``phase``, ``estimator`` (``criterion``, ``exact``
    or ``single``), the axis columns (conventional + discovered optimization axes), a derived
    ``threads`` column right after ``ds_build_mode`` when the reports have that
    axis (the ``N`` of a ``parallel:N`` or ``presized:N`` build, ``<NA>`` for
    every other mode),
    ``mean_*``/``median_*`` estimates, plus
    ``criterion_group`` / ``criterion_function`` join keys into
    :func:`load_samples`. ``allow_mixed_schema`` passes through to
    :func:`~kermit_lab.loader.load_reports`.
    """
    reports = load_reports(_resolve_paths(paths), allow_mixed_schema=allow_mixed_schema)
    return _summary_from_reports(reports, criterion_root, apply_defaults=apply_defaults)


def _samples_from_reports(
    reports: Sequence[BenchReport],
    criterion_root: Path | str,
) -> pd.DataFrame:
    """Build the samples DataFrame from already-parsed reports.

    Factored out so callers can reuse it without re-reading paths.
    """
    rows = [
        {
            "criterion_group": gref.group,
            "criterion_function": gref.function,
            "sample_idx": idx,
            "iters": it,
            "total_ns": tot,
            "per_iter_ns": tot / it,
        }
        for _, gref, data in iter_function_data(reports, Path(criterion_root))
        for idx, (it, tot) in enumerate(zip(data.iters, data.times))
    ]
    return pd.DataFrame(rows)


def load_samples(
    paths: Iterable[Path | str] | Path | str,
    criterion_root: Path | str = "target/criterion",
    *,
    allow_mixed_schema: bool = False,
) -> pd.DataFrame:
    """Return the per-iteration samples DataFrame.

    ``paths`` accepts the same forms as :func:`load`. One row per Criterion
    sample point. Join back to :func:`load` on ``(criterion_group,
    criterion_function)``.
    """
    reports = load_reports(_resolve_paths(paths), allow_mixed_schema=allow_mixed_schema)
    return _samples_from_reports(reports, criterion_root)
