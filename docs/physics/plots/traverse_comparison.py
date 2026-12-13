"""Reproduce the tip history and front-view rope profiles for the grounded traverse."""
import csv
import gzip
import json
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
DATA = HERE.parents[2] / "scenarios/comparisons/free-ends"
STYLES = [("bend", "sectionblue", "-"), ("hinge", "black", ":"), ("js", "tumOrange", "--")]


def save(plot, name, width, height):
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(width)
    plot.tex_height(height)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / f"traverse-{name}.tex"))
    plot.show_tex()


def main():
    with gzip.open(DATA / "channels.csv.gz", "rt", encoding="ascii", newline="") as src:
        rows = list(csv.DictReader(src))
    heights = LatexPlot()
    for label, color, style in STYLES:
        samples = [(float(r["time_s"]), float(r[label + "_tip_y_m"])) for r in rows
                   if r[label + "_tip_y_m"] and float(r["time_s"]) <= 8]
        t, y = zip(*samples)
        heights.plot(t, y, color=color, linestyle=style, linewidth=1.1, pathtolerance=0.005)
    heights.xlabel("Time (s)")
    heights.ylabel("Tip height (m)")
    heights.xlim(0, 8)
    heights.ylim(-0.1, 10.2)
    heights.tex_xticks([0, 2, 4, 6, 8])
    heights.tex_yticks([0, 2, 4, 6, 8, 10])
    save(heights, "heights", 11.5, 3.4)

    shapes = json.loads((DATA / "centrelines.json").read_text(encoding="utf-8"))
    for ms in (1500, 3000, 5000):
        plot = LatexPlot()
        for label, color, style in STYLES:
            pts = shapes[label][str(ms)]
            z, y = [p[2] for p in pts], [p[1] for p in pts]
            plot.plot(z, y, color=color, linestyle=style, linewidth=1, pathtolerance=0.0005)
            plot.plot(z[-1:], y[-1:], color=color, marker="o", tex_markersize=3)
        plot.xlabel("$z$ (m)")
        plot.ylabel("$y$ (m)")
        plot.xlim(-3, 2.5)
        plot.ylim(-0.3, 10)
        plot.tex_xticks([-2, 0, 2])
        plot.tex_yticks([0, 5, 10])
        save(plot, f"shape-{ms}", 3.3, 6.18)  # same number of centimetres per physical metre


if __name__ == "__main__":
    main()
