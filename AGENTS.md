# Working in this repository

The repository owner makes all Git commits. Leave changes in the working tree for the owner to review and commit.

## Simulation development

- Keep the simulation core free of external library dependencies. Follow the existing core's practice of extensive, documentation-ready comments. Use JSDoc in JavaScript or the equivalent in a new language. Document the equations, assumptions, units, sign conventions and numerical approximations alongside the code that implements them.
- Put Rust simulation tests in `crates/fall-core/tests/`. Keep the files in `crates/fall-core/src/` focused on the implementation and its documentation.
- Preserve the current JavaScript simulator as a runnable comparison baseline. The reference revision is `c54c260da2dbfd21b10aa776e60f8638f38c430f`. When developing a successor, keep an easy way to run the same fall through both versions. Differences in the results are expected. Explain which physical or numerical changes account for them.
- For comparisons, use the same initial positions, velocities, rope properties and slack. The current setup adds small random offsets to some positions, so repeating the same UI settings alone can produce different starting geometries. Record the time step, segment count and force-averaging interval when reporting differences.

## Longer-term goals

- Separate the physics completely from the UI and rendering. The core should be able to advance a fall and return physical results without a DOM, browser timers, drawing colors or graph settings.
- Improve simulation accuracy through a closer analysis of the force and displacement measurements in `measurements/`. Compare the loading and rebound histories as well as peak force and maximum extension.
- Move the simulation core to WebAssembly or another suitable faster alternative. Use comparable scenarios and numerical accuracy when evaluating performance.
- Complete the [README to-do list](README.md#to-do-list). It is the maintained list of individual tasks.

## Repository guide

- Open `index.html` in a browser to run the simulator. It loads ordinary JavaScript files in dependency order and starts the UI through `main.js`. There is no build step.
- In `resources/physics-engine/`, `vec.js` and `geometry.js` provide the math primitives. `physics-materials.js` defines the spring and viscoelastic material laws. `physics.js` applies them to point masses, segmented ropes, carabiner deflections and static slings. `physics-world.js` builds a fall from resolved initial coordinates and advances the world. Load these scripts in the order used by `index.html` to run the core headlessly.
- `resources/simulation-runner.js` drives fixed steps and frame capture and can collect force histories and peak values. `resources/user-interface/simulation-view.js` translates browser settings into physical inputs, schedules browser work, and converts samples into the frame format used by the views and saved results.
- `resources/user-interface/` contains the setup controls, animation, graphs and storage. The simulation time step and the interval between snapshots are separate settings. Use the physics time scale when investigating short force peaks.
- `measurements/` contains four IFT Stuttgart drop-test CSVs, test-rig references, plots and offline Python analysis. The CSVs use semicolon delimiters and decimal commas. Force is in kN and displacement in mm. The force and displacement channels have different timing. Start with `rope_elongation_force_plot_v2.py` for alignment and `rope_model.py` for reference models. The Python analysis libraries are separate from the simulation runtime.
