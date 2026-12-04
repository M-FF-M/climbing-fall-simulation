//! Empirical defaults for quantities the three single-rope ratings leave open.
//! Each training specimen contributes one power-law fit through its second rebound.

/// Shared calibration for the power-law rope model on the 80 kg single-rope rig.
#[derive(Debug, Clone, Copy)]
pub struct CalibrationDefaults {
    /// Identifies the training data and estimator used to obtain this set.
    pub version: &'static str,
    /// Dimensionless power p, held fixed in the two-catch fits.
    pub exponent: f64,
    /// Median training recovery time (seconds), used to start the rating fit.
    pub recovery_time_seed_s: f64,
    /// Median ratio of the softening-induced strain increase at 80 kg to the
    /// rated dynamic extension expressed as a fraction of unloaded length.
    pub set_fraction: f64,
    /// Dimensionless slope a of the fitted shortening coefficient b versus τ.
    pub shortening_slope: f64,
    /// Intercept c of the same line, in seconds.
    pub shortening_intercept_s: f64,
}

impl CalibrationDefaults {
    /// Defaults for a new catalogue rope, trained on all four IFT specimens.
    /// The handbook's calibration_defaults.py reproduces these coefficients
    /// with the estimator used in Appendix D of the rope-model report. To
    /// validate on a training specimen, derive defaults from the other three.
    pub const IFT_TWO_CATCH_V1: Self = Self {
        version: "ift-two-catch-v1",
        exponent: 1.25,
        recovery_time_seed_s: 1.669926385244782,
        set_fraction: 0.4138289547797266,
        shortening_slope: 4.656758888380741,
        shortening_intercept_s: -3.7569363665101845,
    };

    /// Shortening coefficient b (seconds) at the target rope's trial time τ.
    /// While a taut rope shortens, its mobility is 1 + b |strain rate|.
    /// Clamp a negative line prediction to zero so mobility stays at least one.
    ///
    /// # Panics
    ///
    /// The recovery time in seconds must be finite and positive.
    pub fn shortening_factor_s(&self, recovery_time_s: f64) -> f64 {
        assert!(recovery_time_s.is_finite() && recovery_time_s > 0.0);
        (self.shortening_slope * recovery_time_s + self.shortening_intercept_s).max(0.0)
    }
}
