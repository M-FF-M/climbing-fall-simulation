"""Reproduce the two-span reversal figure and check mass, length and step refinement."""

import csv
import io
from math import sin, sqrt, tau
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
L, DENSITY, K, AMPLITUDE = 1.0, 0.064, 800.0, 0.005
NATURAL = sqrt(2 * K / (DENSITY * L**2))
DRIVE = NATURAL / 2
PERIOD = tau / DRIVE


def reference(steps):
    """RK4 on the scalar fixed-mesh equation derived on handbook page 48."""
    def acceleration(t, q):
        beta = AMPLITUDE * sin(DRIVE * t)
        return NATURAL**2 * (L * beta - q) / (1 - beta * q / L)

    h = PERIOD / steps
    result = [0.0]
    q, v = 0.0, 0.0
    for i in range(steps):
        t = i * h
        a1 = acceleration(t, q)
        v2 = v + 0.5 * h * a1
        a2 = acceleration(t + 0.5 * h, q + 0.5 * h * v)
        v3 = v + 0.5 * h * a2
        a3 = acceleration(t + 0.5 * h, q + 0.5 * h * v2)
        v4 = v + h * a3
        a4 = acceleration(t + h, q + h * v3)
        q += h / 6 * (v + 2*v2 + 2*v3 + v4)
        v += h / 6 * (a1 + 2*a2 + 2*a3 + a4)
        result.append(q)
    return result


def save(plot, filename, ylabel, ylim):
    plot.xlabel("$t$ (ms)")
    plot.ylabel(ylabel)
    plot.xlim(0, 80)
    plot.ylim(*ylim)
    plot.tex_xticks([0, 20, 40, 60, 80])
    plot.tex_yticks([-10, -5, 0, 5, 10])
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(4.85)
    plot.tex_height(2.9)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / filename))
    plot.show_tex()


def main():
    cmd = ["cargo", "run", "--locked", "--offline", "--quiet", "-p", "fall-core",
           "--example", "rope_passage"]
    output = subprocess.run(cmd, check=True, cwd=HERE.parents[2], capture_output=True, text=True)
    rows = list(csv.DictReader(io.StringIO(output.stdout)))
    ref = reference(6400)
    assert max(abs(a-b) for a, b in zip(ref, reference(12800)[::2])) < 1e-12
    errors = []
    for steps in (200, 400, 800):
        series = [{k: float(v) for k, v in row.items()} for row in rows if int(row["steps"]) == steps]
        assert len(series) == steps + 1
        for i, row in enumerate(series):
            assert abs(row["time_s"] - PERIOD*i/steps) < 1e-14
            for side, sign in [("left", -1), ("right", 1)]:
                rest = L + sign * row["paid_m"]
                assert abs(row[side + "_rest_m"] - rest) < 1e-13
                assert abs(row[side + "_mass_kg"] - DENSITY * rest) < 1e-14
        q = [r["paid_m"] for r in series]
        error = max(abs(a-b) for a, b in zip(q, ref[::6400//steps]))
        errors.append(error)
        print(f"{1e6*PERIOD/steps:.3f} us: max |q-reference| {1e6*error:.4f} um, "
              f"range [{1000*min(q):.5f}, {1000*max(q):.5f}] mm")
    assert errors[1] < 0.27 * errors[0] and errors[2] < 0.27 * errors[1]

    displacement = LatexPlot()
    displacement.plot([1000*PERIOD*i/800 for i in range(801)], [1000*p for p in ref[::8]],
                      color="black", linewidth=1)
    displacement.scatter([1000*r["time_s"] for r in series[::40]],
                         [1000*r["paid_m"] for r in series[::40]],
                         color="sectionblue", marker="o", tex_markersize=2.8)
    save(displacement, "rope-passage-length.tex", "Paid through (mm)", (-11, 11))
    force = LatexPlot()
    force.plot([1000*r["time_s"] for r in series], [r["right_N"]-r["left_N"] for r in series],
               color="tumOrange", linewidth=1)
    save(force, "rope-passage-pull.tex", "Pull difference (N)", (-11, 11))


if __name__ == "__main__":
    main()
