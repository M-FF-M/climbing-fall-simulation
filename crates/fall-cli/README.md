# Native fall runner

`fall run SCENARIO.json --output RESULT.fallcap` takes the initial mesh, material, guide friction, supports, gravity and clocks from a resolved `fall-scenario` file. Versions 1–3 describe a single signed SLS rope. Version 4 also accepts a fitted power-law rope. The original JSON object, including provenance and material coefficients, is stored in `manifest.rerun.input`. The open-source Rust host packages handle JSON, gzip and the console interrupt. The core and Wasm workspace can still be built offline with an empty Cargo cache. [Build and run commands](../../README.md#run-a-resolved-fall-locally) · [Scenario fields](../../scenarios/README.md#resolved-scenario-fields)

Version 5 adds an independent [belayer tether](../../scenarios/README.md#belayer-tether-in-version-5). Version 6 adds an optional [hold before release](../../scenarios/README.md#preparation-before-release-in-version-6). Older scenarios keep their immediate release. New UI runs with slack normally hold both harnesses and every draw for 0.25 s. This preparation finishes before the recorder starts. Stop during preparation can therefore take until release to produce the initial frame.

The release is frame zero. The runner rounds the capture interval and the force averaging window to the nearest whole number of nominal solver steps, with a minimum of one. Recorded channels use the effective window and the manifest reports the effective frame rate. `--stop-at SECONDS` sets an optional stopping time in simulation seconds, within the requested duration. A final fractional solver step can reach a time between regular samples. Ctrl+C finishes the current solver step and saves the completed frames. A rejected solver step yields a capture with the last accepted time, a failure reason and a nonzero process exit. The output path must be new.

The run record carries the requested duration, last accepted solver time, nominal capture rate and outcome. Each frame includes named point positions, loads, rope geometry and energies. The body force average and running maxima are updated every regular solver step. A moving eye also records its rope load, a sling its curved centreline and impulse on the bolt. The scene records rope threading, tip arrivals and clearances, sling catches, and plane impacts of named bodies. A clearance ends that eye’s threading interval at the solver event time. The writer compresses groups of up to 128 frames and holds the compressed groups and events in memory until the run ends. [Recording channels](src/record.rs) · [File format](../../docs/capture-format-v1.md)

To view a run, select the output `.fallcap` file under **Load from file** on the first setup screen. The same picker accepts legacy JSON replays. Playback works with the local HTML file, a static site or `fall serve`. The last sample and solver times can differ when a run ends between frames. To inspect the exact times from the repository root, pass the output filename to the reference reader.

```sh
node -e "const r=require('./captures/codec/capture.cjs').openCapture(process.argv[1]); console.log(r.count, r.frame(r.count-1).time, r.manifest.run); r.close()" target/stopped.fallcap
```

After building the release executable, run the independent cross-check from the repository root.

```sh
node crates/fall-cli/verify.cjs
```

The check reads all four seconds of the default run against the archived Rust harness heights and climber-end force. It compares every field of a stopped prefix with the complete run, checks a release-only slung scene, seeks across a free-end clearance, and exercises an existing output path and an unsupported scenario version. Supply the executable path as an optional argument when using another build directory. [Verification script](verify.cjs) · [Archived reference](../../scenarios/comparisons/default-fall/README.md)

### Run the fitted IFT specimen

From the repository root, after building the release executable and the browser worker, run

```sh
target/release/fall run scenarios/ift-drop4.v4.json --output target/ift-drop4.fallcap
node crates/fall-cli/verify-worker.cjs --fitted
```

The second command uses Python 3.10 or later, Cargo and headless Edge (or a Chromium executable passed after `--fitted`). It checks all 4,001 heights against the archived E9 trace. The archive reports the magnitude of rope load on the mass. To compare the signed axial tension recorded by both hosts, the checker reruns the independent E9 harness, verifies its height and load magnitude against the archive and reads the signed last-piece tension from that same run. [Resolved specimen and coefficients](../../scenarios/README.md#fitted-power-law-material-in-version-4) · [Original force and height trace](../../scenarios/comparisons/ift-drop4/README.md)

## Native loopback service

The [offline and static-site check](../../scenarios/comparisons/runtime/README.md) uses fresh browser profiles, the GitHub Pages project path and the loopback service. It compares elapsed time through the first rebound for the same archived SLS setup on all three engines.

`fall serve` listens on `127.0.0.1:8000` and prints the URL to open. Use `--port 0` for an available port or `--port PORT` to choose one. An explicit `--site-dir DIRECTORY` selects the site. Otherwise the server looks for `index.html` beside the executable and falls back to the working directory for a bare Cargo build. At startup it reads `index.html`, `main.js`, public assets under `resources/` and the published scenario JSONs if present. Restart the server to pick up site edits. Ctrl+C ends the service. [Portable Windows package and checks](../../distribution/README.md)

The local API accepts the same resolved scenario JSON as `fall run`. A background thread records one fall at a time. The service keeps the four latest jobs in memory, including the active one. Download a capture to keep it after exiting the service. HTTP clients use the job URL returned in the `Location` header.

| Request | Result |
|---|---|
| `GET /api/v1` | Service name, API version, supported resolved scenario versions and the optional fitting endpoint. |
| `POST /api/v1/fit` | Send a JSON object with `impactForceKN`, `dynamicPercent` and `staticPercent` (up to 1 KiB). Returns the same material, ratings, residuals and fit status as the browser fitter. |
| `POST /api/v1/runs` | Send a resolved scenario with `Content-Type: application/json` (up to 16 MiB). Returns HTTP 202, the job URL and its status. Optional `?stopAt_s=0.13745` has the same meaning as `fall run --stop-at 0.13745`. An active solver returns HTTP 409 for a competing start. |
| `GET /api/v1/runs/{id}` | Returns `state`, `frameCount` and `run` with the last accepted solver time, requested duration and outcome. Poll until the state is `finished` or `error`. |
| `POST /api/v1/runs/{id}/stop` | Request a stop before the next solver step. Poll the same job until its capture is ready. Repeated stop requests preserve the result. |
| `GET /api/v1/runs/{id}/capture` | Downloads the original `.fallcap` bytes when finished. An unfinished recording returns HTTP 409. A solver failure can still produce a finished capture with `run.outcome` set to `failed` and the accepted frames. A recording error has state `error` and an explanatory message. |

For example, open the printed URL and paste the following into the browser console to submit the default fall.

```js
const scenario = await (await fetch('/scenarios/default-fall.v1.json')).text();
const started = await fetch('/api/v1/runs', {
    method: 'POST', headers: {'Content-Type': 'application/json'}, body: scenario
});
if (!started.ok) throw Error((await started.json()).error);
const job = started.headers.get('Location');
```

Inspect progress with `await (await fetch(job)).json()`. To stop early, enter `await fetch(job + '/stop', {method:'POST'})`. Once the job is finished, enter `location.assign(job + '/capture')` to download it. The site uses this same API when you select native Rust.

To reproduce the native comparison after building the release executable, run the following from the repository root. The check starts a temporary server, loads the site assets, submits the four-second default fall, and compares complete and stopped downloads byte for byte with separate `fall run` invocations. [Verification script](verify-serve.cjs)

```sh
node crates/fall-cli/verify-serve.cjs
```

## Rope models and manufacturer ratings

Select the rope model first in **Rope properties**. The final step offers compatible engines.

| Model | Rope parameters | Engines |
|---|---|---|
| Linear spring | Enter the elasticity constant directly. | JavaScript |
| Standard linear solid (SLS) | Enter the elasticity constant or choose **Estimate SLS elasticity from manufacturer data**. This shortcut weights the static estimate by 30% and the dynamic estimate by 70%. The stiffness split and relaxation time are fixed. | JavaScript, browser Rust, native Rust |
| Power law with recovery | Enter impact force in kN and both elongations in percent. The Phase C fitter estimates six material coefficients using the 1D single-rope test with an 80 kg mass. | Browser Rust, native Rust |

Switching models restores each model’s entries and engine choice during the current setup. SLS remembers both the manual elasticity and its estimate mode. Its manufacturer fields and the power-law fields have separate values. Rope weight and the two damping inputs are shared. **Reset** on the rope step restores the original rope fields for all models and clears the cached fit.

New setups default to power law when a Rust fitter is available. The browser normally fits in a WebAssembly worker, even for native falls. A browser without worker or WebAssembly support can use a local service advertising `/api/v1/fit`. Editing the ratings terminates the worker or discards the pending service response. The form reuses the last successful fit for the same three numbers. **Next** becomes available when the fitter returns a usable material. An error leaves the fields editable and offers a retry. The table shows predicted minus entered ratings in kN and percentage points. Values below half a displayed unit in the last decimal place show as approximately zero. Hover over a difference for its full value.

The message distinguishes a match on all three ratings, a match on both dynamic ratings with a static discrepancy, and the best approximate result found within the search budget. A separate message flags extrapolation beyond the four IFT ropes. The 3D run uses the full-precision coefficients and the E9 bending defaults of 0.0004 N·m² and 20 mm guide bearing length. A 3D fall can give different peaks and elongations from the 1D calibration. [Fitter and residuals](../../resources/wasm/ratings.mjs) · [Scenario fields](../../scenarios/README.md#fitted-power-law-material-in-version-4)

The power-law controls show the selected exponent. `ift-two-catch-v2` preserves complete matches at 1.25, then tries a short list of alternative powers when needed. A difficult search can take several seconds. The 1D fit assumes dynamic extension relative to the rope under the hanging mass and static elongation relative to the 5 kg gauge. A saved setup contains the ratings and refits on import. A resolved recording retains its exact material, including the exponent. [How powers are compared](../../measurements/drop_fit/exponents/README.md)

## Using the engine selector

Choose **Simulation engine** in the final setup step. JavaScript is the initial choice for linear and SLS ropes and works from a local HTML file. **Rust in browser** is the initial choice for a power-law rope and works both from the local HTML file and over HTTP. **Rust on this computer** becomes available when the page detects a compatible native API at its own loopback address. Start `fall serve` from the repository root and open its printed URL to use the native solver.

The progress display uses accepted solver time. **Stop** finishes the current worker batch or requests cancellation of the native job. The animation and graphs then show every frame already captured, including a single release frame if the worker stopped immediately. A solver failure displays its reason alongside any captured prefix. A host error such as a busy native solver returns to the same setup so you can retry or switch engines.

Run the end-to-end check after building the release executable. It uses a one-second version of the default fall, seed 61793, 70 nominal rope segments, a 10 µs solver step, 200 FPS capture and a 50 ms force-averaging window. It submits the actual form, stops both Rust hosts, compares each stopped frame with the corresponding completed run and reads the force from the graph. [Browser cases](verify-controls-page.mjs)

```sh
node crates/fall-cli/verify-preview.cjs --controls
node crates/fall-cli/verify-preview.cjs --controls --fitted
node crates/fall-cli/verify-preview.cjs --controls --immediate
```

The second check switches models, exercises the SLS estimate, verifies cache reuse and tests an edited rating. It also checks worker failure, retry, reset and the extrapolation message. Both Rust hosts receive the same fitted scenario and display the completed animation and force graphs. The third check repeats the historical SLS run with the preparation disabled. The direct-file cases exercise the power-law fit and both browser engines. The SLS checks also remove the ground in each engine, verify that the wall remains and check the untethered belayer’s height after 100 ms.

For the prepared SLS fixture, the largest difference between the two hosts was 17.28 N at a single 5 ms sample time. The 50 ms average of the climber's net load differed by at most 1.33 N and the climber-end peak by 6.26 N. The test checks the raw difference against 1% of the catch for this case and retains the original 10 N sample bound for the immediate and fitted cases. It separately checks the peak (10 N), averaged load (5 N), initial rope positions (10 nm) and climber height (5 mm). These are regression checks for these inputs.

`node crates/fall-cli/verify-preview.cjs --controls --fitted` checks the lower-power case, including cache reuse, native and Wasm playback and recorded coefficients. `--boa` runs an additional comparison at 10 µs, `--boa --immediate` skips the pre-release hold and `--boa-5us` halves the step. The Boa comparison reports whether individual samples meet the older fixture’s bounds separately from checks on input, peak, height and replay. The observed sample differences exceed those bounds. [Measured differences and settings](../../measurements/drop_fit/exponents/README.md#spatial-replay)

## Verify setup files

An editable `.setup.json` file contains `format` set to `fall-setup`, `version` set to `2` and a `settings` object. Keys follow the form input IDs. Number values use the displayed units, including milliseconds for the physics step, kN for impact force and percentages for both elongations. Draw indices start at zero. The final draw height agrees with the value on the basic form.

With slings enabled, `draw-0-sling-length` and the corresponding fields for the other draws give lengths in metres. Opening a version 1 file supplies the historical 0.20 m on every draw.

`settle-rope` enables the pre-release hold when slack is positive. Version 1 files reopen with this option off.

`ground-present` controls whether the floor is included in the world and recording. The editable setup retains `ground-level` in metres even while the floor is off. The wall is always present.

The previously disabled `belayer-fixed` checkbox now selects a tether for a moving belayer. Its three inputs are `belayer-bolt-height`, `belayer-bolt-sideways` and `belayer-sling-length`, all in metres. `fixed-anchor` still ties the rope directly to a fixed support. Choose at most one. [Resolved tether](../../scenarios/README.md#belayer-tether-in-version-5)

| Selected method | Rope inputs in addition to the model, weight and damping |
|---|---|
| Linear | `elasticity-constant` |
| Direct SLS | `sls-estimate` set to `false` and `elasticity-constant` |
| Estimated SLS | `sls-estimate` set to `true` and all three ratings |
| Power law | `impact-force`, `dynamic-elongation` and `static-elongation` |

The file contains the active method only. Loading validates the fields before replacing the current form, generates a fresh preview and makes the imported values the reset defaults. The fitter recomputes power-law coefficients. If the requested engine is unavailable, the basic and final steps identify the compatible alternative. A subsequent download records the selected engine. If the fitter cannot run on this host, opening a power-law setup leaves the current edits in place. [Validation](../../resources/user-interface/setup-file.js) · [Form workflow](../../resources/user-interface/setup-workflow.js)

After building the executable, run this check in the repository root.

```sh
node crates/fall-cli/verify-preview.cjs --setups
```

The check uses temporary browser profiles to compare downloaded JSON with the reopened settings over HTTP and from a local HTML file. It exercises zero and multiple draws, four rope input methods, a fresh fit, switching off the ground, rendered help icons, unavailable engines, invalid files, Back, Reset and downloading the edited inputs again after a run. [Browser test](verify-setups-page.mjs)

## Verify replay loading

After building the executable, run this check from the repository root. It uses temporary browser profiles and leaves your saved simulations alone.

```sh
node crates/fall-cli/verify-preview.cjs --replays
node crates/fall-cli/verify-preview.cjs --exports
```

The check opens a legacy recording and its converted copy through the file picker and both browser save lists. It compares animation and force-graph pixels at each frame, checks graph coordinates and verifies that the storage strings stay unchanged. It also checks failed imports, changing drawing order and a nonuniform clock.

The check records a fresh native default fall with `--stop-at 0.63745`. It compares all 638 frames against the reference reader through HTTP and by opening the local HTML file. The last sample is at 0.637 s. The test compares every point, rope vertex, instantaneous force and centred average, plus the scene planes and solver stop time. [Browser checks](verify-replays-page.mjs) · [Capture format](../../docs/capture-format-v1.md#open-a-recording-in-the-simulator)

The `--exports` check downloads a completed four-second, 1,000 FPS browser Rust run and a JavaScript run stopped from the local HTML page. It compares all reopened frames and the resolved release, then uses the Node reader to inspect the downloaded files in private temporary folders. It checks the SHA-256 digest and sample clocks, named storage, the exact automatic entry size limit, rotation and a real browser quota failure. The number of frames captured before the JavaScript stop depends on machine speed. [Export checks](verify-exports-page.mjs) · [Storage limits](../../docs/capture-format-v1.md#save-a-recording)

## Browser worker

### Shared setup preview

Opening the setup form samples a small random offset for each harness and draw. Editing the form retains those offsets. New sling bolts lie on the wall. The preview shows the layout before any hold. Run uses that world for JavaScript or its resolved scenario for Rust. Changing the capture rate preserves the settled release. The solver step sets the numerical resolution of both preparation and fall. [Setup and handoff](../../resources/user-interface/simulation-view.js)

For either Rust host, `FallSetupPreview.spatialScenario()` exports the release geometry and selected material before integration. It walks the springs in rope order and includes each guide as a vertex, the unloaded lengths and mass shares of the adjacent pieces, the fixed or slung hardware, planes, and solver, capture and force-averaging intervals. On a coarse mesh a JavaScript piece between two attachments can carry zero rope mass. The Rust host requires positive mass per piece. The exporter identifies this case and suggests increasing the segment count. [Scenario export](../../resources/resolved-scenario.js)

From the repository root, build the release executable and run the comparison in an installed Chromium browser. The browser and executable paths are optional arguments in that order.

```sh
cargo build --release --locked --manifest-path crates/fall-cli/Cargo.toml --bin fall --target-dir target
node crates/fall-cli/verify-preview.cjs
```

With preparation off, the check compares JavaScript, Wasm and native release frames against one preview. It checks every dynamic rope vertex, harness, eye, bolt and sling endpoint, including mixed lengths on two wall slopes. The preview and Rust use the same twelve-link initial tether shape. A low-draw test checks every sling vertex against every barrier in the preview and in all three engines. It covers a slab, two overhangs, a climbing-rope catch and an unsupported belayer caught by the tether after removing the floor. With preparation on it checks stationary supports, the settled rope, a release-only Stop, and agreement across two capture rates. A separate catch test reopens both Rust recordings and checks the tether event and load. [Browser cases](verify-preview-page.mjs) · [Native comparison](verify-preview.cjs)

The following checks exercise bolt loads, preparation and shared harnesses without a browser. The last check also varies wall angle, floor, pin separation and tether length over 35,847 geometries. [Geometry and assumptions](../../docs/physics/physics.pdf#page=108)

```sh
cargo test --locked --offline -p fall-core --test settling --test sling_shape --test coupled_constraints
cargo test --locked --manifest-path crates/fall-cli/Cargo.toml --target-dir target --test mounts
node crates/fall-cli/verify-mounts.cjs
```

### Running the worker directly

The CLI and browser share the resolved scenario reader, world, recording channels and step schedule. The repository includes the compiled spatial module next to its worker, so serving the site requires only static files. The rating fitter and single-mass drop adapter use their existing Wasm module. [Shared run loop](src/run.rs) · [Worker entry points](src/worker.rs)

Opening `index.html` directly loads `resources/wasm/file-modules.js` as a classic script. It supplies the same worker functions and both WebAssembly binaries to local workers, avoiding module imports and requests for neighbouring files under `file:`. Each binary is decoded inside its worker when needed. HTTP pages load the individual modules on demand. Run `node crates/fall-cli/build-worker.mjs` after editing the workers, their shared helpers or the Rust implementation and keep the generated script with the two `.wasm` files.

For a local run, serve the repository root with `python -m http.server 8000 --bind 127.0.0.1`, open `http://127.0.0.1:8000/`, and enter the following in the browser console.

```js
const {runSpatialFall} = await import('./resources/wasm/spatial-run.mjs');
const scenario = await (await fetch('./scenarios/default-fall.v1.json')).text();
const stop = new AbortController();
const done = runSpatialFall(scenario, {signal: stop.signal});
```

Enter `stop.abort()` to stop early, or let the calculation finish. Then inspect the result.

```js
const result = await done;
console.log(result.run.outcome, result.frames.length,
    result.frames.at(-1).time, result.run.lastSolverTime_s);
```

Pass `onBatch({frames, events, run, scene})` as an option to receive new data as it becomes available. The release is the first frame. Each subsequent batch advances up to `stepsPerBatch` nominal solver steps (default 128, range 1–256) and returns up to eight scheduled frames. Progress uses the accepted solver time, including between frames. The client requests the next batch after the callback returns or its promise settles. A stop retains any batch already in flight. The result contains all frames in order and the final scene with events and attachment intervals. A rejected solver step returns a partial result with the reason in `run.reason`. Invalid inputs and loading errors reject the promise. [Browser API](../../resources/wasm/spatial-run.mjs) · [Worker](../../resources/wasm/spatial-worker.mjs)

### Rebuild and verify

With the project's pinned Rust toolchain, the `wasm32-unknown-unknown` target and Node installed, run the following from the repository root. The first command builds and copies the spatial and rating Wasm assets. The second builds the native reference executable.

```sh
node crates/fall-cli/build-worker.mjs
cargo build --release --locked --manifest-path crates/fall-cli/Cargo.toml --bin fall --target-dir target
node crates/fall-cli/verify-worker.cjs
```

The checker opens headless Edge on Windows or `chromium` on other platforms and serves the fixtures and worker under a repository subpath on loopback. Supply the browser executable path as its first argument if it is installed elsewhere. It compares the full default fall's climber height and rope-end force with a newly generated native capture. It also checks every frame field over the first 150 ms, a stopped prefix, cancellation at release, the frame budget at high recording rates, and a bare end clearing a draw. [Browser check](verify-worker-page.mjs) · [Native comparison](verify-worker.cjs)
