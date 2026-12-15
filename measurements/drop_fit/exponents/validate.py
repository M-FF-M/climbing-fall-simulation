"""Cross-check the deployed policy against the fixed-power sweeps and IFT replays."""
import csv
from math import hypot, isclose
from concurrent.futures import ThreadPoolExecutor

from reference import CASES, HERE, SYNTHETIC, build, fit, record, write
from histories import describe, evaluate, folds
from sweep import CORNERS


def archive(name):
    with (HERE / (name + ".csv")).open(encoding="utf-8", newline="") as src:
        return list(csv.DictReader(src))


def material_matches(result, reference):
    assert result["status"] == reference["status"]
    for k in ("K_N", "Kr0_N", "Kr1_N", "tau_s", "b_s", "p", "peak_kN", "dynamic_pct", "static_pct"):
        assert isclose(result[k], float(reference[k]), rel_tol=1e-10), (k, result, reference)


def key(row):
    # Independent comparison across all four choices, even those skipped on
    # directional grounds. Ties among full matches favour the control.
    power = (1.25, 1.40, 1.10, 1.50).index(float(row["p"]))
    if row["status"] == "Matched":
        return 0, power
    if row["status"] == "DynamicMatch":
        return 1, abs(float(row["static_error_pp"]))
    return 2, hypot(10 * float(row["force_error_kN"]), float(row["dynamic_error_pp"]))


def check(job):
    name, inputs, step = job
    synthetic = name == "synthetic"
    if step == 50:
        result, seconds = fit(inputs, synthetic=synthetic)
    else:
        result, seconds = fit(inputs, 1.25, step, policy=True)
    row = dict(**record(name, inputs, result), step_us=step)
    if name == "invalid":
        assert result["status"].startswith("InvalidInput")
        return row, seconds

    if name in ("matched", "wide", "synthetic"):
        control, _ = fit(inputs, 1.25, step, synthetic=synthetic)
        assert control["status"] == "Matched"
        material_matches(result, control)
    else:
        table = "corners" if name in CORNERS else name
        options = [r for r in archive(table) if r["case"] == name and int(r["step_us"]) == step
                   and float(r["p"]) in (1.10, 1.25, 1.40, 1.50)]
        material_matches(result, min(options, key=key))
    row.update(describe(result, step)[0])
    return row, seconds


def check_held_out():
    rows = []
    for drop, target, inputs, defaults in folds():
        for step in (50, 25):
            result, _ = fit(inputs, 1.25, step, defaults, policy=True)
            fixed, _ = fit(inputs, 1.25, step, defaults)
            material_matches(result, fixed)
            metrics = evaluate(drop, target, result, step)
            if step == 50:
                control, = [r for r in archive("held-out") if r["case"] == drop.name and r["p"] == "1.25"]
                material_matches(result, control)
                for k, v in metrics.items():
                    assert isclose(v, float(control[k]), abs_tol=1e-9)
            rows.append(dict(case=drop.name, step_us=step, **result, **metrics))
    write("held-out-policy.csv", rows)


if __name__ == "__main__":
    build()
    check_held_out()
    cases = dict(**CASES, synthetic=SYNTHETIC, **CORNERS)
    jobs = [(name, inputs, step) for name, inputs in cases.items()
            for step in ((50,) if name in ("invalid", "synthetic") else (50, 25))]
    # Run the main cases serially for comparable wall times. Rounding checks
    # run concurrently and are deliberately excluded from those timings.
    rows = []
    for job in jobs:
        if job[0] not in CORNERS:
            row, seconds = check(job)
            print(job[0], job[2], row["status"], row.get("p"), round(seconds, 3), "s", flush=True)
            rows.append(row)
    with ThreadPoolExecutor(max_workers=4) as pool:
        for row, _ in pool.map(check, [j for j in jobs if j[0] in CORNERS]):
            rows.append(row)
    write("policy.csv", rows)
