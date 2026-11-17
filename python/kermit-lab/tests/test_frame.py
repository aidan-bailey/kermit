"""Loader: wildcard-wide optimization-axis ingest + samples/opt helpers.

Fixture composition (see ``conftest.py``):
- 6 ``run`` reports (TreeTrie, ColumnTrie × 3 sizes for triangle), each with 3
  criterion groups (insertion + iteration + space) → 18 summary rows.
- 2 ``run`` reports (TreeTrie × {chain, star}, single size 100), each with 1
  criterion group (iteration only) → 2 summary rows.
Total: 20 summary rows; 200 sample rows (20 functions × 10 samples each).
"""
from __future__ import annotations

import json
from pathlib import Path

import pandas as pd
import pytest

from kermit_lab.frame import (
    build_of,
    discover_opt_columns,
    load,
    load_samples,
    threads_of,
)
from kermit_lab.loader import SchemaError


@pytest.fixture
def df(fixture_tree):
    return load(fixture_tree["paths"], fixture_tree["criterion_root"])


@pytest.fixture
def samples(fixture_tree):
    return load_samples(fixture_tree["paths"], fixture_tree["criterion_root"])


def test_load_returns_dataframe(df):
    assert isinstance(df, pd.DataFrame)
    assert len(df) == 20


def test_summary_columns_present(df):
    expected = {
        "kind", "metric", "phase", "estimator",
        "data_structure", "algorithm", "query", "benchmark", "relation_path",
        "tuples", "arity", "relations", "relation_bytes",
        "verified",
        "mean_ns", "mean_lo", "mean_hi", "mean_se",
        "median_ns", "median_lo", "median_hi",
        "source_path", "criterion_group", "criterion_function",
    }
    assert expected.issubset(df.columns)


def test_phase_column_populated(df):
    # Time rows must have insertion or iteration; space rows must have NA.
    time_rows = df[df.metric == "time"]
    space_rows = df[df.metric == "space"]
    assert set(time_rows.phase.dropna().unique()) == {"insertion", "iteration"}
    assert space_rows.phase.isna().all()


def test_metric_column_values(df):
    assert set(df.metric.unique()) == {"time", "space"}


def test_tuples_is_nullable_int64(df):
    assert str(df.tuples.dtype) == "Int64"
    # The fixture sets tuples on every report, so no NAs expected here.
    assert not df.tuples.isna().any()
    assert set(df.tuples.dropna().unique()) == {10, 100, 1000}


def test_unknown_axes_become_pdNA(df):
    # The fixture never sets `arity` or `relations`, so those columns are
    # entirely NA but still present (and Int64-typed).
    assert df.arity.isna().all()
    assert df.relations.isna().all()
    assert str(df.arity.dtype) == "Int64"


def test_estimates_are_finite_floats(df):
    for col in ("mean_ns", "mean_lo", "mean_hi", "median_ns"):
        assert df[col].dtype.kind == "f"
        assert df[col].notna().all()


def test_load_samples_shape(samples):
    assert isinstance(samples, pd.DataFrame)
    # 20 functions × 10 samples each = 200 rows.
    assert len(samples) == 200


def test_per_iter_ns_matches_total_over_iters(samples):
    # Constructed invariant: per_iter_ns == total_ns / iters.
    expected = samples.total_ns / samples.iters
    pd.testing.assert_series_equal(samples.per_iter_ns, expected, check_names=False)


def test_samples_join_keys_in_summary(df, samples):
    # Every (group, function) in samples must exist in summary.
    sample_keys = set(zip(samples.criterion_group, samples.criterion_function))
    summary_keys = set(zip(df.criterion_group, df.criterion_function))
    assert sample_keys.issubset(summary_keys)


def test_load_accepts_glob_string(fixture_tree):
    # A bare glob pattern as a single string should expand to every match,
    # matching what every README snippet and notebook implies.
    pattern = str(fixture_tree["reports_dir"] / "*.json")
    df = load(pattern, fixture_tree["criterion_root"])
    assert len(df) == 20  # same as test_load_returns_dataframe


def test_load_raises_when_glob_matches_nothing(fixture_tree):
    import pytest as _pytest
    with _pytest.raises(FileNotFoundError, match="no files match"):
        load(str(fixture_tree["reports_dir"] / "missing-*.json"), fixture_tree["criterion_root"])


def test_load_accepts_single_path_string(fixture_tree):
    one_path = str(fixture_tree["paths"][0])
    df = load(one_path, fixture_tree["criterion_root"])
    assert len(df) >= 1  # one report → ≥1 criterion_group rows


# --- New Task 2 tests: optimization-axis ingest ---


def test_optimization_axes_become_columns(fixture_opt_tree) -> None:
    df = load(fixture_opt_tree["paths"], fixture_opt_tree["criterion_root"])
    assert "ds_layout_hasher" in df.columns
    assert "ds_config_load_factor" in df.columns
    assert set(df["ds_layout_hasher"].dropna()) == {"sip", "fx"}
    # config value stays float-valued
    assert set(df["ds_config_load_factor"].dropna()) == {0.5, 0.7}


def test_conventional_run_has_no_opt_columns(fixture_tree) -> None:
    df = load(fixture_tree["paths"], fixture_tree["criterion_root"])
    assert discover_opt_columns(df) == []


def test_default_backfill_applied(fixture_tree) -> None:
    # fixture_tree has no ds_layout_hasher; default must NOT fabricate a column.
    df = load(fixture_tree["paths"], fixture_tree["criterion_root"])
    assert "ds_layout_hasher" not in df.columns


_HASH_TRIE_AXES = [
    "ds_layout_hasher", "ds_layout_pruning", "ds_layout_expansion", "ds_config_load_factor",
]


def test_hash_trie_axes_stay_off_sorted_trie_rows(fixture_sweep_tree) -> None:
    """TreeTrie and ColumnTrie have no hasher, pruning, expansion or load factor (#85)."""
    df = load(fixture_sweep_tree["paths"], fixture_sweep_tree["criterion_root"])
    sorted_tries = df[df["data_structure"].isin(["TreeTrie", "ColumnTrie"])]
    assert len(sorted_tries) == 4
    assert sorted_tries[_HASH_TRIE_AXES].isna().all().all()


def test_hash_trie_reports_without_the_axes_are_back_filled(fixture_sweep_tree) -> None:
    df = load(fixture_sweep_tree["paths"], fixture_sweep_tree["criterion_root"])
    old = df[df["source_path"].str.endswith("run-HashTrie-old.json")]
    assert len(old) == 2
    assert (old["ds_layout_hasher"] == "sip").all()
    assert (old["ds_layout_pruning"] == "off").all()
    assert (old["ds_layout_expansion"] == "eager").all()
    assert (old["ds_config_load_factor"] == 0.7).all()
    hash_trie = df[df["data_structure"] == "HashTrie"]
    assert set(hash_trie["ds_layout_hasher"]) == {"sip", "fx"}


def test_discover_opt_columns(fixture_opt_tree) -> None:
    df = load(fixture_opt_tree["paths"], fixture_opt_tree["criterion_root"])
    cols = discover_opt_columns(df)
    assert "ds_layout_hasher" in cols
    assert "ds_config_load_factor" in cols


def test_load_samples_unchanged(fixture_tree) -> None:
    s = load_samples(fixture_tree["paths"], fixture_tree["criterion_root"])
    assert {"criterion_group", "criterion_function", "per_iter_ns"} <= set(s.columns)


# --- end-to-end metric: phase + queries_per_build/optimiser axes ---


def test_end_to_end_phase_populated(fixture_end_to_end_tree) -> None:
    df = load(fixture_end_to_end_tree["paths"], fixture_end_to_end_tree["criterion_root"])
    # Every fixture function ends in the end_to_end token, so no NA phases.
    assert set(df.phase.dropna().unique()) == {"end_to_end"}
    assert not df.phase.isna().any()


def test_queries_per_build_column(fixture_end_to_end_tree) -> None:
    df = load(fixture_end_to_end_tree["paths"], fixture_end_to_end_tree["criterion_root"])
    assert "queries_per_build" in df.columns
    assert str(df.queries_per_build.dtype) == "Int64"
    assert set(df.queries_per_build.dropna().unique()) == {1, 4}


def test_optimiser_axis_reaches_frame(fixture_end_to_end_tree) -> None:
    # The optimiser axis has been written by the Rust side since 93be8f5;
    # it must surface as a string column, not be silently dropped.
    df = load(fixture_end_to_end_tree["paths"], fixture_end_to_end_tree["criterion_root"])
    assert "optimiser" in df.columns
    assert set(df.optimiser.dropna().unique()) == {"lexicographic"}


def test_column_orders_axis_reaches_frame(fixture_end_to_end_tree) -> None:
    df = load(fixture_end_to_end_tree["paths"], fixture_end_to_end_tree["criterion_root"])
    assert "column_orders" in df.columns
    assert set(df.column_orders.dropna().unique()) == {"any"}


def test_column_orders_backfills_stored_on_legacy_join_reports(fixture_tree) -> None:
    # Reports from before #93 carry no `column_orders`; every join then ran
    # `stored`, so the loader fills it on join rows.
    df = load(fixture_tree["paths"], fixture_tree["criterion_root"])
    assert set(df.schema_version.unique()) == {2}
    assert set(df.column_orders.dropna().unique()) == {"stored"}
    raw = load(fixture_tree["paths"], fixture_tree["criterion_root"], apply_defaults=False)
    assert raw.column_orders.isna().all()


def test_v5_reports_carry_index_rows_and_no_column_orders(fixture_per_query_tree) -> None:
    df = load(fixture_per_query_tree["paths"], fixture_per_query_tree["criterion_root"])
    assert str(df.index_rows.dtype) == "Int64"
    assert set(df.index_rows.dropna().unique()) == {9}
    assert str(df.schema_version.dtype) == "Int64"
    assert set(df.schema_version.unique()) == {5}
    assert set(df.loc[df.metric == "time", "phase"]) == {"build", "iteration"}
    assert df.loc[df.metric == "space", "phase"].isna().all()


def test_v5_join_rows_are_not_back_filled_as_stored(fixture_per_query_tree) -> None:
    """A v5 report has no `column_orders` axis; the pre-#93 back-fill would
    label it `stored`, which it never ran."""
    df = load(fixture_per_query_tree["paths"], fixture_per_query_tree["criterion_root"])
    assert "column_orders" in df.columns
    assert df.column_orders.isna().all()


def test_index_rows_is_missing_before_v5(fixture_tree) -> None:
    df = load(fixture_tree["paths"], fixture_tree["criterion_root"])
    assert "index_rows" in df.columns
    assert df.index_rows.isna().all()


def test_queries_per_build_na_for_legacy_reports(fixture_tree) -> None:
    # Reports that predate the end-to-end metric carry no queries_per_build
    # axis; the column must still exist (NA-filled), so old and new report
    # sets concatenate cleanly in one frame.
    df = load(fixture_tree["paths"], fixture_tree["criterion_root"])
    assert "queries_per_build" in df.columns
    assert df.queries_per_build.isna().all()


def test_verified_column_is_nullable_boolean(verified_tree):
    df = load(verified_tree["paths"], verified_tree["criterion_root"])
    assert "verified" in df.columns
    assert str(df["verified"].dtype) == "boolean"
    by_group = df.set_index("criterion_group")["verified"]
    assert bool(by_group["run/triangle/triangle/TreeTrie/LeapfrogTriejoin/v"]) is True
    assert pd.isna(by_group["run/triangle/triangle/TreeTrie/LeapfrogTriejoin/nv"])


def _bare_report(path: Path, version: int) -> Path:
    path.write_text(json.dumps([{"schema_version": version, "kind": "run",
                                 "metadata": [], "axes": {}, "criterion_groups": []}]))
    return path


def test_load_refuses_mixed_schema_and_passes_the_escape_hatch(tmp_path: Path) -> None:
    paths = [_bare_report(tmp_path / "v2.json", 2), _bare_report(tmp_path / "v3.json", 3)]
    with pytest.raises(SchemaError, match="refusing to mix"):
        load(paths, criterion_root=tmp_path)
    with pytest.raises(SchemaError, match="refusing to mix"):
        load_samples(paths, criterion_root=tmp_path)
    assert len(load_samples(paths, criterion_root=tmp_path, allow_mixed_schema=True)) == 0


def test_threads_column_is_derived_from_the_build_mode(fixture_parallel_build_tree) -> None:
    df = load(fixture_parallel_build_tree["paths"], fixture_parallel_build_tree["criterion_root"])
    assert str(df["threads"].dtype) == "Int64"
    columns = list(df.columns)
    assert columns[columns.index("ds_build_mode") + 1] == "threads"
    by_mode = df.groupby("ds_build_mode")["threads"]
    assert by_mode.apply(lambda t: t.isna().all())["serial"]
    assert by_mode.apply(lambda t: t.isna().all())["bulk"]
    assert set(by_mode.first().dropna()) == {2, 4}
    assert (df.loc[df["ds_build_mode"] == "parallel:4", "threads"] == 4).all()


@pytest.mark.parametrize("apply_defaults", [True, False])
def test_load_reads_a_hash_tries_old_serial_as_incremental(
    fixture_serial_build_tree, apply_defaults: bool
) -> None:
    """The rename is not a default, so it holds without the back-fill too; a
    TreeTrie's ``serial`` is a different build and keeps its name."""
    df = load(
        fixture_serial_build_tree["paths"],
        fixture_serial_build_tree["criterion_root"],
        apply_defaults=apply_defaults,
    )
    assert df.set_index("data_structure")["ds_build_mode"].to_dict() == {
        "HashTrie": "incremental", "TreeTrie": "serial",
    }


def test_threads_of_reads_only_well_formed_threaded_modes() -> None:
    assert threads_of("parallel:8") == 8
    assert threads_of("parallel:1024") == 1024
    assert threads_of("presized:4") == 4
    assert threads_of("presized:1024") == 1024
    # `"²".isdigit()` holds but `int("²")` raises, so a Unicode digit must not get through.
    for not_a_thread_count in (
        "serial", "bulk", "incremental", "parallel:", "parallel:x", "parallel:2x",
        "parallel:-1", "parallel:²", "presized:", "presized:x", pd.NA, None, float("nan"),
    ):
        assert threads_of(not_a_thread_count) is None, not_a_thread_count


def test_build_of_names_exactly_the_modes_threads_of_reads() -> None:
    assert build_of("parallel:8") == "parallel"
    assert build_of("presized:1024") == "presized"
    for mode in (
        "parallel:8", "presized:4", "serial", "bulk", "incremental", "radix:8",
        "parallel:", "presized:x", "parallel:²", pd.NA, None, float("nan"),
    ):
        assert (build_of(mode) is None) == (threads_of(mode) is None), mode


def test_criterion_rows_carry_the_criterion_estimator(df):
    assert set(df["estimator"]) == {"criterion"}


def test_values_become_summary_rows(fixture_values_tree):
    df = load(fixture_values_tree["paths"], fixture_values_tree["criterion_root"])
    # run: two Criterion functions and one value; probe: three values.
    assert len(df) == 6
    assert set(df["estimator"]) == {"criterion", "exact", "single"}
    criterion = df[df["estimator"] == "criterion"]
    assert set(criterion["phase"]) == {"build", "iteration"}
    assert criterion["criterion_function"].notna().all()


def test_an_exact_value_is_its_own_zero_width_interval(fixture_values_tree):
    df = load(fixture_values_tree["paths"], fixture_values_tree["criterion_root"])
    space = df[df["metric"] == "space"]
    assert len(space) == 2
    assert set(space["estimator"]) == {"exact"}
    for column in ("mean_ns", "mean_lo", "mean_hi", "median_ns", "median_lo", "median_hi"):
        assert (space[column] == 6400.0).all(), column
    assert (space["mean_se"] == 0.0).all()
    assert space["phase"].isna().all()
    assert space["criterion_group"].isna().all()


def test_a_single_run_has_a_phase_and_no_interval(fixture_values_tree):
    df = load(fixture_values_tree["paths"], fixture_values_tree["criterion_root"])
    single = df[df["estimator"] == "single"].set_index("phase")
    assert single.loc["build", "mean_ns"] == 450.0
    assert single.loc["iteration", "median_ns"] == 150.0
    assert single["mean_lo"].isna().all()
    assert single["mean_se"].isna().all()
    assert set(single["kind"]) == {"probe"}


def test_plan_and_answer_rows_are_typed_columns(fixture_values_tree):
    df = load(fixture_values_tree["paths"], fixture_values_tree["criterion_root"])
    assert set(df["plan"]) == {"X, Y, Z"}
    assert str(df["answer_rows"].dtype) == "Int64"
    assert set(df["answer_rows"]) == {3}


def test_join_order_axis_survives_load(fixture_values_tree):
    for path in fixture_values_tree["paths"]:
        reports = json.loads(path.read_text())
        for report in reports:
            report["axes"]["join_order"] = "cost-based"
        path.write_text(json.dumps(reports))
    df = load(fixture_values_tree["paths"], fixture_values_tree["criterion_root"])
    assert "join_order" in df.columns
    assert set(df["join_order"].dropna().unique()) == {"cost-based"}
    assert df["join_order"].notna().all()
