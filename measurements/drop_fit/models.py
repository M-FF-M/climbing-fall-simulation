"""Single-mass drop models in metres, seconds and kN. The solver advances the
mass from engagement without reading measured heights or forces during the fall.
"""

import numpy as np
from scipy.integrate import odeint
from scipy.optimize import least_squares

from measurement import FALLING_MASS_KG, G


def state_rate(params):
    """Build the rate function for displacement, velocity and retarded extension.

    The instantaneous spring stretches by x-z. A second spring and dashpot
    in parallel carry the same tension and stretch by z. The slack spring
    transmits zero force and the retarded extension then recovers freely.
    The beta term allows the retarded element to rearrange faster while a
    taut rope is shortening. Its mobility stays positive, so the dashpot
    always dissipates energy. Setting beta=0 and p=1 gives the linear solid.
    """
    k, k_ret, tau, p, beta = params

    def rhs(state, _time):
        x, v, z = state
        tension = k * max(x-z, 0.)**p
        mobility = 1 + beta*max(-v, 0.) if tension > 0 else 1.
        return v, G - 1000*tension/FALLING_MASS_KG, mobility*(tension/k_ret-z)/tau

    return rhs


def integrate_states(t, initial, params):
    return odeint(state_rate(params), initial, t, rtol=2e-9, atol=2e-10, mxstep=2000)


def simulate(t, speed, params):
    """Return downward travel from engagement and tension on the requested grid."""
    k, _, _, p, _ = params
    state = integrate_states(t, [0., speed, 0.], params)
    x, _, z = state.T
    return x, k * np.maximum(x-z, 0.)**p


def fit_model(drop, family, shared_power=None):
    """Weight force and height histories equally after scaling each in its
    own units. Using native height frames avoids giving interpolants weight.
    """
    end = drop.height_time[drop.apex]
    th = drop.height_time
    mask = (th >= drop.onset) & (th <= end)
    th = th[mask] - drop.onset
    x_obs = drop.taut_height - drop.height[mask]
    tf = np.arange(0., min(end, drop.time[-1])-drop.onset, .005)
    f_obs = np.interp(tf+drop.onset, drop.time, drop.force)
    grid, indices = np.unique(np.r_[tf, th], return_inverse=True)
    i_force, i_height = np.split(indices, [len(tf)])

    # In hanging equilibrium W = k*e**p = k_ret*z. The terminal height
    # fixes e+z, leaving only the partition between the springs to fit.
    weight = FALLING_MASS_KG*G/1000
    settled = drop.taut_height - drop.diagnostics["settled_height_m"]

    def coefficients(log_values):
        values = np.exp(log_values)
        odds, tau = values[:2]
        e = settled*odds/(1+odds)
        p = values[2] if family == "power" else shared_power if family == "rebound" else 1.
        beta = values[2] if family == "rebound" else 0.
        return weight/e**p, weight/(settled-e), tau, p, beta

    def residual(par):
        params = coefficients(par)
        x, f = simulate(grid, drop.incident_speed, params)
        return np.r_[(f[i_force]-f_obs)/(.25*np.sqrt(len(tf))),
                     (x[i_height]-x_obs)/(.025*np.sqrt(len(th)))]

    low, high = [.001, .01], [100., 30.]
    starts = [[.4, 1.], [.15, 2.]]
    if family != "linear":
        low.append(.6 if family == "power" else .005)
        high.append(4. if family == "power" else 40.)
        for start, value in zip(starts, (1.5, 2.5)):
            start.append(value)
    fits = [least_squares(residual, np.log(start), diff_step=.0005,
                          bounds=(np.log(low), np.log(high))) for start in starts]
    best = min(fits, key=lambda fit: fit.cost)
    if not best.success:
        raise RuntimeError(best.message)
    return coefficients(best.x), 2*best.cost


def fit_whole_record(drop, first_params, pulse_end):
    """Refine the same rebound law using all available force and height data.

    The first arrest and later motion each contribute one RMS error per
    channel. Include both peak forces explicitly so that quiet sections
    cannot mask a missed peak. The recording itself now constrains k_ret.
    """
    tf = np.arange(0., drop.time[-1]-drop.onset, .005)
    th = drop.height_time[drop.height_time >= drop.onset]-drop.onset
    t, ix = np.unique(np.r_[tf, th], return_inverse=True)
    fi, hi = np.split(ix, [len(tf)])
    f_obs = np.interp(tf+drop.onset, drop.time, drop.force)
    x_obs = drop.taut_height - drop.height[drop.height_time >= drop.onset]
    primary_force = tf <= pulse_end-drop.onset
    primary_height = th <= drop.height_time[drop.apex]-drop.onset
    next_peak = abs(tf-(drop.height_time[drop.second_bottom]-drop.onset)) <= .18
    _, _, _, p, _ = first_params

    def residual(log_params):
        k, k_ret, tau, beta = np.exp(log_params)
        x, f = simulate(t, drop.incident_speed, (k, k_ret, tau, p, beta))
        f, x = f[fi], x[hi]
        errors = []
        for delta, early, scale in ((f-f_obs, primary_force, .25), (x-x_obs, primary_height, .025)):
            for part in (early, ~early):
                errors.append(delta[part]/(scale*np.sqrt(part.sum())))
        errors.append(np.array([(max(f[part])-max(f_obs[part]))/.25
                                for part in (primary_force, next_peak)]))
        return np.concatenate(errors)

    k, k_ret, tau, _, beta = first_params
    starts = [[k, k_ret, tau, beta], [k, k_ret, 1.5, 1.]]
    fits = [least_squares(residual, np.log(start), diff_step=.0005,
                          bounds=(np.log([.1, .03, .01, .005]), np.log([200., 50., 30., 40.])))
            for start in starts]
    best = min(fits, key=lambda fit: fit.cost)
    if not best.success:
        raise RuntimeError(best.message)
    k, k_ret, tau, beta = np.exp(best.x)
    return k, k_ret, tau, p, beta
