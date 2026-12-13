"""Reproduce the two-catch comparison from the IFT recording, Rust capture and archived 1D fit."""
import csv
import gzip
import io
import json
from pathlib import Path
import sys

import numpy as np
from scipy.ndimage import gaussian_filter1d
from scipy.signal import find_peaks

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA = ROOT / "scenarios/comparisons/ift-drop4"
sys.path[:0] = [str(ROOT / "measurements/drop_fit"), str(ROOT / "scenarios"),
                str(HERE.parent / "rope-models/code")]
from ift_specimen import specimen_fit
from materials import Material, integrate
from measurement import detect_force_rise_time, read_drop


def two_catches(label, t, force, th, height, onset, speed):
    """Split at the actual rebound apex on each clock. Use native height
    samples for turning points and interpolate heights onto the force clock
    for loops. An apex plateau starts at its first frame, as in the fit report.
    """
    b1, b2 = find_peaks(-height, prominence=.10)[0][:2]
    apex = b1 + np.argmax(height[b1:b2])
    _, props = find_peaks(height, prominence=.05, plateau_size=(1, None))
    end = next(i for i in props["left_edges"] if i > b2)
    if not (th[0] <= onset < th[b1] < th[apex] < th[b2] < th[end] <= t[-1]):
        raise ValueError(f"{label}: missing force or height coverage")
    he = np.interp(onset, th, height)
    curves = []
    peaks = []
    for start, stop in ((onset, th[apex]), (th[apex], th[end])):
        # Include the exact turn in both loops even when it falls between
        # force samples. Retain upward travel above engagement as negative x.
        times = np.r_[start, t[(t > start) & (t < stop)], stop]
        x = he - np.interp(times, th, height)
        f = np.interp(times, t, force)
        curves.append((times-onset, x, f))
        peaks.append(float(f.max()))
    metrics = dict(engagement_time_s=float(onset), engagement_height_m=he, incident_speed_m_s=speed,
                   first_peak_kN=peaks[0], second_peak_kN=peaks[1], first_bottom_m=height[b1],
                   first_extension_m=he-height[b1], first_rebound_apex_m=height[apex],
                   rebound_rise_m=height[apex]-height[b1], first_apex_after_engagement_s=th[apex]-onset,
                   second_extension_m=he-height[b2], second_bottom_after_engagement_s=th[b2]-onset,
                   second_apex_after_engagement_s=th[end]-onset)
    return curves, metrics


def spatial(filename):
    raw = np.genfromtxt(DATA / filename, names=True, delimiter=",")
    t, f = raw["time_s"], raw["climber_rope_force_N"]/1000
    scene = json.loads((ROOT / "scenarios/uiaa-fall.v1.json").read_text(encoding="utf-8"))
    eye = next(b for b in scene["bodies"] if b["id"] == scene["rope"]["guides"][0]["body"])
    h = raw["climber_y_m"] - eye["position_m"][1]
    onset = detect_force_rise_time(t, f)["event_time_csv_s"]
    speed = -np.interp(onset, t, np.gradient(h, t))
    return two_catches(filename, t, gaussian_filter1d(f, .003/(t[1]-t[0])), t, h, onset, speed)


def compare():
    drop = read_drop(next((ROOT / "measurements").glob("4_Report_*.csv")))
    measured = two_catches("IFT", drop.time, drop.force, drop.height_time, drop.height, drop.onset, drop.incident_speed)
    # Re-evaluate the exact effective length, incident speed and axial law
    # used in the original two-catch fit. There is no parameter search here.
    m = specimen_fit()["material"]
    law = Material("power", m["K_N"]/1000, m["Kr0_N"]/1000, m["tau_s"], m["p"], m["b_s"],
                   m["Kr1_N"]/m["Kr0_N"])
    length = .30 - drop.taut_height
    relative_t = np.arange(2001)/1000
    tr = integrate(law, relative_t, length, drop.incident_speed)
    lumped = two_catches("1D", relative_t, tr.force, relative_t, drop.taut_height-length*tr.strain,
                         0., drop.incident_speed)
    return {"IFT": measured, "3D": spatial("rust.csv.gz"), "1D": lumped}


def draw_panel(results, catch):
    plot = LatexPlot()
    for label, color, line, width in (("1D", "black!60", ":", 1.15), ("IFT", "sectionblue", "-", 1.25),
                                     ("3D", "tumOrange", "--", 1.15)):
        _, x, f = results[label][0][catch]
        plot.plot(x, f, color=color, linestyle=line, linewidth=width, pathtolerance=.003)
    plot.xlabel("$x$ (m)")
    plot.ylabel("$F$ (kN)")
    if catch == 0:
        plot.xlim(-.18, 1.04)
        plot.ylim(-.10, 9.0)
        plot.tex_xticks([-.15, 0, .25, .5, .75, 1.0])
        plot.tex_yticks([0, 2, 4, 6, 8])
    else:
        plot.xlim(-.18, .73)
        plot.ylim(-.06, 3.3)
        plot.tex_xticks([-.15, 0, .2, .4, .6])
        plot.tex_yticks([0, 1, 2, 3])
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(6.7)
    plot.tex_height(4.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / f"ift-spatial-catch-{catch+1}.tex"))
    plot.show_tex()


def main():
    results = compare()
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(["trace", "catch", "since_engagement_s", "travel_from_engagement_m", "force_on_mass_kN"])
    for label, (curves, _) in results.items():
        for i, curve in enumerate(curves, 1):
            writer.writerows((label, i, *row) for row in zip(*curve, strict=True))
    (DATA / "loops.csv.gz").write_bytes(gzip.compress(stream.getvalue().encode("ascii"), mtime=0))
    summary = {k: v[1] for k, v in results.items()}
    _, summary["3D_zero_friction"] = spatial("zero-friction.csv.gz")
    (DATA / "summary.json").write_text(json.dumps(summary, indent=2, allow_nan=False)+"\n",
                                       encoding="utf-8", newline="\n")
    for i in range(2):
        draw_panel(results, i)


if __name__ == "__main__":
    main()
