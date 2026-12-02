"""Recompute the three synthetic catalogue ratings from the captured histories."""
import csv
import io
import json
import math
from pathlib import Path
import zipfile

HERE = Path(__file__).resolve().parent


def read_case(name, columns):
    with zipfile.ZipFile(HERE / f"{name}.zip") as archive:
        run = json.loads(archive.read(f"{name}-run.json"))
        with archive.open(f"{name}-channels.csv") as data:
            rows = csv.DictReader(io.TextIOWrapper(data))
            samples = [tuple(float(row[c]) for c in columns) for row in rows]
        return run, samples


def ratings():
    drop, samples = read_case("uiaa-fall", ["time_s", "climber_rope_force_N", "climber_y_m"])
    hang, hanging = read_case("uiaa-hanging", ["climber_y_m"])
    # Read only the two material-gauge readings out of the long static record.
    with zipfile.ZipFile(HERE / "static-elongation.zip") as archive:
        with archive.open("static-elongation-channels.csv") as data:
            marks = {int(row["time_ms"]): float(row["jaw_distance_m"])
                     for row in csv.DictReader(io.TextIOWrapper(data)) if row["time_ms"] in ("870000", "940000")}
    assert math.isclose(drop["restLength_m"], hang["restLength_m"], abs_tol=1e-12)
    weights = [math.exp(-0.5 * (j / 3) ** 2) for j in range(-12, 13)]
    end = int(1000 * drop["firstRebound"]["time_s"])
    peak = max(sum(w * samples[i + j - 12][1] for j, w in enumerate(weights)) / sum(weights)
               for i in range(12, end + 1))
    assert math.isclose(peak, drop["filteredFirstPeak"]["force_N"], abs_tol=1e-8)
    bottom = drop["firstBottom"]["height_m"]  # located at the finer integration cadence
    assert abs(min(row[2] for row in samples[:end + 1]) - bottom) < 0.0001
    datum = hanging[-1][0]
    reference = drop["drawHeight_m"] - datum + drop["fixedSide_m"]
    return {"material": "JavaScript SLS", "compliance_per_N": 0.079e-3,
            "impactForce_kN": peak / 1000, "dynamicElongation_percent": 100 * (datum - bottom) / reference,
            "staticElongation_percent": 100 * (marks[940000] / marks[870000] - 1),
            "rawImpactForce_kN": drop["peaks"]["climberRopeForce_N"]["value"] / 1000,
            "fallBottomHeight_m": bottom, "hangingMassHeight_m": datum, "hangingReferenceLength_m": reference,
            "jawDistance5kg_m": marks[870000], "jawDistance80kg_m": marks[940000]}


if __name__ == "__main__":
    print(json.dumps(ratings(), indent=2))
