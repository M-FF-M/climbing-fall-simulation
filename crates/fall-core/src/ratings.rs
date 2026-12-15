//! Manufacturer ratings for the 80 kg single-rope rig and its static calibration.
//! The gauge readings use the material branch before impact softening. Both
//! loads are held long enough in the model for the dashpot to stop moving.

use crate::drop_rig::{GRAVITY_M_S2, MASS_KG};

mod approximation;
mod catalogue;
mod closest_static;
mod correction;
mod defaults;
mod exact_static;
mod exponents;
mod fixed_time;
mod prediction;
mod seed;
mod trial;
pub use catalogue::{
    CatalogueFit, CatalogueFitError, CatalogueFitStatus, RatingResiduals, fit_single_rope,
};
pub use closest_static::ClosestStaticFit;
pub use correction::RatingCorrection;
pub use defaults::CalibrationDefaults;
pub use exact_static::{FitStop, RatingFit, RatingFit as ExactStaticFit};
pub use prediction::PredictedRatings;
pub use seed::RatingSeed;
pub use trial::TrialMaterial;

/// Unloaded active length (m) in the nominal single-rope rating test.
const RATING_SPAN_M: f64 = 2.60;
const MIN_TIME_S: f64 = 0.01;
const INITIAL_MAX_TIME_S: f64 = 5.0;
const TEST_WEIGHT_KN: f64 = (MASS_KG / 1000.0) * GRAVITY_M_S2;
const TEST_WEIGHT_N: f64 = 1000.0 * TEST_WEIGHT_KN;
const GAUGE_LOAD_RATIO: f64 = 5.0 / MASS_KG;

/// The three single-rope rating inputs, stored in newtons and dimensionless fractions.
#[derive(Debug, Clone, Copy)]
pub struct SingleRopeRatings {
    impact_force_n: f64,
    dynamic_elongation: f64,
    static_elongation: f64,
}

/// Identifies the catalogue field outside the supported single-rope input range.
#[derive(Debug, PartialEq, Eq)]
pub enum RatingError {
    ImpactForce,
    DynamicElongation,
    StaticElongation,
}

/// Strains and corresponding initial stiffness coefficients for one trial split.
/// Strain uses unloaded rope length, so these values apply to any piece length.
#[derive(Debug)]
pub struct StaticCoefficients {
    /// Instantaneous spring strain A under the 80 kg test weight.
    pub instant_strain_80kg: f64,
    /// Equilibrium strain B of the slow element under the same weight.
    pub retarded_strain_80kg: f64,
    /// K in the power law T = K (ε − z)^p on the tensile branch, in N.
    pub force_scale_n: f64,
    /// Initial Kᵣ in the retarded spring law T = Kᵣ z at equilibrium, in N.
    pub retarded_stiffness_n: f64,
}

impl SingleRopeRatings {
    /// Read a datasheet in kN and percent. For example, pass 6.70 for 6.70%.
    ///
    /// # Errors
    ///
    /// Follow the reference fitter's catalogue domain. The first-arrest peak
    /// must exceed the hanging weight (0.784532 kN), dynamic elongation must
    /// be in (0, 40]% and static elongation in (0, 10]%. Converted values must
    /// be finite and positive. Report the first failing field to the caller.
    pub fn from_catalogue(
        impact_force_kn: f64,
        dynamic_percent: f64,
        static_percent: f64,
    ) -> Result<Self, RatingError> {
        Self::read_percentages(impact_force_kn, dynamic_percent, static_percent, 40.0)
    }

    /// Read virtual-rig measurements in kN and percent for engine comparisons.
    /// A simulated rope can stretch beyond the 40% catalogue limit. Preserve
    /// its measured first-bottom elongation so the fitter sees the actual fall.
    ///
    /// # Errors
    /// The dynamic elongation must convert to a finite positive strain. The
    /// peak-force and static-gauge checks are the same as for a catalogue rope.
    pub fn from_synthetic(
        impact_force_kn: f64,
        dynamic_percent: f64,
        static_percent: f64,
    ) -> Result<Self, RatingError> {
        Self::read_percentages(
            impact_force_kn,
            dynamic_percent,
            static_percent,
            f64::INFINITY,
        )
    }

    fn read_percentages(
        impact_force_kn: f64,
        dynamic_percent: f64,
        static_percent: f64,
        max_dynamic_percent: f64,
    ) -> Result<Self, RatingError> {
        let impact_force_n = 1000.0 * impact_force_kn;
        if !impact_force_n.is_finite() || impact_force_kn <= TEST_WEIGHT_KN {
            return Err(RatingError::ImpactForce);
        }
        let dynamic_elongation = dynamic_percent / 100.0;
        if !(dynamic_elongation.is_finite()
            && dynamic_elongation > 0.0
            && dynamic_percent <= max_dynamic_percent)
        {
            return Err(RatingError::DynamicElongation);
        }
        let static_elongation = static_percent / 100.0;
        if !(static_elongation > 0.0 && static_percent <= 10.0) {
            return Err(RatingError::StaticElongation);
        }
        Ok(Self {
            impact_force_n,
            dynamic_elongation,
            static_elongation,
        })
    }

    /// Reported filtered peak tension in newtons during the first arrest.
    pub fn impact_force_n(&self) -> f64 {
        self.impact_force_n
    }

    /// Extra length at the first bottom divided by the 80 kg hanging length.
    pub fn dynamic_elongation(&self) -> f64 {
        self.dynamic_elongation
    }

    /// Fractional increase in gauge length from the 5 kg to the 80 kg reading.
    pub fn static_elongation(&self) -> f64 {
        self.static_elongation
    }

    /// Match the static rating for a proposed power p > 0 and share 0 < u < 1.
    /// The share partitions the gauge equation below between the two springs.
    /// A later dynamic fit can vary the share while keeping the static rating.
    ///
    /// With q = 5/80, equilibrium at 5 kg gives strains A q^(1/p) and B q.
    /// Dividing the 80 kg gauge length by the 5 kg length gives 1 + s. Hence
    /// A [1 − (1+s) q^(1/p)] + B [1 − (1+s) q] = s. Set the two contributions
    /// to u s and (1−u) s. See the derivation in `docs/physics/static-rating.tex`.
    ///
    /// Returns None for an inadmissible trial or unrepresentable coefficients.
    pub fn static_coefficients(&self, power: f64, share: f64) -> Option<StaticCoefficients> {
        StaticCoefficients::from_gauge(self.static_elongation, power, share)
    }
}

impl StaticCoefficients {
    /// Apply the same 5 kg / 80 kg gauge equation to any trial elongation s.
    /// The caller retains the catalogue value separately for the fit residual.
    fn from_gauge(s: f64, power: f64, share: f64) -> Option<Self> {
        if !(s > 0.0 && power.is_finite() && power > 0.0 && share > 0.0 && share < 1.0) {
            return None;
        }
        let instant_factor = 1.0 - (1.0 + s) * GAUGE_LOAD_RATIO.powf(1.0 / power);
        let retarded_factor = 1.0 - (1.0 + s) * GAUGE_LOAD_RATIO;
        if instant_factor <= 0.0 || retarded_factor <= 0.0 {
            return None; // This power cannot supply a positive assigned contribution.
        }
        let instant_strain_80kg = share * s / instant_factor;
        let retarded_strain_80kg = (1.0 - share) * s / retarded_factor;
        let force_scale_n = TEST_WEIGHT_N / instant_strain_80kg.powf(power);
        let retarded_stiffness_n = TEST_WEIGHT_N / retarded_strain_80kg;
        if !(force_scale_n.is_finite() && force_scale_n > 0.0 && retarded_stiffness_n.is_finite()) {
            return None;
        }
        Some(StaticCoefficients {
            instant_strain_80kg,
            retarded_strain_80kg,
            force_scale_n,
            retarded_stiffness_n,
        })
    }
}
