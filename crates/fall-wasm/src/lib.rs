//! Headless host for the single-mass rig and three-rating fitter. A fit returns
//! reusable material coefficients. Each instance can independently advance a
//! drop in whole integration steps. The core owns the equations and clock.

mod ratings;

use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG, SingleMassDrop};
use fall_core::power_law::{PowerLawRope, Retardation};
use std::cell::RefCell;
use std::ptr;

struct DropRun {
    rig: SingleMassDrop,
    step_s: f64,
    // The host can read the five doubles directly from Wasm linear memory.
    sample: [f64; 5],
}

thread_local! {
    static DROP: RefCell<Option<DropRun>> = const { RefCell::new(None) };
}

/// Start a fresh 80 kg drop at engagement on the 2.60 m rating rig.
/// The power-law force scale is in newtons and the exponent is dimensionless.
/// Both retarded stiffnesses are in newtons per unit strain. The two time
/// coefficients are in seconds and the fixed step in whole microseconds. The
/// one-time softening threshold is twice the weight as in the native drop.
/// Returns 1 on success. Invalid inputs return 0 and preserve the current run.
#[unsafe(no_mangle)]
pub extern "C" fn fall_drop_start(
    force_scale_n: f64,
    exponent: f64,
    initial_stiffness_n: f64,
    softened_stiffness_n: f64,
    recovery_time_s: f64,
    shortening_factor_s: f64,
    step_us: u32,
) -> bool {
    let positive = [
        force_scale_n,
        exponent,
        initial_stiffness_n,
        softened_stiffness_n,
        recovery_time_s,
    ];
    if step_us == 0
        || !positive.iter().all(|v| v.is_finite() && *v > 0.0)
        || softened_stiffness_n >= initial_stiffness_n
        || !shortening_factor_s.is_finite()
        || shortening_factor_s < 0.0
    {
        return false;
    }
    let rope = PowerLawRope::new(force_scale_n, exponent);
    let retardation = Retardation::new(initial_stiffness_n, recovery_time_s, shortening_factor_s);
    let law = retardation.with_impact_softening(2.0 * MASS_KG * GRAVITY_M_S2, softened_stiffness_n);
    DROP.set(Some(DropRun {
        rig: SingleMassDrop::at_engagement(2.60, rope, law),
        step_s: f64::from(step_us) * 1e-6,
        sample: [0.0; 5],
    }));
    true
}

/// Advance 0–1024 fixed steps and return the address of five consecutive f64s:
/// seconds since engagement, height (m), upward velocity (m/s), strain and
/// tension (N). Zero steps reads the current state, including initial engagement.
/// A batch over the limit or a call before initialization returns a null pointer
/// without advancing. Keeping a history is the host's decision: copy a sample
/// before the next advance or restart, which reuse the instance's storage.
#[unsafe(no_mangle)]
pub extern "C" fn fall_drop_advance(steps: u32) -> *const f64 {
    if steps > 1024 {
        return ptr::null();
    }
    DROP.with_borrow_mut(|current| {
        let Some(run) = current else {
            return ptr::null();
        };
        for _ in 0..steps {
            run.rig.step(run.step_s);
        }
        let s = run.rig.sample();
        run.sample = [s.time_s, s.height_m, s.velocity_m_s, s.strain, s.tension_n];
        run.sample.as_ptr()
    })
}
