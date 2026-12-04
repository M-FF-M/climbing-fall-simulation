"""Reproduce the exact-static fit, its budget history and two independent SciPy checks."""

import csv
import subprocess

from quarter_sine_seed import HERE, REPORT, ROOT
from analyse_ratings import catalogue
from latexplot import LatexPlot
from ratings import Ratings, fit_ratings, predicted_ratings


def example(name, *args):
    command = ["cargo", "run", "--quiet", "--offline", "--locked", "-p", "fall-core",
               "--example", name, "--", *map(str, args)]
    run = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True)
    return list(csv.DictReader(run.stdout.splitlines()))


def rust_fits(name, target, prior, budgets):
    """Run each budget from scratch. No information passes between these fits."""
    fields = ("power", "set_fraction", "tau_seed", "b_slope", "b_intercept")
    args = [target.peak, 100*target.dynamic, 100*target.static, *(prior[k] for k in fields)]
    runs = example("rating_correction", *args, "--budgets", *budgets)
    rows = []
    for r in runs:
        rows.append(dict(case=name, solver="Rust", budget=int(r["budget"]),
                         evaluations=int(r["evaluations"]), starts=int(r["starts"]), stop=r["stop"],
                         share=float(r["share"]), tau_s=float(r["tau_s"]), peak_kN=float(r["peak_kN"]),
                         dynamic_pct=float(r["dynamic_pct"]), static_pct=float(r["static_pct"])))
    return rows


def reference_fit(name, target, prior):
    _, _, ref, calls = fit_ratings(target, float(prior["power"]), initial_tau=float(prior["tau_seed"]),
                                   set_fraction=float(prior["set_fraction"]))
    peak, dynamic = predicted_ratings(ref)
    return dict(case=name, solver="SciPy", budget="", evaluations=calls, starts="", stop="",
                share=ref.share, tau_s=ref.tau, peak_kN=peak, dynamic_pct=100*dynamic,
                static_pct=100*ref.static_rating)


def verify(rows, target, reference):
    rust = rows[-1]
    for r in [*rows, reference]:
        r["force_error_kN"] = r["peak_kN"] - target.peak
        r["dynamic_error_pp"] = r["dynamic_pct"] - 100*target.dynamic
        assert abs(r["static_pct"] - 100*target.static) < 1e-11
    for key, tolerance in [("share", 0.0002), ("tau_s", 0.001), ("peak_kN", 0.0002), ("dynamic_pct", 0.003)]:
        assert abs(rust[key] - reference[key]) < tolerance, (key, rust[key], reference[key])


def figure(history):
    # Budgets are integers. The dot at n is the best available return when at
    # most n forward evaluations are allowed, including probes for derivatives.
    n = [r["evaluations"] for r in history]
    y = [max(abs(r["force_error_kN"])/0.1, abs(r["dynamic_error_pp"])) for r in history]
    plot = LatexPlot()
    plot.yscale("log")
    plot.plot([0, n[-1]], [1e-5, 1e-5], linestyle="--", color="tumOrange", linewidth=1)
    plot.scatter(n, y, color="sectionblue", tex_markersize=4)
    plot.xlabel("Trial evaluations")
    plot.ylabel(r"$\max(|r_1|,|r_2|)$")
    plot.xlim(0, n[-1]+1)
    plot.ylim(1e-10, 10)
    plot.tex_xticks([1, 4, 8, 12, 16, n[-1]])
    plot.tex_yticks([1e-10, 1e-7, 1e-5, 1e-3, 0.1, 10])
    plot.tex_width(8)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "exact-static-fit.tex"))
    plot.show_tex()


def main():
    measured = catalogue(next((ROOT / "measurements").glob("3_Report_*.csv")))
    with (REPORT / "catalogue-defaults.csv").open(newline="", encoding="utf-8") as src:
        held_out = next(r for r in csv.DictReader(src) if (r["held_out"], r["law"]) == ("3", "power"))
    assert held_out["training"].split() == ["1", "2", "4"]
    pooled, = example("calibration_defaults")
    # First obtain the stopping count with a full allowance, then reproduce all
    # intermediate budgets. The synthetic triple exercises the upper time bound.
    full, = rust_fits("IFT rope 3", measured, held_out, [270])
    assert full["stop"] == "Matched" and full["starts"] == 1
    history = rust_fits("IFT rope 3", measured, held_out, range(1, full["evaluations"]+1))
    assert history[-1] == dict(full, budget=full["evaluations"])
    measured_ref = reference_fit("IFT rope 3", measured, held_out)
    verify(history, measured, measured_ref)
    assert max(abs(history[-1]["force_error_kN"])/0.1, abs(history[-1]["dynamic_error_pp"])) < 1e-5
    figure(history)
    name = "Synthetic 8.35 kN / 32% / 8.5%"
    target = Ratings(8.35, 0.32, 0.085)
    boundary = rust_fits(name, target, pooled, [270])
    assert boundary[0]["stop"] == "StartsExhausted" and boundary[0]["starts"] == 3
    assert boundary[0]["tau_s"] == 5.0
    boundary_ref = reference_fit(name, target, pooled)
    verify(boundary, target, boundary_ref)
    with (HERE / "exact-static-fit.csv").open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, history[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows([*history, measured_ref, *boundary, boundary_ref])


if __name__ == "__main__":
    main()
