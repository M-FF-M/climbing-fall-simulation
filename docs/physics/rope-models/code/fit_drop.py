"""Fit each IFT specimen to its static rating and early dynamic measurements."""
import csv
from dataclasses import asdict
from pathlib import Path
import sys

import numpy as np
from scipy.optimize import least_squares, nnls
from scipy.signal import lfilter

from materials import Material, NAMES, WEIGHT, from_static, integrate

REPORT = Path(__file__).resolve().parents[1]
ROOT = REPORT.parents[2]
SPECIMENS = (1, 2, 3, 4)
sys.path.insert(0, str(ROOT / "measurements/drop_fit"))
from measurement import MEASUREMENTS, read_drop
from analyse import first_pulse_end


def specimen(number=4):
    path, = MEASUREMENTS.glob(f"{number}_Report_*.csv")
    return read_drop(path)


def result_directory(number):
    # Keep the original drop-4 tables alongside the main report.
    return REPORT if number == 4 else REPORT / f"drop-{number}"


def write_rows(path, rows):
    with path.open("w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def fits(number=4):
    with (result_directory(number) / "fits.csv").open(newline="", encoding="utf-8") as f:
        return {r["name"]: Material(r["name"], **{
            k: float(r[k]) for k in ("k", "k2", "tau", "p", "b", "ratio", "c")}) for r in csv.DictReader(f)}


def duffing_history_materials(number):
    """Load the first-excursion Duffing materials used in the history overlays."""
    keys = {"measured loading": "duffing_loading", "trajectory only": "duffing_free"}
    with (REPORT / "duffing-history.csv").open(newline="", encoding="utf-8") as f:
        return {keys[r["fit"]]: Material("duffing",
                                         float(r["K1_kN"]), float(r["K3_kN"]), c=float(r["c_kNs"])) for r in csv.DictReader(f)
                if int(r["drop"]) == number and r["fit"] in keys}


def setup(name):
    if name == "sls":
        return [.1, .005], [500, 15], [[30, .1], [70, .5], [12, .03]]
    if name == "duffing":
        return [.0001, .01], [.98, 100], [[.02, 2], [.4, 8], [.8, 1]]
    if name == "plain":
        return [.005, .01], [.995, 15], [[.3, .15], [.7, 1], [.9, 3]]
    return ([.005, .01, .005, .005], [.995, 15, .995, 60],
            [[.40, .9, .12, 1.5], [.70, 2., .20, 6.], [.25, .35, .50, .2]])


def linear_network(name, values):
    """Same relaxation modulus in either topology until the tensile gate opens."""
    ke, km, tm = values
    if name == "sls":
        return Material(name, ke, km, tm)
    fast = ke+km
    return Material(name, fast, ke*fast/km, tm*fast/ke)


def loading_seed(drop):
    """Estimate the linear relaxation modulus on the first measured descent.

    Under a piecewise-linear strain ramp the Maxwell spring strain obeys an
    exact exponential recurrence. At fixed relaxation time the two stiffnesses
    enter the loading tension linearly. This seed uses no displacement derivatives.
    """
    dt = .005
    times = np.arange(0., drop.height_time[drop.bottom]-drop.onset, dt)
    e = (drop.taut_height-np.interp(times+drop.onset, drop.height_time, drop.height))/(.3-drop.taut_height)
    force = np.interp(times+drop.onset, drop.time, drop.force)
    best = None
    for tm in np.geomspace(.005, 3., 40):
        memory = lfilter([-(tm/dt)*np.expm1(-dt/tm)], [1., -np.exp(-dt/tm)], np.diff(e, prepend=0.))
        (ke, km), norm = nnls(np.column_stack((e, memory)), force)
        if best is None or norm < best[0]:
            best = (norm, [ke, km, tm])
    return best[1]


def early_residual(drop, stop=None):
    """Force and height residuals from engagement through the chosen apex.

    Each channel contributes only within its own recording. On drops 2 and
    3 the force recorder ends before the second rebound reaches its apex.
    """
    if stop is None:
        stop = drop.height_time[drop.apex] - drop.onset
    tf = np.arange(0., stop, .005)
    tf = tf[tf <= drop.time[-1]-drop.onset]
    th = drop.height_time - drop.onset
    mask = (th >= 0) & (th <= stop)
    th = th[mask]
    f_data = np.interp(drop.onset+tf, drop.time, drop.force)
    x_data = drop.taut_height-drop.height[mask]
    ts, ix = np.unique(np.r_[tf, th], return_inverse=True)
    fi, hi = np.split(ix, [len(tf)])
    length = .3-drop.taut_height
    def residual(mat):
        tr = integrate(mat, ts, length, drop.incident_speed)
        return np.r_[(tr.force[fi]-f_data)/(.25*np.sqrt(len(tf))),
                     (length*tr.strain[hi]-x_data)/(.025*np.sqrt(len(th)))]

    return residual


def linear_loop_residual(drop, stop=None, dt=.001):
    """Force on the measured elongation path, independently of mass integration.

    Equalize the two directions of travel so rapid loading also contributes
    on ropes with long rebounds. Use only observed, appreciably tensile forces
    here. The ordinary replay objective still includes every force and height.
    """
    stop = drop.height_time[drop.apex]-drop.onset if stop is None else stop
    t = np.arange(0., min(stop, drop.time[-1]-drop.onset), dt)
    e = (drop.taut_height-np.interp(t+drop.onset, drop.height_time, drop.height))/(.3-drop.taut_height)
    f = np.interp(t+drop.onset, drop.time, drop.force)
    de = np.diff(e, prepend=0.)
    branches = [(f >= .1) & direction for direction in (de >= 0., de < 0.)]
    middle = (e[1:]+e[:-1])/2

    def residual(m):
        if m.name == "sls":
            memory = lfilter([-m.tau/dt*np.expm1(-dt/m.tau)], [1., -np.exp(-dt/m.tau)], de)
            force = m.k*e+m.k2*memory
        else:
            # Implicit midpoint for z on a ramp. The tension gate selects the
            # larger of its slack and taut solutions at the midpoint.
            h = dt/(2*m.tau)
            slack, taut = 1/(1+h), 1/(1+h*(1+m.k/m.k2))
            forcing = h*m.k/m.k2*middle
            z = np.zeros_like(e)
            for i, load in enumerate(forcing):
                prev = z[i]
                z[i+1] = 2*max(prev*slack, (prev+load)*taut)-prev
            force = m.k*np.maximum(e-z, 0.)
        return [(force[b]-f[b])/np.sqrt(np.count_nonzero(b)) for b in branches]
    return residual


def linear_fit_residual(drop, stop, replay):
    loop = linear_loop_residual(drop, stop)
    static = drop.diagnostics["reported_static_elongation_percent"]/100
    def residual(m):
        loading, unloading = loop(m)
        ke = m.k if m.name=="sls" else m.k*m.k2/(m.k+m.k2)
        predicted_static = WEIGHT*(1-5/80)/(ke+WEIGHT*5/80)
        return np.r_[replay(m), loading/.25, unloading/.25, (predicted_static-static)/.02]
    return residual


def fit(drop, name, stop=None, warm_start=None, fixed_static=False):
    static = drop.diagnostics["reported_static_elongation_percent"]/100
    evaluate = early_residual(drop, stop)

    if name in ("sls", "plain") and not fixed_static:
        low, high = [.01, .01, .002], [300., 1000., 15.]
        starts = [np.clip(loading_seed(drop), low, high), [3., 20., .1],
                  [10., 50., .03], [.3, 25., .3], [18., 5., .7]]
        def candidate(x):
            return linear_network(name, np.exp(x))
        augmented = linear_fit_residual(drop, stop, evaluate)
        def residual(x):
            return augmented(candidate(x))
    else:
        low, high, starts = setup(name)
        def candidate(x):
            return from_static(name, x, static)
        def residual(x):
            return evaluate(candidate(x))
    if warm_start is not None:
        starts = [np.clip(warm_start, low, high), *starts]
    trials = [least_squares(residual, np.log(start), bounds=(np.log(low), np.log(high)),
                            diff_step=.0002, max_nfev=160) for start in starts]
    best = min((r for r in trials if r.success), key=lambda r: r.cost)
    mat = candidate(best.x)
    print(f"Drop {drop.name}, {name}: objectives", [float(round(2*r.cost, 5)) for r in trials], flush=True)
    replay = evaluate(mat)
    return {**asdict(mat), "objective": replay@replay, "fitting_loss": 2*best.cost,
            "trial_parameters": " ".join(f"{n:.12g}" for n in np.exp(best.x)),
            "start_objectives": " ".join(f"{2*r.cost:.7g}" for r in trials)}


def compare_free_loops(drop, materials):
    """Evaluate the plotted free-fall curves at common physical extensions.

    Compare branches separately. Both calibrations get the same 100 midpoint
    queries on the range reached by all three paths. Peak and turning-point
    errors in scores.csv additionally evaluate the parts outside that overlap.
    """
    length = .3-drop.taut_height
    th = drop.height_time-drop.onset
    t = np.arange(0., th[drop.apex]+1., .0005)
    obs_x = drop.taut_height-np.interp(t, th, drop.height)
    obs_f = np.interp(t+drop.onset, drop.time, drop.force)
    paths = [(obs_x, obs_f, *np.searchsorted(t, th[[drop.bottom,drop.apex]]))]
    for m in materials:
        tr = integrate(m, t, length, drop.incident_speed)
        turns = np.flatnonzero(np.diff(np.signbit(tr.rate)))+1
        paths.append((length*tr.strain, tr.force, *turns[:2]))
    scores = [dict() for m in materials]
    for branch in ("loading", "unloading"):
        curves = []
        for x, force, bottom, apex in paths:
            part = slice(0,bottom+1) if branch=="loading" else slice(bottom,apex+1)
            # At the camera's millimetre resolution, a plateau can contain
            # multiple force samples. Average their tensions at that position.
            levels, groups, counts = np.unique(x[part],return_inverse=True,return_counts=True)
            curves.append((levels,np.bincount(groups,weights=force[part])/counts))
        # The figures display any travel above engagement at zero elongation.
        # Compare actual force-versus-extension branches on the positive axis.
        low = max(0., *(x[0] for x,f in curves))
        high = min(x[-1] for x,f in curves)
        assert high > low
        grid = low+(np.arange(100)+.5)*(high-low)/100
        measured, *predicted = [np.interp(grid,x,f) for x,f in curves]
        for row, f in zip(scores,predicted):
            row[branch+"_from_m"], row[branch+"_to_m"] = low, high
            row["replay_loop_"+branch+"_rms_kN"] = np.sqrt(np.mean((f-measured)**2))
    return scores


def fit_specimen(number):
    drop = specimen(number)
    directory = result_directory(number)
    directory.mkdir(exist_ok=True)
    rows = [fit(drop, name) for name in NAMES]
    write_rows(directory / "fits.csv", rows)
    checks = []
    for row in rows:
        if row["name"] not in ("sls", "plain"):
            continue
        previous = fit(drop,row["name"],fixed_static=True)
        materials = [Material(**{k:r[k] for k in Material.__dataclass_fields__}) for r in (previous,row)]
        geometric = compare_free_loops(drop, materials)
        for policy, result, m, comparison in zip(("fixed static","loop and replay"), (previous,row), materials, geometric):
            branches = linear_loop_residual(drop)(m)
            fine = linear_loop_residual(drop,dt=.0005)(m)
            ke = m.k if m.name=="sls" else m.k*m.k2/(m.k+m.k2)
            checks.append(dict(drop=number,name=m.name,policy=policy,replay_objective=result["objective"],
                               loading_rms_kN=np.linalg.norm(branches[0]),unloading_rms_kN=np.linalg.norm(branches[1]),
                               fine_loading_rms_kN=np.linalg.norm(fine[0]),fine_unloading_rms_kN=np.linalg.norm(fine[1]),
                               static_pct=100*WEIGHT*(1-5/80)/(ke+WEIGHT*5/80), **comparison))
    return checks


if __name__ == "__main__":
    from concurrent.futures import ProcessPoolExecutor
    with ProcessPoolExecutor(max_workers=4) as pool:
        checks = list(pool.map(fit_specimen, SPECIMENS))
    write_rows(REPORT / "linear-fit-check.csv", [row for group in checks for row in group])
