// Compare the public three-number operation on both targets. The native
// example also replays the returned material before it writes its CSV record.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { loadWasm, nativeExample } from "./headless.mjs";
import { fitSingleRope } from "./ratings.mjs";

const wasm = await loadWasm();
const materialFields = {
    forceScaleN: "K_N", exponent: "p", initialStiffnessN: "Kr0_N",
    softenedStiffnessN: "Kr1_N", recoveryTimeS: "tau_s", shorteningFactorS: "b_s",
};

function close(label, actual, expected, tolerance) {
    const difference = Math.abs(actual - expected);
    assert.ok(difference <= tolerance, `${label}: Wasm ${actual}, expected ${expected}, tolerance ${tolerance}`);
    return difference;
}

function compare(inputs, status, outside) {
    const [header, values] = nativeExample("catalogue_fit", ...inputs).trim().split(/\r?\n/);
    const fields = header.split(",");
    const native = Object.fromEntries(values.split(",").map((value, i) => [fields[i], value]));
    const fit = fitSingleRope(wasm, ...inputs);
    assert.equal(fit.status, status);
    assert.equal(fit.status, native.status);
    assert.equal(fit.calibrationVersion, native.version);
    assert.equal(fit.outsideIftRatingRanges, outside);
    assert.equal(String(outside), native.outside_ift);

    // Measure coefficient differences relative to native, since K and tau
    // have different units and the fitted stiffnesses span orders of magnitude.
    let maxRelative = 0;
    for (const [key, column] of Object.entries(materialFields)) {
        const expected = Number(native[column]);
        const difference = close(key, fit.material[key], expected, 1e-6 * Math.abs(expected));
        if (expected !== 0) maxRelative = Math.max(maxRelative, difference / Math.abs(expected));
    }

    const ratings = [
        ["impactForceKN", "peak_kN", "impactForceKN", "force_error_kN", 1e-6],
        ["dynamicPercent", "dynamic_pct", "dynamicPp", "dynamic_error_pp", 1e-5],
        ["staticPercent", "static_pct", "staticPp", "static_error_pp", 1e-5],
    ];
    const ratingDifferences = [];
    for (const [i, [key, column, residual, errorColumn, tolerance]] of ratings.entries()) {
        const p = fit.predicted[key];
        const r = fit.residuals[residual];
        ratingDifferences.push(close(key, p, Number(native[column]), tolerance));
        close(residual, r, Number(native[errorColumn]), tolerance);
        close("signed residual", r, p - inputs[i], 1e-12);
    }
    console.log(`${status} (${inputs.join(", ")}): ${fit.calibrationVersion}, outside IFT ranges = ${outside}`);
    console.log("  Wasm predictions (kN, %, %):", Object.values(fit.predicted).join(", "));
    console.log("  Absolute Wasm/native differences (kN, pp, pp):", ratingDifferences.map(x => x.toExponential(3)).join(", "));
    console.log("  Largest relative coefficient difference:", maxRelative.toExponential(3));
    return fit;
}

const matched = compare([8.0, 32, 7.0], "Matched", false);
const original = structuredClone(matched);
const m = matched.material;
assert.equal(wasm.fall_drop_start(m.forceScaleN, m.exponent, m.initialStiffnessN,
    m.softenedStiffnessN, m.recoveryTimeS, m.shorteningFactorS, 50), 1);
function dropSample(steps) {
    const address = wasm.fall_drop_advance(steps);
    assert.notEqual(address, 0);
    return Array.from(new Uint8Array(wasm.memory.buffer, address, 5 * 8));
}
const activeSample = dropSample(1000);
compare([9.0, 40, 6.0], "Approximate", true);
compare([8.35, 32, 2.0], "DynamicMatch", true);

// The native research capture can use this measured 43.74% elongation.
// The browser's manufacturer entry point still accepts at most 40%.
const sls = JSON.parse(readFileSync(new URL("../../baselines/js-sls/ratings.json", import.meta.url), "utf8"));
for (const [ratings, field] of [
    [[sls.impactForce_kN, sls.dynamicElongation_percent, sls.staticElongation_percent], "dynamicPercent"],
    [[NaN, 32, 7], "impactForceKN"], [[8, 41, 7], "dynamicPercent"], [[8, 32, 11], "staticPercent"],
]) {
    assert.deepEqual(fitSingleRope(wasm, ...ratings), { status: "InvalidInput", field });
}
assert.deepEqual(fitSingleRope(wasm, 8.35, 1e-250, 6), { status: "NumericallyInconclusive" });
assert.deepEqual(matched, original, "later fits must preserve the JS copy");
assert.deepEqual(dropSample(0), activeSample, "fitting must preserve the active drop");
