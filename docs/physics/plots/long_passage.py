"""Reproduce the two-span mesh and load comparison from the native Rust world."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def simulate(steps):
    command = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
               "-p", "fall-core", "--example", "long_passage", "--", str(steps)]
    result = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(io.StringIO(result.stdout))]
    assert len(rows) == steps + 1
    for r in rows:
        assert abs(r["mass_kg"] - .256) < 1e-13 and abs(r["rest_m"] - 4.0) < 1e-13
        expected = min(.25, max(0.0, r["paid_m"]))
        assert abs(r["marked_right_m"] - expected) < 1e-13
    lo, hi = min(r["paid_m"] for r in rows), max(r["paid_m"] for r in rows)
    assert lo < -.25 and hi > .25
    forces = [r[k] for r in rows for k in ("in_N", "out_N")]
    count = int(sum(r["remaps"] for r in rows))
    jump = max(r["remap_jump_N"] for r in rows)
    assert count > 0
    print(f"{1.6e6/steps:.0f} us: q [{lo:.6f}, {hi:.6f}] m, "
          f"guide pulls [{min(forces):.5f}, {max(forces):.5f}] N, "
          f"{count} mesh changes, largest isolated jump {1000*jump:.6f} mN")
    return rows, jump


def save(plot, filename, ylabel, ylim, ticks):
    plot.xlabel("$t$ (s)")
    plot.ylabel(ylabel)
    plot.xlim(0, 1.6)
    plot.ylim(*ylim)
    plot.tex_xticks([0, .4, .8, 1.2, 1.6])
    plot.tex_yticks(ticks)
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(4.85)
    plot.tex_height(3.1)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / filename))
    plot.show_tex()


def main():
    jumps = []
    for steps in (4_000, 8_000, 16_000):
        rows, jump = simulate(steps)
        jumps.append(jump)
        if steps == 8_000:
            figure_rows = rows
    assert jumps[2] < jumps[1] < jumps[0]
    time = [r["time_s"] for r in figure_rows]
    lengths = LatexPlot()
    lengths.plot(time, [r["paid_m"] for r in figure_rows], color="sectionblue", linewidth=1.1)
    lengths.plot(time, [r["marked_right_m"] for r in figure_rows], color="tumOrange",
                 linestyle="--", linewidth=1.0)
    save(lengths, "long-passage.tex", "Length (m)", (-.48, .48), [-.4, -.2, 0, .2, .4])
    jumps_plot = LatexPlot()
    jumps_plot.plot(time, [1e3*r["remap_jump_N"] for r in figure_rows],
                    color="sectionblue", linewidth=1.0)
    save(jumps_plot, "remesh-load.tex", "Pull change (mN)", (-.02, .40), [0, .1, .2, .3, .4])


if __name__ == "__main__":
    main()
