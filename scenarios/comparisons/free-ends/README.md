# Four draw exits under the rope's own weight

To watch the E5 reference bending run in the current UI, select **Load from file** and open the [100 FPS Rust replay](../../../captures/rust-free-ends/free-ends-bending-100fps.json). [Playback and reproduction](../../../captures/rust-free-ends/README.md)

The 70 kg belayer starts on the floor. A 6.300 m strand hangs down toward the belayer and a 0.351 m bare tail hangs beyond the top eye. The 25° overhanging route traverses sideways between draws 2 and 3. Each 40 g carabiner hangs on a 0.20 m sling. Both engines use zero added slack, capstan coefficients of 0.125, and the same signed SLS and segment damping. All four Rust runs and the archived JS run keep the belayer at exactly 0 m throughout the 12 s simulation. [Archived release](../../free-ends.v3.json) · [JS capture and route dimensions](../../../baselines/js-sls/README.md) · [Handbook overlays](../../../docs/physics/physics.pdf#page=97)

## Clearance and floor contact

Times are in seconds from release. Draws are numbered from belayer to free tip. Each column gives the loss of that guide from the rope path or the first contact of the tip with the floor.

| Engine and settings | Draw 4 | Draw 3 | Draw 2 | Draw 1 | Tip on floor |
|---|---:|---:|---:|---:|---:|
| JS archive, 56 segments, 10 µs | 0.47151 | 2.35728 | 3.70301 | 5.54747 | 7.72837 |
| Rust free hinges, 56 segments, 10 µs | 0.34095 | 1.35607 | 1.87916 | 2.73209 | 3.61896 |
| Rust with bending, 56 segments, 10 µs | 0.34110 | 1.33326 | 2.09546 | 2.99936 | 3.80749 |
| Rust with bending, 56 segments, 5 µs | 0.34257 | 1.35858 | 2.04543 | 2.76555 | 3.60683 |
| Rust with bending, 112 segments, 10 µs | 0.33958 | 1.35329 | 1.92474 | 2.66458 | 3.47740 |

JS reports the first 10 µs step on which a draw has disappeared, and the first step on which the tip reaches floor height. Rust reports the localized event time within the nominal step. The 1 ms frame clock is used for shapes and time histories. The millisecond nearest an event can lie before or after it.

At 56 segments and 10 µs, adding bending delays the last exit by **0.267 s**. With bending active, halving the step advances the last exit by **0.234 s**, and doubling the mesh at the original step advances it by **0.335 s**. The first exit stays within 3 ms across all four Rust settings. Later exits and the final landing show considerably more numerical sensitivity. The 3.48–3.81 s Rust landing times are all well before the JS landing at 7.73 s. There is no experimental landing time for this route.

### What the two engines release

The JS threshold is 1% of the original piece spacing, about **2.13 mm** for this mesh. When the remaining material interval at the last eye is shorter than that threshold, the tip may pass if its body mass is at most 1.2 times the terminal segment's mass. Rust assigns the tip the explicit `Bare` end condition. It follows the unloaded length of the entire exterior strand and the outward passage speed to localize and clear the eye. A slack loop can bring a tip close to an eye while material still hangs beyond it.

A positive cutoff on an identical outward trajectory would release JS earlier. Here JS releases later, so the trajectories leading to the eyes also differ. JS and Rust use different effective masses for guide sliding, different remeshing rules and different sling mechanics. The refinements isolate the effects of changing the Rust step or initial mesh. They do not determine the contribution of each engine difference to the JS–Rust gap. [JS segment update](../../../resources/physics-engine/physics.js) · [Rust end arrival](../../../crates/fall-core/src/world/rope_end.rs)

### Release geometry, mass and bending

The native start preserves all 57 archived material points. Four eyes split the 56 original segments into 60 elastic intervals. The full unloaded length is **11.938150274 m**, with **0.740165317 kg** of rope. Of that mass, 2 g belongs to the bare tip. The importer takes those 2 g from its last adjacent joint, as the JS recorder did. The refined run places 112 material segments along the same resolved route, preserves all original material points and eyes, and assigns the same 2 g to the tip.

The free-hinge control uses zero flexural rigidity throughout. The three bending runs use **0.0004 N·m²** along the rope and across the guides with the 20 mm effective bearing length from Phase E0. Each run uses the archived SLS equilibrium fraction 0.6, relaxation time 0.1 s, compliance 7.9 × 10⁻⁵ N⁻¹, axial damping 0.1 N·s and transverse damping 0.02 N·s.

On a bare exit Rust now sums the mass shares of the rope pieces that still touch the released eye. Before this correction, accumulated floating-point error made the inferred remaining rope mass slightly negative in the traverse. One run rejected a residual of −1.38 × 10⁻¹⁵ kg. The regression test releases one rope from an eye that also carries a second rope and checks the surviving mass. All four reported runs used the usual core stepping and event localization. [Release regression](../../../crates/fall-core/tests/rope_release.rs)

## Files and reproduction

- [summary.json](summary.json) contains the physics-cadence exit times, tip landing and belayer height range. `hinge` and `bend` use the reference mesh and step. `half-step` and `fine` independently change the reference bending run's step and mesh.
- [channels.csv.gz](channels.csv.gz) pairs the five runs at every millisecond. It contains the tip's three coordinates, belayer height, number of threaded draws, raw signed belayer strand tension, and the trailing 50 ms average of the magnitude of the applied body force on the belayer. This last quantity includes gravity and excludes the floor reaction. JS supplies the archived UI average. Rust weights the smooth body load reported for each nominal step by its duration and combines the last fifty 1 ms bins. If the solver subdivides a nominal step, its reported load comes from the first force evaluation. Both averages start at zero at release and extend the first load backward while filling the window.
- [centrelines.json](centrelines.json) records the full ordered 3D polylines, from belayer to tip, at nine synchronized frames. The keys are elapsed milliseconds. The handbook projects them onto sideways position and height at 1.5, 3 and 5 s. Draw count and rope geometry can differ even when the two tip heights are close.

The largest 50 ms belayer body-force readings are 691.80 N in JS and 692.13 N in the reference Rust bending run, including 686.49 N of belayer weight. The floor holds the belayer at zero height in both cases.

Run these commands from the repository root with Python, Node.js and the installed Rust toolchain on the path. The plot driver uses the handbook's Python plotting dependencies.

```sh
python -B scenarios/check_default.py free-ends
python -B scenarios/compare_traverse.py
python -B docs/physics/plots/traverse_comparison.py
```

The release check compares native geometry, mass, Maxwell history, and signed strand and guide forces against the archived first frame. Add `--regenerate` to the release check to rebuild the 56-segment input. The comparison reconstructs the independent 112-segment input from the same archived coordinates. [JS importer](../../from-sls-archive.cjs) · [Rust sampler](../../../crates/fall-core/examples/free_traverse.rs)
