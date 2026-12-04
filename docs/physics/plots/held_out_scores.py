"""Score the frozen C6 catalogue fits against the four IFT histories (handbook Figure 22)."""

import csv
from typing import NamedTuple

import numpy as np

from held_out_fits import (ARM, COEFFICIENTS, HERE, L, MEASUREMENTS, REPORT, TIME, V0, Material,
                           integrate, read_drop, report_material, report_rows, rust_history)
from catalogue_study import WEIGHT, catalogue, equilibrium, score
from fit_drop import write_rows
from latexplot import LatexPlot
from recovery_comparison import crossing_position


class ScoringTrace(NamedTuple):
    """The three channels consumed by the report. Rate is positive on descent, in 1/s."""
    strain: np.ndarray
    rate: np.ndarray
    force: np.ndarray  # kN


REPORT_SCORES = ("first_force_rms_kN", "first_peak_time_error_ms", "bottom_error_cm",
                 "apex_error_cm", "early_height_rms_cm", "peak2_kN", "peak2_error_kN",
                 "equilibrium_error_cm", "tail_obs_cm", "tail_model_cm")


def rust_scoring_trace(fit, step_us):
    """Replay the native coefficients, then express its channels in the report's units."""
    native = rust_history(fit, step_us)
    trace = ScoringTrace(native["strain"], -native["velocity_m_s"] / L, native["tension_n"] / 1000)
    material = Material("power", k=fit["K_N"] / 1000, k2=fit["Kr0_N"] / 1000,
                        tau=fit["tau_s"], p=fit["p"], b=fit["b_s"], ratio=fit["Kr1_N"] / fit["Kr0_N"])
    return material, trace


def rust_scores(drop, target, fit, step_us):
    return history_scores(drop, target, *rust_scoring_trace(fit, step_us))


def history_scores(drop, target, material, trace):
    """Score only after fitting. Both engines use the published report's measurement windows."""
    result = score(drop, target, material, trace)
    result = {k: result[k] for k in REPORT_SCORES}
    tf, th = drop.time - drop.onset, drop.height_time - drop.onset
    after = th[drop.apex]
    measured_x = drop.taut_height - np.interp(tf, th, drop.height)
    model_x = L * trace.strain
    measured_cross = crossing_position(tf, drop.force, measured_x, after)
    model_cross = crossing_position(TIME, trace.force, model_x, after)
    # The report gates both searches at the measured apex. Verify that on this
    # specimen the same model crossing lies on its own second downward excursion.
    turns = np.flatnonzero(np.diff(np.signbit(trace.rate))) + 1
    apex, second_bottom = turns[1:3]
    own_cross = crossing_position(TIME[:second_bottom+1], trace.force[:second_bottom+1],
                                  model_x[:second_bottom+1], TIME[apex])
    assert model_cross == own_cross, (drop.name, model_cross, own_cross)
    h_rest = np.median(drop.height[-20:])
    h_equilibrium = ARM - L * (1 + equilibrium(material, WEIGHT, softened=True))
    np.testing.assert_allclose(100 * (h_equilibrium - h_rest), result["equilibrium_error_cm"],
                               rtol=0, atol=1e-10)
    result.update(cross_obs_m=measured_cross, cross_model_m=model_cross,
                  cross_error_cm=100 * (model_cross - measured_cross),
                  rest_obs_m=h_rest, equilibrium_model_m=h_equilibrium,
                  tail_error_cm=result["tail_model_cm"] - result["tail_obs_cm"])
    return result


def means(rows):
    """Equal weight per specimen. Keep directions in the per-drop rows."""
    def average(key, absolute=False):
        values = [r[key] for r in rows]
        return np.mean(np.abs(values) if absolute else values)

    return dict(first_force_mean_rms_kN=average("first_force_rms_kN"),
                apex_mae_cm=average("apex_error_cm", True),
                peak2_mae_kN=average("peak2_error_kN", True),
                cross_mae_cm=average("cross_error_cm", True),
                rest_mean_bias_cm=average("equilibrium_error_cm"),
                rest_mae_cm=average("equilibrium_error_cm", True),
                tail_mae_cm=average("tail_error_cm", True))


def compare_scores(native, reference, fit_row):
    # On a common time grid the change in force RMS or peak is bounded by the
    # largest pointwise force change. The same bound in height applies to
    # height RMS and centred RMS (subtracting the mean is an orthogonal projection).
    df = float(fit_row["max_trace_force_diff_N"]) / 1000
    dh = float(fit_row["max_trace_height_diff_mm"]) / 10
    limits = {"first_force_rms_kN": df, "peak2_error_kN": df, "early_height_rms_cm": dh,
              "bottom_error_cm": dh, "apex_error_cm": dh, "tail_model_cm": dh,
              "first_peak_time_error_ms": 1.0, "tail_obs_cm": 0.0, "cross_obs_m": 0.0,
              "equilibrium_error_cm": 0.001, "cross_error_cm": 0.02}
    # Apex time can move to the next grid sample. Check its height explicitly.
    # For the interpolated crossing and analytic equilibrium, check absolute
    # agreement to 0.2 mm and 0.01 mm respectively.
    for key, limit in limits.items():
        np.testing.assert_allclose(native[key], reference[key], atol=limit + 1e-10, rtol=0,
                                   err_msg=f"Drop {fit_row['drop']}, {fit_row['step_us']} us, {key}")


def comparison_panel(rows, observed, predicted, scale, ticks, top, filename):
    """Join the measurement and prediction for each rope. The gaps are in physical units."""
    panel = LatexPlot()
    for row in rows:
        x = int(row["drop"])
        obs, pred = scale * row[observed], scale * row[predicted]
        panel.plot([x, x], [obs, pred], color="black", linewidth=0.7)
        panel.scatter([x], [obs], color="black", marker="s", tex_markersize=4.5)
        panel.scatter([x], [pred], color="sectionblue", tex_markersize=5)
    panel.xlim(0.5, 4.5)
    panel.ylim(0, top)
    panel.tex_axes_at_lower_bounds()
    panel.tex_xticks([1, 2, 3, 4])
    panel.tex_yticks(ticks)
    panel.tex_width(5.5)
    panel.tex_height(2.7)
    panel.tex_code_length(1)
    panel.tex_save_to_file(str(HERE / filename))
    panel.show_tex()


def handbook_table(rows, summaries):
    """Keep the per-drop signs and the independently rounded means in the handbook."""
    lines = []
    for r in rows:
        if r["step_us"] == 50:
            lines.append(f'{r["drop"]} & {r["first_force_rms_kN"]:.4f} & {r["apex_error_cm"]:+.2f}'
                         f' & {r["peak2_error_kN"]:+.4f} & {r["cross_error_cm"]:+.2f}'
                         f' & {r["equilibrium_error_cm"]:+.2f} & {r["tail_error_cm"]:+.2f}' + r" \\")
    lines.append(r"\hline")
    for r in summaries:
        label = r["solver"] if r["solver"] == "Appendix D" else rf'Rust, {r["step_us"]}\,$\mu$s'
        lines.append(f'{label} & {r["first_force_mean_rms_kN"]:.4f} & {r["apex_mae_cm"]:.2f}'
                     f' & {r["peak2_mae_kN"]:.4f} & {r["cross_mae_cm"]:.2f}'
                     f' & {r["rest_mae_cm"]:.2f} & {r["tail_mae_cm"]:.2f}' + r" \\")
    (HERE / "held-out-scores-table.tex").write_text("\n".join(lines) + "\n", encoding="utf-8")


def main():
    archived = report_rows("catalogue-fits.csv", "name", "drop")
    with (HERE / "held-out-fits.csv").open(newline="", encoding="utf-8") as src:
        fits = [r for r in csv.DictReader(src) if r["solver"] == "Rust"]
    # Appendix D's second-loop figure uses history fits. Only its measured
    # crossing is shared. Recompute the catalogue prediction with its own material.
    with (REPORT / "recovery-comparison.csv").open(newline="", encoding="utf-8") as src:
        measured_crossings = {r["drop"]: float(r["crossing_obs_m"]) for r in csv.DictReader(src)
                              if r["fit"] == "Report fit"}
    rows = []
    for path in sorted(MEASUREMENTS.glob("*_Report_*.csv")):
        drop = read_drop(path)
        target = catalogue(path)
        report = archived[drop.name]
        material = report_material(report)
        ref = history_scores(drop, target, material, integrate(material, TIME, L, V0))
        # Allow roundoff and small adaptive-solver differences across SciPy builds.
        for key in REPORT_SCORES:
            np.testing.assert_allclose(ref[key], float(report[key]), rtol=0, atol=2e-5, err_msg=key)
        np.testing.assert_allclose(ref["cross_obs_m"], measured_crossings[drop.name], rtol=0, atol=1e-10)
        rows.append(dict(drop=drop.name, solver="Appendix D", step_us="", **ref))
        native_fits = [r for r in fits if r["drop"] == drop.name]
        assert sorted(int(r["step_us"]) for r in native_fits) == [25, 50]
        for r in native_fits:
            assert set(r["training"].split()) == set(archived) - {drop.name}
            fit = {k: float(r[k]) for k in COEFFICIENTS}
            step_us = int(r["step_us"])
            native = rust_scores(drop, target, fit, step_us)
            compare_scores(native, ref, r)
            rows.append(dict(drop=drop.name, solver="Rust", step_us=step_us, **native))

    summaries = []
    for solver, step in [("Appendix D", ""), ("Rust", 50), ("Rust", 25)]:
        group = [r for r in rows if (r["solver"], r["step_us"]) == (solver, step)]
        assert [r["drop"] for r in group] == ["1", "2", "3", "4"]
        summaries.append(dict(solver=solver, step_us=step, **means(group)))
        if step == 50:
            comparison_panel(group, "cross_obs_m", "cross_model_m", 100, [0, 20, 40, 60, 80], 83,
                             "held-out-crossings.tex")
            comparison_panel(group, "tail_obs_cm", "tail_model_cm", 1, [0, 2, 4, 6], 6.2,
                             "held-out-tail.tex")
    # Check the means printed in D.6 at their published precision.
    for key, value, places in [("first_force_mean_rms_kN", .436, 3), ("apex_mae_cm", 4.6, 1),
                               ("peak2_mae_kN", .308, 3), ("tail_mae_cm", 2.89, 2)]:
        assert round(summaries[0][key], places) == value, key
    write_rows(HERE / "held-out-scores.csv", rows)
    write_rows(HERE / "held-out-score-means.csv", summaries)
    handbook_table(rows, summaries)


if __name__ == "__main__":
    main()
