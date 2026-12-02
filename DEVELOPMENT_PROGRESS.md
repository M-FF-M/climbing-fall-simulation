# Development progress

B9 completes Phase B. C1, the manufacturer inputs and the static elongation relation, is awaiting owner confirmation. [Development plan](DEVELOPMENT_PLAN.md)

| Completed | Evidence |
|---|---|
| Analyzed the four IFT drop tests, aligned force and displacement, and compared rope laws and fitting from three manufacturer ratings. | [Measurement report](measurements/drop_fit/README.md) |
| Documented the native/Wasm architecture and established the runnable JavaScript SLS comparison set. Seven captures include the static and dynamic rating cases, the friction pair and the four-draw traverse with a grounded belayer. | [Architecture](ARCHITECTURE.md) · [Capture settings and replays](baselines/js-sls/README.md) |
| Confirmed that Rustup lists both the Windows x64 native target and `wasm32-unknown-unknown` as installed. | `rustup target list --installed` |
| Wrote the staged implementation plan and started the physics handbook. Reproduced the five-draw force plot from both archived CSVs with the copied plotting utility and compiled the one-page PDF. | [Plan](DEVELOPMENT_PLAN.md) · [Plot driver](docs/physics/plots/draw_friction.py) · [Handbook](docs/physics/physics.pdf) |

## Implementation log

After every confirmed chunk, record its ID, status (complete or partial), elapsed minutes, changed symbols or handbook section, and the check and result. From B3 onward, report added production Rust lines (including comments) and test-only lines separately. The 300-line review limit applies to the production count. Include the owner's decision for any exception or format choice, outstanding work, and the next proposed chunk. Update the current position above so the next session can resume here.

### 2026-12-02 · A1 complete · 5 minutes · 0 Rust core lines

[JavaScriptFallSimulation](resources/javascript-fall-simulation.js) now constructs the world and runner from resolved coordinates and samples a physical preview. [FallSimulationView](resources/user-interface/simulation-view.js) formats it for display. The [headless recorder](baselines/js-sls/engine.cjs) passes its simulation to the view, so both use the same world even when a capture overrides an endpoint after setup.

Before and after the change, resolved inputs, serialized previews, setup summaries and barriers matched exactly for the default fall, UIAA preset, slung draws and a linear rope with no draws. For each case the recorder also matched the original samples before initialization and after ten steps with a deliberately shifted endpoint. Opening the local page in Edge produced both preview canvases and the expected 686.49 N climber weight.

To reproduce the default preview check from the repository root, run the following in a fresh Node process. The expected SHA-256 is `4fd525305e7669e30140015786ec074953f976df2b62a35352614d4f421ffc21`.

```sh
node -e "const e = require('./baselines/js-sls/engine.cjs'); const view = e.seededSetup(() => new e.FallSimulationView(e.configuration())); console.log(require('node:crypto').createHash('sha256').update(JSON.stringify(view.preview())).digest('hex'))"
```

### 2026-12-02 · A2 complete · 7 minutes · 0 Rust core lines

[JavaScriptFallSimulation](resources/javascript-fall-simulation.js) now starts the runner, advances whole steps, reports progress and returns captured physical frames on completion or Stop. [FallSimulationView](resources/user-interface/simulation-view.js) budgets 500 ms per browser batch, schedules the next batch after 10 ms and maps the results for display. A Stop request takes effect at the next progress update, preserving the existing behavior.

With the same resolved default fall, all 160 display frames of the 4 s run at 40 FPS matched their pre-change SHA-256. With 5,001 steps per batch, Stop produced the same five frames through 0.10001 s and the same final integration time of 0.10002 s. These frames also matched the beginning of the completed fall. Progress reports matched in both runs. In Edge, the default fall completed and the Stop button produced a partial replay. The next- and previous-frame controls worked in both.

To repeat the numerical check from the repository root, run `node baselines/js-sls/check-batches.cjs`. It prints the two hashes and checks that the partial replay is an exact prefix of the full replay. The reference hashes are `111dc8a40d6e9f796f93bf96d84a344636b8697f22c728a800ca91a28afe275e` (stopped) and `73c4b1107a5c063dd3e85784215e0c22042023a8fbf2c976728b0e9ffe401e78` (complete). [Check source](baselines/js-sls/check-batches.cjs)

### 2026-12-02 · A3 complete · 8 minutes · 0 Rust core lines

Ran both archived resolved setups through `JavaScriptFallSimulation.advanceBatch` with a 10 µs step, 1 ms sampling and the original 50 ms force-averaging window. Checked instantaneous rope force on the climber-side end at integration cadence. The [archive checker](baselines/js-sls/check-archives.cjs) verifies initial positions, velocities and masses, including the free tip's 2 g allocation.

| Case | Result against the archived run |
|---|---|
| Default fall, 70 initial segments | All 4,001 sampled 3D positions of both ends matched exactly. Peak rope force on the climber matched at 2,475.693 N at 0.94287 s. |
| Grounded belayer and bare tip, 56 initial segments | All 12,001 sampled 3D positions of both ends matched exactly. Draws 4, 3, 2 and 1 released at 0.47151, 2.35728, 3.70301 and 5.54747 s. The tip reached the floor at 7.72837 s. The belayer remained at floor height at every physics step. |

Edge loaded all 4,001 frames of the archived default replay at 1,000 FPS through **Load from file**. It displayed a scene view and two graphs, and the frame controls stepped across the final and initial frames. The architecture now documents which operations belong to the adapter and which belong to the view. [Reproduction command](baselines/js-sls/README.md#check-the-adapter-against-the-saved-falls) · [Adapter boundary](ARCHITECTURE.md#the-boundary-with-the-ui)

### 2026-12-02 · B1 complete · 4 minutes · 4 Rust core lines (all Rustdoc)

Created the Cargo workspace and its first library, `fall-core`. Rustup installed the exact 1.100.1 release alongside the existing `stable` toolchain. The repository pin selects that release and the `wasm32-unknown-unknown` target. The crate documentation establishes the SI units for the first physics implementation in B2. [Workspace](Cargo.toml) · [Toolchain pin](rust-toolchain.toml) · [Core source](crates/fall-core/src/lib.rs)

The Windows x64 native unit-test harness linked and ran with zero tests. The Wasm library built offline, and `cargo tree` listed only `fall-core` across all targets and dependency types. As a link check, `cargo rustc -p fall-core --locked --offline --target wasm32-unknown-unknown --crate-type cdylib` produced a module that Node successfully instantiated. [Reproduce the native, Wasm and dependency checks](README.md#build-the-rust-core)

### 2026-12-02 · B2 complete · 5 minutes · 88 added Rust core lines

`motion::PointMass1D::step` applies a supplied net force for one time step. It updates velocity from the impulse, then uses that velocity to update position. The second handbook page derives the height error and illustrates the extra distance accumulated in each free-fall step. [Rust implementation and tests](crates/fall-core/src/motion.rs) · [TeX source](docs/physics/point-mass.tex) · [Compiled handbook](docs/physics/physics.pdf)

`cargo test -p fall-core --locked --offline` passed both tests. An 80 kg mass released from 10 m reached 4.998430 m after one second with 20 ms steps and 5.047465 m with 10 ms steps. The exact height is 5.096500 m, so the excess descent halved from 9.8070 cm to 4.9035 cm. Both final velocities matched −9.807 m/s to within 10⁻¹² m/s. The Wasm library and Rustdoc also built successfully. [Build commands](README.md#build-the-rust-core)

### 2026-12-02 · B3 complete · 7 minutes · 58 production Rust lines + 64 test-only lines

`LinearSpring` returns the axial tension and stored energy for a supplied end-to-end distance. A slack segment carries zero tension and energy. Stretching a segment with stiffness 8,000 N/m by 0.125 m gives 1,000 N of tension and stores 62.5 J. The handbook derives the force and energy and shows how the same scalar tension will act along a 3D segment in D4. [Spring code](crates/fall-core/src/spring.rs) · [Handbook page source](docs/physics/linear-spring.tex) · [3D development sequence](DEVELOPMENT_PLAN.md#phase-d-build-the-climbing-world-in-rust)

`cargo test -p fall-core --locked --offline -- --nocapture` passed all four tests. The 80 kg hanging mass stayed on the taut branch. Its period was 0.628055058 s with 10 ms steps and 0.628315912 s with 1 ms steps, against the analytic 0.628318531 s. The Wasm library, Rustdoc and three-page handbook built successfully. [Period check](crates/fall-core/tests/linear_spring.rs) · [Compiled handbook](docs/physics/physics.pdf)

At the owner's request, test-only code is excluded from the review cap starting with this chunk. LaTeX Workshop picked up the repository's manual-build setting, and both chapter files identify `physics.tex` as the root for manual builds. [Workspace setting](.vscode/settings.json)

### 2026-12-02 · B4 complete · 10 minutes · 105 production Rust lines

Implemented the reference standard linear solid. All segments of a given rope can share its material coefficients. Each segment retains its own dashpot strain, initialized in equilibrium at the segment's starting length. Added 64 lines of SLS tests and moved the two existing motion tests into their own 42-line file. Future Rust core tests go in `crates/fall-core/tests/`. [Material](crates/fall-core/src/sls.rs) · [SLS tests](crates/fall-core/tests/sls.rs) · [Motion tests](crates/fall-core/tests/motion.rs)

Held a 2 m segment at 2.2 m for 0.5 s using the reference rope settings and 10 µs steps. At 0.1 s the analytical force was 945.761742 N and the JavaScript material gave 945.752429 N. This was the largest force difference across the 51 samples (0.009314 N). Rust's exact update at fixed strain agreed with the analytical force to within 10⁻⁹ N and energy to within 10⁻¹⁰ J throughout the samples. The JavaScript reference uses forward Euler. [Reproduce the check](baselines/js-sls/sls-hold.cjs) · [Reference data](crates/fall-core/tests/data/js-sls-hold.csv)

All six native tests passed. The WebAssembly library, Rustdoc and four-page physics handbook built successfully. Page 4 derives the relaxation curve and overlays the recorded JavaScript forces. [Handbook source](docs/physics/sls.tex) · [Compiled handbook](docs/physics/physics.pdf)

### 2026-12-02 · B5 complete · 5 minutes · 68 production Rust lines + 31 test-only lines

`PowerLawRope::tension_n` evaluates the instantaneous tensile force from total strain and one piece's retarded strain. All pieces share the force scale and exponent. The handbook derives the conversion from the Python fit's extension in metres and force in kN, and plots tension at two fixed internal strains for IFT rope 2. [Rust implementation](crates/fall-core/src/power_law.rs) · [Handbook source](docs/physics/power-law.tex) · [Figure 5 in the handbook](docs/physics/physics.pdf)

For the conditioned rating fit for drop 2, the Python reference gave 3713.194782 N at 20% elongation with zero retarded strain and 2591.637830 N with 5% retarded strain. Rust reproduced both values to within 10⁻⁸ N for pieces of unloaded length 2 m and 5 m. The tests also check zero force below and at the slack threshold. All eight tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library, Rustdoc and five-page handbook built, and `cargo tree --target all --locked --offline` listed only the core itself. [Tests](crates/fall-core/tests/power_law.rs) · [Reference fit](measurements/drop_fit/rating-fits.csv)

### 2026-12-02 · B6 complete · 11 minutes · 134 production Rust lines + 65 test-only lines

`PowerLawRope::advance` updates each piece's retarded strain. Taut rope uses backward Euler with a bracketed Newton solve. Shortening increases its mobility. Slack rope recovers exponentially. When recovery takes up the slack at a fixed positive strain, the step splits at the exact engagement time. The native tests cover a zero step, slow and fast relaxation, a known nonlinear solution, slack recovery and an in-step engagement. [Core](crates/fall-core/src/power_law/retardation.rs) · [Tests](crates/fall-core/tests/retardation.rs)

Prescribed a 20% hold for 1 s, shortened the span to 1.2% over 0.30 s, then held it until 5 s. Used the drop 2 conditioned rating fit with its initial retarded stiffness held fixed. The same geometry drove the Rust solver and the Python fitter's material equation. Across the 101 unfiltered samples, reducing the Rust step from 10 ms to 1 ms lowered maximum force error from 9.1675 N to 0.9316 N and maximum absolute strain error from 0.000537 to 0.000055. Rust regained tension at 3.2163 s and 3.2682 s respectively, against 3.2720 s in Python. From the repository root, run `python -B docs/physics/plots/rope_recovery.py` to repeat the comparison and plot. [Native example](crates/fall-core/examples/rope_recovery.rs) · [Comparison](docs/physics/plots/rope_recovery.py) · [Handbook page 6](docs/physics/physics.pdf)

All 12 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library and Rustdoc built offline, the dependency tree listed only `fall-core`, and the six-page handbook compiled. [Handbook source](docs/physics/retardation.tex)

### 2026-12-02 · B7 complete · 14 minutes · 158 production Rust lines + 111 test-only lines

Each material piece switches to a lower retarded stiffness at its first upward threshold crossing. The solver brackets the crossing on the prescribed strain ramp, keeps the material state there, and advances the rest of the step on the softer branch. The tests verify continuous prescribed displacement and velocity, retarded strain and tension, repeated loading, exact boundary cases and a force rise during shortening with both endpoints below threshold. A piece initialized above threshold can unload and subsequently cross upwards. [Event implementation](crates/fall-core/src/power_law/softening.rs) · [Tests](crates/fall-core/tests/softening.rs)

The IFT rope 2 comparison prescribes a ramp to 20% strain in 0.4 s followed by a hold to 1 s. The Python fit reached 1569.064 N at 202.879294 ms. Rust crossed 0.221082, 0.110379, 0.055348 and 0.011120 ms later with steps of 20, 10, 5 and 1 ms respectively. At 1 ms the largest force difference across 51 unfiltered samples was 0.904 N. At the end of the hold Rust predicted 1420.769 N with softening and 3306.850 N at the original stiffness. Reproduce the comparison with `python -B docs/physics/plots/impact_softening.py`. [Native example](crates/fall-core/examples/impact_softening.rs) · [Comparison](docs/physics/plots/impact_softening.py) · [Handbook page 7](docs/physics/physics.pdf)

All 16 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library, Rustdoc and seven-page handbook built. The existing B6 comparison also reproduced its force and engagement-time results. [Handbook source](docs/physics/impact-softening.tex)

### 2026-12-02 · B8 complete · 12 minutes · 126 production Rust lines + 47 test-only lines

`SingleMassDrop` couples the 80 kg mass to one active rope span. It starts at engagement with the incident speed from free fall, advances velocity under weight and rope tension, then updates the material along the resulting displacement. The native example accepts the six fitted strain-form coefficients directly and emits time, upward height, upward velocity, fractional strain and tension. Zero height is at the rig orifice. The default IFT rope 2 run emits 4,501 rows from 0 to 450 ms. [Core](crates/fall-core/src/drop_rig.rs) · [Native CSV command](README.md#run-the-80-kg-reference-drop) · [Tests](crates/fall-core/tests/drop_rig.rs)

Compared the conditioned drop 2 fit using the same unloaded 2.60 m span, 4.60 m free fall, 9.498483 m/s engagement speed and fresh material history. Rust integrated at 100 µs. On the common 1 ms output grid, Rust and Python gave first peaks of 8100.1003 N and 8099.9780 N at 159 ms. The lowest heights were −3.4235814 m and −3.4235020 m at 175 ms. Across all 451 unfiltered samples, the largest force and height differences were 2.823937 N and 0.423781 mm. Run `python -B docs/physics/plots/drop_rig.py` from the repository root to reproduce the comparison. [Figure driver](docs/physics/plots/drop_rig.py) · [Handbook page 8](docs/physics/physics.pdf)

All 18 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library, Rustdoc and eight-page handbook built. The B6 recovery and B7 softening examples reproduced their earlier figures with the shared fit. [Handbook source](docs/physics/drop-rig.tex)

### 2026-12-02 · B9 complete · 9 minutes · 0 production Rust lines

Ran the 80 kg single-span rig through both catches (1.65 s) with the B8 engagement conditions and conditioned IFT rope 2 fit. Rust used 100 µs and 50 µs steps. The adaptive Python fitter provided an independent trajectory. Compared 16,501 coincident, unfiltered samples per run and located each extremum by a three-point parabolic fit. The handbook plots force against signed extension and height against time. [Handbook page 9](docs/physics/physics.pdf) · [Numeric results](docs/physics/plots/drop-rebound-metrics.csv)

Halving the Rust step lowered the first peak by 0.061 N and the second by 1.518 N. The lowest height rose by 0.040 mm. At 50 µs the second peak was 3261.277 N at 1.255469 s, compared with 3259.873 N at 1.255160 s in Python. Rust returned 22.43% of first-loading work on rebound and Python returned 22.42%. The recorded second peak for rope 2 was 2949 N. The gap between the fitted model and the measurement is much larger than the changes under refinement. [Measurement report](measurements/drop_fit/README.md#calibration-from-manufacturer-ratings)

Run `python -B docs/physics/plots/drop_rebound.py` from the repository root to regenerate both plots and the metrics CSV. The numerical checks and all 18 native Rust tests passed, and the nine-page handbook compiled. [Comparison script](docs/physics/plots/drop_rebound.py) · [Handbook source](docs/physics/drop-rebound.tex)
