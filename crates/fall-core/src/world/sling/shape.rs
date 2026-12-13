//! A freely jointed chain in the limit of negligible sling mass. Equal
//! nodal masses cancel from gravity and link corrections. Only the separate
//! end-to-end constraint supplies impulses to bodies, even at a catch.

use super::span;
use crate::vec3::Vec3;
use crate::world::{Plane, PointState, StepError};

const LINKS: usize = 12;
const DOWN: Vec3 = Vec3::new(0.0, -1.0, 0.0);
const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);

/// An arc of N equal links turning by 2u has chord/length = sin(Nu)/(N sin u).
/// Bisect between a straight chain and a closed loop for the initial fold.
fn arc_half_turn(span_ratio: f64) -> f64 {
    let n = LINKS as f64;
    let (mut lo, mut hi) = (0.0, std::f64::consts::PI / n);
    for _ in 0..48 {
        let u = (lo + hi) / 2.0;
        if (n * u).sin() / (n * u.sin()) > span_ratio {
            lo = u;
        } else {
            hi = u;
        }
    }
    (lo + hi) / 2.0
}

/// Each sling keeps an accepted and a trial copy, including the velocities
/// that carry a swinging bend across calls to the world stepper.
#[derive(Clone)]
pub(in crate::world) struct SlingShape {
    pub(super) positions_m: [Vec3; LINKS + 1],
    velocities_m_s: [Vec3; LINKS + 1],
    straight: bool,
    plane_count: usize,
}

impl SlingShape {
    pub(super) fn new(
        ends: [PointState; 2],
        length: f64,
        planes: &[Plane],
    ) -> Result<Self, StepError> {
        // A shape correction may move free joints, never a fixed bolt or a
        // harness. Reject an impossible setup before recording frame zero.
        // Allow roundoff for wall bolts computed using tan(wall angle).
        for end in &ends {
            let scale = end.position_m.max_abs_component().max(1.0);
            for plane in planes {
                let gap = plane
                    .gap_m(end.position_m)
                    .ok_or(StepError::NonFiniteMotion)?;
                if gap < -32.0 * f64::EPSILON * scale {
                    return Err(StepError::UnresolvedPlaneContact);
                }
            }
        }
        let mut shape = Self {
            positions_m: [Vec3::ZERO; LINKS + 1],
            velocities_m_s: [Vec3::ZERO; LINKS + 1],
            straight: false,
            plane_count: planes.len(),
        };
        shape.place(ends, length, DOWN, planes)?;
        Ok(shape)
    }

    /// At full span the triangle inequality forces all links onto the chord.
    /// At setup or the instant this straight line first acquires slack, seed
    /// a smooth fold. Otherwise the straight vertical chain could shorten
    /// along its axis indefinitely without choosing a side on which to bend.
    fn place(
        &mut self,
        [a, b]: [PointState; 2],
        length: f64,
        down: Vec3,
        planes: &[Plane],
    ) -> Result<(), StepError> {
        let (distance, axis) = span(a.position_m, b.position_m)?;
        self.straight = distance >= length * (1.0 - 32.0 * f64::EPSILON);
        for i in 0..=LINKS {
            let f = i as f64 / LINKS as f64;
            self.positions_m[i] = a.position_m + (b.position_m - a.position_m) * f;
            self.velocities_m_s[i] = a.velocity_m_s * (1.0 - f) + b.velocity_m_s * f;
        }
        self.positions_m[LINKS] = b.position_m;
        if self.straight {
            return Ok(());
        }

        let n = LINKS as f64;
        let u = arc_half_turn(distance / length);
        let axis = if distance == 0.0 { X } else { axis };
        let down = down.length_and_direction().1.unwrap_or(DOWN);
        let mut side = down - axis * down.dot(axis);
        if side.length_and_direction().0 < 1e-8 {
            let helper = if axis.x.abs() < 0.9 { X } else { DOWN };
            side = helper - axis * helper.dot(axis);
        }
        let side = side.length_and_direction().1.unwrap();
        let sideways = axis.cross(side);
        // Try the downward bow first. Where a floor or wall obstructs it,
        // rotate about the chord and retain the least penetrating orientation.
        let tolerance = 32.0
            * f64::EPSILON
            * length
                .max(1.0)
                .max(a.position_m.length_and_direction().0)
                .max(b.position_m.length_and_direction().0);
        let mut best_gap = f64::NEG_INFINITY;
        for k in 0_usize..16 {
            let angle = k.div_ceil(2) as f64 * std::f64::consts::TAU / 16.0
                * if k % 2 == 0 { -1.0 } else { 1.0 };
            let bend = side * angle.cos() + sideways * angle.sin();
            let mut candidate = self.positions_m;
            let mut gap: f64 = 0.0;
            for i in 1..LINKS {
                let tangent = (n + 1.0 - 2.0 * i as f64) * u;
                candidate[i] =
                    candidate[i - 1] + (axis * tangent.cos() + bend * tangent.sin()) * (length / n);
                if !candidate[i].is_finite() {
                    return Err(StepError::NonFiniteMotion);
                }
                for plane in planes {
                    let clearance = plane
                        .gap_m(candidate[i])
                        .ok_or(StepError::NonFiniteMotion)?;
                    gap = gap.min(clearance);
                }
            }
            if gap > best_gap {
                best_gap = gap;
                self.positions_m = candidate;
            }
            if gap >= -tolerance {
                break;
            }
        }
        // A long arc can curl past the bolt in *every* orientation. In
        // that case seed a fold with two straight legs of length L/2.
        // It preserves all twelve link lengths, even in a tight corner.
        if best_gap < -tolerance {
            let height = 0.5 * ((length - distance) * (length + distance)).sqrt();
            let chord = b.position_m - a.position_m;
            let middle = a.position_m + chord * 0.5;
            // A transverse direction parallel to one plane can always be
            // signed to face out of a second. Try the natural sideways
            // direction first, as in the JavaScript setup preview.
            let directions = [sideways, side]
                .into_iter()
                .chain(planes.iter().map(|p| axis.cross(p.normal)));
            'search: for direction in directions {
                let (size, unit) = direction.length_and_direction();
                if size < 1e-8 {
                    continue;
                }
                for sign in [1.0, -1.0] {
                    let offset = unit.unwrap() * (sign * height);
                    // Convex half-spaces contain the entire leg if both
                    // endpoints are inside. Only the apex needs testing.
                    if planes
                        .iter()
                        .any(|p| p.gap_m(middle + offset).is_none_or(|g| g < -tolerance))
                    {
                        continue;
                    }
                    for i in 1..LINKS {
                        let f = i as f64 / n;
                        self.positions_m[i] =
                            a.position_m + chord * f + offset * (2.0 * f.min(1.0 - f));
                    }
                    break 'search;
                }
            }
        }
        if best_gap < 0.0 {
            let old = self.positions_m;
            self.constrain(&old, length / n, planes)?;
        }
        Ok(())
    }

    /// Move the pins along the current event interval. Short geometry steps
    /// limit link stretch during a fast swing. Bound the work for an unusually
    /// long world step. The final pins use the exact accepted body positions.
    pub(in crate::world) fn advance(
        &mut self,
        ends: [PointState; 2],
        length: f64,
        gravity: Vec3,
        dt: f64,
        planes: &[Plane],
    ) -> Result<(), StepError> {
        let start = [self.positions_m[0], self.positions_m[LINKS]];
        // A newly installed wall can intersect the existing shape. Place it
        // on the accessible side before drifting, so that insertion cannot
        // turn a pre-existing penetration into an artificial launch velocity.
        if self.plane_count < planes.len() {
            let obstructed = self.positions_m[1..LINKS].iter().any(|&p| {
                planes[self.plane_count..]
                    .iter()
                    .any(|wall| wall.gap_m(p).is_none_or(|g| g < 0.0))
            });
            if obstructed {
                let initial = [0, LINKS].map(|i| PointState {
                    position_m: self.positions_m[i],
                    velocity_m_s: self.velocities_m_s[i],
                });
                self.place(initial, length, gravity, planes)?;
            }
            self.plane_count = planes.len();
        }
        let pieces = (dt / 0.005).ceil().clamp(1.0, 64.0) as usize;
        let h = dt / pieces as f64;
        for j in 1..=pieces {
            let mut pins = ends;
            if j < pieces {
                for (p, from) in pins.iter_mut().zip(start) {
                    p.position_m = from + (p.position_m - from) * (j as f64 / pieces as f64);
                }
            }
            let distance = span(pins[0].position_m, pins[1].position_m)?.0;
            if self.straight || distance >= length * (1.0 - 32.0 * f64::EPSILON) {
                self.place(pins, length, gravity, planes)?;
            } else {
                self.drift(pins, length / LINKS as f64, gravity, h, planes)?;
            }
        }
        Ok(())
    }

    /// Position-based integration. Gravity accelerates each free joint in
    /// m/s². Linear drag (4/s) damps swinging. This is a shape parameter,
    /// independent of the endpoint constraint and of the climbing rope law.
    fn drift(
        &mut self,
        [a, b]: [PointState; 2],
        link: f64,
        gravity: Vec3,
        h: f64,
        planes: &[Plane],
    ) -> Result<(), StepError> {
        let old = self.positions_m;
        let p = &mut self.positions_m;
        p[0] = a.position_m;
        p[LINKS] = b.position_m;
        self.velocities_m_s[0] = a.velocity_m_s;
        self.velocities_m_s[LINKS] = b.velocity_m_s;
        let decay = (-4.0 * h).exp();
        for i in 1..LINKS {
            self.velocities_m_s[i] = self.velocities_m_s[i] * decay + gravity * h;
            p[i] = old[i] + self.velocities_m_s[i] * h;
        }
        self.constrain(&old, link, planes)
    }

    fn constrain(
        &mut self,
        old: &[Vec3; LINKS + 1],
        link: f64,
        planes: &[Plane],
    ) -> Result<(), StepError> {
        let p = &mut self.positions_m;
        let v = &mut self.velocities_m_s;
        // In an acute corner projection onto plane B can undo contact
        // with A. Finish parallel to B, even on the last permitted sweep.
        // For t = nA - (nA·nB)nB, nA·t = |t|² and nB·t = 0. Store the
        // displacement that opens exactly one metre of clearance at A.
        let corner = match planes {
            [a, b] if a.normal.dot(b.normal) < 0.0 => {
                let tangent = a.normal - b.normal * a.normal.dot(b.normal);
                let scale = tangent.dot(tangent);
                (scale > 1e-14).then(|| (a, tangent * (1.0 / scale)))
            }
            _ => None,
        };
        // An end link moves only its free joint. Interior links split the
        // length error equally. Alternate sweep direction to reduce bias.
        let almost_straight = span(p[0], p[LINKS])?.0 > 0.95 * LINKS as f64 * link;
        let sweep_limit = if almost_straight { 2048 } else { 256 };
        for sweep in 0..sweep_limit {
            let mut max_error: f64 = 0.0;
            for j in 0..LINKS {
                let i = if sweep % 2 == 0 { j } else { LINKS - 1 - j };
                let (d, mut direction) = span(p[i], p[i + 1])?;
                if d == 0.0 {
                    direction = span(old[i], old[i + 1])?.1;
                }
                let share = if i == 0 || i + 1 == LINKS { 1.0 } else { 0.5 };
                let correction = direction * ((d - link) * share);
                // Project the relative axial speed directly. Dividing a small
                // residual position error by a tiny event interval would
                // give a spurious kick to a sling already at equilibrium.
                let speed = direction * ((v[i + 1] - v[i]).dot(direction) * share);
                max_error = max_error.max((d - link).abs());
                if i > 0 {
                    p[i] = p[i] + correction;
                    v[i] = v[i] + speed;
                }
                if i + 1 < LINKS {
                    p[i + 1] = p[i + 1] - correction;
                    v[i + 1] = v[i + 1] - speed;
                }
            }
            for (point, velocity) in p[1..LINKS].iter_mut().zip(&mut v[1..LINKS]) {
                for plane in planes {
                    let gap = plane.gap_m(*point).ok_or(StepError::NonFiniteMotion)?;
                    if gap < 0.0 {
                        max_error = max_error.max(-gap);
                        *point = plane
                            .closest_point(*point, gap)
                            .ok_or(StepError::NonFiniteMotion)?;
                    }
                    if gap <= 0.0 {
                        *velocity = *velocity - plane.normal * velocity.dot(plane.normal).min(0.0);
                    }
                }
                if let Some((a, correction)) = corner {
                    let gap = a.gap_m(*point).ok_or(StepError::NonFiniteMotion)?;
                    if gap < 0.0 {
                        *point = *point - correction * gap;
                        *velocity = *velocity - correction * velocity.dot(a.normal).min(0.0);
                    }
                }
            }
            // Stop once a whole sweep sees less than 10 ppm of one link.
            // Links close to full span converge slowly as the bend vanishes.
            if max_error <= 1e-5 * link {
                break;
            }
        }
        if v.iter().any(|v| !v.is_finite()) {
            return Err(StepError::NonFiniteMotion);
        }
        Ok(())
    }
}
