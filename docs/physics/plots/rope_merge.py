"""Reproduce the two D15d figures from native Rust merges and check each angle."""
import csv
import io
import math
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def simulate():
    command = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
               "-p", "fall-core", "--example", "merge_piece"]
    run = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    series = {"sls": [], "power": []}
    for row in csv.DictReader(io.StringIO(run.stdout)):
        law = row.pop("law")
        r = {k: float(v) for k, v in row.items()}
        angle = math.radians(r["angle_deg"])
        chord = math.sqrt(.55**2 + .65**2 + 2*.55*.65*math.cos(angle))
        e = chord - 1
        if law == "sls":
            # Two initially equilibrated Maxwell dashpots at 10% and 30%.
            force = 600*e + 400*(e-.2)
            stored = 300*e**2 + 200*(e-.2)**2
        else:
            # Both recovering elements start fresh, z=0. Compression is linear.
            force = 1000*max(e, 0)**1.25 + 600*min(e, 0)
            stored = 1000*max(e, 0)**2.25/2.25 + 300*min(e, 0)**2
        bend = .0004/(2*.5)*(2*math.tan(angle/2))**2
        for observed, expected in [(r["contour_m"], 1.2), (r["chord_m"], chord),
                                   (r["force_n"], force), (r["axial_after_j"], stored),
                                   (r["bend_before_j"], bend)]:
            assert math.isclose(observed, expected, rel_tol=2e-13, abs_tol=4e-13), (r, expected)
        r["force_change"] = r["force_n"] - r["mean_force_n"]
        r["energy_change"] = r["axial_after_j"] - r["axial_before_j"] - r["bend_before_j"]
        series[law].append(r)
    assert all([r["angle_deg"] for r in rows] == list(range(91)) for rows in series.values())
    return series


def figure(series, field, ylabel, ylim, ticks, filename):
    p = LatexPlot()
    for law, color, style in [("sls", "sectionblue", "-"), ("power", "tumOrange", "--")]:
        p.plot([r["angle_deg"] for r in series[law]], [r[field] for r in series[law]],
               color=color, linestyle=style, linewidth=1.1)
    p.xlabel(r"$\theta$ ($^\circ$)")
    p.ylabel(ylabel)
    p.xlim(0, 90)
    p.ylim(*ylim)
    p.tex_xticks([0, 30, 60, 90])
    p.tex_yticks(ticks)
    p.tex_axes_at_lower_bounds()
    p.tex_width(5.2)
    p.tex_height(3.2)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / filename))
    p.show_tex()


if __name__ == "__main__":
    curves = simulate()
    for name, rows in curves.items():
        for r in rows[::30]:
            print(f"{name:5s} {r['angle_deg']:2.0f} deg, chord {r['chord_m']:.6f} m, "
                  f"force {r['mean_force_n']:.4f} to {r['force_n']:.4f} N, "
                  f"stored energy change {r['energy_change']:+.5f} J")
    figure(curves, "force_change", r"$\Delta F$ (N)", (-360, 10), [-350,-250,-150,-50,0], "merge-force.tex")
    figure(curves, "energy_change", r"$\Delta U$ (J)", (-22, 23), [-20,-10,0,10,20], "merge-energy.tex")
