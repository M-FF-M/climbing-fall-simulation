"""Reproduce the held-out shortening-multiplier experiment in Appendix D.6."""

import csv

import numpy as np

from held_out_fits import (ARM, COEFFICIENTS, HERE, L, MEASUREMENTS, REPORT, TIME, V0, example,
                           integrate, read_drop, report_material, report_rows, rust_fit, two_catch_defaults)
from held_out_scores import REPORT_SCORES, compare_scores, history_scores, means, rust_scoring_trace
from catalogue_study import catalogue, score, train_shortening_scale
from fit_drop import write_rows
from latexplot import LatexPlot


FACTORS = (1.0, 0.75, 1.25, 1.5, 2.0)  # Test the baseline first to preserve an exact tie.
TRAINING_KEYS = ("first_force_mean_rms_kN", "apex_mae_cm", "peak2_mae_kN", "tail_mae_cm")
POLICIES = ("baseline", "training-selected b", "double b")


def scaled(fit, factor):
    """Keep the original catalogue fit, changing only taut shortening mobility."""
    return dict(fit, b_s=fit["b_s"] * factor)


def train(training, prior, step_us):
    """Use one common prior estimated on these three ropes, as in Appendix D.6."""
    errors = {factor: [] for factor in FACTORS}
    for path, drop in training:
        target = catalogue(path)
        header = [drop.diagnostics[k] for k in ("reported_peak_kN", "reported_dynamic_elongation_percent",
                                                "reported_static_elongation_percent")]
        fit = rust_fit(header, prior, step_us)
        for factor in FACTORS:
            material, trace = rust_scoring_trace(scaled(fit, factor), step_us)
            s = score(drop, target, material, trace)
            errors[factor].append((s["first_force_rms_kN"], abs(s["apex_error_cm"]),
                                   abs(s["peak2_error_kN"]), abs(s["tail_model_cm"] - s["tail_obs_cm"])))
    averages = {factor: np.mean(scores, axis=0) for factor, scores in errors.items()}
    # Absolute increases allowed over this training group's baseline, in kN, cm and kN.
    limits = averages[1.0][:3] + [0.10, 2.5, 0.10]
    allowed = [factor for factor in FACTORS if np.all(averages[factor][:3] <= limits)]
    selected = min(allowed, key=lambda factor: averages[factor][3])
    candidates = [dict(multiplier=f, eligible=f in allowed, selected=f == selected,
                       **dict(zip(TRAINING_KEYS, averages[f]))) for f in FACTORS]
    return selected, candidates


def reference(drop, target, report):
    """Replay the published material, including the 1.5 kN crossing newly scored in C6a."""
    material = report_material(report)
    trace = integrate(material, TIME, L, V0)
    scores = history_scores(drop, target, material, trace)
    for key in REPORT_SCORES:
        np.testing.assert_allclose(scores[key], float(report[key]), rtol=0, atol=2e-5, err_msg=key)
    return trace, scores


def check_ratings(fit, fit_row):
    """Reconstruct all three ratings through the public native prediction routine."""
    args = [fit[k] for k in ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s")]
    row, = [r for r in example("rating_prediction", *args) if r["step_us"] == "50"]
    # The C6 CSV converts native N to kN, so allow one unit of roundoff there.
    np.testing.assert_allclose(float(row["peak_N"]), 1000 * float(fit_row["peak_kN"]), rtol=3e-16, atol=0)
    for key in ("dynamic_pct", "static_pct"):
        assert float(row[key]) == float(fit_row[key]), key


def plot_rebounds(drop, baseline, selected):
    """Show the first rebound and the late oscillations on their natural length scales."""
    th = drop.height_time - drop.onset
    early = (th >= 0) & (th <= 1.2)
    late = (th >= 2.0) & (th <= 3.5)
    left, right = LatexPlot(), LatexPlot()
    for tr, color, style in [(baseline, "sectionblue", "-"), (selected, "tumOrange", "--")]:
        h = ARM - L * (1 + tr.strain)
        window = TIME <= 1.2
        left.plot(TIME[window], h[window], color=color, linestyle=style, linewidth=1.1)
        # Compare on the same camera frames and with the same centring as the RMS score.
        frames = np.interp(th[late], TIME, h)
        right.plot(th[late], 100 * (frames - frames.mean()), color=color, linestyle=style, linewidth=1.1)
    left.scatter(th[early], drop.height[early], color="black", tex_markersize=1.7)
    observed = drop.height[late]
    right.scatter(th[late], 100 * (observed - observed.mean()), color="black", tex_markersize=1.7)
    left.xlim(0, 1.2)
    left.ylim(-3.5, -1.9)
    left.tex_xticks([0, .4, .8, 1.2])
    left.tex_yticks([-3.5, -3, -2.5, -2])
    right.xlim(2, 3.5)
    right.ylim(-15, 12)
    right.tex_xticks([2, 2.5, 3, 3.5])
    right.tex_yticks([-10, 0, 10])
    for panel, name in [(left, "rebound"), (right, "settling")]:
        panel.tex_axes_at_lower_bounds()
        panel.tex_width(5.5)
        panel.tex_height(2.8)
        panel.tex_code_length(1)
        panel.tex_save_to_file(str(HERE / f"shortening-{name}.tex"))
        panel.show_tex()


def handbook_table(summaries):
    """Write the three native comparisons in published units, rounding only for display."""
    titles = {"baseline": "Baseline", "training-selected b": "Training-selected", "double b": "Always double"}
    lines = []
    for r in summaries:
        if r["step_us"] == 50:
            lines.append(f'{titles[r["policy"]]} & {r["first_force_mean_rms_kN"]:.3f}'
                         f' & {r["apex_mae_cm"]:.2f} & {r["peak2_mae_kN"]:.3f}'
                         f' & {r["cross_mae_cm"]:.2f} & {r["tail_mae_cm"]:.2f}' + r" \\")
    (HERE / "shortening-table.tex").write_text("\n".join(lines) + "\n", encoding="utf-8")


def main():
    records = [(p, read_drop(p)) for p in sorted(MEASUREMENTS.glob("*_Report_*.csv"))]
    assert [d.name for _, d in records] == ["1", "2", "3", "4"]
    baseline = report_rows("catalogue-fits.csv", "name", "drop")
    with (REPORT / "catalogue-sensitivity.csv").open(newline="", encoding="utf-8") as src:
        sensitivity = {(r["drop"], r["policy"]): r for r in csv.DictReader(src) if r["name"] == "power"}
    with (HERE / "held-out-fits.csv").open(newline="", encoding="utf-8") as src:
        fits = {(r["drop"], int(r["step_us"])): r for r in csv.DictReader(src) if r["solver"] == "Rust"}

    grid, rows = [], []
    for path, drop in records:
        training = [(p, d) for p, d in records if p != path]
        ids = " ".join(d.name for _, d in training)
        prior = two_catch_defaults(training)[0]["power"]
        python_choice = train_shortening_scale(training, prior)
        choices = {}
        for step_us in (50, 25):
            choice, candidates = train(training, prior, step_us)
            assert choice == python_choice, (drop.name, step_us, choice, python_choice)
            choices[step_us] = choice
            grid.extend(dict(held_out=drop.name, training=ids, step_us=step_us, **c) for c in candidates)

        # All choices are frozen before scoring this specimen's waveform.
        targets = {policy: sensitivity[drop.name, policy] for policy in POLICIES[1:]}
        targets["baseline"] = baseline[drop.name]
        assert python_choice == float(targets["training-selected b"]["b_multiplier"])
        target = catalogue(path)
        base = dict(drop=drop.name, training=ids)
        references = {}
        for policy in POLICIES:
            r = targets[policy]
            tr, s = reference(drop, target, r)
            references[policy] = (tr, s)
            rows.append(dict(**base, solver="Appendix D", step_us="", policy=policy,
                             multiplier=float(r.get("b_multiplier", 1)), b_s=float(r["b"]), **s))

        for step_us, choice in choices.items():
            fit_row = fits[drop.name, step_us]
            assert fit_row["training"] == ids
            fit = {k: float(fit_row[k]) for k in COEFFICIENTS}
            traces = {}
            for policy, factor in zip(POLICIES, (1.0, choice, 2.0)):
                altered = scaled(fit, factor)
                material, trace = rust_scoring_trace(altered, step_us)
                traces[policy] = trace
                s = history_scores(drop, target, material, trace)
                ref_trace, ref_scores = references[policy]
                df = 1000 * np.max(np.abs(trace.force - ref_trace.force))
                dh = 1000 * L * np.max(np.abs(trace.strain - ref_trace.strain))
                compare_scores(s, ref_scores, dict(fit_row, max_trace_force_diff_N=df, max_trace_height_diff_mm=dh))
                if step_us == 50:
                    check_ratings(altered, fit_row)
                rows.append(dict(**base, solver="Rust", step_us=step_us, policy=policy,
                                 multiplier=factor, b_s=altered["b_s"], **s))
            loading = slice(None, np.flatnonzero(traces["baseline"].rate < 0)[0])
            for trace in traces.values():
                np.testing.assert_array_equal(trace.force[loading], traces["baseline"].force[loading])
                np.testing.assert_array_equal(trace.strain[loading], traces["baseline"].strain[loading])
            if drop.name == "3" and step_us == 50:
                plot_rebounds(drop, traces["baseline"], traces["training-selected b"])

    summaries = []
    for solver, step in [("Appendix D", ""), ("Rust", 50), ("Rust", 25)]:
        for policy in POLICIES:
            group = [r for r in rows if (r["solver"], r["step_us"], r["policy"]) == (solver, step, policy)]
            assert [r["drop"] for r in group] == ["1", "2", "3", "4"]
            summaries.append(dict(solver=solver, step_us=step, policy=policy, **means(group)))
    # Check D.6 at its printed precision. The CSV keeps the finer values for
    # distinguishing integrator differences from the effect of changing b.
    printed = [(.436, 4.6, .308, 2.89), (.496, 9.1, .127, 1.78), (.643, 11.9, .414, 1.19)]
    for row, expected in zip(summaries[:3], printed):
        assert tuple(round(row[k], n) for k, n in zip(TRAINING_KEYS, (3, 1, 3, 2))) == expected
    # These are numerical replay tolerances, in the units of the score columns.
    # They are distinct from the margins used to select a candidate on training data.
    tolerances = dict(first_force_mean_rms_kN=.001, apex_mae_cm=.05, peak2_mae_kN=.002,
                      cross_mae_cm=.02, tail_mae_cm=.01)
    for ref, coarse, fine in zip(summaries[:3], summaries[3:6], summaries[6:]):
        assert ref["policy"] == coarse["policy"] == fine["policy"]
        for key, limit in tolerances.items():
            assert abs(fine[key] - ref[key]) <= abs(coarse[key] - ref[key]) <= limit, (ref["policy"], key)
    write_rows(HERE / "shortening-training.csv", grid)
    write_rows(HERE / "shortening-scores.csv", rows)
    write_rows(HERE / "shortening-means.csv", summaries)
    handbook_table(summaries)


if __name__ == "__main__":
    main()
