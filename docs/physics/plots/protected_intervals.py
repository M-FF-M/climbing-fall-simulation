"""Reproduce the two protected-span load plots and the convergence table."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def graph(groups, field, ylabel, bounds, ticks, filename):
    p = LatexPlot()
    for dt, color, style in [(2.0, "sectionblue", "-"), (0.25, "tumOrange", "--"),
                             (0.015625, "black", ":")]:
        rows = groups[dt]
        p.plot([r["time_ms"] for r in rows], [r[field] for r in rows],
               color=color, linestyle=style, linewidth=1.1)
    p.xlabel("$t$ (ms)")
    p.ylabel(ylabel)
    p.xlim(0, 60)
    p.ylim(*bounds)
    p.tex_xticks([0, 20, 40, 60])
    p.tex_yticks(ticks)
    p.tex_axes_at_lower_bounds()
    p.tex_width(4.9)
    p.tex_height(2.8)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / filename))
    p.show_tex()


if __name__ == "__main__":
    run = subprocess.run(["cargo", "run", "--release", "--locked", "--offline", "--quiet",
                          "-p", "fall-core", "--example", "protected_intervals"],
                         cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    groups = {}
    for row in csv.DictReader(io.StringIO(run.stdout)):
        r = {k: float(v) for k, v in row.items()}
        groups.setdefault(r["dt_ms"], []).append(r)
    reference = groups[min(groups)]
    for dt, rows in groups.items():
        assert [r["time_ms"] for r in rows] == list(range(2, 61, 2))
        errors = [max(abs(a[key]-b[key]) for a, b in zip(rows, reference))
                  for key in ["draw_n", "sling_n", "draw_y_mm"]]
        print(f"{dt:g} ms: {sum(int(r['kicks']) for r in rows)} kicks, "
              f"max differences {errors[0]:.3f} N (eye), {errors[1]:.3f} N (sling), "
              f"{errors[2]:.3f} mm (draw displacement)")
    graph(groups, "draw_n", "Rope on eye (N)", (116, 126), [116, 120, 124],
          "protected-draw-load.tex")
    graph(groups, "sling_n", "Mean sling load (N)", (95, 125), [95, 105, 115, 125],
          "protected-sling-load.tex")
