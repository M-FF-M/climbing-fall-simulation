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
| [JS SLS captures](baselines/js-sls/README.md) and [measurement report](measurements/drop_fit/README.md) | The falls, rating fixtures and tabletop push show what changed relative to the old solver. The four measured drops answer how well the new rope reproduces real force and displacement. For Phase C, the [rope-model report](docs/physics/rope-models/README.md) supplies the catalogue calibration and its independent numerical reference. |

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

Implement the report's **1D Rust power-law fitter** for an 80 kg dynamic single rope. The native and Wasm entry points take three catalogue values in kN and percent and use the same material update as a simulated fall. Return reusable material coefficients, the three reconstructed ratings and signed residuals, fit status and a calibration version. Phase G connects this operation to the UI. C1 requires finite inputs, impact above the hanging weight, dynamic elongation in (0, 40]% and static elongation in (0, 10]%. A valid triple outside the training sample, a poor fit and an invalid catalogue input should each be identifiable. Other test masses or strand counts need a separate rig profile. [Report, Appendices D and F](docs/physics/rope-models/rope-models.pdf) · [Catalogue reference implementation](docs/physics/rope-models/code/catalogue_study.py)

### Calibration to reproduce

- **Learn the missing parameters from two catches.** Use the `power` rows fitted through the second rebound in Appendix F. Keep the report's exponent $p=1.25$ and first-loading softening threshold $2W$, where $W=80g$. For each training rope compute the added equilibrium strain at body weight, $W/K_{r1}-W/K_{r0}$, and divide it by that rope's rated dynamic extension in strain units, $d(1+\epsilon_{80})$. Take the median of those ratios as $\rho$. Use the median fitted recovery time as the starting guess for $\tau$. Fit a straight line $b=a\tau+c$ by ordinary least squares to the training ropes' shortening coefficients and times. Use $\max(0,a\tau+c)$ at the **target's fitted time**. The report's baseline uses a multiplier of one. [Two-catch coefficients](docs/physics/rope-models/two-catches.csv) · [Appendix D defaults for each held-out rope](docs/physics/rope-models/catalogue-defaults.csv)
- **Keep validation and deployment distinct.** To reproduce a report row, derive defaults using only the other three ropes, then give the fitter the held-out rope's three ratings. For a new catalogue rope, apply the same estimator once to all four training ropes and embed that versioned set of constants in Rust. Recomputing it gives $\rho=0.413829$, $\tau_{\rm seed}=1.669926$ s and $b=\max(0,4.656759\tau-3.756936\,\mathrm{s})$ with $\tau$ in seconds. These are rounded review values. Generate the runtime constants at full precision. The deployed fitter needs no files, specimen ID or Python installation.
- **Reconstruct what the ratings measure.** Start each trial at first engagement with fresh material, an unloaded 2.60 m span, a 0.30 m fixed leg and speed $\sqrt{2g(4.60\,\mathrm{m})}$. Take $P$ from the first loading tension peak, compared with the filtered header value. Read force and extension on the reference's 1 ms grid over the first 0.45 s and interpolate their maxima separately with three-point parabolas. Check the Rust integration substep by halving it. Predict the recovered equilibrium lengths at 5 and 80 kg, then compute $s=L_{80}/L_5-1$ and $d=L_{\rm bottom}/L_{80}-1$. The bottom's travel from engagement is a separate observable. For each trial set the added retarded strain at $W$ to $\rho d_{\rm rated}(1+\epsilon_{80})$, so $W/K_{r1}=W/K_{r0}+\rho d_{\rm rated}(1+\epsilon_{80})$. [Rating observables and seed](measurements/drop_fit/ratings.py) · [IFT gauge reconstruction](docs/physics/rope-models/catalogue-gauges.csv)
- **Give both dynamic ratings priority.** First use C1's exact static relation and the reference quarter-sine loading estimate. Refine the stiffness share $u$ and $\log\tau$ with bounded first-drop replays. Use $0.005\leq u\leq0.995$ and $0.01\leq\tau\leq5$ s initially. If that misses the dynamic pair, vary the trial static elongation as well. Seek both dynamic equalities, minimize the absolute static residual among those solutions, and extend the time cap to 15 s if needed. The report searches trial static fractions from 0.001 to 0.40 in this fallback. These are internal search bounds. C1's public input range still applies to the reported rating. If the bounded search cannot match the dynamic pair, return its best finite result by squared dynamic residuals scaled by **0.1 kN and one percentage point**, with all three residuals and an approximate-fit status. This last path implements the report's stated policy for new inputs. Its Python power-law search finds solutions for all four IFT triples and raises an error if it finds no feasible dynamic pair. [Search and bounds](docs/physics/rope-models/code/catalogue_study.py) · [Reference predictions](docs/physics/rope-models/catalogue-fits.csv)

### Implementation order

Each row is a separately confirmed chunk under the time and production-line limits above. Add the corresponding equations, assumptions and checks to the physics handbook as the Rust code lands.

| Chunk | Minutes | Work and review check |
|---|---:|---|
| C1 · complete | 20 | Keep `SingleRopeRatings::from_catalogue` and `static_coefficients`. They already implement the units, supported domain and initial equilibrium split. The existing drop-2 gauge test is still applicable. |
| C2 · complete | 25 | Use the report's `two_catch_defaults` in an offline reproduction script. Add a documented Rust `CalibrationDefaults` for the power law, its version and the all-four constants. Check all four leave-one-out rows against the archived power-law defaults and the pooled constants against Rust. |
| C2a · complete | 20 | Construct a trial material from C1's split, the training defaults and a proposed recovery time. Derive the post-impact stiffness and shortening coefficient in SI units. Recover the split from the drop-2 report coefficients. At its fitted time, compare the pre- and post-impact stiffnesses and $b$ with the archived values, and check the $2W$ switch. |
| C2b · complete | 20 | Implement the quarter-sine seed using the median time, clipped to the initial time bounds, and the same softening fraction. Check the estimated share against Python before running any correction. |
| C3 · complete | 25 | Use `SingleMassDrop` to predict $P,d,s$ for supplied coefficients. Check drop 3's 80 kg hanging depth and first bottom separately against the gauge CSV. Compare the three ratings at two substeps. Derive parity tolerances from that refinement and the reference sampling. |
| C4 · complete | 25 | Implement one bounded correction in share and log time using the two scaled dynamic residuals. Compare the residual before and after the step on the same Python trial. Keep the core dependency-free. |
| C4a · complete | 20 | Iterate the exact-static fit from the explicit seed and the reference alternative starts $(u,\tau)=(0.2,0.07\,\mathrm{s})$ and $(0.65,0.55\,\mathrm{s})$ as needed. Set solver tolerances below catalogue rounding and retain the best finite trial at the evaluation limit. Verify one converged triple and one boundary hit. |
| C5 · complete | 25 | Reuse the two-variable solver at 0.1 s, 1 s and the current time cap to find dynamic matches with a free static trial. Factor C1's gauge algebra so target and trial static values stay distinct. Check a reference case where releasing static improves the dynamic pair. |
| C5a · complete | 25 | Search along the feasible solutions for the nearest static rating. Keep the best 5 s candidate when widening to 15 s. The report widens when the remaining static residual exceeds $10^{-6}$ in fractional strain. Use a power-law fixture with an active bound, since the four IFT power-law fits already match all three ratings. Verify that a closer static match preserves the dynamic pair. |
| C5b · complete | 25 | Complete the best-approximation path for incompatible triples and expose the versioned native fit result. Exercise exact, approximate, invalid and numerically inconclusive cases. Check that the bounded search returns the signed residuals of the material actually returned. |
| C6 · complete | 25 | Run the four held-out triples with their respective Appendix F defaults and compare coefficients and reconstructed ratings against the report's `power` rows. Overlay Rust force–elongation and height on the measured traces with the same engagement alignment. |
| C6a · complete | 25 | Reproduce the report's early and late scores. The four-rope means include 0.436 kN first-pulse RMS error, 4.6 cm first-apex and 0.308 kN second-peak mean absolute errors. Check the second-loading displacement at 1.5 kN, rest-height bias and RMS motion about each trace's own mean over 2.0–3.5 s. |
| C6b · complete | 20 | Verify the settling trade-off against Appendix D.6. Its training-selected stronger damping reduced mean tail-amplitude error from 2.89 to 1.78 cm but increased first-apex error from 4.6 to 9.1 cm. Retain the baseline shortening rule for this calibration version. Settling is an offline validation criterion. |
| C6c · complete | 20 | Exercise the deployed all-four defaults on a new catalogue-style triple. Check residuals, sensitivity to rating rounding and repeatability of the returned material. This exercises the public operation separately from held-out validation. |
| C7 · complete | 20 | Exercise the one-mass calculation in a minimal headless Wasm adapter and compare with native samples at the same times. |
| C7a · complete | 20 | Expose the three-rating fit in the headless Wasm adapter. Compare coefficients, reconstructed ratings, calibration version and status with native for a matched and a poor fit. G4a uses this operation. |

## Phase D. Build the climbing world in Rust

The world owns the bodies. A rope, a sling and a contact can act on the same body in a step. Keep body IDs stable across topology changes. Coordinates, ownership and integration order may differ from JavaScript. Named harness attachments leave room for articulated climbers and belayers, and surface queries leave room for additional wall geometries.

The 1D rig and manufacturer fitter keep the current tension-only linear and power-law springs, slack recovery and signed SLS reference. D1–D4 add vector motion and apply the same tensile law along each segment. Check a taut vertical trajectory against 1D and rotate it to check the force directions. Give the 3D world its own mechanics for what happens when the ends approach: a piece can buckle sideways while retaining its material length. Use that simulated centreline for rendering, surface contact and guide passage. [Five top-down JS reference shapes and resolved inputs](baselines/js-sls/tabletop/README.md)

| Chunk | Minutes | Work and review check |
|---|---:|---|
| D1 | 20 | Add only the 3D vector operations needed for forces and point-mass motion. Check the axes, projection and zero-length convention. |
| D2 | 20 | Introduce world-owned fixed and moving bodies, stable IDs and named attachments. Check that two connections can refer to the same moving body and that a stale ID cannot reach another body. |
| D3 | 20 | Accumulate forces at a common state and advance each moving body once using the rule from B2. Check equal and opposite impulses for two connected masses and the support reaction on a fixed endpoint. |
| D4 | 25 | Build a straight segmented rope with distributed mass and rest length. Give every segment a material state and join its ends to independent bodies. Compare uniform extension with the single spring, checking both mass and stored energy. |
| D4a | 25 | In 3D, give a short piece local resistance to axial compression. Start with a compressive branch below its unloaded material length, with a continuous transition to zero force. Document how this length relates to retarded strain, so a recovering tensile element can still go slack. Retain the signed SLS as a direct JS comparison without adding compression twice. Check compression and release of one piece, a taut stretch, and the original 1D drop tests. |
| D4b | 25 | Give the 3D rope a small elastic resistance to changes in direction between adjacent segments. Derive a discrete bending energy from curvature and bending stiffness, scaled by the local segment length. Check zero force on a straight rope, restoring forces on a bent rope, and the same bending energy on a circular arc when the mesh is refined. Document this stiffness as independent of the three tensile ratings. |
| D5 | 20 | Account for the baseline rope's stretch and bend damping as distinct physical options. Document what each dissipates and avoid counting constitutive losses twice. Check rigid translation and one damped oscillation. |
| D6 | 25 | Implement the unilateral length constraint for a static sling between two arbitrary attachments. Check zero transmitted tension while slack, engagement length, and momentum of two moving ends. |
| D7 | 20 | Add a plane surface query for signed gap and normal, plus contact response for floor and wall. Check a falling point, a resting point and contact with an overhanging plane. |
| D7a | 20 | Reproduce the 80 cm tabletop fixture in Rust with both retained initial shapes, the smooth bow and the seeded sideways offsets. Use the archived coordinates, frictionless plane, 20 cm jaw drive and hold. For each shape, overlay the JS and Rust centrelines at the five archived jaw positions with equal axis scales. Compare contour length, lateral extrema, sharp turns and signed jaw reaction through the hold. A physical tabletop image with known scale would independently constrain bending stiffness. |
| D7b | 25 | Halve the step and separately double the segment count on the tabletop fixture. Check that the missing 20 cm of span is taken up in the curved path and report how the shape and largest turns change under refinement. Check hanging sag under gravity and the taut vertical force history. Carry the accepted 3D settings into the four-draw release in E5 and show its slack centreline as well as exit times. |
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
| G4a | 20 | Connect the three manufacturer fields to the Phase C fitter on browser and local hosts. Show the fitted ratings, residuals and any extrapolation or convergence message. Change one rating, verify the cache refreshes, and run a 3D fall with the returned coefficients on both hosts. |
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
python -B docs/physics/plots/static_rating.py
python -B docs/physics/plots/calibration_defaults.py
python -B docs/physics/plots/trial_material.py
python -B docs/physics/plots/quarter_sine_seed.py
python -B docs/physics/plots/rating_prediction.py
python -B docs/physics/plots/rating_correction.py
python -B docs/physics/plots/exact_static_fit.py
python -B docs/physics/plots/fixed_time_trials.py
python -B docs/physics/plots/closest_static.py
python -B docs/physics/plots/catalogue_fit.py
python -B docs/physics/plots/held_out_fits.py
python -B docs/physics/plots/held_out_scores.py
python -B docs/physics/plots/shortening_tradeoff.py
python -B docs/physics/plots/catalogue_rounding.py
latexmk -cd -pdf -interaction=nonstopmode -halt-on-error docs/physics/physics.tex
```

The calibration-defaults script also uses SciPy for the report module and Cargo on the command path to read the compiled Rust constants. The generated figure sources are included, so the final command alone builds the [handbook PDF](docs/physics/physics.pdf). Rebuild affected figures and compile the handbook when their equations, source symbols or inputs change.

The [recovery figure](docs/physics/plots/rope_recovery.py) also needs Cargo and SciPy. It runs the native [hold and release example](crates/fall-core/examples/rope_recovery.rs) and checks tension and retarded strain against the Python drop-fit law.

The [impact-softening figure](docs/physics/plots/impact_softening.py) uses the same tools. It runs a [ramp and hold](crates/fall-core/examples/impact_softening.rs) and compares the first threshold crossing at four step sizes with an adaptive Python reference.

The [first-catch figure](docs/physics/plots/drop_rig.py) runs the [80 kg native drop](crates/fall-core/examples/single_mass_drop.rs) with the archived fit and compares the full coupled trajectory with the ratings fitter. [CSV and command-line options](README.md#run-the-80-kg-reference-drop)

The [rebound comparison](docs/physics/plots/drop_rebound.py) uses the same fit and native example through the second catch. It regenerates the force–elongation and height plots and the [time-step comparison](docs/physics/plots/drop-rebound-metrics.csv).
