"""Reproduce the two-engine catch-force and top-eye passage overlays."""
import csv
import gzip

from default_comparison import HERE, panel

DATA = HERE.parents[2] / "scenarios/comparisons/staggered"


def main():
    for case in ("frictional", "frictionless"):
        with gzip.open(DATA / f"{case}.csv.gz", "rt", encoding="ascii", newline="") as src:
            rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(src)]
        panel(rows, f"{case}-force", ["climber_rope_force_N"], [0, 1, 2, 3], [0, 1, 2, 3],
              (0, 3), "Climber rope force (kN)", scale=0.001, prefix="staggered")
        panel(rows, f"{case}-passage", ["draw5_passage_m"], [0, 1, 2, 3], [-1, 0, 1, 2, 3],
              (-1, 3.5), "Top-eye passage (m)", prefix="staggered")


if __name__ == "__main__":
    main()
