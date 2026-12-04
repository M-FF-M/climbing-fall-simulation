"""Reproduce the fixed-time stage of Appendix D for the C4a synthetic boundary case."""

import csv
from dataclasses import replace

import numpy as np
from scipy.optimize import least_squares

from exact_static_fit import HERE, example
from latexplot import LatexPlot
from ratings import Ratings, SCALES, fit_ratings, material, predicted_ratings


def gauge_material(target, power, fraction, tau, share, gauge):
    """Only gauge and share vary at fixed tau. Softening uses the rated dynamic strain."""
    trial = material(gauge, share, tau, power)
    return replace(trial, added_strain=fraction*target.dynamic*(1+trial.instant+trial.retarded))


def reference(target, power, fraction, median_s, cap):
    """Repeat the fixed-time least_squares calls in rope-models/code/catalogue_study.py."""
    _, _, initial, calls = fit_ratings(target, power, set_fraction=fraction, initial_tau=median_s)
    rows = []

    def record(stage, c, calls, gauge):
        peak, dynamic = predicted_ratings(c)
        err = (np.array([peak, dynamic]) - [target.peak, target.dynamic]) / SCALES
        rows.append(dict(solver="SciPy", stage=stage, matched=max(abs(err)) < 1e-5,
                         evaluations=calls, tau_s=c.tau, share=c.share, trial_static_pct=100*gauge,
                         peak_kN=peak, dynamic_pct=100*dynamic, static_pct=100*c.static_rating))

    record("exact static", initial, calls, target.static)
    for tau in [0.1, 1.0, cap]:
        calls = 0

        def candidate(x):
            return gauge_material(target, power, fraction, tau, *x)

        def residual(x):
            nonlocal calls
            calls += 1
            return (predicted_ratings(candidate(x)) - [target.peak, target.dynamic]) / SCALES

        fit = least_squares(residual, [initial.share, target.static],
                            bounds=([0.005, 0.001], [0.995, 0.40]), diff_step=0.0002)
        record("fixed time", candidate(fit.x), calls, fit.x[1])
    return rows


def figure(target, power, fraction, rust, cap):
    # Interpolate both material coordinates between the Rust endpoints. The
    # intermediate points illustrate the rating trade-off at the same time.
    initial, final = rust[0], rust[-1]
    points = []
    for t in np.linspace(0, 1, 21):
        u = (1-t)*initial["share"] + t*final["share"]
        gauge = ((1-t)*initial["trial_static_pct"] + t*final["trial_static_pct"])/100
        trial = gauge_material(target, power, fraction, cap, u, gauge)
        peak, dynamic = predicted_ratings(trial)
        points.append((100*(target.static-gauge), (target.peak-peak)/0.1, 100*(target.dynamic-dynamic)))
    x, force, elongation = np.array(points).T
    plot = LatexPlot()
    for values, style, color, field, scale in [
        (force, "-", "sectionblue", "force_error_kN", 0.1),
        (elongation, "--", "tumOrange", "dynamic_error_pp", 1.0),
    ]:
        plot.plot(x, values, linestyle=style, color=color, linewidth=1.2)
        plot.scatter([x[0], x[-1]], [-r[field]/scale for r in (initial, final)],
                     color="black", tex_markersize=4)
    plot.xlabel("Static shortfall (pp)")
    plot.ylabel("Scaled dynamic shortfall")
    plot.xlim(0, 0.52)
    plot.ylim(0, 0.6)
    plot.tex_xticks([0.1, 0.2, 0.3, 0.4, 0.5])
    plot.tex_yticks([0, 0.2, 0.4, 0.6])
    plot.tex_width(8)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "fixed-time-trials.tex"))
    plot.show_tex()


def main():
    target, cap = Ratings(8.35, 0.32, 0.085), 5.0
    defaults, = example("calibration_defaults")
    power, fraction, median = (float(defaults[k]) for k in ("power", "set_fraction", "tau_seed"))
    python_rows = reference(target, power, fraction, median, cap)
    rust = []
    for row in example("fixed_time_trials", target.peak, 100*target.dynamic, 100*target.static, cap):
        rust.append(dict(solver="Rust", stage=row["stage"], matched=row["stop"] == "Matched",
                         evaluations=int(row["evaluations"]), **{k: float(row[k]) for k in
                         ("tau_s", "share", "trial_static_pct", "peak_kN", "dynamic_pct", "static_pct")}))
    for r in rust + python_rows:
        r["force_error_kN"] = r["peak_kN"] - target.peak
        r["dynamic_error_pp"] = r["dynamic_pct"] - 100*target.dynamic
        r["static_error_pp"] = r["static_pct"] - 100*target.static
        assert abs(r["static_pct"] - r["trial_static_pct"]) < 1e-11
    for r, p in zip(rust, python_rows, strict=True):
        assert (r["stage"], r["matched"]) == (p["stage"], p["matched"])
        for key, tolerance in [("tau_s", 1e-12), ("share", 0.0002), ("peak_kN", 0.0004),
                               ("dynamic_pct", 0.004), ("static_pct", 0.003)]:
            assert abs(r[key] - p[key]) < tolerance, (r["stage"], r["tau_s"], key, r[key], p[key])
    assert [r["matched"] for r in rust] == [False, False, False, True]
    with (HERE / "fixed-time-trials.csv").open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, rust[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rust + python_rows)
    figure(target, power, fraction, rust, cap)


if __name__ == "__main__":
    main()
