//! Implicit velocity update of one positive-length terminal piece at a guide.
//! See `docs/physics/terminal-kick.tex` for the scalar equation and its checks.
use super::{PathEnd, RopePathId, StepError, World, sections};
use crate::vec3::Vec3;

/// One trial leg, ending early if sliding comes to rest. Positive feed always
/// withdraws unloaded material from the terminal span, at either route end.
#[derive(Clone, Copy, Debug)]
pub struct TerminalKick {
    /// Duration actually solved (s). Reassess static friction at a stop.
    pub duration_s: f64,
    /// Mechanical impulse on the tip (N s). The eye receives its negative.
    pub impulse_on_tip_n_s: Vec3,
    /// Signed unloaded speed relative to the eye at the end of the leg (m/s).
    pub outward_speed_m_s: f64,
    /// Signed unloaded metres crossing the eye, integrating the leg's velocity.
    pub outward_travel_m: f64,
    /// End-rate quadrature of axial and transverse dashpot losses (J). This
    /// excludes material relaxation and numerical dissipation of backward Euler.
    pub damping_loss_j: f64,
    /// Kinetic capstan drag times absolute stretched travel (J).
    pub friction_loss_j: f64,
}

/// Solve an increasing scalar residual. Rates are in 1/s. Expand the
/// bracket from zero in the direction of the root, then bisect. Both the
/// held and sliding residual increase at least as fast as rest*x. Scale
/// the first bracket down for tiny drives so they retain relative accuracy.
fn root(rest: f64, residual: impl Fn(f64) -> f64) -> Result<f64, StepError> {
    let value = residual(0.0);
    if value == 0.0 {
        return Ok(0.0);
    }
    if !value.is_finite() {
        return Err(StepError::UnresolvedRopeStability);
    }
    let direction = -value.signum();
    let (mut near, mut far) = (0.0_f64, direction * (value.abs() / rest).min(1.0));
    if far == 0.0 {
        return Ok(0.0);
    }
    for _ in 0..128 {
        let v = residual(far);
        if !v.is_finite() {
            break;
        }
        if direction * v >= 0.0 {
            for _ in 0..64 {
                let mid = near.midpoint(far);
                let v = residual(mid);
                if !v.is_finite() {
                    return Err(StepError::UnresolvedRopeStability);
                }
                if v == 0.0 || mid == near || mid == far {
                    return Ok(mid);
                }
                if direction * v < 0.0 {
                    near = mid;
                } else {
                    far = mid;
                }
            }
            return Ok(near.midpoint(far));
        }
        near = far;
        far *= 2.0;
    }
    Err(StepError::UnresolvedRopeStability)
}

impl World {
    /// Predict the stiff kick on one terminal piece without advancing the world.
    /// Supply the relative acceleration (eye minus tip, m/s²) from all *other*
    /// smooth loads. Endpoint masses, guide speed, wrap, damping and each
    /// section's signed law and memory are read from the accepted world.
    /// The horizon is in seconds. Use the returned duration if the guide
    /// stops early. The caller owns contact localization, mass transfer and
    /// history updates, including truncating a trial that exhausts this piece.
    pub fn predict_terminal_kick(
        &self,
        path_id: RopePathId,
        end: PathEnd,
        horizon: f64,
        other_relative_accel_m_s2: Vec3,
    ) -> Result<TerminalKick, StepError> {
        self.terminal_kick(path_id, end, horizon, other_relative_accel_m_s2, Vec3::ZERO)
    }

    /// A prescribed support traverses its given chord during the interval.
    /// Supply the correction from its accepted to its prescribed velocity
    /// separately from acceleration, including when a sliding leg stops early.
    pub(super) fn terminal_kick(
        &self,
        path_id: RopePathId,
        end: PathEnd,
        horizon: f64,
        other_relative_accel_m_s2: Vec3,
        support_velocity_change: Vec3,
    ) -> Result<TerminalKick, StepError> {
        if !horizon.is_finite() || horizon <= 0.0 {
            return Err(StepError::InvalidDuration);
        }
        if !other_relative_accel_m_s2.is_finite() {
            return Err(StepError::NonFiniteLoad);
        }
        let invalid = StepError::UnresolvedRopePassage;
        let path = self.rope_path(path_id).ok_or(invalid)?;
        let last = path.passage.len().checked_sub(1).ok_or(invalid)?;
        let (guide, side, sign) = match end {
            PathEnd::Start => (0, 0, 1.0),
            PathEnd::Finish => (last, 1, -1.0),
        };
        let rope = &self.ropes[path.spans[guide + side].0];
        if rope.cells.len() != 1 || rope.draining {
            return Err(invalid);
        }
        let rest = rope.cells[0].rest_m;
        if rest <= 0.0 {
            return Err(invalid);
        }
        let sample = self.strand_sample(path_id, guide).ok_or(invalid)?;
        let [tail, inner] = [sample.strands[side], sample.strands[1 - side]];
        let axis = -tail.outward; // tip toward eye on either route end
        if axis == Vec3::ZERO {
            return Err(StepError::UndefinedRopeAxis);
        }
        let stretch = tail.stretch_ratio;
        let mean = stretch.midpoint(inner.stretch_ratio);
        let inertia = self.sliding_mass(path_id.0, guide) * mean;
        if !inertia.is_finite() || inertia <= 0.0 {
            return Err(invalid);
        }
        let [tip, eye] = [side, 1 - side].map(|i| self.body(rope.nodes[i].body_id()).unwrap());
        let inv = tip.mass_kg.map_or(0.0, f64::recip) + eye.mass_kg.map_or(0.0, f64::recip);
        let initial_v = eye.centre.velocity_m_s - tip.centre.velocity_m_s + support_velocity_change;
        let free = |h| initial_v + other_relative_accel_m_s2 * h;
        let u0 = sign * path.passage[guide].speed_m_s;
        let damping = rope.material.damping;
        let friction = path.friction[guide];
        let angle = sample.turning_angle_rad().unwrap_or(0.0);
        // x is the terminal strain rate. Evaluate the signed material law at
        // epsilon + h*x with frozen history. Compression still pushes the
        // endpoints; only positive total tension drives the capstan.
        let force = |h: f64, x: f64| {
            let strain = (stretch - 1.0) + h * x;
            if !strain.is_finite() {
                return f64::NAN;
            }
            sections::force_n(&rope.sections[0], rest, strain) + damping.stretch_n_s * x
        };
        let drive = |f: f64| inner.tension_n - f.max(0.0);
        // Holding u at zero gives the endpoint force for the static or
        // braking check. With slip, R*x = v_free - h*inv*F + stretch*u_end.
        let held = |h: f64| {
            root(rest, |x| {
                rest * x + h * inv * force(h, x) - free(h).dot(axis)
            })
        };
        let mut h = horizon;
        let mut x = held(h)?;
        let mut dir = u0.signum();
        let mut sliding = true;
        let low = if u0 == 0.0 {
            force(h, x).max(0.0)
        } else {
            tail.tension_n
        };
        let low = low.min(inner.tension_n);
        // Freeze the lower tensile load for the kinetic capstan bound over
        // this leg. At breakaway use the sticking trial; during ongoing slip
        // use the accepted pull. The signed drive still changes with x.
        let drag = friction.bound(low, angle, false);
        let mut u = 0.0;
        if u0 == 0.0 {
            let pull = drive(force(h, x));
            sliding = pull.abs() > friction.bound(low, angle, true);
            dir = pull.signum();
        } else if dir * (inertia * u0 + h * (drive(force(h, x)) - dir * drag)) <= 0.0 {
            // End this leg at the zero-speed impulse balance. The next kick
            // is then free to stick or restart, and retains the travel and
            // friction work accumulated during braking.
            let mut start = 0.0_f64;
            for _ in 0..56 {
                let mid = start.midpoint(h);
                let rate = held(mid)?;
                if dir * (inertia * u0 + mid * (drive(force(mid, rate)) - dir * drag)) > 0.0 {
                    start = mid;
                } else {
                    h = mid;
                    x = rate;
                }
            }
            sliding = false;
        }
        if sliding {
            let feed = |x| u0 + h * (drive(force(h, x)) - dir * drag) / inertia;
            x = root(rest, |x| {
                rest * x + h * inv * force(h, x) - free(h).dot(axis) - stretch * feed(x)
            })?;
            u = feed(x);
        }
        // Orthogonal damping is a separate backward-Euler mode. As in the
        // existing rope, this loss acts only between two moving endpoints.
        let ct = if tip.mass_kg.is_some() && eye.mass_kg.is_some() {
            damping.transverse_n_s
        } else {
            0.0
        };
        let across = free(h) - axis * free(h).dot(axis);
        let denom = rest + h * inv * ct;
        let transverse_impulse = across * (h * ct / denom);
        let j = axis * (h * force(h, x)) + transverse_impulse;
        let loss = h * rest * damping.stretch_n_s * x * x
            + transverse_impulse.dot(across * (rest / denom));
        let travel = u0.midpoint(u) * h;
        let heat = if travel == 0.0 {
            0.0
        } else {
            drag * (mean * travel.abs())
        };
        if !j.is_finite() || !loss.is_finite() || !heat.is_finite() || !travel.is_finite() {
            return Err(StepError::UnresolvedRopeStability);
        }
        Ok(TerminalKick {
            duration_s: h,
            impulse_on_tip_n_s: j,
            outward_speed_m_s: u,
            outward_travel_m: travel,
            damping_loss_j: loss,
            friction_loss_j: heat,
        })
    }
}
