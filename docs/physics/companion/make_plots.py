"""Rebuild the companion's original vector figures and numerical examples.

Run with python -B from anywhere. Only this directory receives figure files.
The remaining plots are included directly from the handbook's TikZ sources.
"""
import csv
from pathlib import Path
import sys

import numpy as np
from scipy.integrate import solve_ivp

HERE = Path(__file__).resolve().parent
HANDBOOK = HERE.parent / "plots"
OUT = HERE / "plots"
sys.path.insert(0, str(HANDBOOK))
from drop_rig import rust_drop
from latexplot import LatexPlot


# The specimen's time histories were withheld from the ratings fit. Keep
# this one calibration for the spring, relaxation, gauge and drop examples.
with (HANDBOOK / "held-out-fits.csv").open(newline="", encoding="utf-8") as file:
    row = next(r for r in csv.DictReader(file)
               if (r["drop"], r["solver"], r["step_us"]) == ("2", "Rust", "50"))
K, p, k0, k1, tau, b = [float(row[k]) for k in ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s")]
L = 2.60
W = 80 * 9.80665


def line(fig, x, y, second=False):
    fig.plot(x, y, color="tumOrange" if second else "sectionblue",
             linewidth=1.2, linestyle="--" if second else "-", pathtolerance=0.003)


def save(fig, name, xlabel, ylabel, xlim, ylim, xticks, yticks, width=6, height=3.45):
    fig.xlabel(xlabel)
    fig.ylabel(ylabel)
    fig.xlim(*xlim)
    fig.ylim(*ylim)
    fig.tex_xticks(xticks)
    fig.tex_yticks(yticks)
    fig.tex_axes_at_lower_bounds()
    fig.tex_width(width)
    fig.tex_height(height)
    fig.tex_code_length(1)
    tex = fig.show_tex(print_result=False)
    (OUT / f"{name}.tex").write_text(tex.rstrip() + "\n", encoding="utf-8", newline="\n")


def spring_and_gauge():
    e = np.linspace(0, .30, 301)
    f = LatexPlot()
    for z in [0, .05]:
        line(f, e*100, K * np.maximum(e-z, 0)**p / 1000, second=z > 0)
    save(f, "fast-spring", r"Strain (\%)", "Tension (kN)", (0, 30), (0, 6.5),
         [5, 10, 15, 20, 25, 30], [2, 4, 6], width=8.5, height=3.65)

    load = np.linspace(0, 1.4*W, 301)
    gauge = LatexPlot()
    for stiffness in [k0, k1]:
        def equilibrium(F):
            return (F/K)**(1/p) + F/stiffness

        line(gauge, load/1000, 100*equilibrium(load), second=stiffness == k1)
        gauge.scatter([W/1000], [100*equilibrium(W)], color="black", tex_markersize=4)
        print(f"Kr={stiffness:.3f} N, strains at 5 and 80 kg: "
              f"{equilibrium(W/16):.8f}, {equilibrium(W):.8f}")
    save(gauge, "equilibrium", "Load (kN)", r"Equilibrium strain (\%)", (0, 1.1), (0, 32),
         [.2, .4, .6, .8, 1], [10, 20, 30], width=8.5)


def hold_test():
    """Prescribe strain on a previously softened, recovered specimen.

    The instantaneous jump leaves z continuous. Thereafter integrate only
    the one material equation, restarting at each change of loading rate.
    """
    series = []
    initial = 0.0
    for start, stop, left, right in [(0, .6, .2, .2), (.6, .9, .2, .04), (.9, 5, .04, .04)]:
        rate = (right-left)/(stop-start)

        def rhs(time, state):
            z = state[0]
            strain = left + rate*(time-start)
            if strain <= z:
                return [-z/tau]
            tension = K*(strain-z)**p
            return [(1 + b*max(-rate, 0)) * (tension/k1-z)/tau]

        t = np.linspace(start, stop, round((stop-start)*1000)+1)
        solution = solve_ivp(rhs, (start, stop), [initial], t_eval=t, method="DOP853",
                             rtol=1e-10, atol=1e-12)
        assert solution.success
        z = solution.y[0]
        initial = z[-1]
        e = left + rate*(t-start)
        series.append(np.vstack([t, e, z])[:, int(start > 0):])
    t, e, z = np.hstack(series)
    tension = K*np.maximum(e-z, 0)**p
    crossing = .9 + tau*np.log(z[900]/.04)
    assert 3.42 < crossing < 3.44
    print(f"Hold: T at 0 and 0.6 s = {tension[0]:.3f}, {tension[600]:.3f} N, "
          f"z at 0.9 s = {z[900]:.6f}, re-engagement at {crossing:.5f} s")
    strains, force = LatexPlot(), LatexPlot()
    line(strains, t, e*100)
    line(strains, t, z*100, True)
    strains.scatter([crossing], [4], color="black", tex_markersize=4)
    line(force, t, tension/1000)
    save(strains, "hold-strain", "Time (s)", r"Strain (\%)", (0, 5), (0, 22),
         [1, 2, 3, 4, 5], [4, 8, 12, 16, 20])
    save(force, "hold-force", "Time (s)", "Tension (kN)", (0, 5), (0, 4),
         [1, 2, 3, 4, 5], [1, 2, 3, 4])
    # The return of tension occupies only 2.5% of the full force axis.
    # Draw those last two seconds again in newtons, with the same clock.
    late = t >= 3
    recovered = LatexPlot()
    line(recovered, t[late], tension[late])
    recovered.scatter([crossing], [0], color="black", tex_markersize=4)
    save(recovered, "hold-return", "Time (s)", "Tension (N)", (3, 5), (0, 110),
         [3, 3.5, 4, 4.5, 5], [25, 50, 75, 100], width=5, height=3)
    print(f"Tension after 5 s: {tension[-1]:.3f} N")


def catch():
    # The existing 1D example starts at first engagement. Use each accepted
    # 50 microsecond sample for integrals, one sample per ms for most paths.
    loop, time, height = LatexPlot(), LatexPlot(), LatexPlot()
    for control, speed in enumerate([b, 0.0]):
        tr = rust_drop(50, 1650, (K, p, k0, k1, tau, speed), sample_us=50)
        t, x, T = tr["time_s"], L*tr["strain"], tr["tension_n"]
        peak, bottom = T.argmax(), x.argmax()
        apex = bottom + x[bottom:].argmin()
        assert peak < bottom < apex
        work_in = np.trapezoid(T[:bottom+1], x[:bottom+1])
        returned = -np.trapezoid(T[bottom:apex+1], x[bottom:apex+1])
        # Both turning points have zero speed, so the areas under T(x)
        # should match the gravitational work from release and to the apex.
        assert abs(W*(4.60+x[bottom])-work_in) < 2.0
        assert abs(W*(x[bottom]-x[apex])-returned) < 2.0
        print(f"b={speed:.5f}: peak {T[peak]:.3f} N at {t[peak]:.5f} s, "
              f"bottom {x[bottom]:.6f} m at {t[bottom]:.5f} s, "
              f"rise {x[bottom]-x[apex]:.6f} m, work in/out {work_in:.3f}/{returned:.3f} J")
        pulse = slice(0, np.searchsorted(t, .45, side="right"), 20)
        line(time, t[pulse], T[pulse]/1000, second=control)
        # A common zero at the first bottom makes the rebound heights
        # directly readable. The two trajectories coincide up to that point.
        line(height, t[::20], x[bottom]-x[::20], second=control)
        if control:
            np.testing.assert_allclose(x[:bottom+1], descent, atol=1e-6)
            continue
        descent = x[:bottom+1]

        def gauge(force):
            return L*(1 + (force/K)**(1/p) + force/k0)

        # The two quoted percentages refer to different hanging lengths.
        lengths = gauge(W/16), gauge(W), L+x[bottom]
        print("Gauge lengths and first bottom (m):", *lengths)
        np.testing.assert_allclose(100*np.diff(lengths)/lengths[:2],
                                   [6.70, 33.24], rtol=0, atol=.005)

        # On the slack branch the tensile force no longer determines z.
        # Infer z at the last taut sample, then use its exact exponential decay.
        last = bottom + np.flatnonzero(T[bottom:apex] == 0)[0] - 1
        z_last = x[last]/L - (T[last]/K)**(1/p)
        z_apex = z_last*np.exp(-(t[apex]-t[last])/tau)
        stored = .5*L*k1*z_apex**2
        print(f"Slow spring at first apex: {stored:.2f} J, "
              f"net work less stored energy {work_in-returned-stored:.2f} J")
        load = np.arange(bottom+1)
        unload = np.arange(last+1, bottom-1, -1)
        level = .8
        crossings = [np.interp(level, x[ids], T[ids])/1000 for ids in (load, unload)]
        print("At 0.80 m on descent and rebound (kN):", *crossings)
        slow_cm = 100*(level - L*(np.asarray(crossings)*1000/K)**(1/p))
        print("Slow extension at those two crossings (cm):", *slow_cm)
        np.testing.assert_allclose(crossings, [5.915, .822], atol=.0005)
        line(loop, x[load], T[load]/1000)
        line(loop, x[unload], T[unload]/1000, True)
        loop.plot([level]*2, crossings, color="black", linestyle=":", linewidth=.8)
        loop.scatter([level]*2, crossings, color="black", tex_markersize=4)
        time.scatter([t[peak], t[bottom]], [T[peak]/1000, T[bottom]/1000],
                     color="black", tex_markersize=3.4)
    save(loop, "first-catch", "Extension (m)", "Tension (kN)", (0, 1.2), (0, 9),
         [.2, .4, .6, .8, 1, 1.2], [2, 4, 6, 8], width=10.6, height=4.2)
    save(time, "catch-time", "Time (s)", "Tension (kN)", (0, .45), (0, 9),
         [.1, .2, .3, .4], [2, 4, 6, 8])
    save(height, "catch-height", "Time (s)", "Rise (m)", (0, 1.65), (0, 3.75),
         [.4, .8, 1.2, 1.6], [1, 2, 3])


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    spring_and_gauge()
    hold_test()
    catch()
