# How the rope responds to a finer mesh and time step

The smooth tabletop bow gives nearly the same shape on 32 and 64 pieces. The rope with random initial offsets can take a different path through the same 20 cm push. Both ropes preserve their contour length closely. Separate hanging and vertical tests compare the same 3D world against calculable equilibria and a force history. [Physics handbook](../../physics.pdf#page=39)

## Tabletop push

Each archived starting polygon is used four times, combining 32 or 64 pieces with a 10 or 5 µs step. The fine mesh bisects every original edge. Positions and velocities at the new nodes are interpolated, and the 49.6 g total rope mass is redistributed using the archived jaw mass convention. This preserves the initial shape and each edge's axial strain without drawing additional random numbers. Each run uses the archived SLS coefficients, initially relaxed Maxwell arms, stretch and transverse dampers, a frictionless floor and bending rigidity of 0.0004 N·m². The right jaw pushes for 2.4 s, then holds for 0.6 s. Forces and positions are sampled together every millisecond without averaging. [Baseline comparison and inputs](../README.md)

![Top-down views of the two meshes at the end of the push and hold](tabletop-shapes.png)

| Start | Pieces | Lateral range at full push (cm) | Largest turn | Peak curvature (m⁻¹) | Mean outward force during hold (mN) |
|---|---:|---:|---:|---:|---:|
| Bow | 32 | 0 to 23.34 | 5.80° | 4.05 | 6.80 |
| Bow | 64 | 0 to 23.35 | 2.92° | 4.08 | 6.81 |
| Random offsets | 32 | 0 to 23.01 | 7.84° | 5.48 | 6.78 |
| Random offsets | 64 | −5.85 to 17.23 | 6.10° | 8.53 | 24.61 |

The table uses the 10 µs physics step. The turn is the unsigned angle θ between consecutive edges, with zero for a straight continuation. Dividing 2 tan(θ/2) by the unloaded piece length gives curvature, which can be compared across meshes. The holding force averages the signed force over the full 0.6 s by the trapezoidal rule. In every run the curved path exceeds the 60 cm jaw span by 20 cm to within 2.2 µm at full push. [Six checkpoints for all eight runs](tabletop-checkpoints.csv)

| Change, holding the other setting fixed | Maximum motion difference, bow | Maximum motion difference, random |
|---|---:|---:|
| 10 → 5 µs on 32 pieces | 0.00075 mm | 0.0375 mm |
| 10 → 5 µs on 64 pieces | 0.00155 mm | 0.0813 mm |
| 32 → 64 pieces at 10 µs | 2.53 mm | 173.70 mm |

Each entry is the largest distance between corresponding material points across all 3,001 saved frames. For mesh comparisons the coarse edge is interpolated at its midpoint. At the end of the push alone, the discrepancies are 0.46 mm for the smooth bow and 173.58 mm for the random start. By 3 s the finer random rope still crosses the jaw axis, while the coarse mesh bows to one side. [Full-history comparison statistics, including jaw force](tabletop-comparison.csv)

Midpoint subdivision retains each original corner and inserts a straight joint next to it. The length represented by an old joint halves, so its discrete bending energy doubles for the same turn. The random polygon starts with 0.739 mJ on 32 pieces and 1.478 mJ on 64. The smooth bow starts with only 0.000019 and 0.000038 mJ. The archive cannot resolve the curvature or energy between its nodes. This provides one reason the same visible random polygon can evolve differently when refined. These runs do not establish which path a physical rope would follow.

## Gravity and tension checks

![Hanging rope and measured top-piece tension with independent predictions](gravity-checks.png)

**Hanging sag.** The 0.8 m rope starts in a V between level supports 0.72 m apart, both free to rotate. A separate continuum calculation uses an extensible catenary for free hinges and the equilibrium equations of a planar elastic rod for finite rigidity. Rust advances 8 s at 10 µs and samples every 10 ms. During the final half-second all sampled node speeds are below 4 × 10⁻¹² m/s. The two vertical support reactions sum to the 0.4864272 N rope weight. [Sag, reactions and settling checks](sag.csv)

| Midpoint depth (mm) | Continuum | 32 pieces | 64 pieces |
|---|---:|---:|---:|
| Free hinges | 152.600 | 152.674 | 152.619 |
| Elastic bending | 153.036 | 153.105 | 153.053 |

**Taut vertical rope.** A 5 kg tip mass initially hangs in equilibrium. A further 20 N is applied downwards at time zero. We compare the tension transmitted by the first piece, including axial damping, at all 601 unfiltered samples over 0.6 s. Every piece remains in tension. A matrix exponential solves the linear equations of each discrete mesh independently of the Rust stepping rule. On 32 pieces, Rust gives a first peak of 87.6808 N at 56 ms for the 10 µs step, against 87.6806 N at the same sample in the reference. On both meshes, halving the step reduces the full-history RMS tension error from 3.51 to 1.75 mN and the maximum tip displacement error from 0.36 to 0.18 µm. [1 kHz force traces](vertical-history.csv) · [Force and displacement errors](vertical.csv)

## Reproduction

From the repository root, with Cargo, Python, NumPy, SciPy and Matplotlib available, run

```sh
python -B docs/physics/plots/rope_refinement.py
```

The driver reads both archived initial states, runs the native tabletop and hanging fixtures, calculates the independent gravity references and regenerates these tables and figures. The complete native coordinates and unfiltered loads are written under `target/tabletop/`. The SciPy solvers are used only for the offline comparisons. [Figure driver and reference equations](../../plots/rope_refinement.py) · [Native gravity fixtures](../../../../crates/fall-core/examples/hanging_rope.rs)
