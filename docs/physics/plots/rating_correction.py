"""Reproduce the Rust and Appendix D first corrections for held-out IFT rope 3."""

import csv
import subprocess
from dataclasses import replace

import numpy as np

from quarter_sine_seed import HERE, REPORT, ROOT
from analyse_ratings import catalogue
from latexplot import LatexPlot
from ratings import fit_ratings, material, predicted_ratings


def main():
    target = catalogue(next((ROOT / "measurements").glob("3_Report_*.csv")))
    with (REPORT / "catalogue-defaults.csv").open(newline="", encoding="utf-8") as src:
        prior = next(r for r in csv.DictReader(src) if (r["held_out"], r["law"]) == ("3", "power"))
    assert prior["training"].split() == ["1", "2", "4"]
    power, rho, tau, slope, intercept = (float(prior[k]) for k in
                                          ("power", "set_fraction", "tau_seed", "b_slope", "b_intercept"))
    args = [target.peak, 100*target.dynamic, 100*target.static, power, rho, tau, slope, intercept]
    run = subprocess.run(["cargo", "run", "--quiet", "--offline", "--locked", "-p", "fall-core",
                          "--example", "rating_correction", "--", *map(str, args)], cwd=ROOT,
                         text=True, check=True, stdout=subprocess.PIPE)
    rust = [{k: (v if k == "stage" else float(v)) for k, v in row.items()}
            for row in csv.DictReader(run.stdout.splitlines())]
    assert [r["stage"] for r in rust] == ["seed", "corrected"]

    def replay(share, time_s):
        trial = material(target.static, share, time_s, power)
        extra = rho * target.dynamic * trial.hanging_length / trial.length
        peak, dynamic = predicted_ratings(replace(trial, added_strain=extra))
        return dict(share=share, tau_s=time_s, peak_kN=peak, dynamic_pct=100*dynamic,
                    static_pct=100*trial.static_rating)

    def errors(row):
        return np.array([row["peak_kN"]-target.peak, row["dynamic_pct"]-100*target.dynamic])

    def scaled(row):
        return errors(row) / [0.1, 1.]

    # Keep both comparisons: identical parameters isolate the forward solver,
    # and the first callback of the existing fitter checks the correction itself.
    seed, first, _, _ = fit_ratings(target, power, set_fraction=rho, initial_tau=tau)
    np.testing.assert_allclose([rust[0]["share"], rust[0]["tau_s"]], [seed.share, seed.tau],
                               atol=1e-13, rtol=0)
    scipy_first = replay(first.share, first.tau)
    rows = []
    for row in rust:
        other = replay(row["share"], row["tau_s"])
        np.testing.assert_allclose(other["peak_kN"], row["peak_kN"], atol=0.0002, rtol=0)
        np.testing.assert_allclose(other["dynamic_pct"], row["dynamic_pct"], atol=0.003, rtol=0)
        rows.extend([dict(solver="Rust", **row), dict(solver="Python", stage=row["stage"], **other)])
    rows.append(dict(solver="Python", stage="SciPy first correction", **scipy_first))
    np.testing.assert_allclose(rust[1]["share"], first.share, atol=0.0002, rtol=0)
    np.testing.assert_allclose(rust[1]["tau_s"], first.tau, atol=0.001, rtol=0)
    assert np.linalg.norm(scaled(rust[1])) < np.linalg.norm(scaled(rust[0]))
    for row in rows:
        row["force_error_kN"], row["dynamic_error_pp"] = errors(row)
        row["scaled_norm"] = np.linalg.norm(scaled(row))
        assert abs(row["static_pct"] - 100*target.static) < 1e-11
    with (HERE / "rating-correction.csv").open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)

    # Replay points on the straight segment in (u, log τ). The plot shows only
    # the proposed single step. These intermediate points are figure samples.
    fractions = np.linspace(0, 1, 13)
    u = [r["share"] for r in rust]
    log_tau = np.log([r["tau_s"] for r in rust])
    path = np.array([scaled(replay(u[0]+f*(u[1]-u[0]), np.exp(log_tau[0]+f*(log_tau[1]-log_tau[0]))))
                     for f in fractions])
    plot = LatexPlot()
    for i, (style, color) in enumerate([("-", "sectionblue"), ("--", "tumOrange")]):
        plot.plot(fractions, path[:, i], color=color, linestyle=style, linewidth=1.2)
        plot.scatter([0, 1], [scaled(r)[i] for r in rust], color="black", tex_markersize=4)
    plot.xlabel("Step fraction")
    plot.ylabel("Scaled error")
    plot.xlim(0, 1.05)
    plot.ylim(-3.2, 0)
    plot.tex_xticks([0.25, 0.5, 0.75, 1])
    plot.tex_yticks([-3, -2, -1, 0])
    plot.tex_width(8)
    plot.tex_height(2.6)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "rating-correction.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
