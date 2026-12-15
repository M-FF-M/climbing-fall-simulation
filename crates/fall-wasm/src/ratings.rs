//! Pass a host's three catalogue values to the core and copy out one result.
//! The JavaScript reader in ../ratings.mjs owns the conversion from this
//! wasm32 memory layout to named fields. Fitting is independent of an active drop.

use fall_core::ratings::{
    CatalogueFit, CatalogueFitError, CatalogueFitStatus, RatingError, SingleRopeRatings,
    fit_single_rope,
};
use std::cell::Cell;
use std::ptr;

/// wasm32 layout: four 32-bit words followed by twelve aligned doubles.
/// The version points to the core's static UTF-8 bytes and needs no terminator.
#[repr(C)]
struct FitReply {
    status: u32,
    outside_ift: u32,
    version: *const u8,
    version_len: usize,
    // Same coefficient order and units as fall_drop_start.
    material: [f64; 6],
    // Impact (kN), dynamic (%) and static (%). Residuals use kN and percentage points.
    predicted: [f64; 3],
    residuals: [f64; 3],
}

// Keep the wasm32 record size in sync with the JavaScript DataView.
#[cfg(target_arch = "wasm32")]
const _: () = assert!(size_of::<FitReply>() == 112);

impl FitReply {
    // For a failed fit only the status word is meaningful. Overwrite the
    // previous reply as well so a caller cannot accidentally reuse its material.
    const fn error(status: u32) -> Self {
        Self {
            status,
            outside_ift: 0,
            version: ptr::null(),
            version_len: 0,
            material: [0.0; 6],
            predicted: [0.0; 3],
            residuals: [0.0; 3],
        }
    }
}

thread_local! {
    static REPLY: Cell<FitReply> = const { Cell::new(FitReply::error(0)) };
}

/// Fit an 80 kg single rope from impact force (kN), dynamic and static elongation
/// (both in percent). The returned record is owned by this instance and valid
/// until its next fit. Copy the fields before retaining a result in the host.
/// Codes 1–3 carry a material (matched, dynamic match, approximate). Codes
/// 4–6 identify the first invalid input in argument order. Code 7 means the
/// search could not produce a usable replay. Fitting never advances the drop.
#[unsafe(no_mangle)]
pub extern "C" fn fall_fit_single_rope(
    impact_kn: f64,
    dynamic_pct: f64,
    static_pct: f64,
) -> *const u8 {
    store(fit_single_rope(impact_kn, dynamic_pct, static_pct))
}

/// Reproduce the original fixed-power comparison with the same three
/// catalogue inputs, output layout and lifetime as fall_fit_single_rope.
#[unsafe(no_mangle)]
pub extern "C" fn fall_fit_single_rope_v1(
    impact_kn: f64,
    dynamic_pct: f64,
    static_pct: f64,
) -> *const u8 {
    let ratings = SingleRopeRatings::from_catalogue(impact_kn, dynamic_pct, static_pct)
        .map_err(CatalogueFitError::InvalidInput);
    store(ratings.and_then(|target| target.fit_v1()))
}

fn store(result: Result<CatalogueFit, CatalogueFitError>) -> *const u8 {
    let reply = match result {
        Ok(fit) => {
            let m = fit.material;
            let p = fit.prediction;
            let r = fit.residuals;
            FitReply {
                status: match fit.status {
                    CatalogueFitStatus::Matched => 1,
                    CatalogueFitStatus::DynamicMatch => 2,
                    CatalogueFitStatus::Approximate => 3,
                },
                outside_ift: u32::from(fit.outside_ift_rating_ranges),
                version: fit.calibration_version.as_ptr(),
                version_len: fit.calibration_version.len(),
                material: [
                    m.initial.force_scale_n,
                    m.exponent,
                    m.initial.retarded_stiffness_n,
                    m.softened_stiffness_n,
                    m.recovery_time_s,
                    m.shortening_factor_s,
                ],
                predicted: [
                    p.impact_force_n / 1000.0,
                    100.0 * p.dynamic_elongation,
                    100.0 * p.static_elongation,
                ],
                residuals: [
                    r.impact_force_n / 1000.0,
                    100.0 * r.dynamic_elongation,
                    100.0 * r.static_elongation,
                ],
            }
        }
        Err(CatalogueFitError::InvalidInput(field)) => FitReply::error(match field {
            RatingError::ImpactForce => 4,
            RatingError::DynamicElongation => 5,
            RatingError::StaticElongation => 6,
        }),
        Err(CatalogueFitError::NumericallyInconclusive) => FitReply::error(7),
    };
    REPLY.with(|slot| {
        slot.set(reply);
        slot.as_ptr().cast()
    })
}
