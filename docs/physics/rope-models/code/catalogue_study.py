"""Fit the five report laws using three target ratings and other-rope defaults."""
import csv
from dataclasses import asdict, dataclass, replace

import numpy as np
from scipy.optimize import brentq, least_squares, minimize, minimize_scalar, shgo
from scipy.signal import find_peaks

from figures import line, save
from matplotlib import pyplot as plt
from fit_drop import MEASUREMENTS, REPORT, first_pulse_end, write_rows
from materials import G, MASS, NAMES, WEIGHT, Material, integrate
from recovery_comparison import tail_amplitude

# These are the existing catalogue geometry, first-arrest solver and training-only
# population estimates in measurements/drop_fit, also used to design Phase C.
from analyse_ratings import catalogue, reported_depths
from measurement import read_drop
from ratings import (ARM, RELEASE_HEIGHT, SCALES, SETUP_LENGTH, fit_ratings,
                     material, peak_value, predicted_ratings)

L = SETUP_LENGTH
V0 = np.sqrt(2*G*(RELEASE_HEIGHT+L-ARM))
TIME = np.arange(4501)/1000


def equilibrium(m, force, softened=False):
    """Uniform strain after a long hold. Forces and coefficients are in kN."""
    if m.name == "sls":
        return force/m.k
    if m.name in ("duffing", "duffing_bidirectional"):
        return brentq(lambda e: m.k*e+m.k2*e**3-force, 0, 1)
    kr = m.k2*(m.ratio if softened else 1.)
    return (force/m.k)**(1/m.p)+force/kr


def as_series(name, cal):
    return Material(name, WEIGHT/cal.instant**cal.power, WEIGHT/cal.retarded,
                    cal.tau, cal.power, cal.speed_factor,
                    cal.retarded/(cal.retarded+cal.added_strain))


def signed_equivalent(plain):
    # The first downward motion stays tensile, so the two calibrated networks
    # share the same ratings even though they react differently on rebound.
    ke = plain.k*plain.k2/(plain.k+plain.k2)
    return Material("sls", ke, plain.k-ke, plain.tau*ke/plain.k)


def duffing_ratings(m):
    kinetic = .5*MASS*V0**2/1000  # kJ at first engagement
    bottom = brentq(lambda e: L*(m.k*e**2/2 + m.k2*e**4/4 - WEIGHT*e)-kinetic, 0, 3)
    return np.array([m.k*bottom+m.k2*bottom**3,(1+bottom)/(1+equilibrium(m,WEIGHT))-1])


def duffing_fit(target, viscosity):
    """Search all competitive nonnegative springs using peak and cubic share at bottom."""
    kinetic = .5*MASS*V0**2/1000
    def candidate(peak, cubic):
        bottom = kinetic/(L*(peak*(.5-cubic/4)-WEIGHT))
        return Material("duffing", (1-cubic)*peak/bottom, cubic*peak/bottom**3, c=viscosity)

    def loss(x):
        peak, cubic = x
        m = candidate(peak, cubic)
        err = duffing_ratings(m)-[target.peak, target.dynamic]
        return np.sum((err/SCALES)**2)

    # The linear spring at the rated peak gives an upper bound on the loss.
    # Peak error alone rules out any point outside this interval. All four
    # intervals lie above 4W, so every cubic share has a finite first bottom.
    radius = SCALES[0]*np.sqrt(loss((target.peak, 0.)))
    bounds = (target.peak-radius, target.peak+radius)
    if bounds[0] <= 4*WEIGHT:
        raise ValueError("This peak interval needs a separate arrest-feasibility check")
    result = shgo(loss, [bounds, (0., 1.)], n=128, iters=2)
    if not result.success:
        raise RuntimeError(result.message)
    # Resolve both pure-spring limits explicitly at full precision.
    trials = [result.x]
    for f in (0., 1.):
        minimum = minimize_scalar(lambda p:loss((p,f)), bounds=bounds, method="bounded",
                                  options={"xatol":1.e-12})
        trials.append((minimum.x, f))
    return candidate(*min(trials, key=loss))


def prioritize_dynamic(target, cal, fraction, tau_cap):
    """Match P and d, then minimize the remaining static residual on that family."""
    target_pair = np.array([target.peak, target.dynamic])
    scales = SCALES
    if np.max(abs((predicted_ratings(cal)-target_pair)/scales)) < 1.e-5 and abs(cal.static_rating-target.static)<1.e-8:
        return cal

    def candidate(x):
        share, log_tau, static = x
        c = material(static, share, np.exp(log_tau), cal.power)
        return replace(c, added_strain=fraction*target.dynamic*(1+c.instant+c.retarded))

    def equality(x):
        return (predicted_ratings(candidate(x))-target_pair)/scales

    bounds = [(0.005,.995), (np.log(.01),np.log(tau_cap)), (.001,.4)]
    # First obtain exact dynamic pairs at several fixed times. Use those
    # feasible points to seed constrained minimization over all three variables.
    trials = []
    current = np.array([cal.share, np.log(cal.tau), cal.static_rating])
    if cal.tau <= tau_cap and np.max(abs(equality(current))) < 1.e-5:
        trials.append(current)
    for tau in (.1, 1., tau_cap):
        def pack(us):
            return np.array([us[0], np.log(tau), us[1]])
        result = least_squares(lambda us:equality(pack(us)), [cal.share, target.static],
                               bounds=([.005,.001],[.995,.4]), diff_step=.0002)
        x = pack(result.x)
        if np.max(abs(equality(x))) < 1.e-5:
            trials.append(x)
    def static_loss(x):
        return ((x[2]-target.static)/.01)**2
    for seed in list(trials):
        result = minimize(static_loss, seed, method="SLSQP", bounds=bounds,
                          constraints=[dict(type="eq",fun=equality)], jac="3-point",
                          options={"ftol":1.e-10,"maxiter":100,"finite_diff_rel_step":.0002})
        if np.max(abs(equality(result.x))) < 1.e-5:
            trials.append(result.x)
    if not trials:
        raise RuntimeError("No fit found for both dynamic ratings")
    return candidate(min(trials, key=static_loss))


@dataclass(frozen=True)
class SeriesDefaults:
    power: float
    tau_seed: float
    set_fraction: float
    b_slope: float
    b_intercept: float

    def shortening(self, tau):
        return max(0., self.b_slope*tau + self.b_intercept)


def two_catch_defaults(training):
    """Estimate each law's defaults from the two-catch fits of the other ropes.

    Normalize the fitted increase in equilibrium strain at 80 kg by the
    training rope's rated dynamic extension in the same strain units.
    The ratio can then be transferred to a target with a different stiffness.
    """
    ratings = {int(drop.name): catalogue(path) for path, drop in training}
    with (REPORT/"two-catches.csv").open(newline="", encoding="utf-8") as file:
        rows = [r for r in csv.DictReader(file) if r["fit_window"] == "two catches"
                and int(r["drop"]) in ratings]

    def fitted(law):
        by_drop = {int(r["drop"]): Material(r["name"], **{
            k: float(r[k]) for k in ("k","k2","tau","p","b","ratio","c")})
            for r in rows if r["law"] == law}
        if by_drop.keys() != ratings.keys():
            raise ValueError(f"Missing Appendix F training fit for {law}")
        return by_drop

    priors = {}
    for law in ("plain", "linear", "power"):
        group = fitted(law)
        times = [m.tau for m in group.values()]
        fractions = []
        for number, m in group.items():
            pre = equilibrium(m, WEIGHT)
            post = equilibrium(m, WEIGHT, softened=True)
            fractions.append((post-pre)/((1+pre)*ratings[number].dynamic))
        slope, intercept = np.polyfit(times, [m.b for m in group.values()], 1)
        priors[law] = SeriesDefaults(np.median([m.p for m in group.values()]),
                                     np.median(times), np.median(fractions), slope, intercept)
    viscosity = np.median([m.c for m in fitted("duffing_free").values()])
    return priors, viscosity


def fit_series(target, name, prior):
    _, _, initial, _ = fit_ratings(target, prior.power, set_fraction=prior.set_fraction,
                                   initial_tau=np.clip(prior.tau_seed, .01, 5.))
    def finish(c):
        return as_series(name, replace(c, speed_factor=prior.shortening(c.tau)))

    chosen = prioritize_dynamic(target, initial, prior.set_fraction, 5.)
    shorter = None
    if abs(chosen.static_rating-target.static) > 1.e-6:
        shorter = finish(chosen)
        chosen = prioritize_dynamic(target, chosen, prior.set_fraction, 15.)
    return finish(chosen), shorter


def catalogue_models(target, priors, viscosity):
    """The target contributes just P, d and s. Priors are fixed before this call."""
    models, shorter = {}, {}
    for name, prior in priors.items():
        models[name], limited = fit_series(target, name, prior)
        if limited is not None:
            shorter[name] = limited
    models["sls"] = signed_equivalent(models["plain"])
    if "plain" in shorter:
        shorter["sls"] = signed_equivalent(shorter["plain"])
    models["duffing"] = duffing_fit(target, viscosity)
    return models, shorter


def score(d, target, m, tr):
    """Only this evaluation sees the target waveform. Each trajectory starts at
    its nominal absolute engagement height. Time zero is aligned for scoring.
    """
    x = L*tr.strain
    h = ARM-L-x
    tf, th = d.time-d.onset, d.height_time-d.onset
    # Separate the first two catches by the model's own rebound apex.
    turns = np.flatnonzero(np.diff(np.signbit(tr.rate)))+1
    bottom = turns[0]
    apex = turns[1] if len(turns)>1 else len(TIME)
    peaks = find_peaks(tr.force,prominence=.2)[0]
    later_peaks = peaks[peaks>apex]
    peak2 = tr.force[later_peaks[0]] if len(later_peaks) else np.nan
    first = np.argmax(tr.force[:bottom+2])
    dynamic = (1+peak_value(x[:apex])/L)/(1+equilibrium(m,WEIGHT))-1
    static = (1+equilibrium(m,WEIGHT))/(1+equilibrium(m,WEIGHT*5/80))-1
    pulse = TIME <= first_pulse_end(d)-d.onset
    error = tr.force[pulse]-np.interp(TIME[pulse],tf,d.force)
    next_catch = (abs(tf-th[d.second_bottom])<.18)
    obs_peak2 = np.max(d.force[next_catch])
    height_frames = np.interp(th,TIME,h)
    early = (th>=0)&(th<=th[d.apex])
    peak = np.max(tr.force[:bottom+2]) if first == 0 else peak_value(tr.force[:bottom+2])
    if m.name == "duffing":
        # The ideal force has a cusp at the bottom, so interpolation across it
        # underestimates the maximum even when the height is well resolved.
        peak,dynamic = duffing_ratings(m)
    return dict(peak_kN=peak,dynamic_pct=100*dynamic,static_pct=100*static,
                peak_resid_kN=peak-target.peak,dynamic_resid_pp=100*(dynamic-target.dynamic),
                static_resid_pp=100*(static-target.static),
                first_force_rms_kN=np.sqrt(np.mean(error**2)),
                first_peak_time_error_ms=1000*(TIME[first]-tf[np.argmax(d.force)]),
                bottom_error_cm=100*(np.min(h[:apex])-d.height[d.bottom]),
                apex_error_cm=100*(h[apex]-d.height[d.apex]) if apex<len(TIME) else np.nan,
                early_height_rms_cm=100*np.sqrt(np.mean((height_frames[early]-d.height[early])**2)),
                peak2_kN=peak2,peak2_error_kN=peak2-obs_peak2,
                tail_obs_cm=100*tail_amplitude(th,d.height),tail_model_cm=100*tail_amplitude(th,height_frames),
                equilibrium_error_cm=100*(ARM-L*(1+equilibrium(m,WEIGHT,True))-d.diagnostics["settled_height_m"]))


def train_shortening_scale(training, prior):
    """Choose one multiplier on the other three ropes, then freeze it for testing.
    Compare average errors in physical units. Keep the practical force/height
    tolerances used by the report, and prefer the baseline on an exact tie.
    """
    candidates = (1., .75, 1.25, 1.5, 2.)
    errors = {factor: [] for factor in candidates}
    for path, drop in training:
        target = catalogue(path)
        baseline, _ = fit_series(target, "power", prior)
        for factor in candidates:
            m = replace(baseline, b=factor*baseline.b)
            row = score(drop,target,m,integrate(m,TIME,L,V0))
            errors[factor].append([row["first_force_rms_kN"],abs(row["apex_error_cm"]),
                                   abs(row["peak2_error_kN"]),abs(row["tail_model_cm"]-row["tail_obs_cm"])])
    means = {factor:np.mean(values,axis=0) for factor,values in errors.items()}
    limits = means[1.][:3]+[.1,2.5,.1]
    allowed = [factor for factor in candidates if np.all(means[factor][:3]<=limits)]
    return min(allowed,key=lambda factor:means[factor][3])


def check_gauge(path, drop, target, m, tr):
    """Audit Figure 10 after fitting, using depths positive below the orifice."""
    h0, hmax = reported_depths(path)
    measured = (hmax-h0)/(h0+ARM)
    assert round(measured*100, 2) == round(target.dynamic*100, 2)
    # Check that the header's extreme is also the first bottom on the camera.
    np.testing.assert_allclose(hmax, -drop.height[drop.bottom], atol=.001, rtol=0)
    stop = np.flatnonzero(tr.rate < 0)[0]+1
    predicted_h0 = L*(1+equilibrium(m, WEIGHT))-ARM
    predicted_hmax = L-ARM+peak_value(L*tr.strain[:stop+1])
    model_d = (predicted_hmax-predicted_h0)/(predicted_h0+ARM)
    assert abs(model_d-target.dynamic) < 1.e-5
    return dict(drop=drop.name, header_pct=100*target.dynamic, from_depths_pct=100*measured,
                measured_H0_m=h0, power_H0_m=predicted_h0, measured_Hmax_m=hmax,
                power_Hmax_m=predicted_hmax, measured_engagement_depth_m=-drop.taut_height,
                power_engagement_depth_m=L-ARM, measured_loop_bottom_m=hmax+drop.taut_height,
                power_loop_bottom_m=predicted_hmax-(L-ARM), power_dynamic_pct=100*model_d,
                power_peak_time_ms=TIME[np.argmax(tr.force[:stop])]*1000,
                measured_peak_time_ms=(drop.time[np.argmax(drop.force)]-drop.onset)*1000)


def main():
    paths = sorted(MEASUREMENTS.glob("*_Report_*.csv"))
    records = [(p,read_drop(p)) for p in paths]
    results, sensitivity, gauges, defaults_rows = [], [], [], []
    fig, axes = plt.subplots(4,2,figsize=(8.1,8.0),layout="constrained")
    loops, loop_axes = plt.subplots(2,2,figsize=(7.1,4.7),layout="constrained")
    for (path,d), (fx,hx), ax in zip(records,axes,loop_axes.flat):
        number = int(d.name)
        training = [(p,other) for p,other in records if p != path]
        priors, viscosity = two_catch_defaults(training)
        for name, prior in priors.items():
            defaults_rows.append(dict(held_out=number, training=" ".join(other.name for _,other in training),
                                      law=name, **asdict(prior), duffing_c_kNs=""))
        defaults_rows.append(dict(held_out=number, training=" ".join(other.name for _,other in training),
                                  law="duffing", duffing_c_kNs=viscosity))
        target = catalogue(path)
        models, shorter = catalogue_models(target, priors, viscosity)
        tf, th = d.time-d.onset, d.height_time-d.onset
        force_window = tf>=0
        frames = th>=0
        fx.plot(tf[force_window],d.force[force_window],color=".18",lw=2,label="IFT")
        hx.scatter(th[frames],d.height[frames],s=4,color=".18",zorder=4)
        early = (tf>=0)&(tf<=th[d.apex])
        obs_x = d.taut_height-np.interp(tf[early],th,d.height)
        ax.plot(np.maximum(obs_x,0),d.force[early],color=".18",lw=2,label="IFT")
        for name in NAMES:
            m = models[name]
            tr = integrate(m,TIME,L,V0)
            metrics = score(d,target,m,tr)
            if name == "power":
                gauges.append(check_gauge(path, d, target, m, tr))
            results.append(dict(drop=number,**asdict(m),rated_peak_kN=target.peak,
                                rated_dynamic_pct=100*target.dynamic,rated_static_pct=100*target.static,
                                **metrics))
            line(fx,name,TIME,tr.force)
            line(hx,name,TIME,ARM-L*(1+tr.strain))
            turns = np.flatnonzero(np.diff(np.signbit(tr.rate)))+1
            stop = turns[1]+1 if len(turns)>1 else len(TIME)
            line(ax,name,np.maximum(L*tr.strain[:stop],0),tr.force[:stop])
        fx.set(xlim=(0,2.7),ylabel=f"Drop {number} · kN")
        hx.set(xlim=(0,th[-1]),ylabel="Height (m)")
        ax.set(title=f"Drop {number}",xlabel="Elongation from engagement (m)",ylabel="Force (kN)")

        # Test adjustments without using the held-out waveform to select coefficients.
        tests = [(name,"tau cap 5 s",m,1.) for name,m in shorter.items()]
        power = models["power"]
        scale = train_shortening_scale(training,priors["power"])
        tests += [("power",label,replace(power,b=factor*power.b),factor)
                  for label,factor in [("half b",.5),("double b",2.),("training-selected b",scale)]]
        for name,policy,m,factor in tests:
            tr = integrate(m,TIME,L,V0)
            sensitivity.append(dict(drop=number,policy=policy,b_multiplier=factor,
                                    **asdict(m),**score(d,target,m,tr)))
    axes[0,0].set_title("Force since engagement")
    axes[0,1].set_title("Mass height above orifice")
    for a in axes[-1]:
        a.set_xlabel("Time (s)")
    for f, first, filename in [(fig,axes[0,0],"catalogue-histories"),
                                (loops,loop_axes.flat[0],"catalogue-first-loops")]:
        handles,labels = first.get_legend_handles_labels()
        f.legend(handles,labels,ncol=4,loc="outside upper center",frameon=False,fontsize=8)
        save(f,filename,png=True)
    write_rows(REPORT/"catalogue-defaults.csv",defaults_rows)
    write_rows(REPORT/"catalogue-fits.csv",results)
    write_rows(REPORT/"catalogue-sensitivity.csv",sensitivity)
    write_rows(REPORT/"catalogue-gauges.csv",gauges)


if __name__ == "__main__":
    main()
