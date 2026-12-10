"""Reproduce the Phase D mesh comparison from native traces and the JS baseline."""
import argparse
import io
from pathlib import Path
import zipfile

import numpy as np
from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CAPTURE = ROOT / "captures/rust-default"
GRIDS = (1, 2, 4, 8, 16, 32, 64)
GEOMETRY_GRID = 16  # display the 0.625 µs run alongside the original D15a grid


def load(blob):
    return np.genfromtxt(io.BytesIO(blob), names=True, delimiter=",", encoding="utf-8")


def figure(name, curves, x_info, y_info, width=5.1, height=2.7):
    p = LatexPlot()
    for x, y, color, style in curves:
        p.plot(x, y, color=color, linestyle=style, linewidth=1.0)
    for label, bounds, ticks, set_label, set_lim, set_ticks in [
        (*x_info, p.xlabel, p.xlim, p.tex_xticks), (*y_info, p.ylabel, p.ylim, p.tex_yticks)
    ]:
        set_label(label)
        set_lim(*bounds)
        set_ticks(ticks)
    p.tex_axes_at_lower_bounds()
    p.tex_width(width)
    p.tex_height(height)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / f"validation-{name}.tex"))
    p.show_tex()


def table(name, rows):
    (HERE / f"validation-{name}.tex").write_text(
        "".join(" & ".join(row) + r" \\" + "\n" for row in rows), encoding="utf-8", newline="\n")


def controls(data):
    rev = [data(f"reversal-{n}.csv") for n in (16_000, 32_000)]
    for r in rev:
        np.testing.assert_array_equal(r["left_pieces"] + r["right_pieces"], r["pieces"])
        assert r[0]["pieces"] == 16 and r[-1]["pieces"] == 18
        assert r[-1]["max_internal_error_m"] < 2e-12
        mark = r["mark_left_m"] + r["mark_right_m"]
        assert np.all(np.diff(mark) <= 1e-12) and abs(mark[0]-0.25) < 1e-14
        print("reversal:", r[-1], "max marked length across eye", max(r["mark_right_m"]),
              "final labelled length", mark[-1], "piece ranges",
              [(min(r[k]), max(r[k])) for k in ("left_pieces", "right_pieces")])
    grid = [r[abs(r["time_s"]/.004 - np.rint(r["time_s"]/.004)) < 1e-8] for r in rev]
    np.testing.assert_allclose(grid[0]["time_s"], grid[1]["time_s"], atol=1e-14, rtol=0)
    print("4 ms reversal maximum guide difference (N):", max(abs(grid[0]["guide_n"]-grid[1]["guide_n"])))
    figure("reversal", [(grid[0]["time_s"], grid[0][key], color, style) for key, color, style in
                         [("left_pieces", "sectionblue", "-"), ("right_pieces", "tumOrange", "--")]],
           ("$t$ (s)", (0, 4.8), [0, 1.6, 3.2, 4.8]),
           ("Pieces on each side", (3, 16), [4, 8, 12, 16]))
    t, b, shapes = (data(s) for s in ("tabletop.csv", "bend-cut.csv", "tabletop-shapes.csv"))
    assert len(t) == 3001 and len(b) == 601
    assert max(t["control_dx_m"]) == max(t["control_dF_N"]) == 0.0
    assert b[0]["largest_displacement_m"] == 0 and np.all(b["cut_pieces"] == b["pieces"]+1)
    curves = []
    for time, color, style in [(0, "black", ":"), (1.2, "tumOrange", "--"), (2.4, "sectionblue", "-")]:
        r = shapes[shapes["time_s"] == time]
        curves.append((100*r["x_m"], 100*r["z_m"], color, style))
    figure("tabletop", curves, ("$x$ (cm)", (0, 80), [0, 20, 40, 60, 80]),
           ("$z$ (cm)", (0, 25), [0, 10, 20]), width=5.2, height=1.625)
    print("tabletop max refinement differences (m, N)", max(t["refinement_dx_m"]), max(t["refinement_dF_N"]))
    print("split at full push:", b[0], "max hold displacement (m)", max(b["largest_displacement_m"]),
          "contour difference (m)", max(abs(b["contour_change_m"])), "turn difference (degrees)",
          max(abs(b["max_turn_deg"]-b["cut_max_turn_deg"])), "jaw difference (N)",
          max(abs(b["jaw_N"]-b["cut_jaw_N"])))


def fall(a):
    a = a.reshape(401, 4)
    assert np.isfinite(a["pieces"]).all() and np.all(a["pieces"] > 0) and np.all(a["min_rest_m"] > 0)
    np.testing.assert_allclose(a[:, 0]["time_s"], np.arange(401)/100, atol=1e-14, rtol=0)
    for i, strand in enumerate(a.T):
        assert np.all(strand["span"] == i)
        if i < 3:
            w = strand[1:]
            assert np.all((0 <= w["mean_guide_N"]) & (w["mean_guide_N"] <= w["peak_guide_N"] + 1e-9))
            assert np.all(w["guide_N"] <= w["peak_guide_N"]+1e-10)
            assert np.all((w["peak_time_s"] > w["time_s"]-.01-1e-13)
                          & (w["peak_time_s"] <= w["time_s"]+1e-14))
    return a


def turning_heights(y):
    lows = np.flatnonzero((y[1:-1] < y[:-2]) & (y[1:-1] <= y[2:])) + 1
    highs = np.flatnonzero((y[1:-1] > y[:-2]) & (y[1:-1] >= y[2:])) + 1
    return int(lows[0]), int(highs[highs > lows[0]][0]), int(lows[1])


def display_falls(runs, fixed, js, sides):
    mesh = runs[GEOMETRY_GRID]
    time = mesh[:, 0]["time_s"]
    t_axis = ("$t$ (s)", (0, 4), [0, 1, 2, 3, 4])
    colors = ["sectionblue", "tumOrange", "black", "teal"]
    styles = ["-", "--", ":", "-."]
    figure("counts", [(time, s["pieces"], c, ls) for s, c, ls in zip(mesh.T, colors, styles)],
           t_axis, ("Pieces per strand", (0, 50), [0, 10, 20, 30, 40, 50]))
    curves = []
    for k in ["climber_y_m", "belayer_y_m"]:
        curves.extend([(time, mesh[:, 0][k], "sectionblue", "-"),
                       (js["time_s"][::10], js[k][::10], "tumOrange", "--")])
    figure("heights", curves, t_axis, ("Height (m)", (0, 6), [0, 2, 4, 6]))
    rows = []
    for i, s in enumerate(mesh.T):
        rows.append([str(i+1), f"{min(s['pieces']):.0f}--{max(s['pieces']):.0f}",
                     f"{s[192]['pieces']:.0f}", f"{s[-1]['pieces']:.0f}",
                     *[f"{100*min(s['min_'+k+'_m']):.2f}--{100*max(s['max_'+k+'_m']):.2f}"
                       for k in ("rest", "chord")]])
    table("strands", rows)
    sides = sides.reshape(401,3)
    side_rows = []
    for i, guide in enumerate(sides.T):
        np.testing.assert_array_equal(guide["in_pieces"], mesh[:,i]["pieces"])
        np.testing.assert_array_equal(guide["out_pieces"], mesh[:,i+1]["pieces"])
        np.testing.assert_allclose(guide["time_s"], time, atol=1e-14, rtol=0)
        side_rows.append([str(i+1), *[f"{100*min(guide[k]):.2f}--{100*max(guide[k]):.2f}"
                                      for k in ("in_rest_m","out_rest_m","in_chord_m","out_chord_m")]])
    table("eyes", side_rows)
    for label, s in [("adaptive", mesh[:,0]), ("fixed D15a", fixed[:,0]), ("JS", js[::10])]:
        indices = turning_heights(s["climber_y_m"])
        print(label, "turning (s,m)", [(s["time_s"][i], s["climber_y_m"][i]) for i in indices],
              "belayer peak/time", max(s["belayer_y_m"]), s["time_s"][np.argmax(s["belayer_y_m"])])
    print("longest chord at 1.92 s, fixed then adaptive (m):",
          fixed[192]["max_chord_m"].max(), mesh[192]["max_chord_m"].max())
    print("adaptive whole-fall longest chord (m)", mesh["max_chord_m"].max())


def convergence(runs):
    reference = runs[max(runs)]
    rows = []
    for n, a in runs.items():
        s = a[:,0]
        i, j, _ = turning_heights(s["climber_y_m"])
        peak = max(s["peak_guide_N"][141:171])
        dx = [max(abs(s[k]-reference[:,0][k]))*1000 for k in ("climber_y_m", "belayer_y_m")]
        dpeak, dmean = [np.max(abs(a[1:,:3][k]-reference[1:,:3][k]), axis=0)
                        for k in ("peak_guide_N", "mean_guide_N")]
        rows.append([f"{10/n:g}", f"{s['climber_y_m'][i]:.3f}", f"{s['climber_y_m'][j]:.3f}",
                     f"{max(s['belayer_y_m']):.3f}", f"{peak:.1f}", f"{max(dx):.1f}",
                     f"{max(dpeak):.1f}", f"{max(dmean):.1f}"])
        print("nominal microseconds", 10/n, "max height differences (mm)", dx,
              "max window peak / mean differences by draw (N)", dpeak, dmean,
              "whole-run peak per draw", a[1:,:3]["peak_guide_N"].max(axis=0))
    table("steps", rows)
    a, b = [runs[n][1:, :3] for n in (16,32)]
    delta = abs(a["peak_guide_N"] - b["peak_guide_N"])
    w, eye = np.unravel_index(delta.argmax(), delta.shape)
    print("0.625 vs 0.3125 µs: largest difference in matched peaks ends at",
          a[w,eye]["time_s"], "s, draw", eye+1,
          "peaks", a[w,eye]["peak_guide_N"], b[w,eye]["peak_guide_N"],
          "means", a[w,eye]["mean_guide_N"], b[w,eye]["mean_guide_N"])
    extra = "% The six-grid run ends at the original 0.3125 microsecond reference.\n"
    if 64 in runs:
        selected = runs[GEOMETRY_GRID]
        dy = max(np.max(abs(selected[:,0][key]-reference[:,0][key]))
                 for key in ("climber_y_m", "belayer_y_m"))
        df = np.max(abs(selected[1:,:3]["mean_guide_N"]-reference[1:,:3]["mean_guide_N"]))
        peak = np.max(reference[141:171,0]["peak_guide_N"])
        extra = (r"The additional 0.15625\,$\mu$s run gives a critical-window "
                 rf"first-draw peak of {peak:.2f}\,N. Relative to this run the selected "
                 rf"step differs by at most {1000*dy:.2f}\,mm in harness height and "
                 rf"{df:.2f}\,N in a matched 10\,ms mean draw load." + "\n")
    (HERE / "validation-crosscheck.tex").write_text(extra, encoding="utf-8", newline="\n")
    curves = []
    for n, color, style in [(1,"tumOrange","--"), (GEOMETRY_GRID,"sectionblue","-"), (max(runs),"black",":")]:
        s = runs[n][141:171,0]
        t = np.column_stack((s["time_s"]-.01,s["time_s"])).ravel()
        curves.append((t,np.repeat(s["peak_guide_N"],2),color,style))
    figure("peak", curves, ("$t$ (s)", (1.4,1.7), [1.4,1.5,1.6,1.7]),
           ("First draw (N)", (0,500), [0,100,200,300,400,500]), width=7.6, height=2.6)


def mesh_edits(data):
    rows = []
    for n in (1, 8, 16):
        edits = data(f"edits-{n}.csv").reshape(-1,3)
        np.testing.assert_array_equal(edits["draw"], np.broadcast_to(np.arange(3),edits.shape))
        assert np.all(abs(edits["after_N"]-edits["before_N"]) <= edits["vector_jump_N"]+1e-9)
        jumps = edits["vector_jump_N"]
        row, eye = np.unravel_index(np.argmax(jumps), jumps.shape)
        event = edits[row,eye]
        rows.append([f"{10/n:g}",str(len(edits)),str(eye+1), f"{event['time_s']:.5f}",
                     f"{event['before_N']:.1f}", f"{event['after_N']:.1f}", f"{jumps.max():.2f}"])
        print("edits",10/n, "largest vector jumps by draw", jumps.max(axis=0),
              "worst", event, "peak edit count", max(edits[:,0]["pieces_after"]))
    table("edits", rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, help="read fresh CSVs in this directory")
    args = parser.parse_args()
    if args.directory:
        traces = {p.name: p.read_bytes() for p in args.directory.glob("*.csv") if not p.name.startswith("raw-")}
    else:
        with zipfile.ZipFile(CAPTURE / "remesh-validation.zip") as z:
            traces = {name: z.read(name) for name in z.namelist()}
    def data(name):
        return load(traces[name])
    controls(data)
    runs = {n: fall(data(f"default-{n}.csv")) for n in GRIDS if f"default-{n}.csv" in traces}
    assert tuple(runs) in (GRIDS[:-1], GRIDS)
    with zipfile.ZipFile(CAPTURE / "pre-remesh-traces.zip") as z:
        fixed = fall(load(z.read(f"default-{GEOMETRY_GRID}.csv")))
    with zipfile.ZipFile(ROOT / "baselines/js-sls/default-fall.zip") as z:
        js = load(z.read("default-fall-channels.csv"))
    clocks = data("clocks.csv")
    np.testing.assert_array_equal(clocks["substeps"], list(runs))
    np.testing.assert_array_equal(clocks["nominal_steps"], 400_000 * clocks["substeps"])
    print("extra kicks, forced edits:", clocks["extra_kicks"], clocks["forced_edits"])
    display_falls(runs, fixed, js, data("guide-sides.csv"))
    convergence(runs)
    mesh_edits(data)
