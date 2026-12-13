//! Frictionless, inelastic end-of-step constraints. First find the nearest
//! feasible positions in the mass-weighted metric. On that geometry, remove
//! only the velocity components forbidden by the touching constraints.
//! See the force balance and the projection equations in `docs/physics/coupled-constraints.tex`.

mod events;
pub use events::{ConstraintEvent, EventSource};

use super::sling::span;
use super::step::TrialBody;
use super::{BodyId, Plane, PlaneContact, PlaneId, SlingLoad, StepError, World};
use crate::vec3::Vec3;

#[derive(Clone, Copy)]
enum Boundary {
    Sling(BodyId, f64),
    Plane(PlaneId, Plane),
    Eye(BodyId, Vec3), // moving half-space, normal toward the last exterior strand
}

impl Boundary {
    fn pair_gap(self, a: Vec3, b: Vec3) -> Result<(f64, Vec3), StepError> {
        match self {
            Self::Sling(_, limit) => span(a, b).map(|(len, axis)| (limit - len, axis)),
            Self::Eye(_, normal) => Ok(((a - b).dot(normal), normal)),
            Self::Plane(..) => unreachable!(),
        }
    }
}

/// One unilateral constraint. Its unit normal points in the direction in
/// which the first body may move to open the gap. A sling applies the
/// opposite correction to its second body. A stationary wall takes no share.
#[derive(Clone)]
pub(super) struct Constraint {
    first: BodyId,
    boundary: Boundary,
    share: [f64; 2],
    reduced_kg: f64,
    gap_tol_m: f64,
    speed_scale_m_s: f64,
    // The correction owned by this row, accumulated only within this step.
    shift_m: Vec3,
    normal: Vec3,
    speed_change_m_s: f64,
    touching: bool,
    crossing: Option<f64>,
    support_change_m_s: Vec3,
    impulse_n_s: Vec3,
    magnitude_n_s: f64,
}

impl Constraint {
    fn new(world: &World, first: BodyId, boundary: Boundary) -> Self {
        let (other, geometry_scale) = match boundary {
            Boundary::Sling(other, length_m) => (Some(other), length_m),
            Boundary::Eye(other, _) => (Some(other), 0.0),
            Boundary::Plane(_, plane) => (None, plane.point_m.max_abs_component()),
        };
        let mass = |id: BodyId| {
            world.body(id).unwrap().mass_kg.unwrap_or(f64::INFINITY)
                + world.trial[id.slot].mass_change_kg
        };
        let ma = mass(first);
        let mb = other.map_or(f64::INFINITY, mass);
        // Scale the inverse masses by the smaller mass to avoid overflowing
        // their reciprocals. A prescribed point receives zero motion.
        let smaller = ma.min(mb);
        let (share, reduced_kg) = if smaller.is_finite() {
            let (a, b) = (smaller / ma, smaller / mb);
            ([a / (a + b), b / (a + b)], smaller / (a + b))
        } else {
            ([0.0, 0.0], 0.0)
        };
        let a = world.trial[first.slot].next.unwrap();
        let b = other.map_or(a, |id| world.trial[id.slot].next.unwrap());
        let scale = geometry_scale
            .max(a.position_m.max_abs_component())
            .max(b.position_m.max_abs_component());
        Self {
            first,
            boundary,
            share,
            reduced_kg,
            gap_tol_m: 32.0 * f64::EPSILON * scale,
            speed_scale_m_s: a
                .velocity_m_s
                .max_abs_component()
                .max(b.velocity_m_s.max_abs_component()),
            shift_m: Vec3::ZERO,
            normal: Vec3::ZERO,
            speed_change_m_s: 0.0,
            touching: false,
            crossing: None,
            support_change_m_s: Vec3::ZERO,
            impulse_n_s: Vec3::ZERO,
            magnitude_n_s: 0.0,
        }
    }

    /// Dykstra projection. Temporarily take back this row's previous
    /// displacement, then project onto its ball or half-space. This lets a
    /// neighbouring constraint reduce or completely undo an earlier correction.
    fn position(&mut self, trial: &mut [TrialBody]) -> Result<(), StepError> {
        let a = trial[self.first.slot].next.as_mut().unwrap();
        let free_a = a.position_m - self.shift_m * self.share[0];
        // A neighbouring constraint can move a point whose free prediction
        // was exactly at the origin. Include that displacement in the roundoff scale.
        self.gap_tol_m = self
            .gap_tol_m
            .max(32.0 * f64::EPSILON * free_a.max_abs_component());
        match self.boundary {
            Boundary::Plane(_, plane) => {
                let gap = plane.gap_m(free_a).ok_or(StepError::NonFiniteMotion)?;
                self.shift_m = plane.normal * (-gap).max(0.0);
                a.position_m = if gap < 0.0 {
                    plane
                        .closest_point(free_a, gap)
                        .ok_or(StepError::NonFiniteMotion)?
                } else {
                    free_a
                };
            }
            Boundary::Sling(at, _) | Boundary::Eye(at, _) => {
                let other = at.slot;
                let free_b = trial[other].next.unwrap().position_m + self.shift_m * self.share[1];
                let (gap, axis) = self.boundary.pair_gap(free_a, free_b)?;
                self.shift_m = axis * (-gap).max(0.0);
                let a = free_a + self.shift_m * self.share[0];
                let b = free_b - self.shift_m * self.share[1];
                if !a.is_finite() || !b.is_finite() {
                    return Err(StepError::NonFiniteMotion);
                }
                trial[self.first.slot].next.as_mut().unwrap().position_m = a;
                trial[other].next.as_mut().unwrap().position_m = b;
            }
        }
        Ok(())
    }

    /// Current signed gap (m) and unit normal toward the admissible region.
    fn gap_normal(&self, trial: &[TrialBody]) -> Result<(f64, Vec3), StepError> {
        let a = trial[self.first.slot].next.unwrap().position_m;
        match self.boundary {
            Boundary::Plane(_, p) => Ok((p.gap_m(a).ok_or(StepError::NonFiniteMotion)?, p.normal)),
            Boundary::Sling(at, _) | Boundary::Eye(at, _) => self
                .boundary
                .pair_gap(a, trial[at.slot].next.unwrap().position_m),
        }
    }

    /// A nonzero correction must act along the final normal at a touching boundary.
    fn position_satisfied(&mut self, trial: &[TrialBody]) -> Result<bool, StepError> {
        let (gap, normal) = self.gap_normal(trial)?;
        self.normal = normal;
        self.touching = gap <= self.gap_tol_m || self.shift_m != Vec3::ZERO;
        let along = self.shift_m.dot(normal).max(0.0);
        Ok(gap >= -self.gap_tol_m
            && (self.shift_m == Vec3::ZERO
                || (gap <= self.gap_tol_m
                    && (self.shift_m - normal * along).max_abs_component() <= self.gap_tol_m)))
    }

    fn second(&self) -> Option<usize> {
        match self.boundary {
            Boundary::Sling(at, _) | Boundary::Eye(at, _) => Some(at.slot),
            Boundary::Plane(..) => None,
        }
    }

    fn opening_speed(&self, trial: &[TrialBody]) -> Result<f64, StepError> {
        let a = trial[self.first.slot].next.unwrap().velocity_m_s;
        let b = self
            .second()
            .map_or(Vec3::ZERO, |i| trial[i].next.unwrap().velocity_m_s);
        let speed = (a - b).dot(self.normal);
        speed
            .is_finite()
            .then_some(speed)
            .ok_or(StepError::NonFiniteMotion)
    }

    /// Projected Gauss–Seidel on the fixed contact normals. J = reduced mass
    /// times the accumulated opening speed correction. Clamp the *total* J
    /// at zero, so a later visit can give back an unnecessary impulse.
    fn velocity(&mut self, trial: &mut [TrialBody]) -> Result<(), StepError> {
        if !self.touching || self.share == [0.0, 0.0] {
            return Ok(());
        }
        let speed = self.opening_speed(trial)?;
        let next = (self.speed_change_m_s - speed).max(0.0);
        self.speed_scale_m_s = self.speed_scale_m_s.max(speed.abs());
        self.set_speed_change(next, trial)
    }

    fn set_speed_change(&mut self, next: f64, trial: &mut [TrialBody]) -> Result<(), StepError> {
        let change = next - self.speed_change_m_s;
        self.speed_change_m_s = next;
        self.speed_scale_m_s = self.speed_scale_m_s.max(next);
        for (i, share) in self.ends() {
            let state = trial[i].next.as_mut().unwrap();
            state.velocity_m_s = state.velocity_m_s + self.normal * (share * change);
            if !state.velocity_m_s.is_finite() {
                return Err(StepError::NonFiniteMotion);
            }
        }
        Ok(())
    }

    /// Signed share of the other row's correction in this pair's relative
    /// motion. Project it onto this row's normal in the coupled solve.
    fn coupling(&self, other: &Self) -> f64 {
        let mut relative = 0.0;
        for (i, share) in other.ends() {
            if self.first.slot == i {
                relative += share;
            }
            if self.second() == Some(i) {
                relative -= share;
            }
        }
        relative
    }

    /// Solve the two-contact complementarity equations exactly on the
    /// current normals. x and y are opening displacements (m) or changes
    /// in opening speed (m/s). Active constraints close their gap or stop
    /// closing motion. A separating row receives zero correction.
    fn project_pair(
        &mut self,
        b: &mut Self,
        trial: &mut [TrialBody],
        velocity: bool,
    ) -> Result<(), StepError> {
        if velocity && (!self.touching || !b.touching) {
            return Ok(());
        }
        let (wa, wb) = (self.coupling(b), b.coupling(self));
        if wa == 0.0 || wb == 0.0 {
            return Ok(());
        }
        // For position, linearize the two gaps on the current normals and
        // remove their old vector corrections. Recheck the actual curved
        // sling after the block projection on every sweep.
        let (gap_a, na) = self.gap_normal(trial)?;
        let (gap_b, nb) = b.gap_normal(trial)?;
        let (ab, ba) = (wa * na.dot(nb), wb * na.dot(nb));
        let (free_a, free_b) = if velocity {
            (
                self.opening_speed(trial)? - self.speed_change_m_s - ab * b.speed_change_m_s,
                b.opening_speed(trial)? - b.speed_change_m_s - ba * self.speed_change_m_s,
            )
        } else {
            (
                gap_a - na.dot(self.shift_m + b.shift_m * wa),
                gap_b - nb.dot(b.shift_m + self.shift_m * wb),
            )
        };
        let x = (-free_a).max(0.0);
        let y = (-free_b).max(0.0);
        let (x, y) = if free_b + ba * x >= 0.0 {
            (x, 0.0)
        } else if free_a + ab * y >= 0.0 {
            (0.0, y)
        } else {
            let det = 1.0 - ab * ba;
            if det <= f64::EPSILON {
                return Ok(());
            } // dependent normals
            (
                ((ab * free_b - free_a) / det).max(0.0),
                ((ba * free_a - free_b) / det).max(0.0),
            )
        };
        if velocity {
            self.set_speed_change(x, trial)?;
            b.set_speed_change(y, trial)
        } else {
            for (row, next) in [(self, na * x), (b, nb * y)] {
                let change = next - row.shift_m;
                for (i, share) in row.ends() {
                    let state = trial[i].next.as_mut().unwrap();
                    state.position_m = state.position_m + change * share;
                }
                row.shift_m = next;
            }
            Ok(())
        }
    }

    fn ends(&self) -> impl Iterator<Item = (usize, f64)> {
        std::iter::once((self.first.slot, self.share[0]))
            .chain(self.second().map(|i| (i, -self.share[1])))
    }

    fn velocity_satisfied(&mut self, trial: &[TrialBody]) -> Result<bool, StepError> {
        if !self.touching {
            return Ok(true);
        }
        let speed = self.opening_speed(trial)?;
        let tol = 32.0 * f64::EPSILON * self.speed_scale_m_s;
        Ok(speed >= -tol && (self.speed_change_m_s == 0.0 || speed <= tol))
    }
}

impl World {
    fn build_constraints(&mut self) {
        self.constraints.clear();
        for sling in &self.slings {
            let [a, b] = sling.ends;
            let limit = Boundary::Sling(b.body, sling.max_length_m);
            let row = Constraint::new(self, a.body, limit);
            self.constraints.push(row);
        }
        for seat in &self.seats {
            if seat.hit.kind != super::RopeEndKind::Bare {
                let row = Constraint::new(
                    self,
                    seat.tip.body,
                    Boundary::Eye(seat.guide.body, seat.normal),
                );
                self.constraints.push(row);
            }
        }
        for (slot, entry) in self.slots.iter().enumerate() {
            if entry.body.as_ref().and_then(|b| b.mass_kg).is_none() {
                continue;
            }
            let id = BodyId {
                slot,
                generation: entry.generation,
            };
            for (i, &plane) in self.planes.iter().enumerate() {
                let surface = Boundary::Plane(PlaneId(i), plane);
                let row = Constraint::new(self, id, surface);
                self.constraints.push(row);
            }
        }
    }

    fn finish_constraints(&mut self, dt_s: f64) -> Result<(), StepError> {
        // Only the final multipliers are physical impulses. Fixed sling ends
        // receive the opposite pull even though their motion was prescribed.
        self.trial_contacts.clear();
        // Sling rows precede all plane contacts, in sling registration order.
        for (i, row) in self.constraints.iter().enumerate() {
            let j = row.magnitude_n_s;
            if !j.is_finite() || (row.second().is_some() && !(j / dt_s).is_finite()) {
                return Err(StepError::NonFiniteLoad);
            }
            let impulse = row.impulse_n_s;
            for (i, pull) in std::iter::once((row.first.slot, impulse))
                .chain(row.second().map(|i| (i, -impulse)))
            {
                let total = self.trial[i].constraint_impulse_n_s + pull;
                if !total.is_finite() {
                    return Err(StepError::NonFiniteLoad);
                }
                self.trial[i].constraint_impulse_n_s = total;
            }
            match row.boundary {
                Boundary::Sling(..) => {
                    self.slings[i].trial_load = SlingLoad {
                        impulse_on_a_n_s: impulse,
                        mean_tension_n: j / dt_s,
                    }
                }
                Boundary::Plane(plane, _) if j > 0.0 => self.trial_contacts.push(PlaneContact {
                    body: row.first,
                    plane,
                    impulse_on_body_n_s: impulse,
                }),
                _ => {}
            }
        }
        Ok(())
    }

    /// Each sweep changes only trial data. Test the residuals on the same
    /// resulting state. Infeasible or slowly converging steps can be retried.
    fn iterate_constraints(
        &mut self,
        project: fn(&mut Constraint, &mut [TrialBody]) -> Result<(), StepError>,
        satisfied: fn(&mut Constraint, &[TrialBody]) -> Result<bool, StepError>,
        velocity: bool,
    ) -> Result<(), StepError> {
        const MAX_SWEEPS: usize = 128;
        'sweep: for sweep in 1..=MAX_SWEEPS {
            for row in &mut self.constraints {
                project(row, &mut self.trial)?;
            }
            // A harness or eye sliding into the foot of a steep overhang
            // can exhaust the sweep budget. After the cheap single-plane
            // passes, solve both normals together with the existing pair
            // projection. Plane rows are last, grouped by moving body.
            if sweep >= 4
                && self.planes.len() == 2
                && self.planes[0].normal.dot(self.planes[1].normal) < 0.0
            {
                for rows in self.constraints.rchunks_exact_mut(2) {
                    let [a, b] = rows else { unreachable!() };
                    if !matches!(a.boundary, Boundary::Plane(..)) {
                        break;
                    }
                    if !velocity && a.shift_m == Vec3::ZERO && b.shift_m == Vec3::ZERO {
                        continue;
                    }
                    // Both gaps use the same point after subtracting both
                    // support corrections. Even at the coordinate origin,
                    // roundoff in the floor correction affects the wall.
                    if !velocity {
                        let tolerance = a.gap_tol_m.max(b.gap_tol_m);
                        a.gap_tol_m = tolerance;
                        b.gap_tol_m = tolerance;
                    }
                    a.project_pair(b, &mut self.trial, velocity)?;
                }
            }
            if !self.seats.is_empty() {
                // A light eye trapped between a heavy harness and a taut
                // sling can otherwise require thousands of individual sweeps.
                for i in 0..self.constraints.len() {
                    if !matches!(self.constraints[i].boundary, Boundary::Eye(..)) {
                        continue;
                    }
                    let (left, right) = self.constraints.split_at_mut(i);
                    let (seat, rest) = right.split_first_mut().unwrap();
                    for row in left.iter_mut().chain(rest) {
                        seat.project_pair(row, &mut self.trial, velocity)?;
                    }
                }
            }
            for row in &mut self.constraints {
                if !satisfied(row, &self.trial)? {
                    if sweep == MAX_SWEEPS {
                        return Err(match row.boundary {
                            Boundary::Sling(..) => StepError::UnresolvedSlingConstraint,
                            Boundary::Plane(..) => StepError::UnresolvedPlaneContact,
                            Boundary::Eye(..) => StepError::UnresolvedRopePassage,
                        });
                    }
                    continue 'sweep;
                }
            }
            break;
        }
        Ok(())
    }
}
