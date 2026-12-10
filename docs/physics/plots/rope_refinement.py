"""Reproduce the mesh and time-step comparisons and independent gravity checks."""
import csv
import subprocess

import numpy as np
from scipy.integrate import solve_bvp
from scipy.linalg import expm
from scipy.optimize import brentq

from latexplot import LatexPlot
from tabletop import CASES, OUT, ROOT, archive, metrics, panels, plt, read_native, record

GRIDS = [(32, 10), (32, 5), (64, 10), (64, 5)]  # pieces, step in microseconds
CHECKS = [0, 800, 1200, 1600, 2400, 3000]  # 1 kHz samples, including the end of the hold
DEST = OUT / "refinement"


def bisect_edges(values):
    """Interpolate at the same unloaded material coordinates at every time."""
    result = np.empty((*values.shape[:-2], 2 * values.shape[-2] - 1, values.shape[-1]))
    result[..., ::2, :] = values
    result[..., 1::2, :] = (values[..., :-1, :] + values[..., 1:, :]) / 2
    return result


def fine_mesh(run):
    bodies = run["initialRopeBodies"]
    positions = bisect_edges(np.array([b["position"] for b in bodies]))
    velocities = bisect_edges(np.array([b["velocity"] for b in bodies]))
    # Keep the JS mass convention at the two jaws: their half-pieces belong
    # to the adjacent mobile nodes. The same rope is split into shorter pieces.
    n = len(positions) - 1
    piece_mass = run["restLength_m"] * run["resolvedInput"]["ropeSettings"]["weightPerMeter"] / n
    shares = np.full(n + 1, piece_mass)
    shares[[0, -1]] = 0
    shares[[1, -2]] += piece_mass / 2
    return [dict(position=p.tolist(), velocity=v.tolist(), mass_kg=m)
            for p, v, m in zip(positions, velocities, shares)]


def write_rows(filename, rows):
    with (DEST / filename).open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0].keys(), lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow({k: f"{v:.12g}" if isinstance(v, (np.floating, float)) else v
                             for k, v in row.items()})


def tabletops():
    checkpoints, history, shapes = [], [], {}
    for case in CASES:
        run, js, ref = archive(case)
        shapes[case] = {}
        for count, step_us in GRIDS:
            fine = fine_mesh(run) if count == 64 else None
            start = None if fine is None else [b["position"] for b in fine]
            raw = record(f"{case}-{count}-{step_us}us", run, "elastic",
                         step_s=step_us / 1e6, mesh=fine)
            points, force, rigidity = read_native(raw, js, ref, start)
            assert points.shape == (3001, count + 1, 3) and rigidity == .0004
            values = metrics(points, force)
            if (count, step_us) == GRIDS[0]:
                base_points, base_force = points, force
                fine_reference = bisect_edges(base_points)
            reference = fine_reference if count == 64 else base_points
            shape_error = np.linalg.norm(points - reference, axis=2).max(axis=1)
            if step_us == 10:
                original_time_grid = points
            time_error = np.linalg.norm(points - original_time_grid, axis=2).max(axis=1)
            span = js["span_m"]
            contour = values["contour_m"]
            turn = values["max_turn_deg"]
            # Discrete curvature is the D4b curvature binormal magnitude per
            # reference length. A smooth bend has smaller raw turns on finer meshes.
            curvature = 2 * np.tan(np.deg2rad(turn) / 2) / (run["restLength_m"] / count)
            key = dict(case=case, pieces=count, step_us=step_us)
            for i in CHECKS:
                checkpoints.append(dict(**key, time_s=js["time_s"][i], span_m=span[i],
                                        contour_m=contour[i], curved_excess_m=contour[i]-span[i],
                                        min_z_m=values["min_z_m"][i], max_z_m=values["max_z_m"][i],
                                        turn_deg=turn[i], max_curvature_per_m=curvature[i],
                                        shape_change_mm=1000*shape_error[i], jaw_Fx_N=force[i]))
            hold = force[2400:]
            edges = np.diff(points[0], axis=0)
            angles = np.arctan2(np.linalg.norm(np.cross(edges[:-1], edges[1:]), axis=1),
                                (edges[:-1] * edges[1:]).sum(axis=1))
            rest_length = run["restLength_m"] / count
            initial_energy = rigidity / (2 * rest_length) * np.sum((2 * np.tan(angles / 2))**2)
            if count == 32:
                coarse_energy = initial_energy
            else:
                # Bisecting straight edges preserves their original turns.
                # The rest length represented by each old joint is halved.
                np.testing.assert_allclose(initial_energy, 2 * coarse_energy, rtol=1e-10)
            history.append(dict(**key, max_shape_change_mm=1000*shape_error.max(),
                                at_time_s=js["time_s"][shape_error.argmax()],
                                max_step_only_change_mm=1000*time_error.max(),
                                initial_bending_energy_mJ=1000*initial_energy,
                                force_rms_change_N=np.mean((force-base_force)**2)**.5,
                                hold_mean_force_mN=1000*np.mean((hold[:-1]+hold[1:])/2)))
            shapes[case][count, step_us] = points[CHECKS]
            assert abs(contour[2400] - span[2400] - .2) < 1e-5
    write_rows("tabletop-checkpoints.csv", checkpoints)
    write_rows("tabletop-comparison.csv", history)
    return shapes


def gravity_run(fixture, count, us):
    path = ROOT / "target/tabletop" / f"{fixture}-{count}-{us}us.csv"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("wb") as stream:
        subprocess.run(["cargo", "run", "--quiet", "--release", "--offline", "--locked",
                        "-p", "fall-core", "--example", "hanging_rope", "--",
                        fixture, str(count), str(us)], cwd=ROOT, stdout=stream, check=True)
    with path.open() as stream:
        names = stream.readline().strip().split(",")
        raw = np.loadtxt(stream, delimiter=",")
    assert np.isfinite(raw).all()
    return {name: raw[:, i] for i, name in enumerate(names[:7])}, raw[:, 7:].reshape(-1, count+1, 2)


L, D, RHO, G = 0.8, 0.72, 0.062, 9.807
K0, TAU, CS = 1 / .000079, 0.1, 0.1
KE, KM = .6 * K0, .4 * K0
TIP, PULL = 5.0, 20.0


def flexible_sag():
    """Continuum catenary with equilibrium SLS stretch, uniform weight per rest metre."""
    w = RHO * G
    half_weight = w * L / 2
    def half_span(horizontal):
        return horizontal * (np.arcsinh(half_weight / horizontal) / w + L / (2 * KE))
    horizontal = brentq(lambda h: half_span(h) - D/2, 1e-8, 100)
    s = np.linspace(-L/2, L/2, 401)
    x = horizontal * (np.arcsinh(w*s/horizontal) / w + s / KE) + D/2
    rise = (np.hypot(horizontal, w*s) - horizontal) / w + w*s*s/(2*KE)
    return horizontal, x, rise - rise[-1]


def elastic_sag(h_guess):
    """Continuum extensible planar rod with moment-free supports and midpoint symmetry."""
    weight, rigidity = RHO * G, .0004
    half = L/2
    def ode(s, state, load):
        theta, moment = state[:2]
        cos, sin = np.cos(theta), np.sin(theta)
        stretch = 1 + (load[0]*cos + weight*s*sin) / KE
        return np.vstack((moment/rigidity, stretch*(load[0]*sin - weight*s*cos),
                          stretch*cos, stretch*sin))
    def ends(mid, support, load):
        return [mid[0], mid[2], mid[3], support[1], support[2]-D/2]
    s = np.linspace(0, half, 101)
    theta = np.arctan2(weight*s, h_guess)
    guess = np.vstack((theta, rigidity*weight*h_guess/(h_guess**2 + (weight*s)**2),
                       h_guess * (np.arcsinh(weight*s/h_guess)/weight + s/KE),
                       (np.hypot(h_guess, weight*s)-h_guess)/weight + weight*s**2/(2*KE)))
    sol = solve_bvp(ode, ends, s, guess, p=[h_guess], tol=1e-9)
    assert sol.success, sol.message
    x, y = sol.sol(np.linspace(0, half, 201))[2:]
    return sol.p[0], np.r_[D/2-x[:0:-1], D/2+x], np.r_[y[:0:-1], y]-y[-1]


def sag_cases():
    string = flexible_sag()
    refs = {"hinged-sag": string, "sag": elastic_sag(string[0])}
    rows, curves = [], {}
    for mode in ("hinged-sag", "sag"):
        horizontal, _, exact_y = refs[mode]
        for n in (32, 64):
            obs, points = gravity_run(mode, n, 10)
            final = points[-1]
            depth = -final[n//2, 1]
            tail = obs["time_s"] >= 7.5
            # At the fixed right endpoint the support opposes the reported
            # external load, which includes this endpoint's half-piece weight.
            reaction = obs["left_reaction_y_N"] - obs["right_smooth_y_N"]
            rows.append(dict(fixture=mode, pieces=n, step_us=10, depth_m=depth,
                             continuum_depth_m=-exact_y.min(), depth_error_mm=1000*(depth+exact_y.min()),
                             horizontal_N=-obs["left_reaction_x_N"][-1], continuum_horizontal_N=horizontal,
                             vertical_sum_N=reaction[-1], weight_N=RHO*G*L,
                             last_half_s_depth_range_mm=1000*np.ptp(points[tail, n//2, 1]),
                             last_half_s_max_speed_m_s=max(obs["max_speed_m_s"][tail])))
            curves[mode, n] = final
            # Verify settling over the final half-second and total weight balance.
            assert max(obs["max_speed_m_s"][tail]) < 1e-6
            np.testing.assert_allclose(reaction[tail], RHO*G*L, rtol=0, atol=1e-6)
            assert abs(depth + exact_y.min()) < .00015 and abs(rows[-1]["horizontal_N"]-horizontal) < .001
        assert abs(rows[-1]["depth_error_mm"]) < .35*abs(rows[-2]["depth_error_mm"])
    write_rows("sag.csv", rows)
    return curves, refs


def exact_vertical(n, time):
    """Exact-in-time solution of the axial, taut discrete SLS chain after a tip load step."""
    ds = L / n
    mass = np.full(n, RHO * ds)
    mass[-1] = TIP + RHO * ds / 2
    # Positive displacement points down. Difference maps moving node
    # displacements to edge extensions, with prescribed zero at the top.
    diff = np.eye(n) - np.eye(n, k=-1)
    strain = diff / ds
    acceleration = -diff.T / mass[:, None]
    # State [displacement, velocity, incremental dashpot strain, constant 1].
    a = np.zeros((3*n+1, 3*n+1))
    u, v, z = slice(0, n), slice(n, 2*n), slice(2*n, 3*n)
    a[u, v] = np.eye(n)
    a[v, u] = K0 * acceleration @ strain
    a[v, v] = CS * acceleration @ strain
    a[v, z] = -KM * acceleration
    a[2*n-1, -1] = PULL / mass[-1]
    a[z, u] = strain / TAU
    a[z, z] = -np.eye(n) / TAU
    dt = time[1] - time[0]
    np.testing.assert_allclose(np.diff(time), dt, atol=1e-14, rtol=0)
    advance = expm(a * dt)
    state = np.zeros(3*n+1)
    state[-1] = 1
    equilibrium = G * sum(mass)
    tension, tip_drop = [], []
    for _ in time:
        tension.append(equilibrium + (K0*state[0] + CS*state[n])/ds - KM*state[2*n])
        tip_drop.append(state[n-1])
        state = np.einsum("ij,j->i", advance, state)
    return np.array(tension), np.array(tip_drop)


def vertical_cases():
    references, traces, rows = {}, {}, []
    columns = {}
    for n, us in GRIDS:
        obs, points = gravity_run("vertical", n, us)
        t = obs["time_s"]
        if not columns:
            columns["time_s"] = t
        else:
            np.testing.assert_array_equal(t, columns["time_s"])
        if n not in references:
            references[n] = exact_vertical(n, t)
            columns[f"reference_{n}_N"] = references[n][0]
        exact_force, exact_drop = references[n]
        force = obs["top_tension_N"]
        columns[f"rust_{n}_{us}us_N"] = force
        drop = points[0, -1, 1] - points[:, -1, 1]
        force_error = force - exact_force
        assert min(obs["min_tension_N"]) > 0
        assert max(abs(force_error)) < .007 and max(abs(drop-exact_drop)) < 5e-7
        rows.append(dict(pieces=n, step_us=us, initial_N=force[0], peak_N=max(force),
                         peak_time_s=t[force.argmax()], reference_peak_N=max(exact_force),
                         reference_peak_time_s=t[exact_force.argmax()], min_piece_N=min(obs["min_tension_N"]),
                         force_rms_error_N=np.mean(force_error**2)**.5, max_force_error_N=max(abs(force_error)),
                         max_tip_error_um=1e6*max(abs(drop-exact_drop))))
        traces[n, us] = (t, force, exact_force)
        if us == 5:
            assert rows[-1]["force_rms_error_N"] < .51*rows[-2]["force_rms_error_N"]
    write_rows("vertical.csv", rows)
    with (DEST / "vertical-history.csv").open("w", encoding="utf-8", newline="") as stream:
        np.savetxt(stream, np.column_stack(list(columns.values())), fmt="%.12g",
                   delimiter=",", header=",".join(columns), comments="")
    return traces


def draw_tabletop(shapes):
    fig, axes = plt.subplots(2, 2, figsize=(9.2, 5), sharex=True, sharey=True)
    fig.subplots_adjust(left=.085, right=.985, bottom=.12, top=.80, wspace=.16, hspace=.23)
    for col, (case, title) in enumerate(CASES.items()):
        axes[0, col].set_title(title)
        for row, time_ms in enumerate([2400, 3000]):
            ax = axes[row, col]
            i = CHECKS.index(time_ms)
            for n, style, color in [(32, "-", "#236778"), (64, "--", "#b34c24")]:
                p = shapes[case][n, 10][i] * 100
                ax.plot(p[:, 0], p[:, 2], style, color=color, lw=2 if n == 32 else 1.6,
                        marker=".", markersize=2, label=f"{n} pieces")
            ax.scatter(p[[0, -1], 0], p[[0, -1], 2], c="#182d37", s=13, zorder=5)
            ax.set(xlim=(-2, 64), ylim=(-8, 26), aspect="equal",
                   xticks=[0, 20, 40, 60], yticks=[-5, 0, 10, 20])
            if col == 0:
                ax.set_ylabel("Lateral z (cm)")
            if row == 1:
                ax.set_xlabel("Along the jaw axis, x (cm)")
            ax.text(.98, .94, f"{time_ms/1000:.1f} s", ha="right", va="top",
                    transform=ax.transAxes, fontsize=9)
            panels(ax)
    fig.legend(*axes[0, 0].get_legend_handles_labels(), loc="upper center", ncol=2, frameon=False)
    fig.savefig(DEST / "tabletop-shapes.png", dpi=180, bbox_inches="tight")
    plt.close(fig)


def draw_gravity(curves, refs, traces):
    fig, (sag, force) = plt.subplots(1, 2, figsize=(10, 3.2), layout="constrained")
    _, x, y = refs["sag"]
    sag.plot(100*x, 100*y, color="#236778", lw=1.6, label="Rod equilibrium")
    p = curves["sag", 32]
    sag.plot(100*p[:, 0], 100*p[:, 1], "o", ms=3, mfc="none", color="#b34c24", label="Rust, 32 pieces")
    sag.plot([0, 50*D, 100*D], [0, -50*np.sqrt(L*L-D*D), 0], "--",
             lw=1, color="#727272", label="Initial shape")
    sag.set(title="Rope hanging under its own weight", xlabel="Across the span (cm)",
            ylabel="Height (cm)", aspect="equal", ylim=(-19, 3))
    sag.legend(loc="upper center", bbox_to_anchor=(.5, -.43), ncol=2, fontsize=8, frameon=False)
    t, measured, exact = traces[32, 10]
    force.plot(t, exact, color="#236778", label="Matrix exponential")
    force.plot(t[::10], measured[::10], "o", ms=3, mfc="none", color="#b34c24",
               label="Rust, every tenth sample")
    force.set(title="Vertical rope after a 20 N tip load step", xlabel="Time (s)",
              ylabel="Top-piece tension (N)", xlim=(0, .6))
    force.legend(frameon=False, loc="lower right", fontsize=8)
    for ax in (sag, force):
        panels(ax)
    fig.savefig(DEST / "gravity-checks.png", dpi=180)
    plt.close(fig)

    # Show the errors on a separate scale; on the force scale they overlap.
    plot = LatexPlot()
    for us, color, style in [(10, "sectionblue", "-"), (5, "tumOrange", "--")]:
        t, measured, exact = traces[32, us]
        plot.plot(t, 1000*(measured-exact), color=color, linewidth=.9, linestyle=style)
    plot.xlabel("Time (s)")
    plot.ylabel("Tension error (mN)")
    plot.tex_axes_at_lower_bounds()
    plot.xlim(0, .6)
    plot.ylim(-7, 7)
    plot.tex_xticks([0, .1, .2, .3, .4, .5, .6])
    plot.tex_yticks([-6, -3, 0, 3, 6])
    plot.tex_width(11)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(DEST / "vertical-error.tex"))
    plot.show_tex()


def main():
    DEST.mkdir(parents=True, exist_ok=True)
    draw_tabletop(tabletops())
    curves, refs = sag_cases()
    draw_gravity(curves, refs, vertical_cases())
    print(f"Refinement tables and figures written to {DEST.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
