//! Locate new contacts on the straight drift of velocity-first Euler. The
//! smooth-force kick occurs once per external step. An impulse changes the
//! remaining drift immediately. See `docs/physics/constraint-events.tex`.

use super::{Boundary, Constraint, TrialBody, Vec3, World};
use crate::world::sling::span;
use crate::world::{Attachment, BodyId, PlaneId, RopeEndKind, SlingId, StepError};

/// Boundary reached during a positive-duration world step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventSource {
    Sling(SlingId),
    Plane { body: BodyId, plane: PlaneId },
}

/// One new load-bearing contact. Sustained reactions appear in the step's
/// sling and plane loads. Several events can have the same offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConstraintEvent {
    pub source: EventSource,
    /// Seconds from the start of this step, including a possible initial impact.
    pub offset_s: f64,
    /// Impulse in N·s on the first sling attachment or on the body at the plane.
    pub impulse_n_s: Vec3,
}

impl Constraint {
    /// Fraction of the remaining drift at which an open gap closes. A plane
    /// gap is affine. A sling exits the sphere of allowed relative positions
    /// at the *outgoing* root of |r + f d|² = L².
    fn crossing_fraction(&self, trial: &[TrialBody]) -> Result<Option<f64>, StepError> {
        let a = &trial[self.first.slot];
        let end = a.next.unwrap().position_m;
        let f = match self.boundary {
            Boundary::Plane(..) | Boundary::Eye(..) => {
                let (start, end) = match self.boundary {
                    Boundary::Eye(at, n) => {
                        let b = &trial[at.slot];
                        (
                            (a.start_m - b.start_m).dot(n),
                            (end - b.next.unwrap().position_m).dot(n),
                        )
                    }
                    Boundary::Plane(_, p) => p
                        .gap_m(a.start_m)
                        .zip(p.gap_m(end))
                        .ok_or(StepError::NonFiniteMotion)?,
                    _ => unreachable!(),
                };
                if start <= self.gap_tol_m || end > self.gap_tol_m || start <= end {
                    return Ok(None);
                }
                let scale = start.max(end.abs());
                (start / scale) / (start / scale - end / scale)
            }
            Boundary::Sling(other, limit) => {
                let b = &trial[other.slot];
                let r = b.start_m - a.start_m;
                let s = b.next.unwrap().position_m - end;
                if !r.is_finite() || !s.is_finite() {
                    return Err(StepError::NonFiniteMotion);
                }
                if s.length_and_direction().0 < limit - self.gap_tol_m {
                    return Ok(None);
                }
                let (travel, axis) = span(r, s)?;
                if travel == 0.0 {
                    return Ok(None);
                }
                // Measure distance along the unit chord in units of the sling
                // length scale. Even a very long drift keeps the radius resolvable.
                let scale = limit.max(r.max_abs_component());
                let (r, l) = (r / scale, limit / scale);
                let b = r.dot(axis);
                // A taut sling drifting tangentially stays active. It can,
                // however, go slack and catch again across the opposite side.
                let closest = r + axis * (-b).clamp(0.0, travel / scale);
                if closest.length_and_direction().0 >= l - self.gap_tol_m / scale {
                    return Ok(None);
                }
                let radius = r.length_and_direction().0;
                let c = (radius - l) * (radius + l);
                let root = (b * b - c).max(0.0).sqrt();
                // Rationalize the outgoing root to retain short gaps.
                let distance = if b >= 0.0 { -c / (b + root) } else { root - b };
                (scale * distance) / travel
            }
        };
        if !f.is_finite() {
            return Err(StepError::UnresolvedConstraintEvent);
        }
        Ok(Some(f.clamp(0.0, 1.0)))
    }
}

impl World {
    /// Project the newly seated endpoint, taut slings and touching planes
    /// together at the event, using the masses after the final parcel remap.
    /// No time elapses. Add these impulses to the completed interval's loads.
    pub(in crate::world) fn resolve_arrival_contacts(&mut self, h: f64) -> Result<(), StepError> {
        for (t, slot) in self.trial.iter_mut().zip(&self.slots) {
            if let Some(b) = &slot.body {
                t.next = Some(b.centre);
                t.mass_change_kg = 0.0;
                t.constraint_impulse_n_s = b.constraint_impulse_n_s;
            }
        }
        self.build_constraints();
        // Two prescribed endpoints can arrive together with a closing end
        // velocity. Their drivers determine the next chord. No impact can
        // change either velocity here; the next drift checks admissibility.
        self.constraints
            .retain(|c| !matches!(c.boundary, Boundary::Eye(..)) || c.share != [0.0, 0.0]);
        self.resolve_at(h, 0.0, 1.0)?;
        self.finish_constraints(h)?;
        self.accept_bodies(true);
        for s in &mut self.slings {
            s.load.impulse_on_a_n_s = s.load.impulse_on_a_n_s + s.trial_load.impulse_on_a_n_s;
            s.load.mean_tension_n += s.trial_load.mean_tension_n;
        }
        for c in &self.trial_contacts {
            if let Some(old) = self
                .contacts
                .iter_mut()
                .find(|old| old.body == c.body && old.plane == c.plane)
            {
                old.impulse_on_body_n_s = old.impulse_on_body_n_s + c.impulse_on_body_n_s;
            } else {
                self.contacts.push(*c);
            }
        }
        Ok(())
    }

    /// Chronological new impacts from the last accepted positive step. A
    /// rejected trial or a zero-duration load sample preserves this slice.
    pub fn constraint_events(&self) -> &[ConstraintEvent] {
        &self.events
    }

    /// At the start only the velocities need correction. Later solves also
    /// repair the event geometry and the drift of already-taut curved paths.
    fn resolve_at(&mut self, time: f64, part_s: f64, fraction: f64) -> Result<(), StepError> {
        for row in &mut self.constraints {
            // A sustained reaction already displaced the prediction by Δv Δt.
            // Start Dykstra with that correction so a resting joint stays seated.
            row.shift_m = row.support_change_m_s * part_s;
            row.support_change_m_s = Vec3::ZERO;
            row.speed_change_m_s = 0.0;
        }
        if time == 0.0 {
            for row in &mut self.constraints {
                row.position_satisfied(&self.trial)?;
                // Distinguish an incoming initial velocity from a static
                // support load introduced by this step's smooth-force kick.
                let before = |i: usize| {
                    let body = self.slots[i].body.as_ref().unwrap();
                    if body.mass_kg.is_some() {
                        body.centre.velocity_m_s
                    } else {
                        self.trial[i].next.unwrap().velocity_m_s
                    }
                };
                let relative = before(row.first.slot) - row.second().map_or(Vec3::ZERO, before);
                if row.touching
                    && relative.dot(row.normal) < -32.0 * f64::EPSILON * row.speed_scale_m_s
                {
                    row.crossing = Some(0.0);
                }
            }
        } else {
            self.iterate_constraints(Constraint::position, Constraint::position_satisfied, false)?;
        }
        self.iterate_constraints(Constraint::velocity, Constraint::velocity_satisfied, true)?;
        for (i, row) in self.constraints.iter_mut().enumerate() {
            if time == 0.0 && row.crossing.is_none() {
                row.support_change_m_s = row.normal * row.speed_change_m_s;
            }
            let j = row.reduced_kg * row.speed_change_m_s;
            let impulse = row.normal * j;
            row.impulse_n_s = row.impulse_n_s + impulse;
            row.magnitude_n_s += j;
            if !row.impulse_n_s.is_finite() || !row.magnitude_n_s.is_finite() {
                return Err(StepError::NonFiniteLoad);
            }
            if j > 0.0
                && row
                    .crossing
                    .is_some_and(|f| (f - fraction).abs() <= 32.0 * f64::EPSILON)
            {
                let source = match row.boundary {
                    Boundary::Eye(..) => continue, // arrival is already in rope_end_events
                    Boundary::Sling(..) => EventSource::Sling(SlingId(i)),
                    Boundary::Plane(plane, _) => EventSource::Plane {
                        body: row.first,
                        plane,
                    },
                };
                self.trial_events.push(ConstraintEvent {
                    source,
                    offset_s: time,
                    impulse_n_s: impulse,
                });
            }
        }
        Ok(())
    }

    pub(in crate::world) fn advance_constraints(
        &mut self,
        h: f64,
        gravity: Vec3,
    ) -> Result<Option<crate::world::rope_end::EndSeat>, StepError> {
        self.trial_events.clear();
        if self.planes.is_empty() && self.slings.is_empty() && self.seats.is_empty() {
            return self.prepare_ropes(h, 1.0).map(|()| None);
        }
        for (slot, trial) in self.slots.iter().zip(&mut self.trial) {
            let Some(state) = trial.next.as_mut() else {
                continue;
            };
            if slot.body.as_ref().unwrap().mass_kg.is_none() {
                // The driver supplies endpoints, so use their chord for
                // interior position and speed. Restore its exact end state.
                trial.support_end = Some(*state);
                state.velocity_m_s = (state.position_m - trial.start_m) / h;
                if !state.velocity_m_s.is_finite() {
                    return Err(StepError::NonFiniteMotion);
                }
            }
            state.position_m = trial.start_m;
        }
        self.build_constraints();
        self.resolve_at(0.0, 0.0, 0.0)?;
        // Prescribed chord speeds, rope loads and other active constraints
        // all enter the direction decision for a bare tip grazing at rest.
        for &s in &self.seats {
            let v = |at: Attachment| self.trial[at.body.slot].next.unwrap().velocity_m_s;
            if s.hit.kind == RopeEndKind::Bare && (v(s.tip) - v(s.guide)).dot(s.normal) < 0.0 {
                return Ok(Some(s));
            }
        }
        let mut elapsed = 0.0;
        for _ in 0..128 {
            let remaining = h - elapsed;
            for trial in &mut self.trial {
                let Some(state) = trial.next.as_mut() else {
                    continue;
                };
                state.position_m = trial.support_end.map_or_else(
                    || trial.start_m + state.velocity_m_s * remaining,
                    |p| p.position_m,
                );
                if !state.position_m.is_finite() {
                    return Err(StepError::NonFiniteMotion);
                }
            }
            let mut first: f64 = 1.0;
            for row in &mut self.constraints {
                row.crossing = row.crossing_fraction(&self.trial)?;
                first = first.min(row.crossing.unwrap_or(1.0));
            }
            let end_time = if first == 1.0 {
                h
            } else {
                elapsed + first * remaining
            };
            if end_time <= elapsed {
                return Err(StepError::UnresolvedConstraintEvent);
            }
            for trial in &mut self.trial {
                let Some(state) = trial.next.as_mut() else {
                    continue;
                };
                if end_time < h {
                    state.position_m = trial.start_m + (state.position_m - trial.start_m) * first;
                } else if let Some(target) = trial.support_end {
                    *state = target;
                }
            }
            let interval = end_time - elapsed;
            self.resolve_at(end_time, interval, first)?;
            self.prepare_ropes(interval, end_time / h)?;
            for sling in &mut self.slings {
                let shape = &mut sling.trial_shape;
                if elapsed == 0.0 {
                    shape.clone_from(&sling.shape);
                }
                let ends = sling.ends.map(|at| self.trial[at.body.slot].next.unwrap());
                shape.advance(ends, sling.max_length_m, gravity, interval, &self.planes)?;
            }
            if end_time == h {
                return self.finish_constraints(h).map(|()| None);
            }
            for trial in &mut self.trial {
                if let Some(state) = trial.next {
                    trial.start_m = state.position_m;
                }
            }
            elapsed = end_time;
        }
        Err(StepError::UnresolvedConstraintEvent)
    }
}
