"""Evaluate alternate powers against held-out histories and the unmeasured Boa.

No measured force or position sample enters a target's fit. Follow the
handbook scoring windows and reconstruct the training sets every time.
"""
from io import StringIO
import subprocess
import sys
import numpy as np

from reference import BIN, ROOT, CASES, MEASUREMENTS, build, fit, record, write

sys.path.insert(0, str(ROOT / "docs/physics/plots"))
from held_out_fits import (ARM, L, TIME, Material, read_drop, report_rows, two_catch_defaults,
                           verify)
from held_out_scores import REPORT_SCORES, ScoringTrace, catalogue, score, equilibrium, WEIGHT
from recovery_comparison import tail_amplitude

TEST_POWERS = (1, 1.10, 1.25, 1.40, 1.50, 1.60)


def replay(row, step=50):
    """Return displacement histories in the original report's convention."""
    coefficients = [row[k] for k in ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s")]
    args = [BIN / "single_mass_drop", "--step-us", str(step), "--duration-ms",
            str(round(1000 * TIME[-1])), "--sample-us", "1000", "--material", *map(str, coefficients)]
    output = subprocess.check_output(args, cwd=ROOT, text=True)
    data = np.genfromtxt(StringIO(output), delimiter=",", names=True)
    np.testing.assert_allclose(data["time_s"], TIME, rtol=0, atol=1e-9)
    np.testing.assert_allclose(data["height_m"], ARM - L * (1 + data["strain"]), rtol=0, atol=3e-12)
    return data


def describe(row, step=50):
    """Use velocity sign changes to separate a model's own catches."""
    data = replay(row, step)
    speed = -data["velocity_m_s"]
    height, force = data["height_m"], data["tension_n"] / 1000
    bottom, apex, second = (np.flatnonzero(np.diff(np.signbit(speed))) + 1)[:3]
    m = Material("power", k=row["K_N"] / 1000, k2=row["Kr0_N"] / 1000, p=row["p"],
                 tau=row["tau_s"], b=row["b_s"], ratio=row["Kr1_N"] / row["Kr0_N"])
    trace = ScoringTrace(data["strain"], speed / L, force)
    stats = dict(H0_m=L * (1 + equilibrium(m, WEIGHT)) - ARM, Hmax_m=-height[bottom],
                 apex_depth_m=-height[apex], rise_m=height[apex] - height[bottom],
                 apex_s=TIME[apex], second_kN=max(force[apex:second+1]),
                 oscillation_cm=100 * tail_amplitude(TIME, height),
                 equilibrium_depth_m=L * (1 + equilibrium(m, WEIGHT, True)) - ARM)
    return stats, m, trace


def folds():
    records = [(p, read_drop(p)) for p in sorted(MEASUREMENTS.glob("*_Report_*.csv"))]
    priors = report_rows("catalogue-defaults.csv", "law", "held_out")
    for path, drop in records:
        training = [(p, other) for p, other in records if p != path]
        prior = two_catch_defaults(training)[0]["power"]
        verify(prior, priors[drop.name], f"held-out drop {drop.name}")
        inputs = tuple(drop.diagnostics[k] for k in ("reported_peak_kN",
                       "reported_dynamic_elongation_percent", "reported_static_elongation_percent"))
        yield drop, catalogue(path), inputs, (prior.set_fraction, prior.tau_seed,
                                              prior.b_slope, prior.b_intercept)


def evaluate(drop, target, result, step=50):
    _, m, trace = describe(result, step)
    metrics = score(drop, target, m, trace)
    return {k: metrics[k] for k in REPORT_SCORES}


if __name__ == "__main__":
    build()
    boa = []
    for p in TEST_POWERS:
        result, _ = fit(CASES["boa"], p)
        boa.append(dict(**result, **describe(result)[0]))
    write("boa-replays.csv", boa)
    held, checks = [], []
    for drop, target, inputs, defaults in folds():
        for p in TEST_POWERS:
            result, _ = fit(inputs, p, defaults=defaults)
            held.append(dict(**record(drop.name, inputs, result), **evaluate(drop, target, result)))
            # Perturb one training rule at a time and refit the three ratings.
            # These are sensitivity tests, never eligible production candidates.
            if p in (1.10, 1.25, 1.40, 1.50):
                rho, seed, slope, intercept = defaults
                for rule, altered in (("half_set", (rho / 2, seed, slope, intercept)),
                                      ("no_shortening", (rho, seed, 0, 0))):
                    alt, _ = fit(inputs, p, defaults=altered)
                    checks.append(dict(case=drop.name, rule=rule, **alt, **evaluate(drop, target, alt)))
        print("held out", drop.name, flush=True)
    write("held-out.csv", held)
    write("transfer.csv", checks)
