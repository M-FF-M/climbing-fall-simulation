//! Time evolution of the slowly recovering element in series with the power spring.

use super::{ImpactSoftening, PowerLawRope, PowerLawState};

/// Coefficients of the recovering spring and dashpot, shared by pieces of rope.
#[derive(PartialEq)]
pub struct Retardation {
    pub(super) stiffness_n: f64,
    time_s: f64,
    shortening_factor_s: f64,
}

impl Retardation {
    /// The spring force is Kᵣ z (N) at retarded strain z. Under zero tension,
    /// z decays with time constant τ (s). The factor b (s) increases mobility
    /// while a taut rope shortens. Set b = 0 for ordinary constant mobility.
    ///
    /// # Panics
    ///
    /// All coefficients must be finite, with Kᵣ and τ positive and b nonnegative.
    pub fn new(stiffness_n: f64, time_s: f64, shortening_factor_s: f64) -> Self {
        assert!(stiffness_n.is_finite() && stiffness_n > 0.0);
        assert!(time_s.is_finite() && time_s > 0.0);
        assert!(shortening_factor_s.is_finite() && shortening_factor_s >= 0.0);
        Self {
            stiffness_n,
            time_s,
            shortening_factor_s,
        }
    }

    /// Use this initial branch until tension first rises to threshold_n (N).
    /// The softer branch keeps the same time constant and shortening factor.
    ///
    /// # Panics
    ///
    /// The threshold must be finite and positive, and the new stiffness positive
    /// and strictly smaller than the initial stiffness (both in N per unit strain).
    pub fn with_impact_softening(
        self,
        threshold_n: f64,
        softened_stiffness_n: f64,
    ) -> ImpactSoftening {
        assert!(threshold_n.is_finite() && threshold_n > 0.0);
        assert!(softened_stiffness_n > 0.0 && softened_stiffness_n < self.stiffness_n);
        let after = Self {
            stiffness_n: softened_stiffness_n,
            ..self
        };
        ImpactSoftening {
            before: self,
            after,
            threshold_n,
        }
    }

    /// Effective retardation time τ/M (s) on a taut interval.
    pub(super) fn taut_time_s(&self, rate: f64) -> f64 {
        self.time_s / (1.0 + self.shortening_factor_s * (-rate).max(0.0))
    }
}

impl PowerLawRope {
    /// Advance one piece's retarded strain over dt seconds. The caller supplies
    /// a sample of total strain ε and its signed rate (1/s), positive in extension.
    /// Freeze both over this material step. On a moving rope, resample each step.
    ///
    /// The series tension T drives dz/dt = (M/τ)(T/Kᵣ − z). While taut,
    /// shortening raises the mobility to M = 1 + b max(−dε/dt, 0). While
    /// slack, T = 0 and M = 1. See the derivation in `docs/physics/retardation.tex`.
    ///
    /// # Panics
    ///
    /// Strain, rate and step duration must be finite, and dt nonnegative.
    pub fn advance(
        &self,
        state: &mut PowerLawState,
        retardation: &Retardation,
        strain: f64,
        strain_rate_per_s: f64,
        dt_s: f64,
    ) {
        assert!(strain.is_finite() && strain_rate_per_s.is_finite());
        assert!(dt_s.is_finite() && dt_s >= 0.0);
        if dt_s == 0.0 {
            return;
        }

        let mut start = state.retarded_strain;
        let mut taut_s = dt_s;
        if strain <= 0.0 || start > strain {
            // Slack recovery is exact. At a positive held strain, the rope can
            // re-engage when z₀ exp(−t/τ) reaches ε. For ε ≤ 0 it stays slack.
            let decayed = start * (-dt_s / retardation.time_s).exp();
            if strain <= 0.0 || decayed >= strain {
                state.retarded_strain = decayed;
                return;
            }
            // ln_1p keeps the crossing time accurate when z₀ is close to ε.
            let crossing_s = retardation.time_s * ((start - strain) / strain).ln_1p();
            taut_s = (dt_s - crossing_s).max(0.0);
            start = strain;
        }

        // Backward Euler gives z⁺ = (1−w) z₀ + w T(z⁺)/Kᵣ, with
        // w = hM/(τ+hM). For long steps w approaches one (static equilibrium).
        let weight = 1.0 / (1.0 + retardation.taut_time_s(strain_rate_per_s) / taut_s);
        state.retarded_strain = self.taut_step(start, strain, weight, retardation.stiffness_n);
    }

    /// Solve the scalar backward-Euler equation. Its residual increases with z:
    /// the first term grows and the tensile spring pulls less as z increases.
    /// At z = 0 the residual is nonpositive, at z = ε it is nonnegative.
    fn taut_step(&self, start: f64, strain: f64, weight: f64, stiffness_n: f64) -> f64 {
        let (mut lower, mut upper) = (0.0, strain);
        let mut trial = start;
        loop {
            let elastic = strain - trial;
            let target = self.elastic_tension_n(elastic) / stiffness_n;
            let residual = (1.0 - weight) * (trial - start) + weight * (trial - target);
            // The residual's slope is at least one, so its magnitude bounds
            // the error in z. Stop within a few floating-point spacings.
            if residual.abs() <= 4.0 * f64::EPSILON * trial {
                return trial;
            }
            if residual < 0.0 {
                lower = trial;
            } else {
                upper = trial;
            }
            let middle = lower.midpoint(upper);
            if middle == lower || middle == upper {
                return middle;
            }
            // Newton's slope uses d(T/Kᵣ)/dz = −p (T/Kᵣ)/(ε−z).
            // Bisect at engagement or if Newton would leave the bracket.
            trial = if elastic > 0.0 {
                let slope = 1.0 + weight * self.exponent * target / elastic;
                let newton = trial - residual / slope;
                if lower < newton && newton < upper {
                    newton
                } else {
                    middle
                }
            } else {
                middle
            };
        }
    }
}
