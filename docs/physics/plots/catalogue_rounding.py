"""Reproduce the public catalogue fitter's rounding experiment and handbook Figure 24."""

import csv
from itertools import product

import numpy as np

from drop_rebound import Trace, metrics
from exact_static_fit import example
from held_out_fits import ARM, HERE, L, rust_history
from latexplot import LatexPlot
from ratings import GAUGE_RATIO, W


# Synthetic label with the same assumed printing precision as the earlier
# eight-corner experiment in measurements/drop_fit/analyse_ratings.py.
NOMINAL = (8.0, 32.0, 7.0)       # kN, % dynamic, % static
HALF_STEP = (0.05, 0.5, 0.05)    # kN, percentage points, percentage points
CENTRE = (0, 0, 0)


def replay(ratings):
    """Use exactly the three arguments a catalogue user supplies, with the pooled defaults."""
    raw, = example("catalogue_fit", *ratings)
    metadata = {k: raw[k] for k in ("status", "version", "outside_ift")}
    assert metadata == dict(status="Matched", version="ift-two-catch-v1", outside_ift="false")
    fit = {k: float(v) for k, v in raw.items() if k not in metadata}
    trace = rust_history(fit, 50)
    # End at the second rebound apex. The shared two-catch metric locates
    # both force peaks and interpolates each turning point on the 1 ms grid.
    turns = np.flatnonzero(np.diff(np.signbit(trace["velocity_m_s"]))) + 1
    assert len(turns) >= 4
    first_two = trace[:turns[3] + 1]
    h = first_two["height_m"]
    events = metrics(first_two["time_s"], Trace(h[0] - h, h, first_two["tension_n"]))
    bottom_depth = -events["lowest_height_m"]

    # Independently recover the two equilibrium lengths from tensile strain
    # before impact. A depth below the orifice excludes the fixed rig arm.
    lengths = []
    for load_n in (1000 * W * GAUGE_RATIO, 1000 * W):
        strain = (load_n / fit["K_N"])**(1 / fit["p"]) + load_n / fit["Kr0_N"]
        lengths.append(L * (1 + strain))
    l5, l80 = lengths
    observed = [events["first_peak_n"] / 1000, 100 * ((bottom_depth + ARM) / l80 - 1), 100 * (l80 / l5 - 1)]
    reported = [fit[k] for k in ("peak_kN", "dynamic_pct", "static_pct")]
    residuals = [fit[k] for k in ("force_error_kN", "dynamic_error_pp", "static_error_pp")]
    # The full trajectory uses b on unloading. The rating routine uses b=0
    # on the sample just beyond the bottom that brackets the interpolated peak.
    for actual, expected, tolerance in zip(observed, reported, (1e-9, 1e-6, 1e-10)):
        np.testing.assert_allclose(actual, expected, rtol=0, atol=tolerance)
    np.testing.assert_allclose(np.subtract(reported, ratings), residuals, rtol=0, atol=1e-12)
    assert all(abs(r) < limit for r, limit in zip(residuals, (1e-6, 1e-5, 1e-4)))
    row = dict(rated_peak_kN=ratings[0], rated_dynamic_pct=ratings[1], rated_static_pct=ratings[2],
               **metadata, **fit, first_bottom_depth_m=bottom_depth, first_bottom_s=events["lowest_height_s"],
               first_apex_height_m=events["rebound_apex_m"], first_apex_s=events["rebound_apex_s"],
               second_peak_kN=events["second_peak_n"] / 1000, second_peak_s=events["second_peak_s"])
    return row, trace


def range_table(rows):
    labels = ("Impact force", "Dynamic elongation", "Static elongation", "All three")
    fields = ("tau_s", "b_s", "first_bottom_depth_m", "first_apex_height_m", "second_peak_kN")
    lines = []
    for axis, label in enumerate(labels):
        # A one-input range includes the centre and the two axial endpoints.
        group = [r for key, r in rows.items()
                 if axis == 3 or all(v == 0 for i, v in enumerate(key) if i != axis)]
        assert len(group) == (27 if axis == 3 else 3)
        spans = [np.ptp([r[k] for r in group]) for k in fields]
        tau, b, depth, apex, peak = spans
        lines.append(f"{label} & {tau:.3f} & {b:.3f} & {100*depth:.3f} & {100*apex:.3f} & {peak:.4f}" + r" \\")
    (HERE / "catalogue-rounding-table.tex").write_text("\n".join(lines) + "\n", encoding="utf-8")


def height_figure(time, heights):
    """Pointwise range across the sampled cases and the three single positive half steps."""
    visible = time <= 1.5
    t = time[visible]
    change = {k: 100 * (h[visible] - heights[CENTRE][visible]) for k, h in heights.items()}
    values = np.stack(list(change.values()))
    plot = LatexPlot()
    plot.fill_between(t, values.min(axis=0), values.max(axis=0), color="gray", alpha=0.25)
    for key, color, style in [((1, 0, 0), "tumOrange", "--"), ((0, 1, 0), "sectionblue", "-"),
                              ((0, 0, 1), "black", ":")]:
        plot.plot(t, change[key], color=color, linestyle=style, linewidth=1.1)
    plot.xlim(0, 1.5)
    plot.ylim(-5.5, 5.5)
    plot.tex_axes_at_lower_bounds()
    plot.tex_xticks([0, .25, .5, .75, 1, 1.25, 1.5])
    plot.tex_yticks([-5, -2.5, 0, 2.5, 5])
    plot.xlabel("Time (s)")
    plot.ylabel(r"$h-h_{\rm nominal}$ (cm)")
    plot.tex_width(9.5)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "catalogue-rounding.tex"))
    plot.show_tex()


def main():
    nominal, trace = replay(NOMINAL)
    rows = {CENTRE: nominal}
    heights = {CENTRE: trace["height_m"]}
    for key in product((-1, 0, 1), repeat=3):
        if key == CENTRE:
            continue
        ratings = tuple(x + sign * half for x, sign, half in zip(NOMINAL, key, HALF_STEP))
        row, varied = replay(ratings)
        rows[key] = row
        heights[key] = varied["height_m"]
    # Independent native processes repeat the label after all the variations.
    # Compare every exported field and all 4,501 time samples at export precision.
    repeated, repeated_trace = replay(NOMINAL)
    assert repeated == nominal and repeated_trace.tobytes() == trace.tobytes()
    with (HERE / "catalogue-rounding.csv").open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, fieldnames=nominal, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows.values())
    range_table(rows)
    height_figure(trace["time_s"], heights)


if __name__ == "__main__":
    main()
