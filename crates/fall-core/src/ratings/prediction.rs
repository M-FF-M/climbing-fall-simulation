//! Forward calculation of the three catalogue ratings for one candidate material.

use super::{GAUGE_LOAD_RATIO, RATING_SPAN_M, TEST_WEIGHT_N, TrialMaterial};
use crate::drop_rig::{FIXED_SIDE_M, SingleMassDrop};

/// Ratings and gauge positions for the 80 kg single-rope rig.
#[derive(Debug, Clone, Copy)]
pub struct PredictedRatings {
    /// Peak axial tension (N) during the first arrest.
    pub impact_force_n: f64,
    /// Extra length at the first bottom divided by the recovered 80 kg length.
    pub dynamic_elongation: f64,
    /// Increase from the 5 kg to the 80 kg equilibrium length, relative to 5 kg.
    pub static_elongation: f64,
    /// Depth of the hanging mass below the orifice (m), positive downwards.
    pub hanging_depth_m: f64,
    /// Greatest depth of the mass in the first catch, in the same coordinates.
    pub first_bottom_depth_m: f64,
}

/// Vertex value of the parabola through the largest sample and its neighbours.
/// Equal sample spacing cancels from the value. Pick the first maximum in a
/// tie as in the Python reference. A maximum on the boundary is unbracketed.
fn peak_value(samples: &[f64]) -> Option<f64> {
    let mut i = 0;
    for j in 1..samples.len() {
        if samples[j] > samples[i] {
            i = j;
        }
    }
    if i == 0 || i + 1 == samples.len() {
        return None;
    }
    let rise = samples[i] - samples[i - 1];
    let fall = samples[i] - samples[i + 1];
    let offset = 0.5 * (rise - fall) / (rise + fall); // in sample intervals
    let peak = samples[i] + 0.25 * offset * (rise - fall);
    peak.is_finite().then_some(peak)
}

impl TrialMaterial {
    /// Sample the first arrest every 1 ms for up to 0.45 s. An integer number
    /// of mechanical substeps per ms keeps that grid fixed during refinement.
    /// Return None for zero substeps or a catch without two bracketed maxima.
    /// See `docs/physics/rating-prediction.tex` for the sampling and gauge checks.
    ///
    /// # Panics
    ///
    /// As for the drop rig, material coefficients and steps must describe a
    /// representable trajectory with valid force laws.
    pub fn predict_ratings(&self, substeps_per_ms: u16) -> Option<PredictedRatings> {
        if substeps_per_ms == 0 {
            return None;
        }
        let dt_s = 0.001 / f64::from(substeps_per_ms);
        // The reference fits the common loading law. Set b = 0 for this replay
        // so the sample bracketing the bottom is independent of unloading.
        // A full fall built with material_law() retains its fitted b.
        let (rope, softening) = self.law_with_shortening(0.0);
        let mut rig = SingleMassDrop::at_engagement(RATING_SPAN_M, rope, softening);
        let mut tension_n = [0.0; 451];
        let mut strain = [0.0; 451]; // both series start at zero at engagement
        for i in 1..strain.len() {
            for _ in 0..substeps_per_ms {
                rig.step(dt_s);
            }
            let sample = rig.sample();
            if !sample.strain.is_finite() || !sample.tension_n.is_finite() {
                return None;
            }
            strain[i] = sample.strain;
            tension_n[i] = sample.tension_n;
            if strain[i] >= strain[i - 1] {
                continue;
            }
            // The first decrease supplies a right neighbour for the bottom.
            // Force can peak earlier. Search its own series up to this sample.
            let bottom = peak_value(&strain[..=i])?;
            let impact_force_n = peak_value(&tension_n[..=i])?;
            // On the recovered branch both springs carry the same load F,
            // so the equilibrium strain is ε(F) = (F/K)^(1/p) + F/Kr0.
            let equilibrium = |force_n: f64| {
                (force_n / self.initial.force_scale_n).powf(1.0 / self.exponent)
                    + force_n / self.initial.retarded_stiffness_n
            };
            let heavy = equilibrium(TEST_WEIGHT_N);
            let light = equilibrium(GAUGE_LOAD_RATIO * TEST_WEIGHT_N);
            // L = L0(1+ε). Only the moving side contributes to depth below the
            // orifice. The length ratios use both sides of the active rope.
            let hanging_depth_m = RATING_SPAN_M * (1.0 + heavy) - FIXED_SIDE_M;
            let first_bottom_depth_m = RATING_SPAN_M * (1.0 + bottom) - FIXED_SIDE_M;
            if !(hanging_depth_m.is_finite() && first_bottom_depth_m.is_finite()) {
                return None;
            }
            return Some(PredictedRatings {
                impact_force_n,
                dynamic_elongation: (bottom - heavy) / (1.0 + heavy),
                static_elongation: (heavy - light) / (1.0 + light),
                hanging_depth_m,
                first_bottom_depth_m,
            });
        }
        None
    }
}
