"""Plot the original and internally refined force on the same release."""
import csv

from default_comparison import HERE, panel


def main():
    data = HERE.parents[2] / "scenarios/comparisons/split-refinement"
    with (data / "catch.csv").open(newline="", encoding="ascii") as stream:
        samples = list(csv.DictReader(stream))
    for key, name in [("u11-70-02", "release-11"), ("u12-70-04", "release-12")]:
        rows = [dict(time_s=int(r["ms"]) / 1000, integrated_N=float(r["integrated_N"]),
                     original_N=float(r["original_N"])) for r in samples if r["id"] == key]
        assert len(rows) == 201
        panel(rows, name, ["N"], [1, 1.05, 1.1, 1.15, 1.2], [0, 2, 4, 6, 8],
              (0, 9), "Mean force (kN)", scale=0.001, prefix="split", series=("integrated", "original"))


if __name__ == "__main__":
    main()
