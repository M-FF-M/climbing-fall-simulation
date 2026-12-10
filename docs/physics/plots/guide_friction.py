"""Reproduce the Rust stick/slip cycle, its static limits and its frictional work."""
import csv
import io
import math
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ANGLE = math.pi / 2
STATIC_MU, KINETIC_MU = 0.25, 0.16


def simulate(steps):
    command = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
               "-p", "fall-core", "--example", "guide_friction", "--", str(steps)]
    output = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(io.StringIO(output.stdout))]
    assert len(rows) == steps + 1
    for a, b in zip(rows, rows[1:]):
        assert b["heat_J"] >= a["heat_J"]
        log_ratio = math.log(a["out_N"] / a["in_N"])
        if a["speed_m_s"] == 0 and abs(log_ratio) <= STATIC_MU * ANGLE:
            assert b["paid_m"] == a["paid_m"] and b["heat_J"] == a["heat_J"]
        # With one sliding direction in an interval, the absolute displacement
        # is the swept material length. The fixture has T = 800 N (λ − 1).
        if a["speed_m_s"] * b["speed_m_s"] >= 0:
            drag = min(a["in_N"], a["out_N"]) * math.expm1(KINETIC_MU * ANGLE)
            stretch = 1 + (a["in_N"] + a["out_N"]) / 1600
            heat = drag * stretch * abs(b["paid_m"] - a["paid_m"])
            assert abs(b["heat_J"] - a["heat_J"] - heat) < 1e-12
    q = [1000 * r["paid_m"] for r in rows]
    onset = next(r["time_s"] for r in rows if r["speed_m_s"] != 0)
    print(f"{500000/steps:.0f} us: first sliding sample {1000*onset:.3f} ms, "
          f"paid [{min(q):.4f}, {max(q):.4f}] mm, heat {rows[-1]['heat_J']:.6f} J")
    return rows


def save(plot, name, ylabel, ylim, ticks, width):
    plot.xlabel("$t$ (ms)")
    plot.ylabel(ylabel)
    plot.xlim(0, 500)
    plot.ylim(*ylim)
    plot.tex_xticks([0, 100, 200, 300, 400, 500])
    plot.tex_yticks(ticks)
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(width)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / name))
    plot.show_tex()


def main():
    for steps in (2500, 5000, 10000):
        rows = simulate(steps)
        if steps == 5000:
            figure_rows = rows
    time = [1000 * r["time_s"] for r in figure_rows]
    ratio = LatexPlot()
    bound = STATIC_MU * ANGLE
    for sign in (-1, 1):
        ratio.plot([0, 500], [sign * bound] * 2, color="tumOrange", linestyle="--", linewidth=1)
    ratio.plot(time, [math.log(r["out_N"] / r["in_N"]) for r in figure_rows],
               color="sectionblue", linewidth=1.1)
    save(ratio, "guide-friction-ratio.tex", r"$\ln(T_o/T_i)$", (-.5, .5), [-.4, -.2, 0, .2, .4], 10.8)
    moved = LatexPlot()
    moved.plot(time, [1000 * r["paid_m"] for r in figure_rows], color="sectionblue", linewidth=1.1)
    save(moved, "guide-friction-travel.tex", "$q$ (mm)", (-35, 38), [-30, -15, 0, 15, 30], 4.85)
    work = LatexPlot()
    work.plot(time, [r["heat_J"] for r in figure_rows], color="sectionblue", linewidth=1.1)
    save(work, "guide-friction-work.tex", "$Q$ (J)", (-.1, 3.5), [0, 1, 2, 3], 4.85)


if __name__ == "__main__":
    main()
