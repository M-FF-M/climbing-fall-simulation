"""Reproduce the two-strand relaxation and the final centrelines from the Rust world."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def samples(*args):
    command = ["cargo", "run", "--release", "--offline", "--locked", "--quiet",
               "-p", "fall-core", "--example", "guide_bending", "--", *args]
    data = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    return list(csv.DictReader(io.StringIO(data.stdout)))


CASES = [(False, 0.0, "black", ":"), (True, 0.0, "sectionblue", "-"),
         (True, 0.02, "tumOrange", "--"), (True, 2.0, "black", "-")]


def selected(rows, bending, pull):
    return [r for r in rows if (r["bending"] == "true") == bending and float(r["pull_n"]) == pull]


def save(p, filename):
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / filename))
    p.show_tex()


def figures():
    rows = samples()
    traces = [r for r in rows if r["pieces"] == "1" and float(r["time_s"]) <= 2.0]
    profiles = samples("--profiles")
    history, shape = LatexPlot(), LatexPlot()
    for on, pull, color, style in CASES:
        group = selected(traces, on, pull)
        history.plot([float(r["time_s"]) for r in group], [float(r["eye_deg"]) for r in group],
                     color=color, linestyle=style, linewidth=1.1)
        group = selected(profiles, on, pull)
        shape.plot([100 * float(r["x_m"]) for r in group], [100 * float(r["y_m"]) for r in group],
                   color=color, linestyle=style, linewidth=1.1)
    history.xlabel("$t$ (s)")
    history.ylabel(r"Turn ($^\circ$)")
    history.xlim(0, 2)
    history.ylim(0, 180)
    history.tex_xticks([0, 0.5, 1, 1.5, 2])
    history.tex_yticks([0, 45, 90, 135, 180])
    history.tex_width(6.6)
    history.tex_height(3.75)
    save(history, "guide-bend-turn.tex")
    shape.xlabel("$x$ (cm)")
    shape.ylabel("$y$ (cm)")
    shape.xlim(-11, 11)
    shape.ylim(-11, 1)
    shape.tex_xticks([-10, -5, 0, 5, 10])
    shape.tex_yticks([-10, -5, 0])
    shape.tex_axes_at_lower_bounds()
    shape.tex_width(6.6)
    shape.tex_height(3.6)
    save(shape, "guide-bend-shapes.tex")
    for r in rows:
        if float(r["time_s"]) == 6:
            print(r["pieces"], r["bending"], r["pull_n"], r["step_s"], r["eye_deg"], r["end_deg"])


if __name__ == "__main__":
    figures()
