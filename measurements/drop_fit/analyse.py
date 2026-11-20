"""Run from any directory: python measurements/drop_fit/analyse.py"""

import csv
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

from measurement import FALLING_MASS_KG, G, MEASUREMENTS, read_drop
from models import fit_model, fit_whole_record, simulate


OUTPUT = Path(__file__).resolve().parent
STYLE = {
    "linear": ("Linear solid", "#796884", ":"),
    "power": ("Power spring", "#b36017", "--"),
    "rebound": ("Rebound-sensitive", "#007c85", "-"),
}


def write_csv(name, rows):
    with (OUTPUT/name).open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow({k: f"{v:.9g}" if isinstance(v, (float, np.floating)) else v
                             for k, v in row.items()})


def rms(values):
    return np.sqrt(np.mean(np.square(values)))


def first_pulse_end(drop):
    """End of the first active-force window: 20 ms continuously below 0.1 kN."""
    count = round(.020/(drop.time[1]-drop.time[0]))
    below = np.convolve((drop.force < .1).astype(int), np.ones(count), mode="valid")
    starts = drop.time[:len(below)]
    return starts[(starts > drop.height_time[drop.bottom]) & (below == count)][0]


def assess(drop, t, x, f, observed=False):
    """The measured and simulated loops each use their own first turning point.
    Integrating kN against metres gives kJ. On rebound dx is negative, so
    returned work has the opposite sign to work done stretching the rope.
    """
    apex = drop.height_time[drop.apex] - drop.onset
    ix = np.flatnonzero(t <= apex)
    bottom = ix[np.argmax(x[ix])]
    first = t <= first_pulse_end(drop)-drop.onset
    second_time = drop.height_time[drop.second_bottom]-drop.onset
    second = (abs(t-second_time) <= .18) & (t <= drop.time[-1]-drop.onset)
    work_in = np.trapezoid(f[:bottom+1], x[:bottom+1])
    work_out = -np.trapezoid(f[bottom:ix[-1]+1], x[bottom:ix[-1]+1])
    peak_i = np.flatnonzero(first)[np.argmax(f[first])]
    metrics = dict(first_peak_kN=f[peak_i], peak_time_from_onset_s=t[peak_i],
                   first_max_extension_m=x[bottom], loading_work_kJ=work_in,
                   returned_work_kJ=work_out, returned_percent=100*work_out/work_in,
                   second_peak_kN=max(f[second]))
    if observed:
        metrics["first_max_extension_m"] = drop.taut_height-drop.height[drop.bottom]
        # At the turning point the incident kinetic energy plus the work of
        # gravity should equal the measured tensile work in an ideal rig.
        mass = FALLING_MASS_KG
        ideal_work = mass*(.5*drop.incident_speed**2 + G*metrics["first_max_extension_m"])/1000
        metrics["ideal_loading_work_kJ"] = ideal_work
        metrics["loading_work_shortfall_percent"] = 100*(ideal_work-work_in)/ideal_work
        return metrics
    obs_force = np.interp(t+drop.onset, drop.time, drop.force)
    metrics["active_first_force_rmse_kN"] = rms((obs_force-f)[first])
    metrics["heldout_second_force_rmse_kN"] = rms((obs_force-f)[second])
    # Height errors are evaluated at the native frames. Exclude the last
    # 20 from the held-out score because their median provides a calibration datum.
    th = drop.height_time[:-20]-drop.onset
    error = np.interp(th, t, x) - (drop.taut_height-drop.height[:-20])
    metrics["first_height_rmse_m"] = rms(error[(th >= 0) & (th <= apex)])
    metrics["later_height_rmse_m"] = rms(error[th > apex])
    metrics["rebound_apex_height_error_m"] = (drop.taut_height-drop.height[drop.apex]
                                              - np.min(x[(t > t[bottom]) & (t < second_time)]))
    return metrics


def plot_drop(drop, t, predictions, obs_x, obs_f):
    fig, axes = plt.subplots(2, 2, figsize=(11, 7.7), layout="constrained")
    first_ax, later_ax, force_ax, height_ax = axes.flat
    fig.suptitle(f"IFT Stuttgart  ·  drop {drop.name}  ·  {drop.diameter} mm single rope  ·  80 kg",
                 fontsize=16)
    apex = drop.height_time[drop.apex]-drop.onset
    overlap = t <= drop.time[-1]-drop.onset
    th = drop.height_time-drop.onset
    for ax, interval, title in [
        (first_ax, t <= apex, "First catch and rebound"),
        (later_ax, t > apex, "Subsequent catches"),
    ]:
        active = interval & overlap
        ax.plot(np.maximum(obs_x[active], 0), obs_f[active], color=".22", lw=1.9,
                label="Measured")
        # Show the actual height samples underlying the interpolated loop.
        frames = (th >= t[active][0]) & (th <= t[active][-1])
        ax.scatter(np.maximum(drop.taut_height-drop.height[frames], 0),
                   np.interp(drop.height_time[frames], drop.time, drop.force),
                   s=8, color=".15", zorder=4)
        for family, (x, f) in predictions.items():
            label, color, line = STYLE[family]
            ax.plot(np.maximum(x[active], 0), f[active], line, color=color, lw=1.6, label=label)
        ax.set(title=title, xlabel="Effective rope elongation (m)", ylabel="Tension (kN)")
    force_ax.plot(t[overlap], obs_f[overlap], color=".22", lw=1.9)
    height_ax.scatter(th[th >= 0], drop.height[th >= 0], color=".22", s=6)
    for family, (x, f) in predictions.items():
        _, color, line = STYLE[family]
        force_ax.plot(t[overlap], f[overlap], line, color=color, lw=1.4)
        height_ax.plot(t, drop.taut_height-x, line, color=color, lw=1.4)
    for ax, title, ylabel in [(force_ax, "Force history", "Tension (kN)"),
                              (height_ax, "Mass trajectory", "Height above orifice level (m)")]:
        ax.axvspan(0, apex, color=".4", alpha=.08, label="Fit interval")
        ax.axvline(apex, color=".5", lw=.7)
        ax.set(title=title, xlabel="Time since engagement (s)", ylabel=ylabel)
    for ax in axes.flat:
        ax.grid(alpha=.2)
        ax.spines[["top", "right"]].set_visible(False)
    first_ax.legend(loc="upper left", fontsize=8, frameon=False)
    force_ax.legend(loc="upper right", fontsize=8, frameon=False)
    fig.savefig(OUTPUT/f"drop-{drop.name}.png", dpi=160)
    plt.close(fig)


def main():
    paths = sorted(MEASUREMENTS.glob("*_Report_*.csv"))
    drops = [read_drop(path) for path in paths]
    # Select a common modest power from calibration data alone. Only k, the
    # retardation time and the speed dependence then vary freely per specimen
    # in the rebound-sensitive fit, given its measured hanging extension.
    scans = {}
    for power in (1., 1.25, 1.5, 1.75):
        scans[power] = [fit_model(drop, "rebound", power) for drop in drops]
    chosen = min(scans, key=lambda p: sum(loss for _, loss in scans[p]))
    write_csv("exponent-scan.csv", [dict(power=p, drop=d.name, calibration_loss=loss)
                                    for p, fits in scans.items() for d, (_, loss) in zip(drops, fits)])
    coefficients, metrics, observations, timing, sensitivity = [], [], [], [], []
    joint = []
    fig, axes = plt.subplots(2, 2, figsize=(10, 7.5), layout="constrained", sharey=True)
    fig.suptitle("Whole-record fit  ·  first arrest and subsequent catches", fontsize=15)
    for i, (path, drop) in enumerate(zip(paths, drops)):
        timing.append(dict(drop=drop.name, **drop.diagnostics))
        t = np.arange(0, drop.height_time[-1]-drop.onset+.001, .001)
        obs_x = drop.taut_height-np.interp(t+drop.onset, drop.height_time, drop.height)
        overlap = t <= drop.time[-1]-drop.onset
        obs_f = np.interp(t[overlap]+drop.onset, drop.time, drop.force)
        observations.append(dict(drop=drop.name, **assess(drop, t[overlap], obs_x[overlap],
                                                          obs_f, observed=True)))
        predictions = {}
        for family in STYLE:
            params, loss = scans[chosen][i] if family == "rebound" else fit_model(drop, family)
            k, k_ret, tau, p, beta = params
            coefficients.append(dict(drop=drop.name, model=family, k_kN_per_m_power=k,
                                     k_ret_kN_per_m=k_ret, tau_s=tau, power=p,
                                     beta_s_per_m=beta, calibration_loss=loss))
            x, f = predictions[family] = simulate(t, drop.incident_speed, params)
            metrics.append(dict(drop=drop.name, model=family, **assess(drop, t, x, f)))
        plot_drop(drop, t, predictions, obs_x, np.interp(t+drop.onset, drop.time, drop.force))
        params = fit_whole_record(drop, scans[chosen][i][0], first_pulse_end(drop))
        x, f = simulate(t, drop.incident_speed, params)
        scores = assess(drop, t, x, f)
        scores["second_force_rmse_kN"] = scores.pop("heldout_second_force_rmse_kN")
        joint.append(dict(drop=drop.name, k_kN_per_m_power=params[0], k_ret_kN_per_m=params[1],
                          tau_s=params[2], power=params[3], beta_s_per_m=params[4], **scores))
        ax = axes.flat[i]
        ax.plot(np.maximum(obs_x[overlap], 0), obs_f, color=".22", lw=1.9, label="Measured")
        ax.plot(np.maximum(x[overlap], 0), f[overlap], color=STYLE["rebound"][1],
                lw=1.6, label="Rebound-sensitive")
        ax.set(title=f"Drop {drop.name}  ·  {drop.diameter} mm", xlabel="Effective rope elongation (m)",
               ylabel="Tension (kN)")
        ax.grid(alpha=.20)
        ax.spines[["top", "right"]].set_visible(False)
        # Shift only the reconstructed frame clock. Repeat onset-height and
        # speed estimation, equilibrium partition and the entire material fit.
        for ms in (-5, 0, 5):
            shifted = read_drop(path, ms/1000) if ms else drop
            params, _ = fit_model(shifted, "rebound", chosen) if ms else scans[chosen][i]
            x, f = simulate(t, shifted.incident_speed, params)
            m = assess(shifted, t, x, f)
            sensitivity.append(dict(drop=drop.name, clock_shift_ms=ms,
                                    taut_height_m=shifted.taut_height, k=params[0], tau_s=params[2],
                                    beta_s_per_m=params[4], peak_kN=m["first_peak_kN"],
                                    first_rmse_kN=m["active_first_force_rmse_kN"],
                                    next_rmse_kN=m["heldout_second_force_rmse_kN"]))
    for name, rows in [("clock.csv", timing), ("observed.csv", observations),
                       ("parameters.csv", coefficients), ("scores.csv", metrics),
                       ("timing-sensitivity.csv", sensitivity), ("whole-record.csv", joint)]:
        write_csv(name, rows)
    axes.flat[0].legend(frameon=False)
    fig.savefig(OUTPUT/"whole-record.png", dpi=160)
    plt.close(fig)
    print(f"Analysed {len(drops)} drops. Selected common exponent {chosen:g}. Files in {OUTPUT}")


if __name__ == "__main__":
    main()
