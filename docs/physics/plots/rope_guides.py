"""Reproduce the point-guide force versus turning angle from the native Rust world."""

import csv
import io
from math import hypot, radians, sin, sqrt
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def resultant(degrees, t1, t2):
    # This half-angle form also resolves the cancellation between equal pulls
    # on an almost straight rope without subtracting nearly equal squares.
    return hypot(t1 - t2, 2 * sqrt(t1 * t2) * sin(radians(degrees) / 2))


def main():
    command = ["cargo", "run", "--locked", "--offline", "--quiet", "-p", "fall-core",
               "--example", "rope_guide"]
    result = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    samples = list(csv.DictReader(io.StringIO(result.stdout)))
    plot = LatexPlot()
    errors = []
    for t2, color, style in [(100, "sectionblue", "-"), (50, "tumOrange", "--")]:
        rows = [r for r in samples if abs(float(r["outgoing_N"]) - t2) < 1e-9]
        angles = [int(r["turn_deg"]) for r in rows]
        assert angles == list(range(0, 181, 15))
        loads = [float(r["guide_N"]) for r in rows]
        for row, angle, load in zip(rows, angles, loads):
            assert abs(float(row["incoming_N"]) - 100) < 1e-9
            assert abs(float(row["measured_turn_rad"]) - radians(angle)) < 1e-12
            expected = resultant(angle, 100, t2)
            errors.extend([abs(load - expected), abs(float(row["support_N"]) - expected)])
        theory = list(range(181))
        plot.plot(theory, [resultant(a, 100, t2) for a in theory],
                  color=color, linestyle=style, linewidth=1)
        plot.scatter(angles, loads, color=color, marker="o", tex_markersize=2.8)
    assert max(errors) < 1e-9
    print(f"Maximum force error across both series and the support reactions: {max(errors):.3g} N")
    plot.xlabel("Turn (degrees)")
    plot.ylabel("Guide force (N)")
    plot.xlim(0, 180)
    plot.ylim(0, 210)
    plot.tex_axes_at_lower_bounds()
    plot.tex_xticks([0, 45, 90, 135, 180])
    plot.tex_yticks([0, 50, 100, 150, 200])
    plot.tex_width(8)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "rope-guides.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
