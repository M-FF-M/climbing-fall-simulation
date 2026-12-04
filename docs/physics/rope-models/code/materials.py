"""Comparison laws in strain units. Force is kN throughout the offline analysis."""
from dataclasses import dataclass

import numpy as np
from scipy.integrate import solve_ivp
from scipy.optimize import brentq

G = 9.80665
MASS = 80.0
WEIGHT = MASS * G / 1000
THRESHOLD = 2 * WEIGHT
NAMES = ("sls", "plain", "linear", "power", "duffing")
LABEL = dict(sls="Signed SLS", plain="Plain series", linear="Linear + recovery",
             power="Rust power law", duffing="Duffing",
             duffing_free="Duffing", duffing_loading="Duffing (loading fit)",
             duffing_bidirectional="Duffing (two-way)")


@dataclass(frozen=True)
class Material:
    name: str
    k: float         # kN: equilibrium spring (SLS), fast spring (series), linear term (Duffing)
    k2: float        # kN: Maxwell spring, initial retarded spring, or cubic term respectively
    tau: float = 0.  # s: Maxwell relaxation or free retardation recovery
    p: float = 1.
    b: float = 0.    # s: coefficient multiplying the negative strain rate
    ratio: float = 1.  # softened / initial retarded stiffness
    c: float = 0.    # kN s: Duffing shortening dashpot, in strain units

    def response(self, e, rate, z, soft):
        """Return force (kN), internal strain rate (1/s), stored energy per
        unloaded metre (kJ/m) and irreversible power per metre (kW/m).
        Accept scalars in the integrator or arrays when reporting results.
        """
        if self.name == "sls":
            arm = self.k2 * (e-z)
            dz = (e-z) / self.tau
            return self.k*e + arm, dz, .5*(self.k*e**2 + self.k2*(e-z)**2), arm*dz
        if self.name in ("duffing", "duffing_bidirectional"):
            a = np.maximum(e, 0.)
            spring = self.k*a + self.k2*a**3
            # The one-way viscous force is capped at the elastic tension. This
            # unilateral extension of the paper's oscillator permits free flight.
            active_rate = np.minimum(rate, 0.)
            if self.name == "duffing_bidirectional":
                # Appendix E comparison. When slack, the dashpot is disengaged.
                active_rate = np.where(e >= 0., rate, 0.)
            viscous = np.maximum(self.c*active_rate, -spring)
            return spring + viscous, 0., self.k*a*a/2 + self.k2*a**4/4, viscous*rate
        a = np.maximum(e-z, 0.)
        tension = self.k * a**self.p
        kr = np.where(soft, self.ratio*self.k2, self.k2) if np.ndim(soft) else (
            self.ratio*self.k2 if soft else self.k2)
        mobility = 1 + self.b*np.maximum(-rate, 0.)*(e > z)
        dz = mobility/self.tau * (tension/kr-z)
        energy = tension*a/(self.p+1) + kr*z*z/2
        return tension, dz, energy, (tension-kr*z)*dz


def duffing_at_static(s, share, viscosity):
    """share is the cubic force fraction at 80 kg, including the pure-spring endpoints."""
    q = 5/80
    y = brentq(lambda y: (1-share)*y + share*y**3 - q, 0, 1)
    heavy = s/(1-(1+s)*y)
    return Material("duffing", (1-share)*WEIGHT/heavy, share*WEIGHT/heavy**3, c=viscosity)


def from_static(name, trial, s):
    """Every candidate matches (L80/L5)-1 = s exactly on its initial branch.
    The optimizer works in the natural logs of the positive trial variables.
    """
    a = np.exp(trial)
    q = 5/80
    if name == "sls":
        km, tau = a
        return Material(name, WEIGHT*(1-(1+s)*q)/s, km, tau)
    if name == "duffing":
        share, c = a
        return duffing_at_static(s, share, c)
    share, tau = a[:2]
    ratio, b = a[2:] if len(a) == 4 else (1., 0.)
    p = 1.25 if name == "power" else 1.
    instant = s*share/(1-(1+s)*q**(1/p))
    slow = s*(1-share)/(1-(1+s)*q)
    return Material(name, WEIGHT/instant**p, WEIGHT/slow, tau, p, b, ratio)


@dataclass
class Trace:
    strain: np.ndarray
    rate: np.ndarray
    z: np.ndarray
    force: np.ndarray
    energy: np.ndarray       # kJ, whole span
    viscous_power: np.ndarray  # kW, whole span
    switch_time: float | None
    switch_loss: float       # kJ


def integrate(material, times, length, velocity, ramps=None):
    """Free drop from engagement, or piecewise-linear prescribed extension.
    A ramp is (end time, end strain). Stop at the first rising threshold event
    and restart at the identical state. Integrate each imposed ramp separately
    to keep its velocity discontinuities out of the continuous ODE solve.
    """
    pieces = ramps if ramps is not None else [(times[-1], None)]
    state = [0., velocity, 0.]  # extension (m), speed (m/s), internal strain
    start = start_e = 0.
    switch_time = None
    switch_loss = 0.
    e, rate, z = np.empty((3, len(times)))
    for stop, end_e in pieces:
        imposed = end_e is not None
        slope = (end_e-start_e)/(stop-start) if imposed else 0.

        def kinematics(t, y):
            if imposed:
                return start_e + (t-start)*slope, slope
            return y[0]/length, y[1]/length

        def rhs(t, y):
            strain, speed = kinematics(t, y)
            force, dz, _, _ = material.response(strain, speed, y[2], switch_time is not None)
            if imposed:
                return 0., 0., dz
            return y[1], G-1000*force/MASS, dz

        def threshold(t, y):
            strain, _ = kinematics(t, y)
            return material.k * max(strain-y[2], 0.)**material.p - THRESHOLD

        threshold.terminal = True
        threshold.direction = 1
        cursor = start
        while cursor < stop:
            watch = material.ratio < 1 and switch_time is None
            sol = solve_ivp(rhs, (cursor, stop), state, method="LSODA", events=threshold if watch else None,
                            dense_output=True, rtol=2e-8, atol=2e-10)
            if not sol.success:
                raise RuntimeError(sol.message)
            end = sol.t[-1]
            take = (times >= cursor) & (times <= end)
            if np.any(take):
                y = sol.sol(times[take])
                e[take], rate[take] = kinematics(times[take], y)
                z[take] = y[2]
            state = sol.y[:, -1]
            if watch and sol.t_events[0].size:
                switch_time = end
                switch_loss = .5*length*material.k2*(1-material.ratio)*state[2]**2
            cursor = end
        start, start_e = stop, end_e
    soft = times >= switch_time if switch_time is not None else False
    f, _, u, diss = material.response(e, rate, z, soft)
    return Trace(e, rate, z, f, length*u, length*diss, switch_time, switch_loss)
