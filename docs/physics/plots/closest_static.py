"""Reproduce the Rust gauge search and compare it with Appendix D's constrained fit."""

import csv
import sys

from exact_static_fit import HERE, REPORT, example
from latexplot import LatexPlot
from ratings import Ratings, fit_ratings, predicted_ratings

sys.path.insert(0, str(REPORT / "code"))
from catalogue_study import prioritize_dynamic


def report_search(target, defaults):
    p, rho, median = (float(defaults[k]) for k in ("power", "set_fraction", "tau_seed"))
    _, _, initial, _ = fit_ratings(target, p, set_fraction=rho, initial_tau=median)
    short = prioritize_dynamic(target, initial, rho, 5.0)
    widen = abs(short.static_rating - target.static) > 1e-6
    final = prioritize_dynamic(target, short, rho, 15.0) if widen else short
    rows = []
    for stage, c in [("5 s", short), ("selected", final)]:
        peak, dynamic = predicted_ratings(c)
        rows.append(dict(solver="SciPy", substep_us="", stage=stage, widened=widen and stage == "selected",
                         tau_s=c.tau, share=c.share, peak_kN=peak, dynamic_pct=100*dynamic,
                         static_pct=100*c.static_rating))
    return rows


def rust_search(target, substeps):
    runs = example("closest_static", target.peak, 100*target.dynamic, 100*target.static, substeps)
    return [dict(solver="Rust", substep_us=1000/substeps, stage=r["stage"], widened=r["widened"] == "true",
                 **{k: float(r[k]) for k in ("tau_s", "share", "peak_kN", "dynamic_pct", "static_pct")})
            for r in runs]


def figure(reference):
    # Reuse the C5 harness. For each requested time its last row varies share
    # and gauge at that fixed time. Every marker on the curve passes both
    # dynamic checks for the same 8.35 kN / 32.00% target.
    times = [1.435, 1.5, 1.75, 2, 2.5, 3, 4, 5, 6, 6.37, 7, 8, 10, 12, 15]
    points = []
    for tau in times:
        run = example("fixed_time_trials", 8.35, 32, 8.5, tau)[-1]
        assert run["stop"] == "Matched" and float(run["tau_s"]) == tau
        points.append(float(run["static_pct"]))
    plot = LatexPlot()
    plot.plot([0, 15], [8.5, 8.5], color="tumOrange", linestyle="--")
    plot.plot(times, points, color="sectionblue", linewidth=1.2)
    plot.scatter(times, points, color="sectionblue", tex_markersize=2)
    plot.scatter([r["tau_s"] for r in reference], [r["static_pct"] for r in reference],
                 color="black", tex_markersize=5)
    plot.xlabel(r"$\tau$ (s)")
    plot.ylabel(r"Static elongation (\%)")
    plot.xlim(0, 16)
    plot.ylim(0, 11)
    plot.tex_xticks([2, 5, 10, 15])
    plot.tex_yticks([0, 4, 8, 10])
    plot.tex_width(9.5)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "closest-static.tex"))
    plot.show_tex()


def main():
    defaults, = example("calibration_defaults")
    rows = []
    for percent in [8.5, 2.0, 10.0]:
        target = Ratings(8.35, 0.32, percent/100)
        ref = report_search(target, defaults)
        native = rust_search(target, 20)
        if percent == 8.5:
            figure(ref)
            refined = rust_search(target, 40)
            assert abs(refined[1]["tau_s"]-ref[1]["tau_s"]) < abs(native[1]["tau_s"]-ref[1]["tau_s"])
        else:
            refined = []
        for r, p in zip(native, ref, strict=True):
            assert (r["stage"], r["widened"]) == (p["stage"], p["widened"])
            assert abs(r["tau_s"] - p["tau_s"]) < 0.006
            assert abs(r["share"] - p["share"]) < 0.0002
            assert abs(r["static_pct"] - p["static_pct"]) < 0.003
        for r in [*ref, *native, *refined]:
            r["rated_static_pct"] = percent
            r["force_error_N"] = 1000*(r["peak_kN"]-target.peak)
            r["dynamic_error_pp"] = r["dynamic_pct"]-100*target.dynamic
            r["static_error_pp"] = r["static_pct"]-percent
            assert abs(r["force_error_N"]) < 0.001 and abs(r["dynamic_error_pp"]) < 1e-5
            rows.append(r)
    with (HERE / "closest-static.csv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.DictWriter(out, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
