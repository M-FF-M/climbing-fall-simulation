"""Fit every report law through the second measured rebound and compare fit windows."""
import csv
from concurrent.futures import ProcessPoolExecutor
from dataclasses import asdict

import numpy as np
from scipy.signal import find_peaks

from catalogue_study import equilibrium
from duffing_history import best_fit
from figures import histories
from fit_drop import (REPORT, SPECIMENS, duffing_history_materials, early_residual, first_pulse_end,
                      fit, fits, linear_fit_residual, result_directory, specimen, write_rows)
from materials import Material, WEIGHT, integrate


def second_apex_index(drop):
    # A plateau has several frames at the same millimetre. Use its first
    # frame as for the original first apex. Prominence rejects frame noise.
    _, props = find_peaks(drop.height, prominence=.05, plateau_size=(1, None))
    return next(i for i in props["left_edges"] if i > drop.second_bottom)


def free_duffing(drop, stop, start):
    residual = early_residual(drop, stop)
    e = (drop.taut_height-drop.height[drop.bottom])/(.3-drop.taut_height)
    def candidate(x):
        return Material("duffing", x[0]/e, x[1]/e**3, c=x[2])
    starts = [[start.k*e, start.k2*e**3, start.c], [8., 0., 4.], [3., 5., 2.]]
    bounds = ([0., 0., .01], [np.inf, np.inf, 100.])
    return candidate(best_fit(lambda x: residual(candidate(x)), starts, bounds))


def run_specimen(number):
    drop = specimen(number)
    th = drop.height_time-drop.onset
    tf = drop.time-drop.onset
    end = th[second_apex_index(drop)]
    first_end = th[drop.apex]
    length = .3-drop.taut_height
    # Include the force recorder's endpoint only where the instrument really
    # observed a force. Continue the predicted heights through the last frame.
    t = np.arange(int(np.ceil(th[-1]*10000))+1)/10000
    early = t <= first_pulse_end(drop)-drop.onset
    second_force = (t > first_end) & (t <= min(end, tf[-1]))
    second_height = (th > first_end) & (th <= end)
    after = th > end
    evaluate = early_residual(drop, end)
    augmented = linear_fit_residual(drop, end, evaluate)

    original = fits(number)
    updated = {}
    with (result_directory(number)/"fits.csv").open(newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            key = r["name"]
            if key == "duffing":
                continue  # The waveform comparison uses the trajectory fit below.
            trial = fit(drop, key, end, np.fromstring(r["trial_parameters"], sep=" "))
            updated[key] = Material(**{k:trial[k] for k in Material.__dataclass_fields__})
    original["duffing_free"] = duffing_history_materials(number)["duffing_free"]
    updated["duffing_free"] = free_duffing(drop, end, original["duffing_free"])

    traces, rows = {}, []
    for key, mat in updated.items():
        for window, m in [("one catch", original[key]), ("two catches", mat)]:
            tr = integrate(m, t, length, drop.incident_speed)
            if window == "two catches":
                traces[m.name] = tr
            x = length*tr.strain
            height_error = drop.taut_height-np.interp(th, t, x)-drop.height
            force_error = tr.force-np.interp(t, tf, drop.force)
            rms = lambda y: np.sqrt(np.mean(y**2))
            r = evaluate(m)
            loss = augmented(m) if key in ("sls", "plain") else r
            rows.append(dict(drop=number, law=key, fit_window=window, **asdict(m),
                             static_pct=100*((1+equilibrium(m,WEIGHT))/(1+equilibrium(m,WEIGHT*5/80))-1),
                             second_apex_s=end, last_fitted_force_s=min(tf[-1],end),
                             two_catch_objective=r@r, two_catch_fitting_loss=loss@loss,
                             first_pulse_rms_kN=rms(force_error[early]),
                             second_excursion_force_rms_kN=rms(force_error[second_force]),
                             second_excursion_height_rms_cm=100*rms(height_error[second_height]),
                             later_height_rms_cm=100*rms(height_error[after])))
        assert rows[-1]["two_catch_fitting_loss"] <= rows[-2]["two_catch_fitting_loss"]*1.001
    histories(drop, t, length, traces, second_apex=end)
    return rows


if __name__ == "__main__":
    # Each worker owns a complete specimen and its ODE solver.
    with ProcessPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(run_specimen, SPECIMENS))
    write_rows(REPORT/"two-catches.csv", [row for rows in results for row in rows])
