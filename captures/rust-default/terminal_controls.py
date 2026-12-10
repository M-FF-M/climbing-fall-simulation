"""Reproduce the two-piece, one-eye controls from the common fall checkpoint."""
import argparse
import csv
import io
import json
import math
from pathlib import Path
import subprocess
import zipfile

from slung_draws import FIT_PATH


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def compare_contacts(rows):
    """Report the table quantities from accepted states and verify the parcel transfer."""
    origin = float(rows[0]["time_s"])
    route = float(rows[0]["route_rest_m"])
    max_error = max(abs(float(r["route_rest_m"]) - route) for r in rows)
    if max_error >= 1e-12:
        raise ValueError(f"Unloaded route length changed by {max_error:g} m")
    for grid in sorted({float(r["local_step_s"]) for r in rows}, reverse=True):
        trial = [r for r in rows if float(r["local_step_s"]) == grid]
        adaptive = next((r for r in trial if r["phase"] == "seated" and r["case"] == "adaptive"), None)
        if adaptive is not None:
            after = [r for r in trial if r["phase"] == "after" and r["case"] == "adaptive"]
            if any(r["phase"] == "rejected_next" for r in trial):
                raise ValueError(f"Reopening failed on the {grid:g} s grid")
            assert float(adaptive["tail_rest_m"]) == float(adaptive["gap_m"]) == 0
            assert any(float(r["tail_rest_m"]) > 0 for r in after)
            assert float(after[-1]["time_s"]) - float(adaptive["time_s"]) >= 4e-6 - 1e-14
            impulse = math.hypot(*(float(adaptive[f"eye_on_tip_{axis}_Ns"]) for axis in "xyz"))
            print(f"  {grid * 1e6:g} us: seated {(float(adaptive['time_s'])-origin)*1e6:.6f} us, "
                  f"impulse {impulse:.8f} N s, {len(after)} following samples")
            continue
        boundary = next((r for r in trial if r["phase"] == "passage_rejected"), None)
        if boundary is not None:
            print(f"  {grid * 1e6:g} us: last positive R "
                  f"{float(boundary['tail_rest_m']) * 1e6:.5f} um before exhaustion")
            continue
        before = next(r for r in trial if (r["case"], r["phase"]) == ("adaptive", "rejected_next"))
        seat = next(r for r in trial if (r["case"], r["phase"]) == ("event_control", "seated"))
        after = next(r for r in trial if (r["case"], r["phase"]) == ("event_control", "after"))
        assert float(seat["tail_rest_m"]) == float(seat["gap_m"]) == 0
        assert float(after["tail_rest_m"]) > 0 and float(after["feed_m_s"]) < 0
        impulse = math.hypot(*(float(seat[f"eye_on_tip_{axis}_Ns"]) for axis in "xyz"))
        print(f"  {grid * 1e6:g} us: last R {float(before['tail_rest_m']) * 1e6:.5f} um, "
              f"seat {(float(seat['time_s']) - origin) * 1e6:.5f} us after checkpoint, "
              f"impulse {impulse:.8f} N s, first returned R {float(after['tail_rest_m']) * 1e9:.5f} nm")
    print(f"  maximum change in total unloaded length {max_error:.3g} m")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=HERE / "terminal-one-eye-arrival.csv")
    args = parser.parse_args()
    # Keep D15k1's incident state fixed so any difference comes from the
    # local solver. The full fall with the corrected guard is a separate run.
    with (HERE / "terminal-contact-joints.csv").open(newline="") as src:
        full = list(csv.DictReader(src))
    print("Default fall with the corrected bending estimate")
    compare_contacts(full)
    with (HERE / "terminal-contact.csv").open(newline="") as src:
        first = next(csv.DictReader(src))
    assert (first["case"], first["phase"]) == ("shared", "start")
    incident = {k: float(v) for k, v in first.items() if k not in ("case", "phase")}
    fit = json.loads(FIT_PATH.read_bytes())
    with zipfile.ZipFile(ROOT / "baselines/js-sls/default-fall.zip") as archive:
        law = json.loads(archive.read("default-fall-run.json"))["resolvedInput"]["ropeSettings"]
    material = [fit["material"][k] for k in ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s")]
    material.append(fit["softening_threshold_in_80kg_test_weights"])
    setup = [incident[k] for k in ("tail_rest_m", "gap_m")]
    setup += [-incident["gap_speed_m_s"], incident["feed_m_s"]]
    setup += [incident[k] for k in ("next_rest_m", "next_piece_kg", "next_tension_N", "tip_kg", "eye_kg")]
    setup += [law["stretchDamping"], law["bendDamping"]]

    controls = []
    reference = None
    for rigidity in (0.0004, 0.0):
        parameters = material + setup + [rigidity, incident["local_step_s"]]
        result = subprocess.run(["cargo", "run", "--release", "--offline", "--locked", "--quiet",
                                 "-p", "fall-core", "--example", "default_replay", "--", "--one-eye"],
                                cwd=ROOT, input=" ".join(map(str, parameters)),
                                stdout=subprocess.PIPE, text=True, check=True)
        rows = list(csv.DictReader(io.StringIO(result.stdout)))
        for field in ("tail_rest_m", "gap_m", "gap_speed_m_s", "feed_m_s", "tip_kg", "eye_kg"):
            assert math.isclose(float(rows[0][field]), incident[field], rel_tol=1e-8, abs_tol=1e-12), field
        print(f"One eye, B = {rigidity:g} N m^2")
        compare_contacts(rows)
        if reference is None:
            reference = rows
        else:
            assert rows == reference, "Bending rigidity affected a span without a joint"
        for row in rows:
            controls.append({"rigidity_Nm2": rigidity, **row})
    with args.output.open("w", newline="", encoding="utf-8") as dest:
        writer = csv.DictWriter(dest, fieldnames=controls[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(controls)


if __name__ == "__main__":
    main()
