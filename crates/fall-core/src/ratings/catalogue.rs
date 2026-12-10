//! Native catalogue fitting interface for a dynamic single rope on the 80 kg rig.

use super::closest_static::WIDEN_ABOVE;
use super::{CalibrationDefaults, PredictedRatings, RatingError, SingleRopeRatings, TrialMaterial};

/// Agreement of the returned material's first-catch and recovered-gauge predictions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogueFitStatus {
    /// Both dynamic checks pass and the absolute static residual is at most 1e-6 in strain.
    Matched,
    /// Both dynamic checks pass, with a larger remaining static discrepancy.
    DynamicMatch,
    /// Smallest finite scaled dynamic error found within the bounded search.
    Approximate,
}

/// Failure to produce a material. A valid input can still lack a finite, bracketed replay.
#[derive(Debug, PartialEq, Eq)]
pub enum CatalogueFitError {
    /// The indicated manufacturer field is outside the single-rope input domain.
    InvalidInput(RatingError),
    /// No usable trial was available on the requested grid and search allowance.
    NumericallyInconclusive,
}

impl std::fmt::Display for CatalogueFitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(field) => write!(f, "invalid catalogue field {field:?}"),
            Self::NumericallyInconclusive => f.write_str("no usable first-catch replay"),
        }
    }
}

impl std::error::Error for CatalogueFitError {}

/// Signed model minus catalogue differences in the same SI units as the prediction.
#[derive(Debug, Clone, Copy)]
pub struct RatingResiduals {
    /// First-arrest peak tension difference in newtons.
    pub impact_force_n: f64,
    /// Fractional dynamic elongation difference (multiply by 100 for percentage points).
    pub dynamic_elongation: f64,
    /// Fractional static elongation difference (multiply by 100 for percentage points).
    pub static_elongation: f64,
}

/// A reusable material and the rating replay at those exact coefficients.
#[derive(Debug)]
pub struct CatalogueFit {
    pub material: TrialMaterial,
    pub prediction: PredictedRatings,
    pub residuals: RatingResiduals,
    pub status: CatalogueFitStatus,
    /// Identifier of the empirical defaults used to build the material.
    pub calibration_version: &'static str,
    /// True if any input lies outside its observed min–max range across the
    /// four IFT headers. This describes the data coverage independently of fit quality.
    pub outside_ift_rating_ranges: bool,
}

/// Fit from only the published impact force (kN), dynamic elongation (%) and
/// static elongation (%). Use the pooled IFT calibration, a 50 µs integration
/// step, 1 ms peak samples and up to 270 trial evaluations per inner search.
///
/// # Errors
/// InvalidInput identifies the first inadmissible field. NumericallyInconclusive
/// means the search could not supply a usable rating prediction.
pub fn fit_single_rope(
    impact_force_kn: f64,
    dynamic_percent: f64,
    static_percent: f64,
) -> Result<CatalogueFit, CatalogueFitError> {
    let ratings =
        SingleRopeRatings::from_catalogue(impact_force_kn, dynamic_percent, static_percent)
            .map_err(CatalogueFitError::InvalidInput)?;
    ratings.fit()
}

impl SingleRopeRatings {
    /// Fit a validated rating triple using the pooled Phase C calibration.
    /// Catalogue and synthetic inputs follow the same search, including the
    /// priority given to the first-catch peak and bottom over the static gauge.
    ///
    /// # Errors
    /// Returns NumericallyInconclusive if the bounded search yields no usable replay.
    pub fn fit(&self) -> Result<CatalogueFit, CatalogueFitError> {
        self.fit_with_defaults(&CalibrationDefaults::IFT_TWO_CATCH_V1, 20, 270)
    }

    /// Use explicit defaults, mechanical substeps per ms and a per-solve
    /// evaluation allowance, e.g. for a held-out specimen or grid refinement.
    ///
    /// # Errors
    /// NumericallyInconclusive means no material with finite, bracketed
    /// first-catch predictions was available within the search allowance.
    pub fn fit_with_defaults(
        &self,
        defaults: &CalibrationDefaults,
        substeps_per_ms: u16,
        evaluations_per_solve: usize,
    ) -> Result<CatalogueFit, CatalogueFitError> {
        let mut fallback = None;
        let closest = self.search_catalogue(
            defaults,
            substeps_per_ms,
            evaluations_per_solve,
            &mut fallback,
        );
        let (trial, status) = match closest {
            Some(fit) => {
                let error = fit.selected.prediction.static_elongation - self.static_elongation();
                let status = if error.abs() <= WIDEN_ABOVE {
                    CatalogueFitStatus::Matched
                } else {
                    CatalogueFitStatus::DynamicMatch
                };
                (fit.selected, status)
            }
            None => (
                fallback.ok_or(CatalogueFitError::NumericallyInconclusive)?,
                CatalogueFitStatus::Approximate,
            ),
        };
        // Rebuild using the selected trial gauge. In all three fit modes
        // the cached prediction was replayed at exactly these coordinates.
        let material = self
            .trial_material_at_static(
                defaults,
                trial.share,
                trial.recovery_time_s,
                trial.trial_static_elongation,
            )
            .ok_or(CatalogueFitError::NumericallyInconclusive)?;
        let prediction = trial.prediction;
        let residuals = RatingResiduals {
            impact_force_n: prediction.impact_force_n - self.impact_force_n(),
            dynamic_elongation: prediction.dynamic_elongation - self.dynamic_elongation(),
            static_elongation: prediction.static_elongation - self.static_elongation(),
        };
        // Bounds are the individual extrema of the four IFT CSV header ratings.
        let inside = (7180.0..=8350.0).contains(&self.impact_force_n())
            && (27.09 / 100.0..=34.74 / 100.0).contains(&self.dynamic_elongation())
            && (4.70 / 100.0..=8.70 / 100.0).contains(&self.static_elongation());
        Ok(CatalogueFit {
            material,
            prediction,
            residuals,
            status,
            calibration_version: defaults.version,
            outside_ift_rating_ranges: !inside,
        })
    }
}
