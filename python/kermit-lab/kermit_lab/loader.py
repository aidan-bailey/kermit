"""Parse ``BenchReport`` JSON written by ``kermit bench --report-json``.

Top-level shape is always a JSON array (even for single-report subcommands).
Reports carry both ``metadata`` (label/value strings) and ``axes`` (typed
key/value map). Plot code consumes ``axes``; ``metadata`` is for humans.

See ``docs/specs/bench-report-schema.md`` for the full key catalogue.
"""
from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Iterable, Iterator, Sequence

from . import SCHEMA_VERSION
from .criterion import CriterionIndex, FunctionData


class SchemaError(ValueError):
    """Report's ``schema_version`` is missing, unsupported, or mixed across an incompatible boundary."""


STREAMED_JOIN_SCHEMA = 3
"""First schema version whose ``iteration`` / ``end_to_end`` phases time a
streamed join with counted, never-materialised rows (issue #65)."""

FLAT_TUPLES_SCHEMA = 4
"""First schema version whose structures build from one flat tuple buffer
(issue #111): ``insertion``, ``copies`` and ``end_to_end`` time a different
input path and sort, HashTrie's ``space`` counts row ids into the buffer
instead of a ``Vec`` per tuple, and a lazy-expansion HashTrie's
``iteration``, which runs on a fresh build and times child expansion, times
Algorithm 2 grouping row ids and reading rows from the buffer."""

PER_QUERY_BUILD_SCHEMA = 5
"""First schema version whose queries load their relations into a flat
catalog and build, and time, only the indexes each reads (per-query index
builds): ``build`` replaces ``insertion`` and ``copies``, ``iteration``
excludes planning, ``end_to_end`` and ``space`` are per query, the
``column_orders`` axis is gone and ``index_rows`` is new."""

VALUES_SCHEMA = 6
"""First schema version whose measurements made without Criterion sit in
the report's ``values`` list: ``space`` is an exact entry there, never a
Criterion function, and ``bench probe`` reports add single-run times. No
metric changes meaning, so it is not in :data:`MEANING_CHANGES`, and v5 and
v6 reports load together."""

EXECUTED_QUERY_SCHEMA = 7
"""First schema version whose ``iteration`` and ``end_to_end`` exclude the
join's per-query setup: the query reaches the join as an ``ExecutedQuery``
built once, untimed, by ``prepare``, so no timed sample clones the query,
analyses it, checks its plan or maps its index names."""

SYSTEM_SCHEMA = 8
"""First schema version whose every row carries a ``system`` axis (``kermit``
or an external engine's name), and whose engine rows omit
``data_structure``, ``algorithm`` and every ``ds_*`` axis. No metric changes
meaning, so it is not in :data:`MEANING_CHANGES`, and v7 and v8 reports load
together."""

DUCKDB_INLINE_SCHEMA = 9
"""First schema version whose DuckDB rows read the loaded relations through
inlined subqueries: DuckDB's ``build`` copies no index's rows and prepares no
statement (up to v8 it was one ``CREATE TEMP TABLE`` per index and DuckDB's
planning), its ``iteration`` applies each index's filter itself, and its
``end_to_end`` is their sum. No metric of a kermit or Nemo row changes, so the
change is in :data:`SCOPED_MEANING_CHANGES`, not :data:`MEANING_CHANGES`. v9
also adds the opt-in ``planning`` phase, on kermit's cells and DuckDB."""

MEANING_CHANGES: tuple[tuple[int, str, tuple[str, ...]], ...] = (
    (
        STREAMED_JOIN_SCHEMA,
        "the iteration and end_to_end phases time a streamed, counted join",
        ("TreeTrie space", "ColumnTrie space", "HashTrie space"),
    ),
    (
        FLAT_TUPLES_SCHEMA,
        "every structure builds from one flat tuple buffer, which changes insertion, "
        "copies, end_to_end, HashTrie's space and lazy-expansion HashTrie's iteration",
        (
            "TreeTrie space",
            "ColumnTrie space",
            "bench run / bench join iteration outside lazy-expansion HashTrie cells",
        ),
    ),
    (
        PER_QUERY_BUILD_SCHEMA,
        "each query builds, and times, only the indexes it reads, so build replaces "
        "insertion and copies and iteration, end_to_end and space are measured per query",
        (),
    ),
    (
        EXECUTED_QUERY_SCHEMA,
        "iteration and end_to_end exclude the join's per-query setup (query clone, "
        "analysis, plan check and index map)",
        ("build", "space", "bench ds metrics"),
    ),
)
"""Every schema version from which a metric changed meaning: the version,
what changed, and the metrics that keep their meaning across it. Reports on
either side of one measure different things, so one load may not mix them. A
load that straddles several of these may compare only the metrics every
straddled version keeps."""


SCOPED_MEANING_CHANGES: tuple[tuple[int, str, str, str], ...] = (
    (
        DUCKDB_INLINE_SCHEMA,
        "system",
        "duckdb",
        "DuckDB's build, iteration and end_to_end read the loaded relations directly: "
        "build copies no index's rows and prepares no statement",
    ),
)
"""Every schema version from which the metrics of some rows only changed
meaning: the version, the axis and value that select those rows, and what
changed. One load may not hold such rows from both sides of the version; every
other row loads across it as before."""


@dataclass(frozen=True)
class CriterionGroupRef:
    """Pointer into ``target/criterion/`` produced by one bench function."""

    group: str
    function: str
    metric: str  # "time" | "space"


@dataclass(frozen=True)
class ValueEntry:
    """One measurement made without Criterion: a ``values`` entry.

    ``value`` is in the metric's unit, as Criterion's estimates are: ns for
    time, bytes for space. ``estimator`` says how it was taken: ``"exact"``
    for a deterministic quantity (a query's ``space``), ``"single"`` for one
    run's wall time (``bench probe``).
    """

    function: str
    metric: str  # "time" | "space"
    estimator: str  # "exact" | "single"
    value: float


@dataclass(frozen=True)
class BenchReport:
    """One ``--report-json`` array element. Constructed by :func:`load_reports`."""

    schema_version: int
    kind: str  # "join" | "ds" | "run"
    metadata: list[dict[str, str]]
    axes: dict[str, Any]
    criterion_groups: list[CriterionGroupRef]
    values: list[ValueEntry] = field(default_factory=list)
    source_path: Path = field(default_factory=Path)

    def axis(self, key: str, default: Any = None) -> Any:
        """Lookup an axis value by key (returns ``default`` if unset)."""
        return self.axes.get(key, default)

    def has_metric(self, metric: str) -> bool:
        """True iff a ``CriterionGroupRef`` or a ``values`` entry records ``metric``."""
        return any(g.metric == metric for g in self.criterion_groups) or any(
            v.metric == metric for v in self.values
        )


def _parse_one(obj: dict, source_path: Path) -> BenchReport:
    version = obj.get("schema_version")
    if not isinstance(version, int):
        raise SchemaError(f"{source_path}: missing or non-int schema_version")
    if version > SCHEMA_VERSION:
        raise SchemaError(
            f"{source_path}: schema_version {version} > supported {SCHEMA_VERSION}; "
            "upgrade kermit-lab or pin to an older bench output"
        )
    try:
        return BenchReport(
            schema_version=version,
            kind=obj["kind"],
            metadata=list(obj.get("metadata", [])),
            axes=dict(obj.get("axes", {})),
            criterion_groups=[
                CriterionGroupRef(
                    group=g["group"],
                    function=g["function"],
                    metric=g["metric"],
                )
                for g in obj.get("criterion_groups", [])
            ],
            values=[
                ValueEntry(
                    function=v["function"],
                    metric=v["metric"],
                    estimator=v["estimator"],
                    value=float(v["value"]),
                )
                for v in obj.get("values", [])
            ],
            source_path=source_path,
        )
    except (KeyError, TypeError) as exc:
        raise SchemaError(f"{source_path}: malformed report ({exc})") from exc


def _join_words(items: Sequence[str]) -> str:
    return items[0] if len(items) == 1 else ", ".join(items[:-1]) + " and " + items[-1]


def _refuse_mixed_schema(reports: Sequence[BenchReport]) -> None:
    straddled = [
        (boundary, change, comparable)
        for boundary, change, comparable in MEANING_CHANGES
        if any(r.schema_version < boundary for r in reports)
        and any(r.schema_version >= boundary for r in reports)
    ]
    if not straddled:
        _refuse_mixed_scoped_schema(reports)
        return
    boundary, change, _ = straddled[0]
    older = next(r for r in reports if r.schema_version < boundary)
    newer = next(r for r in reports if r.schema_version >= boundary)
    message = (
        f"refusing to mix schema_version {older.schema_version} ({older.source_path}) "
        f"with schema_version {newer.schema_version} ({newer.source_path}): from "
        f"v{boundary} {change}, so those values are not comparable with earlier reports."
    )
    for later, later_change, _ in straddled[1:]:
        message += f" This load also straddles v{later}, where {later_change}."
    kept = [m for m in straddled[0][2] if all(m in comparable for _, _, comparable in straddled)]
    if kept:
        message += (
            " Load each side separately, or (Python API) pass allow_mixed_schema=True "
            f"to compare {_join_words(kept)} only."
        )
    else:
        message += " Load each side separately: no metric is comparable across them all."
    raise SchemaError(message)


def _refuse_mixed_scoped_schema(reports: Sequence[BenchReport]) -> None:
    """Refuse rows whose metrics changed meaning at a version, when the load holds such rows
    from both sides of it (:data:`SCOPED_MEANING_CHANGES`)."""
    for boundary, axis, value, change in SCOPED_MEANING_CHANGES:
        scoped = [r for r in reports if r.axis(axis) == value]
        older = next((r for r in scoped if r.schema_version < boundary), None)
        newer = next((r for r in scoped if r.schema_version >= boundary), None)
        if older is None or newer is None:
            continue
        raise SchemaError(
            f"refusing to mix schema_version {older.schema_version} ({older.source_path}) "
            f"with schema_version {newer.schema_version} ({newer.source_path}): both hold "
            f"rows with {axis} = {value!r}, and from v{boundary} {change}, so those rows are "
            "not comparable with earlier ones. Load each side separately, or (Python API) "
            f"pass allow_mixed_schema=True and compare only the rows of another {axis}."
        )


def load_reports(
    paths: Iterable[Path], *, allow_mixed_schema: bool = False
) -> list[BenchReport]:
    """Load all reports from one or more JSON files; flattens the array shape.

    Raises :class:`SchemaError` when the reports straddle a version in
    :data:`MEANING_CHANGES`, or hold rows from both sides of a version in
    :data:`SCOPED_MEANING_CHANGES` whose metrics changed there, unless
    ``allow_mixed_schema`` is true.
    """
    out: list[BenchReport] = []
    for path in paths:
        with Path(path).open() as f:
            data = json.load(f)
        if not isinstance(data, list):
            raise SchemaError(f"{path}: top level must be a JSON array")
        for obj in data:
            out.append(_parse_one(obj, Path(path)))
    if not allow_mixed_schema:
        _refuse_mixed_schema(out)
    return out


# `materialize` is v8's opt-in metric: join, collect every full assignment, sort and count the
# distinct rows (kermit, DuckDB) or store the result trie (Nemo). It is a time phase like the rest.
# `planning` is v9's: the query planned again from its text, with no build and no join (kermit's
# cells: parse and `plan_query`; DuckDB: its statement prepared afresh).
TIME_PHASES: tuple[str, ...] = (
    "build", "insertion", "copies", "iteration", "end_to_end", "materialize", "planning",
)


def phase_of(function_id: str) -> str | None:
    """Return the time phase (``"build"`` / ``"insertion"`` / ``"copies"`` /
    ``"iteration"`` / ``"end_to_end"`` / ``"materialize"`` / ``"planning"``) if
    ``function_id`` encodes one.

    ``build`` is the v5 phase: a query's indexes, built from the flat
    catalog. ``insertion`` and ``copies`` are what v4 and earlier reports
    carry: ``copies`` is the reordered copies a query needed under
    ``--column-orders any``, emitted beside ``insertion`` when the plan
    needed one (#93).

    `bench ds` writes ``"{ds}/<phase>"``; `bench run` writes the bare
    ``"<phase>"``. Both end with the phase token, so a final-segment check
    covers both. (``end_to_end`` carries its K in the report's
    ``queries_per_build`` axis, never in the function id, so the
    final-segment rule holds for it too.) Space-metric functions
    (``"space/{rel}"`` etc.) return None and are filtered out by callers
    that only consume time-metric phases.
    """
    last = function_id.rsplit("/", 1)[-1]
    return last if last in TIME_PHASES else None


def iter_function_data(
    reports: Iterable[BenchReport], criterion_root: Path
) -> Iterator[tuple[BenchReport, CriterionGroupRef, FunctionData]]:
    """Yield ``(report, group_ref, FunctionData)`` for every Criterion function in ``reports``.

    Resolves each ``CriterionGroupRef`` against one :class:`CriterionIndex` of
    ``criterion_root`` and loads the per-function JSON. Missing on-disk
    artefacts raise :class:`FileNotFoundError` rather than being silently
    skipped — a stale-cargo-clean bug should fail loudly, not produce an empty
    plot.
    """
    index = CriterionIndex(criterion_root)
    for report in reports:
        for group_ref in report.criterion_groups:
            data = index.load(group_ref.group, group_ref.function)
            yield report, group_ref, data


def iter_values(
    reports: Iterable[BenchReport],
) -> Iterator[tuple[BenchReport, ValueEntry]]:
    """Yield ``(report, entry)`` for every ``values`` entry in ``reports``:
    the measurements made without Criterion, which need no
    ``criterion_root``."""
    for report in reports:
        for entry in report.values:
            yield report, entry
