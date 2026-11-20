"""Fit a single rope using only its three published ratings and fixed model defaults.

All strain variables are relative to the unstretched length. Coefficients passed
to the existing one-mass integrator refer to the active length in the test rig.
"""
from dataclasses import dataclass, replace

import numpy as np
from scipy.integrate import solve_ivp
from scipy.optimize import least_squares

from models import integrate_states, simulate, state_rate
from measurement import FALLING_MASS_KG, G


W = FALLING_MASS_KG*G/1000  # 80 kg test weight in kN
GAUGE_RATIO = 5/80
SETUP_LENGTH = 2.6          # 2.3 m strand plus 0.3 m fixed side, under nominal setup load
ARM = .3
RELEASE_HEIGHT = 2.3
STEP = .001
FIRST = np.arange(0., .451, STEP)
# These weights are practical input precisions, in kN and percentage points.
SCALES = np.array([.1, .01])  # elongation in fractional units throughout the fit


@dataclass(frozen=True)
class Ratings:
    peak: float             # kN, reported filtered peak
    dynamic: float          # fractional extension relative to 80 kg hanging length
    static: float           # fractional increase from 5 kg to 80 kg


@dataclass(frozen=True)
class Rig:
    # The tension reaching the active span through the bollard turns is unknown.
    setup_ratio: float = 0.  # nominal just-taut span, also test full transmission of 10 kg
    switch_multiple: float = 2.


@dataclass(frozen=True)
class Calibration:
    share: float            # fraction of the static rating allocated to the instant spring
    tau: float              # s, retardation time
    power: float
    speed_factor: float     # s, beta in strain-rate units
    instant: float          # instantaneous spring strain at W
    retarded: float         # equilibrium strain of the retarded element at W
    length: float           # m, relaxed active length in the test
    rig: Rig
    added_strain: float = 0.  # optional increase in retarded strain at W after an impact

    @property
    def params(self):
        return (W/(self.length*self.instant)**self.power, W/(self.length*self.retarded),
                self.tau, self.power, self.speed_factor/self.length)

    @property
    def speed(self):
        return np.sqrt(2*G*(RELEASE_HEIGHT+self.length-ARM))

    @property
    def hanging_length(self):
        return self.length*(1+self.instant+self.retarded)

    @property
    def static_rating(self):
        gauge_strain = self.instant*GAUGE_RATIO**(1/self.power)+self.retarded*GAUGE_RATIO
        return (1+self.instant+self.retarded)/(1+gauge_strain)-1

    def fall(self, times):
        """Switch once on first loading, keeping x, v and z continuous."""
        if self.added_strain == 0:
            return simulate(times, self.speed, self.params)
        k, _, tau, p, beta = self.params
        rhs = state_rate(self.params)

        def threshold(t, state):
            return k*max(state[0]-state[2], 0.)**p - self.rig.switch_multiple*W

        threshold.terminal = True
        threshold.direction = 1
        pre = solve_ivp(lambda t, y: rhs(y, t), (0., times[-1]), [0., self.speed, 0.],
                        events=threshold, dense_output=True, rtol=2e-9, atol=2e-10)
        if not pre.success:
            raise RuntimeError(pre.message)
        early = times <= pre.t[-1]
        state = np.empty((len(times), 3))
        state[early] = pre.sol(times[early]).T
        if not np.all(early):
            kr = W/(self.length*(self.retarded+self.added_strain))
            post_times = np.r_[pre.t[-1], times[~early]]
            state[~early] = integrate_states(post_times, pre.y[:, -1], (k, kr, tau, p, beta))[1:]
        x, _, z = state.T
        return x, k*np.maximum(x-z, 0.)**p


def material(s, share, tau, p, speed_factor=0., rig=Rig()):
    """Enforce the static rating analytically for any positive partition."""
    a = s*share/(1-(1+s)*GAUGE_RATIO**(1/p))
    b = s*(1-share)/(1-(1+s)*GAUGE_RATIO)
    length = SETUP_LENGTH/(1+a*rig.setup_ratio**(1/p)+b*rig.setup_ratio)
    return Calibration(share, tau, p, speed_factor, a, b, length, rig)


def peak_value(y):
    """Value at the vertex of the parabola through the largest grid sample and its neighbours."""
    i = np.argmax(y)
    if i == 0 or i == len(y)-1:
        raise ValueError("First arrest maximum outside time grid")
    left, middle, right = y[i-1:i+2]
    return middle - (right-left)**2/(8*(right-2*middle+left))


def predicted_ratings(c):
    # The rated quantities are first-arrest extrema. Shortening mobility is
    # invisible until after the bottom. Evaluate the common loading law here.
    x, f = replace(c, speed_factor=0.).fall(FIRST)
    bottom = np.argmax(x)
    return np.array([peak_value(f[:bottom+2]), (c.length+peak_value(x))/c.hanging_length-1])


def explicit_seed(ratings, p, speed_factor=0., tau=None, set_fraction=0., rig=Rig()):
    """Approximate extension and force by quarter sines up to their common maximum.

    The Kelvin element's response at the end of a quarter-sine load is analytic.
    Insert it into the dynamic elongation equation and solve for the static split.
    """
    s, d, ratio = ratings.static, ratings.dynamic, ratings.peak/W
    mid = material(s, .5, 1., p, rig=rig)
    target_x = (1+d)*mid.hanging_length-mid.length
    duration = np.pi*target_x/(2*mid.speed)
    tau = duration if tau is None else tau
    omega_tau = .5*np.pi*tau/duration
    response = (1+omega_tau*np.exp(-duration/tau))/(1+omega_tau**2)
    a = s/(1-(1+s)*GAUGE_RATIO**(1/p))
    b = s/(1-(1+s)*GAUGE_RATIO)
    # A common extra retarded strain for heavy falls contributes to the
    # dynamic terms only. The seed treats the switch as occurring at onset.
    extra = response*ratio*set_fraction*d
    instant_term = a*(ratio**(1/p)-1-d+extra)
    retarded_term = b*(response*ratio-1-d+extra)
    u = (d-extra-retarded_term)/(instant_term-retarded_term) if instant_term != retarded_term else .5
    seed = material(s, np.clip(u, .02, .98), tau, p, speed_factor, rig)
    return replace(seed, added_strain=set_fraction*d*seed.hanging_length/seed.length)


def fit_ratings(ratings, p, speed_factor=0., fixed_tau=None, set_fraction=0., initial_tau=None,
                rig=Rig()):
    """With fixed p, fit the static split and retardation time to the two dynamic ratings.
    Alternatively, supply tau and profile the exponent of the power-spring model.
    """
    seed = explicit_seed(ratings, p, speed_factor, fixed_tau or initial_tau, set_fraction, rig)
    target = np.array([ratings.peak, ratings.dynamic])

    def unpack(values):
        share, other = values
        tau, power = (np.exp(other), p) if fixed_tau is None else (fixed_tau, np.exp(other))
        c = material(ratings.static, share, tau, power, speed_factor, rig)
        return replace(c, added_strain=set_fraction*ratings.dynamic*c.hanging_length/c.length)

    evaluations = 0

    def residual(values):
        nonlocal evaluations
        evaluations += 1
        return (predicted_ratings(unpack(values))-target)/SCALES

    limits = (.01, 5.) if fixed_tau is None else (.65, 3.)
    lower, upper = [.005, np.log(limits[0])], [.995, np.log(limits[1])]
    starts = [(seed.share, seed.tau), (.2, .07), (.65, .55)] if fixed_tau is None else [
        (seed.share, p), (.25, 1.), (.75, 1.8)]
    best = None
    first_update = None

    def record_first_update(values):
        nonlocal first_update
        if first_update is None:
            first_update = unpack(values)

    for share, other in starts:
        result = least_squares(residual, [share, np.log(other)], bounds=(lower, upper),
                               diff_step=.0002, max_nfev=90, callback=record_first_update)
        if best is None or result.cost < best.cost:
            best = result
        if np.max(abs(result.fun)) < .001:
            break
    if not best.success:
        raise RuntimeError(best.message)
    return seed, first_update or seed, unpack(best.x), evaluations


def fit_single_rope(impact_kN, dynamic_percent, static_percent):
    """Use the three catalogue fields with the saved four-rope population defaults."""
    import csv
    from pathlib import Path

    if not all(np.isfinite([impact_kN, dynamic_percent, static_percent])):
        raise ValueError("Ratings must be finite")
    if impact_kN <= W or not (0 < dynamic_percent <= 40 and 0 < static_percent <= 10):
        raise ValueError("Expected single-rope ratings in kN and percent (dynamic up to 40, static up to 10)")
    with Path(__file__).with_name("rating-defaults.csv").open(newline="") as file:
        group = next(row for row in csv.DictReader(file) if row["held_out"] == "none")
    r = Ratings(impact_kN, dynamic_percent/100, static_percent/100)
    _, _, c, _ = fit_ratings(r, float(group["rebound_p"]), set_fraction=float(group["set_fraction"]),
                             initial_tau=float(group["rebound_tau"]))
    b = max(0., float(group["b_slope"])*c.tau+float(group["b_intercept"]))
    return replace(c, speed_factor=b)


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=fit_single_rope.__doc__)
    parser.add_argument("impact_kN", type=float)
    parser.add_argument("dynamic_percent", type=float)
    parser.add_argument("static_percent", type=float)
    args = parser.parse_args()
    c = fit_single_rope(**vars(args))
    force, dynamic = predicted_ratings(c)
    print(f"Strain law: p={c.power:g}, K={W/c.instant**c.power:.5g} kN, "
          f"Kr(pre)={W/c.retarded:.5g} kN, Kr(post)={W/(c.retarded+c.added_strain):.5g} kN, "
          f"tau={c.tau:.5g} s, b={c.speed_factor:.5g} s")
    print(f"Catalogue replay: {force:.4f} kN, {100*dynamic:.3f}% dynamic, {100*c.static_rating:.3f}% static")
