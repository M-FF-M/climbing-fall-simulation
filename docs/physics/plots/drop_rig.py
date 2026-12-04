"""Reproduce the 80 kg first-catch comparison with the ratings fitter."""

import csv
import subprocess
import sys
from io import StringIO
from pathlib import Path

import numpy as np

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIT_DIR = ROOT / "measurements/drop_fit"
sys.path.insert(0, str(FIT_DIR))
from ratings import ARM, FIRST, W, Calibration, Rig


def drop_two_fit():
    """Reconstruct the archived calibration from the fitted rig coefficients."""
    with (FIT_DIR / "rating-fits.csv").open(newline="", encoding="utf-8") as src:
        fit = next(r for r in csv.DictReader(src)
                   if (r["drop"], r["family"], r["conditioned"]) == ("2", "rebound", "1"))
    length = float(fit["length_m"])
    p = float(fit["power"])
    # The archived k multiplies extension in metres and the force is in kN.
    # At hanging weight W, the slow spring contributes W / (kr_initial * L).
    k, before, after = (float(fit[field]) for field in ("k", "kr_initial", "kr_post"))
    retarded = W / (before * length)
    calibration = Calibration(share=float(fit["share"]), tau=float(fit["tau_s"]), power=p,
                              speed_factor=float(fit["strain_speed_factor_s"]),
                              instant=(W / k)**(1 / p) / length, retarded=retarded, length=length,
                              rig=Rig(), added_strain=W / (after * length) - retarded)
    coefficients = (1000 * k * length**p, p, 1000 * before * length, 1000 * after * length,
                    calibration.tau, calibration.speed_factor)
    return calibration, coefficients


def rust_drop(step_us, duration_ms, coefficients, sample_us=None):
    """Run the native example with the specified fit and read its SI-unit samples."""
    command = ["cargo", "run", "--quiet", "--offline", "--locked", "-p", "fall-core",
               "--example", "single_mass_drop", "--", "--step-us", str(step_us),
               "--duration-ms", str(duration_ms), "--material", *map(str, coefficients)]
    if sample_us is not None:
        command.extend(["--sample-us", str(sample_us)])
    run = subprocess.run(command, cwd=ROOT, check=True, text=True, stdout=subprocess.PIPE)
    return np.genfromtxt(StringIO(run.stdout), delimiter=",", names=True)


def main():
    calibration, coefficients = drop_two_fit()
    # Compare coincident samples on the fitter's 1 ms output grid. Its adaptive
    # internal integration and Rust's 100 µs mechanical step are independent.
    rust = rust_drop(100, 450, coefficients)[::10]
    np.testing.assert_allclose(rust["time_s"], FIRST, rtol=0, atol=1e-12)
    extension, force_kn = calibration.fall(FIRST)
    height = ARM - calibration.length - extension
    force_n = 1000 * force_kn
    dh = rust["height_m"] - height
    df = rust["tension_n"] - force_n
    # Absolute tolerances for the whole first-catch window on this grid.
    np.testing.assert_allclose(rust["tension_n"], force_n, rtol=0, atol=3.0)
    np.testing.assert_allclose(rust["height_m"], height, rtol=0, atol=0.00045)
    np.testing.assert_allclose(rust["strain"], extension / calibration.length,
                               rtol=0, atol=0.00045 / calibration.length)
    for name, tension, h in [("Python", force_n, height), ("Rust", rust["tension_n"], rust["height_m"])]:
        peak, bottom = np.argmax(tension), np.argmin(h)
        print(f"{name}: peak {tension[peak]:.4f} N at {FIRST[peak]:.3f} s, "
              f"lowest height {h[bottom]:.7f} m at {FIRST[bottom]:.3f} s")
    print(f"Maximum sampled force difference {max(abs(df)):.6f} N, "
          f"height difference {1000 * max(abs(dh)):.6f} mm")

    plot = LatexPlot()
    plot.plot(FIRST, rust["tension_n"] / 1000, linewidth=1.2)
    plot.scatter(FIRST[::20], force_kn[::20], tex_markersize=4)
    plot.xlabel("Time since engagement (s)")
    plot.ylabel("Tension (kN)")
    plot.xlim(0, 0.45)
    plot.ylim(0, 9)
    plot.tex_xticks([0.1, 0.2, 0.3, 0.4])
    plot.tex_yticks([2, 4, 6, 8])
    plot.tex_width(9)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "drop-rig.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
