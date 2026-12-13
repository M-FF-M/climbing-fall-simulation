"""Export the archived norm rig with the IFT specimen substituted for its axial law."""
import argparse
import csv
import gzip
import io
from pathlib import Path

from compare_default import HERE, native
from ift_specimen import set_spatial_bending, specimen_fit
from scenario import load

OUTPUT = HERE / "comparisons/ift-drop4"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-executable", type=Path, help="prebuilt scenario_fall binary")
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    parser.add_argument("--friction-control", action="store_true",
                        help="rerun with a frictionless eye to measure its contribution to the difference")
    args = parser.parse_args()
    scene = load(HERE / "uiaa-fall.v1.json")
    set_spatial_bending(scene)
    filename = "rust.csv.gz"
    if args.friction_control:
        eye, = scene["rope"]["guides"]
        eye.update(static_mu=0., kinetic_mu=0.)
        filename = "zero-friction.csv.gz"
    rows, _ = native(scene, 1, args.rust_executable, ("climber_y_m", "climber_rope_force_N"),
                     axial_fit=specimen_fit())
    stream = io.StringIO(newline="")
    writer = csv.DictWriter(stream, fieldnames=rows[0].keys(), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    args.output_dir.mkdir(parents=True, exist_ok=True)
    (args.output_dir / filename).write_bytes(gzip.compress(stream.getvalue().encode("ascii"), mtime=0))
    print(f"{len(rows)} samples at {scene['run']['capture_interval_s']} s")


if __name__ == "__main__":
    main()
