"""Rebuild the four IFT drop comparisons and the drop-4 material and energy figures."""
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from scipy.integrate import cumulative_trapezoid
from scipy.signal import find_peaks

from fit_drop import (REPORT, SPECIMENS, duffing_history_materials, first_pulse_end,
                      fits, result_directory, specimen, write_rows)
from materials import G, MASS, Material, LABEL, integrate

FIG = REPORT / "figures"
STYLE = dict(sls=("#805287", ":"), plain=("#887338", (0, (5, 2, 1, 2))),
             linear=("#c66521", "--"), power=("#007a79", "-"), duffing=("#4d6672", (0, (1.2, 2.1))),
             duffing_loading=("#a05877", (0, (3, 1, 1, 1))), duffing_free=("#1954aa", "--"),
             duffing_bidirectional=("#bb3841", (0, (5, 1, 1, 1))))
plt.rcParams.update({"font.size": 9, "axes.spines.top": False, "axes.spines.right": False,
                     "pdf.fonttype": 42, "axes.axisbelow": True, "axes.grid": True,
                     "grid.alpha": .20, "axes.titlelocation": "left", "axes.titleweight": "bold"})


def line(ax, name, x, y, label=None):
    color, style = STYLE[name]
    ax.plot(x, y, color=color, linestyle=style, lw=1.5, label=label or LABEL[name])


def save(fig, name, png=False):
    fig.savefig(FIG / (name+".pdf"), metadata={"CreationDate": None, "ModDate": None})
    if png:
        fig.savefig(FIG / (name+".png"), dpi=180)
    plt.close(fig)


def observed_figure(d):
    t, th = d.time-d.onset, d.height_time-d.onset
    fig, (a, b) = plt.subplots(1, 2, figsize=(7.1, 2.45), layout="constrained")
    a.plot(t, d.force, color=".20")
    b.scatter(th, d.height, s=5, color=".20")
    for ax in (a, b):
        ax.axvline(0, color="#007a79", lw=1)
        ax.set(xlim=(-.5, 1.5), xlabel="Time from engagement (s)")
    a.set(ylabel="Rope force (kN)", title="Load cell")
    b.set(ylabel="Height above orifice (m)", title="Reconstructed frame clock")
    save(fig, "measurement")


def protocols(materials, length):
    # A finite ramp avoids an ideal infinite rate. Force jumps at the corners
    # are possible for a dashpot directly spanning the two fixtures.
    times = np.arange(4401)/1000
    ramps = [(.15, .25), (.75, .25), (.90, .02), (4.40, .02)]
    traces = {n: integrate(m, times, length, 0., ramps) for n, m in materials.items()}
    fig, (a, b) = plt.subplots(1, 2, figsize=(7.1, 2.5), layout="constrained")
    for n, tr in traces.items():
        line(a, n, times, tr.force)
        line(b, n, 100*tr.strain, tr.force)
    a.set(xlabel="Time (s)", ylabel="Axial force (kN)", xlim=(0, 1.4),
          title="Ramp, hold, shorten, hold")
    b.set(xlabel="Total strain (%)", ylabel="Axial force (kN)", title="The same motion in strain space")
    a.legend(fontsize=7, frameon=False, loc="upper right")
    save(fig, "imposed")

    fig, (a, b) = plt.subplots(1, 2, figsize=(7.1, 2.4), layout="constrained")
    for n in ("linear", "power"):
        tr = traces[n]
        line(a, n, times, 100*tr.z)
        line(b, n, times, tr.force)
    a.plot(times, 100*tr.strain, color=".3", lw=.9, label="Imposed")
    a.set(ylabel="Strain (%)", title="Delayed extension and imposed strain")
    b.set(ylabel="Axial force (kN)", ylim=(-.015, .16), xlim=(.88, 4.40),
          title="Tension returns at fixed 2% strain")
    for ax in (a, b):
        ax.set_xlabel("Time (s)")
    a.legend(fontsize=7, frameon=False)
    save(fig, "recovery")

    # Match the relaxation modulus analytically before exercising the cable gate.
    s = materials["sls"]
    k = s.k+s.k2
    equivalent = Material("plain", k, s.k*k/s.k2, s.tau*k/s.k)
    other = integrate(equivalent, times, length, 0., ramps)
    assert np.max(abs(other.force[times < .75]-traces["sls"].force[times < .75])) < 2e-6
    fig, (a,b) = plt.subplots(1, 2, figsize=(7.1, 2.2), layout="constrained")
    for ax, lim in [(a, (0,.74)), (b,(.75,1.05))]:
        ax.plot(times, traces["sls"].force, color=STYLE["sls"][0], lw=2.3, label="Maxwell form")
        ax.plot(times, other.force, "--", color=STYLE["plain"][0], lw=1.3, label="Series form, tensile")
        ax.set(xlim=lim, xlabel="Time (s)", ylabel="Axial force (kN)")
        visible = (times>=lim[0]) & (times<=lim[1])
        vals = np.r_[traces["sls"].force[visible],other.force[visible]]
        ax.set_ylim(min(vals)-.3,max(vals)+.6)
    a.set_title("Same relaxation while taut")
    b.set_title("Rapid shortening reveals slack")
    a.legend(frameon=False,fontsize=7)
    save(fig,"equivalent")


def histories(d, t, length, traces, second_apex=None):
    th = d.height_time-d.onset
    end = th[d.apex]
    available = t <= d.time[-1]-d.onset
    obs_x = d.taut_height-np.interp(t, th, d.height)
    obs_f = np.interp(t+d.onset, d.time, d.force)
    fig, axes = plt.subplots(2, 2, figsize=(8.1, 6.05), layout="constrained")
    early, late, force, height = axes.flat
    later = t>end if second_apex is None else (t>end) & (t<=second_apex)
    for ax, sel, title in [(early, t<=end, "First catch and rebound"),
                           (late, later, "Subsequent catches" if second_apex is None else "Second catch and rebound")]:
        use = available & sel
        ax.plot(np.maximum(obs_x[use],0), obs_f[use], color=".16", lw=2.2, label="Measured")
        ix = (th>=t[use][0]) & (th<=t[use][-1])
        ax.scatter(np.maximum(d.taut_height-d.height[ix],0), np.interp(th[ix],t,obs_f),
                   s=5, color=".18", zorder=5)
        for n,tr in traces.items():
            line(ax,n,np.maximum(length*tr.strain[use],0),tr.force[use])
        ax.set(xlabel="Effective rope elongation (m)", ylabel="Axial force (kN)", title=title)
    force.plot(t[available],obs_f[available],color=".16",lw=2.2)
    height.scatter(th[th>=0],d.height[th>=0],s=5,color=".18",zorder=4)
    for n,tr in traces.items():
        line(force,n,t[available],tr.force[available])
        line(height,n,t,d.taut_height-length*tr.strain)
    for ax in (force,height):
        ax.axvspan(0,end if second_apex is None else second_apex,color=".45",alpha=.10)
        ax.set_xlabel("Time from engagement (s)")
    force.set(title="Force history",ylabel="Axial force (kN)")
    height.set(title="Mass trajectory",ylabel="Height above orifice (m)")
    handles, labels = early.get_legend_handles_labels()
    fig.legend(handles,labels,loc="outside upper center",ncol=4,frameon=False,fontsize=8)
    prefix = "drop" if second_apex is None else "two-catches"
    save(fig,f"{prefix}-{d.name}",png=True)


def fall_scores(d, t, length, traces):
    rows = []
    th = d.height_time-d.onset
    before_apex = (th >= 0) & (th <= th[d.apex])
    pulse = t <= first_pulse_end(d)-d.onset
    obsf = np.interp(d.onset+t[pulse], d.time, d.force)
    rms = lambda y: np.sqrt(np.mean(y*y))
    for n,tr in traces.items():
        x = length * tr.strain
        peaks = find_peaks(tr.force,prominence=.2)[0]
        turns = np.flatnonzero(np.diff(np.signbit(tr.rate)))+1
        bottom, apex = turns[:2]
        height_error = np.interp(th,t,d.taut_height-x)-d.height
        rows.append(dict(name=n, peak1_kN=tr.force[peaks[0]], peak1_s=t[peaks[0]],
                         peak2_kN=tr.force[peaks[1]], peak2_s=t[peaks[1]],
                         bottom_m=x[bottom], apex_height_m=d.taut_height-x[apex],
                         first_force_rms_kN=rms(tr.force[pulse]-obsf),
                         first_height_rms_m=rms(height_error[before_apex]),
                         later_height_rms_m=rms(height_error[th>th[d.apex]])))
    return rows


def energy_budget(t, length, traces):
    energy_rows = []
    fig, (a,b) = plt.subplots(1,2,figsize=(7.1,2.55),layout="constrained")
    for n,tr in traces.items():
        x = length * tr.strain
        bottom, apex = (np.flatnonzero(np.diff(np.signbit(tr.rate)))+1)[:2]
        # Integrate chronological power independently of stored energy. All
        # work uses signed displacement, even in the displayed loop's slack part.
        work = cumulative_trapezoid(tr.force,x,initial=0)
        irreversible = cumulative_trapezoid(tr.viscous_power,t,initial=0)
        if tr.switch_time is not None:
            irreversible += tr.switch_loss*(t>=tr.switch_time)
        kinetic = .5*MASS*(length*tr.rate)**2/1000
        rope_error = max(abs(work-tr.energy-irreversible))
        total_error = max(abs(kinetic-kinetic[0]-MASS*G*x/1000+tr.energy+irreversible))
        assert min(tr.viscous_power) >= -1e-10
        assert max(rope_error,total_error)<.001  # kJ (1 J over the full history)
        energy_rows.append(dict(name=n,bottom_s=t[bottom],apex_s=t[apex],input_kJ=work[bottom],
                                stored_bottom_kJ=tr.energy[bottom],dissipated_bottom_kJ=irreversible[bottom],
                                returned_kJ=work[bottom]-work[apex],stored_apex_kJ=tr.energy[apex],
                                dissipated_apex_kJ=irreversible[apex],switch_loss_J=1000*tr.switch_loss,
                                switch_s=tr.switch_time,rope_balance_J=rope_error*1000,
                                system_balance_J=total_error*1000))
        short = t<=1.5
        line(a,n,t[short],tr.energy[short])
        line(b,n,t[short],irreversible[short])
    for ax,title in ((a,"Energy still stored in rope"),(b,"Cumulative irreversible loss")):
        ax.set(xlabel="Time from engagement (s)", ylabel="Energy (kJ)",title=title)
    handles, labels = a.get_legend_handles_labels()
    fig.legend(handles, labels, loc="outside upper center", ncol=4, frameon=False, fontsize=7)
    save(fig,"energy")
    return energy_rows


def main():
    FIG.mkdir(exist_ok=True)
    for number in SPECIMENS:
        materials = fits(number)
        drop = specimen(number)
        length = .3-drop.taut_height
        # Compare on the same 0.1 ms grid, through each specimen's last height frame.
        t = np.arange(int(np.ceil((drop.height_time[-1]-drop.onset)*10000))+1)/10000
        del materials["duffing"]  # Replace the static-constrained reference with the trajectory fit.
        materials["duffing_free"] = duffing_history_materials(number)["duffing_free"]
        history_traces = {n:integrate(m,t,length,drop.incident_speed) for n,m in materials.items()}
        histories(drop,t,length,history_traces)
        scores = fall_scores(drop,t,length,history_traces)
        write_rows(result_directory(number)/"scores.csv",scores)
        if number == 4:
            observed_figure(drop)
            protocols({m.name:m for m in materials.values()},length)
            write_rows(REPORT/"energy.csv",energy_budget(t,length,history_traces))


if __name__ == "__main__":
    main()
