"""Compare catalogue-only calibrations against the IFT histories, one held-out rope at a time."""
import csv
from dataclasses import dataclass, replace
from itertools import product
import re

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from scipy.signal import find_peaks

from analyse import OUTPUT, first_pulse_end, rms, write_csv
from measurement import MEASUREMENTS, read_csv_columns, read_drop
from ratings import ARM, W, Ratings, Rig, fit_ratings, predicted_ratings


def table(name):
    with (OUTPUT/name).open(encoding="utf-8") as file:
        return list(csv.DictReader(file))


def catalogue(path):
    """Expose only the three header ratings to the per-rope inverse problem."""
    header = read_csv_columns(path)
    return Ratings(header["max_force_filtered_kn"], header["dynamic_elongation_percent"]/100,
                   header["static_elongation_percent"]/100)


def reported_depths(path):
    """Auxiliary lab metadata for training the group prior and auditing the setup assumption."""
    with path.open(encoding="utf-8-sig", newline="") as file:
        fields = (row[0] for row in csv.reader(file, delimiter=";") if row)
        for field in fields:
            if field.strip() == "H0 / Hmax:":
                h0, hmax = re.findall(r"-(\d+) mm", next(fields))
                return int(h0)/1000, int(hmax)/1000
    raise ValueError(f"Missing hanging and bottom depths in {path}")


@dataclass
class Defaults:
    linear_tau: float
    power_p: float
    power_tau: float
    rebound_p: float
    rebound_tau: float
    median_b: float
    b_slope: float
    b_intercept: float
    set_fraction: float

    def shortening(self, tau):
        return max(0., self.b_slope*tau+self.b_intercept)


def defaults(training):
    """Every row used to estimate a default belongs to a training rope."""
    ids = {drop.name for _, drop in training}
    first = [r for r in table("parameters.csv") if r["drop"] in ids]
    whole = {r["drop"]: r for r in table("whole-record.csv") if r["drop"] in ids}
    scans = [r for r in table("exponent-scan.csv") if r["drop"] in ids]
    powers = sorted({float(r["power"]) for r in scans})
    chosen = min(powers, key=lambda p: sum(float(r["calibration_loss"]) for r in scans
                                           if float(r["power"]) == p))
    times, b, fractions = [], [], []
    for path, drop in training:
        h0, bottom = reported_depths(path)
        settled = -drop.diagnostics["settled_height_m"]
        fractions.append((settled-h0)/(bottom-h0))
        row = whole[drop.name]
        times.append(float(row["tau_s"]))
        # Convert the old whole-rig speed coefficient to a strain-rate coefficient.
        b.append(float(row["beta_s_per_m"])*(ARM-drop.taut_height))
    slope, intercept = np.polyfit(times, b, 1)

    def median(family, column):
        return np.median([float(row[column]) for row in first if row["model"] == family])

    return Defaults(median("linear", "tau_s"), median("power", "power"), median("power", "tau_s"),
                    chosen, np.median(times), np.median(b), slope, intercept, np.median(fractions))


def calibrate(r, family, prior, conditioning, rig=Rig()):
    fraction = prior.set_fraction if conditioning else 0.
    if family == "linear":
        return fit_ratings(r, 1., set_fraction=fraction, initial_tau=prior.linear_tau, rig=rig)
    if family == "power-fixed-p":
        return fit_ratings(r, prior.power_p, set_fraction=fraction, initial_tau=prior.power_tau, rig=rig)
    if family == "power-fixed-tau":
        return fit_ratings(r, prior.power_p, fixed_tau=prior.power_tau, set_fraction=fraction, rig=rig)
    seed, step, fit, n = fit_ratings(r, prior.rebound_p, set_fraction=fraction,
                                     initial_tau=prior.rebound_tau, rig=rig)

    def apply_shortening(c):
        b = prior.median_b if family == "rebound-median-b" else prior.shortening(c.tau)
        return replace(c, speed_factor=b)

    return apply_shortening(seed), apply_shortening(step), apply_shortening(fit), n


def score(drop, c, t):
    """Match the origins at observed engagement only for the waveform comparison.
    Heights, speeds, pulse lengths and the time of the next pulse are predictions.
    """
    x, f = c.fall(t)
    depth = c.length-ARM+x
    peaks = find_peaks(f, prominence=.2)[0]
    first, second = peaks[:2]
    bottom = np.argmax(x[:second])
    apex = bottom + np.argmin(x[bottom:second])
    into = np.trapezoid(f[:bottom+1], x[:bottom+1])
    returned = -np.trapezoid(f[bottom:apex+1], x[bottom:apex+1])
    tf = t+drop.onset
    mask = tf <= first_pulse_end(drop)
    th = drop.height_time-drop.onset
    first_frames = (th >= 0) & (th <= th[drop.apex])
    height_error = np.interp(th[first_frames], t, depth)+drop.height[first_frames]
    around = (abs(tf-drop.height_time[drop.second_bottom]) < .18) & (tf <= drop.time[-1])
    next_obs = np.flatnonzero(around)[np.argmax(np.interp(tf[around], drop.time, drop.force))]
    return dict(force_rmse_first_kN=rms(f[mask]-np.interp(tf[mask], drop.time, drop.force)),
                absolute_height_rmse_first_m=rms(height_error), bottom_depth_m=depth[bottom],
                bottom_error_m=depth[bottom]+drop.height[drop.bottom], rebound_apex_depth_m=depth[apex],
                apex_error_m=depth[apex]+drop.height[drop.apex], returned_percent=100*returned/into,
                second_peak_kN=f[second], measured_second_peak_kN=np.interp(tf[next_obs], drop.time, drop.force),
                second_peak_time_error_s=t[second]-t[next_obs],
                first_peak_time_error_s=t[first]-(drop.time[np.argmax(drop.force)]-drop.onset))


def main():
    paths = sorted(MEASUREMENTS.glob("*_Report_*.csv"))
    records = [(p, read_drop(p)) for p in paths]
    families = ("linear", "power-fixed-p", "power-fixed-tau", "rebound", "rebound-median-b")
    results, priors, sensitivity, rig_checks = [], [], [], []
    t = np.arange(0., 4.501, .001)
    fig, axes = plt.subplots(4, 2, figsize=(11, 11), layout="constrained")
    for i, (path, drop) in enumerate(records):
        r = catalogue(path)
        prior = defaults([pair for pair in records if pair[0] != path])
        priors.append(dict(held_out=drop.name, **vars(prior)))
        h0, bottom = reported_depths(path)
        ax, hx = axes[i]
        ax.plot(drop.time-drop.onset, drop.force, color=".25", lw=1.8, label="IFT measurement")
        hx.plot(drop.height_time-drop.onset, drop.height, color=".25", lw=1.8)
        for conditioned in (False, True):
            for family in families:
                seed, step, c, calls = calibrate(r, family, prior, conditioned)
                f0, d0 = predicted_ratings(seed)
                f1, d1 = predicted_ratings(step)
                f, d = predicted_ratings(c)
                kr_post = W/(c.length*(c.retarded+c.added_strain))
                results.append(dict(drop=drop.name, family=family, conditioned=int(conditioned),
                                    rated_peak_kN=r.peak, rated_dynamic_pct=100*r.dynamic,
                                    rated_static_pct=100*r.static, seed_peak_kN=f0, seed_dynamic_pct=100*d0,
                                    one_step_peak_kN=f1, one_step_dynamic_pct=100*d1,
                                    fit_peak_kN=f, fit_dynamic_pct=100*d, fit_static_pct=100*c.static_rating,
                                    share=c.share, tau_s=c.tau, power=c.power, strain_speed_factor_s=c.speed_factor,
                                    length_m=c.length, k=c.params[0], kr_initial=c.params[1], kr_post=kr_post,
                                    h0_predicted_m=c.hanging_length-ARM, h0_report_m=h0, hmax_report_m=bottom,
                                    inverse_simulations=calls, **score(drop, c, t)))
                if family == "rebound":
                    label, color, ls = (("With impact softening", "#007c85", "-") if conditioned else
                                        ("Original law", "#a45b29", "--"))
                    x, tension = c.fall(t)
                    ax.plot(t, tension, ls, color=color, lw=1.4, label=label)
                    hx.plot(t, ARM-c.length-x, ls, color=color, lw=1.4)
        ax.set(ylabel=f"Drop {drop.name} · kN", xlim=(-.04, 2.6))
        hx.set(ylabel="Height (m)", xlim=(-.04, 3.5), ylim=(-3.75, .7))
        for panel in (ax, hx):
            panel.grid(alpha=.2)
            panel.spines[["top", "right"]].set_visible(False)

        # Catalogue rounding experiment. Each corner gets a complete refit
        # with the same population constants as the unperturbed held-out rope.
        for dp, dd, ds in product((-.05, .05), (-.005, .005), (-.0005, .0005)):
            perturbed = Ratings(r.peak+dp, r.dynamic+dd, r.static+ds)
            _, _, c, _ = calibrate(perturbed, "rebound", prior, True)
            m = score(drop, c, t)
            sensitivity.append(dict(drop=drop.name, peak_kN=perturbed.peak, dynamic_pct=100*perturbed.dynamic,
                                    static_pct=100*perturbed.static, tau_s=c.tau, second_peak_kN=m["second_peak_kN"]))
        for rig in (Rig(), Rig(setup_ratio=10/80), Rig(switch_multiple=1.5), Rig(switch_multiple=3.)):
            _, _, c, _ = calibrate(r, "rebound", prior, True, rig=rig)
            m = score(drop, c, t)
            rig_checks.append(dict(drop=drop.name, setup_mass_kg=80*rig.setup_ratio,
                                   switch_force_kN=W*rig.switch_multiple, tau_s=c.tau,
                                   bottom_error_m=m["bottom_error_m"], second_peak_kN=m["second_peak_kN"],
                                   force_rmse_first_kN=m["force_rmse_first_kN"]))
    priors.append(dict(held_out="none", **vars(defaults(records))))
    write_csv("rating-defaults.csv", priors)
    write_csv("rating-fits.csv", results)
    write_csv("rating-rounding.csv", sensitivity)
    write_csv("rating-rig.csv", rig_checks)
    axes[0,0].set_title("Force history")
    axes[0,1].set_title("Mass trajectory")
    axes[0,0].legend(frameon=False, fontsize=8)
    for ax in axes[-1]:
        ax.set_xlabel("Time since engagement (s)")
    fig.suptitle("Predictions from three catalogue ratings · each rope held out of default estimation")
    fig.savefig(OUTPUT/"rating-predictions.png", dpi=150)
    plt.close(fig)


if __name__ == "__main__":
    main()
