import json

import pyarrow as pa
import pytest
from fastmob_vis import Chart, bar, from_spec, list_templates, register_template, scatter


@pytest.fixture
def table():
    return pa.table({"category": ["a", "b", "a"], "x": [1.0, 2.0, 3.0], "y": [2.0, 3.0, 1.0], "value": [1.0, 2.0, 3.0]})


def test_spec_builds_the_same_chart_as_the_constructor(table):
    chart = from_spec({"chart": "bar", "title": "T", "encode": {"category": "category", "value": "value"}}, table)

    assert isinstance(chart, Chart)
    assert chart.to_dict() == bar(table, category_col="category", value_col="value", title="T").to_dict()


def test_spec_reads_json_text_and_files(table, tmp_path):
    text = json.dumps({"chart": "scatter", "encode": {"x": "x", "y": "y"}})
    path = tmp_path / "spec.json"
    path.write_text(text)

    expected = scatter(table, x_col="x", y_col="y").to_dict()
    assert from_spec(text, table).to_dict() == expected
    assert from_spec(path, table).to_dict() == expected
    assert from_spec(str(path), table).to_dict() == expected


def test_template_sets_defaults_and_overrides_win(table):
    register_template("tiny", width=300, height="200px")
    spec = {"chart": "scatter", "encode": {"x": "x", "y": "y"}, "template": "tiny"}

    assert "tiny" in list_templates()
    assert from_spec(spec, table).width == "300px"
    assert from_spec(spec, table, width=450).width == "450px"
    assert from_spec({**spec, "width": 350}, table).width == "350px"  # spec option beats template


def test_unknown_chart_channel_template_and_option_are_rejected(table):
    ok = {"chart": "bar", "encode": {"category": "category", "value": "value"}}
    with pytest.raises(ValueError, match="unknown chart"):
        from_spec({"chart": "pie"}, table)
    with pytest.raises(ValueError, match="channel"):
        from_spec({**ok, "encode": {"category": "category", "value": "value", "z": "x"}}, table)
    with pytest.raises(ValueError, match="template"):
        from_spec({**ok, "template": "nope"}, table)
    with pytest.raises(ValueError, match="option"):
        from_spec(ok, table, colour="red")
    with pytest.raises(ValueError, match="no data"):
        from_spec(ok)


def test_register_template_rejects_unknown_options():
    with pytest.raises(ValueError, match="unknown template options"):
        register_template("bad", colour="red")


def test_ecdf_spec_accepts_a_second_sample():
    first, second = pa.table({"v": [1.0, 2.0]}), pa.table({"v": [3.0, 4.0]})
    chart = from_spec({"chart": "ecdf", "encode": {"value": "v"}, "labels": ["a", "b"]}, first, second=second)

    assert [s["name"] for s in chart.to_dict()["series"]] == ["a", "b"]


def test_axis_names_and_log_scale_are_applied_verbatim(table):
    chart = from_spec({"chart": "scatter", "encode": {"x": "x", "y": "y"}, "x_name": "jump (km)", "y_name": "p", "x_scale": "log"}, table)
    option = chart.to_dict()
    assert option["xAxis"]["name"] == "jump (km)" and option["yAxis"]["name"] == "p" and option["xAxis"]["type"] == "log"
    with pytest.raises(ValueError, match="x_scale"):
        from_spec({"chart": "scatter", "encode": {"x": "x", "y": "y"}, "x_scale": "sqrt"}, table)
