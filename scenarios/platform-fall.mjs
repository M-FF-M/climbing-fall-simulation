// Run the offline fall comparison in Node's WebAssembly engine. The module
// owns the physics clock. Only the host measures elapsed wall time.
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { performance } from "node:perf_hooks";

const [modulePath, inputPath, framesPath, timingPath, repetitions] = process.argv.slice(2);
const module = await WebAssembly.compile(readFileSync(modulePath));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const { exports: run } = await WebAssembly.instantiate(module);
const input = readFileSync(inputPath);
const start = run.bench_input(input.length);
new Uint8Array(run.memory.buffer, start, input.length).set(input);

// Capture first so initialization and first-use compilation happen outside
// the timed integrations. Read the buffer after capture, since it can grow.
run.bench_reset();
const captureStart = performance.now();
const length = run.bench_capture();
const integration_and_sampling_s = (performance.now() - captureStart) / 1000;
const offset = run.bench_output();
const copyStart = performance.now();
const bytes = new Uint8Array(run.memory.buffer, offset, length * 8).slice();
const output_copy_s = (performance.now() - copyStart) / 1000;
writeFileSync(framesPath, bytes);
console.log("Wasm capture complete");
const integration_s = [];
const final_climber_y_m = [];
for (let i = 0; i < Number(repetitions); i++) {
    run.bench_reset();
    const before = performance.now();
    const height = run.bench_integrate();
    const seconds = (performance.now() - before) / 1000;
    integration_s.push(seconds);
    final_climber_y_m.push(height);
    console.log(`Wasm integration ${i + 1}: ${seconds.toFixed(2)} s`);
}
writeFileSync(timingPath, JSON.stringify({ integration_s, integration_and_sampling_s, output_copy_s,
    output_bytes: bytes.byteLength, final_climber_y_m, node: process.version, v8: process.versions.v8 }));
