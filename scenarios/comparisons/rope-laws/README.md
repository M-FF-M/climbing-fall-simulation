# Two rope laws on the same five-draw fall

The fitted power law arrests the climber **0.266 m lower** than the signed standard linear solid (SLS). Its first rebound rises **0.173 m**, compared with **0.941 m** for the SLS. Peak climber force falls by **0.149 kN (5.8%)**. These are predictions for the same fall with the axial material and its associated internal state changed. [Handbook figure and guide loads](../../../docs/physics/physics.pdf#page=101)

## What goes into the comparison

Both Rust runs use the archived frictional five-draw release. The climber starts 8 m above the floor, both harness masses are 70 kg, and all five 40 g carabiners hang on 0.20 m slings. The rope has 9.45152 m of unloaded length and 0.10 m of added slack. Both runs use capstan coefficients of 0.125, axial and transverse damping coefficients of 0.10 and 0.02 N·s before division by unloaded length, and the same adaptive mesh. The five eyes divide 70 initial material segments into 75 elastic pieces. Both runs enable bending along the rope and at the eyes with rigidity 0.0004 N·m² and effective bearing length 0.020 m. The integration step is 10 µs, output is every 1 ms, and the duration is 3 s. [Resolved release](../../staggered.v2.json) · [Earlier SLS comparison with free hinges](../staggered/README.md)

The SLS uses 0.000079 N⁻¹ compliance, equilibrium fraction 0.6 and relaxation time 0.1 s. The fitted run reads the six D15j coefficients directly from the stored fit. Its threshold is two 80 kg test weights, its initially softened fraction is zero, and its 3D compression stiffness is 0.6 / 0.000079 N. At the compressed release this gives the same signed equilibrium forces as the SLS. The driver checks every recorded initial harness, passage, strand, eye and bolt channel. During the fall, the SLS has a signed Maxwell strain while the fitted law has one slowly recovering tensile strain and a piecewise change in recovery stiffness. [Fitted coefficients and calibration record](../../../captures/rust-default/synthetic-sls-power-law-fit.json)

The three synthetic targets were **5.412096 kN impact, 43.736249% dynamic elongation and 9.622288% static elongation**. The stored 1D fitter predicted them with model-minus-target residuals of +2.91 × 10⁻⁹ kN, −2.51 × 10⁻⁹ percentage points and 0 percentage points. The dynamic target is outside the catalogue range used by the fitter. E7 reuses that research fit without refitting it to the route. [Synthetic ratings](../../../baselines/js-sls/ratings.json)

## Catch and rebound

| Observable | Signed SLS | Fitted power law |
|---|---:|---:|
| Raw peak rope force on climber | 2.558 kN at 1.177 s | 2.409 kN at 1.086 s |
| First low point | 2.366 m at 1.288 s | 2.100 m at 1.395 s |
| First rebound apex | 3.308 m at 1.877 s | 2.272 m at 1.937 s |
| Rise from low point to apex | 0.941 m | 0.173 m |
| Peak belayer strand force, 1 ms samples | 1.321 kN | 1.270 kN |
| Net rope fed through top draw toward climber at low point | 2.153 m | 2.084 m |

Turning heights are above the floor. The first low point and apex are located from changes of sign of the climber's vertical velocity at solver cadence. The raw peak uses the smooth rope force on the climber (including damping and excluding gravity) at every nominal solver step through the first apex. The stored 1 kHz force traces have slightly lower sampled maxima. The configured 50 ms UI averaging window is separate.

The three ratings summarize two measurements in a severe drop and an equilibrium gauge measurement. They leave room for different force histories at the lower tensions in this fall. In particular, the fitted law carries retarded extension into unloading. Its recovery stiffness drops from 32.91 kN to 3.50 kN in pieces that pass the 1.57 kN threshold on rising tension. The much smaller rebound shows less energy returning to the climber as gravitational potential energy. It does not by itself separate energy dissipated in the material from motion elsewhere in the system.

## Hardware loads

Draws are numbered from belayer to climber. Peaks are taken separately for each channel from release through the respective first apex.

| Draw | Eye, SLS (kN) | Eye, fitted (kN) | Bolt, SLS (kN) | Bolt, fitted (kN) |
|---:|---:|---:|---:|---:|
| 1 | 0.709 | 0.639 | 0.714 | 0.641 |
| 2 | 1.080 | 1.095 | 1.082 | 1.094 |
| 3 | 1.302 | 1.222 | 1.304 | 1.223 |
| 4 | 1.349 | 1.293 | 1.347 | 1.287 |
| 5 | 4.214 | 3.986 | 4.211 | 3.979 |

The eye channel (`eye_N`) samples the magnitude of the rope force on the moving carabiner, including bending and damping. The bolt channel (`bolt_mean_N`) measures the magnitude of the vector impulse transmitted by the sling during the preceding 1 ms, divided by that interval. Peak bolt load decreases most at the top draw, by 0.232 kN. Draw 2 shows a small increase even though the climber's peak drops. The file also includes the two signed strand forces and their vector resultant (`rope_N`, omitting damping and bending, for comparison with the JS archive). [Paired histories](channels.csv.gz) · [Exact values, times and ratings residuals](summary.json)

## Reproduce

Run from the repository root with Python and the Rust toolchain installed. The plotting command uses the handbook's Python environment.

```sh
python -B scenarios/compare_materials.py
python -B docs/physics/plots/material_comparison.py
```

The first command runs both laws and writes 3,001 paired frames and the event summary. Both inputs use the same validated release object. The second regenerates the handbook graphs and load table from the saved results.
