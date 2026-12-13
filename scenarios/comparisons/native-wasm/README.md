# Native and WebAssembly execution of the fitted five-draw fall

Both targets run the same Rust example with byte-identical resolved input from E7. A 70 kg climber starts 8 m above the floor on 9.45152 m of fitted rope. The 70 kg belayer, five moving carabiners, 0.20 m slings, friction coefficient 0.125 and 0.10 m slack match E7. Both use a bending rigidity of 0.0004 N·m² and 20 mm bearing length at the eyes. The five eyes divide 70 initial material segments into 75 pieces. The adaptive mesh and the 10 µs nominal integration step run for three seconds. [E7 release and material](../rope-laws/README.md)

## Physical results

| First-catch observable | Native x64 | Wasm | Wasm minus native |
|---|---:|---:|---:|
| Raw peak force | 2408.637 N | 2408.555 N | −0.082 N |
| Time of raw peak | 1.08561 s | 1.08561 s | 0 solver steps |
| First low point | 2.099720 m | 2.099675 m | −0.045 mm |
| Time of low point | 1.39464 s | 1.39466 s | +0.020 ms |
| First rebound apex | 2.272378 m | 2.272340 m | −0.038 mm |
| Time of rebound apex | 1.93717 s | 1.93751 s | +0.340 ms |

Both platforms produced the force peak, low point and rebound apex in that order. The largest distance between corresponding 3D climber positions over all frames was **0.0702 mm**, with RMS 0.0315 mm. The belayer positions differed by at most 0.0278 mm. Among the five moving eyes, draw 1 had the largest separation, **0.1482 mm**. The largest same-frame climber force difference was 2.30 N, with RMS 0.081 N.

Short local pulses account for the largest load differences. At 1.763 s the top eye carried 917.39 N on native and 863.94 N on Wasm, a 53.45 N difference at one frame. Their respective all-fall peaks at this eye were 3986.02 and 3986.03 N. At the lowest bolt, the earlier of two adjacent 1 ms bins held 43.88 N on native and zero on Wasm. The next held 3.94 and 47.65 N. Across both bins the sums of impulse magnitudes differed by only 0.00017 N·s. The handbook shows the individual samples and the bin boundaries.

## Runtime on this machine

| Target | Integration only, median | Range of three integrations | One complete run with sampling | Copy of 792,312 bytes |
|---|---:|---:|---:|---:|
| Windows x64 native | 39.77 s | 39.49–43.29 s | 52.58 s | 0.260 ms |
| Wasm32 in Node/V8 | 38.82 s | 38.59–41.76 s | 45.37 s | 0.263 ms |

These are wall times for three simulated seconds, with each start rebuilt from the release. The targets' ranges overlap. In the initial two-repeat verification, native took 24.82–25.04 s and Wasm took 37.21–37.39 s. It produced byte-identical physical histories. Machine conditions therefore matter to the speed comparison. The recorded-pass column includes the force probes at solver cadence through the first apex. The copy column covers one complete block transfer and excludes disk output. [Machine, compiler and individual measurements](timing.json)

In a further check with the order reversed and one timed integration per target, native took **44.73 s** and Wasm **58.78 s**. All 3,001 paired frames and the physical summary reproduced byte for byte. The absolute runtimes and their ordering varied across sessions. These headless measurements do not establish a consistent speed advantage for either target on this fall. [Reversed-order timing record](timing-native-first.json)

## What the comparison measures

- At every millisecond, record all three Cartesian coordinates of both harnesses and all five eyes. Sample the magnitude of the rope force on the climber at the accepted geometry, including damping and excluding gravity. Sample the smooth rope force on each moving eye and the magnitude of the vector impulse on its bolt divided by the 1 ms bin width. The comparison uses these raw or 1 ms quantities. The UI force-average interval is 50 ms.
- Locate the first low point and rebound apex from vertical-velocity sign changes at the 10 µs solver cadence. Look for the largest instantaneous climber rope force from release through the first apex. Thus the raw peak may occur between saved frames. Keep both platforms on the release clock throughout.
- Start each target with an observed run and transfer its doubles from the module to host-owned memory. Then reset to the same release before each timed integration. Only the repeated solver calls and the final height read are inside the integration timer. The observed-pass time includes integration and sampling. The separate output-copy timer covers one memory copy into Python or JavaScript. File I/O, module compilation, setup and CSV compression are outside those timers.
- The native release library runs through Python's standard-library `ctypes`. Node's V8 engine runs the import-free `wasm32-unknown-unknown` release build. By default the driver finishes all Wasm runs before starting the native runs on the same machine. The final climber height of every timed integration must exactly equal the last captured height on its own target. The native recorder also checks the two harness heights, all eleven loads and the three turning/peak events against E7. [Shared Rust harness](../../../crates/fall-core/examples/platform_fall.rs) · [Native host and analysis](../../compare_platforms.py) · [Wasm host](../../platform-fall.mjs)

## Reproduce

From the repository root with Rust, the installed `wasm32-unknown-unknown` target, Python and Node on the path, run

```sh
python -B scenarios/compare_platforms.py
python -B docs/physics/plots/platform_comparison.py
```

The first command builds and runs both targets offline. Use `--repetitions N` to change the number of integration timings per target (default three). It writes 3,001 paired frames, full-precision physical differences, events and machine-specific timings. The second command regenerates the handbook figure using the repository's plotting environment. [Paired histories](channels.csv.gz) · [Event and channel comparison](summary.json) · [Timing and toolchain](timing.json) · [Handbook](../../../docs/physics/physics.pdf#page=102)

To repeat the order check while preserving the original timings, run

```sh
python -B scenarios/compare_platforms.py --native-first --repetitions 1 --output-dir target/e8/native-first
```
