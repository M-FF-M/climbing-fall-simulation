"""Plot the complete static gauge history and the approach to the final reading."""
import csv
import gzip
import json
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
DATA = HERE.parents[2] / "scenarios/comparisons/static-elongation"


def main():
    summary = json.loads((DATA / "summary.json").read_text())
    with gzip.open(DATA / "gauge.csv.gz", "rt", encoding="ascii", newline="") as stream:
        rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(stream)]
    start = summary["schedule_time_s_load_kg"][-2][0]
    detail = [r for r in rows if start - 0.5 <= r["time_s"] <= start + 1.5]
    history, lag = LatexPlot(), LatexPlot()
    for engine, color, style in (("rust", "sectionblue", "-"), ("js", "tumOrange", "--")):
        column = engine + "_jaw_m"
        history.plot([r["time_s"] for r in rows],
                     [1000 * (r[column] - summary["rest_length_m"]) for r in rows],
                     color=color, linestyle=style, linewidth=1.2)
        lag.plot([r["time_s"] - start for r in detail],
                 [1000 * (r["sls_equilibrium_jaw_m"] - r[column]) for r in detail],
                 color=color, linestyle=style, linewidth=1.2)
    history.scatter(summary["reading_times_s"],
                    [1000 * (summary["rust"][k] - summary["rest_length_m"]) for k in ("jaw5_m", "jaw80_m")],
                    marker="D", color="black", tex_markersize=3)
    for plot, name, xlabel, ylabel, xticks, yticks, ylim in (
            (history, "history", "$t$ (s)", "Jaw extension (mm)", [0, 300, 600, 940], [0, 50, 100, 150], (-4, 165)),
            (lag, "lag", "$t-880$ (s)", "Length lag (mm)", [-0.5, 0, 0.5, 1, 1.5], [0, 0.5, 1], (-0.03, 1.08))):
        plot.xlabel(xlabel)
        plot.ylabel(ylabel)
        plot.xlim(xticks[0], xticks[-1])
        plot.ylim(*ylim)
        plot.tex_xticks(xticks)
        plot.tex_yticks(yticks)
        plot.tex_axes_at_lower_bounds()
        plot.tex_width(6)
        plot.tex_height(3.2)
        plot.tex_code_length(1)
        plot.tex_save_to_file(str(HERE / f"static-comparison-{name}.tex"))
        plot.show_tex()


if __name__ == "__main__":
    main()
