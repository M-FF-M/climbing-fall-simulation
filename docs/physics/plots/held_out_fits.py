"""Fit the four IFT ropes blind to their histories and reproduce handbook Figure 21."""

import csv

import numpy as np

from calibration_defaults import HERE, MEASUREMENTS, REPORT, read_drop, two_catch_defaults, verify
from catalogue_study import ARM, L, TIME, V0, Material, integrate
from drop_rig import rust_drop
from exact_static_fit import example
from latexplot import LatexPlot


def report_rows(filename, law_column, drop_column):
    with (REPORT / filename).open(encoding="utf-8", newline="") as src:
        rows = [r for r in csv.DictReader(src) if r[law_column] == "power"]
    if sorted(r[drop_column] for r in rows) != ["1", "2", "3", "4"]:
        raise ValueError(f"Expected one power-law row per IFT rope in {filename}")
    return {r[drop_column]: r for r in rows}


def report_material(row):
    return Material("power", **{k: float(row[k]) for k in ("k", "k2", "ratio", "p", "tau", "b")})


def rust_fit(ratings, prior, step_us):
    """Only these three catalogue inputs and training constants reach the fitter."""
    raw, = example("catalogue_fit", *ratings, "--defaults", prior.power, prior.set_fraction,
                   prior.tau_seed, prior.b_slope, prior.b_intercept, 1000 // step_us)
    if (raw["status"], raw["version"], raw["outside_ift"]) != ("Matched", "supplied", "false"):
        raise ValueError(f"Unexpected fit for {ratings}: {raw}")
    return {k: float(v) for k, v in raw.items() if k not in ("status", "version", "outside_ift")}


def rust_history(fit, step_us):
    """Replay with fitted shortening active through all catches on Appendix D's grid."""
    coeffs = [fit[k] for k in ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s")]
    tr = rust_drop(step_us, round(1000 * TIME[-1]), coeffs, sample_us=1000)
    np.testing.assert_allclose(tr["time_s"], TIME, rtol=0, atol=1e-9)
    np.testing.assert_allclose(tr["height_m"], ARM - L * (1 + tr["strain"]), rtol=0, atol=3e-12)
    return tr


def overlay(drop, tr):
    """Use Appendix D's independently aligned traces and each first rebound apex."""
    tf, th = drop.time - drop.onset, drop.height_time - drop.onset
    caught = (tf >= 0) & (tf <= th[drop.apex])
    travel = drop.taut_height - np.interp(tf[caught], th, drop.height)
    loop = LatexPlot()
    loop.plot(np.maximum(travel, 0), drop.force[caught], color="black", linewidth=1.0)
    # Rust velocity is positive upwards. The first apex ends the first rebound.
    apex = np.flatnonzero((tr["velocity_m_s"][:-1] > 0) & (tr["velocity_m_s"][1:] <= 0))[0] + 1
    first = tr[:apex+1]
    loop.plot(np.maximum(L * first["strain"], 0), first["tension_n"] / 1000,
              color="sectionblue", linestyle="--", linewidth=1.2)
    loop.xlim(0, 1.35)
    loop.ylim(-0.15, 9)
    loop.tex_xticks([0, 0.4, 0.8, 1.2])
    loop.tex_yticks([2, 4, 6, 8])

    height = LatexPlot()
    # End both curves at the last available frame. Keep the measured turning
    # points when thinning markers to every other camera frame for legibility.
    visible = np.flatnonzero(th >= 0)
    frames = np.union1d(visible[::2], [drop.bottom, drop.apex, drop.second_bottom, visible[-1]])
    shown = tr["time_s"] < th[-1]
    times = np.r_[tr["time_s"][shown], th[-1]]
    height.plot(times, np.interp(times, tr["time_s"], tr["height_m"]),
                color="sectionblue", linewidth=1.1)
    height.scatter(th[frames], drop.height[frames], color="black", tex_markersize=1.6)
    height.xlim(0, 4.25)
    height.ylim(-3.7, -1.9)
    height.tex_axes_at_lower_bounds()
    height.tex_xticks([0, 1, 2, 3, 4])
    height.tex_yticks([-3.5, -3, -2.5, -2])
    for panel in (loop, height):
        panel.tex_width(5.5)
        panel.tex_height(2.70)
        panel.tex_code_length(1)
    return loop.show_tex(print_result=False), height.show_tex(print_result=False)


COEFFICIENTS = ("p", "K_N", "Kr0_N", "Kr1_N", "tau_s", "b_s")
RATINGS = ("peak_kN", "dynamic_pct", "static_pct")


def main():
    records = [(p, read_drop(p)) for p in sorted(MEASUREMENTS.glob("*_Report_*.csv"))]
    if [drop.name for _, drop in records] != ["1", "2", "3", "4"]:
        raise ValueError("Expected the four IFT specimens in drop order")
    priors = report_rows("catalogue-defaults.csv", "law", "held_out")
    reference = report_rows("catalogue-fits.csv", "name", "drop")
    rows, panels = [], []
    for path, drop in records:
        training = [(p, other) for p, other in records if p != path]
        ids = " ".join(other.name for _, other in training)
        prior = two_catch_defaults(training)[0]["power"]
        archived = priors[drop.name]
        assert ids == archived["training"]
        verify(prior, archived, f"held-out drop {drop.name}")

        # read_drop copies the three original header values into diagnostics.
        # Keep the published percent here, avoiding a fraction/percent round trip.
        target = [drop.diagnostics[k] for k in ("reported_peak_kN", "reported_dynamic_elongation_percent",
                                                "reported_static_elongation_percent")]
        row = reference[drop.name]
        np.testing.assert_allclose(target, [float(row["rated_" + k]) for k in RATINGS], rtol=0, atol=1e-12)
        ref = report_material(row)
        expected = dict(p=ref.p, K_N=1000 * ref.k, Kr0_N=1000 * ref.k2,
                        Kr1_N=1000 * ref.k2 * ref.ratio, tau_s=ref.tau, b_s=ref.b,
                        **{k: float(row[k]) for k in RATINGS})
        history = integrate(ref, TIME, L, V0)
        ref_height = ARM - L * (1 + history.strain)
        base = dict(drop=drop.name, training=ids, **dict(zip(("rated_" + k for k in RATINGS), target)))
        rows.append(dict(**base, solver="Appendix D", step_us="", **expected,
                         max_trace_force_diff_N=0, max_trace_height_diff_mm=0))
        for step_us in (50, 25):
            fit = rust_fit(target, prior, step_us)
            tr = rust_history(fit, step_us)
            df = np.max(np.abs(tr["tension_n"] - 1000 * history.force))
            dh = 1000 * np.max(np.abs(tr["height_m"] - ref_height))
            rows.append(dict(**base, solver="Rust", step_us=step_us,
                             **{k: fit[k] for k in (*COEFFICIENTS, *RATINGS)},
                             max_trace_force_diff_N=df, max_trace_height_diff_mm=dh))
            if step_us == 50:
                loop, height = overlay(drop, tr)
                panels.append(r"\textbf{" + drop.name + "} & " + loop + " & " + height + r" \\")
            print(f"Drop {drop.name}, {step_us} us: {df:.3f} N and {dh:.3f} mm maximum "
                  f"trajectory difference from Appendix D")

        # Independent reference, with units and time grid held fixed. The
        # first-order mechanical update should converge as its step is halved.
        coarse, fine = rows[-2:]
        for k in COEFFICIENTS:
            np.testing.assert_allclose(coarse[k], expected[k], rtol=5e-4, atol=1e-12)
            assert abs(fine[k] - expected[k]) <= abs(coarse[k] - expected[k]) + 1e-12, (drop.name, k)
        for k, tolerance in zip(RATINGS, (1e-6, 1e-5, 1e-9)):
            for result in (coarse, fine):
                assert abs(result[k] - expected[k]) <= tolerance, (drop.name, k)
        for k in ("max_trace_force_diff_N", "max_trace_height_diff_mm"):
            assert fine[k] < coarse[k], (drop.name, k)
        assert coarse["max_trace_force_diff_N"] < 7 and coarse["max_trace_height_diff_mm"] < 0.9

    with (HERE / "held-out-fits.csv").open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    (HERE / "held-out-overlays.tex").write_text("\n".join(panels) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
