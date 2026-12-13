"""Reproduce the two archived E9 channels and export the signed end tension for the host check."""
import csv
import gzip
import json
from pathlib import Path
import sys

SCENARIOS = Path(__file__).resolve().parents[2] / "scenarios"
sys.path.insert(0, str(SCENARIOS))
from compare_default import native
from ift_specimen import resolved_norm_fall, set_spatial_bending, specimen_fit
from scenario import load


def main():
    if load(SCENARIOS / "ift-drop4.v4.json") != resolved_norm_fall():
        raise ValueError("the v4 fixture differs from the published release and two-catch fit")
    # Follow the original path: the old harness receives a v1 release and a
    # separate specimen fit. It does not go through the public host reader.
    scene = load(SCENARIOS / "uiaa-fall.v1.json")
    set_spatial_bending(scene)
    rows, _ = native(scene, 1, None, ("climber_y_m", "climber_rope_force_N", "climber_span_N"),
                     axial_fit=specimen_fit())
    with gzip.open(SCENARIOS / "comparisons/ift-drop4/rust.csv.gz", "rt") as source:
        archive = list(csv.DictReader(source))
    # The archive reports the magnitude of the rope load vector, whereas
    # the recorder exposes signed axial force in the last rope piece.
    for row, old in zip(rows, archive, strict=True):
        for field, tol in (("time_s", 1e-12), ("climber_y_m", 1e-6), ("climber_rope_force_N", 0.01)):
            if abs(row[field] - float(old[field])) > tol:
                raise ValueError(f"{field} at {row['time_s']} s differs from the E9 archive")
    print(json.dumps([[r["time_s"], float(old["climber_y_m"]), r["climber_span_N"]]
                      for r, old in zip(rows, archive, strict=True)], allow_nan=False))


if __name__ == "__main__":
    main()
