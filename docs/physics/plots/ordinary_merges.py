"""Reproduce the native three-cycle comparison of ordinary merges and splits alone."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def simulate(steps, mode):
    command = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
               "-p", "fall-core", "--example", "ordinary_merges", "--", str(steps), mode]
    run = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(io.StringIO(run.stdout))]
    assert rows[0]["pieces"] == 16 and rows[-1]["time_s"] == 4.8
    for r in rows:
        assert r["pieces"] == 16+r["added"]-r["retired"]
        assert r["retired"] == r["merges"]+r["rebalances"]
        assert r["max_internal_error_m"] < 2e-12
    last = rows[-1]
    if mode == "ordinary":
        assert last["merges"] > 0 and last["min_birth_age_s"] > 0.01
    else:
        assert last["retired"] == 0
    print(f"{mode}, {1.6e6/steps:.0f} µs, final {last['pieces']:.0f} pieces, "
          f"{last['merges']:.0f} merges and {last['rebalances']:.0f} redistributions, "
          f"shortest {100*last['min_rest_m']:.3f} cm, highest guide force {last['peak_n']:.3f} N, "
          f"largest instantaneous edit {last['max_edit_jump_n']:.4f} N, "
          f"youngest retired new node {last['min_birth_age_s']*1000:.1f} ms")
    return rows


def figure(key, ylabel, ylim, ticks, filename, curves):
    p = LatexPlot()
    for rows, color, style in curves:
        t, y = [], []
        for r in rows:
            value = r[key]
            if y and key == "pieces" and value != y[-1]:
                t.append(r["time_s"])
                y.append(y[-1])
            t.append(r["time_s"])
            y.append(value)
        p.plot(t, y, color=color, linestyle=style, linewidth=1.1)
    p.xlabel("$t$ (s)")
    p.ylabel(ylabel)
    p.xlim(0, 4.8)
    p.ylim(*ylim)
    p.tex_xticks([0, 1.6, 3.2, 4.8])
    p.tex_yticks(ticks)
    p.tex_axes_at_lower_bounds()
    p.tex_width(5.3)
    p.tex_height(3.1)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / filename))
    p.show_tex()


if __name__ == "__main__":
    split = simulate(16_000, "split")
    coarse = simulate(16_000, "ordinary")
    fine = simulate(32_000, "ordinary")
    # All three emit the same 4 ms sample grid, plus exact mesh-change times.
    def grid(rows):
        return {round(r["time_s"]/0.004): r for r in rows
                if abs(r["time_s"]/0.004-round(r["time_s"]/0.004)) < 1e-8}
    a, b = grid(coarse), grid(fine)
    assert a.keys() == b.keys() and len(a) == 1201
    print(f"Maximum difference at common 4 ms samples, 100 vs 50 µs: "
          f"{max(abs(a[k]['guide_n']-b[k]['guide_n']) for k in a):.4f} N")
    curves = [(split, "black", ":"), (coarse, "sectionblue", "-")]
    figure("pieces", "Pieces on route", (14, 37), [16, 20, 25, 30, 35],
           "ordinary-merge-counts.tex", curves)
    figure("shortest_m", "Shortest piece (m)", (0, 0.26), [0, .05, .125, .20, .25],
           "ordinary-merge-lengths.tex", curves)
