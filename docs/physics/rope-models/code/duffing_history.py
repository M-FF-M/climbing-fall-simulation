"""Recheck the Duffing fits with measured loading strains and free-fall replays."""
from dataclasses import replace

import numpy as np
from scipy.optimize import least_squares, nnls
from scipy.signal import find_peaks

from catalogue_study import equilibrium
from figures import line, plt, save
from fit_drop import REPORT, SPECIMENS, early_residual, first_pulse_end, fits, specimen, write_rows
from materials import Material, WEIGHT, duffing_at_static, integrate


def rms(values):
    return np.sqrt(np.mean(values**2))


def best_fit(residual, starts, bounds):
    # Absolute differences keep the derivative of the cubic term usable even
    # when the best nonnegative cubic coefficient is at the linear boundary.
    def jac(x):
        baseline = residual(x)
        step = 1.e-4 * np.maximum(1., abs(x))
        step = np.where(x+step <= bounds[1], step, -step)
        return np.column_stack([(residual(x + delta)-baseline)/step[i]
                                for i, delta in enumerate(np.diag(step))])

    trials = [least_squares(residual, start, bounds=bounds, jac=jac) for start in starts]
    return min((r for r in trials if r.success), key=lambda r: r.cost).x


def history_fits(drop, length, strain, force):
    old = fits(int(drop.name))["duffing"]
    evaluate = early_residual(drop)
    static = drop.diagnostics["reported_static_elongation_percent"]/100
    anchored_residual = lambda x: evaluate(duffing_at_static(static, *x))
    # Revisit the original constraint, including both pure-spring limits and
    # a start near the opposite end of the allowable range of cubic shares.
    anchor = best_fit(anchored_residual, [[0., 2.], [.02, 4.], [.5, 6.], [1., 1.]],
                      ([0., .01], [1., 100.]))
    verified = anchored_residual(anchor)
    np.testing.assert_allclose(verified@verified, evaluate(old)@evaluate(old), rtol=.002)
    # On first descent the viscous force is identically zero. This regression
    # is convex and includes the case K3 = 0 without a log or a lower cutoff.
    k1, k3 = nnls(np.column_stack([strain, strain**3]), force)[0]
    path = Material("duffing", k1, k3)
    viscosity, = best_fit(lambda x: evaluate(replace(path, c=x[0])),
                          [[.5], [old.c], [8.]], (.01, 100.))
    path = replace(path, c=viscosity)

    # Express both spring coordinates in kN at the observed first bottom.
    # The free replay has the same objective and starts at the same measured
    # engagement as the published fit. Only the exact static constraint goes.
    bottom = (drop.taut_height-drop.height[drop.bottom])/length

    def material(x):
        return Material("duffing", x[0]/bottom, x[1]/bottom**3, c=x[2])

    starts = [[m.k*bottom, m.k2*bottom**3, m.c] for m in (old, path)]
    starts += [[1., 7., 1.], [8., 0., 5.]]
    replay = material(best_fit(lambda x: evaluate(material(x)), starts,
                               ([0., 0., .01], [np.inf, np.inf, 100.])))
    return [("measured loading", path), ("trajectory only", replay)]


def main():
    rows = []
    fig, axes = plt.subplots(2, 2, figsize=(7.1, 4.7), layout="constrained")
    for number, ax in zip(SPECIMENS, axes.flat):
        d = specimen(number)
        length = .3-d.taut_height
        th = d.height_time-d.onset
        tf = d.time-d.onset
        sample = np.arange(0., th[d.bottom], .005)
        strain = (d.taut_height-np.interp(sample, th, d.height))/length
        force = np.interp(sample, tf, d.force)
        end = th[d.apex]
        t = np.arange(0., end+.00025, .00025)
        full_time = np.arange(0., th[-1]+.00025, .00025)
        pulse = t <= first_pulse_end(d)-d.onset
        frames = (th >= 0.) & (th <= end)
        measured = (tf >= 0.) & (tf <= end)
        ax.plot(np.maximum(d.taut_height-np.interp(tf[measured], th, d.height), 0.),
                d.force[measured], color=".2", lw=2, label="IFT")

        for name, m in history_fits(d, length, strain, force):
            tr = integrate(m, full_time, length, d.incident_speed)
            x = length*tr.strain[:len(t)]
            first_force = tr.force[:len(t)]
            peaks = find_peaks(tr.force, prominence=.2)[0]
            err = early_residual(d)(m)
            static = (1+equilibrium(m, WEIGHT))/(1+equilibrium(m, WEIGHT*5/80))-1
            rows.append(dict(drop=number, fit=name, K1_kN=m.k, K3_kN=m.k2, c_kNs=m.c,
                             rated_static_pct=d.diagnostics["reported_static_elongation_percent"],
                             predicted_static_pct=100*static, early_objective=err@err,
                             loading_at_measured_strain_rms_kN=(rms(m.k*strain+m.k2*strain**3-force)
                                 if m.name == "duffing" else None),
                             replay_first_pulse_rms_kN=rms(first_force[pulse]-np.interp(t[pulse],tf,d.force)),
                             replay_early_height_rms_cm=100*rms(d.taut_height-np.interp(th[frames],t,x)-d.height[frames]),
                             replay_peak_kN=np.max(first_force), replay_bottom_m=np.max(x),
                             replay_second_peak_kN=tr.force[peaks[1]] if len(peaks)>1 else np.nan,
                             replay_later_height_rms_cm=100*rms(d.taut_height-d.height[th>end]-
                                 length*np.interp(th[th>end], full_time, tr.strain))))
            key = "duffing_loading" if name == "measured loading" else "duffing_free"
            label = "Duffing (trajectory)" if key == "duffing_free" else None
            line(ax, key, np.maximum(x, 0.), first_force, label=label)
        ax.set(title=f"Drop {number}", xlabel="Elongation from engagement (m)", ylabel="Force (kN)")
    handles, labels = axes.flat[0].get_legend_handles_labels()
    fig.legend(handles, labels, loc="outside upper center", ncol=4, frameon=False, fontsize=8)
    save(fig, "duffing-history", png=True)
    write_rows(REPORT/"duffing-history.csv", rows)


if __name__ == "__main__":
    main()
