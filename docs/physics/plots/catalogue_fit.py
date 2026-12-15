"""Reproduce the native catalogue results and independently fit two approximate cases."""

import csv

import numpy as np
from scipy.optimize import least_squares

from exact_static_fit import HERE, ROOT, catalogue, example
from fixed_time_trials import gauge_material
from latexplot import LatexPlot
from ratings import GAUGE_RATIO, Ratings, SCALES, W, predicted_ratings


def independent(target, defaults):
    """Vary all three coordinates at once using the report's adaptive forward solver."""
    p, rho = float(defaults["power"]), float(defaults["set_fraction"])

    def candidate(x):
        return gauge_material(target, p, rho, np.exp(x[1]), x[0], x[2])

    def errors(x):
        try:
            prediction = predicted_ratings(candidate(x))
        except ValueError as exc:
            if str(exc) != "First arrest maximum outside time grid":
                raise
            # SciPy needs finite residuals for rejected steps. Score an
            # unbracketed probe above either starting cost and check the
            # accepted coordinates independently with the actual replay below.
            return np.array([1e4, 1e4])
        return (prediction - [target.peak, target.dynamic]) / SCALES

    # These starts bracket their first catch on the reference's 0.45 s grid.
    fits = [least_squares(errors, [u, np.log(tau), target.static], diff_step=0.0002,
                          bounds=([0.005, np.log(0.01), 0.001], [0.995, np.log(15), 0.40]))
            for u, tau in [(0.65, 5), (0.95, 12)]]
    best = min(fits, key=lambda fit: np.linalg.norm(fit.fun))
    assert best.success
    c = candidate(best.x)
    peak, dynamic = predicted_ratings(c)
    return dict(peak_kN=peak, dynamic_pct=100*dynamic, static_pct=100*c.static_rating,
                p=p, K_N=1000*W/c.instant**p, Kr0_N=1000*W/c.retarded,
                Kr1_N=1000*W/(c.retarded+c.added_strain), tau_s=c.tau,
                b_s=max(0, float(defaults["b_slope"])*c.tau+float(defaults["b_intercept"])))


def figure(target, defaults, native):
    # Hold the Rust result's share and recovery time fixed. Recover the share
    # from the 80 kg instant strain and the gauge equation on handbook page 10.
    p, gauge = native["p"], native["static_pct"]/100
    instant = (1000*W/native["K_N"])**(1/p)
    share = instant*(1-(1+gauge)*GAUGE_RATIO**(1/p))/gauge
    shortfalls = np.linspace(0, 1, 41)
    errors = []
    for shortfall in shortfalls:
        c = gauge_material(target, p, float(defaults["set_fraction"]), native["tau_s"],
                           share, target.static-shortfall/100)
        errors.append((predicted_ratings(c)-[target.peak, target.dynamic])/SCALES)
    force, dynamic = np.abs(errors).T
    plot = LatexPlot()
    plot.plot(shortfalls, np.hypot(force, dynamic), color="sectionblue", linewidth=1.2)
    plot.plot(shortfalls, force, color="tumOrange", linestyle="--")
    plot.plot(shortfalls, dynamic, color="black", linestyle=":")
    plot.scatter([-native["static_error_pp"]], [native["scaled_error"]], color="black", tex_markersize=5)
    plot.xlabel("Static shortfall (pp)")
    plot.ylabel("Scaled error")
    plot.xlim(0, 1.05)
    plot.ylim(0, 8)
    plot.tex_xticks([0.25, 0.5, 0.75, 1])
    plot.tex_yticks([0, 2, 4, 6, 8])
    plot.tex_width(8)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "catalogue-fit.tex"))
    plot.show_tex()


def main():
    defaults, = example("calibration_defaults")
    headers = [catalogue(p) for p in (ROOT / "measurements").glob("*_Report_*.csv")]
    assert len(headers) == 4
    ranges = [(min(values), max(values)) for values in
              zip(*[(r.peak, r.dynamic, r.static) for r in headers])]
    np.testing.assert_allclose(ranges, [(7.18, 8.35), (0.2709, 0.3474), (0.047, 0.087)], atol=1e-14, rtol=0)
    rows = []
    for peak, dynamic, static, status in [(8.35, 32, 8.5, "Matched"), (8.35, 32, 2, "DynamicMatch"),
                                          (9, 40, 6, "Approximate"), (4, 8, 6, "Approximate")]:
        target = Ratings(peak, dynamic/100, static/100)
        raw, = example("catalogue_fit", peak, dynamic, static, "--v1")
        assert raw["status"] == status and raw["version"] == defaults["version"]
        outside = any(not low <= v <= high for (low, high), v in zip(ranges, (peak, dynamic/100, static/100)))
        assert outside == (raw["outside_ift"] == "true")
        base = dict(status=status, version=defaults["version"], outside_ift=outside,
                    rated_kN=peak, rated_dynamic_pct=dynamic, rated_static_pct=static)
        native = dict(solver="Rust", **base,
                      **{k: float(v) for k, v in raw.items() if k not in ("status", "version", "outside_ift")})
        group = [native]
        if status == "Approximate":
            ref = dict(solver="SciPy", **base, **independent(target, defaults))
            for key, tol in [("peak_kN", 0.0004), ("dynamic_pct", 0.004), ("static_pct", 0.003)]:
                assert abs(native[key]-ref[key]) < tol, (key, native[key], ref[key])
            group.append(ref)
        for r in group:
            for key, error in [("force_error_kN", r["peak_kN"]-peak), ("dynamic_error_pp", r["dynamic_pct"]-dynamic),
                               ("static_error_pp", r["static_pct"]-static)]:
                if key in r:
                    assert abs(r[key]-error) < 1e-12
                else:
                    r[key] = error
            r["scaled_error"] = np.hypot(r["force_error_kN"]/0.1, r["dynamic_error_pp"])
            rows.append(r)
        if peak == 9:
            figure(target, defaults, native)
    with (HERE / "catalogue-fit.csv").open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
