// Read the wasm32 FitReply in src/ratings.rs. Return owned values so that an
// edited rating or later memory growth cannot alter a previously returned fit.
const versionDecoder = new TextDecoder("utf-8", { fatal: true });

/** Fit an 80 kg single rope. Pass an instance's exports and three catalogue numbers. */
export function fitSingleRope(wasm, impactForceKN, dynamicPercent, staticPercent) {
    const address = wasm.fall_fit_single_rope(impactForceKN, dynamicPercent, staticPercent) >>> 0;
    const memory = wasm.memory.buffer;
    const record = new DataView(memory, address, 112);
    const code = record.getUint32(0, true);
    switch (code) {
        case 4: return { status: "InvalidInput", field: "impactForceKN" };
        case 5: return { status: "InvalidInput", field: "dynamicPercent" };
        case 6: return { status: "InvalidInput", field: "staticPercent" };
        case 7: return { status: "NumericallyInconclusive" };
    }
    const status = [null, "Matched", "DynamicMatch", "Approximate"][code];
    if (!status) throw new RangeError(`Unknown Wasm fit status ${code}`);
    const version = new Uint8Array(memory, record.getUint32(8, true), record.getUint32(12, true));
    const value = index => record.getFloat64(16 + 8 * index, true);
    return {
        status,
        outsideIftRatingRanges: Boolean(record.getUint32(4, true)),
        calibrationVersion: versionDecoder.decode(version),
        material: {
            forceScaleN: value(0), exponent: value(1), initialStiffnessN: value(2),
            softenedStiffnessN: value(3), recoveryTimeS: value(4), shorteningFactorS: value(5),
        },
        predicted: { impactForceKN: value(6), dynamicPercent: value(7), staticPercent: value(8) },
        // Model prediction minus input. Elongation errors are in percentage points.
        residuals: { impactForceKN: value(9), dynamicPp: value(10), staticPp: value(11) },
    };
}
