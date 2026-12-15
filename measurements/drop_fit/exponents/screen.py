"""Check the cost shortcut against independent full-grid competitors."""
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from math import hypot

from reference import build, fit, record, write
from validate import key, material_matches

# Include large and small requested falls, an interior optimum in recovery
# time, and targets near the transition from a miss to a dynamic match.
TARGETS = [(9, 40, 6), (8.8, 36, 7), (10, 38, 6), (9.5, 35, 8),
           (8.35, 40, 4), (7.8, 39, 8), (4, 8, 6), (5, 10, 4),
           (8.8, 35.1, 7), (8.8, 38, 6), (9, 34, 7), (8.5, 38, 8)]


def solve(job):
    idx, target, power, step = job
    result, _ = fit(target, power, step)
    norm = hypot(10 * result["force_error_kN"], result["dynamic_error_pp"])
    return dict(**record(idx, target, result), step_us=step, dynamic_norm=norm)


def compare(rows, pair):
    i, target = pair
    alternatives = [r for r in rows if r["case"] == i and r["step_us"] == 50]
    best = min(alternatives, key=key)
    chosen, _ = fit(target)
    material_matches(chosen, best)
    return record(i, target, chosen)


if __name__ == "__main__":
    build()
    jobs = [(i, t, p, step) for i, t in enumerate(TARGETS, 1)
            for p in (1.25, 1.4, 1.1, 1.5) for step in (50, 500)]
    with ThreadPoolExecutor(max_workers=4) as pool:
        rows = list(pool.map(solve, jobs))
    write("screen.csv", rows)
    for fine, coarse in zip(rows[::2], rows[1::2]):
        assert fine["case"] == coarse["case"] and fine["p"] == coarse["p"]
        assert abs(fine["dynamic_norm"] - coarse["dynamic_norm"]) < 0.016
    with ThreadPoolExecutor(max_workers=4) as pool:
        selected = list(pool.map(partial(compare, rows), enumerate(TARGETS, 1)))
    write("screen-policy.csv", selected)
    print("All 12 selections agree with the unscreened 50 us comparisons.")
