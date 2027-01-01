# fastmob-vis

Narwhals-native ECharts visualizations for [fastmob](https://github.com/Fastkit-Mobility/fastmob)
mobility-analysis results.

This is an optional add-on to `fastmob` with its own repository and its own
wheel, so a plain `pip install fastmob` never has to build or depend on it.

## Installation

```bash
pip install fastmob[vis]
```

or standalone:

```bash
pip install fastmob-vis
```

For development from source:

```bash
git clone https://github.com/Fastkit-Mobility/fastmob-vis.git
cd fastmob-vis
uv sync --extra dev
env -u CONDA_PREFIX uv run --extra dev maturin develop
```

## Example

Through Fastmob's stable public facade:

```python
import pyarrow as pa
from fastmob import vis

first = pa.table({"jump_lengths": [[0.8, 1.2], [2.4]]})
second = pa.table({"jump_lengths": [[0.7, 1.4], [2.1]]})
chart = vis.ecdf(first, value_col="jump_lengths", second=second)
chart
```

Generic constructors are available as `ecdf`, `bar`, `heatmap`, `scatter`, and
`boxplot`. They accept any Narwhals-compatible eager dataframe and explicit
field mappings. The result is an immutable `Chart`, which can be rendered or
exported:

```python
chart.to_html("chart.html")
chart.to_svg("chart.svg")
```

In Jupyter, `Chart` renders with ECharts. For web servers, use `chart.to_dict()`.
`Chart.render()` returns the lower-level `EChartsFigure` when needed.

`fastmob-vis` is a clean break from its former legacy API. It does not provide
Folium or Matplotlib maps, and it has dropped their dependencies. The old
measure-specific `plot_*` functions are gone too.

## Development Checks

```bash
uv run pytest
uv run ruff check
```

A Vale check for Markdown prose runs in CI on pull requests. To run it locally
with [pre-commit](https://pre-commit.com/):

```bash
pre-commit run vale-ai-tells --all-files
```

## Release

Configure a PyPI trusted publisher for the `fastmob-vis` project that permits
the repository's `fastmob-vis release` workflow in the `pypi` environment.
Publish a compatible Fastmob release first. After CI passes, create a
`fastmob-vis-v<version>` tag
matching the package version; the workflow builds, attests, releases, and
publishes only the visualization artifacts.

## License

`fastmob-vis` is released under the same [BSD-3-Clause License](https://github.com/Fastkit-Mobility/fastmob-vis/blob/main/LICENSE)
as `fastmob`. It bundles a few third-party JS/CSS
libraries for standalone chart rendering. See
[`THIRD_PARTY_NOTICES.md`](https://github.com/Fastkit-Mobility/fastmob-vis/blob/main/THIRD_PARTY_NOTICES.md) for their licenses.
