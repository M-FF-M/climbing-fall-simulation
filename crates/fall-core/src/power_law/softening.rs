//! One-time change in the retarded spring at the first upward tension crossing.

use super::{PowerLawRope, PowerLawState, Retardation};

/// Shared material coefficients. Each piece remembers its own crossing in
/// [`PowerLawState`]. Construct with [`Retardation::with_impact_softening`].
#[derive(PartialEq)]
pub struct ImpactSoftening {
    pub(super) before: Retardation,
    pub(super) after: Retardation,
    pub(super) threshold_n: f64,
}

impl ImpactSoftening {
    /// A spatial element boundary can give a passing section an instantaneous
    /// strain jump. Its dashpot cannot extend in zero time, but the jump in
    /// spring tension can cross the same upward threshold as a smooth ramp.
    pub(crate) fn cross_boundary(
        &self,
        rope: &PowerLawRope,
        state: &mut PowerLawState,
        from: f64,
        to: f64,
    ) {
        if !state.softened && to > from {
            let before = rope.tension_n(from, state);
            let after = rope.tension_n(to, state);
            state.softened =
                before <= self.threshold_n && self.threshold_n <= after && before < after;
        }
    }

    /// Recoverable energy (J) in a piece of unloaded length L₀ (m). Integrating
    /// each spring's force along its own extension gives L₀ times the sum of
    /// T·max(ε−z,0)/(p+1) and Kᵣ z²/2. Use the branch active in this piece.
    pub fn stored_energy_j(
        &self,
        rope: &PowerLawRope,
        state: &PowerLawState,
        strain: f64,
        rest_m: f64,
    ) -> f64 {
        assert!(rest_m.is_finite() && rest_m > 0.0);
        let z = state.retarded_strain();
        let fast = rope.tension_n(strain, state) * (strain - z).max(0.0) / (rope.exponent + 1.0);
        let branch = if state.is_softened() {
            &self.after
        } else {
            &self.before
        };
        rest_m * (fast + 0.5 * branch.stiffness_n * z * z)
    }

    /// Advance the material along a linear ramp between two total strains.
    /// Return the time in seconds from the start of this step to a new switch.
    /// Split the prescribed path at changes of velocity before calling.
    ///
    /// At the switch only the retarded stiffness changes. The path, its rate,
    /// the internal strain z and the instantaneous tension all remain continuous.
    /// An initially overloaded piece needs a subsequent upward crossing to switch.
    /// See the crossing-direction derivation in `docs/physics/impact-softening.tex`.
    ///
    /// # Panics
    ///
    /// Strains and duration must be finite, dt nonnegative, and rate representable.
    pub fn advance(
        &self,
        rope: &PowerLawRope,
        state: &mut PowerLawState,
        start_strain: f64,
        end_strain: f64,
        dt_s: f64,
    ) -> Option<f64> {
        assert!(start_strain.is_finite() && end_strain.is_finite());
        assert!(dt_s.is_finite() && dt_s >= 0.0);
        if dt_s == 0.0 {
            return None;
        }
        let rate = (end_strain - start_strain) / dt_s;
        assert!(rate.is_finite());
        if state.softened {
            rope.advance(state, &self.after, end_strain, rate, dt_s);
            return None;
        }

        // At threshold the elastic strain is e*, and z = ε − e*. Substituting
        // in d(ε−z)/dt gives the strain where the crossing direction changes.
        // A linear ramp can pass this boundary once. Splitting there also
        // reveals a rise and fall hidden between two below-threshold endpoints.
        let elastic_at_threshold =
            (self.threshold_n / rope.force_scale_n).powf(1.0 / rope.exponent);
        let direction_change_strain = elastic_at_threshold
            + self.threshold_n / self.before.stiffness_n
            - rate * self.before.taut_time_s(rate);
        // Only a direction change strictly inside this step creates another interval.
        let change = if rate != 0.0 {
            let t = (direction_change_strain - start_strain) / rate;
            (0.0 < t && t < dt_s).then_some((t, direction_change_strain))
        } else {
            None
        };
        let mut begin_s = 0.0;
        let mut begin_strain = start_strain;
        for (end_s, strain) in change.into_iter().chain([(dt_s, end_strain)]) {
            // Every trial starts at the same accepted state. A discarded trial
            // must neither stretch nor soften the material a second time.
            let trial_at = |t, epsilon| {
                let mut trial = *state;
                rope.advance(&mut trial, &self.before, epsilon, rate, t - begin_s);
                trial
            };
            let mut upper_state = trial_at(end_s, strain);
            let start_force = rope.tension_n(begin_strain, state);
            let end_force = rope.tension_n(strain, &upper_state);
            if begin_strain.max(strain) > direction_change_strain
                && start_force <= self.threshold_n
                && self.threshold_n <= end_force
                && end_force > start_force
            {
                let mut lower = begin_s;
                let mut upper = end_s;
                if start_force == self.threshold_n {
                    upper = begin_s;
                    upper_state = *state;
                } else {
                    // Keep the first known at-or-above state. After 44 halvings
                    // the time bracket spans at most 2⁻⁴⁴ of this substep.
                    for _ in 0..44 {
                        let mid = lower.midpoint(upper);
                        let epsilon = begin_strain + rate * (mid - begin_s);
                        let trial = trial_at(mid, epsilon);
                        if rope.tension_n(epsilon, &trial) >= self.threshold_n {
                            upper = mid;
                            upper_state = trial;
                        } else {
                            lower = mid;
                        }
                    }
                }
                *state = upper_state;
                state.softened = true;
                rope.advance(state, &self.after, end_strain, rate, dt_s - upper);
                return Some(upper);
            }
            *state = upper_state;
            begin_s = end_s;
            begin_strain = strain;
        }
        None
    }
}
