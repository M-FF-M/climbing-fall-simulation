"""Reproduce the loop shift and separate equilibrium bias from residual motion."""
import csv
from dataclasses import replace

import numpy as np
from fit_drop import REPORT, ROOT, SPECIMENS, fits, specimen, write_rows
from figures import save
from matplotlib import pyplot as plt
from materials import MASS, WEIGHT, Material, integrate


def tail_amplitude(times, heights):
    """RMS about each trace's own mean on the same native frames for every rope."""
    tail = heights[(times >= 2.) & (times <= 3.5)]
    return np.std(tail)


def crossing_position(t, force, x, after, level=1.5):
    """Elongation at the first upward crossing of level kN after the first apex."""
    i = np.flatnonzero((t[:-1] > after) & (force[:-1] < level) & (force[1:] >= level))[0]
    return np.interp(level, force[i:i+2], x[i:i+2])


def damping_time(m, length):
    """E-folding time of the oscillatory mode linearized at the hanging state."""
    tangent = m.p * m.k * (WEIGHT/m.k)**((m.p-1)/m.p)
    omega_sq = 1000*tangent/(MASS*length)
    roots = np.roots([m.tau, 1+tangent/(m.k2*m.ratio), m.tau*omega_sq, omega_sq])
    return -1/next(root.real for root in roots if root.imag > 0)


def main():
    with (ROOT/"measurements/drop_fit/parameters.csv").open() as src:
        earlier = {int(row["drop"]): row for row in csv.DictReader(src) if row["model"] == "rebound"}
    fig, axes = plt.subplots(2, 2, figsize=(7.1, 4.65), layout="constrained")
    tails, tail_axes = plt.subplots(2, 2, figsize=(7.1, 3.9), layout="constrained", sharey=True)
    rows = []
    for number, ax, hx in zip(SPECIMENS, axes.flat, tail_axes.flat):
        d = specimen(number)
        length = .3-d.taut_height
        tf, th = d.time-d.onset, d.height_time-d.onset
        end = th[d.apex]
        t = np.arange(0., th[-1]+.0005, .0005)
        current = fits(number)["power"]
        row = earlier[number]
        # The old drop-x.png plots use metre-based coefficients and one slow stiffness.
        p = float(row["power"])
        old = Material("power", float(row["k_kN_per_m_power"])*length**p,
                       float(row["k_ret_kN_per_m"])*length, float(row["tau_s"]), p,
                       float(row["beta_s_per_m"])*length)
        target_height = d.diagnostics["settled_height_m"]
        slow_strain = (d.taut_height-target_height)/length-(WEIGHT/current.k)**(1/current.p)
        pinned = replace(current, ratio=WEIGHT/(slow_strain*current.k2))
        observed_x = d.taut_height-np.interp(tf,th,d.height)
        observed_cross = crossing_position(tf,d.force,observed_x,end)
        measured_tail = tail_amplitude(th,d.height)
        visible = (th >= 2.) & (th <= 3.5)
        hx.plot(th[visible],100*(d.height[visible]-np.mean(d.height[visible])),
                ".",c=".18",ms=2.7,label="IFT")
        # Show the second loop through the available force record or its first rebound.
        stop = min(tf[-1], th[d.second_bottom]+.29)
        mask = (tf >= end) & (tf <= stop)
        ax.plot(np.maximum(observed_x[mask],0),d.force[mask],color=".18",lw=2,label="IFT")
        for label, m, color, style in [
                ("Earlier Python fit",old,"#766181","--"), ("Report fit",current,"#007a79","-"),
                ("Rest height imposed",pinned,"#b36720",":")]:
            tr = integrate(m,t,length,d.incident_speed)
            x = length*tr.strain
            eq = d.taut_height-length*((WEIGHT/m.k)**(1/m.p)+WEIGHT/(m.k2*m.ratio))
            cross = crossing_position(t,tr.force,x,end)
            height = d.taut_height-np.interp(th,t,x)
            if label != "Rest height imposed":
                hx.plot(th[visible],100*(height[visible]-np.mean(height[visible])),
                        style,c=color,lw=1.15,label=label)
            rows.append(dict(drop=number,fit=label,settled_obs_m=target_height,
                             equilibrium_m=eq,equilibrium_height_bias_cm=100*(eq-target_height),
                             crossing_obs_m=observed_cross,crossing_model_m=cross,
                             crossing_error_cm=100*(cross-observed_cross),
                             measured_tail_rms_cm=100*measured_tail,
                             model_tail_rms_cm=100*tail_amplitude(th,height),
                             small_signal_decay_s=damping_time(m,length),
                             K_fast_kN=m.k,Kr_post_kN=m.k2*m.ratio,tau_s=m.tau,b_s=m.b))
            interval = (t >= end) & (t <= stop)
            ax.plot(np.maximum(x[interval],0),tr.force[interval],style,c=color,lw=1.35,label=label)
        ax.axhline(1.5,lw=.6,c=".6")
        ax.set(title=f"Drop {number}", xlabel="Elongation from engagement (m)", ylabel="Force (kN)")
        hx.set(title=f"Drop {number}", xlabel="Time from engagement (s)", ylabel="Centred height (cm)")
    handles, labels = axes.flat[0].get_legend_handles_labels()
    fig.legend(handles,labels,ncol=4,loc="outside upper center",frameon=False,fontsize=8)
    save(fig,"second-catch-shift")
    handles, labels = tail_axes.flat[0].get_legend_handles_labels()
    tails.legend(handles,labels,ncol=3,loc="outside upper center",frameon=False,fontsize=8)
    save(tails,"tail-motion")
    write_rows(REPORT/"recovery-comparison.csv",rows)


if __name__ == "__main__":
    main()
