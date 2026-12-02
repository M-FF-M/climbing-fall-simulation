# Climbing Fall Simulation

This repository contains a webpage which can be used to simulate a climbing fall. Forces and rope stretching are simulated as accurately as possible and the simulation result is displayed using an animation as well as force, energy and position graphs.

The webpage is still work in progress. You can check out the current version at [https://m-ff-m.github.io/climbing-fall-simulation/](https://m-ff-m.github.io/climbing-fall-simulation/).

The [drop-test analysis](measurements/drop_fit/README.md) compares three rope models against four measured falls and includes force–elongation plots, fitted parameters and reproduction instructions.

The [proposed architecture](ARCHITECTURE.md) describes a shared browser and local UI, native and WebAssembly builds of a new physics core, and continued access to the JavaScript simulator.

The [JavaScript SLS reference captures](baselines/js-sls/README.md) include downloadable 1,000 FPS replays, the rope's synthetic manufacturer ratings and instructions for opening the captures in the simulator.

## Build the Rust core

From the repository root, run the native tests, build the WebAssembly target library, and inspect its Cargo dependencies with these commands. On first use, Rustup installs the pinned compiler and target if needed. The core uses only the Rust standard library. [Toolchain pin](rust-toolchain.toml) · [Windows setup](ARCHITECTURE.md#development-setup-on-windows)

```sh
cargo test -p fall-core --locked --offline
cargo build -p fall-core --target wasm32-unknown-unknown --locked --offline
cargo tree -p fall-core --target all --edges all --locked --offline
```

The Wasm build produces `target/wasm32-unknown-unknown/debug/libfall_core.rlib` for the future browser adapter. Open `index.html` to run the existing JavaScript simulator.

### Run the 80 kg reference drop

Run the native example from the repository root. This PowerShell command saves the first 450 ms from engagement for the fitted IFT rope 2, using 100 µs physics steps.

```powershell
cargo run --quiet --locked --offline -p fall-core --example single_mass_drop | Set-Content -Encoding ascii fall.csv
```

The CSV includes the initial conditions and one row per step. Height in metres and velocity in m/s are positive upwards, with zero height at the orifice. Strain is a fraction of unloaded rope length and tension is in newtons. To change the step, duration or fitted coefficients, append arguments after `--` on the Cargo command. Run `cargo run --quiet --offline -p fall-core --example single_mass_drop -- --help` for the units and argument order. [Rig implementation](crates/fall-core/src/drop_rig.rs) · [Comparison with the Python fitter](docs/physics/plots/drop_rig.py)

## License

Copyright © 2026 Fabian Michel

The CSV data in the measurements folder was provided by the [IFT Stuttgart](https://www.ift.uni-stuttgart.de/en/institute/departments/ropetechnology/).

The entire code in this repository is licensed under the [MIT License](LICENSE.md).

## To-Do List

- improve force reporting for static slings: force transferral to bolt (0-mass end) when taut
- when using quickdraws with slings, add option to specify each sling length
- add possibility of a movable belayer attached to a fixed point
- improve slack handling (pre-simulation step with fixed climber and belayer)
- add some pre-calculated simulations
- add option to only save the simulation configuration (without the result)
- highlight key moments and calculate key forces (wall / ground impact, maximal force)
- decrease the axis legend text size if it covers too much of the available space
