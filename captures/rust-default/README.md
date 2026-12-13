# Rust replays of the default fall

Open [the simulator](../../index.html), choose **Load from file** on the first setup screen and select one of these JSON files. Playback starts immediately. Pause and use the frame arrows to move by 10 ms.

| Replay | What to look for |
|---|---|
| [Fitted power-law rope with slung carabiners, complete fall](default-fall-slung-power-law-100fps.json) | 401 frames through 4.00 s. Step from 1.92 to 1.93 s to see the belayer reach the lowest eye. The climber reaches its lowest sampled height at 2.21 s. |
| [Remeshed default SLS fall](default-fall-remeshed-100fps.json) | As rope slides through the draws, the mesh splits and merges pieces. Step from 0.06 to 0.07 s to see the first increase from 70 to 71 pieces. Across the saved frames the mesh ranges from 70 to 93 pieces. |
| [Original fixed-node default SLS fall](default-fall-100fps.json) | All 70 pieces persist. Compare the rope shape at 1.92 s in both replays. The longest segment spans 3.159 m here and 0.125 m in the remeshed replay. |
| [Fitted power-law rope with slung carabiners, preview](default-fall-slung-power-law-preview-100fps.json) | 193 frames through 1.92 s. At 1.00 s the lowest and highest slings are taut while the middle sling bends slack. The last frame shows the belayer within 2.53 mm of the lowest eye. |

The two SLS captures contain 401 frames from release through 4.00 s. They share the resolved starting geometry, rope, three fixed draws and physics step. The slung-draw preview is the first 193 frames of the complete fitted-rope replay. All replays use positions, shapes and loads from the native Rust world, saved in the current UI's format. Starting a new simulation in the site runs the JavaScript engine.

## What was simulated

### Bending at the eyes

The Phase D captures use a freely turning point eye. To replay the same fitted rope, moving eyes and threaded route with the Phase E bending model, run this command from the repository root. Load the resulting JSON with the same file control as the archived captures.

```powershell
python -B captures/rust-default/generate.py --slung-power-law --guide-contact-length 0.02 --output target/slung-bending.json
```

The argument is an effective bearing length in metres. Both friction coefficients still come from the JavaScript input (0.125). With 70 initial pieces, a 0.625 µs nominal step, 100 FPS and the same 50 ms force window, the 20 mm bearing run passed all 401 frame checks. The minimum sampled climber height was 0.0206 m at 2.20 s, compared with 0.0246 m at 2.21 s in the free-eye run. The largest sampled 3D position differences were 8.78 mm for the climber and 15.08 mm for the belayer. [Bending model and controlled two-strand comparison](../../docs/physics/physics.pdf#page=88)

### Archived inputs

The two SLS replays use the resolved default fall from the [JavaScript SLS archive](../../baselines/js-sls/README.md). Reusing its coordinates fixes the small random initial offsets. A 70 kg climber starts at 6 m, with a 70 kg belayer on the floor, three fixed draws at 1.67, 3.33 and 5 m, a 10° overhang and 0.10 m of slack. The rope has 6.22243 m of unloaded length and a line density of 0.062 kg/m. The harnesses move freely, the wall and floor are frictionless planes, and each draw uses the UI friction coefficient of 0.125 for sticking and sliding.

The default UI selects the signed standard linear solid. Its compliance is 0.000079/N, equilibrium stiffness fraction 0.6 and relaxation time 0.1 s. The axial and transverse damping coefficients are 0.1 and 0.02 N·s. The joints turn freely. The manufacturer-rating fitter applies to the separate power-law model.

The fixed-draw Rust mesh starts with 70 pieces, distributed 19, 19, 20 and 12 along the four strands from belayer to climber. Each draw is a shared node between strands. Within each strand the nodes start equally spaced, with half the mass of each piece on each end. The JS mesh places its nodes by arclength along the whole route and can put a draw inside a piece. The two meshes follow the same initial polyline with the same total length and slack.

## Physics step and plotted loads

All published captures use a nominal **0.625 µs physics step** and save one frame every 16,000 steps. In the fixed-node run, the UI default of 10 µs produced unstable motion as the belayer approached the first draw and the lowest strand became short. The [adaptive-mesh comparison](#four-second-adaptive-mesh-comparison) gives the guide-load and harness-height sensitivity to the physics step after adding splits and merges.

In the original fixed-node replay at 100 FPS the first climber low point is 2.190 m at 1.09 s, the first rebound reaches 2.297 m at 1.32 s, and the next low point is 1.486 m at 1.92 s. Halving the physics step to 0.3125 µs gave a largest climber-height difference of 0.028 m across all 401 common frames. That check measures harness motion only.

The point-force graph uses the magnitude of the assembled smooth force, including weight. The 50 ms average and running maxima are updated at every physics step. The rope-force graph uses the signed material force averaged by unloaded length. Rope kinetic and gravitational energy include the rope mass shares carried at the harnesses and draws. Harness energy uses the bare body mass so the same mass is counted once. Rigid contact impulses are recorded separately by the core.

## Reproduce

From the repository root, with the project Rust toolchain and Python on the path, run the command for the desired replay. Each writes the corresponding JSON beside this README.

```sh
python -B captures/rust-default/generate.py --slung-power-law
python -B captures/rust-default/generate.py --remeshed
python -B captures/rust-default/generate.py
```

The [Python adapter](generate.py) reads the archived input and UI styles and calls the [native example](../../crates/fall-core/examples/default_replay.rs). For every frame it checks the clock, the two harness endpoints, each fixed draw exactly once in threading order, the floor and the rope's contour length. It uses only the Python standard library. The [original handbook figure](../../docs/physics/world-recording.tex) reads heights from the fixed-node JSON.

To repeat the time-step comparison, run `python captures/rust-default/generate.py --substeps 32 --output target/default-half-step.json` and compare the climber's vertical position at each matching frame.

## Complete fitted-rope fall with slung draws

The [complete capture](default-fall-slung-power-law-100fps.json) and the [D15j material record](synthetic-sls-power-law-fit.json) belong together. Both the fitted rope and the three moving eyes differ from the fixed-draw SLS reference. At 1.00 s the lowest and highest slings carry 190 N and 3.03 kN while the middle sling is slack. The belayer-to-eye gap decreases from 2.53 mm at 1.92 s to 3.49 µm at 1.93 s. At 4.00 s the climber's harness is at 0.108 m and the belayer's at 1.625 m. All three eyes remain threaded throughout the 401 frames. The native exporter checks every sling's endpoint positions, link lengths and load. [Capture plots and frame values, p. 87](../../docs/physics/physics.pdf#page=87)

An independent 0.3125 µs run from release also reached all 401 frames. The largest differences in 3D position at matching frames were **7.54 mm for the climber** at 2.52 s and **11.04 mm for the belayer** at 3.87 s. The largest height differences were 7.54 and 4.61 mm, respectively. Both runs place the climber's lowest sampled height at 2.21 s (24.6 and 28.9 mm). For the separate test that holds the state before contact fixed, see [accumulated impulse and harness motion](#accumulated-eye-impulse-and-harness-motion).

Run the following commands to repeat the whole-fall and first-frame comparisons.

```sh
python -B captures/rust-default/generate.py --slung-power-law --substeps 32 --output target/slung-half.json
python -B docs/physics/plots/slung_playback.py --half-step target/slung-half.json
python -B docs/physics/plots/contact_window.py --replay captures/rust-default/default-fall-slung-power-law-100fps.json
```

## Slung-draw preview and the end at the first eye

The [preview](default-fall-slung-power-law-preview-100fps.json) uses the [D15j material record](synthetic-sls-power-law-fit.json). It changes both the rope law and the mounting of all three draws relative to the remeshed SLS replay. Each 0.04 kg carabiner starts 0.20 m below its original fixed bolt. The original harness positions, 70 kg masses, 10° overhang, floor, line density, guide friction and 0.10 m slack carry over. The route through the moving eyes gives 6.212547 m of unloaded rope. The fitted material uses the Rust spatial defaults for compression (7.595 kN per unit strain) and bending (0.0004 N·m²) with the archived axial and transverse damping.

Select **Load from file**, open the preview JSON and pause at **1.00 s**. In the **Forces** graph, `sling 1` through `sling 3` are ordered from belayer to climber. At that frame their tensile loads are 190 N, 0 N and 3.03 kN. Each value is the mean over the preceding 0.625 µs physics step. The sling shapes include all 12 links. The JSON also retains the impulse on each bolt and the separate vector force from the climbing rope on its moving eye. The quickdraw's ordinary force channel includes weight and other smooth loads. Sling impulses have their own channel.

The original D15k run stopped as the tied belayer end approached the first eye. They are 2.53 mm apart at the last playback frame, at 1.92 s. In the last accepted solver state at the finest step, only one segment remained between them, with 0.611 µm of unloaded rope spanning a gap of 0.742 µm. The solver exhausted its subdivision allowance on the next step. The table gives the results with the guard used for that capture. [Sling loads and the approach to the eye, handbook p. 78](../../docs/physics/physics.pdf#page=78)

| Nominal physics step (µs) | End time of rejected step (s) | Last 100 FPS frame (s) |
|---:|---:|---:|
| 10 | 1.921500 | 1.92 |
| 5 | 1.915935 | 1.91 |
| 2.5 | 1.918710 | 1.91 |
| 0.625 | 1.922812 | 1.92 |

Run `python -B captures/rust-default/generate.py --slung-power-law --preview-seconds 1.92 --output target/slung-preview.json` from the repository root to generate the same scenario with the current solver. Omitting `--preview-seconds` requests the full fall. The table uses `--substeps 1`, `2`, `4` and `16`. The earlier SLS replays and this preview use a 50 ms force-averaging window for the point bodies.

## Terminal contact at the lowest eye

The [D15k1 full-world experiment](terminal-contact.csv) used the original stability estimate. Both local time steps start from the same state at **1.922800 s**. The first span has one piece with 7.86845 µm of unloaded rope and a 9.55964 µm endpoint gap. The harness closes on the moving eye at 0.79842 m/s while 0.65690 unloaded m/s passes through it. The shorter step applies only to the local comparison. Both branches retain the material memory, sling motion and friction acquired during the same 0.625 µs lead-in.

| Local step (µs) | Last accepted tail before rejection (µm) | Diagnostic seat time after checkpoint (µs) | Eye impulse on harness (N·s, magnitude) | Tail after first native opening step (nm) |
|---:|---:|---:|---:|---:|
| 0.625 | 0.6108 | 12.266 | 0.03177 | 10.13 |
| 0.3125 | 0.2343 | 12.289 | 0.03030 | 5.88 |

The ordinary adaptive solver rejects the approach on both grids. To measure contact separately, a copy of each last accepted state uses the fixed-mesh policy only for the shortest interval that the guide predicts will exhaust the tail. The native contact rule transfers the final parcel, seats the tie-in and applies the impulse. Adaptive stepping resumes immediately. The first step pays material back into the tail. The following step again exhausts the subdivision budget. The two opening lengths are sampled after different durations. Route length agreed within 2 × 10⁻¹⁵ m throughout. These contact times and impulses are diagnostic estimates. The vectors differ by 13° in direction despite the close agreement in timing.

The [one-eye control](terminal-one-eye.csv) uses two collinear pieces, a 20 cm vertical sling and the same radial incident motion, feed, endpoint masses, damping and tensile law. It starts with fresh material and no transverse incidence or gravity. A preparation step sets the incident state through ordinary guide passage. It uses the neighbouring load to set the remote support position. This approximation gives an initial terminal elastic force of 2.54 kN compared with 0.636 kN in the full fall.

* **Approach.** With the reference bending rigidity the one-eye fixture stops with 0.517 and 0.293 µm remaining. With rigidity set to zero it reaches 0.0689 µm on both grids and still stops. Both spans have freely rotating ends and no bending joint, so this change affects the stability estimate alone. The dashpot and guide feed still have a short time scale as the unloaded length approaches zero.
* **Contact and withdrawal.** The one-eye event control seats the tie-in about 11.97 µs after release of the prepared state, with a 0.03373 N·s impulse. Gentle natural separation produces another rejection even with zero rigidity. A separate 10 kN equal-and-opposite opening load applied for 0.625 µs lets the zero-rigidity control advance through the pulse on both grids. With the reference rigidity the first opening step succeeds and the next fails.

Run `python -B docs/physics/plots/terminal_contact.py` from the repository root to reproduce the D15k1 handbook graphs from the archived trace. The [D15k2 experiment](#bending-stiffness-at-the-last-piece) repeats the comparison with the corrected guard.

In both CSVs, `rejected_next` repeats the last accepted state. At a seat, `tail_rest_m` and `gap_m` are zero. The terminal damping columns are forces on that segment. The three `eye_on_tip_*_Ns` components isolate contact impulse after subtracting any plane reaction. `predicted_arrival_s` is the offset predicted over an 8 µs trial horizon, with −1 for no crossing. The diagnostic seat is located by varying that horizon because shortening it can change the guide's initial velocity kick. [Native contact analysis](../../crates/fall-core/examples/fixtures/terminal_contact.rs) · [One-eye setup](../../crates/fall-core/examples/fixtures/one_eye.rs) · [Physics handbook, pp. 79–80](../../docs/physics/physics.pdf#page=79)

## Bending stiffness at the last piece

The [one-eye rerun](terminal-one-eye-joints.csv) uses the archived D15k1 incident state. Both spans have freely rotating ends. All 74 rows now agree exactly between zero and reference bending rigidity, including guide feed, loads, event impulses and returned rope. They also reproduce the original zero-rigidity control. Both time steps reach 0.0689 µm remaining on approach. Both settings of rigidity advance through the stronger opening pulse, while gentle opening still stalls at the next step.

The [corrected full-world run](terminal-contact-joints.csv) starts at release with the original 70 pieces and the same resolved positions and fitted rope. The checkpoint again occurs at 1.922800 s. The remaining unloaded length there is 7.86699 µm, 1.46 nm less than in D15k1 because the correction also applies during the lead-in. Both local grids start from this same corrected state. The loads are instantaneous and the impulses are integrated over the diagnostic contact interval.

| Local step (µs) | Last accepted tail, old → corrected (µm) | Diagnostic seat time after checkpoint (µs) | Eye impulse on harness (N·s, magnitude) | First returned tail (nm) |
|---:|---:|---:|---:|---:|
| 0.625 | 0.6108 → 0.2327 | 12.2868 | 0.03029 | 9.94 |
| 0.3125 | 0.2343 → 0.0577 | 12.3072 | 0.02683 | 0.266 |

The adaptive solver still rejects the approach on both grids. After the diagnostic contact step, it also rejects the second step of natural opening. Total unloaded length varies by at most 8.9 × 10⁻¹⁶ m relative to the checkpoint. With the bending contribution now zero, the axial damping term alone reaches 8.34 and 9.77 at the proposed contact intervals, above the stability threshold of one on both grids. The transverse damper samples 16.0 and 77.7 kN at the two last accepted states, which occur at different times and lengths. The contact impulse directions differ by 24.7°. The short-span update still needs a refinement check before these loads can be interpreted as fall results.

These archived traces use the D15k2 solver. The [stability tests](../../crates/fall-core/tests/protected_intervals.rs) also compare individual accepted intervals and loads at a right-angle eye and check a rope with an interior joint. [Handbook, p. 81](../../docs/physics/physics.pdf#page=81)

## Positive-length approach with the implicit terminal step

The [D15k2b full-world trace](terminal-contact-implicit.csv) starts with the same default setup, fitted rope and 70 initial pieces. Both grids run from a shared checkpoint at 1.922800 s with 7.8694 µm remaining. Each last row repeats the accepted state before the next trial requests more unloaded rope than is available. The next development chunk will locate the instant of exhaustion inside that trial. [Integrated step and controlled trajectory comparison, p. 84](../../docs/physics/physics.pdf#page=84)

| Local step (µs) | Last accepted time (s) | Tail unloaded length (µm) | Tip-to-eye distance (µm) | Next trial withdrawal (µm) |
|---:|---:|---:|---:|---:|
| 0.625 | 1.9228118750 | 0.23874 | 0.31717 | 0.34205 |
| 0.3125 | 1.9228121875 | 0.07025 | 0.11041 | 0.13867 |

Total unloaded route length varies by at most 8.9 × 10⁻¹⁶ m relative to the checkpoint. The force columns sample the instantaneous material and damping laws at each accepted state. The terminal integrator uses the impulse from its implicit solve over the interval. The legacy `predicted_arrival_s` column still uses the explicit 8 µs forecast. The accepted positive-length steps carry no seating impulse.

The [one-eye control](terminal-one-eye-implicit.csv) starts from the archived D15k1 incident state. Its two freely rotating one-piece spans give identical results in all 60 rows at zero and reference bending rigidity (0.0004 N·m²). The 0.625 and 0.3125 µs grids leave 0.07037 and 0.06969 µm of unloaded rope on the last accepted step.

These two traces archive the D15k2b solver. The current driver follows the event through seating and reopening.

## Terminal arrival and reopening

The [slung default fall](terminal-contact-arrival.csv) and [isolated eye](terminal-one-eye-arrival.csv) record the actual first seat inside the physics step. The full fall starts at release and branches from its common state at 1.922800 s. The isolated control uses the archived D15k1 incident data and starts its clock at zero. Both use the fitted rope. Time is in seconds, length in metres and the three contact impulse components in N·s. The plots use the actual event time in `time_s`. The column `predicted_arrival_s` is the older explicit forecast.

For each grid, filter to `case=adaptive`. The `seated` row has zero exterior material and coincident tip and eye. The `after` rows cover the next 4 µs, including material flowing back. The impulse in the seated row is the eye's impulse on the harness during the arrival interval, with the harness's plane reaction subtracted. An `after` row reports the impulse of its own outer step and can include that same impact. Adding the two rows would count it twice. In the isolated trace, `opening_control` starts a separate constrained pull from the exact seated state. The two values of bending rigidity in this file reproduce the same results because each span has one piece and the Phase D eye transmits no bending moment.

The isolated control's two finest grids agree within 0.0000023 N·s in impact magnitude. In the full fall, the 1.221 and 0.610 ns grids put contact 12.36347 and 12.36295 µs after the checkpoint. Their impulses measure 0.01015 and 0.01394 N·s and differ in direction by about 30°. This is a local time-step comparison from one shared incident state. The direction comes from the last exterior chord at the point eye, which becomes very short before it disappears.

Run from the repository root to regenerate the CSVs and the handbook figures. [Handbook, p. 85](../../docs/physics/physics.pdf#page=85)

```text
python -B captures/rust-default/generate.py --terminal-contact captures/rust-default/terminal-contact-arrival.csv
python -B captures/rust-default/terminal_controls.py
python -B docs/physics/plots/terminal_arrival.py
```

### Accumulated eye impulse and harness motion

The [matched-time CSV](slung-contact-window.csv) starts eight branches from the same world at 1.922800 s. The local step ranges from 0.625 µs down to 0.610 ns. Each branch records the vector sum of eye impulses on the belayer and both harnesses' positions and velocities after 12.5 and 20 µs. Four grids also continue to 100 µs, 1 ms and the first playback frame after contact (1.93 s). Each accepted solver step contributes once. Wall and floor impulses on the belayer are subtracted. Ordinary rope tension is a smooth force and enters the recorded velocities separately.

At 1.93 s, the 0.625 and 0.078125 µs branches differ by **0.075 µm** in belayer position and **0.008 µm** in climber position. The corresponding velocity-vector differences are 0.00248 and 0.0000167 mm/s. Those two grids count 18 and 68 seats and accumulate eye impulses of magnitude 0.03081 and 0.00786 N·s. The point-eye model resolves harness motion much more consistently than the repeated contact load over this window. [Handbook, p. 86](../../docs/physics/physics.pdf#page=86)

```sh
python -B captures/rust-default/generate.py --contact-window captures/rust-default/slung-contact-window.csv
python -B docs/physics/plots/contact_window.py
```

## Fitted power-law material for the slung-draw replay

The [material record](synthetic-sls-power-law-fit.json) supplies the six tensile-law coefficients, softening threshold, calibration version and replay residuals. Its three inputs come directly from the [JavaScript SLS rating tests](../../baselines/js-sls/ratings.json). The force target is the filtered first-arrest peak. The synthetic input path accepts the measured 43.73625% dynamic elongation. The public catalogue fitter accepts up to 40%. Both paths use the same Phase C search and pooled `ift-two-catch-v1` defaults.

| Rating | JavaScript SLS target | Rust rig, 50 µs | Independent report solver |
|---|---:|---:|---:|
| Impact force (kN) | 5.412096 | 5.412096 | 5.412085 |
| Dynamic elongation (%) | 43.73625 | 43.73625 | 43.73373 |
| Static elongation (%) | 9.62229 | 9.62229 | 9.62229 |

Rust returned `Matched`. All three targets fall outside the observed ranges of the four IFT ropes used for calibration. The first catch and static gauge constrain the fit. The softening and shortening behaviour used on rebound also depends on the IFT defaults. The independent solver's signed errors are −0.0113 N for the peak, −0.00252 percentage points for dynamic elongation and less than 10⁻¹² percentage points in magnitude for static elongation.

Run `python -B captures/rust-default/fit_synthetic.py` from the repository root with the project Rust toolchain and the existing Python analysis environment. The script runs the native fitter, then gives its full-precision coefficients to the report's SciPy integrator for a fresh 80 kg drop and evaluates the recovered 5 kg and 80 kg gauge lengths. It writes the results to the material JSON. [Reproduction script](fit_synthetic.py) · [Handbook, p. 77](../../docs/physics/physics.pdf#page=77)

## Pre-adaptation mesh measurements

The [D15a reference archive](pre-remesh-traces.zip) contains two CSVs for the same fall, with physics steps of 0.625 and 0.3125 µs. Each contains 401 frames at 100 FPS and four rows per frame. Strand 0 runs from the belayer to the first carabiner, strand 3 from the top carabiner to the climber. Columns give the number of pieces, the shortest and longest unloaded lengths and geometric chords in metres, the lightest interior node in kg, and the two harness heights in metres.

`guide_N` is the instantaneous magnitude of the rope force on the guide at the end of that strand. For each 10 ms interval, `mean_guide_N` averages that magnitude at all accepted step endpoints, and `peak_guide_N` and `peak_time_s` record the largest value and the first time it occurred. The window fields are empty at release. The last strand ends at the climber and has empty guide fields. The UI's 50 ms average of smooth body forces is a separate measurement.

At 1.92 s the longest native segment spans 3.159 m between nodes. The longest chord in the JS geometry is 0.104 m at the same instant. From 1.40 to 1.70 s the first carabiner's peak rope load drops from 43.83 to 0.421 kN when the native step is halved. The height trace is much less sensitive. These measurements provide the starting point for the adaptive mesh comparison. [Handbook, pp. 59–61](../../docs/physics/physics.pdf#page=59)

From the repository root, `python -B docs/physics/plots/default_mesh.py` reproduces the handbook comparison directly from the reference archive and the saved JS and Rust geometry. To generate a fresh comparison, run the three commands below. The simulation creates the Cargo target directory during its build.

```sh
python -B captures/rust-default/generate.py --substeps 16 --mesh-trace target/default-16.csv
python -B captures/rust-default/generate.py --substeps 32 --mesh-trace target/default-32.csv
python -B docs/physics/plots/default_mesh.py --traces target/default-16.csv target/default-32.csv --output-dir target
```

For the same inputs and physics step with automatic rope splits enabled, run
`python -B captures/rust-default/generate.py --substeps 16 --adaptive-mesh-trace target/default-split.csv`.
The CSV uses the same columns as the fixed-node traces. The `pieces` column counts the current pieces in each strand.

With splitting alone, the 0.625 µs run rejects step 2,576,183 at 1.610114375 s. Below the first draw, a trial piece with 0.0373 mm unloaded length reached a chord of about 489 m. That chord and the preceding guide-load spike are numerical instability. The adapter saves the accepted 100 FPS rows through 1.61 s in `target/default-split.partial.csv` and exits with an error. At that last frame the lower strand has 30 pieces, its shortest unloaded piece is 1.202 mm, and the preceding 10 ms peak guide load is 102.53 kN. This case will be repeated when short-piece merging is available.

With `--substeps 32` (0.3125 µs) the comparison ran through the 2.00 s observation window. In the 10 ms ending at 1.61 s the first draw's peak was only 0.380 kN, yet it reached 101.14 kN at 1.641394375 s. Halving the time step displaced the spike by roughly 37 ms. Local guide loads therefore need a convergence check even when the solver accepts every step.

## Ordinary merges below the first draw

The following commands repeat the first-draw comparison with ordinary merges and boundary redistribution enabled. They use the archived initial positions, rope law, slack and mesh. Each trace records 100 FPS rows through 1.70 s, or the completed frames in a `.partial.csv` file if the solver rejects a step earlier.

```sh
python -B captures/rust-default/generate.py --ordinary-mesh-trace target/ordinary-16.csv --substeps 16 --trace-duration 1.70
python -B captures/rust-default/generate.py --ordinary-mesh-trace target/ordinary-32.csv --substeps 32 --trace-duration 1.70
```

In the rows for strand 0, compare `peak_guide_N` and `peak_time_s` across the 10 ms windows after 1.40 s. A brief spike can fall between consecutive playback frames. The controlled pull-and-reversal benchmark isolates the immediate change in guide force caused by a mesh edit. [Selection rules and benchmark, pp. 67–68](../../docs/physics/physics.pdf#page=67)

Both runs reached 1.70 s. From 1.40 to 1.70 s the first draw peaked at **398.48 N** at 1.615373 s with the 0.625 µs step and **393.63 N** at 1.616749 s with the 0.3125 µs step. The largest difference between matched 10 ms mean loads was 10.54 N. The smallest unloaded pieces on strand 0 in the saved frames were 11.56 and 11.93 mm, respectively, both at 1.66 s. Each run ended with two pieces between the belayer and the first draw. These runs cover the interval of the split-only spikes. The full four-second adaptive fall is scheduled for D15h.

## Stability-triggered merges

Repeat either command above using `--forced-mesh-trace` in place of `--ordinary-mesh-trace` and choose a separate CSV filename. The native driver writes each forced edit and its energy changes to standard error. Through 1.70 s neither step size required a forced merge and both CSVs reproduced the corresponding ordinary-merge results byte-for-byte. The [controlled short-piece sweep](../../docs/physics/forced-merges.tex) exercises the trigger directly.

With automatic time subdivision for protected pieces enabled, both of these default-fall CSVs again match their preceding versions byte-for-byte through 1.70 s. The moving-draw benchmark uses a deliberately depleted 4 mm tail to exercise the subdivision directly. Run `python -B docs/physics/plots/protected_intervals.py` from the repository root for its force traces and refinement comparison. [Handbook, pp. 71–72](../../docs/physics/physics.pdf#page=71)

## Four-second adaptive-mesh comparison

Use **0.625 µs for the nominal solver step and 100 FPS for the remeshed default SLS replay**. At the second catch, the longest chord at 1.92 s measures 12.47 cm, compared with 3.159 m at that instant in the fixed-node replay above. Halving the adaptive step to 0.3125 µs changes the sampled height of either harness by at most 1.75 mm. The three draws' largest differences in matched 10 ms mean loads are 12.05, 5.40 and 7.33 N. Individual window peaks differ by up to 40.18 N. [Comparison and graphs, pp. 73–76](../../docs/physics/physics.pdf#page=73)

The [validation archive](remesh-validation.zip) contains the numerical evidence for this choice. Draws and strands in the CSVs are zero-indexed from the belayer. Heights and lengths are in metres, forces in newtons and times in seconds.

| Members | Measurements |
|---|---|
| `default-N.csv`, `clocks.csv` | Four strands at each of 401 frames for the resolved default fall. The nominal step is 10 µs divided by N. Each guide's mean weights every accepted endpoint load by the interval duration, and its peak includes every accepted interval in the 10 ms window. The clock table counts internal subdivisions and forced edits. |
| `guide-sides.csv` | Unloaded and geometric lengths of the two individual pieces touching each draw, and the number of pieces in each adjoining strand, at the selected 0.625 µs step. |
| `edits-N.csv` | All three draw forces immediately before and after the end-of-step mesh changes. A second evaluation starts from the identical pre-step world and uses fixed nodes for that one step. The vector difference also detects a change of force direction. |
| `reversal-16000.csv`, `reversal-32000.csv` | Three pull-and-return cycles at 100 and 50 µs. Includes piece counts on each side of the eye, guide load, marked length and internal extension, sampled every 4 ms and at edits. Mixed-origin material loses its marker label on merging. |
| `tabletop.csv`, `tabletop-shapes.csv`, `bend-cut.csv` | The 20 cm push with the archived initial bow. The first file compares all 33 node positions and jaw loads at 1 kHz. The second gives top-down shape checkpoints. The last compares two 0.6 s holds after optionally splitting the chord adjoining the sharpest bend at full jaw travel. |

From the repository root, `python -B docs/physics/plots/remesh_validation.py` reads the archive and regenerates the handbook figures and tables. To reproduce the native simulations and archive, run `python -B captures/rust-default/validate_mesh.py`. Use `--case tabletop`, `--case reversal`, `--case default`, `--case edits` or `--case sides` to repeat one experiment. The scripts use the existing offline Python analysis environment and the project Rust toolchain.

All seven integration grids from 10 through 0.15625 µs finished the default fall using one force interval per nominal step, without a forced merge. The D15g moving-draw fixture independently exercises internal time subdivision. At the finest step the critical-window first-draw peak was 411.01 N, compared with 398.48 N at the selected step. The largest differences between those two runs were 2.26 mm in harness height and 29.97 N in a matched 10 ms mean. The errors vary nonmonotonically as the spatial edits move between time steps. Specify `--finest-substeps 32` to reproduce the six-grid comparison through 0.3125 µs alone.
