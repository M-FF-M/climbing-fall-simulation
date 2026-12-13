# Four-draw gym fall with the IFT drop 4 rope

Open [the simulator](../../index.html), choose **Load from file** and select [gym-ift4-100fps.json](gym-ift4-100fps.json). The four-second replay contains 401 frames. Pause and use the frame arrows to advance by 10 ms. The climber starts 1.00 m above the **eye** of the last clipped draw. At about 0.75 s the catch starts lifting the belayer. The belayer reaches 1.662 m at 2.09 s, and the lowest recorded climber tie-in height is 1.484 m at 2.72 s.

## Route at release

The 10° overhang follows the default fall. Both people are 70 kg point masses released from rest. The belayer starts at the origin on the floor, 0.50 m horizontally from the wall. The climber starts at height 6.30 m and sideways offset +0.10 m, with 0.30 m horizontal clearance from the wall. The four 40 g carabiners swing on 0.20 m inextensible slings.

| Draw in rope order | Bolt height (m) | Eye height (m) | Sideways offset (m) | 3D distance from previous eye (m) |
|---|---:|---:|---:|---:|
| 1 | 2.90 | 2.70 | 0.00 | — |
| 2 | 3.75 | 3.55 | +0.08 | 0.867 |
| 3 | 4.60 | 4.40 | −0.05 | 0.873 |
| 4 | 5.50 | 5.30 | +0.10 | 0.926 |

With vertical coordinate `y`, each bolt lies at `x = −0.50 m + y tan(10°)`. Its eye starts vertically beneath it. EN 12572-1:2017 §4.1 limits the first protection point to 3.10 m. Its spacing limit is 1.00 m at heights up to 4 m and increases higher up. For permanent draws the distance is measured between the lower ends. The sideways and depth offsets are included in the tabulated spacings. [Standard, §4.1 and Figs. 1–2](https://preview.sist.si/sist-preview/38790/368add6ab62d4cf9a079c641174efc8d/SIST-EN-12572-1-2017.pdf#page=8)

## Rope and recording

The rope uses the power-law fit to both catches of the 8.9 mm IFT drop 4 specimen. The exporter reads the coefficients directly from the report. The initial 70 pieces span 6.559 m of unloaded rope, with 0.10 m slack distributed along the 6.459 m release contour. The adaptive mesh can split and merge pieces as rope passes the eyes. The density of 0.062 kg/m and the axial and transverse damping coefficients of 0.10 and 0.02 N·s come from the reference scene. Static and kinetic guide friction are both 0.125. Flexural rigidity is 0.0004 N·m² with a 20 mm effective bearing length at the eyes. These spatial parameters were not measured in the IFT axial test. [Specimen fit](../../docs/physics/rope-models/two-catches.csv) · [Same rope in the norm rig](../../scenarios/comparisons/ift-drop4/README.md)

Rust advances at a nominal 10 µs and records the 3D motion, rope vertices, sling shapes and forces. The legacy viewer uses its usual 50 ms window for averaged body forces. The saved `rustCapture.axial_fit` gives the actual material. The legacy configuration's `rope-model` field selects a JavaScript model if the user later starts a new fall.

## Reproduce

From the repository root with Python and Rust installed, run

```sh
python captures/rust-gym/export.py
```

The exporter builds the native example with Cargo, resolves the route without random offsets, and checks the bolt-to-wall distances, eye spacing, mass balance and initial slack. Every output frame is checked against the clock, the fixed bolts, sling endpoints and the clipping order. The archived five-draw configuration supplies the viewer's styling. [Release geometry and exporter](export.py) · [Native playback writer](../../crates/fall-core/examples/default_replay.rs)
