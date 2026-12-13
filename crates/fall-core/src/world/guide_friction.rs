//! Stick and slip at a point carabiner, in the frame of the guide.

use super::{GuideSample, StepError};

/// Dimensionless rope-on-guide coefficients. Use equal values when only one
/// coefficient is known. The default is a frictionless guide.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GuideFriction {
    static_mu: f64,
    kinetic_mu: f64,
}

impl GuideFriction {
    /// Require finite coefficients with 0 ≤ kinetic ≤ static, so an overload
    /// that breaks static contact can accelerate the rope in that direction.
    pub fn new(static_mu: f64, kinetic_mu: f64) -> Option<Self> {
        (static_mu.is_finite() && kinetic_mu >= 0.0 && kinetic_mu <= static_mu).then_some(Self {
            static_mu,
            kinetic_mu,
        })
    }
}

/// Accepted motion and frictional work for one visit to a guide.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GuidePassage {
    /// Net unloaded metres paid from span i into span i+1 since registration
    /// or the last prepared release.
    pub paid_through_m: f64,
    /// Unloaded metres per second relative to the guide, initially zero.
    pub speed_m_s: f64,
    /// Energy dissipated here since registration or release (J). Sticking adds zero.
    pub friction_loss_j: f64,
}

/// Under frozen loads the sliding speed can cross zero at most once.
/// Keep both displacements so material actually crosses and returns if it
/// reverses within a step. Each leg contributes positively to friction work.
#[derive(Clone, Copy, Default)]
pub(super) struct GuideStep {
    pub end: GuidePassage,
    pub travel: GuideTravel,
}

/// Distance along the unloaded rope over one world step, split at a stop.
#[derive(Clone, Copy, Default)]
pub(super) struct GuideTravel {
    pub legs_m: [f64; 2],
    stop_fraction: f64,
    // Displacement due to acceleration alone (½ a h²) on an unsplit step.
    curvature_m: f64,
}

impl GuideTravel {
    /// One accepted implicit leg. The trapezoidal travel and the quadratic
    /// interpolation used at contacts both use the same end speeds (m/s).
    pub(super) fn single_leg(start: f64, end: f64, metres: f64, h: f64) -> Self {
        Self {
            legs_m: [metres, 0.0],
            stop_fraction: 1.0,
            curvature_m: 0.5 * (end - start) * h,
        }
    }

    /// Integrate one constant-acceleration leg. If it reaches rest, the
    /// remaining time uses the acceleration permitted by static friction.
    fn sliding(u: f64, acc: f64, restart_acc: f64, h: f64) -> (f64, Self) {
        let stop = if u != 0.0 && u.signum() * acc < 0.0 {
            -u / acc
        } else {
            f64::INFINITY
        };
        if stop <= h {
            let first = 0.5 * u * stop;
            let end = restart_acc * (h - stop);
            let after = 0.5 * end * (h - stop);
            (
                end,
                Self {
                    legs_m: [first, after],
                    stop_fraction: stop / h,
                    curvature_m: -first,
                },
            )
        } else {
            let end = u + acc * h;
            (
                end,
                Self {
                    legs_m: [u.midpoint(end) * h, 0.0],
                    stop_fraction: 1.0,
                    curvature_m: 0.5 * (end - u) * h,
                },
            )
        }
    }

    /// Largest withdrawal on this side before or after a reversal (unloaded m).
    pub fn withdrawal(&self, sign: f64) -> f64 {
        let [a, b] = self.legs_m;
        0.0_f64.max(sign * a).max(sign * (a + b))
    }

    /// First time (s) and outward unloaded speed (m/s) when a positive
    /// length of tail reaches this guide. A turn can conceal a crossing if
    /// only the final net displacement is inspected. Test the legs in order.
    pub fn arrival(self, sign: f64, tail_m: f64, h: f64) -> Option<(f64, f64)> {
        let [first, second] = self.legs_m.map(|d| sign * d);
        let stop_s = self.stop_fraction * h;
        if first >= tail_m {
            // Write the first leg as q(x)/first = (1−k)x + k x², where x
            // runs from 0 to 1. k = 0 is constant feed, +1 starts at rest,
            // −1 brakes to rest. Scale by distance to avoid squaring forces.
            let k = (sign * self.curvature_m / first).clamp(-1.0, 1.0);
            let v0 = 1.0 - k;
            let v1 = 1.0 + k;
            // v² interpolates linearly in distance under constant acceleration.
            // Form the remaining fraction directly for a root close to a stop.
            let v = if k == 0.0 {
                1.0
            } else if k == 1.0 {
                2.0 * (tail_m.sqrt() / first.sqrt())
            } else {
                let left = (first - tail_m) / first;
                (left * v0 * v0 + (tail_m / first) * v1 * v1).sqrt()
            };
            let mean = first / stop_s;
            let time = if first == tail_m {
                stop_s
            } else {
                tail_m / (mean * v0.midpoint(v))
            };
            return Some((time.min(stop_s), mean * v));
        }
        if second > 0.0 && first + second >= tail_m {
            // A restart from rest follows q = first + second x². An inward
            // first leg increases the distance still to be withdrawn.
            let x = ((tail_m - first).sqrt() / second.sqrt()).min(1.0);
            let duration = (1.0 - self.stop_fraction) * h;
            let time = if first + second == tail_m {
                h
            } else {
                (stop_s + x * duration).min(h)
            };
            return Some((time, (second / duration) * (2.0 * x)));
        }
        None
    }

    /// Add this to linear interpolation of net passage at a contact event.
    /// At a stop, the first leg decelerates to zero and the second starts
    /// from rest. For constant feed the correction is identically zero.
    pub fn drift_correction(self, fraction: f64) -> f64 {
        if self.stop_fraction == 1.0 {
            return self.curvature_m * fraction * (fraction - 1.0);
        }
        let [a, b] = self.legs_m;
        let passed = if fraction < self.stop_fraction {
            let x = fraction / self.stop_fraction;
            a * x * (2.0 - x)
        } else {
            let x = (fraction - self.stop_fraction) / (1.0 - self.stop_fraction);
            a + b * x * x
        };
        passed - fraction * (a + b)
    }
}

impl GuideFriction {
    /// Available static or kinetic drag in N at a turn of `angle` radians.
    /// A slack strand supplies no normal load. Use exp_m1 for shallow turns.
    pub(super) fn bound(self, low: f64, angle: f64, sticking: bool) -> f64 {
        if low == 0.0 {
            return 0.0;
        }
        let mu = if sticking {
            self.static_mu
        } else {
            self.kinetic_mu
        };
        let exponent = mu * angle;
        let gain = exponent.exp_m1();
        if gain.is_infinite() {
            (low.ln() + exponent).exp()
        } else {
            low * gain
        }
    }

    /// Freeze both tensile pulls, mean stretch λ and local sliding mass m for
    /// h seconds. The material speed u obeys m λ du/dt = ΔT − sign(u) Fk.
    pub(super) fn advance(
        self,
        start: GuidePassage,
        sample: GuideSample,
        mass_kg: f64,
        h: f64,
    ) -> Result<GuideStep, StepError> {
        let [a, b] = sample.strands;
        let drive = b.tension_n - a.tension_n;
        let stretch = a.stretch_ratio.midpoint(b.stretch_ratio);
        let low = a.tension_n.min(b.tension_n);
        let mut u = start.speed_m_s;
        let mut travel = GuideTravel {
            stop_fraction: 1.0,
            ..GuideTravel::default()
        };
        let mut heat = 0.0;
        // A slack strand supplies no wrap friction. A straight or undefined
        // turn supplies none either. Keep the frictionless kick and drift in
        // these cases, including coasting when both strands are slack.
        let angle = if self.static_mu > 0.0 && low > 0.0 {
            sample.turning_angle_rad().unwrap_or(0.0)
        } else {
            0.0
        };
        if angle == 0.0 {
            if drive != 0.0 {
                u += drive / mass_kg / stretch * h;
            }
            travel.legs_m[0] = u * h;
        } else {
            // T_high ≤ T_low exp(μs θ). exp_m1 retains small wrap angles.
            let breaks_away = drive.abs() > self.bound(low, angle, true);
            if u != 0.0 || breaks_away {
                let drag = self.bound(low, angle, false);
                let acceleration = |direction: f64| (drive - direction * drag) / mass_kg / stretch;
                let direction = if u == 0.0 { drive.signum() } else { u.signum() };
                let acc = acceleration(direction);
                if !acc.is_finite() {
                    return Err(StepError::UnresolvedRopePassage);
                }
                let restart = if breaks_away {
                    acceleration(drive.signum())
                } else {
                    0.0
                };
                (u, travel) = GuideTravel::sliding(u, acc, restart, h);
                // The stretched surface slips λ |dq| metres relative to the
                // guide. Rigid translation of all bodies contributes no work.
                let [out, back] = travel.legs_m;
                heat = drag * (stretch * (out.abs() + back.abs()));
            }
        }
        let end = GuidePassage {
            paid_through_m: start.paid_through_m + (travel.legs_m[0] + travel.legs_m[1]),
            speed_m_s: u,
            friction_loss_j: start.friction_loss_j + heat,
        };
        if !end.paid_through_m.is_finite() || !u.is_finite() || !end.friction_loss_j.is_finite() {
            return Err(StepError::UnresolvedRopePassage);
        }
        Ok(GuideStep { end, travel })
    }
}
