//! Analytic starting point for the two-variable fit to single-rope ratings.

use super::{
    CalibrationDefaults, INITIAL_MAX_TIME_S, MIN_TIME_S, RATING_SPAN_M, SingleRopeRatings,
    TEST_WEIGHT_N,
};
use crate::drop_rig::engagement_speed_m_s;
use std::f64::consts::FRAC_PI_2;

/// Starting coordinates for the rating fit, before any simulated drop.
#[derive(Debug, Clone, Copy)]
pub struct RatingSeed {
    /// Fraction of the static gauge equation assigned to the instantaneous spring.
    pub share: f64,
    /// Recovery time in seconds, initialized from the training median.
    pub recovery_time_s: f64,
}

impl SingleRopeRatings {
    /// Approximate extension and tension by quarter sines with a common peak.
    /// The slow element uses its softened stiffness from engagement for this
    /// estimate. The simulated material switches at its actual force threshold.
    /// Limit the training time to 0.01–5 s and the initial share to 0.02–0.98.
    /// See `docs/physics/quarter-sine-seed.tex` for the derivation.
    ///
    /// Returns None for invalid calibration inputs or unrepresentable terms.
    pub fn quarter_sine_seed(&self, defaults: &CalibrationDefaults) -> Option<RatingSeed> {
        let mid = self.static_coefficients(defaults.exponent, 0.5)?;
        if !defaults.recovery_time_seed_s.is_finite()
            || !(defaults.set_fraction.is_finite() && defaults.set_fraction >= 0.0)
        {
            return None;
        }
        let recovery_time_s = defaults
            .recovery_time_seed_s
            .clamp(MIN_TIME_S, INITIAL_MAX_TIME_S);
        let d = self.dynamic_elongation();
        let r = self.impact_force_n() / TEST_WEIGHT_N;
        // The half split estimates the travel X = (1+d)L80 − L0. Expand the
        // difference to retain tiny positive strains. A quarter sine starting
        // at the engagement speed v reaches X after D = π X / (2v).
        let hanging_strain = mid.instant_strain_80kg + mid.retarded_strain_80kg;
        let travel_m = RATING_SPAN_M * (d + (1.0 + d) * hanging_strain);
        let duration_s = FRAC_PI_2 * travel_m / engagement_speed_m_s(RATING_SPAN_M);

        // Integrate τ dz/dt + z = (P/Kr1) sin(ωt) from zero to D = π/(2ω).
        // The fraction of P/Kr1 reached then is R = (1+ωτ exp(−D/τ))/(1+(ωτ)²).
        // Using q = 1/(ωτ) also gives the limit R → 0 for a very short catch.
        let duration_over_tau = duration_s / recovery_time_s;
        let q = duration_over_tau / FRAC_PI_2;
        let response = q * (q + (-duration_over_tau).exp()) / (1.0 + q * q);
        let extra = response * r * defaults.set_fraction * d;

        // At any share u the gauge strains are A = 2 A_mid u and
        // B = 2 B_mid (1−u). Substituting them in the bottom-length equation
        // leaves u I + (1−u) J = d − extra. Equal terms leave the split free.
        let instant =
            2.0 * mid.instant_strain_80kg * (r.powf(1.0 / defaults.exponent) - 1.0 - d + extra);
        let retarded = 2.0 * mid.retarded_strain_80kg * (response * r - 1.0 - d + extra);
        if !(instant.is_finite() && retarded.is_finite()) {
            return None;
        }
        let share = if instant == retarded {
            0.5
        } else {
            ((d - extra - retarded) / (instant - retarded)).clamp(0.02, 0.98)
        };
        Some(RatingSeed {
            share,
            recovery_time_s,
        })
    }
}
