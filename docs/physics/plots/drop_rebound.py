"""Compare two catches for IFT rope 2, including the effect of halving the Rust step."""

import csv
from dataclasses import dataclass

import numpy as np
from scipy.signal import find_peaks

from drop_rig import ARM, HERE, drop_two_fit, rust_drop
from latexplot import LatexPlot

GRID_US = 100  # Shared output interval. Python independently chooses its integration steps.


@dataclass
class Trace:
    extension_m: np.ndarray  # Signed downward displacement since engagement.
    height_m: np.ndarray     # Positive upwards from the orifice.
    tension_n: np.ndarray


def turning_point(t, values, i):
    """Time and value of a parabolic maximum or minimum on a uniform grid."""
    left, middle, right = values[i-1:i+2]
    # The vertex lies this many sample intervals from the middle point.
    # Evaluating the same parabola there gives its value for either curvature.
    offset = (left - right) / (2 * (left - 2 * middle + right))
    return t[i] + offset * (t[1] - t[0]), middle + offset * (right - left) / 4


def metrics(t, trace):
    x, h, force = trace.extension_m, trace.height_m, trace.tension_n
    # The measurement analysis uses 0.2 kN prominence to distinguish catches.
    first, second = find_peaks(force, prominence=200)[0]
    bottom = np.argmin(h)
    apex = bottom + np.argmax(h[bottom:second])
    assert first < bottom < apex < second
    t1, f1 = turning_point(t, force, first)
    t2, f2 = turning_point(t, force, second)
    tb, hb = turning_point(t, h, bottom)
    ta, ha = turning_point(t, h, apex)
    # Integrate in chronological order. dx is negative while the rope unloads.
    loading = np.trapezoid(force[:bottom+1], x[:bottom+1])
    returned = -np.trapezoid(force[bottom:apex+1], x[bottom:apex+1])
    return dict(first_peak_n=f1, first_peak_s=t1, second_peak_n=f2, second_peak_s=t2,
                lowest_height_m=hb, lowest_height_s=tb, rebound_apex_m=ha, rebound_apex_s=ta,
                loading_work_j=loading, returned_work_j=returned, returned_pct=100*returned/loading)


def plot_rebound(t, fine, reference, apex_time):
    """Draw the 50 µs run by catch, with independent Python samples overlaid."""
    apex = np.argmin(abs(t - apex_time))
    # Keep chronological order and the apex at the end/start of the two curves.
    # Display lines every millisecond. All metric calculations use the full grid.
    paths = [(np.r_[np.arange(0, apex, 10), apex], "sectionblue", "-"),
             (np.r_[np.arange(apex, len(t)-1, 10), len(t)-1], "tumOrange", "--")]
    markers = np.arange(0, len(t), 250)  # Independent solution every 25 ms.

    loop = LatexPlot()
    for i, color, style in paths:
        loop.plot(fine.extension_m[i], fine.tension_n[i]/1000,
                  color=color, linestyle=style, linewidth=1.2)
    loaded = markers[reference.tension_n[markers] > 0]
    loop.scatter(reference.extension_m[loaded], reference.tension_n[loaded]/1000,
                 color="black", tex_markersize=3)
    loop.xlabel(r"Extension $x$ (m)")
    loop.ylabel("Tension (kN)")
    loop.xlim(-0.2, 1.2)
    loop.ylim(0, 9)
    loop.tex_xticks([0.3, 0.6, 0.9, 1.2])
    loop.tex_yticks([2, 4, 6, 8])
    loop.tex_width(10)
    loop.tex_height(3.0)
    loop.tex_code_length(1)
    loop.tex_save_to_file(str(HERE / "drop-rebound-force.tex"))
    loop.show_tex()

    height = LatexPlot()
    for i, color, style in paths:
        height.plot(t[i], fine.height_m[i] - fine.height_m[0],
                    color=color, linestyle=style, linewidth=1.2)
    height.scatter(t[markers[::2]], reference.height_m[markers[::2]] - reference.height_m[0],
                   color="black", tex_markersize=3)
    height.xlabel("Time (s)")
    height.ylabel(r"Height $h-h_e$ (m)")
    height.xlim(0, 1.65)
    height.ylim(-1.25, 0.25)
    height.tex_xticks([0.25, 0.75, 1.25, 1.6])
    height.tex_yticks([-1.2, -0.8, -0.4, 0.2])
    height.tex_width(10)
    height.tex_height(2.9)
    height.tex_code_length(1)
    height.tex_save_to_file(str(HERE / "drop-rebound-height.tex"))
    height.show_tex()


def main():
    calibration, coefficients = drop_two_fit()
    # This window contains the complete second force pulse. Compare coincident
    # samples, with no interpolation or time shifting between the two engines.
    duration_ms = 1650
    t = np.arange(0, duration_ms * 1000 + 1, GRID_US) / 1_000_000
    x, force_kn = calibration.fall(t)
    reference = Trace(x, ARM - calibration.length - x, 1000 * force_kn)
    ref = metrics(t, reference)
    rows = [dict(solver="Python", step_us="", **ref)]
    for step_us, force_tol_n, height_tol_m in [(100, 18, 0.0021), (50, 9, 0.0011)]:
        stride = GRID_US // step_us
        samples = rust_drop(step_us, duration_ms, coefficients)[::stride]
        np.testing.assert_allclose(samples["time_s"], t, rtol=0, atol=1e-12)
        trace = Trace(samples["strain"] * calibration.length, samples["height_m"], samples["tension_n"])
        np.testing.assert_allclose(trace.height_m, reference.height_m, rtol=0, atol=height_tol_m)
        np.testing.assert_allclose(trace.tension_n, reference.tension_n, rtol=0, atol=force_tol_n)
        rows.append(dict(solver="Rust", step_us=step_us, **metrics(t, trace)))
        if step_us == 50:
            plot_rebound(t, trace, reference, rows[-1]["rebound_apex_s"])

    coarse, fine = rows[1:]
    for key in ("first_peak_n", "second_peak_n", "lowest_height_m", "second_peak_s", "returned_pct"):
        assert abs(fine[key] - ref[key]) < abs(coarse[key] - ref[key]), key
        print(f"{key}: 100 µs {coarse[key]:.9f}, 50 µs {fine[key]:.9f}, "
              f"change {fine[key]-coarse[key]:+.9f}, Python {ref[key]:.9f}")
    with (HERE / "drop-rebound-metrics.csv").open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
