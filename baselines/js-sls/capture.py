"""Rebuild one or all JS SLS reference archives with Node and Python's standard library."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile
from static_view import export_window
from ratings import ratings

HERE = Path(__file__).resolve().parent
CASES = ("uiaa-fall", "uiaa-hanging", "static-elongation", "default-fall",
         "staggered", "staggered-frictionless", "free-ends", "tabletop", "tabletop-random")


def capture(case):
    # Keep incomplete captures out of the published set. ZIP timestamps are fixed
    # so a rebuild with identical data and zlib version produces the same file.
    with tempfile.TemporaryDirectory(dir=HERE, prefix=".capture-") as work:
        work = Path(work).resolve()
        assert work.parent == HERE
        if case.startswith("tabletop"):
            script = "tabletop.cjs"
        else:
            script = "static.cjs" if case == "static-elongation" else "capture.cjs"
        subprocess.run(["node", str(HERE / script), case, str(work)], check=True)
        run = json.loads((work / "run.json").read_text())
        if case == "static-elongation":
            start, end = run["replayWindow_s"]
            with (work / "channels.csv").open() as rows, (work / "replay.json").open("w", encoding="utf-8") as out:
                export_window(rows, run, 1000 * start, 1000 * end, out)
        archive = work / f"{case}.zip"
        with zipfile.ZipFile(archive, "w") as out:
            for source in sorted(work.iterdir()):
                if source == archive:
                    continue
                entry = zipfile.ZipInfo(f"{case}-{source.name}")
                entry.compress_type = zipfile.ZIP_DEFLATED
                with source.open("rb") as stream, out.open(entry, "w") as dest:
                    shutil.copyfileobj(stream, dest)
        os.replace(archive, HERE / archive.name)
        print(f"{case}: {run['frameCount']:,} samples, {(HERE / archive.name).stat().st_size:,} bytes", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cases", nargs="*", help="default: all; choices: " + ", ".join(CASES))
    selected = parser.parse_args().cases or CASES
    for name in selected:
        if name not in CASES:
            parser.error("Unknown case " + name)
        capture(name)
    rating_cases = {"static-elongation", "uiaa-fall", "uiaa-hanging"}
    if rating_cases.intersection(selected) and all((HERE / f"{c}.zip").exists() for c in rating_cases):
        with tempfile.NamedTemporaryFile("w", dir=HERE, delete=False, encoding="utf-8") as out:
            json.dump(ratings(), out, indent=2)
            out.write("\n")
        os.replace(out.name, HERE / "ratings.json")
