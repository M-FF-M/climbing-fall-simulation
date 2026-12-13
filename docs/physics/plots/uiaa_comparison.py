"""Draw the resolved UIAA-style force history and the independent hanging reference."""
import csv
import gzip

from default_comparison import HERE, panel

DATA = HERE.parents[2] / "scenarios/comparisons/uiaa"


def read(name):
    with gzip.open(DATA / f"{name}.csv.gz", "rt", encoding="ascii", newline="") as stream:
        return [{k: float(v) if v else None for k, v in row.items()} for row in csv.DictReader(stream)]


def main():
    fall, hanging = read("fall"), read("hanging")
    panel(fall, "impact", ["filtered_climber_rope_force_N"], [1, 1.1, 1.2, 1.3, 1.4],
          [0, 2, 4, 6], (0, 6), "Filtered rope force (kN)", scale=0.001, prefix="uiaa")

    # Show the first four seconds of both experiments at the same scale.
    # The rating uses the datum at 12 s from the full hanging record.
    for row, h in zip(fall, hanging[:len(fall)], strict=True):
        assert abs(row["time_s"] - h["time_s"]) < 1e-12
        for engine in ("js", "rust"):
            row[engine + "_hanging_y_m"] = h[engine + "_climber_y_m"]
    panel(fall, "heights", ["climber_y_m", "hanging_y_m"], [0, 1, 2, 3, 4],
          [-4, -2, 0, 2], (-4, 3), "Mass height (m)", prefix="uiaa")


if __name__ == "__main__":
    main()
