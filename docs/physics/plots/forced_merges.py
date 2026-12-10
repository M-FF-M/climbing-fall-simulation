"""Reproduce the short-piece stability sweep from the native Rust world."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def graph(filename, x, y, x_label, y_label, x_max, y_bounds, y_ticks):
    p = LatexPlot()
    p.plot(x, y, color="sectionblue", linestyle="-", linewidth=1.3)
    p.xlabel(x_label)
    p.ylabel(y_label)
    p.xlim(0, x_max)
    p.ylim(*y_bounds)
    p.tex_xticks([0, x_max/4, x_max/2, 3*x_max/4, x_max])
    p.tex_yticks(y_ticks)
    p.tex_axes_at_lower_bounds()
    p.tex_width(4.8)
    p.tex_height(2.8)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / filename))
    p.show_tex()


if __name__ == "__main__":
    run = subprocess.run(["cargo", "run", "--release", "--locked", "--offline", "--quiet",
                          "-p", "fall-core", "--example", "forced_merges"],
                         cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    rows = [{k: float(v) for k, v in row.items()}
            for row in csv.DictReader(io.StringIO(run.stdout))]
    assert len(rows) == 120 * 17
    steps = sorted({r["step_s"] for r in rows})
    limits = []
    for dt in steps:
        selected = [r for r in rows if r["step_s"] == dt and r["forced"]]
        limits.append(1000 * selected[-1]["rest_m"])
        assert [round(r["rest_m"] * 1000) for r in selected] == list(range(1, round(limits[-1])+1))
    assert [limits[steps.index(dt)] for dt in (0.0001, 0.0025, 0.005)] == [10, 11, 44]
    graph("forced-merge-threshold.tex", [1000 * dt for dt in steps], limits,
          "$h$ (ms)", "Largest merged $R$ (mm)", 8, (0, 120), [0, 30, 60, 90, 120])
    selected = [r for r in rows if r["step_s"] == 0.008 and r["forced"]]
    graph("forced-merge-energy.tex", [1000*r["rest_m"] for r in selected],
          [r["stored_change_J"] for r in selected], "$R$ (mm)", "$\\Delta U$ (J)",
          120, (-2.4, 0), [-2.4, -1.8, -1.2, -0.6, 0])
    for fraction in (0.005, 0.011, 0.044):
        found = next(r for r in selected if r["rest_m"] == fraction)
        print(f"{fraction*1000:.0f} mm: {found['axial_jump_N']:.3f} N, "
              f"{found['stored_change_J']:.6f} J")
