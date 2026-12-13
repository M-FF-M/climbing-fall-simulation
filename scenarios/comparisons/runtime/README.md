# How long does the same SLS fall take?

On this Windows x64 machine (Core i7-1260P, headless Edge 159, Rust 1.100.1 release builds), native Rust advanced the rope **1.56× as fast as JavaScript**, and browser Rust **1.36× as fast**, using median solver times. That saves 36% and 27% of the integration time respectively. Native Rust took about 13% less solver time than WebAssembly.

For a user pressing Start, the median wait fell from 10.92 s in JavaScript to 8.08 s in the browser worker or 7.61 s on the local service. The UI ranges overlap. In the first round JavaScript reached playback first. The solver comparison is more consistent across the three rounds.

## Measured times

| Engine | Solver, s | Solver range, s | Start to playback, s | Start to playback range, s | Drawing, ms/frame |
|---|---:|---:|---:|---:|---:|
| JavaScript | 7.61 | 6.59–7.85 | 10.92 | 6.28–12.10 | 1.12 |
| Rust in WebAssembly | 5.59 | 5.29–6.32 | 8.08 | 7.50–8.96 | 1.37 |
| Native Rust | 4.87 | 4.75–5.50 | 7.61 | 7.42–7.91 | 1.32 |

The solver column measures the physical solver with observations disabled. **Start to playback** measures a separate run, from submitting the final form until the UI receives a complete, styled recording. It includes progress updates, the recorder, delivery and decoding. Automatic saving and playback follow that boundary. The columns measure overlapping work and cannot be added.

| Engine | Recorded batches, s | Delivery, ms | Decode, ms | Playback setup, ms |
|---|---:|---:|---:|---:|
| JavaScript | — | — | — | 6.1 |
| Rust in WebAssembly | 7.70 | 256.1 | 47.8 | 7.6 |
| Native Rust | 5.48 | 5.0 | 20.5 | 6.0 |

The browser worker exchanged 1,095 request–reply pairs. The local service delivered one 584,479-byte recording. Delivery and decoding together account for about 0.30 s of the median browser Rust wait and 0.026 s locally. Even removing those costs would leave most of the wait. The next useful measurements would separate time inside the solver, per-step observations and capture encoding **during the same run**. Subtracting separately timed medians cannot isolate those costs.

A frame time measures the synchronous call that draws both animation views, three graphs and the running statistics, averaged over a sweep of the recording. The headless browser had a 1414 × 860 viewport and GPU acceleration disabled. This measures JavaScript and canvas submission time. It excludes the screen refresh and any deferred raster work, so it cannot predict the maximum display FPS.

## What was held constant?

The [browser driver](../../../crates/fall-cli/verify-performance-page.mjs) fixes the UI jitter at seed 61793 and disables pre-release settling. Each engine must reproduce the [archived default scene](../../default-fall.v1.json) after resolution, including every initial position, velocity, piece length and mass share. The test removes the archive provenance, sets the UI identifier and changes only the recording interval and duration. The same 70 kg climber and 70 kg belayer share a signed SLS rope through three fixed eyes. The configured 70 material segments make 73 initial pieces. Slack is 0.10 m, friction is 0.125, compliance is 0.079 per kN, the equilibrium stiffness fraction is 0.60 and the relaxation time is 0.10 s.

Each solver advances **140,000 nominal steps of 10 µs** through the first catch and rebound, 1.4 s in total. The Rust implementation can subdivide a step for stability and resolve coupled contacts in up to 128 sweeps. Both Rust targets use the same release build settings. JavaScript uses its historical contact, sliding and remeshing rules. The two implementations solve related physical problems with different numerical work per step. This comparison applies to these engines and this input.

The UI requests 200 FPS with a 50 ms force averaging window. Rust saves every 500 steps including the final one, yielding 281 frames with the release. JavaScript captures when at least 5 ms have elapsed since the previous sample. Roundoff can delay a sample by one step. It saves 280 frames, the last at 1.39594 s. The direct-loop check therefore uses the final JavaScript **body** at 1.4 s. It compares all four loop endpoints with the corresponding engine's full run within 10 nm.

| Engine | First-catch peak, N | Low point, m | First rebound apex, m |
|---|---:|---:|---:|
| JavaScript | 2475.7 | 2.2095 | 2.3234 |
| Rust in WebAssembly | 2421.6 | 2.1942 | 2.3044 |
| Native Rust | 2421.6 | 2.1942 | 2.3044 |

These peaks are signed climber-end axial tensions from the running maxima at solver cadence. The heights use the recorded frames. The [four-second comparison](../default-fall/README.md) explains how the treatment of sliding under compression changes the catch. Its peak table samples the magnitude of the damped rope force on a 1 ms grid, a different observable.

## Test procedure

- The [driver](../../../crates/fall-cli/verify-performance.cjs) stages a temporary static site at `/climbing-fall-simulation/` on a loopback host and separately starts `fall serve` on an ephemeral port. It blocks external DNS resolution in each fresh headless browser profile. It checks project-relative resources, the power-law fitting worker, the SLS runs, auto-save, locally drawn playback controls, frame stepping and the force legend. No public deployment is involved.
- Three rounds rotate the first engine. Each of the nine UI runs gets a new profile. Afterward the page or native [benchmark example](../../../crates/fall-cli/examples/bench_steps.rs) times one complete warm-up and three fresh worlds without statistics or recording. Browser timings use `performance.now()` around the JS loop or a single Wasm call. The native executable uses `Instant`. Scenario parsing, constructing the world and evaluating its initial forces precede the timer.
- The [raw observations](timings.json) retain the warm-up at index zero in `stepsMs` and `drawMs`. The table takes the median of the nine remaining values per engine and the median of three UI runs for the other columns. Durations use elapsed wall time on one machine. CPU clock, background activity and browser version can change the ranking.
- For Wasm the temporary worker timestamps its own processing and JSON decoding. Delivery is the sum of request–reply times minus processing time, including queueing, structured cloning and empty progress replies. For native Rust, delivery covers the loopback download into a blob after the solver reports completion. Decoding includes decompression and frame reconstruction. JavaScript already owns the frames in the UI thread.
- `batchMs` helps distinguish solver cost from producing observations. The native example times a separate `FallRun::advance` loop including events, statistics and frames, before compression. In the Wasm UI this field sums worker processing after the initial release and before decoding, including serializing replies. These measurements cover different host operations. `setupMs` covers the one-time playback layout and graph setup.

## Reproduce

From the repository root with the pinned Rust compiler and Wasm target, Node.js and Edge or Chromium available, run

```sh
cargo build --release --locked --manifest-path crates/fall-cli/Cargo.toml --target-dir target --bin fall --example bench_steps
cargo build --release --locked --manifest-path crates/fall-cli/Cargo.toml --target-dir target --target wasm32-unknown-unknown --example bench_steps
node crates/fall-cli/build-worker.mjs
node crates/fall-cli/verify-performance.cjs
```

Pass a Chromium executable path as the final argument to override the browser. The driver prints the medians and writes `target/benchmark.json`. It leaves the checked-in measurements alone. Only the test site contains the extra Wasm benchmark and worker timestamps.
