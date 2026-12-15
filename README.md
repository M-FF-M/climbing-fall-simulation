# Climbing Fall Simulation

Simulate a climbing fall, replay the motion and inspect graphs of force, rope stretch, energy and position. The simulator is a work in progress.

**[Run in your browser](https://m-ff-m.github.io/climbing-fall-simulation/)** · **[Download for Windows x64](distribution/releases/2.2.0/fall-windows-x64.zip?raw=true)** (v2.2.0, 1.84 MiB) · [Windows setup](#windows-x64-preview)

## Physics reports

- [How a climbing rope catches a fall](docs/physics/companion/rope-physics.pdf) is a 10-page introduction to the power-law rope model, friction, bending and slings. [LaTeX sources and build instructions](docs/physics/companion/README.md)
- [Full physics handbook](docs/physics/physics.pdf) explains the equations, numerical methods and validation experiments behind the simulator.
- [Rope model selection report](docs/physics/rope-models/rope-models.pdf) compares the candidate models against four IFT drop tests and examines what the three manufacturer ratings can predict.
- [Climbers, belayers and soft catches](docs/physics/climbers-and-belaying.md) proposes ways to model body motion, wall impacts, hand forces and rope slip through a belay device.

The [drop-test analysis](measurements/drop_fit/README.md) compares three rope models against four measured falls and includes force–elongation plots, fitted parameters and reproduction instructions.

The [proposed architecture](ARCHITECTURE.md) describes a shared browser and local UI, native and WebAssembly builds of a new physics core, and continued access to the JavaScript simulator.

The [JavaScript SLS reference captures](baselines/js-sls/README.md) include downloadable 1,000 FPS replays, the rope's synthetic manufacturer ratings and instructions for opening the captures in the simulator.

## Using the simulator

Open `index.html` directly or use the hosted page. Both support JavaScript and **Rust in browser** (WebAssembly). For **Rust on this computer**, start [`fall serve`](crates/fall-cli/README.md#native-loopback-service) and open the address it prints.

New setups in this checkout default to **Power law with recovery** when Rust fitting is available. Under **Rope properties**, enter the manufacturer’s impact force and both elongations. The form shows the spring exponent, the 1D predictions and the signed rating errors. The browser Rust engine is preferred when available. JavaScript-only setups start with SLS. The standard linear solid (SLS) keeps its approximate elasticity estimate. [Model controls and switching](crates/fall-cli/README.md#rope-models-and-manufacturer-ratings) · [Four-second Rust replays](captures/rust-default/README.md)

In version 2.2.0, the fitter in both the browser and the Windows package tries the original exponent of 1.25 first and keeps every complete match. If needed, it refits at other powers, prioritizing impact force and dynamic elongation. For example, 8.8 kN, 32% dynamic and 9.3% static match at 1.40. Different materials can match the same label and rebound differently. [Handbook, pp. 111–113](docs/physics/physics.pdf#page=111) · [Results and reproduction](measurements/drop_fit/exponents/README.md)

Since version 2.1.0, both Rust engines can temporarily reduce the time step when a highly loaded rope segment splits beside a carabiner. This corrects a sudden force drop seen in some UIAA falls. [Force curves and explanation, handbook pp. 109–110](docs/physics/physics.pdf#page=109)

On the first setup screen, use **Load from file** to open a saved JSON replay or a compact `.fallcap` recording. Playback works with both formats even when you open `index.html` directly.

After a run, click the save icon to download a `.fallcap` file. **Settings & Menu** also lets you name a copy in the browser. The browser keeps up to three automatic saves when space permits. For a long run, download the file. Opening an old JSON replay and downloading it again converts it to the compact format. [Saving and storage limits](docs/capture-format-v1.md#save-a-recording) · [Offline converter](docs/capture-format-v1.md#convert-a-legacy-replay)

## Quickdraws and belayer tether

Select **Add quickdraw slings** to place bolts on the wall and choose each sling length in metres. The carabiner hangs below its bolt, or down the face of an inward-sloping wall. If the carabiner would hang below ground, it rests on the floor with the sling extended away from the wall. The sling keeps its full length. With fixed draws, the positions specify where the rope passes through the hardware.

Select **Tether moving belayer to wall bolt** on Basic setup. On the wall distance step, enter the bolt height and sideways shift relative to the belay origin, then choose a sling long enough to reach the harness. The form shows the actual distance, including the small random harness offset. The belayer can move until the tether becomes taut. Choosing a fixed rope anchor clears this option.

Place every bolt at or above the ground. The preview and both solvers keep the sling centreline clear of the wall and floor. When both ends of a slack tether lie on the floor, it can bend sideways along the floor. JavaScript reconstructs the tether at each sample. Rust lets the bend swing as the harness moves. [Placement and limitations, handbook p. 108](docs/physics/physics.pdf#page=108)

Clear **Ground is present** to remove the floor while keeping the wall. A moving belayer without a tether starts falling at release. The belay origin stays at height zero. Switching the ground back on restores the previous floor height.

In the force graph each bolt has a separate colour and averaging duration. The statistics table includes catches between captured frames. The peak is the largest moving average over the indicated interval. [How loads are measured](docs/capture-format-v1.md#fixed-bolt-loads)

## Letting slack settle

**Let slack settle before release** is on by default for new setups. With positive slack, both people and every draw stay in place for 0.25 seconds while the rope moves. The preview shows the initial layout. Playback begins at release with the rope already bent. This preparation stays outside the fall clock, force averages and peak statistics.

Clearing the checkbox restores the immediate start used by the original captures. No hold is applied to a zero-slack setup. The hold reduces the initial disturbance, but the rope can still move at release. [Measured comparison](scenarios/comparisons/settling/README.md) · [Physics handbook, pp. 106–107](docs/physics/physics.pdf#page=106)

## Save and edit a setup

1. On the final **Start the simulation** screen, choose **Download setup (.json)**. You can also download the inputs from **Settings & Menu** after running the fall.
2. On the first screen, use **Load from file** and choose the `.setup.json` file. The simulator opens **Basic setup** so you can review or change the values before starting.
3. Check the rope and engine choices. Direct elasticity, the approximate SLS estimate and the power-law fit each keep their own input method. Both rating-based methods recompute their parameters from the saved manufacturer ratings.

A setup saves the editable inputs, including individual draw coordinates, and gets fresh random position offsets when opened. To inspect the exact original motion and forces, save the `.fallcap` recording as well. Loading a recording goes straight to playback.

If the selected engine is unavailable, the form identifies a compatible alternative for the same rope model. The local HTML page includes the WebAssembly fitter. A newly built `fall serve` can also fit the rope if the browser lacks WebAssembly. The downloadable 2.2.0 preview still starts with SLS and requires WebAssembly for fitting. [File contents and checks](crates/fall-cli/README.md#verify-setup-files)

## Windows x64 preview

1. Download the [portable Windows x64 ZIP](distribution/releases/2.2.0/fall-windows-x64.zip?raw=true) and extract the entire folder. Version 2.2.0 is an unsigned preview. No installation is required.
2. Double-click **Start Fall.cmd**, leave the window open and open the address it prints in your browser.
3. Choose **Rust on this computer** on the final setup screen to run the native engine. Close the command window when you finish.

You can also run the included `fall.exe` from PowerShell. [SHA-256 checksum](distribution/releases/2.2.0/fall-windows-x64.zip.sha256) · [Included guide](distribution/windows/README.txt) · [Build and test the package](distribution/README.md)

## Run a resolved fall locally

Build the native runner from the repository root. Cargo fetches the host packages on the first build. The compiled executable runs on its own.

```sh
cargo build --release --locked --manifest-path crates/fall-cli/Cargo.toml --target-dir target
```

In PowerShell, run the four-second default fall or request a reproducible early stop. Give each run a new output filename. On macOS or Linux, invoke `./target/release/fall` with the same arguments.

```powershell
./target/release/fall.exe run scenarios/default-fall.v1.json --output target/default.fallcap
./target/release/fall.exe run scenarios/default-fall.v1.json --output target/stopped.fallcap --stop-at 0.13745
```

Ctrl+C also saves the frames captured so far. The native runner reads signed SLS scenarios and version 4 scenarios with fitted power-law coefficients. To run the IFT drop 4 specimen, use `scenarios/ift-drop4.v4.json` as the input. Select the output `.fallcap` file in the simulator to watch the fall and inspect the graphs. [Resolved scenarios](scenarios/README.md#resolved-scenario-fields) · [Capture contents and verification](crates/fall-cli/README.md)

The same resolved scenarios can run in a WebAssembly browser worker. The worker loads over HTTP and streams progress and frames to JavaScript. [Run or cancel a fall in the browser](crates/fall-cli/README.md#browser-worker)

### Serve the site and native solver locally

After building the executable, run this from the repository root in PowerShell.

```powershell
./target/release/fall.exe serve
```

Open the printed address, normally `http://127.0.0.1:8000/`. Choose **Rust on this computer** in the final setup step to run the native solver. After completion or Stop, the site displays the captured frames and measurements. [Engine controls and verification](crates/fall-cli/README.md#using-the-engine-selector) · [Native API](crates/fall-cli/README.md#native-loopback-service)

Once the executable and site assets are present, this works offline. The site includes its icons, both WebAssembly modules and the JavaScript solver. The [runtime comparison](scenarios/comparisons/runtime/README.md) measures the same SLS fall in JavaScript, browser Rust and native Rust, including the wait for playback.

## Build the Rust core

From the repository root, run the native tests, build the WebAssembly target library, and inspect its Cargo dependencies with these commands. On first use, Rustup installs the pinned compiler and target if needed. The core uses only the Rust standard library. [Toolchain pin](rust-toolchain.toml) · [Windows setup](ARCHITECTURE.md#development-setup-on-windows)

```sh
cargo test -p fall-core --locked --offline
cargo build -p fall-core --target wasm32-unknown-unknown --locked --offline
cargo tree -p fall-core --target all --edges all --locked --offline
```

The core build produces `target/wasm32-unknown-unknown/debug/libfall_core.rlib`. The headless Wasm adapter below links the core into a runnable module. Open `index.html` to run the existing JavaScript simulator.

### Run the 80 kg reference drop

Run the native example from the repository root. This PowerShell command saves the first 450 ms from engagement for the fitted IFT rope 2, using 100 µs physics steps.

```powershell
cargo run --quiet --locked --offline -p fall-core --example single_mass_drop | Set-Content -Encoding ascii fall.csv
```

The CSV includes the initial conditions and, by default, one row per step. Height in metres and velocity in m/s are positive upwards, with zero height at the orifice. Strain is a fraction of unloaded rope length and tension is in newtons. To change the step, duration, output interval or fitted coefficients, append arguments after `--` on the Cargo command. For example, `--step-us 50 --sample-us 1000` advances the fall every 50 µs and writes one sample per millisecond, including the final state. Run `cargo run --quiet --offline -p fall-core --example single_mass_drop -- --help` for the units and argument order. [Rig implementation](crates/fall-core/src/drop_rig.rs) · [Comparison with the Python fitter](docs/physics/plots/drop_rig.py)

### Compare the native and WebAssembly drops

With Node.js and the pinned Rust toolchain on your path, run this from the repository root.

```sh
node crates/fall-wasm/check-drop.mjs
```

The script builds the native example and the standalone `fall_wasm.wasm` offline, instantiates the module in Node and runs the same 80 kg drop on both targets. It reads the saved coefficients for the synthetic 8.0 kN / 32% / 7.0% rope. It compares all five sample fields every millisecond through 4.5 s and prints the largest absolute differences. The module needs no JavaScript packages or host imports. [Wasm entry points](crates/fall-wasm/src/lib.rs) · [Comparison script](crates/fall-wasm/check-drop.mjs) · [Archived material](docs/physics/plots/catalogue-rounding.csv)

### Fit a rope from its three manufacturer ratings in WebAssembly

The headless JavaScript function `fitSingleRope(instance.exports, 8.0, 32, 7.0)` takes impact force in kN followed by dynamic and static elongation in percent. It returns the six material coefficients, reconstructed ratings, signed residuals, fit status, calibration version and a flag for ratings outside the four-rope IFT sample. Invalid input identifies the offending field. A search that produces no usable material returns `NumericallyInconclusive`. [JavaScript function](crates/fall-wasm/ratings.mjs) · [Rust adapter](crates/fall-wasm/src/ratings.rs)

The current policy reports `ift-two-catch-v2`. The material’s `exponent` field identifies the selected power. `SingleRopeRatings::fit_v1()` in native Rust and `fall_fit_single_rope_v1` in WebAssembly retain the earlier policy. To compare the two from the command line, run the command below again with `--v1` appended.

```sh
cargo run --release --locked --offline -p fall-core --example catalogue_fit -- 8.8 32 9.3
```

To compare the fit with native Rust for all three successful result types, run this from the repository root.

```sh
node crates/fall-wasm/check-fit.mjs
```

## License

Copyright © 2026 Fabian Michel

The CSV data in the measurements folder was provided by the [IFT Stuttgart](https://www.ift.uni-stuttgart.de/en/institute/departments/ropetechnology/).

The entire code in this repository is licensed under the [MIT License](LICENSE.md).

The UI uses [Google Material Symbols](resources/material-symbols/README.md) under the [Apache License 2.0](resources/material-symbols/LICENSE.txt).

## To-Do List

- add some pre-defined scenarios (gym fall, light & heavy belayer, traversing route, multipitch fall)
- work through the recommendations of the [Climbers, belayers and soft catches](docs/physics/climbers-and-belaying.md) report
- complete UI redesign: it should still be possible to configure all the options that can be configured in the current UI, and the simulation playback should still provide all the information (including force, position, energy, speed, force-elongation graphs) that is currently provided. Main improvements: rotatable 3D view; instead of displaying the changing simulation rope segments, show segments which have equidistant unloaded spacing (or use some texture which lets you recognize how stretched the rope is); the setup should allow placing e.g. draws by clicking on their desired position and the general setup should be much simpler; hide advanced settings unless the user wants to use them (if the user doesn't change these settings, use the best defaults according to our current understanding and experimental evaluation). Keep the old design available at a different path at first, remove only when the new design has been thoroughly tested.
- highlight key moments and calculate key forces (wall / ground impact, maximal force)
- build and test a portable Linux x64 package
- build and test a portable macOS package for Apple Silicon
- add some pre-calculated simulations
- decrease the axis legend text size if it covers too much of the available space
