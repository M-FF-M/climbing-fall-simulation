"""Inventory one or more existing UI replay JSONs or JS baseline ZIPs without modifying them."""
import argparse
from collections import Counter
import json
from pathlib import Path
import zipfile


def inventory(frames):
    """Positions may move while IDs stay fixed. Count vertices separately for
    each body, preserving the distinction between the climbing rope and slings.
    """
    count = encoded_bodies = order_changes = 0
    first = last = None
    previous_order = None
    bodies = {}
    for frame in frames:
        time = frame["time"]
        if last is not None and time < last:
            raise ValueError(f"out-of-order frame at {time}")
        if first is None:
            first = time
        last = time
        count += 1
        order = []
        for body in frame["bodies"]:
            if isinstance(body, str):
                body = json.loads(body)
                encoded_bodies += 1
            object_id = body["id"]
            order.append(object_id)
            entry = bodies.setdefault(object_id, {
                "name": body["name"], "type": body["type"], "frames": 0,
                "vertices": Counter(), "styles": set(), "channels": Counter(),
            })
            state = body["visibleState"]
            entry["frames"] += 1
            if "segmentPositions" in state:
                entry["vertices"][len(state["segmentPositions"])] += 1
            style = {k: state[k] for k in ("color", "radius", "thickness") if k in state}
            entry["styles"].add(json.dumps(style, sort_keys=True))
            for group in ("visibleState", "forces", "energy", "speed", "runningMaxima"):
                entry["channels"].update(f"{group}.{key}" for key in body.get(group, {}))
        if previous_order is not None and order != previous_order:
            order_changes += 1
        previous_order = order
    for entry in bodies.values():
        counts = entry.pop("vertices")
        entry["vertex_range"] = [min(counts), max(counts)] if counts else None
        entry["styles"] = [json.loads(style) for style in sorted(entry["styles"])]
    return {"frames": count, "first_s": first, "last_s": last, "string_encoded_bodies": encoded_bodies,
            "body_order_changes": order_changes, "bodies": bodies}


def archived_frames(stream):
    for line in stream:
        line = line.strip()
        if line == b"]}":
            return
        yield json.loads(line.removesuffix(b","))
    raise ValueError("missing replay trailer")


def inspect(path):
    if path.suffix.lower() == ".zip":
        # The repository recorder writes the envelope on the first line and
        # one complete frame per following line. Keep even the 12 s run small
        # in memory. Plain UI downloads may instead be a single line of JSON.
        with zipfile.ZipFile(path) as archive:
            member, = [i for i in archive.infolist() if i.filename.endswith("-replay.json")]
            with archive.open(member) as stream:
                header = next(stream).rstrip()
                if not header.endswith(b'"result":['):
                    raise ValueError("expected a line-oriented JS baseline replay")
                result = inventory(archived_frames(stream))
                keys = json.loads(header + b"]}").keys()
            return dict(replay_bytes=member.file_size, zip_member_bytes=member.compress_size,
                        envelope=sorted(keys), **result)
    with path.open(encoding="utf-8") as source:
        saved = json.load(source)
    return dict(replay_bytes=path.stat().st_size, envelope=sorted(saved), **inventory(saved["result"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--details", action="store_true", help="show envelope, per-body styles and channel counts as JSON")
    parser.add_argument("paths", nargs="+", type=Path)
    args = parser.parse_args()
    reports = {path.as_posix(): inspect(path) for path in args.paths}
    if args.details:
        print(json.dumps(reports, indent=2))
    else:
        print("file\tframes\tlast time (s)\tbodies\tmain rope vertices\treplay bytes")
        for path, report in reports.items():
            bodies = report["bodies"].values()
            ranges = [b["vertex_range"] for b in bodies if b["name"] == "rope" and b["vertex_range"]]
            vertices = ", ".join(str(lo) if lo == hi else f"{lo}-{hi}" for lo, hi in ranges)
            end_time = "-" if report["last_s"] is None else f"{report['last_s']:.9g}"
            print(path, report["frames"], end_time, len(bodies), vertices or "-", report["replay_bytes"], sep="\t")
