# An 80 cm rope pushed across a smooth table

The right fixture moves 20 cm toward the fixed left fixture. Both JavaScript SLS runs use the same rope, fixtures and drive. The first starts with a 1 mm bow toward positive `z`. The second starts with random sideways offsets of up to 1 mm in either direction. The images show the actual joints from above, with identical axes and scale. The square marks the fixed end and the circle the moving end. [Original 1 kHz capture](../tabletop.zip) · [Random-offset 1 kHz capture](../tabletop-random.zip)

| Push | Initial bow | Random initial offsets |
|---|---|---|
| 0 cm | ![Initial bow at 0 cm](push-00-cm.png) | ![Random offsets at 0 cm](random/push-00-cm.png) |
| 5 cm | ![Initial bow at 5 cm](push-05-cm.png) | ![Random offsets at 5 cm](random/push-05-cm.png) |
| 10 cm | ![Initial bow at 10 cm](push-10-cm.png) | ![Random offsets at 10 cm](random/push-10-cm.png) |
| 15 cm | ![Initial bow at 15 cm](push-15-cm.png) | ![Random offsets at 15 cm](random/push-15-cm.png) |
| 20 cm | ![Initial bow at 20 cm](push-20-cm.png) | ![Random offsets at 20 cm](random/push-20-cm.png) |

| Time (s) | Push (cm) | End separation (cm) | Bowed path (cm) | Random path (cm) | Bowed min / max z (cm) | Random min / max z (cm) |
|---:|---:|---:|---:|---:|---:|---:|
| 0.00 | 0 | 80 | 80.000 | 80.039 | 0.00 / 0.10 | −0.10 / 0.10 |
| 0.80 | 5 | 75 | 80.000 | 80.000 | 0.00 / 2.56 | 0.00 / 2.37 |
| 1.20 | 10 | 70 | 79.998 | 79.999 | −0.98 / 2.12 | −0.98 / 1.72 |
| 1.60 | 15 | 65 | 80.000 | 80.000 | −1.17 / 9.57 | −0.05 / 4.17 |
| 2.40 | 20 | 60 | 80.000 | 80.000 | −1.46 / 12.57 | 0.00 / 6.03 |

The path length is the sum of the 32 straight segments. In the first run, folds form near the fixtures and a broad bow develops later. The random start produces many smaller bends along the rope. Its greatest sideways offset at the end of the push is 6.03 cm, compared with 12.57 cm for the initial bow. By the end of the hold these offsets reach 6.53 and 13.12 cm, respectively. The JS rope permits axial compression and damps transverse motion. It has no elastic bending stiffness or rope self-contact. The folds are a baseline for comparing simulators. A photograph of the physical experiment would supply an independent shape reference.

## Fixture and reproduction

- The unloaded length and initial end separation are both 0.80 m. The 32 equal segments carry the same SLS settings as the falls, with 0.062 kg/m and a total rope mass of 49.6 g. The JS floor at `y = 0` supports the joints under gravity and allows frictionless horizontal motion. The end positions are prescribed and their tangents are free to rotate.
- In the original run the rope starts at rest. A perfectly straight rope would have no preferred sideways direction, so the interior joints start at `z = 0.001 sin(πx/0.80)` metres. The initial geometric path exceeds the unloaded length by about 3 µm. Each Maxwell arm starts relaxed at that local extension. Only the end motion is prescribed after release.
- In the random variant, each of the 31 interior joints gets one uniform draw in [−1, +1] mm and both endpoints stay on the axis. The generator starts at seed 61793 and runs only during setup. This draw gives 14 positive and 17 negative offsets, with 14 sign changes along the rope. The small zigzags add 0.39 mm to the initial geometric path. As in the original, every joint starts at rest and the Maxwell arms start relaxed at the actual local extensions. The ZIP stores the seed, exact offsets in the initial body coordinates, and the complete trajectory.
- The right jaw moves with a half-cosine displacement from rest to rest over 2.4 s, then holds for 0.6 s. The recorder supplies its position and velocity at each 10 µs world step. Every 100th step is saved, including step zero, for 3,001 frames. The simulator sources are from revision `f6c1992b7375b8c60143a41209c10f4c2af269c8`. Source hashes, exact initial coordinates, velocities, masses, segment rest lengths and dashpot extensions are in `tabletop-run.json`. [Recorder](../tabletop.cjs)
- The replay includes all 33 coordinates at each time. Load `tabletop-replay.json` through **Load from file** for the usual side views. The UI labels the two fixtures “belayer” and “climber”. The top-down figures above read the same replay. The CSV records span, path length, sideways extrema and the instantaneous horizontal force of the rope on the moving fixture. A positive force pushes that fixture toward increasing `x`. The UI's 50 ms force average is separate.

Run these commands from the repository root. The plotting commands need Matplotlib and can also read the published ZIPs directly.

```sh
python -B baselines/js-sls/capture.py tabletop
python -B baselines/js-sls/tabletop/plot.py
python -B baselines/js-sls/capture.py tabletop-random
python -B baselines/js-sls/tabletop/plot.py tabletop-random
```
