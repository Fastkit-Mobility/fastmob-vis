"""Declarative chart descriptions and templates.

A *spec* describes a chart in plain data (a ``dict``, or a JSON/YAML string or
file) instead of code: which kind of chart, which columns encode what, and a
title. A *template* is a named set of style defaults (palette, size, ...) that a
spec can reuse. ``from_spec`` turns a spec plus a dataframe into a
:class:`~fastmob_vis.charts.Chart`, so a figure can be described once, stored
next to a paper or a pipeline, and re-rendered with new data::

    spec = {
        "chart": "ecdf",
        "title": "Jump lengths",
        "encode": {"value": "jump_lengths"},
        "template": "paper",
    }
    chart = from_spec(spec, df)
    chart.to_svg("jump_lengths.svg")
"""

from __future__ import annotations

import copy
import dataclasses
import json
from collections.abc import Mapping
from pathlib import Path
from typing import Any

from . import charts as _charts
from .brand import PALETTES
from .charts import Chart

# Chart kind -> (constructor, {spec encoding channel: constructor keyword}).
_KINDS: dict[str, tuple[Any, dict[str, str]]] = {
    "ecdf": (_charts.ecdf, {"value": "value_col"}),
    "bar": (_charts.bar, {"category": "category_col", "value": "value_col", "series": "series_col"}),
    "scatter": (_charts.scatter, {"x": "x_col", "y": "y_col", "series": "series_col"}),
    "heatmap": (_charts.heatmap, {"x": "x_col", "y": "y_col", "value": "value_col"}),
    "boxplot": (_charts.boxplot, {"category": "category_col", "value": "value_col", "series": "series_col"}),
}

# Options a template or a spec may set, on top of the encodings.
_STYLE_KEYS = ("title", "palette", "width", "height", "bundle_libs", "display")
# Options that only some chart kinds accept.
# Post-construction axis tweaks that apply to every chart kind (names are used verbatim, not upper-cased).
_AXIS_KEYS = ("x_name", "y_name", "x_scale")
_EXTRA_KEYS = {"ecdf": ("x_label", "x_unit", "cdf_cutoff", "labels", "second")}

_TEMPLATES: dict[str, dict[str, Any]] = {
    "default": {},
    "paper": {"palette": {**PALETTES["warm"], "bg": "#ffffff", "grid": "#e3e0d8", "observed": "#22344d", "axis": "#22344d"}, "width": 270, "height": "200px", "bundle_libs": False, "display": "svg"},
    "notebook": {"palette": "warm", "width": 600, "height": "420px"},
    "wide": {"palette": "warm", "width": "100%", "height": "380px"},
}


def register_template(name: str, **options: Any) -> None:
    """Register (or replace) a named template.

    Parameters
    ----------
    name : str
        Template name, used as ``"template": name`` in a spec.
    **options
        Any of ``palette``, ``width``, ``height``, ``bundle_libs``, ``display``, or ``title``.
    """
    unknown = set(options) - set(_STYLE_KEYS)
    if unknown:
        raise ValueError(f"unknown template options: {sorted(unknown)}; choose from {list(_STYLE_KEYS)}")
    _TEMPLATES[name] = dict(options)


def list_templates() -> list[str]:
    """Names of the available templates."""
    return sorted(_TEMPLATES)


def load_spec(spec: Mapping[str, Any] | str | Path) -> dict[str, Any]:
    """Read a spec from a mapping, a JSON/YAML string, or a ``.json``/``.yaml``/``.yml`` file."""
    if isinstance(spec, Mapping):
        return dict(spec)
    text = Path(spec).read_text() if isinstance(spec, Path) or (isinstance(spec, str) and Path(spec).is_file()) else str(spec)
    try:
        loaded = json.loads(text)
    except json.JSONDecodeError:
        try:
            import yaml  # optional dependency
        except ImportError as exc:
            raise ValueError("spec is not valid JSON, and PyYAML is not installed to read it as YAML") from exc
        loaded = yaml.safe_load(text)
    if not isinstance(loaded, Mapping):
        # Preserve the exception for invalid spec contents.
        raise ValueError("a spec must describe a mapping with at least a 'chart' key")  # noqa: TRY004
    return dict(loaded)


def from_spec(
    spec: Mapping[str, Any] | str | Path,
    data: Any = None,
    *,
    template: str | None = None,
    **overrides: Any,
) -> Chart:
    """Build a chart from a declarative description.

    Parameters
    ----------
    spec : mapping, str or pathlib.Path
        The chart description. Keys: ``chart`` (``ecdf``, ``bar``, ``scatter``, ``heatmap`` or ``boxplot``),
        ``encode`` (channel -> column, e.g. ``{"x": "lng", "y": "lat"}``), ``x_name`` / ``y_name`` (axis names, used as written) and ``x_scale`` (``"linear"`` or ``"log"``), ``template`` (a template name) and any
        style option (``title``, ``palette``, ``width``, ``height``, ...). A string is read as JSON or YAML, or as
        the path of such a file.
    data : dataframe, optional
        Eager dataframe of any Narwhals-supported backend. ``spec["data"]`` is used when it is omitted.
    template : str, optional
        Template name; it takes precedence over ``spec["template"]``.
    **overrides
        Style options that take precedence over both the template and the spec. For ``ecdf``,
        ``second=<dataframe>`` adds the comparison sample (same value column).

    Returns
    -------
    Chart
        The same immutable chart object the constructors return.

    Raises
    ------
    ValueError
        If the chart kind, a channel, a template or an option is unknown, or an encoding is missing.
    """
    desc = load_spec(spec)
    kind = desc.get("chart")
    if kind not in _KINDS:
        raise ValueError(f"unknown chart {kind!r}; choose from {sorted(_KINDS)}")
    factory, channels = _KINDS[kind]
    frame = desc.get("data") if data is None else data
    if frame is None:
        raise ValueError("no data: pass `data` or put a dataframe under spec['data']")

    name = template or desc.get("template") or "default"
    if name not in _TEMPLATES:
        raise ValueError(f"unknown template {name!r}; choose from {list_templates()}")

    encode = dict(desc.get("encode", {}))
    unknown = set(encode) - set(channels)
    if unknown:
        raise ValueError(f"{kind} has no channel(s) {sorted(unknown)}; choose from {sorted(channels)}")
    kwargs = {channels[channel]: column for channel, column in encode.items()}

    allowed = set(_STYLE_KEYS) | set(_EXTRA_KEYS.get(kind, ()))
    options = {**_TEMPLATES[name], **{k: v for k, v in desc.items() if k in allowed}, **overrides}
    unknown = set(options) - allowed
    if unknown:
        raise ValueError(f"unknown option(s) for {kind}: {sorted(unknown)}")
    chart = factory(frame, **kwargs, **options)
    return _tweak_axes(chart, {k: desc[k] for k in _AXIS_KEYS if k in desc})


def _tweak_axes(chart: Chart, tweaks: dict[str, Any]) -> Chart:
    if not tweaks:
        return chart
    option = copy.deepcopy(chart._option)
    for axis, key in (("xAxis", "x_name"), ("yAxis", "y_name")):
        if key in tweaks and isinstance(option.get(axis), dict):
            option[axis]["name"] = tweaks[key]
    if tweaks.get("x_scale") == "log" and isinstance(option.get("xAxis"), dict):
        option["xAxis"]["type"] = "log"
    elif "x_scale" in tweaks and tweaks["x_scale"] not in ("linear", "log"):
        raise ValueError("x_scale must be 'linear' or 'log'")
    return dataclasses.replace(chart, _option=option)
