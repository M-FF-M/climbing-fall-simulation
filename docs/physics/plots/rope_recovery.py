"""Compare the Rust rope material at two step sizes with the Python drop-fit law."""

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
from measurement import FALLING_MASS_KG, G


def python_reference(samples):
    """Prescribe the Rust example's geometry to the fitter, evolving only its z (metres)."""
    with (FIT_DIR / "rating-fits.csv").open(encoding="utf-8", newline="") as src:
        fit = next(r for r in csv.DictReader(src)
                   if (r["drop"], r["family"], r["conditioned"]) == ("2", "rebound", "1"))
    length = float(fit["length_m"])
    tau = float(fit["tau_s"])
    rhs = state_rate((float(fit["k"]), float(fit["kr_initial"]), tau, float(fit["power"]),
                      float(fit["strain_speed_factor_s"]) / length))
    extension_r = 0.0
    z_values, forces = [], []
    for i, sample in enumerate(samples):
        end = sample["time_s"]
        extension = length * sample["strain"]
        speed = length * sample["rate_per_s"]

        def dz_dt(t, z):
            x = extension + speed * (t - end)
            return rhs((x, speed, z[0]), t)[2]

        if i:
            begin = samples[i - 1]["time_s"]
            sol = solve_ivp(dz_dt, (begin, end), [extension_r], method="DOP853",
                            rtol=2e-12, atol=1e-14)
            if not sol.success:
                raise RuntimeError(sol.message)
            extension_r = sol.y[0, -1]
        # The fitter returns the mass acceleration g − T/m and uses kN internally.
        acceleration = rhs((extension, speed, extension_r), end)[1]
        forces.append(FALLING_MASS_KG * (G - acceleration))
        z_values.append(extension_r / length)
    return np.array(z_values), np.array(forces), tau


def main():
    command = ["cargo", "run", "--quiet", "--locked", "--offline", "-p", "fall-core",
               "--example", "rope_recovery"]
    run = subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True)
    data = np.genfromtxt(StringIO(run.stdout), delimiter=",", names=True)
    coarse, fine = (data[data["step_ms"] == h] for h in (10, 1))
    for column in ("time_s", "strain", "rate_per_s"):
        np.testing.assert_array_equal(coarse[column], fine[column])
    z, force, tau = python_reference(fine)
    # Once the ramp ends, z decays exponentially until it reaches the held
    # strain. Use each run's own z to locate re-engagement between samples.
    end_ramp = np.flatnonzero(fine["rate_per_s"] < 0)[-1]
    def engagement_time(history):
        return fine[end_ramp]["time_s"] + tau * np.log(history[end_ramp] / fine[-1]["strain"])

    # Regression tolerances for this 5 s protocol, sampled every 50 ms.
    for samples, z_tol, force_tol in [(coarse, 0.00055, 10.0), (fine, 0.000056, 1.0)]:
        np.testing.assert_allclose(samples["retarded_strain"], z, atol=z_tol, rtol=0)
        np.testing.assert_allclose(samples["force_n"], force, atol=force_tol, rtol=0)
        max_z = np.max(np.abs(samples["retarded_strain"] - z))
        max_force = np.max(np.abs(samples["force_n"] - force))
        crossing = engagement_time(samples["retarded_strain"])
        hold = samples[end_ramp:]
        np.testing.assert_array_equal(hold["force_n"] > 0, hold["time_s"] > crossing)
        print(f'{samples[0]["step_ms"]:g} ms: max strain error {max_z:.9f}, '
              f'max force error {max_force:.6f} N, re-engagement at {crossing:.6f} s')
    print(f'Python re-engagement at {engagement_time(z):.6f} s, final tension {force[-1]:.6f} N')

    plot = LatexPlot()
    plot.plot(fine["time_s"], 100 * z, linewidth=1.2)
    points = coarse[::4]
    plot.scatter(points["time_s"], 100 * points["retarded_strain"], tex_markersize=4)
    plot.plot([fine[end_ramp]["time_s"], fine[-1]["time_s"]], [100 * fine[-1]["strain"]] * 2,
              linestyle="--", linewidth=1.0, color="gray")
    plot.xlabel("Time (s)")
    plot.ylabel(r"Retarded strain (\%)")
    plot.xlim(0, 5)
    plot.ylim(0, 3.2)
    plot.tex_xticks([1, 2, 3, 4, 5])
    plot.tex_yticks([1, 2, 3])
    plot.tex_width(10)
    plot.tex_height(2.8)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "rope-recovery.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
