"""Verify the Rust rating API on IFT rope 3 and reproduce handbook Figure 15."""

import csv
import subprocess

import numpy as np

from drop_rebound import turning_point
from drop_rig import ARM, HERE, ROOT, rust_drop
from latexplot import LatexPlot


def main():
    report = HERE.parent / "rope-models"
    with (report / "catalogue-fits.csv").open(newline="", encoding="utf-8") as src:
        fit = next(r for r in csv.DictReader(src) if (r["drop"], r["name"]) == ("3", "power"))
    with (report / "catalogue-gauges.csv").open(newline="", encoding="utf-8") as src:
        gauge = next(r for r in csv.DictReader(src) if r["drop"] == "3")
    k, p, kr, ratio, tau, b = (float(fit[n]) for n in ("k", "p", "k2", "ratio", "tau", "b"))
    coefficients = (1000*k, p, 1000*kr, 1000*kr*ratio, tau, b)

    run = subprocess.run(["cargo", "run", "--quiet", "--offline", "--locked", "-p", "fall-core",
                          "--example", "rating_prediction", "--", *map(str, coefficients)],
                         cwd=ROOT, check=True, text=True, stdout=subprocess.PIPE)
    coarse, fine = [{k: float(v) for k, v in row.items()}
                    for row in csv.DictReader(run.stdout.splitlines())]
    assert (coarse["step_us"], fine["step_us"]) == (100, 50)
    reference = dict(peak_N=1000*float(fit["peak_kN"]), dynamic_pct=float(fit["dynamic_pct"]),
                     static_pct=float(fit["static_pct"]), hanging_depth_m=float(gauge["power_H0_m"]),
                     first_bottom_depth_m=float(gauge["power_Hmax_m"]))
    measured = dict(peak_N=1000*float(fit["rated_peak_kN"]), dynamic_pct=float(gauge["header_pct"]),
                    static_pct=float(fit["rated_static_pct"]), hanging_depth_m=float(gauge["measured_H0_m"]),
                    first_bottom_depth_m=float(gauge["measured_Hmax_m"]))

    # Independently interpolate the same fine trace with the handbook's Python
    # vertex helper. Use the rating protocol's b=0 on the bracketing samples.
    trace = rust_drop(50, 450, (*coefficients[:-1], 0.0))[::20]
    time, force, depth = trace["time_s"], trace["tension_n"], -trace["height_m"]
    bottom = int(np.argmax(depth))
    peak = int(np.argmax(force[:bottom+2]))
    peak_time, peak_n = turning_point(time, force, peak)
    bottom_time, bottom_m = turning_point(time, depth, bottom)
    np.testing.assert_allclose(peak_n, fine["peak_N"], rtol=0, atol=1e-6)
    np.testing.assert_allclose(bottom_m, fine["first_bottom_depth_m"], rtol=0, atol=1e-10)
    grid_depth_error = bottom_m - depth[bottom]
    grid_correction = dict(peak_N=peak_n-force[peak], first_bottom_depth_m=grid_depth_error,
                           dynamic_pct=100*grid_depth_error/(fine["hanging_depth_m"]+ARM))
    # Round up twice the mechanical refinement difference plus the observed
    # vertex correction. Percentage columns use percentage points for errors.
    for key, limit in [("peak_N", 0.10), ("dynamic_pct", 0.0031), ("first_bottom_depth_m", 0.00009)]:
        refinement = abs(coarse[key] - fine[key])
        budget = 2*refinement + abs(grid_correction[key])
        print(f"{key}: refinement {refinement:.9g}, vertex correction {grid_correction[key]:.9g}, "
              f"comparison budget {budget:.9g}, rounded limit {limit}")
        assert budget <= limit and abs(fine[key] - reference[key]) <= limit
    for row in (coarse, fine):
        np.testing.assert_allclose([row["hanging_depth_m"], row["static_pct"]],
                                   [reference["hanging_depth_m"], reference["static_pct"]],
                                   rtol=0, atol=1e-12)
    with (HERE / "rating-prediction.csv").open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, ["source", "step_us", *reference], lineterminator="\n")
        writer.writeheader()
        for label, row in [("IFT", measured), ("Appendix D", reference), ("Rust", coarse), ("Rust", fine)]:
            writer.writerow(dict(source=label, **row))

    plot = LatexPlot()
    # The plotted interval includes the first bottom and its right neighbour.
    stop = bottom + 2
    plot.plot(1000*time[:stop], force[:stop]/peak_n, linewidth=1.2)
    travel = depth-depth[0]
    plot.plot(1000*time[:stop], travel[:stop]/(bottom_m-depth[0]), linestyle="--", linewidth=1.2)
    plot.scatter([1000*peak_time, 1000*bottom_time], [1, 1], color="black", tex_markersize=4)
    plot.xlabel("Time (ms)")
    plot.ylabel("Fraction of peak")
    plot.xlim(0, 180)
    plot.ylim(0, 1.1)
    plot.tex_xticks([50, 100, 150])
    plot.tex_yticks([0, 0.5, 1])
    plot.tex_width(8.5)
    plot.tex_height(2.7)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "rating-prediction.tex"))
    plot.show_tex()
    print(f"Force peaks at {1000*peak_time:.4f} ms. The bottom occurs at {1000*bottom_time:.4f} ms.")


if __name__ == "__main__":
    main()
