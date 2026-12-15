"""Fit the archived JavaScript SLS ratings with Rust and replay the fitted law independently."""
import csv
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = Path("baselines/js-sls/ratings.json")
OUTPUT = HERE / "synthetic-sls-power-law-fit.json"
sys.path.insert(0, str(ROOT / "docs/physics/rope-models/code"))
from catalogue_study import L, V0, WEIGHT, equilibrium
from materials import THRESHOLD, Material, integrate
from ratings import FIRST, GAUGE_RATIO, peak_value


def report_replay(m):
    """Run the report's adaptive solver from the returned coefficients alone."""
    # Rust uses N and the report uses kN. Phase C measures the first catch on
    # the common loading law, including the sample just beyond the bottom.
    # A full fall uses the fitted b on shortening, as stored in the output.
    law = Material("power", k=m["K_N"] / 1000, k2=m["Kr0_N"] / 1000,
                   p=m["p"], tau=m["tau_s"], b=0.0, ratio=m["Kr1_N"] / m["Kr0_N"])
    trace = integrate(law, FIRST, L, V0)
    # Include the first lower strain sample to bracket the bottom. The peak
    # tension can occur earlier, so interpolate its own maximum separately.
    stop = np.flatnonzero(np.diff(trace.strain) < 0)[0] + 2
    bottom = peak_value(trace.strain[:stop])
    peak = peak_value(trace.force[:stop])
    heavy, light = equilibrium(law, WEIGHT), equilibrium(law, GAUGE_RATIO * WEIGHT)
    return (peak, 100 * (bottom - heavy) / (1 + heavy), 100 * (heavy - light) / (1 + light))


def main():
    source = json.loads((ROOT / SOURCE).read_text(encoding="utf-8"))
    targets = [source[k] for k in ("impactForce_kN", "dynamicElongation_percent", "staticElongation_percent")]
    # The native example checks a fresh rig replay against the solver's
    # cached prediction before printing the coefficients at full precision.
    command = ["cargo", "run", "--quiet", "--offline", "--locked", "--release", "-p", "fall-core",
               "--example", "catalogue_fit", "--", *map(str, targets), "--synthetic-v1"]
    result = subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True)
    fit, = csv.DictReader(result.stdout.splitlines())
    material = {k: float(fit[k]) for k in ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s")}
    fields = ("impact_force_kN", "dynamic_elongation_percent", "static_elongation_percent")
    residual_fields = ("impact_force_kN", "dynamic_elongation_pp", "static_elongation_pp")

    def replay(values):
        errors = [value - target for value, target in zip(values, targets, strict=True)]
        return {
            "predicted": dict(zip(fields, values, strict=True)),
            "model_minus_target": dict(zip(residual_fields, errors, strict=True)),
        }

    native = [float(fit[k]) for k in ("peak_kN", "dynamic_pct", "static_pct")]
    independent = report_replay(material)
    # Compare solvers using the frozen material. A poorer match to the input
    # can still be legitimate if both solvers predict the same discrepancy.
    for reference, calculated, tolerance in zip(independent, native, (0.0002, 0.003, 1e-10), strict=True):
        np.testing.assert_allclose(reference, calculated, rtol=0, atol=tolerance)
    record = {
        "source": SOURCE.as_posix(),
        "source_material": source["material"],
        "input_kind": "synthetic",
        "targets": dict(zip(fields, targets, strict=True)),
        "fit_status": fit["status"],
        "calibration_version": fit["version"],
        "outside_ift_rating_ranges": fit["outside_ift"] == "true",
        "model": "power law with impact softening",
        "material": material,
        "softening_threshold_in_80kg_test_weights": THRESHOLD / WEIGHT,
        "rating_peak_sample_interval_ms": 1,
        "rust_replay": {"mechanical_step_us": 50, **replay(native)},
        "independent_scipy_replay": {"integrator": "LSODA", **replay(independent)},
    }
    OUTPUT.write_text(json.dumps(record, indent=2, allow_nan=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{OUTPUT.name}: {fit['status']} ({fit['version']})")


if __name__ == "__main__":
    main()
