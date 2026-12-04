# JavaScript SLS reference runs

These are captures of the repository's JavaScript standard linear solid (SLS) simulator. All use the same rope compliance of **0.079 × 10⁻³ N⁻¹** and record a sample every **1 ms (1,000 FPS)**. The synthetic manufacturer ratings for this rope are **5.412 kN impact force, 43.736% dynamic elongation and 9.622% static elongation**. The first-visit default fall is a good starting point for playback. [Machine-readable ratings](ratings.json)

## View a capture in the simulator

1. Download one ZIP from the table and extract it.
2. Open the repository's `index.html` in a browser. On the first setup screen, use **Load from file** and choose the extracted **`*-replay.json`**. The animation and graphs open directly. [Local simulator](../../index.html)
3. Use the playback controls to slow down or step through the catch. **Change displayed graphs / views** includes heights and force versus elongation. The accompanying `*-run.json` contains inputs and diagnostics for analysis.

| Archive | Recorded time | What to look for |
|---|---:|---|
| [Default fall](default-fall.zip) | 4 s | First-visit setup with 70 kg climber, 70 kg moving belayer and three draws. Peak rope force on the climber is 2.476 kN. |
| [UIAA-style fall](uiaa-fall.zip) | 4 s | The UI's 80 kg norm-fall preset with a fixed anchor and one fixed draw. The force peaks before the lowest position. |
| [80 kg hanging reference](uiaa-hanging.zip) | 12 s | The same rope length, anchor and draw as the norm fall. The long strand starts vertically below the draw. Settling gives the datum for dynamic elongation. |
| [Static elongation](static-elongation.zip) | 940 s | The CSV covers the complete preload, rest and gauge readings. The included 14 s replay shows the final 5-to-80 kg loading ramp, starting at test time 868 s. |
| [Staggered draws](staggered.zip) | 3 s | Five moving carabiners on 0.2 m slings with alternating lateral offsets and friction coefficient 0.125. Peak rope force on the climber is 2.556 kN. |
| [Same draws, zero friction](staggered-frictionless.zip) | 3 s | Identical resolved coordinates, masses, slack and material. With zero carabiner friction the climber reaches 1.56 m on the first catch, compared with 2.33 m in the frictional case. |
| [Free rope end on an overhanging traverse](free-ends.zip) | 12 s | With the belayer standing on the ground, the rope slips through all four quickdraws under its own weight. The bare tip clears draws **4, 3, 2 and 1** at **0.47151, 2.35728, 3.70301 and 5.54747 s**, then reaches the floor at **7.72837 s**. |
| [Tabletop push](tabletop.zip) | 3 s | An 80 cm rope starts nearly straight on a frictionless horizontal table. One fixture pushes 20 cm over 2.4 s and holds. [Five top-down images, fixture and CSV definitions](tabletop/README.md) |
| [Tabletop push with random sideways offsets](tabletop-random.zip) | 3 s | Same fixture and motion. Each interior joint starts up to 1 mm to either side of the axis. [Five side-by-side comparisons](tabletop/README.md) |

Playback uses the saved trajectory. The UI reconstructs its setup summary from form fields and adds fresh position jitter there. For exact numerical comparisons use the archived resolved input and frames. In the free-end replay, “climber” labels the bare rope tip and “belayer” is the 70 kg belayer attached at the other end. In the static replay, those labels identify the moving and fixed test fixtures. The static viewer clock starts at zero for the selected window.

## How the ratings were obtained

- **Impact force.** At each 10 µs physics step, take the magnitude of the rope force on the 80 kg mass by subtracting gravity vectorially from its assembled force. The raw first-arrest maximum was **5.4263 kN at 1.18758 s**. Apply the report's centred Gaussian filter to the 1 kHz trace (3 ms standard deviation, truncated at ±12 ms) to obtain **5.4121 kN at 1.186 s**. The UI's 50 ms average of net body force and its end-segment tension have different definitions. [Measurement filter](../../measurements/drop_fit/README.md)
- **Dynamic elongation.** Use upward-positive world heights. The mass settled at −2.308108 m in the independent hanging run, varying by 0.0033 mm over its last second. It reached −3.566811 m on the first catch at 1.21843 s. The hanging reference length is the vertical distance from the draw to the hanging mass plus the actual 0.309831 m fixed side, totalling 2.877939 m. Thus the extra descent divided by that length is **43.736%**. The JS preset approximates the rig using a point draw with friction and omits the physical knot, bollard and guided mass. This synthetic result exceeds the existing catalogue fitter's 40% dynamic-elongation input limit. Preserve it for engine comparisons. [Rating convention](../../measurements/drop_fit/README.md#calibration-from-manufacturer-ratings) · [Fitter input range](../../measurements/drop_fit/ratings.py)
- **Static elongation.** Drive a 1.5 m vertical specimen of the actual JS material under prescribed axial load. Ramp to 80 kg over 10 s, hold for 180 s, unload over 10 s, rest for 600 s, ramp to 5 kg over 10 s and hold for 60 s. Mark a 1 m gauge at that reading, then ramp to 80 kg over 10 s and hold for 60 s. Jaw separations at the two readings are 1.5096844 m and 1.6549506 m. Because the strain is uniform, the same gauge now spans 1.0962229 m. The recorder calls the JS spring's own viscous update every 1 ms and sets the jaw position to satisfy the applied load. This represents a force-controlled test machine with negligible specimen weight and fixture inertia. [Repository copy of EN 892, §5.5](../../measurements/UIAANormFall_BS_EN_892_2012.pdf) · [Static recorder](static.cjs)

## Read the comparison data

Each archive contains three files with the case name as a prefix.

- **`replay.json`** contains the viewer's configuration and timestamped frames, including rope and sling shapes. Fall replays include all captured frames from release. The static replay covers the loading window identified above.
- **`run.json`** records solver and capture settings, Node version and source hashes. Dynamic cases include the resolved geometry after jitter, initial rope-body positions, velocities and masses, integration-step force peaks, and clip exits. The static run includes the load schedule and gauge readings. The legacy form's unused manufacturer-entry defaults may appear in the configuration. The captures use direct compliance input, and the derived ratings are in `ratings.json`.
- **`channels.csv`** contains the complete 1 kHz numerical trace. Fall times are in seconds. End-span tensions are the signed SLS spring forces in the spans adjoining the ends. For each draw, `material_m` is the accumulated unstretched length from the belayer end to that draw. Subtract its initial value to obtain signed rope passage. Incoming and outgoing tensions follow rope order from belayer to climber. The three force components give the vector sum of those strand tensions on the carabiner, in world axes. Empty draw columns mean the end has cleared that draw. The static CSV uses integer milliseconds and includes applied mass equivalent, jaw separation, actual tension, viscous extension and stored elastic energy. Multiply jaw separation by the recorded `gaugeFraction` to recover gauge length at any time.

The falls and tabletop run use a 10 µs step and capture every 100th step, including step zero. The falls use 70 initial segments, except for 56 in the free-end case. The tabletop uses 32. The common rope settings are 0.062 kg/m, bend damping 0.02, stretch damping 0.1, SLS spring split 0.6 and relaxation time 0.1 s. The default and both staggered falls use 0.1 m slack. The norm, hanging and free-end cases use zero initial slack. In the falls, clip changes and reported force extrema are recorded at integration cadence.

### Free-end route

The wall overhangs by 25° from vertical. The table gives the configured bolt heights above the floor and sideways positions, in order from the belayer toward the bare tip. The archived resolved input includes the small seeded positional offsets.

| Draw | Bolt height (m) | Sideways position (m) |
|---|---:|---:|
| 1 | 6.50 | 0.00 |
| 2 | 8.00 | 0.45 |
| 3 | 8.25 | 2.05 |
| 4 | 10.00 | 2.30 |

Draws 2 and 3 form the traverse. Each carabiner hangs from a 0.20 m sling with rope friction coefficient 0.125. At release, 6.300 m of rope hangs between the bottom carabiner and the grounded belayer, and a 0.351 m bare tail hangs from the top carabiner. The rope and belayer start at rest with zero added slack. The bare tip carries 2 g taken from the adjacent joint, giving a total rope mass of 0.740165 kg.

The recorder checks the belayer's height after every 10 µs physics step. Both extrema were exactly floor level (0 m) for all 12 s, so gravity did zero work on the belayer. The rope itself started with 39.89 J of gravitational potential energy above the floor. By the 7.729 s replay frame, every rope point was on the floor and stayed there through the last frame. The archive's `run.json` records the four exits in `events` and the belayer height range and first tip contact in `ground`. The legacy engine uses a short remaining span and an endpoint-mass threshold to declare each exit, so the precise release times depend on the model and mesh.

## Reproduce the capture

The original seven captures used the JavaScript engine at repository revision `dffbfdc4e35702f6404fb44fcc870e41ebfd3b7f`, simulator version 1.2.0. The tabletop run uses the revision listed in its [fixture notes](tabletop/README.md). The recorder loads the checked-out scripts and writes their hashes. Run it from the repository root with Node.js 18.18.2 and Python 3.12 to reproduce the captures.

```sh
python -B baselines/js-sls/capture.py
```

Pass one or more case names to rebuild individual archives, for example `python -B baselines/js-sls/capture.py free-ends`. The two staggered cases share the same setup seed. Recompute the ratings from the saved curves without running the simulator with `python -B baselines/js-sls/ratings.py`.

To view another part of the static history, export the interval in seconds and load the output file through **Load from file**. For example, this shows the initial preload. Short windows keep playback memory use modest.

```sh
python -B baselines/js-sls/static_view.py 0 15 static-preload.json
```

## Check the adapter against the saved falls

Extract `default-fall.zip` and `free-ends.zip` into a temporary directory, keeping each `*-replay.json` beside its `*-run.json`. From the repository root, pass the run paths to the read-only checker. This example assumes both archives were extracted into `captures/`.

```sh
node baselines/js-sls/check-archives.cjs captures/default-fall-run.json captures/free-ends-run.json
```

The checker runs the JavaScript adapter from each archived resolved setup, including the free tip's recorded mass distribution. It compares all three coordinates of both rope ends every 100 physics steps, matching the archive's 1 ms cadence. It checks peak rope force on the climber-side end at every step. For the free end it also checks draw exit order and times, belayer height and the first tip contact with the floor.

## Fixed-extension material reference

Run `node baselines/js-sls/sls-hold.cjs` from the repository root to regenerate the [force and energy fixture](../../crates/fall-core/tests/data/js-sls-hold.csv). The recorder stretches a relaxed 2 m specimen to 2.2 m and holds it for 0.5 s using the same JS SLS parameters as the falls. It advances the material every 10 µs and records every 10 ms, including the instantaneous load at time zero. The [Rust material check](../../crates/fall-core/tests/sls.rs) reads the fixture directly.
