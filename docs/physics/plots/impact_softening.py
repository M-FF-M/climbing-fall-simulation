"""Reproduce the Rust–Python softening-time comparison and the ramp-and-hold figure."""

import csv
import subprocess
import sys
from io import StringIO
from pathlib import Path

import numpy as np
from scipy.integrate import solve_ivp

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIT_DIR = ROOT / "measurements/drop_fit"
sys.path.insert(0, str(FIT_DIR))
from models import state_rate
from ratings import Rig, W


def reference(times):
    with (FIT_DIR / "rating-fits.csv").open(newline="", encoding="utf-8") as src:
        fit = next(r for r in csv.DictReader(src)
                   if (r["drop"], r["family"], r["conditioned"]) == ("2", "rebound", "1"))
    length = float(fit["length_m"])
    k, p = float(fit["k"]), float(fit["power"])
    threshold_kn = Rig().switch_multiple * W
    ramp_speed = 0.5 * length  # m/s to 20% strain, then the jaws hold still

    def extension(t):
        return ramp_speed * np.minimum(t, 0.4)

    def tension_kn(t, z):
        return k * np.maximum(extension(t) - z, 0)**p

    def crossing(t, z):
        return tension_kn(t, z[0]) - threshold_kn

    crossing.direction = 1
    crossing.terminal = True

    def solve(start, end, z, speed, stiffness, events=None):
        params = (k, float(fit[stiffness]), float(fit["tau_s"]), p,
                  float(fit["strain_speed_factor_s"]) / length)
        rate = state_rate(params)
        sol = solve_ivp(lambda t, y: rate((extension(t), speed, y[0]), t)[2],
                        (start, end), [z], events=events, dense_output=True,
                        method="DOP853", rtol=2e-12, atol=1e-14)
        if not sol.success:
            raise RuntimeError(sol.message)
        return sol

    before = solve(0.0, 0.4, 0.0, ramp_speed, "kr_initial", crossing)
    event, = before.t_events[0]
    after = solve(event, 0.4, before.y[0, -1], ramp_speed, "kr_post")
    hold = solve(0.4, 1.0, after.y[0, -1], 0.0, "kr_post")
    z = np.empty_like(times)
    for sol, mask in [(before, times <= event), (after, (event < times) & (times <= 0.4)),
                      (hold, times > 0.4)]:
        z[mask] = sol.sol(times[mask])[0]
    return event, z / length, 1000 * tension_kn(times, z), threshold_kn


def main():
    run = subprocess.run(["cargo", "run", "--quiet", "--offline", "--locked", "-p", "fall-core",
                          "--example", "impact_softening"], cwd=ROOT, check=True,
                         text=True, stdout=subprocess.PIPE)
    rows = np.genfromtxt(StringIO(run.stdout), delimiter=",", names=True)
    fine = rows[rows["step_ms"] == 1]
    times = fine["time_s"]
    event, z, force, threshold_kn = reference(times)
    print(f"Python crossing {event:.9f} s at {threshold_kn:.6f} kN")
    errors = []
    for step in (20, 10, 5, 1):
        sample = rows[rows["step_ms"] == step]
        np.testing.assert_array_equal(sample["time_s"], times)
        crossing = sample["crossing_s"][-1]
        error = abs(crossing - event)
        errors.append(error)
        print(f"{step:2} ms: crossing {crossing:.9f} s, error {1000 * error:.6f} ms")
    assert np.all(np.diff(errors) < 0)
    assert errors[-1] < 15e-6    # seconds for the prescribed ramp at 1 ms
    np.testing.assert_allclose(fine["force_n"], force, rtol=0, atol=1.0)
    np.testing.assert_allclose(fine["retarded_strain"], z, rtol=0, atol=5e-5)
    print(f'1 ms: max force error {max(abs(fine["force_n"] - force)):.6f} N, '
          f'max strain error {max(abs(fine["retarded_strain"] - z)):.9f}')
    print(f'At 1 s: {fine[-1]["force_n"]:.3f} N softened, {fine[-1]["control_n"]:.3f} N control')

    plot = LatexPlot()
    plot.plot(times, fine["control_n"] / 1000, color="gray", linestyle="--", linewidth=1)
    plot.plot(times, fine["force_n"] / 1000, color="sectionblue", linewidth=1.2)
    plot.scatter(times[::3], force[::3] / 1000, color="tumOrange", tex_markersize=4)
    plot.scatter([event], [threshold_kn], color="black", tex_markersize=5)
    plot.xlabel("Time (s)")
    plot.ylabel("Tension (kN)")
    plot.xlim(0, 1)
    plot.ylim(0, 4)
    plot.tex_xticks([0.2, 0.4, 0.6, 0.8, 1])
    plot.tex_yticks([1, 2, 3, 4])
    plot.tex_width(10)
    plot.tex_height(3)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "impact-softening.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
