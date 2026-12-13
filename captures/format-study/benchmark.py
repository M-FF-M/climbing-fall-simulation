"""Reproduce the F2 offline benchmark using the repository replays, Node and the Python standard library."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FORMATS = ("legacy", "columns", "indexedJson", "binary")
BENCHMARK = ("default-fall", "free-ends")


def input_file(case, directory):
    dest = directory / "source.json"
    if case in BENCHMARK:
        archive = ROOT / f"baselines/js-sls/{case}.zip"
        with zipfile.ZipFile(archive) as z, z.open(case+"-replay.json") as replay, dest.open("wb") as target:
            shutil.copyfileobj(replay, target)
    else:
        source = ("captures/legacy-fixtures/stopped-mixed-bodies.json" if case == "fixture"
                  else "captures/rust-gym/gym-ift4-100fps.json")
        shutil.copyfile(ROOT / source, dest)
    with dest.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def worker(action, directory, fmt=None):
    args = ["node", str(HERE / "study.cjs"), action, str(directory)]
    if fmt:
        args.append(fmt)
    return json.loads(subprocess.check_output(args, cwd=ROOT, text=True))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT / "target/f2/benchmark",
                        help="scratch folder for the four cases and results.json")
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    if args.repeats < 1:
        parser.error("--repeats must be positive")
    out = args.out.resolve()
    versions = subprocess.check_output(["node", "-p", "JSON.stringify(process.versions)"], text=True)
    versions = json.loads(versions)
    cpu = subprocess.check_output(["node", "-p", "require('node:os').cpus()[0].model"], text=True).strip()
    report = {"environment": {"os": platform.platform(), "arch": platform.machine(), "cpu": cpu,
                             "node": versions["node"], "v8": versions["v8"], "zlib": versions["zlib"]},
              "settings": {"block_frames": 128, "gzip_level": 6, "random_seeks": 64,
                           "repeats": args.repeats}, "cases": {}}
    for case in ("fixture", *BENCHMARK, "gym"):
        directory = out / case
        directory.mkdir(parents=True, exist_ok=True)
        digest = input_file(case, directory)
        res = worker("prepare", directory)
        res.update(worker("verify", directory), source_sha256=digest)
        if case == "fixture":
            res["compatibility"] = worker("compatibility", directory)
        report["cases"][case] = res
        print(f"{case}: verified {res['frames']:,} complete frames per format", flush=True)

    for case in BENCHMARK:
        individual = {fmt: {"full": [], "seek": []} for fmt in FORMATS}
        for repeat in range(args.repeats):
            # Rotate the format order between trials. Run services serially so
            # a different decoder does not compete for CPU or memory bandwidth.
            order = FORMATS[repeat % len(FORMATS):] + FORMATS[:repeat % len(FORMATS)]
            for fmt in order:
                for action in ("full", "seek"):
                    sample = worker(action, out / case, fmt)
                    individual[fmt][action].append(sample)
        medians = {}
        for fmt, actions in individual.items():
            medians[fmt] = {}
            for action, runs in actions.items():
                assert all(r["checksum"] == individual["legacy"][action][0]["checksum"] for r in runs)
                medians[fmt][action] = {k: statistics.median(r[k] for r in runs) for k in runs[0] if k != "checksum"}
        report["cases"][case].update(medians=medians, trials=individual)
        print(f"{case}: {args.repeats} timing trials per format and access pattern", flush=True)
    output = out / "results.json"
    output.write_text(json.dumps(report, indent=2, allow_nan=False)+"\n", encoding="utf-8", newline="\n")
    print(output)


if __name__ == "__main__":
    main()
