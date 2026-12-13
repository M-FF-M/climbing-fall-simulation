"""Plot physics-step events from the five-draw SLS refinement study."""
import csv
import gzip
import json
from pathlib import Path

from matplotlib.ticker import MaxNLocator
from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
DATA = HERE.parents[2] / "scenarios/comparisons/frictionless-convergence"


def panel(runs, filename, event, quantity, scale, label):
    p = LatexPlot()
    values = []
    for segments, color, line, marker in ((70, "sectionblue", "-", "o"), (140, "tumOrange", "--", "s")):
        rows = sorted((r for r in runs.values() if r["initial_material_segments"] == segments),
                      key=lambda r: r["step_s"])
        xs = [r["step_s"] * 1e6 for r in rows]
        ys = [r[event][quantity] * scale for r in rows]
        values.extend(ys)
        p.plot(xs, ys, color=color, linestyle=line, linewidth=1)
        p.scatter(xs, ys, color=color, marker=marker, tex_markersize=3.5)
    padding = 0.1 * (max(values) - min(values))
    low, high = min(values) - padding, max(values) + padding
    ticks = MaxNLocator(nbins=4).tick_values(low, high)
    p.xlim(1.7, 10.8)
    p.ylim(low, high)
    p.xlabel(r"Solver step ($\mu$s)")
    p.ylabel(label)
    p.tex_xticks([2.5, 5, 10])
    p.tex_yticks([round(float(t), 6) for t in ticks if low <= t <= high])
    p.tex_axes_at_lower_bounds()
    p.tex_width(6)
    p.tex_height(3.2)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / f"convergence-{filename}.tex"))
    p.show_tex()


def catch_profile(runs):
    """Resolve the two nearby crests whose ordering changes between meshes."""
    with gzip.open(DATA / "channels.csv.gz", "rt", encoding="ascii", newline="") as src:
        rows = [r for r in csv.DictReader(src) if 1.50 <= float(r["time_s"]) <= 1.585]
    p = LatexPlot()
    times = [float(r["time_s"]) for r in rows]
    for n, color, line, marker in ((70, "sectionblue", "-", "o"), (140, "tumOrange", "--", "s")):
        run = f"{n}seg-2.5us"
        force = [float(r[f"{run}_climber_rope_force_N"]) / 1000 for r in rows]
        p.plot(times, force, color=color, linestyle=line, linewidth=1, pathtolerance=0.005)
        peak = runs[run]["firstImpact"]
        p.scatter([peak["time_s"]], [peak["force_N"] / 1000], color=color, marker=marker, tex_markersize=5)
    p.xlabel("$t$ (s)")
    p.ylabel("Climber rope force (kN)")
    p.xlim(1.50, 1.585)
    p.ylim(1.65, 2.18)
    p.tex_xticks([1.50, 1.52, 1.54, 1.56, 1.58])
    p.tex_yticks([1.7, 1.8, 1.9, 2.0, 2.1])
    p.tex_axes_at_lower_bounds()
    p.tex_width(11.6)
    p.tex_height(4.0)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / "convergence-crests.tex"))
    p.show_tex()


if __name__ == "__main__":
    results = json.loads((DATA / "summary.json").read_text(encoding="utf-8"))
    panel(results, "force", "firstImpact", "force_N", 0.001, "Peak force (kN)")
    panel(results, "time", "firstImpact", "time_s", 1, "Peak time (s)")
    panel(results, "bottom", "firstBottom", "height_m", 1, "Low point (m)")
    panel(results, "rebound", "firstRebound", "height_m", 1, "Rebound apex (m)")
    catch_profile(results)
