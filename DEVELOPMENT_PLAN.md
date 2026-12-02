# Development plan for the climbing fall simulator

The first change puts the running JavaScript engine behind a small interface. The main deliverable is then a dependency-free Rust physics library, with a working native calculation, a WebAssembly build of the same equations, and a physics handbook that grows with the code. Changes visible to a site visitor, the local interactive program and downloadable packages come in the final phase. Keep the JavaScript engine runnable throughout. [Architecture](ARCHITECTURE.md) · [Current progress](DEVELOPMENT_PROGRESS.md)

## How to take one chunk

1. **Before every chunk**, read the progress log and send the owner a short proposal with the chunk ID, the change in ordinary language, likely files and Rust symbols, the physics or equation to review, one concrete check, a time estimate and the estimated number of added core lines. Wait for explicit confirmation of that chunk. Approval of this plan authorizes the sequence only as a plan.
2. **Allow at most 30 minutes per confirmed chunk**, including coding, comments, checks, handbook edits and the progress entry. Each table row below is one independently proposed chunk. The times are estimates. Narrow a proposal before starting if it looks too large. If a check fails or the time runs short, stop by the deadline, record the partial result and propose a smaller continuation. Ask the owner when a choice affects the physics, a public interface or the agreed scope.
3. **Add at most 300 lines of production Rust simulation core per chunk, including comments.** Count gross physical additions against the working tree at chunk start, including new files, Rustdoc and replacement lines. From B3 onward, exclude test-only code. Put simulation tests in `crates/fall-core/tests/` and record their line count separately. Solver, fitter and mechanics used by the simulation count wherever they live. Harnesses, adapters, plotting, TeX, UI and packaging have the same time limit and an unrestricted line count. If a single derivation would genuinely be clearer in a larger change, explain why splitting hurts review, give the estimated overage and wait for an explicit exception **before** adding those lines. Prefer a split that leaves the comments intact.
4. **Finish with something the owner can review.** Point to the changed symbols and handbook section, give the command run and the observed result, and record any open question or failed check. Update [DEVELOPMENT_PROGRESS.md](DEVELOPMENT_PROGRESS.md) even for a partial chunk. Propose the next chunk immediately if useful, then wait for its confirmation. The owner makes all Git commits.

## What goes where

| Location | Responsibility |
|---|---|
| Existing JavaScript world and runner | Runnable historical comparison. The first adapter delegates to the current world and runner. The adapter owns engine operations, while the view owns presentation. [World](resources/physics-engine/physics-world.js) · [Runner](resources/simulation-runner.js) · [View](resources/user-interface/simulation-view.js) |
| Proposed Cargo workspace, starting with `crates/fall-core/` | All physical state, constitutive laws, units, integrators, constraint and calibration solvers. Rust standard library only, including transitive and linked numerical dependencies. No clocks, serialization, renderer or host APIs in the core. Use Rustdoc and inline derivations as extensively as in the JavaScript core. Explain assumptions, signs, units, branches, failure conditions and approximation errors at the implementing symbol. |
| Proposed native and Wasm adapters | A small headless harness calls the core for reference runs and figure data. The Wasm adapter advances bounded batches. Later the native CLI, loopback server and web worker use the same core. File formats and any host dependencies belong here. |
| [Physics handbook](docs/physics/physics.tex) and [plot tools](docs/physics/plots/draw_friction.py) | Human-readable equations, reasons for model choices, named source files and functions, validation cases and figures. The first page documents the existing engine. Add a section about each Rust model when its first working calculation lands. |
| [JS SLS captures](baselines/js-sls/README.md) and [measurement report](measurements/drop_fit/README.md) | The seven captures answer what changed relative to the old solver. The four measured drops answer how well the new rope reproduces real force and displacement. The Python fitter supplies an independent numerical reference. |

## Phase A. Put the existing engine behind the simulation interface

Keep this first change internal. Preserve the current controls, drawing, graph definitions, save files, step schedule and Stop behavior. Use resolved positions after jitter whenever comparing runs.

| Chunk | Minutes | Work and review check |
|---|---:|---|
| A1 | 20 | Introduce a JavaScript adapter that accepts resolved input and run settings and constructs the existing world and runner once. Route preview through it. Include the adapter in the page and the headless recorder's script load order. Compare the preview from the same coordinates before and after the change. |
| A2 | 25 | Delegate stepping, progress and cancellation to that adapter. Keep physical samples independent of styling and map them to the existing display frames in the view. Check one completed default fall and that Stop returns the frames already captured. |
| A3 | 20 | Replay the saved default and free-end inputs using the existing recorder's special setup where needed. Compare default trajectories and peak force and the four exit events and landing time on equivalent physics steps. Check that the existing UI opens a saved replay. Record the adapter boundary and move on to Rust. |

## Phase B. A native Rust material and an 80 kg reference drop

Use SI quantities and double precision. Give each piece of material its own internal strain and softening history. The same material update and mechanical stepping rule should run the rating rig and the later segmented world. A Rust implementation of an equation earns a companion explanation and a check the owner can reproduce.

| Chunk | Minutes | Work and review check |
|---|---:|---|
| B1 | 15 | Create the workspace and core crate, pin the installed toolchain and Wasm target for the project, and establish native test and Wasm library build commands. Inspect the core dependency tree. |
| B2 | 20 | Write the scalar velocity-first step for a point mass under a supplied force. Document positive direction and the order of updates. Check free fall from rest and how the position error changes on halving the step. |
| B3 | 20 | Implement a linear tensile spring with its rest length and stored energy. Check zero tension when slack, and the period against an analytic solution over an interval kept in tension. This gives a reference for the time integrator. |
| B4 | 20 | Implement the reference SLS spring, including its relaxation state and the mapping from JS compliance, spring split and relaxation time. Compare a prescribed hold with the analytic relaxation and the JS material. |
| B5 | 20 | Implement the recommended instantaneous tension law, `T = K max(strain − z, 0)^p`, with shared coefficients and per-piece retarded strain `z`. Check that two pieces of the same rope with different rest lengths give equal axial tension at equal strain and internal state. |
| B6 | 25 | Add the scalar backward-Euler solve for taut material, the faster relaxation during shortening and exact slack decay. Document the root bracket and the transition between slack and taut. Check a hold, an unload and recovery against the Python law. |
| B7 | 20 | Locate the first upward crossing of the impact-softening threshold, switch retarded stiffness once and integrate the remaining substep. Check continuity of displacement, velocity and internal strain and convergence of the crossing time. |
| B8 | 25 | Assemble the 80 kg single-mass rig from the preceding pieces. Start from the reference engagement conditions, accept fitted coefficients directly and emit time, height, strain and tension from a native development harness. Check the first catch against one Python reference curve. |
| B9 | 20 | Plot loading and rebound for that drop from the Rust output. Compare the force–elongation loop and the first two force peaks with the independent solver. Halve the step and record how much the peaks and lowest height move. |

## Phase C. Fit the rope from three manufacturer values

Use the conventions and defaults already derived from the measurements. The owner should be able to follow one complete fit from a catalogue entry to the force curve. [Calibration derivation and data](measurements/drop_fit/README.md#calibration-from-manufacturer-ratings) · [Reference fitter](measurements/drop_fit/ratings.py)

| Chunk | Minutes | Work and review check |
|---|---:|---|
| C1 | 20 | Define the three input quantities, their units and supported range. Implement the algebraic 5 kg / 80 kg static relation and conversion to rope coefficients. Reconstruct the stated static elongation for one measured triple. |
| C2 | 20 | Implement the explicit loading estimate for the stiffness split and initial relaxation time. Document the assumed force history and the empirical population constants. Compare one starting guess with Python. |
| C3 | 20 | Extract the predicted impact force and dynamic elongation from the short reference drop with the same engagement reference, hanging length, time grid and peak interpolation as the fitter. Check the residuals at known coefficients. |
| C4 | 25 | Implement one bounded two-parameter correction in stiffness split and log relaxation time. Check its direction and size against the reference on the rope for which the explicit estimate is least accurate. |
| C5 | 20 | Add iteration, stopping at catalogue precision, and report residuals when bounds or convergence limit the fit. Return the fitted coefficients and calibration version for reuse. Check a converged fit and an out-of-range input. |
| C6 | 25 | Run all four triples, using the same population defaults as the Python comparison being reproduced. Overlay force–elongation and height over time for the measured and predicted drops. Record peak and rebound errors, channel alignment, rounding sensitivity and the limitations of four ropes. |
| C7 | 20 | Exercise the one-mass calculation in a minimal headless Wasm adapter and compare with native samples at the same times. Record tolerances informed by time-step refinement. Keep this as an early build and numerical check. |

## Phase D. Build the climbing world in Rust

The world owns the bodies. A rope, a sling and a contact can act on the same body in a step. Keep body IDs stable across topology changes. Coordinates, ownership and integration order may differ from JavaScript. Named harness attachments leave room for articulated climbers and belayers, and surface queries leave room for additional wall geometries.

The vertical rig in Phases B and C stays as a reference. D1 introduces a 3D vector, D2 gives bodies vector positions and velocities, and D3 applies the velocity-first update component by component to the sum of all forces on each body. In D4 a segment measures the distance between its endpoints, evaluates the same scalar material law, and pulls each endpoint toward the other with the resulting tension. A vertical 3D drop should reproduce the 1D trajectory. Rotating a taut segment should rotate its endpoint forces and preserve their magnitudes.

| Chunk | Minutes | Work and review check |
|---|---:|---|
| D1 | 20 | Add only the 3D vector operations needed for forces and point-mass motion. Check the axes, projection and zero-length convention. |
| D2 | 20 | Introduce world-owned fixed and moving bodies, stable IDs and named attachments. Check that two connections can refer to the same moving body and that a stale ID cannot reach another body. |
| D3 | 20 | Accumulate forces at a common state and advance each moving body once using the rule from B2. Check equal and opposite impulses for two connected masses and the support reaction on a fixed endpoint. |
| D4 | 25 | Build a straight segmented rope with distributed mass and rest length. Give every segment a material state and join its ends to independent bodies. Compare uniform extension with the single spring, checking both mass and stored energy. |
| D5 | 20 | Account for the baseline rope's stretch and bend damping as distinct physical options. Document what each dissipates and avoid counting constitutive losses twice. Check rigid translation and one damped oscillation. |
| D6 | 25 | Implement the unilateral length constraint for a static sling between two arbitrary attachments. Check zero transmitted tension while slack, engagement length, and momentum of two moving ends. |
| D7 | 20 | Add a plane surface query for signed gap and normal, plus contact response for floor and wall. Check a falling point, a resting point and contact with an overhanging plane. |
| D8 | 25 | Couple sling and surface constraints through bounded iterations. Detect engagement or contact within a step and advance the remaining time. Check a slung carabiner against a wall and report penetration, length error and constraint reaction. Split event localization into its own chunk if needed. |
| D9 | 25 | Add a persistent, light, flexible sling centreline with gravity, length-preserving links and wall contact. Check that the shape sags when slack and straightens at full span while only the endpoint constraint transmits load. |
| D10 | 20 | Introduce the ordered rope path through a fixed or moving guide. Sum the two strand tension vectors at the carabiner. Check the resultant for a known angle, including straight-through and reversed strands. |
| D11 | 25 | Implement frictionless transfer of unstretched length and associated mass between adjacent spans. Track paid-through length in either direction. Verify conservation and reversal at one guide. |
| D12 | 25 | Transport material history with the moving rope as segments split or join. Preserve boundaries between pieces with different softening histories. Follow a marked piece through a draw and check total mass and rest length before and after. |
| D13 | 25 | Add the sticking bound and frictional sliding for taut strands, reversal and an explicit slack-strand rule. Check the tension ratio when sticking and the sign of energy dissipation during slip, including a moving guide. |
| D14 | 25 | Give rope ends explicit bare, tied or blocked states. For a bare end, locate passage of the last material through the draw, remove that clip and finish the step. Check that a slack rope stays threaded and a stopper cannot pass. |
| D15 | 20 | Record physical samples with stable IDs, changing rope and sling shapes, clip membership and events. Compute extrema at integration cadence. Vary only the capture interval and check that peaks and event times agree. |

## Phase E. Compare the complete core and settle the physics

Use one adapter for resolved inputs and a headless comparison driver. Match initial positions, velocities, slack, distributed mass, rope coefficients and contacts. Record model version, time step, mesh, capture interval and force window. Keep raw and filtered quantities distinguishable. Use the same SLS in both engines first, then change only the rope model.

| Chunk | Minutes | Work and review check |
|---|---:|---|
| E1 | 25 | Map the archived default fall to a versioned resolved scenario. Document coordinates, units, initial material state, attachments and run settings so the CLI and UI can reuse it. Check the initial shape and masses. |
| E1b | 20 | Run that scenario in Rust with the same SLS coefficients. Overlay climber and belayer trajectories, endpoint forces and first rebound with JS. Investigate one discrepancy per follow-up chunk. |
| E2 | 25 | Run the UIAA-style fall and its separate hanging reference. Reconstruct the dynamic elongation and filtered impact using the archived definitions and compare the raw peak as well. |
| E3 | 20 | Replay the static preload, rest and gauge readings. Compare lengths at 5 kg and 80 kg and the resulting static elongation. Report where the time-dependent result differs from the fitter's equilibrium relation. |
| E4 | 20 | Run the two matched five-draw falls (frictional and frictionless). Compare paid-through length, carabiner and bolt loads, end forces and first-catch height. Add the Rust overlay to the handbook. |
| E5 | 20 | Run the grounded-belayer traverse. Check whether the belayer descends, all four exit events in order, and tip landing. Explain how JS's segment-length release threshold and the Rust tip-passage rule affect the exit times. |
| E6 | 25 | On one demanding case halve the step at fixed mesh, then refine the mesh with a sufficiently small step. Plot peak force and time, lowest height and rebound. Record convergence, constraint error and runtime before choosing defaults. |
| E7 | 20 | Compare the recommended law and SLS in the same resolved fall. The JS synthetic dynamic elongation (43.736%) exceeds the fitter's 40% catalogue limit. Start with directly supplied SLS coefficients. Discuss a clearly labelled research extrapolation with the owner before using that triple for the new law. Keep the ordinary catalogue range and report any fit residuals. |
| E8 | 20 | Run a representative complete fall with the same core compiled for native and Wasm. Compare trajectories, forces, event order and time at matched settings. Time integration independently of capture and transfer. Link the comparison and its reproduction command in the handbook. |

Record bolt reaction and sling tension so later protection failure has an observable load. If breakage is selected for the first release, insert three separately confirmed 20–25 minute chunks here. First agree on a physical load or averaging interval and demonstrate convergence. Then release a failed bolt or sever a sling at a located threshold crossing with unbreakable defaults. Finally verify load redistribution and continued rope threading. Faceted walls and articulated figures can build on D2 and D7 in later releases.

## Phase F. Discuss the capture format, then implement conversion

The current replay JSON repeats body IDs, field names, colors and drawing dimensions across frames. The default replay member is **26.47 MiB raw / 8.64 MiB deflated**. The four-draw free-end replay is **91.41 / 22.44 MiB** by the same measures. These are replay members alone, excluding the accompanying diagnostic CSV and run metadata. A candidate should beat the compressed baseline on equal information, preserve short events, and be practical to open and seek in a browser. [Current storage code](resources/user-interface/storage-manager.js) · [Capture contents](baselines/js-sls/README.md#read-the-comparison-data)

**Starting proposal for discussion.** Compare compressed, column-oriented JSON against a small versioned manifest plus compressed binary blocks of numeric channels. Write units, coordinate conventions, body IDs, roles and fixed geometry once. Keep engine, solver, coefficients, resolved initial state where available, capture times, force definitions, events and summaries. Use explicit times when the sampling schedule is irregular, including partial runs. Changing rope vertex counts need per-frame offsets or topology records. Start with lossless double precision and preserve absent channels explicitly. Any quantization needs measured errors on both peaks and geometry and a separate decision.

Store physical dimensions that affect contact or mechanics with the physical data. Let the viewer supply default colors, drawn line widths and glyph sizes by role. An optional presentation section could preserve custom styles once per body and record time-varying legacy overrides when needed. A replay lacking resolved inputs is still playable. A converter must preserve that provenance and avoid inventing data for a rerun. Keep the on-disk encoding independent of the core's in-memory samples.

| Chunk | Minutes | Work and review check |
|---|---:|---|
| F1 | 20 | Inventory the actual on-disk and browser saves, including string-encoded body snapshots, changing rope geometry, optional channels, old styles and stopped runs. Specify what a viewer must reproduce and what a reproducible rerun additionally needs. |
| F2 | 25 | Prototype the two layouts offline on the same default and free-end replays. Compare raw and compressed bytes, decode time, peak memory, seek cost and round-trip error. Include plain compressed legacy JSON as the control. |
| F3 | 15 | **Present the format to the owner and wait for discussion and explicit agreement before finalizing it.** Show a small worked example, measured size savings, precision, appearance policy, compatibility and tradeoffs. Record the chosen layout and open questions in the progress log. |
| F4 | 25 | Following agreement, write the versioned format specification and implement a reader and writer for one complete fixture. If one direction fills the chunk, propose the other separately. Verify geometry, optional fields and events through a lossless round trip. |
| F5 | 25 | Provide a documented offline old-capture converter with explicit input and output paths. Share the legacy decoding rules with the UI where practical. Exercise plain exported replays and extracted baseline replays, including older string snapshots and missing metadata. Write a new file and preserve the original. |
| F6 | 20 | Compare converted and original frame counts, times, object identities, rope shapes, forces and graph series. Report any presentation differences agreed in F3 and publish the conversion command and actual file sizes. |

## Phase G. Connect the shared UI and distribute the executables

| Chunk | Minutes | Work and review check |
|---|---:|---|
| G1 | 25 | Turn the native harness into a local `fall run` command for versioned resolved scenarios and results. Check that a saved run and a partially completed run can be read by the approved decoder. |
| G2 | 25 | Connect the Wasm adapter in a browser worker. Bound the work per message and deliver captured batches, progress and cancellation. Check that cancelling retains the completed frames. |
| G3 | 25 | Add the native loopback run service and a `fall serve` command for the same UI assets. Check that a local request exercises the same inputs and yields the same result as `fall run`. |
| G4 | 25 | Wire both adapters to the shared controls. Keep the JavaScript engine selectable and direct `index.html` launch usable. Show the models each engine accepts, reuse fitted coefficients when ratings are unchanged and surface fit failures. Compare preview, completion and Stop on one resolved fall. |
| G5 | 25 | Extend file and browser-storage loading to recognize both the current JSON and the agreed format. Import an old untouched save, its converted counterpart and a new result in the real UI. Compare animation geometry and force graphs. Preserve existing browser saves. |
| G6 | 20 | Add export in the agreed format and exercise save/load on a long and a stopped run. Verify download and local-storage behavior at the existing quota boundary. Revisit config-only export and the remaining user-facing tasks with the owner. [README to-do list](README.md#to-do-list) |
| G7 | 20 | Test the static site under the GitHub Pages repository subpath and the local interactive UI offline. Compare a representative run across browser and native hosts, timing integration, frame transfer and rendering separately. |
| G8 | 25 | Package one native target with its UI assets and selectable JS engine. Test unpack-and-run, `fall run` and `fall serve` on a clean target machine without development tools. Repeat as a separately confirmed chunk for each additional target (proposed Windows x64, macOS arm64, Linux x64). |
| G9 | 20 | Prepare versioned release archives, checksums, supported-platform notes and download links. Verify a staged Pages build and a downloaded package, then present the release for owner review. |

## Maintaining the physics handbook

Use [the TeX source](docs/physics/physics.tex) as the entry point and add topic files with `\input` as it grows. For each new piece of physics, explain the question first, define the variables and units, derive the model and update, explain the choice and where it breaks down, then name the Rust module and symbol implementing each important relation. Point back from Rustdoc to the corresponding equation or section. Distinguish an analytic check, a comparison between engines and a laboratory measurement in the captions.

Keep each figure's driver with its generated TikZ source. Read recorded or freshly exported numeric data, convert units at the axis boundary, and identify the scenario, model, step, mesh and filters. Useful figures at the implementation points above are the force–elongation loop through rebound (B9), all four measured drops (C6), sling shape and tension through engagement (D9), frictional and frictionless catches (E4), and step and mesh convergence (E6). If common unit formatting becomes useful, extend the plotting wrapper with the SI conventions already used in [the UI](resources/units.js).

The [friction figure](docs/physics/plots/draw_friction.py) uses the two archived staggered falls. The [free-fall diagram](docs/physics/plots/free_fall_step.py) uses the exact speed at each step boundary. The [linear spring figure](docs/physics/plots/linear_spring.py) shows tension and stored work. The [SLS hold](docs/physics/plots/sls_hold.py) compares analytic relaxation with the recorded JS material. The [power-law figure](docs/physics/plots/power_law.py) shows how retarded strain shifts the force–elongation curve for IFT rope 2. These scripts use the copied [latexplot.py](docs/physics/plots/latexplot.py). The following commands rebuild the figures and the handbook from the repository root with Python, NumPy, Matplotlib and a TeX installation with TikZ.

```sh
python -B docs/physics/plots/draw_friction.py
python -B docs/physics/plots/free_fall_step.py
python -B docs/physics/plots/linear_spring.py
python -B docs/physics/plots/sls_hold.py
python -B docs/physics/plots/power_law.py
python -B docs/physics/plots/rope_recovery.py
python -B docs/physics/plots/impact_softening.py
python -B docs/physics/plots/drop_rig.py
python -B docs/physics/plots/drop_rebound.py
latexmk -cd -pdf -interaction=nonstopmode -halt-on-error docs/physics/physics.tex
```

The generated figure sources are included, so the final command alone builds the [handbook PDF](docs/physics/physics.pdf). Rebuild affected figures and compile the handbook when their equations, source symbols or inputs change.

The [recovery figure](docs/physics/plots/rope_recovery.py) also needs Cargo and SciPy. It runs the native [hold and release example](crates/fall-core/examples/rope_recovery.rs) and checks tension and retarded strain against the Python drop-fit law.

The [impact-softening figure](docs/physics/plots/impact_softening.py) uses the same tools. It runs a [ramp and hold](crates/fall-core/examples/impact_softening.rs) and compares the first threshold crossing at four step sizes with an adaptive Python reference.

The [first-catch figure](docs/physics/plots/drop_rig.py) runs the [80 kg native drop](crates/fall-core/examples/single_mass_drop.rs) with the archived fit and compares the full coupled trajectory with the ratings fitter. [CSV and command-line options](README.md#run-the-80-kg-reference-drop)

The [rebound comparison](docs/physics/plots/drop_rebound.py) uses the same fit and native example through the second catch. It regenerates the force–elongation and height plots and the [time-step comparison](docs/physics/plots/drop-rebound-metrics.csv).
