"""Export an arbitrary recorded static-test interval to the existing UI's JSON format."""
import argparse
import csv
import io
import json
from pathlib import Path
import zipfile


def export_window(rows, run, start_ms, end_ms, output):
    if not 0 <= start_ms < end_ms < run["frameCount"]:
        raise ValueError("Select an interval within the recorded static test")
    configuration = {**run["configuration"], "simulation-duration": (end_ms - start_ms) / 1000}
    output.write('{"configuration":' + json.dumps(configuration) + ',"result":[\n')
    top = [0, 0, 0]
    peak = extension_peak = 0.
    for row in csv.DictReader(rows):
        ms = int(row["time_ms"])
        if ms < start_ms:
            continue
        if ms > end_ms:
            break
        length = float(row["jaw_distance_m"])
        tension = float(row["tension_N"])
        extension = length - run["restLength_m"]
        peak = max(peak, tension)
        extension_peak = max(extension_peak, extension / run["restLength_m"])
        bottom = [0, -length, 0]
        # The two fixtures have prescribed positions. Only the axial material
        # carries energy and force in this tensile-machine test.
        bodies = [
            {"type": "point mass", "name": "belayer", "id": "upper fixture",
             "visibleState": {"position": top, "radius": .04, "color": "#4d884e"}},
            {"type": "point mass", "name": "climber", "id": "lower fixture",
             "visibleState": {"position": bottom, "radius": .04, "color": "#975f60"}},
            {"type": "rope", "name": "rope", "id": "test specimen",
             "visibleState": {"segmentPositions": [top, bottom], "elongation": extension,
                              "color": "#f1a02d", "thickness": .03, "radius": .03},
             "forces": {"current": tension, "climberStretching": tension},
             "energy": {"elastic": float(row["elastic_energy_J"]), "overall": float(row["elastic_energy_J"])},
             "runningMaxima": {"force": peak, "climberStretching": peak, "belayerStretching": peak,
                               "relativeElongation": extension_peak}}]
        if ms > start_ms:
            output.write(',\n')
        json.dump({"time": (ms - start_ms) / 1000, "bodies": bodies}, output,
                  separators=(",", ":"), allow_nan=False)
    output.write('\n]}\n')


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("start_s", type=float)
    parser.add_argument("end_s", type=float)
    parser.add_argument("output_json", type=Path)
    args = parser.parse_args()
    with zipfile.ZipFile(Path(__file__).with_name("static-elongation.zip")) as archive:
        run = json.loads(archive.read("static-elongation-run.json"))
        with archive.open("static-elongation-channels.csv") as data, args.output_json.open("w", encoding="utf-8") as out:
            export_window(io.TextIOWrapper(data), run, round(args.start_s * 1000), round(args.end_s * 1000), out)
