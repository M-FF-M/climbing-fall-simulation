//! Iterate the two dynamic rating corrections and retain the best evaluated trial.

use super::correction::{Fixed, dynamic_match};
use super::{CalibrationDefaults, INITIAL_MAX_TIME_S, RatingCorrection, SingleRopeRatings};

/// Why the fit stopped with its reported trial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitStop {
    /// Both absolute dynamic residuals are below 1e-5 in catalogue-scale units.
    Matched,
    /// The caller's total number of allowed trial evaluations was used.
    EvaluationLimit,
    /// Every available start stalled or used its individual allowance.
    StartsExhausted,
}

/// Outcome for a search on the catalogue gauge or at one fixed recovery time.
#[derive(Debug)]
pub struct RatingFit {
    /// The matching trial, or the evaluated trial with the smallest scaled norm.
    pub trial: RatingCorrection,
    /// Distinguishes a match from the best approximation available at stopping.
    pub stop: FitStop,
    /// Counts starts, derivative probes and backtracking attempts, including failures.
    pub evaluations: usize,
    /// Number of starting points actually attempted, in reference order.
    pub starts_tried: usize,
}

impl SingleRopeRatings {
    pub(super) fn catalogue_gauge(&self) -> Fixed {
        Fixed::StaticGauge {
            elongation: self.static_elongation(),
            time_cap_s: INITIAL_MAX_TIME_S,
        }
    }

    /// Fit share and recovery time while keeping the static gauge exact. Start
    /// with the quarter-sine estimate, then try (0.2, 0.07 s) and (0.65, 0.55 s).
    /// Each start gets at most 90 evaluations within the caller's total budget.
    /// Returns None if no finite trial was evaluated. See `docs/physics/exact-static-fit.tex`.
    pub fn fit_exact_static(
        &self,
        defaults: &CalibrationDefaults,
        substeps_per_ms: u16,
        max_evaluations: usize,
    ) -> Option<RatingFit> {
        let seed = self
            .quarter_sine_seed(defaults)
            .map(|s| (s.share, s.recovery_time_s));
        let starts = [seed, Some((0.2, 0.07)), Some((0.65, 0.55))];
        self.search_from_starts(
            defaults,
            self.catalogue_gauge(),
            starts.into_iter().flatten(),
            substeps_per_ms,
            max_evaluations,
        )
    }

    /// Share the stopping rule and the accounting for every forward replay.
    /// Each start is (share, time in seconds) at fixed static elongation, or
    /// (share, fractional gauge elongation) at fixed recovery time.
    pub(super) fn search_from_starts(
        &self,
        defaults: &CalibrationDefaults,
        fixed: Fixed,
        starts: impl Iterator<Item = (f64, f64)>,
        substeps_per_ms: u16,
        max_evaluations: usize,
    ) -> Option<RatingFit> {
        let mut evaluations = 0;
        let mut starts_tried = 0;
        let mut best = None;
        let mut best_norm = f64::INFINITY;
        let mut matched = false;
        for (u, second) in starts {
            if matched || evaluations == max_evaluations {
                break;
            }
            starts_tried += 1;
            let limit = match fixed {
                Fixed::StaticGauge { .. } => max_evaluations.min(evaluations + 90),
                Fixed::RecoveryTime(_) => max_evaluations,
            };
            let mut evaluate = |share, value| {
                if matched || evaluations == limit {
                    return None;
                }
                evaluations += 1;
                let (tau, gauge) = match fixed {
                    Fixed::StaticGauge { elongation, .. } => (value, elongation),
                    Fixed::RecoveryTime(tau) => (tau, value),
                };
                let trial = self.evaluate_trial(defaults, share, tau, gauge, substeps_per_ms)?;
                let [force, elongation] = self.dynamic_errors(&trial.prediction);
                let norm = force.hypot(elongation);
                // Appendix D accepts the dynamic pair at 0.001 N and
                // 0.00001 percentage points on this replay grid.
                matched = dynamic_match([force, elongation]);
                if matched || norm < best_norm {
                    best = Some(trial);
                    best_norm = norm;
                }
                Some(trial)
            };
            if let Some(mut current) = evaluate(u, second) {
                loop {
                    let next = self.correct_from(fixed, current, &mut evaluate);
                    if next.share == current.share
                        && next.recovery_time_s == current.recovery_time_s
                        && next.trial_static_elongation == current.trial_static_elongation
                    {
                        break;
                    }
                    current = next;
                }
            }
        }
        let stop = if matched {
            FitStop::Matched
        } else if evaluations == max_evaluations {
            FitStop::EvaluationLimit
        } else {
            FitStop::StartsExhausted
        };
        Some(RatingFit {
            trial: best?,
            stop,
            evaluations,
            starts_tried,
        })
    }
}
