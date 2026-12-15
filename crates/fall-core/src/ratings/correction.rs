//! One bounded least-squares correction with two adjustable coordinates.

use super::{
    CalibrationDefaults, INITIAL_MAX_TIME_S, MIN_TIME_S, PredictedRatings, SingleRopeRatings,
};

/// Coordinates and replay of one evaluated trial in the rating fit.
#[derive(Debug, Clone, Copy)]
pub struct RatingCorrection {
    /// Instantaneous share of the static gauge equation, dimensionless.
    pub share: f64,
    /// Recovery time in seconds.
    pub recovery_time_s: f64,
    /// Fractional 5 kg to 80 kg elongation used to construct this material.
    pub trial_static_elongation: f64,
    /// Ratings from replaying these exact parameters.
    pub prediction: PredictedRatings,
}

pub(super) const MIN_SHARE: f64 = 0.005;
pub(super) const MAX_SHARE: f64 = 0.995;
pub(super) const MIN_TRIAL_STATIC: f64 = 0.001;
pub(super) const MAX_TRIAL_STATIC: f64 = 0.40;

/// Dynamic errors are expressed in units of 100 N and one percentage
/// point. Use the same thresholds when stopping a solve and classifying
/// the independent replay of the selected material.
pub(super) fn dynamic_match([force, elongation]: [f64; 2]) -> bool {
    force.abs() < 1e-5 && elongation.abs() < 1e-5
}

/// The first search coordinate is always the gauge share. Fixing one of
/// the two other quantities determines which coordinate remains adjustable.
#[derive(Clone, Copy)]
pub(super) enum Fixed {
    StaticGauge { elongation: f64, time_cap_s: f64 },
    RecoveryTime(f64),
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Solve the local least-squares equations with Coleman–Li bound scaling.
/// Each column of J is the change in the two scaled errors per unit change
/// in one coordinate. The uphill gradient is g = Jᵀr for cost ½ rᵀr.
fn direction(x: [f64; 2], j: [[f64; 2]; 2], r: [f64; 2], lo: [f64; 2], hi: [f64; 2]) -> [f64; 2] {
    let g = [dot(j[0], r), dot(j[1], r)];
    let mut inverse_diagonal = [0.0; 2];
    for i in 0..2 {
        let distance = if g[i] < 0.0 {
            hi[i] - x[i]
        } else if g[i] > 0.0 {
            x[i] - lo[i]
        } else {
            1.0
        };
        // The inverse of JᵢᵀJᵢ + |gᵢ|/distance can be written without
        // dividing by distance. At a blocking bound its inverse is zero.
        let curvature = distance * dot(j[i], j[i]) + g[i].abs();
        if curvature > 0.0 {
            inverse_diagonal[i] = distance / curvature;
        }
    }
    let [a, b] = inverse_diagonal;
    let separate = [-a * g[0], -b * g[1]];
    let cross = dot(j[0], j[1]);
    let determinant = 1.0 - (a * cross) * (b * cross);
    if determinant <= 64.0 * f64::EPSILON {
        // Nearly parallel sensitivities cannot reliably distinguish the two
        // parameters. Use the diagonally scaled downhill direction instead.
        return separate;
    }
    [
        (separate[0] - a * cross * separate[1]) / determinant,
        (separate[1] - b * cross * separate[0]) / determinant,
    ]
}

impl SingleRopeRatings {
    /// Scale force by 100 N and fractional dynamic elongation by 0.01.
    /// Both residuals are signed model minus catalogue values.
    pub(super) fn dynamic_errors(&self, p: &PredictedRatings) -> [f64; 2] {
        [
            (p.impact_force_n - self.impact_force_n()) / 100.0,
            (p.dynamic_elongation - self.dynamic_elongation()) / 0.01,
        ]
    }

    /// Construct and replay the candidate once. Only finite residuals can
    /// participate in the comparison between trials.
    pub(super) fn evaluate_trial(
        &self,
        defaults: &CalibrationDefaults,
        share: f64,
        tau: f64,
        trial_static: f64,
        substeps: u16,
    ) -> Option<RatingCorrection> {
        let material = self.trial_material_at_static(defaults, share, tau, trial_static)?;
        let prediction = material.predict_ratings(substeps)?;
        let [force, elongation] = self.dynamic_errors(&prediction);
        force
            .hypot(elongation)
            .is_finite()
            .then_some(RatingCorrection {
                share,
                recovery_time_s: tau,
                trial_static_elongation: trial_static,
                prediction,
            })
    }

    /// Correct once in (share, ln(τ/1 s)). Every material uses the same static
    /// gauge and the same substep. Keep the start if no tested step reduces the
    /// dynamic error. None means the start was out of bounds or unevaluable.
    /// See `docs/physics/rating-correction.tex` for the update and its checks.
    pub fn correct_once(
        &self,
        defaults: &CalibrationDefaults,
        share: f64,
        recovery_time_s: f64,
        substeps_per_ms: u16,
    ) -> Option<RatingCorrection> {
        if !(MIN_SHARE..=MAX_SHARE).contains(&share)
            || !(MIN_TIME_S..=INITIAL_MAX_TIME_S).contains(&recovery_time_s)
        {
            return None;
        }
        let evaluate = |u, tau| {
            self.evaluate_trial(defaults, u, tau, self.static_elongation(), substeps_per_ms)
        };
        Some(self.correct_from(
            self.catalogue_gauge(),
            evaluate(share, recovery_time_s)?,
            evaluate,
        ))
    }

    /// Reuse an accepted replay. The caller evaluates probes and proposals
    /// so the iterative fit can count and retain every finite trial.
    pub(super) fn correct_from(
        &self,
        fixed: Fixed,
        start: RatingCorrection,
        mut evaluate: impl FnMut(f64, f64) -> Option<RatingCorrection>,
    ) -> RatingCorrection {
        let (second, lower, upper) = match fixed {
            Fixed::StaticGauge { time_cap_s, .. } => {
                (start.recovery_time_s.ln(), MIN_TIME_S.ln(), time_cap_s.ln())
            }
            Fixed::RecoveryTime(_) => (
                start.trial_static_elongation,
                MIN_TRIAL_STATIC,
                MAX_TRIAL_STATIC,
            ),
        };
        let lo = [MIN_SHARE, lower];
        let hi = [MAX_SHARE, upper];
        let errors = self.dynamic_errors(&start.prediction);
        let x = [start.share, second];
        // Gauge strain is already dimensionless. Convert log time back to
        // seconds, preserving the original time and exact endpoints on replay.
        let physical_value = |v: f64| match fixed {
            Fixed::RecoveryTime(_) => v.clamp(lower, upper),
            Fixed::StaticGauge { .. } if v == second => start.recovery_time_s,
            Fixed::StaticGauge { .. } if v <= lower => MIN_TIME_S,
            Fixed::StaticGauge { time_cap_s, .. } if v >= upper => time_cap_s,
            Fixed::StaticGauge { .. } => v.exp(),
        };
        let mut j = [[0.0; 2]; 2];
        for i in 0..2 {
            // Both fixed-time coordinates are strictly positive, so use the
            // report's relative difference directly. The original exact-static
            // correction has a probe floor for the neighbourhood of ln(1) = 0.
            let scale = match fixed {
                Fixed::StaticGauge { .. } => x[i].abs().max(0.01).copysign(x[i]),
                Fixed::RecoveryTime(_) => x[i],
            };
            let h = 0.0002 * scale;
            for delta in [h, -h] {
                let mut probe = x;
                probe[i] += delta;
                if (lo[i]..=hi[i]).contains(&probe[i])
                    && let Some(trial) = evaluate(probe[0], physical_value(probe[1]))
                {
                    let other = self.dynamic_errors(&trial.prediction);
                    let width = probe[i] - x[i];
                    j[i] = [
                        (other[0] - errors[0]) / width,
                        (other[1] - errors[1]) / width,
                    ];
                    break;
                }
            }
        }
        let step = direction(x, j, errors, lo, hi);
        if !step.iter().all(|v| v.is_finite()) {
            return start;
        }
        // Project the proposal onto the box. Backtrack along that segment if
        // the nonlinear replay is unavailable or its scaled error fails to fall.
        let end = [
            (x[0] + step[0]).clamp(lo[0], hi[0]),
            (x[1] + step[1]).clamp(lo[1], hi[1]),
        ];
        let mut fraction = 1.0;
        for _ in 0..12 {
            let u = x[0] + fraction * (end[0] - x[0]);
            let second = x[1] + fraction * (end[1] - x[1]);
            if [u, second] == x {
                break;
            }
            if let Some(trial) = evaluate(u.clamp(lo[0], hi[0]), physical_value(second)) {
                let [force, elongation] = self.dynamic_errors(&trial.prediction);
                if force.hypot(elongation) < errors[0].hypot(errors[1]) {
                    return trial;
                }
            }
            fraction *= 0.5;
        }
        start
    }
}
