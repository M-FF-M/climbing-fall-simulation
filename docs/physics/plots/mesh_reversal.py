"""Reproduce the two-strand length, memory and force measurements."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def simulate(steps):
    command = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
               "-p", "fall-core", "--example", "mesh_reversal", "--", str(steps)]
    output = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True)
    rows = [{key: float(value) for key, value in row.items()}
            for row in csv.DictReader(io.StringIO(output.stdout))]
    assert len(rows) == steps + 1
    for r in rows:
        expected = min(0.25, max(0, r["paid_m"]))
        assert abs(r["mark_right_m"] - expected) < 1e-12
        assert abs(r["mark_left_m"] - (0.25 - expected)) < 1e-12
        assert abs(r["extension_right_m"] - 0.14 * expected) < 1e-11
        assert abs(r["extension_left_m"] - 0.14 * (0.25 - expected)) < 1e-11
    across = next(r["time_s"] for r in rows if r["paid_m"] >= 0.25)
    back = next(r["time_s"] for r in rows if r["time_s"] > across and r["paid_m"] <= 0.0)
    print(f"{1.6e6/steps:.0f} µs: whole mark across {across:.6f} s, back {back:.6f} s; "
          f"unloaded pieces {min(r['min_rest_m'] for r in rows):.6f} to "
          f"{max(r['max_rest_m'] for r in rows):.6f} m; "
          f"guide load {min(r['guide_N'] for r in rows):.3f} to {max(r['guide_N'] for r in rows):.3f} N")
    return rows


def plot_pair(rows, fields, factor, label, top, ticks, filename):
    plot = LatexPlot()
    time = [r["time_s"] for r in rows]
    for k, color, style in zip(fields, ["sectionblue", "tumOrange"], ["-", "--"]):
        plot.plot(time, [factor * r[k] for r in rows], color=color, linestyle=style, linewidth=1.1)
    plot.xlabel("$t$ (s)")
    plot.ylabel(label)
    plot.xlim(0, 1.6)
    plot.ylim(0, top)
    plot.tex_xticks([0, .4, .8, 1.2, 1.6])
    plot.tex_yticks(ticks)
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(4.85)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / filename))
    plot.show_tex()


if __name__ == "__main__":
    for n in (8_000, 16_000, 32_000):
        rows = simulate(n)
        if n == 16_000:
            plot_pair(rows, ["extension_right_m", "extension_left_m"], 1000, "Extension (mm)",
                      38, [0, 10, 20, 30], "mesh-reversal-history.tex")
            plot_pair(rows, ["max_rest_m", "min_rest_m"], 1, "Piece length (m)",
                      1, [0, .25, .5, .75, 1], "mesh-reversal-lengths.tex")
