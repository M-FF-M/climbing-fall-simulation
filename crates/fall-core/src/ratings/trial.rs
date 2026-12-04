//! Construct a candidate power-law material for one trial of the catalogue fit.

use super::{CalibrationDefaults, SingleRopeRatings, StaticCoefficients, TEST_WEIGHT_N};
use crate::power_law::{ImpactSoftening, PowerLawRope, Retardation};

/// Strain-form coefficients for one proposed stiffness split and recovery time.
#[derive(Debug)]
pub struct TrialMaterial {
    /// Two initial stiffnesses (N) and their equilibrium strains at 80 kg.
    pub initial: StaticCoefficients,
    /// Dimensionless power of the instantaneous spring on both branches.
    pub exponent: f64,
    /// Retarded spring stiffness (N per unit strain) after the first impact.
    pub softened_stiffness_n: f64,
    /// Recovery time τ (s) shared by both branches.
    pub recovery_time_s: f64,
    /// Coefficient b (s) for the increased mobility of a shortening taut rope.
    pub shortening_factor_s: f64,
}

impl SingleRopeRatings {
    /// Use the static gauge split and the target's dynamic rating to construct
    /// both branches. The target's impact rating will be compared with the
    /// simulated peak when the fitter selects among these candidates.
    ///
    /// Returns None for an invalid split or time, or if the defaults cannot
    /// produce a distinct, positive softened stiffness and finite mobility.
    /// See the equilibrium derivation in `docs/physics/trial-material.tex`.
    pub fn trial_material(
        &self,
        defaults: &CalibrationDefaults,
        share: f64,
        recovery_time_s: f64,
    ) -> Option<TrialMaterial> {
        self.trial_material_at_static(defaults, share, recovery_time_s, self.static_elongation())
    }

    /// Construct both branches for a trial gauge elongation (fraction). Only
    /// this equilibrium input varies. The softening law still uses the rated
    /// dynamic elongation and the trial's own 80 kg hanging length.
    pub fn trial_material_at_static(
        &self,
        defaults: &CalibrationDefaults,
        share: f64,
        recovery_time_s: f64,
        trial_static_elongation: f64,
    ) -> Option<TrialMaterial> {
        let initial =
            StaticCoefficients::from_gauge(trial_static_elongation, defaults.exponent, share)?;
        if !(recovery_time_s.is_finite() && recovery_time_s > 0.0)
            || !defaults.shortening_slope.is_finite()
            || !defaults.shortening_intercept_s.is_finite()
        {
            return None;
        }
        // d is relative to the hanging length L80. Multiply by L80/L0 to
        // express the extra extension per unit unloaded length, then assign
        // the training fraction ρ of that strain to the slow spring at W.
        let hanging_length_ratio = 1.0 + initial.instant_strain_80kg + initial.retarded_strain_80kg;
        let added_strain = defaults.set_fraction * self.dynamic_elongation() * hanging_length_ratio;
        let softened_stiffness_n = TEST_WEIGHT_N / (initial.retarded_strain_80kg + added_strain);
        let shortening_factor_s = defaults.shortening_factor_s(recovery_time_s);
        if !(softened_stiffness_n > 0.0 && softened_stiffness_n < initial.retarded_stiffness_n)
            || !shortening_factor_s.is_finite()
        {
            return None;
        }
        Some(TrialMaterial {
            initial,
            exponent: defaults.exponent,
            softened_stiffness_n,
            recovery_time_s,
            shortening_factor_s,
        })
    }
}

impl TrialMaterial {
    /// Build the laws accepted by the drop rig. On the first rising crossing
    /// of twice the 80 kg test weight, only the retarded stiffness changes.
    ///
    /// # Panics
    ///
    /// Manually supplied coefficients must satisfy the material constructors.
    pub fn material_law(&self) -> (PowerLawRope, ImpactSoftening) {
        self.law_with_shortening(self.shortening_factor_s)
    }

    pub(super) fn law_with_shortening(
        &self,
        shortening_factor_s: f64,
    ) -> (PowerLawRope, ImpactSoftening) {
        let rope = PowerLawRope::new(self.initial.force_scale_n, self.exponent);
        let before = Retardation::new(
            self.initial.retarded_stiffness_n,
            self.recovery_time_s,
            shortening_factor_s,
        );
        let softening =
            before.with_impact_softening(2.0 * TEST_WEIGHT_N, self.softened_stiffness_n);
        (rope, softening)
    }
}
