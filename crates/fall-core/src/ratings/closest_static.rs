//! Minimize the static gauge discrepancy along materials matching both fall ratings.

use super::correction::{Fixed, MAX_TRIAL_STATIC, MIN_TRIAL_STATIC};
use super::{
    CalibrationDefaults, FitStop, INITIAL_MAX_TIME_S, RatingCorrection, SingleRopeRatings,
};

/// Both stored materials passed the two first-catch residual checks on replay.
#[derive(Debug)]
pub struct ClosestStaticFit {
    /// Closest feasible gauge found with the original 5 s cap, if any.
    pub within_five_seconds: Option<RatingCorrection>,
    /// Closest feasible gauge found over all attempted caps.
    pub selected: RatingCorrection,
    /// Whether the search also allowed times up to 15 s.
    pub widened: bool,
}

// Appendix D widens above 0.0001 percentage points. Resolve each branch
// two orders of magnitude more finely before making that decision.
pub(super) const WIDEN_ABOVE: f64 = 1e-6;
const GAUGE_TOLERANCE: f64 = 1e-8;

impl SingleRopeRatings {
    /// Find a material matching impact force and dynamic elongation, then
    /// minimize the absolute error of its replayed 5 kg / 80 kg elongation.
    /// Start with the exact-static fit. Widen the time cap from 5 to 15 s
    /// if the static residual remains above 1e-6 in strain or the initial
    /// search found no dynamic match. A previous match remains eligible.
    ///
    /// The evaluation allowance applies separately to the initial fit and
    /// each subsequent inner solve. None means no feasible replay was found
    /// within these searches. See `docs/physics/closest-static.tex`.
    pub fn closest_static_fit(
        &self,
        defaults: &CalibrationDefaults,
        substeps_per_ms: u16,
        evaluations_per_solve: usize,
    ) -> Option<ClosestStaticFit> {
        self.search_catalogue(defaults, substeps_per_ms, evaluations_per_solve, &mut None)
    }

    /// Also retain the best finite dynamic approximation. Only a dynamic
    /// match can enter the subsequent search for a closer static reading.
    pub(super) fn search_catalogue(
        &self,
        defaults: &CalibrationDefaults,
        substeps_per_ms: u16,
        evaluations_per_solve: usize,
        fallback: &mut Option<RatingCorrection>,
    ) -> Option<ClosestStaticFit> {
        let exact = self.fit_exact_static(defaults, substeps_per_ms, evaluations_per_solve);
        *fallback = exact.as_ref().map(|fit| fit.trial);
        if substeps_per_ms == 0 || evaluations_per_solve == 0 {
            return None;
        }
        // A missing exact-static replay leaves no fitted share. An equal
        // gauge split still lets the independent fixed-time solves try.
        let initial_share = exact.as_ref().map_or(0.5, |fit| fit.trial.share);
        let exact_match = exact
            .filter(|fit| fit.stop == FitStop::Matched)
            .map(|fit| fit.trial);
        let discrepancy =
            |t: RatingCorrection| (t.prediction.static_elongation - self.static_elongation()).abs();

        let mut under_cap = |cap, mut best: Option<RatingCorrection>| {
            if best.is_some_and(|t| discrepancy(t) <= GAUGE_TOLERANCE) {
                return best;
            }
            // Different fixed-time starts can reach different branches.
            // The previously retained material is both a start and a
            // candidate in its own right if the new searches fail.
            let share = best.map_or(initial_share, |t| t.share);
            let fixed = self.fixed_time_trials(
                defaults,
                share,
                cap,
                substeps_per_ms,
                evaluations_per_solve,
            );
            let seeds = fixed.map(|fit| {
                let fit = fit?;
                self.keep_dynamic_trial(fallback, fit.trial);
                (fit.stop == FitStop::Matched).then_some(fit.trial)
            });
            let extra = if best.is_none() && seeds.iter().all(Option::is_none) {
                self.refine_dynamic_error(
                    defaults,
                    cap,
                    substeps_per_ms,
                    evaluations_per_solve,
                    fallback,
                )
            } else {
                None
            };
            for seed in best
                .into_iter()
                .chain(seeds.into_iter().flatten())
                .chain(extra)
            {
                let trial = self.approach_static_gauge(
                    defaults,
                    seed,
                    cap,
                    substeps_per_ms,
                    evaluations_per_solve,
                );
                if best.is_none_or(|old| discrepancy(trial) < discrepancy(old)) {
                    best = Some(trial);
                }
                if discrepancy(trial) <= GAUGE_TOLERANCE {
                    break;
                }
            }
            best
        };
        let within_five_seconds = under_cap(INITIAL_MAX_TIME_S, exact_match);
        let widened = within_five_seconds.is_none_or(|t| discrepancy(t) > WIDEN_ABOVE);
        let selected = if widened {
            under_cap(15.0, within_five_seconds)
        } else {
            within_five_seconds
        };
        Some(ClosestStaticFit {
            within_five_seconds,
            selected: selected?,
            widened,
        })
    }

    /// Approach the rated gauge from one feasible material. At prescribed
    /// gauge elongation s the two unknowns are u and log(time / 1 s).
    /// A finite trial qualifies only when both normalized dynamic errors
    /// are below 1e-5. A failed correction bounds this local search only.
    fn approach_static_gauge(
        &self,
        defaults: &CalibrationDefaults,
        seed: RatingCorrection,
        cap: f64,
        substeps_per_ms: u16,
        evaluations_per_solve: usize,
    ) -> RatingCorrection {
        let target = self
            .static_elongation()
            .clamp(MIN_TRIAL_STATIC, MAX_TRIAL_STATIC);
        let mut feasible = seed;
        let mut far = target;
        let mut gauge = target;
        // Try the target directly. On failure, bisect the interval between
        // the last feasible gauge and the failed one. Each inner solve starts
        // with the share and time of the retained feasible material.
        while (far - feasible.trial_static_elongation).abs() > GAUGE_TOLERANCE {
            let fixed = Fixed::StaticGauge {
                elongation: gauge,
                time_cap_s: cap,
            };
            let start = (feasible.share, feasible.recovery_time_s);
            let fit = self.search_from_starts(
                defaults,
                fixed,
                std::iter::once(start),
                substeps_per_ms,
                evaluations_per_solve,
            );
            if let Some(fit) = fit.filter(|fit| fit.stop == FitStop::Matched) {
                feasible = fit.trial;
            } else {
                far = gauge;
            }
            gauge = (feasible.trial_static_elongation + far) * 0.5;
        }
        feasible
    }
}
