// Run from the repository root with: node crates/fall-wasm/check-drop.mjs
// All inputs come from the archived C6c fit. Both targets receive the same six
// doubles, so this check isolates execution of the one-mass drop.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { loadWasm, nativeExample, root } from "./headless.mjs";

// The C6c CSV has plain, unquoted fields with a single header row.
const archive = readFileSync(join(root, "docs/physics/plots/catalogue-rounding.csv"), "utf8");
const [header, ...fits] = archive.trim().split(/\r?\n/).map(line => line.split(","));
const nominal = fits.filter(row =>
    Number(row[header.indexOf("rated_peak_kN")]) === 8 &&
    Number(row[header.indexOf("rated_dynamic_pct")]) === 32 &&
    Number(row[header.indexOf("rated_static_pct")]) === 7);
assert.equal(nominal.length, 1, "expected the unique nominal C6c fit");
const coefficients = ["K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s"]
    .map(name => Number(nominal[0][header.indexOf(name)]));
assert.ok(coefficients.every(Number.isFinite));

const wasm = await loadWasm();

const stepUs = 50;
const sampleUs = 1000;
const durationMs = 4500;
const nativeCSV = nativeExample("single_mass_drop", "--step-us", stepUs, "--sample-us", sampleUs,
    "--duration-ms", durationMs, "--material", ...coefficients);
const [nativeHeader, ...rows] = nativeCSV.trim().split(/\r?\n/);
const channels = ["time_s", "height_m", "velocity_m_s", "strain", "tension_n"];
assert.deepEqual(nativeHeader.split(","), channels);
assert.equal(rows.length, 1 + durationMs * 1000 / sampleUs);

// Copy the instantaneous sample before a later call reuses its Wasm storage.
function advance(steps) {
    const address = wasm.fall_drop_advance(steps);
    assert.notEqual(address, 0, "drop should be active and batch size in range");
    const sample = new DataView(wasm.memory.buffer, address, channels.length * 8);
    return channels.map((_, i) => sample.getFloat64(i * 8, true));
}
function start() {
    assert.equal(wasm.fall_drop_start(...coefficients, stepUs), 1);
}

assert.equal(wasm.fall_drop_advance(0), 0);
start();
const atLimit = advance(1024);
assert.equal(wasm.fall_drop_advance(1025), 0);
assert.equal(wasm.fall_drop_start(...coefficients, 0), 0);
assert.deepEqual(advance(0), atLimit, "rejected requests should preserve time and material history");
start();
advance(512);
assert.deepEqual(advance(512), atLimit, "splitting a batch should preserve the trajectory");

// Check every field at the requested instant, including the initial and final
// samples. The native CSV rounds time and force to 9, the other fields to 12
// decimal places. Absolute tolerances allow for that and target math routines.
const tolerances = [1e-10, 1e-9, 1e-8, 1e-9, 1e-5];
const maxima = channels.map(() => 0);
start();
for (const [i, row] of rows.entries()) {
    const expected = row.split(",").map(Number);
    assert.equal(expected.length, channels.length);
    const actual = advance(i === 0 ? 0 : sampleUs / stepUs);
    const scheduledTime = i * sampleUs * 1e-6;
    for (const t of [expected[0], actual[0]]) {
        assert.ok(Math.abs(t - scheduledTime) <= tolerances[0], `wrong sample time at row ${i}`);
    }
    for (const [j, name] of channels.entries()) {
        const error = Math.abs(actual[j] - expected[j]);
        assert.ok(error <= tolerances[j], `${name} at ${scheduledTime} s: Wasm ${actual[j]}, native ${expected[j]}`);
        maxima[j] = Math.max(maxima[j], error);
    }
}
console.log(`${rows.length} matched samples, ${stepUs} us step, ${sampleUs} us output. Maximum absolute differences:`);
for (const [i, name] of channels.entries()) {
    console.log(`  ${name.padEnd(14)} ${maxima[i].toExponential(3)}`);
}
