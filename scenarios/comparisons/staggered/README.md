# Five staggered quickdraws with and without friction

A 70 kg climber falls from 8 m on 9.45152 m of unloaded signed SLS rope with 0.1 m of initial slack and a 70 kg belayer. Five 40 g carabiners hang on 0.2 m slings along an overhanging wall. The two releases share every coordinate, velocity, rope property and mount. Only the static and kinetic capstan coefficients change, together, from 0.125 to zero. The initial 70 JS material segments give 75 elastic pieces after subdivision at the eyes. Both engines use a 10 µs nominal step, a 1 ms capture interval and the archived segment damping, with zero flexural rigidity. [Frictional input](../../staggered.v2.json) · [Frictionless input](../../staggered-frictionless.v2.json) · [Handbook overlays](../../../docs/physics/physics.pdf#page=96)

## First catch

The low point is the first upward crossing of zero vertical velocity at physics cadence. Peak forces are the largest 1 ms samples between release and each engine's first rebound apex. The climber value includes rope damping and excludes gravity. The belayer value is the signed material tension in its adjacent strand. The paired files also include the climber strand tension.

| Capstan coefficient | Engine | First low point (m above floor) | Time (s) | Peak climber rope force (kN) | Peak belayer tension (kN) |
|---|---|---:|---:|---:|---:|
| 0.125 | JS | 2.331 | 1.29142 | 2.551 | 1.321 |
| 0.125 | Rust | 2.375 | 1.28834 | 2.554 | 1.327 |
| 0 | JS | 1.559 | 1.57637 | 2.092 | 2.074 |
| 0 | Rust | 1.390 | 1.52712 | 2.153 | 2.146 |

With friction, Rust catches the climber 4.4 cm higher than JS. With free passage, it catches the climber 16.9 cm lower. Both engines show how friction limits the length of rope fed to the falling climber, raises the first low point, increases the peak climber force and reduces the peak tension at the belayer.

## Passage and loads along the route

Draws are numbered from belayer to climber. Passage is the change in material coordinate, $s_i(0)-s_i(t)$, where $s_i$ is the cumulative unloaded length from the belayer to eye $i$. Positive values mean net transfer toward the climber. Read each value from the frame nearest that engine's first low point. Values in each pair are **JS / Rust**.

| Draw | Passage at μ = 0.125 (m) | Passage at μ = 0 (m) |
|---|---:|---:|
| 1 | 0.389 / 0.376 | 0.916 / 0.904 |
| 2 | 0.762 / 0.739 | 1.478 / 1.467 |
| 3 | 1.192 / 1.172 | 1.956 / 1.983 |
| 4 | 1.646 / 1.625 | 2.435 / 2.489 |
| 5 | 2.176 / 2.148 | 2.971 / 3.025 |

| Draw | Peak eye, μ = 0.125 (kN) | Peak bolt, μ = 0.125 (kN) | Peak eye, μ = 0 (kN) | Peak bolt, μ = 0 (kN) |
|---|---:|---:|---:|---:|
| 1 | 0.737 / 0.701 | 0.737 / 0.700 | 4.404 / 4.111 | 3.845 / 4.113 |
| 2 | 1.116 / 1.114 | 1.115 / 1.114 | 1.671 / 1.849 | 1.690 / 1.846 |
| 3 | 1.307 / 1.288 | 1.306 / 1.289 | 1.982 / 1.725 | 1.950 / 1.719 |
| 4 | 1.366 / 1.381 | 1.366 / 1.374 | 2.960 / 1.603 | 2.007 / 1.601 |
| 5 | 4.206 / 4.236 | 4.211 / 4.234 | 4.392 / 3.982 | 3.910 / 3.986 |

The **eye load** is the magnitude of the vector sum of the two signed material tensions acting along the outgoing directions from the eye. This is the archived carabiner channel, which excludes velocity damping. The **bolt load** is the magnitude of the total sling impulse vector delivered to the fixed support during the preceding 1 ms, divided by 1 ms. The release sample has zero elapsed time and is stored as zero. Each channel has its own maximum. Brief bolt-force spikes contribute to the bin in proportion to their impulse. The UI's separate force average spans 50 ms.

The JS archive contains eye forces and omits the support reaction. The supplemental recorder observes the same physics code and resolved input. It adds the smooth bolt force times each step and the opposite of the eye's momentum change during the sling's radial velocity correction. The separate positional correction defines no impulse. The comparison checks both harness heights and climber strand tension against the archive at all 3001 frames. JS models the sling with three elastic pieces and a hard stop 5 mm beyond its nominal length. Rust sums the constraint impulse of its massless, inextensible sling at the nominal length. [JS recorder](../../staggered-bolts.cjs) · [Native sampler](../../../crates/fall-core/examples/scenario_fall.rs)

## Data and reproduction

[Frictional paired CSV](frictional.csv.gz) and [frictionless paired CSV](frictionless.csv.gz) contain all 3001 frames over 3 s. The column prefixes identify each engine. Each draw has passage, both signed strand tensions, eye load and bolt load. The [summary](summary.json) gives the turning points, passage sampling times and individual peak times at full precision.

From the repository root, with Python, Node.js and Rust on the path, run

```sh
python -B scenarios/check_default.py staggered
python -B scenarios/check_default.py staggered-frictionless
python -B scenarios/compare_staggered.py
python -B docs/physics/plots/staggered_comparison.py
```

The two release checks compare native geometry, sling anchors, masses, material history and initial forces with the archived JS frames. The comparison also checks that only guide friction differs between the two physical inputs. The plot driver uses the handbook's existing Python plotting dependencies. [Original JS captures](../../../baselines/js-sls/README.md)
