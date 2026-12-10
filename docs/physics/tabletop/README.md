# Pushing an 80 cm rope across a table

The right jaw moves 20 cm towards the left jaw over 2.4 s, then holds for 0.6 s. The solid line is the archived JavaScript rope. The dashed line is the Rust rope with the same signed standard linear solid (SLS) and an elastic bending rigidity of 0.0004 N·m². Each panel connects the 33 actual nodes, at the same scale along both axes. Both traces start at the same coordinates. [Original fixtures and JavaScript captures](../../../baselines/js-sls/tabletop/README.md)

![Top-down overlays for both initial shapes at 0, 5, 10, 15 and 20 cm of jaw travel](centrelines.png)

The overlays on this page use the archived 32 pieces. Doubling the mesh resolution has little effect on the smooth bow but changes which way the random rope bends. [Mesh and time-step comparisons, hanging sag and vertical force](refinement/README.md)

### Where the shortening goes

At full travel the jaws are 60 cm apart. All four displayed ropes still measure within 0.7 µm of their 80 cm unloaded contour. The freely hinged rope can double back over one joint. Elastic bending costs energy that grows with the turning angle, so the Rust rope takes up the shortening over many joints and develops a wider bow. The random offsets produce an asymmetric bow early in the push. During the hold the sideways extent approaches that of the smooth start.

| Initial shape | Run | Lateral range at 2.4 s (cm) | Largest turn at 2.4 s | Lateral range at 3.0 s (cm) | Largest turn at 3.0 s |
|---|---|---:|---:|---:|---:|
| Smooth bow | JavaScript | −1.46 to 12.57 | 140.5° | −0.99 to 13.12 | 151.6° |
| Smooth bow | Rust, elastic bending | 0 to 23.34 | 5.8° | 0 to 23.39 | 5.9° |
| Random offsets | JavaScript | 0 to 6.03 | 140.7° | 0 to 6.53 | 132.1° |
| Random offsets | Rust, elastic bending | 0 to 23.01 | 7.8° | 0 to 23.32 | 6.5° |

Contour length is the sum of all 32 straight edge lengths. A turn is the unsigned angle between consecutive edges oriented from left to right, with 0° for a straight continuation and 180° for a reversal. The CSVs include the minimum and maximum signed lateral coordinates and the largest turn for each case. [Five push positions and end of hold](checkpoints.csv) · [Full 1 kHz histories, gzip CSV](histories.csv.gz)

### What the jaw feels

The sign is the force of the rope **on the moving jaw**. Positive force pushes it towards increasing x, opposing the imposed shortening. The top panels use newtons for the entire push and hold. The bottom panels enlarge the shaded hold in millinewtons. Every line uses the instantaneous force sampled at 1 kHz.

![Signed horizontal jaw force through the push, with a second view of the hold](jaw-force.png)

The bowed and random starts give mean outward forces of **6.80 and 6.78 mN** during the hold with elastic bending. The corresponding JavaScript means are **0.18 and 0.25 mN**. These means integrate the signed samples over 2.4–3.0 s with the trapezoidal rule. The elastic rope continues to push on the jaw because straightening it would release stored bending energy. This is a comparison between two simulations. A physical tabletop contour or a measured jaw force would help determine an appropriate rigidity for a particular rope. [Bending-energy derivation](../rope-bending.tex)

### Matching the inputs and checking the comparison

- Both meshes use the archived 33 initial positions, velocities and nodal masses. The complete rope weighs 49.6 g. The first and last free nodes carry 2.325 g each, the other free nodes 1.55 g each, and the prescribed jaws carry zero. The initial Maxwell extension is equilibrated at each piece's actual strain. The JavaScript rest lengths differ from the uniform Rust value of 25 mm by less than 10⁻¹⁶ m.
- Axial compliance is 0.079 mm/m per N (0.000079 N⁻¹), equilibrium stiffness fraction 0.6 and relaxation time 0.1 s. The stretch and transverse damping coefficients are 0.1 and 0.02 N·s. Both simulations use gravity of 9.807 m/s² and a frictionless floor at y = 0. All free nodes remained on the table.
- The jaw follows the same half-cosine trajectory, with positions and velocities prescribed at each 10 µs step. Both runs span 3 s. Forces and positions are sampled together every 1 ms with zero force-averaging interval. In Rust a zero-duration load evaluation at each output time reads the force on the accepted geometry, including the bending and damping terms.
- An additional Rust run uses the same inputs with freely hinged joints. Across all nodes and all 3,001 frames, its maximum position discrepancy from JavaScript is **0.028 µm** for the bow and **0.109 µm** for the random offsets. Maximum signed-force discrepancies in magnitude are **0.0431 mN** and **0.0047 mN**. Rust integrates Maxwell relaxation exactly at held strain over a step, while JavaScript uses an Euler update. The two controls are available as `hinged` in the CSVs. Only bending rigidity changes between the two Rust runs.

### Reproducing the figures

From the repository root, with Cargo, Python, NumPy and Matplotlib installed, run

```sh
python -B docs/physics/plots/tabletop.py
```

The driver reads both published ZIPs and runs the native recorder four times. It checks all initial coordinates, every sampled jaw position, the floor height and the freely hinged control. It regenerates the figures and the two CSV tables. Full Rust node coordinates and jaw forces for all 3,001 samples are written to `target/tabletop/`. [Figure driver](../plots/tabletop.py) · [Native recorder](../../../crates/fall-core/examples/tabletop.rs)
