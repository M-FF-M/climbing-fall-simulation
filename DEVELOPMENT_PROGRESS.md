# Development progress

C7a completes Phase C. D1 awaits confirmation. It will introduce the 3D vector operations needed for forces and point-mass motion and check axes, projection and zero-length directions. [Phase D plan](DEVELOPMENT_PLAN.md#phase-d-build-the-climbing-world-in-rust)

| Completed | Evidence |
|---|---|
| Analyzed the four IFT drop tests, aligned force and displacement, and compared rope laws and fitting from three manufacturer ratings. | [Measurement report](measurements/drop_fit/README.md) |
| Documented the native/Wasm architecture and established the runnable JavaScript SLS comparison set. Seven captures include the static and dynamic rating cases, the friction pair and the four-draw traverse with a grounded belayer. | [Architecture](ARCHITECTURE.md) · [Capture settings and replays](baselines/js-sls/README.md) |
| 2026-12-03 · Added an eighth JS capture. The 80 cm tabletop rope reaches a 60 cm end separation at 2.4 s, with an 80.000 cm path and a maximum sideways displacement of 12.57 cm from the push axis at that instant. Checked all 3,001 saved centrelines against the fixture motion and CSV. Phase C now covers the reusable 1D ratings fitter and the settling comparison. Phase D covers local compression, bending stiffness and shape convergence. | [Five views and reproducible fixture](baselines/js-sls/tabletop/README.md) · [Development plan](DEVELOPMENT_PLAN.md) |
| Confirmed that Rustup lists both the Windows x64 native target and `wasm32-unknown-unknown` as installed. | `rustup target list --installed` |
| Wrote the staged implementation plan and started the physics handbook. Reproduced the five-draw force plot from both archived CSVs with the copied plotting utility and compiled the one-page PDF. | [Plan](DEVELOPMENT_PLAN.md) · [Plot driver](docs/physics/plots/draw_friction.py) · [Handbook](docs/physics/physics.pdf) |

## Implementation log

Phase D retains both tabletop captures at the owner's request. They use the same jaw motion with either an initial bow or seeded sideways offsets. Table friction remains an open question when comparing the simulated shapes with a real rope. [Side-by-side gallery](baselines/js-sls/tabletop/README.md)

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

At the owner's request, test-only code is excluded from the review cap starting with this chunk. LaTeX Workshop picked up the workspace setting `"latex-workshop.latex.autoBuild.run": "never"`. Both chapter files identify `physics.tex` as the root for manual builds.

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

### 2026-12-03 · C1 complete · about 9 minutes · 123 production Rust lines + 76 test-only lines

`SingleRopeRatings::from_catalogue` accepts the three 80 kg single-rope ratings in kN and percent and converts them to N and fractional strains. `static_coefficients` takes a candidate power and split and solves the 5 kg / 80 kg equilibrium relation for the two initial stiffness coefficients. The split remains free until the dynamic ratings are used. [Rust implementation](crates/fall-core/src/ratings.rs) · [Tests](crates/fall-core/tests/ratings.rs)

IFT rope 2 supplied 8.10 kN, 33.24% dynamic and 6.70% static elongation. With its archived split and exponent, Rust recovered 27.763 kN for the power spring and 45.679 kN for the slow spring. For a 1 m unloaded gauge the model gives 1.007349 m at 5 kg and 1.074841 m at 80 kg. Dividing the increase by the 5 kg reading reproduces 6.700000%. Both coefficients match the independently stored displacement-form fit to within 0.0001 N after unit conversion.

All 21 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library and Rustdoc built, Clippy passed, and the core dependency tree contains only `fall-core`. Run `python -B docs/physics/plots/static_rating.py` to recreate the equilibrium figure from the archived fit. The ten-page handbook compiled. The quarter-sine estimate originally planned for C2 is now scheduled in C2b. [Handbook source](docs/physics/static-rating.tex) · [Compiled handbook](docs/physics/physics.pdf)

### 2026-12-04 · Phase C plan revised after the rope-model report

Appendix D is now the reference for the Rust catalogue fitter. Its defaults come from Appendix F, using three ropes per held-out check and all four for future catalogue inputs. The revised plan includes the dynamic-priority fallback and uses the first rebound and settling scores to verify the baseline unloading rule. C1's three ratings tests passed again. Its gauge algebra applies directly to the initial exact-static fit and can be reused with a trial static value in C5. Recomputing the report's estimator on all four ropes gave a median time seed of 1.669926 s and a set fraction of 0.413829. The Rust fitter work resumes with C2 after confirmation. [Phase C](DEVELOPMENT_PLAN.md#phase-c-fit-the-rope-from-three-manufacturer-values) · [Rope-model report](docs/physics/rope-models/rope-models.pdf)

### 2026-12-04 · C2 complete · about 6 minutes · 50 production Rust lines + 9 test-only lines

`CalibrationDefaults::IFT_TWO_CATCH_V1` supplies the power-law defaults for a new catalogue rope. In the four Appendix F fits the exponent was fixed at 1.25. Pooling them gives a recovery-time seed of 1.669926 s and a softening fraction of 0.413829. At each trial recovery time, `shortening_factor_s` evaluates the fitted line and clamps it at zero. Figure 12 shows the four fitted pairs and the line. [Rust defaults](crates/fall-core/src/ratings/defaults.rs) · [Handbook page 11](docs/physics/physics.pdf)

Run `python -B docs/physics/plots/calibration_defaults.py` to regenerate the figure and verify the estimates. All five coefficients in each of the four held-out rows matched Appendix D. Training on all four ropes also matched all five values exported by the native Rust example (absolute and relative tolerances of 10⁻¹³). All 22 native tests passed. The Wasm library and Rustdoc built offline, rustfmt and Clippy passed, and the dependency tree contained only `fall-core`. [Verification script](docs/physics/plots/calibration_defaults.py) · [Rust tests](crates/fall-core/tests/ratings.rs)

### 2026-12-04 · C2a complete · about 5 minutes · 87 production Rust lines + 88 test-only lines

`SingleRopeRatings::trial_material` combines C1's static split, the rated dynamic elongation and the calibration defaults. `TrialMaterial::material_law` constructs the branches used by the drop rig. For IFT rope 2, the archived instantaneous stiffness implies a share of 0.760732893. Using the defaults from ropes 1, 3 and 4 and the archived recovery time of 2.883386 s reproduced the initial and softened retarded stiffnesses (45.675146 and 4.703598 kN) and shortening coefficient (9.531576 s). Page 12 shows how the stiffness change increases equilibrium extension at body weight. Run `python -B docs/physics/plots/trial_material.py` to regenerate Figure 13. [Trial material](crates/fall-core/src/ratings/trial.rs) · [Physics handbook](docs/physics/physics.pdf)

The 80 kg replay crossed 1569.064 N once on loading. Over 0.45 s at 100 µs per step, every sampled tension and height agreed with a replay using the Appendix D coefficients directly to within 10⁻⁶ N and 10⁻¹⁰ m. All 24 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library, Rustdoc and 12-page handbook built, rustfmt and Clippy passed, and the dependency tree listed only `fall-core`. [Drop 2 regression](crates/fall-core/tests/trial_material.rs) · [Reference fit](docs/physics/rope-models/catalogue-fits.csv)

### 2026-12-04 · C2b complete · about 5 minutes · 79 production Rust lines + 72 test-only lines

`SingleRopeRatings::quarter_sine_seed` estimates the starting gauge share analytically and returns it with the bounded recovery-time seed. For IFT ropes 1–4 the shares were 0.559755, 0.657102, 0.618018 and 0.776554. Each matched the Python `explicit_seed` result to within 10⁻¹³ using the three header ratings and that rope's held-out Appendix D defaults. The boundary test covers both time and share limits. Figure 14 compares the starting shares with the report's final fits. [Rust estimate](crates/fall-core/src/ratings/seed.rs) · [Regression tests](crates/fall-core/tests/rating_seed.rs) · [Handbook page 13](docs/physics/physics.pdf)

Run `python -B docs/physics/plots/quarter_sine_seed.py` to regenerate the Python reference CSV and figure. All 26 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library, Rustdoc and 13-page handbook built, rustfmt and Clippy passed, and the dependency tree contained only `fall-core`. [Figure and fixture generator](docs/physics/plots/quarter_sine_seed.py)

### 2026-12-04 · C3 complete · about 7 minutes · 116 production Rust lines + 73 test-only lines

`TrialMaterial::predict_ratings` computes the recovered 5 kg and 80 kg gauge lengths and interpolates force and extension peaks separately on the 1 ms first-arrest grid. For the archived rope 3 coefficients, Rust with 50 µs steps gave 8.350036 kN peak tension, 32.03149% dynamic elongation and 6.00% static elongation. Its hanging and first-bottom depths were 2.474186 m and 3.362800 m. Appendix D predicts 2.474186 m and 3.362758 m, while IFT measured 2.504 m and 3.402 m. Figure 15 shows the force peaking about 18 ms before the bottom. [Rust prediction](crates/fall-core/src/ratings/prediction.rs) · [Results CSV](docs/physics/plots/rating-prediction.csv) · [Handbook page 14](docs/physics/physics.pdf)

Halving the step from 100 to 50 µs changed the peak by 0.0358 N, dynamic elongation by 0.00149 percentage points and bottom depth by 0.0413 mm. The analytical static rating and hanging depth agreed at both steps. Run `python -B docs/physics/plots/rating_prediction.py` to reproduce the figure, both replays and their comparison tolerances. The script also checked the Rust vertices against an independent interpolation of the native trace. All 28 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library, Rustdoc and 14-page handbook built, rustfmt and Clippy passed, and the core dependency tree listed only `fall-core`. [Reproduction script](docs/physics/plots/rating_prediction.py) · [Regression tests](crates/fall-core/tests/rating_prediction.rs)

### 2026-12-04 · C4 complete · about 9 minutes · 169 production Rust lines + 90 test-only lines

`SingleRopeRatings::correct_once` makes one bounded least-squares correction in stiffness share and log recovery time while preserving the static gauge. Using the rope 3 quarter-sine estimate and defaults from ropes 1, 2 and 4, the share moved from 0.61802 to 0.72557 and the time from 1.46542 to 1.96971 s. In a 50 µs replay the force residual improved from −0.23628 to −0.14283 kN and the dynamic elongation residual from −2.93565 to −0.69938 percentage points. Static elongation stayed at 6.00%. SciPy's first correction gave −0.14291 kN and −0.69878 percentage points. [Rust correction](crates/fall-core/src/ratings/correction.rs) · [Replays at matched parameters](docs/physics/plots/rating-correction.csv) · [Handbook page 15](docs/physics/physics.pdf)

Run `python -B docs/physics/plots/rating_correction.py` to reproduce the CSV and Figure 16. At both Rust parameter pairs the independent Python replay agreed within 0.00010 kN and 0.0022 percentage points. The tests also cover an outward-pointing step at the bounds, a probe at log time zero and a full step that worsens the fit but improves when halved. All 32 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library, Rustdoc and 15-page handbook built, rustfmt and Clippy passed, and the dependency tree contained only `fall-core`. [Reproduction script](docs/physics/plots/rating_correction.py) · [Regression tests](crates/fall-core/tests/rating_correction.rs)

### 2026-12-04 · C4a complete · about 13 minutes · 165 production Rust lines + 106 test-only lines

`SingleRopeRatings::fit_exact_static` varies the stiffness share and recovery time at the reported static elongation. It tries the quarter-sine estimate and up to two alternative starts, with a caller-supplied total allowance and at most 90 trial evaluations per start. Each sensitivity probe and backtracking attempt counts. The returned trial carries its own predictions. When no match is found, the fitter retains the smallest finite scaled dynamic error it evaluated, including trials from earlier starts. [Rust fitter](crates/fall-core/src/ratings/exact_static.rs) · [Regression tests](crates/fall-core/tests/exact_static_fit.rs)

For IFT rope 3, using only training ropes 1, 2 and 4 for the defaults, the sixteenth evaluation passed the reference restart threshold and the nineteenth passed Appendix D’s tighter final acceptance check. At 50 µs steps the result was 8.35000 kN, 32.03000% dynamic and 6.00% static, with a share of 0.76760 and a recovery time of 2.48790 s. The synthetic 8.35 kN / 32.00% / 8.50% case used 237 evaluations across three starts and reached the 5 s upper bound. Rust returned 8.31568 kN and 31.48374% dynamic. Python independently reached the same bound and gave 8.31559 kN and 31.48238%. [Per-budget results](docs/physics/plots/exact-static-fit.csv) · [Handbook page 16](docs/physics/physics.pdf)

Run `python -B docs/physics/plots/exact_static_fit.py` to reproduce Figure 17 and the comparison with Python. All 36 native tests passed with `cargo test -p fall-core --locked --offline`. The Wasm library, Rustdoc and 16-page handbook built, rustfmt and Clippy passed, and the core dependency tree contains only `fall-core`. [Reproduction script](docs/physics/plots/exact_static_fit.py)

### 2026-12-04 · C5 complete · about 8 minutes · 177 production Rust lines + 80 test-only lines

`SingleRopeRatings::fixed_time_trials` reuses the bounded two-variable solver at 0.1 s, 1 s and a supplied time cap. It varies the stiffness share and trial static elongation, with the original manufacturer ratings available for comparison. Each candidate uses its own 80 kg hanging length and the reported dynamic elongation to construct its softened stiffness. The regressions cover rebuilding a returned material, a trial gauge outside the catalogue input range and independent budgets at the three times. [Fixed-time fits](crates/fall-core/src/ratings/fixed_time.rs) · [Gauge and material](crates/fall-core/src/ratings/trial.rs) · [Tests](crates/fall-core/tests/fixed_time_trials.rs)

For the 8.35 kN / 32.00% / 8.50% synthetic triple, the fixed-static solution gave 8.31568 kN and 31.48374% dynamic. Freeing the gauge at 5 s matched both dynamic targets in 13 further evaluations at 50 µs steps. The fitted static elongation was 8.01827%, a shortfall of 0.48173 percentage points. Python gave 8.01701%. Both searches reached the upper share bound at 0.1 s and 1 s with a remaining dynamic mismatch. Page 17 shows all three results and how the two dynamic errors change between the two 5 s materials. [Handbook](docs/physics/physics.pdf) · [Rust and SciPy results](docs/physics/plots/fixed-time-trials.csv)

Run `python -B docs/physics/plots/fixed_time_trials.py` to reproduce the comparison and Figure 18. All 39 native tests passed with `cargo test -p fall-core --locked --offline`, and the shared solver reproduced all 20 archived C4a Rust rows exactly. The Wasm library, Rustdoc and 17-page handbook built, rustfmt and Clippy passed, and the core dependency tree contains only `fall-core`. [Reproduction script](docs/physics/plots/fixed_time_trials.py)

### 2026-12-04 · C5a complete · about 8 minutes · 167 production Rust lines + 84 test-only lines

`SingleRopeRatings::closest_static_fit` searches from materials that match both dynamic ratings. It tries the rated static gauge directly and bisects the gauge interval when the bounded correction fails. It compares the gauge reconstructed from each qualifying replay, retains the best 5 s candidate, and widens to 15 s above an absolute static residual of 0.0001 percentage points. It also tries 15 s when the initial searches find no dynamic match. [Rust fitter](crates/fall-core/src/ratings/closest_static.rs) · [Regression tests](crates/fall-core/tests/closest_static.rs)

For the synthetic 8.35 kN / 32.00% / 8.50% case, the 5 s cap gave 8.01828% static. After widening, all three ratings matched at a recovery time of 6.36585 s with a 50 µs substep. Halving the substep gave 6.36820 s, compared with 6.37056 s in the report's adaptive Python fit. With the same dynamic targets, a 2.00% static target gave 3.86017% at the upper share bound and a 10.00% target gave 9.60748% near the 15 s cap. Both dynamic residuals passed their matching thresholds in every returned case. [Handbook page 18](docs/physics/physics.pdf) · [Rust and SciPy comparisons](docs/physics/plots/closest-static.csv)

Run `python -B docs/physics/plots/closest_static.py` to reproduce Figure 19 and the comparison using the report's constrained optimizer. All 43 native tests passed with `cargo test -p fall-core --locked --offline`. The four archived C5 Rust replays reproduced exactly. The Wasm library, Rustdoc and 18-page handbook built, rustfmt and Clippy passed, and the core dependency tree contains only `fall-core`. [Reproduction script](docs/physics/plots/closest_static.py)

### 2026-12-04 · C5b complete · about 15 minutes · 289 production Rust lines added + 151 test-only lines

`ratings::fit_single_rope` takes the three catalogue values in kN and percent and returns the material, reconstructed ratings, signed errors, fit status and calibration version. If the bounded search misses the dynamic pair, it returns the best finite trial it found, weighting 0.1 kN like one percentage point of dynamic elongation. It distinguishes agreement on all three ratings, agreement on both dynamic ratings, an approximate result, an invalid field and a search with no usable replay. The result also flags ratings outside the observed IFT ranges. [Native interface](crates/fall-core/src/ratings/catalogue.rs) · [Bounded search](crates/fall-core/src/ratings/approximation.rs) · [Tests](crates/fall-core/tests/catalogue_fit.rs)

The synthetic 9 kN / 40% / 6% triple gave 8.797 kN / 34.963% / 5.391%. The 4 kN / 8% / 6% case selected an interior recovery time of 0.875 s, at the 40% trial static gauge bound. Independent three-variable SciPy fits agreed with both Rust dynamic predictions within 0.0002 kN and 0.002 percentage points. Replaying the returned coefficients reproduced all three reported ratings exactly. [Handbook page 19](docs/physics/physics.pdf) · [Numerical comparisons](docs/physics/plots/catalogue-fit.csv)

Run `cargo run --release -p fall-core --example catalogue_fit -- 9 40 6` for one native fit or `python -B docs/physics/plots/catalogue_fit.py` to regenerate the comparisons and Figure 20. All 48 tests passed, and the fitter reproduced the coefficients and ratings in all eight archived C5a Rust rows exactly. The Wasm library, Rustdoc and 19-page handbook built, rustfmt and Clippy passed, and the core dependency tree contains only `fall-core`. [Reproduction script](docs/physics/plots/catalogue_fit.py)

### 2026-12-04 · C6 complete · about 9 minutes · 0 production Rust lines in the simulation core

Fitted each IFT rope from its published ratings and the Appendix F defaults estimated from the other three ropes. All four fits matched all three ratings. At the 50 µs mechanical step, the largest relative change from an Appendix D coefficient was 0.043% (drop 2's shortening coefficient). The native and adaptive Python falls with their respective materials differed by at most 6.48 N and 0.83 mm on a 1 ms grid through 4.5 s. Refitting and replaying at 25 µs reduced those maxima to 3.34 N and 0.42 mm. The CSV lists the training ropes, inputs, coefficients and reconstructed ratings for all twelve comparisons. [Numerical results](docs/physics/plots/held-out-fits.csv)

Handbook pages 20–21 show the comparison and all eight overlays. Each force loop uses its own engagement height and ends at its own first rebound apex. Height retains the orifice datum and the report's camera-clock alignment. The late oscillations on drops 1–3 remain visible. Run `python -B docs/physics/plots/held_out_fits.py` to reproduce the CSV and figure. Both regenerated byte for byte. The example's sparse output agreed exactly with sampling the full run, and all four pooled C5b fits reproduced their archived coefficients and ratings. All 48 native tests passed, as did rustfmt, Clippy, Rustdoc and the Wasm build. [Physics handbook](docs/physics/physics.pdf) · [Reproduction script](docs/physics/plots/held_out_fits.py)

### 2026-12-04 · C6a complete · about 7 minutes · 0 production Rust lines

Scored the four held-out C6 materials on Appendix D's clocks. At the 50 µs Rust step the four-rope mean first-pulse RMS error was 0.4364 kN. Mean absolute errors were 4.64 cm for the first apex, 0.30884 kN for the second force peak, 5.87 cm for second-loading travel at 1.5 kN, 2.75 cm for rest height and 2.89 cm for centred tail amplitude. With 25 µs steps the second-peak score was 0.30847 kN, compared with the report's 0.30811 kN. The catalogue crossing uses each C6 material. The published second-loop figure in Appendix D uses history fits, whose measured crossing positions also reproduced. [Per-drop scores](docs/physics/plots/held-out-scores.csv) · [Four-rope means](docs/physics/plots/held-out-score-means.csv)

Page 22 compares the crossing positions and late RMS motion for all four ropes. On drop 2 the predicted rest height was only 0.04 cm high while the late RMS motion was 5.22 cm against 1.39 cm measured. Run `python -B docs/physics/plots/held_out_scores.py` to reproduce both CSVs, the figure and the score table. They regenerated byte for byte. An independent calculation from the native channels checked the pulse RMS, apex, crossing, equilibrium and tail errors. All 48 native tests passed and the 22-page handbook built. [Physics handbook](docs/physics/physics.pdf) · [Reproduction script](docs/physics/plots/held_out_scores.py)

### 2026-12-04 · C6b complete · about 8 minutes · 0 production Rust lines

The Appendix D.6 selector and native fits at both 50 and 25 µs chose shortening multipliers of 1, 1.25, 1.5 and 1 when holding out drops 1–4. Each choice used five candidates and only the other three ropes. With 50 µs steps the selected rule reduced the mean absolute centred tail-amplitude error from 2.89 to 1.78 cm and the second-loading travel error at 1.5 kN from 5.87 to 4.30 cm. The first-apex error grew from 4.64 to 9.06 cm and the first-pulse force RMS error from 0.436 to 0.496 kN. The deployed calibration retains the baseline multiplier of one to protect the first rebound. [Candidate scores and selections](docs/physics/plots/shortening-training.csv) · [Held-out scores](docs/physics/plots/shortening-scores.csv) · [Four-rope means](docs/physics/plots/shortening-means.csv)

Handbook page 23 shows the first rebound and centred tail of drop 3 with both rules. Run `python -B docs/physics/plots/shortening_tradeoff.py` to regenerate the numerical results, table and figure. All six regenerated files reproduced byte for byte. All twelve baseline score rows matched C6a exactly, the three reconstructed ratings agreed across the tested multipliers, and all 48 native tests passed. [Physics handbook](docs/physics/physics.pdf) · [Reproduction script](docs/physics/plots/shortening_tradeoff.py)

### 2026-12-04 · C6c complete · about 9 minutes · 0 production Rust lines added + 27 test-only lines

The public fitter matched a synthetic label of 8.0 kN impact force, 32% dynamic elongation and 7.0% static elongation with the pooled four-rope defaults. Refitting at the centre and the two rounding limits of each input gave 27 distinct triples. All 27 matched, and a separate replay reconstructed all three ratings. On this rig the first-bottom depths spanned 3.25 cm, first rebound apex heights 4.12 cm and second force peaks 0.129 kN. Handbook page 24 gives the contributions of each rating and plots how the height spread changes through both catches. [Full results](docs/physics/plots/catalogue-rounding.csv) · [Physics handbook](docs/physics/physics.pdf)

Editing and restoring the dynamic elongation returned bit-identical material fields. Repeating the nominal case in fresh processes also reproduced all 4,501 exported samples. Run `python -B docs/physics/plots/catalogue_rounding.py` to regenerate the CSV, range table and figure. All three reproduced byte for byte. All 49 native tests, formatting and Clippy passed. [Reproduction script](docs/physics/plots/catalogue_rounding.py) · [Public fitter tests](crates/fall-core/tests/catalogue_fit.rs)

### 2026-12-04 · C7 complete · about 5 minutes · 0 production or test Rust lines added to the simulation core

The new `fall-wasm` crate links only `fall-core`. Its headless entry points start the 80 kg reference drop from six material coefficients, advance up to 1,024 whole steps per call, and return time, height, velocity, strain and instantaneous tension. Node loaded the compiled module without host imports. Splitting a batch of 1,024 steps into two calls returned identical sample values. Rejected calls preserved the run. [Adapter](crates/fall-wasm/src/lib.rs) · [Build and comparison instructions](README.md#compare-the-native-and-webassembly-drops)

Run `node crates/fall-wasm/check-drop.mjs` to compare the archived C6c nominal material on both targets. All 4,501 pairs matched on a 1 ms grid from engagement through 4.5 s using 50 µs steps. The largest differences from the rounded native CSV were 5.014 × 10⁻¹³ m in height, 5.119 × 10⁻¹³ m/s in velocity and 5.102 × 10⁻¹⁰ N in tension. Handbook page 25 records all five checks and their tolerances. The 49 Rust tests, formatting and workspace Clippy checks passed. [Comparison script](crates/fall-wasm/check-drop.mjs) · [Physics handbook](docs/physics/physics.pdf)

### 2026-12-04 · C7a complete · about 5 minutes · 0 production or test Rust lines added to the simulation core

The headless Wasm adapter now calls the same three-rating fitter as the native example. Its JavaScript reader copies six material coefficients, reconstructed ratings, signed residuals, fit status, calibration version and the IFT coverage flag. Rejected inputs identify the field, and a numerically inconclusive fit returns its own status. Checked that successive fits preserve an earlier JavaScript result and an active drop sample. [Rust adapter](crates/fall-wasm/src/ratings.rs) · [JavaScript function](crates/fall-wasm/ratings.mjs)

Run `node crates/fall-wasm/check-fit.mjs` to reproduce handbook page 26. The 8.0 kN / 32% / 7.0% input gave identical coefficients and predictions on both targets. For 9.0 kN / 40% / 6.0%, both reported `Approximate` and predicted 8.797 kN / 34.963% / 5.391%. The 8.35 kN / 32% / 2.0% input returned `DynamicMatch` on both with a +1.860 percentage point static residual. Across these fits with `ift-two-catch-v1`, the largest relative coefficient difference between targets was 1.53 × 10⁻¹⁰. All 49 native Rust tests, formatting, Clippy and the C7 comparison of 4,501 drop samples passed. [Comparison script](crates/fall-wasm/check-fit.mjs) · [Physics handbook](docs/physics/physics.pdf)
