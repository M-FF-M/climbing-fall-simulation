"""Reconstruct the two clocks in the IFT reports, independently of any rope law."""

from dataclasses import dataclass
from pathlib import Path
import sys

import numpy as np
from scipy.integrate import cumulative_trapezoid
from scipy.ndimage import gaussian_filter1d
from scipy.optimize import least_squares
from scipy.signal import find_peaks

# Reuse the repository's German CSV reader, zero-padding handling and onset detector.
MEASUREMENTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(MEASUREMENTS))
from rope_elongation_force_plot_v2 import (
    G, FALLING_MASS_KG, detect_force_rise_time, extract_displacement_samples,
    fit_regular_displacement_timing, read_csv_columns,
)


@dataclass
class Drop:
    name: str
    diameter: str
    time: np.ndarray           # force clock in seconds
    force: np.ndarray          # baseline-corrected, zero-phase smoothed kN
    height_time: np.ndarray
    height: np.ndarray         # m, positive upwards
    onset: float
    taut_height: float
    incident_speed: float      # downwards, m/s
    bottom: int
    apex: int
    second_bottom: int
    diagnostics: dict


def fit_clock(height, time, force, bottoms, ballistic_dt, radius):
    """Fit an affine clock to two catches. Integrate force twice to apply exactly
    the same triangular averaging kernel as a centred height second difference.
    Its constant and linear integration terms cancel. No rope parameters enter.
    """
    integral = cumulative_trapezoid(force, time, initial=0)
    twice = cumulative_trapezoid(integral, time, initial=0)
    indices = np.concatenate([np.arange(b-13, b+14) for b in bottoms])
    # Bound the time of each turn directly, so a change in sample rate cannot
    # shift the later catch outside the measured force record. Report 3 ends
    # part-way through that rebound. Never integrate extrapolated forces.
    smoothed = gaussian_filter1d(force, .003/(time[1]-time[0]))
    peaks = find_peaks(smoothed, prominence=1.5, distance=int(.5/(time[1]-time[0])))[0][:2]
    peak_times = time[peaks]
    fraction = (indices-bottoms[0]) / (bottoms[1]-bottoms[0])
    seed_times = peak_times[0] + fraction * np.diff(peak_times)[0]
    margin = .040*(abs(1-fraction)+abs(fraction)) + radius*1.1*ballistic_dt
    indices = indices[(seed_times-margin >= time[0]) & (seed_times+margin <= time[-1])]

    def residual(turn_times):
        dt = (turn_times[1]-turn_times[0]) / (bottoms[1]-bottoms[0])
        t = turn_times[0] + (indices-bottoms[0]) * dt
        width = radius * dt
        mean_force = (np.interp(t+width, time, twice) - 2*np.interp(t, time, twice)
                      + np.interp(t-width, time, twice)) / width**2
        curvature = (height[indices+radius] - 2*height[indices]
                     + height[indices-radius]) / width**2
        return mean_force - FALLING_MASS_KG * (G + curvature) / 1000

    fit = least_squares(residual, peak_times, bounds=(peak_times-.040, peak_times+.040),
                        xtol=1e-12, ftol=1e-12, gtol=1e-12)
    dt = np.diff(fit.x)[0] / (bottoms[1]-bottoms[0])
    return fit.x[0]-bottoms[0]*dt, dt, np.sqrt(np.mean(fit.fun**2))


def read_drop(path, clock_shift_s=0.):
    """An optional shift of the entire height clock is used for sensitivity fits."""
    data = read_csv_columns(path)
    height = extract_displacement_samples(data["displacement_mm_all"]) / 1000
    ballistic = fit_regular_displacement_timing(height*1000)
    timestamp = data["force_time_csv_s"]
    # The first/last stamps and the row count resolve duplicated millisecond
    # stamps in reports 2 and 3. Reject records inconsistent with rounding.
    time = np.linspace(timestamp[0], timestamp[-1], len(timestamp))
    if np.max(abs(time-timestamp)) > .000501:
        raise ValueError(f"Unexpected force clock in {path}")
    raw = data["force_unfiltered_kn"]
    baseline = np.median(raw[(time >= .2) & (time <= .7)])
    dt_force = time[1]-time[0]
    force = gaussian_filter1d(raw-baseline, .003/dt_force)
    onset = detect_force_rise_time(time, raw)["event_time_csv_s"]
    bottoms = find_peaks(-height, prominence=.1)[0][:2]
    b1, b2 = bottoms
    apex = b1 + np.argmax(height[b1:b2])
    dt_free = ballistic["dt_s"]

    offset, dt, rms = fit_clock(height, time, raw-baseline, bottoms, dt_free, 4)
    offset += clock_shift_s
    frame = np.arange(len(height))
    height_time = offset + dt*frame
    taut_height = np.interp(onset, height_time, height)
    # Differentiate the fitted free-fall parabola on the final affine clock.
    n = ballistic["fit_sample_count"]
    parabola = np.polynomial.Polynomial.fit(frame[:n], height[:n], 2)
    speed = -parabola.deriv()((onset-offset)/dt) / dt

    # Compare plausible alternative data reductions at the first bottom. The
    # first-frame offset alone is misleading if the fitted frame rate changes.
    alt_offset, alt_dt, _ = fit_clock(height, time, raw-baseline, bottoms, dt_free, 3)
    vendor = data["force_filtered_kn"]
    smooth_peak = np.argmax(force)
    vendor_peak = np.argmax(vendor)
    static_taut = .3 - 2.8/(1+data["static_elongation_percent"]/100)
    diagnostics = dict(
        force_dt_ms=1000*dt_force, force_tare_kN=baseline,
        freefall_dt_ms=1000*dt_free, freefall_residual_mm=ballistic["rms_residual_mm"],
        frame0_force_time_s=offset, frame_dt_ms=1000*dt, clock_force_rmse_kN=rms,
        alternative_bottom_shift_ms=1000*((alt_offset-offset)+b1*(alt_dt-dt)),
        vendor_peak_lag_vs_smoothed_raw_ms=1000*(time[vendor_peak]-time[smooth_peak]),
        onset_force_time_s=onset, taut_height_m=taut_height, static_taut_estimate_m=static_taut,
        speed_at_onset_m_s=speed, first_bottom_force_time_s=height_time[b1],
        second_bottom_force_time_s=height_time[b2], reported_peak_kN=data["max_force_filtered_kn"],
        first_rebound_apex_force_time_s=height_time[apex], settled_height_m=np.median(height[-20:]),
        reported_dynamic_elongation_percent=data["dynamic_elongation_percent"],
        reported_static_elongation_percent=data["static_elongation_percent"],
    )
    diameter = path.stem.split("_d")[-1].replace(",", ".").removesuffix("mm")
    return Drop(path.name[0], diameter, time, force, height_time, height, onset,
                taut_height, speed, b1, apex, b2, diagnostics)
