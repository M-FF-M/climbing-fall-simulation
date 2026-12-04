//! Starting materials for the dynamic-priority fit when the exact static gauge misses.

use super::correction::{Fixed, MAX_SHARE, MAX_TRIAL_STATIC, MIN_SHARE, MIN_TRIAL_STATIC};
use super::{CalibrationDefaults, RatingFit, SingleRopeRatings};

impl SingleRopeRatings {
    /// At 0.1 s, 1 s and the supplied upper time bound, solve for the gauge
    /// share u and trial static elongation s that reproduce the rated peak P
    /// and dynamic elongation d. Each search begins with the preceding fit's
    /// share and the catalogue s, projected onto the trial interval [0.001, 0.40].
    ///
    /// A finite result includes its replay, actual gauge and stopping reason.
    /// Only a Matched result satisfies both equalities. Each time has its own
    /// evaluation allowance. A missing result means no finite trial was evaluated.
    /// The time cap in seconds must accommodate the 1 s reference start.
    pub fn fixed_time_trials(
        &self,
        defaults: &CalibrationDefaults,
        initial_share: f64,
        time_cap_s: f64,
        substeps_per_ms: u16,
        evaluations_per_time: usize,
    ) -> [Option<RatingFit>; 3] {
        if !(time_cap_s.is_finite()
            && time_cap_s >= 1.0
            && (MIN_SHARE..=MAX_SHARE).contains(&initial_share))
        {
            return [None, None, None];
        }
        let gauge = self
            .static_elongation()
            .clamp(MIN_TRIAL_STATIC, MAX_TRIAL_STATIC);
        [0.1, 1.0, time_cap_s].map(|tau| {
            self.search_from_starts(
                defaults,
                Fixed::RecoveryTime(tau),
                std::iter::once((initial_share, gauge)),
                substeps_per_ms,
                evaluations_per_time,
            )
        })
    }
}
