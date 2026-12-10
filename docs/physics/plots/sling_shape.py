"""Reproduce the two sling panels from the native 0.30 m pull example."""

import csv
import io
from math import dist
from pathlib import Path
import subprocess

from latexplot import LatexPlot


HERE = Path(__file__).resolve().parent


def save(plot, filename, width, height):
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(width)
    plot.tex_height(height)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / filename))
    plot.show_tex()


def main():
    command = ["cargo", "run", "--locked", "--offline", "--quiet", "-p", "fall-core",
               "--example", "sling_shape"]
    result = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    profiles, tension = {}, {}
    for row in csv.DictReader(io.StringIO(result.stdout)):
        t = int(row["time_ms"])
        points = profiles.setdefault(t, [])
        assert int(row["point"]) == len(points)
        points.append(tuple(float(row[k]) for k in ("x_m", "y_m", "z_m")))
        tension[t] = float(row["mean_tension_n"])
    assert list(profiles) == list(range(0, 251, 2))
    worst = max(abs(dist(a, b) - 0.025) for points in profiles.values()
                for a, b in zip(points, points[1:]))
    assert worst < 0.000025
    print(f"Largest link-length error across the pull: {1000 * worst:.4f} mm")

    shape = LatexPlot()
    for t, color, style in [(0, "sectionblue", "-"), (140, "tumOrange", "--"), (158, "black", "-")]:
        p = profiles[t]
        assert len(p) == 13
        shape.plot([100 * v[0] for v in p], [100 * v[1] for v in p], color=color,
                   linestyle=style, linewidth=1.1, marker="o", tex_markersize=2)
    shape.xlabel("$x$ (cm)")
    shape.ylabel("Height (cm)")
    shape.xlim(0, 30)
    shape.ylim(-12, 2)
    shape.tex_xticks([0, 10, 20, 30])
    shape.tex_yticks([-10, -5, 0])
    save(shape, "sling-profiles.tex", 5.1, 2.38)

    # Each mean applies to the interval ending at the sample. Draw steps
    # with their full duration so a connecting diagonal cannot suggest a ramp.
    force = LatexPlot()
    times, means = [], []
    for t in range(148, 173, 2):
        times.extend([t - 2, t])
        means.extend([tension[t], tension[t]])
    assert all(tension[t] == 0 for t in range(0, 158, 2))
    assert abs(tension[158] - 316) < 1e-8
    assert all(abs(tension[t] - 4) < 1e-8 for t in range(160, 251, 2))
    force.plot(times, means, color="sectionblue", linewidth=1.1)
    force.xlabel("$t$ (ms)")
    force.ylabel("Mean tension (N)")
    force.xlim(146, 172)
    force.ylim(-30, 340)
    force.tex_xticks([148, 156, 164, 172])
    force.tex_yticks([0, 100, 200, 300])
    save(force, "sling-catch-load.tex", 4.65, 2.38)


if __name__ == "__main__":
    main()
