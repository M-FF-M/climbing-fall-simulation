"""Compare accumulated contact impulses and both harness velocities at identical times."""
import argparse
import csv
import json
import math
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
TRACE = HERE.parents[2] / "captures/rust-default/slung-contact-window.csv"


def vector(row, prefix, unit):
    return tuple(float(row[f"{prefix}{axis}_{unit}"]) for axis in "xyz")


def refinements():
    with TRACE.open(newline="") as src:
        rows = list(csv.DictReader(src))
    for r in rows:
        assert all(math.isfinite(float(v)) for k, v in r.items() if k != "status")
    starts = [r for r in rows if r["status"] == "start"]
    assert len({r["step_s"] for r in starts}) == len(starts) == 8
    for key in starts[0].keys() - {"step_s"}:
        assert all(r[key] == starts[0][key] for r in starts), key
    groups = {}
    for r in rows:
        if r["status"].startswith("rejected_"):
            print(f"{r['status']} after {float(r['elapsed_s'])*1e6:.6f} us "
                  f"at a step of {float(r['step_s'])*1e6:.8f} us")
        if r["status"] != "accepted":
            continue
        assert 0 < float(r["first_seat_elapsed_s"]) <= float(r["elapsed_s"])
        groups.setdefault(float(r["elapsed_s"]), []).append(r)
    return groups


def check_replay(path, groups):
    """Compare the release-to-frame replay with the independent local continuation."""
    data = json.loads(path.read_bytes())
    frames = data["result"]
    assert len(frames) == 401 and data["configuration"]["frame-rate"] == 100
    step = data["configuration"]["physics-step-size"] / 1000
    checked = 0
    for rows in groups.values():
        for r in rows:
            if not math.isclose(float(r["step_s"]), step, rel_tol=1e-12):
                continue
            time = float(r["checkpoint_s"]) + float(r["elapsed_s"])
            frame = frames[round(time * 100)]
            if abs(frame["time"] - time) > 1e-14:
                continue
            for name in ("climber", "belayer"):
                body = next(b for b in frame["bodies"] if b["name"] == name)
                assert math.dist(body["visibleState"]["position"], vector(r, name + "_", "m")) < 1e-10
                assert abs(body["speed"]["current"] - math.hypot(*vector(r, name + "_v", "m_s"))) < 1e-10
            checked += 1
    assert checked == 1, "The local continuation did not reach the replay checkpoint on its grid"
    print("Both replay harness positions and speed magnitudes agree at the first frame after contact.")


def figure(rows, values, ylabel, name):
    graph = LatexPlot()
    steps = [float(r["step_s"]) for r in rows]
    k = [round(math.log2(max(steps) / h)) for h in steps]
    # Choose a readable scale for the archived values, retaining zero as a
    # reference. Regeneration after a solver change scales the panel again.
    maximum = max(values)
    unit = 10 ** math.floor(math.log10(maximum / 3)) if maximum > 0 else 1
    spacing = next(x * unit for x in (1, 2, 5, 10) if x * unit >= maximum / 4)
    top = max(1, math.ceil(maximum / spacing))
    ticks = [round(i * spacing, 10) for i in range(top + 1)]
    graph.plot(k, values, color="sectionblue", linewidth=1)
    graph.scatter(k, values, color="sectionblue", tex_markersize=2)
    graph.xlabel(r"$k$")
    graph.ylabel(ylabel)
    graph.xlim(0, k[-1])
    graph.ylim(0, ticks[-1])
    graph.tex_xticks(list(range(0, k[-1] + 1, 2)))
    graph.tex_yticks(ticks)
    graph.tex_axes_at_lower_bounds()
    graph.tex_width(4.9)
    graph.tex_height(2.6)
    graph.tex_code_length(1)
    graph.tex_save_to_file(str(HERE / name))
    graph.show_tex()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replay", type=Path, help="cross-check a complete nominal 100 FPS slung capture")
    args = parser.parse_args()
    groups = refinements()
    if args.replay:
        check_replay(args.replay, groups)
    for t, rows in sorted(groups.items()):
        rows.sort(key=lambda r: -float(r["step_s"]))
        ref = rows[-1]
        print(f"\n{1e6*t:.6f} us from checkpoint; {len(rows)} grids")
        print("h (us), |J| (mN s), |J-Jfine| (mN s), |v-vfine| (mm/s, belayer/climber), "
              "|x-xfine| (um, belayer/climber)")
        magnitudes, dv = [], []
        for r in rows:
            j = vector(r, "eye_J", "Ns")
            magnitudes.append(1e3 * math.hypot(*j))
            dj = 1e3 * math.dist(j, vector(ref, "eye_J", "Ns"))
            errors = [scale * math.dist(vector(r, prefix, unit), vector(ref, prefix, unit))
                      for unit, suffix, scale in (("m_s", "v", 1e3), ("m", "", 1e6))
                      for prefix in ("belayer_" + suffix, "climber_" + suffix)]
            dv.append(errors[0])
            print(", ".join(f"{v:.8g}" for v in [float(r["step_s"])*1e6, magnitudes[-1], dj, *errors]))
        if math.isclose(t, 20e-6) and len(rows) == 8:
            figure(rows, magnitudes, r"$|\mathbf{J}|$ (mN\,s)", "contact-window-impulse.tex")
            figure(rows, dv, r"$|\Delta\mathbf{v}_b|$ (mm/s)", "contact-window-velocity.tex")
