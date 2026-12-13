"""Reproduce the v1 replay comparison. Only the small CSV report is retained."""
import argparse
import csv
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def sources():
    yield from sorted((ROOT / "baselines/js-sls").glob("*.zip"))
    yield from sorted((ROOT / "captures").glob("rust-*/*100fps.json"))
    yield ROOT / "captures/legacy-fixtures/stopped-mixed-bodies.json"


def compare(source):
    with tempfile.TemporaryDirectory() as work:
        replay = source
        member_bytes = None
        if source.suffix == ".zip":
            replay = Path(work) / "replay.json"
            with zipfile.ZipFile(source) as archive:
                member, = [item for item in archive.infolist() if item.filename.endswith("-replay.json")]
                member_bytes = member.compress_size
                with archive.open(member) as src, replay.open("wb") as dst:
                    shutil.copyfileobj(src, dst)
        compact = Path(work) / "replay.fallcap"
        subprocess.run(["node", ROOT / "captures/convert.cjs", replay, compact],
                       check=True, stdout=subprocess.DEVNULL)
        metrics = json.loads(subprocess.check_output(["node", HERE / "check.cjs", replay, compact]))
        return {"source": source.relative_to(ROOT).as_posix(), "zip_replay_bytes": member_bytes, **metrics}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="write the complete CSV to this path (default: stdout)")
    args = parser.parse_args()
    rows = []
    for source in sources():
        row = compare(source)
        rows.append(row)
        print(f"{source.name}: {row['frames']:,} frames verified", file=sys.stderr, flush=True)

    def write(stream):
        writer = csv.DictWriter(stream, fieldnames=rows[0].keys(), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)

    if args.output:
        with args.output.open("w", encoding="utf-8", newline="") as out:
            write(out)
    else:
        write(sys.stdout)


if __name__ == "__main__":
    main()
