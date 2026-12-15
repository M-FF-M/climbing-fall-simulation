//! Fallback for a browser that can reach the local solver but cannot run
//! the Wasm fitter. Keep the reply in the units of resources/wasm/ratings.mjs.
use super::{HttpResult, json_response};
use fall_core::ratings::fit_single_rope;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ratings {
    #[serde(rename = "impactForceKN")]
    impact: f64,
    #[serde(rename = "dynamicPercent")]
    dynamic: f64,
    #[serde(rename = "staticPercent")]
    gauge: f64,
}

pub(super) fn ratings(bytes: &[u8]) -> HttpResult {
    let input: Ratings = serde_json::from_slice(bytes).map_err(|e| (400, e.to_string()))?;
    let fit = fit_single_rope(input.impact, input.dynamic, input.gauge)
        .map_err(|e| (400, e.to_string()))?;
    let m = fit.material;
    let p = fit.prediction;
    let r = fit.residuals;
    Ok(json_response(
        200,
        json!({
            "status": format!("{:?}", fit.status),
            "calibrationVersion": fit.calibration_version,
            "outsideIftRatingRanges": fit.outside_ift_rating_ranges,
            "material": {
                "forceScaleN": m.initial.force_scale_n, "exponent": m.exponent,
                "initialStiffnessN": m.initial.retarded_stiffness_n,
                "softenedStiffnessN": m.softened_stiffness_n,
                "recoveryTimeS": m.recovery_time_s, "shorteningFactorS": m.shortening_factor_s
            },
            "predicted": {
                "impactForceKN": p.impact_force_n / 1000.0,
                "dynamicPercent": p.dynamic_elongation * 100.0,
                "staticPercent": p.static_elongation * 100.0
            },
            "residuals": {
                "impactForceKN": r.impact_force_n / 1000.0,
                "dynamicPp": r.dynamic_elongation * 100.0,
                "staticPp": r.static_elongation * 100.0
            }
        }),
    ))
}
