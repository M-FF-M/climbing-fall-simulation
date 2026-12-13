"""Rebuild the loaded-fall overlays and the five-eye load table from the E7 results."""
import csv
import gzip
import json

from default_comparison import HERE, panel

DATA = HERE.parents[2] / "scenarios/comparisons/rope-laws"


if __name__ == "__main__":
    with gzip.open(DATA / "channels.csv.gz", "rt", encoding="ascii", newline="") as src:
        rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(src)]
    style = dict(series=("power", "sls"), prefix="rope-laws")
    times = [0, 1, 2, 3]
    panel(rows, "height", ["climber_y_m", "belayer_y_m"], times, [0, 2, 4, 6, 8], (-0.1, 8.15),
          "Harness height (m)", **style)
    panel(rows, "force", ["climber_rope_force_N"], times, [0, 1, 2], (0, 2.7),
          "Climber rope force (kN)", scale=0.001, **style)
    panel(rows, "bolt", ["draw5_bolt_mean_N"], times, [0, 1, 2, 3, 4], (0, 4.5),
          "Top bolt load (kN)", scale=0.001, **style)
    panel(rows, "passage", ["draw5_passage_m"], times, [0, 1, 2], (-0.7, 2.4),
          "Top-eye passage (m)", **style)

    metrics = json.loads((DATA / "summary.json").read_text(encoding="utf-8"))["laws"]
    table = []
    for i in range(1, 6):
        pair = [metrics[law]["draws"][f"draw{i}"] for law in ("sls", "power")]
        values = [d[field]["force_N"] / 1000 for field in ("peak_eye_N", "peak_bolt_mean_N") for d in pair]
        table.append(" & ".join([str(i), *(f"{v:.3f}" for v in values)]) + r" \\")
    (HERE / "rope-laws-loads.tex").write_text("\n".join(table) + "\n", encoding="ascii", newline="\n")
