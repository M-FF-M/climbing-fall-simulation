"""Reproduce the Rust tip positions and check the analytic right-angle release."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def main():
    cmd = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
           "-p", "fall-core", "--example", "rope_release"]
    run = subprocess.run(cmd, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    rows = list(csv.DictReader(io.StringIO(run.stdout)))
    t = [1000 * float(r["time_s"]) for r in rows]
    x = [1000 * float(r["tip_x_m"]) for r in rows]
    y = [1000 * float(r["tip_y_m"]) for r in rows]
    assert len(rows) == 67 and rows[1]["point"] == "eye"
    assert t[:3] == [0, 15.625, 31.25] and (x[1], y[1]) == (0, 0)
    dt, m = 1 / 64, 0.03 + 0.125 / 2
    assert abs(x[2] - 1000 * 16 * dt**2 / m) < 1e-10
    assert abs(y[2] - 1000 * (0.984375 * 8 - 2 * dt / m) * dt) < 1e-10
    figure = LatexPlot()
    figure.plot([t[1], t[1]], [-125, 325], color="gray", linestyle=":", linewidth=0.8)
    for values, color, style in [(x, "tumOrange", "--"), (y, "sectionblue", "-")]:
        figure.plot(t, values, color=color, linestyle=style, linewidth=1.2)
        figure.scatter(t[:3], values[:3], color=color, marker="o", tex_markersize=3)
    figure.xlabel("$t$ (ms)")
    figure.ylabel("Tip position (mm)")
    figure.xlim(0, 64)
    figure.ylim(-125, 325)
    figure.tex_xticks([0, 10, 20, 30, 40, 50, 60])
    figure.tex_yticks([-100, 0, 100, 200, 300])
    figure.tex_axes_at_lower_bounds()
    figure.tex_width(10.2)
    figure.tex_height(3.9)
    figure.tex_code_length(1)
    figure.tex_save_to_file(str(HERE / "rope-release.tex"))
    figure.show_tex()
    print(f"Release at {t[1]} ms, tip at {t[2]} ms: ({x[2]:.3f}, {y[2]:.3f}) mm")


if __name__ == "__main__":
    main()
