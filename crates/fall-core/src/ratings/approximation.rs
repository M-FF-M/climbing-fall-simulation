//! Search for a smaller first-catch error when the reference starts miss both targets as a pair.

use super::correction::{Fixed, MAX_TRIAL_STATIC, MIN_TRIAL_STATIC};
use super::{CalibrationDefaults, FitStop, MIN_TIME_S, RatingCorrection, SingleRopeRatings};

impl SingleRopeRatings {
    /// Rank finite replays by the length of their two scaled dynamic residuals.
    /// hypot preserves the ordering of the sum of squares without squaring
    /// large forces. A tie keeps the earlier material.
    pub(super) fn keep_dynamic_trial(
        &self,
        best: &mut Option<RatingCorrection>,
        trial: RatingCorrection,
    ) {
        let error = |t: RatingCorrection| {
            let [p, d] = self.dynamic_errors(&t.prediction);
            p.hypot(d)
        };
        if best.is_none_or(|old| error(trial) < error(old)) {
            *best = Some(trial);
        }
    }

    /// At each recovery time, refit u and the gauge with the existing bounded
    /// solver. Keep its best finite trial even if its evaluation allowance
    /// expires during a derivative probe. Return a newly found dynamic match
    /// separately so that the ordinary static-gauge refinement can resume.
    pub(super) fn refine_dynamic_error(
        &self,
        defaults: &CalibrationDefaults,
        cap: f64,
        substeps: u16,
        allowance: usize,
        best: &mut Option<RatingCorrection>,
    ) -> Option<RatingCorrection> {
        let at_time = |tau, best: &mut Option<RatingCorrection>| {
            let (share, gauge) = best.map_or((0.5, self.static_elongation()), |t| {
                (t.share, t.trial_static_elongation)
            });
            let start = (share, gauge.clamp(MIN_TRIAL_STATIC, MAX_TRIAL_STATIC));
            // A warm start may place the first bottom outside the replay
            // window. Try an equal split at the rated gauge with any remaining allowance.
            let neutral = (
                0.5,
                self.static_elongation()
                    .clamp(MIN_TRIAL_STATIC, MAX_TRIAL_STATIC),
            );
            let solve = |point, budget| {
                self.search_from_starts(
                    defaults,
                    Fixed::RecoveryTime(tau),
                    std::iter::once(point),
                    substeps,
                    budget,
                )
            };
            let fit = match solve(start, allowance) {
                None if start != neutral && allowance > 1 => solve(neutral, allowance - 1)?,
                result => result?,
            };
            self.keep_dynamic_trial(best, fit.trial);
            (fit.stop == FitStop::Matched).then_some(fit.trial)
        };
        // Fill the gaps between the 0.1 s, 1 s and cap trials on a log time
        // scale. Include the lower bound, which can be optimal for a poor fit.
        for tau in [
            MIN_TIME_S,
            (MIN_TIME_S * 0.1).sqrt(),
            0.1_f64.sqrt(),
            cap.sqrt(),
        ] {
            if let Some(matched) = at_time(tau, best) {
                return Some(matched);
            }
        }
        // Start one doubling or halving away from the best time. Keep that
        // spacing while improving, then halve the log step after a stalled
        // round. Limit work to 32 rounds or roughly 0.01% time resolution.
        let mut log_step = std::f64::consts::LN_2;
        for _ in 0..32 {
            let center = best.as_ref()?.recovery_time_s;
            let factor = log_step.exp();
            for tau in [
                (center / factor).max(MIN_TIME_S),
                (center * factor).min(cap),
            ] {
                if tau != center
                    && let Some(matched) = at_time(tau, best)
                {
                    return Some(matched);
                }
            }
            if best.as_ref()?.recovery_time_s == center {
                log_step *= 0.5;
                if log_step < 1e-4 {
                    break;
                }
            }
        }
        None
    }
}
