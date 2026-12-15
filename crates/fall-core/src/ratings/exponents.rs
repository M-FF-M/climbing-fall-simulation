//! Bounded alternatives to a fixed instantaneous spring exponent.
//!
//! Three ratings cannot identify a fourth material parameter. Treat each
//! power as a separate hypothesis and refit the two springs and τ from
//! scratch. In particular K from T = K (ε − z)^p cannot simply be carried
//! over when p changes, even though its units remain newtons.

use super::{
    CalibrationDefaults, CatalogueFit, CatalogueFitError, CatalogueFitStatus, SingleRopeRatings,
};

/// Include the calibrated power in the budget. The other three powers were
/// compared on held-out falls in measurements/drop_fit/exponents.
pub(super) const MAX_POWERS: usize = 4;

/// A coarse replay can misjudge the cost of a difficult approximation.
/// The largest change in scaled norm over 48 pairs of fits was below
/// 0.016 (see screen.csv). Allow 0.10, equivalent to 10 N or 0.10
/// percentage points on one axis. This margin is empirical.
const SCREEN_MARGIN: f64 = 0.10;

/// The fixed-power fit is already as close as it could get to the static
/// target while matching the fall. The sweep shows which side to explore:
/// larger powers raise the attainable gauge elongations. This is a local
/// search heuristic, not a proof of monotonicity for arbitrary triples.
fn alternatives(first: Option<&CatalogueFit>) -> &'static [f64] {
    match first {
        Some(fit) if fit.status == CatalogueFitStatus::Matched => &[],
        Some(fit) if fit.status == CatalogueFitStatus::DynamicMatch => {
            if fit.residuals.static_elongation < 0.0 {
                &[1.40, 1.50]
            } else {
                &[1.10]
            }
        }
        // A static residual alone gives no direction until both first-catch
        // quantities agree. Try the smaller departures from 1.25 first.
        _ => &[1.40, 1.10, 1.50],
    }
}

impl SingleRopeRatings {
    /// Compare a bounded number of powers using a supplied calibration.
    /// This also lets a held-out test derive its priors from other ropes.
    /// The reference exponent is normally 1.25. For the historical single
    /// power solve use [Self::fit_with_defaults] directly.
    ///
    /// The allowance counts attempted powers, including a failed first
    /// attempt. Each uses the existing finite per-solve budget and time
    /// bounds (0.01 to 5 s initially, up to 15 s on widening). Stop at the
    /// first full match. Longer recovery times are allowed because some
    /// valid triples require the widened search even at the reference power.
    /// When the reference misses the dynamic pair, a preliminary solve at
    /// 500 µs can exclude clearly worse approximations. The per-solve
    /// budget applies separately to screening and final fitting. Only the
    /// requested grid supplies coefficients, status and residuals.
    ///
    /// # Errors
    /// Returns NumericallyInconclusive if no attempted power supplies a
    /// usable prediction, including zero work or an empty integration grid.
    pub fn fit_with_exponents(
        &self,
        defaults: &CalibrationDefaults,
        substeps_per_ms: u16,
        evaluations_per_solve: usize,
        max_powers: usize,
    ) -> Result<CatalogueFit, CatalogueFitError> {
        let budget = max_powers.min(MAX_POWERS);
        if budget == 0 || evaluations_per_solve == 0 || substeps_per_ms == 0 {
            return Err(CatalogueFitError::NumericallyInconclusive);
        }
        let solve = |exponent, steps| {
            let trial = CalibrationDefaults {
                exponent,
                ..*defaults
            };
            self.fit_with_defaults(&trial, steps, evaluations_per_solve)
        };
        let mut best = solve(defaults.exponent, substeps_per_ms).ok();
        // The slow case searches many recovery times at *every* power.
        // Screen only after a finite miss and with the usual inner budget.
        // Exact or dynamic matches at the reference never take this path.
        let screen = substeps_per_ms >= 20
            && evaluations_per_solve >= 270
            && best
                .as_ref()
                .is_some_and(|fit| fit.status == CatalogueFitStatus::Approximate);
        let mut candidates = Vec::new();
        for &power in alternatives(best.as_ref())
            .iter()
            .filter(|&&p| p != defaults.exponent)
            .take(budget - 1)
        {
            // Put failures and all plausible matches first in the original
            // order. Thus a coarse failure alone cannot discard a candidate.
            let estimate = if screen {
                solve(power, 2).map_or(0.0, |fit| self.dynamic_norm(&fit))
            } else {
                0.0
            };
            let priority = if estimate <= SCREEN_MARGIN {
                0.0
            } else {
                estimate
            };
            candidates.push((power, priority));
        }
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (power, estimate) in candidates {
            // Compare against a genuine fine-grid result. An overoptimistic
            // screen never sets the cutoff for the next power.
            if best
                .as_ref()
                .is_some_and(|fit| estimate > self.dynamic_norm(fit) + SCREEN_MARGIN)
            {
                continue;
            }
            // A missing bracket or an invalid trial at another power cannot
            // invalidate an earlier usable result.
            let Ok(candidate) = solve(power, substeps_per_ms) else {
                continue;
            };
            if candidate.status == CatalogueFitStatus::Matched {
                return Ok(candidate);
            }
            if best
                .as_ref()
                .is_none_or(|old| self.rank(&candidate) < self.rank(old))
            {
                best = Some(candidate);
            }
        }
        best.ok_or(CatalogueFitError::NumericallyInconclusive)
    }

    /// Compare within the same class in physical units. A dynamic match
    /// outranks any near miss, even one reproducing the static gauge exactly.
    /// A strict comparison retains the earlier power on a numerical tie.
    fn rank(&self, fit: &CatalogueFit) -> (u8, f64) {
        match fit.status {
            CatalogueFitStatus::Matched => (0, 0.0),
            CatalogueFitStatus::DynamicMatch => (1, fit.residuals.static_elongation.abs()),
            CatalogueFitStatus::Approximate => (2, self.dynamic_norm(fit)),
        }
    }

    /// Use the same 100 N and one percentage point scales as the fixed-power
    /// correction, without mixing in static error.
    fn dynamic_norm(&self, fit: &CatalogueFit) -> f64 {
        let [force, elongation] = self.dynamic_errors(&fit.prediction);
        force.hypot(elongation)
    }
}
