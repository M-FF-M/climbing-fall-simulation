"""Reproduce the two D15b force plots and check them against the SLS equations."""
import csv
import io
import math
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def simulate(*args):
    command = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
               "-p", "fall-core", "--example", "split_piece", "--", *map(str, args)]
    output = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    return [{k: float(v) for k, v in row.items()} for row in csv.DictReader(io.StringIO(output.stdout))]


def figure(name, x, curves, xlabel, xlim, xticks, ylim, yticks):
    plot = LatexPlot()
    for values, color, style in curves:
        plot.plot(x, values, color=color, linestyle=style, linewidth=1.1)
    plot.xlabel(xlabel)
    plot.ylabel("Axial force (N)")
    plot.xlim(*xlim)
    plot.ylim(*ylim)
    plot.tex_xticks(xticks)
    plot.tex_yticks(yticks)
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(5.2)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / name))
    plot.show_tex()


def cut_sweep():
    rows = simulate()
    assert len(rows) == 199
    # One velocity-first kick starts the guide sliding. Its two stretches
    # are 1 and 1.3, the effective sliding mass is 1 kg, and the pull is 180 N.
    h = 1 / 30
    q = 180 * h*h / 1.15
    mark = q / (1 + q)
    strain = 1.3 / (1 + q) - 1
    # Both sections spend the step in the outgoing element's 30% starting
    # strain. The incoming SLS dashpot began at zero, the other at 30%.
    incoming = 1000*strain - 400*0.3*(-math.expm1(-h))
    resident = 1000*strain - 400*0.3
    for r in rows:
        f = r["fraction"]
        a = min(1, mark/f)
        b = max(0, (mark-f)/(1-f))
        assert abs(r["mark_fraction"]-mark) < 1e-14
        assert abs(r["left_N"]-(a*incoming+(1-a)*resident)) < 1e-10
        assert abs(r["right_N"]-(b*incoming+(1-b)*resident)) < 1e-10
        assert abs(r["mean_N"]-r["parent_N"]) < 1e-11
        assert abs(r["guide_tension_N"]-max(0,r["left_N"])) < 1e-11
        assert abs(r["stored_change_J"]) < 1e-12
    mid = next(r for r in rows if r["fraction"] == 0.5)
    print(f"At halfway: parent {mid['parent_N']:.6f} N, children {mid['left_N']:.6f} "
          f"and {mid['right_N']:.6f} N. First material occupies {100*mark:.4f}%.")
    print(f"Largest mean-force change {max(abs(r['mean_N']-r['parent_N']) for r in rows):.3g} N, "
          f"largest elastic-energy change {max(abs(r['stored_change_J']) for r in rows):.3g} J")
    curves = [([r[k] for r in rows], color, style) for k, color, style in
              [("left_N", "sectionblue", "-"), ("right_N", "tumOrange", "--"), ("parent_N", "black", ":")]]
    figure("split-piece-forces.tex", [r["fraction"] for r in rows], curves, "$f$", (0,1),
           [0,.25,.5,.75,1], (-20,110), [-20,0,40,80,100])


def subsequent_motion():
    coarse, fine = simulate(240), simulate(480)
    assert len(coarse) == 241 and len(fine) == 481
    common = list(zip(coarse, fine[::2], strict=True))
    assert all(abs(a["time_s"]-b["time_s"]) < 1e-15 for a,b in common)
    for key in ["original_N", "near_N", "far_N"]:
        delta = max(abs(a[key]-b[key]) for a,b in common)
        print(f"{key} at 12 ms: {fine[-1][key]:.6f} N; max 50 vs 25 us difference {delta:.5f} N")
    curves = [([r[k] for r in fine], color, style) for k, color, style in
              [("near_N", "sectionblue", "-"), ("far_N", "tumOrange", "--"), ("original_N", "black", ":")]]
    figure("split-piece-motion.tex", [1000*r["time_s"] for r in fine], curves, "$t$ (ms)", (0,12),
           [0,3,6,9,12], (-52,25), [-50,-25,0,25])


if __name__ == "__main__":
    cut_sweep()
    subsequent_motion()
