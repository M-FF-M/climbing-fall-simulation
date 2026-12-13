//! Advance 3D point bodies under smooth forces, then enforce sling lengths
//! and plane contact. Commit motion, material histories and impulses together.
//! See the two-mass example in `docs/physics/world-step.tex`.

use super::adaptive::MeshState;
use super::terminal_interval::TerminalLeg;
use super::{Attachment, Body, ForcedMerge, PointState, Slot, World};
use crate::vec3::Vec3;

/// A rejected substep preserves all body states and previously reported loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepError {
    /// The chosen rope piece, cut coordinate or resulting nodal mass is invalid.
    InvalidRopeSplit,
    /// Missing pair, protected interior node or an unrepresentable merged state.
    InvalidRopeMerge,
    /// One representative strain cannot describe a splice between different laws.
    IncompatibleRopeMaterial,
    /// A trial needs more than 1,024 children of one piece to meet its length
    /// bounds. Inspect the time step and short-node stability on this strand.
    ExcessiveRopeSubdivision { rope: super::RopeId, piece: usize },
    /// A guide would empty a mesh piece or its material flux is unrepresentable.
    UnresolvedRopePassage,
    /// Duration must be finite and nonnegative.
    InvalidDuration,
    /// The gravity vector, a force or a running force sum was nonfinite.
    NonFiniteLoad,
    /// A connection refers to an endpoint that is no longer in this world.
    MissingAttachment(Attachment),
    /// Updating velocity or position exceeded the representable range.
    NonFiniteMotion,
    /// Coincident ends supply no tangent for compression, bending or damping.
    UndefinedRopeAxis,
    /// Successive tangents reverse exactly at an elastic bending joint.
    FoldedRopeJoint,
    /// The bounded constraint solve could not satisfy a sling.
    UnresolvedSlingConstraint,
    /// The bounded constraint solve could not satisfy a plane contact.
    UnresolvedPlaneContact,
    /// A prescribed endpoint must be a fixed support with a finite target
    /// state at the end of a positive-duration step.
    InvalidSupportMotion,
    /// A step requires too many distinct impact times or cannot advance the event clock.
    UnresolvedConstraintEvent,
    /// A protected piece requires more time refinement than this call can resolve.
    UnresolvedRopeStability,
}

#[derive(Clone, Default)]
pub(super) struct TrialBody {
    pub(super) mass_change_kg: f64,
    pub(super) incoming_relative_momentum: Vec3,
    pub(super) force_n: Vec3,
    pub(super) next: Option<PointState>,
    pub(super) start_m: Vec3,
    pub(super) support_end: Option<PointState>,
    pub(super) constraint_impulse_n_s: Vec3,
}

/// Starting geometry, force sums and prescribed support targets for one substep.
/// Several connections may add forces to the same attachment. All reads
/// still see the initial positions and velocities, including after an addition.
pub struct StepForces<'a> {
    slots: &'a [Slot],
    trial: &'a mut [TrialBody],
    dt_s: f64,
}

impl StepForces<'_> {
    /// Supply the end-of-step position (m) and velocity (m/s) of a driven
    /// support. Forces still use the common starting state. The accepted
    /// target enters the geometry constraints and material history update.
    /// During a hold, prescribe zero velocity. A rejected step discards the target.
    pub fn prescribe_support(&mut self, at: Attachment, end: PointState) -> Result<(), StepError> {
        if self.body(at)?.mass_kg.is_some()
            || self.dt_s == 0.0
            || !end.position_m.is_finite()
            || !end.velocity_m_s.is_finite()
        {
            return Err(StepError::InvalidSupportMotion);
        }
        self.trial[at.body.slot].next = Some(end);
        Ok(())
    }

    /// Position (m) and velocity (m/s) used by a connection to evaluate its load.
    pub fn state(&self, point: Attachment) -> Result<PointState, StepError> {
        Ok(self.body(point)?.centre)
    }

    pub(super) fn body(&self, point: Attachment) -> Result<&Body, StepError> {
        point
            .body
            .lookup(self.slots)
            .ok_or(StepError::MissingAttachment(point))
    }

    fn sum_with(&self, point: Attachment, force_n: Vec3) -> Result<Vec3, StepError> {
        point
            .body
            .lookup(self.slots)
            .ok_or(StepError::MissingAttachment(point))?;
        let sum = self.trial[point.body.slot].force_n + force_n;
        if !sum.is_finite() {
            return Err(StepError::NonFiniteLoad);
        }
        Ok(sum)
    }

    /// Add the force in newtons exerted **on** one endpoint by an external load.
    pub fn add_force(&mut self, point: Attachment, force_n: Vec3) -> Result<(), StepError> {
        self.trial[point.body.slot].force_n = self.sum_with(point, force_n)?;
        Ok(())
    }

    /// Apply an internal force F to A and −F to B, in newtons. Check both
    /// endpoint sums before writing either one. Two ends on the same point
    /// cancel exactly, preserving any other load already on that body.
    pub fn add_force_pair(
        &mut self,
        a: Attachment,
        b: Attachment,
        force_on_a_n: Vec3,
    ) -> Result<(), StepError> {
        if a == b {
            self.state(a)?;
            if !force_on_a_n.is_finite() {
                return Err(StepError::NonFiniteLoad);
            }
            return Ok(());
        }
        let on_a = self.sum_with(a, force_on_a_n)?;
        let on_b = self.sum_with(b, -force_on_a_n)?;
        self.trial[a.body.slot].force_n = on_a;
        self.trial[b.body.slot].force_n = on_b;
        Ok(())
    }
}

impl Body {
    /// Force in N balancing the smooth loads on a prescribed support.
    /// It balances the smooth load [`Body::applied_force_n`]. Over an accepted
    /// step h, the support also supplies −[`Body::constraint_impulse_n_s`]/h on average.
    /// A moving body has no prescribed support reaction.
    pub fn support_reaction_n(&self) -> Option<Vec3> {
        self.mass_kg.is_none().then_some(-self.applied_force_n)
    }
}

impl World {
    /// Actual terminal arrivals in the last accepted positive step, timed
    /// from its start. The next interval uses the updated route.
    pub fn rope_end_events(&self) -> &[super::RopeEndArrival] {
        &self.end_events
    }

    fn step_in_intervals(
        &mut self,
        h: f64,
        gravity: Vec3,
        assemble: impl FnOnce(&mut StepForces<'_>) -> Result<(), StepError>,
        reports: &mut Vec<ForcedMerge>,
        mut intermediate: impl FnMut(&World),
    ) -> Result<(), StepError> {
        // Evaluate the caller once. Hold its force in N and interpolate each
        // prescribed support along its chord to the original target.
        let mut inputs = vec![TrialBody::default(); self.slots.len()];
        for (input, slot) in inputs.iter_mut().zip(&self.slots) {
            if let Some(b) = &slot.body {
                input.start_m = b.centre.position_m;
            }
        }
        assemble(&mut StepForces {
            slots: &self.slots,
            trial: &mut inputs,
            dt_s: h,
        })?;
        let mut elapsed = 0.0;
        // A release can retire old mesh nodes before a split reuses their
        // slots. External loads and accumulated impulses belong to body IDs.
        let input_generations: Vec<_> = self.slots.iter().map(|s| s.generation).collect();
        let mut generations = input_generations.clone();
        let mut mesh_impulses = Vec::new();
        let mut impulses = vec![Vec3::ZERO; inputs.len()];
        let mut first_forces = vec![Vec3::ZERO; inputs.len()];
        let mut impacts = Vec::new();
        let mut contacts: Vec<super::PlaneContact> = Vec::new();
        let mut sling_loads = vec![(Vec3::ZERO, 0.0); self.slings.len()];
        self.end_events.clear();
        self.step_intervals_s.clear();
        // Fix these boundaries for the whole call. An arrival or stability
        // check can still cut an interval shorter. Complete the time left
        // to its boundary before moving on to the next equal subdivision.
        let parts = self.split_subdivisions(h)?;
        let mut next = 1;
        loop {
            let boundary = h * (next as f64 / parts as f64);
            let remaining = boundary - elapsed;
            let input = |at: Attachment| {
                if input_generations.get(at.body.slot) != Some(&at.body.generation) {
                    return (Vec3::ZERO, Vec3::ZERO);
                }
                let t = &inputs[at.body.slot];
                (
                    t.force_n,
                    t.next
                        .map_or(Vec3::ZERO, |b| (b.position_m - t.start_m) / h),
                )
            };
            let (part, mut hits, legs) = self.resolved_interval(
                remaining,
                elapsed,
                gravity,
                input,
                &mut mesh_impulses,
                reports,
            )?;
            let end = if part == remaining {
                boundary
            } else {
                elapsed + part
            };
            if end <= elapsed || end > boundary {
                return Err(StepError::UnresolvedConstraintEvent);
            }
            let mut arrivals = Vec::new();
            for hit in &hits {
                let (p, i) = (hit.path.0, hit.guide_index);
                let side = usize::from(hit.end == super::PathEnd::Finish);
                let held = !hit.clears_guide;
                let strand = self
                    .strand_sample(hit.path, i)
                    .ok_or(StepError::NonFiniteLoad)?
                    .strands[side];
                let id = self.rope_paths[p].spans[i + side];
                if held && strand.outward == Vec3::ZERO {
                    return Err(StepError::UndefinedRopeAxis);
                }
                let heat = self
                    .interval_passage(p, i, part, &legs)?
                    .end
                    .friction_loss_j;
                arrivals.push((id, held.then_some(strand.outward), heat));
                self.ropes[id.0].draining = true;
            }
            let crossing = self.step_interval(part, gravity, false, &legs, |f| {
                for (i, (t, input)) in f.trial.iter_mut().zip(&inputs).enumerate() {
                    if f.slots[i].generation != input_generations[i] {
                        continue;
                    }
                    t.force_n = t.force_n + input.force_n;
                    if !t.force_n.is_finite() {
                        return Err(StepError::NonFiniteLoad);
                    }
                    if let Some(target) = input.next {
                        let chord = target.position_m - input.start_m;
                        t.next = Some(if end == h {
                            target
                        } else {
                            PointState {
                                position_m: input.start_m + chord * (end / h),
                                velocity_m_s: chord / h,
                            }
                        });
                    }
                }
                Ok(())
            })?;
            if let Some(seat) = crossing {
                // Initial contact velocities put this grazing bare tip through
                // the eye. Retry the unspent interval with the clip removed.
                for (id, ..) in arrivals {
                    self.ropes[id.0].draining = false;
                }
                let points = [seat.tip, seat.guide];
                let previous = points.map(|at| self.body(at.body).unwrap().constraint_impulse_n_s);
                let mut hit = seat.hit;
                hit.guide_index = seat.index(&self.rope_paths[hit.path.0]);
                hit.offset_s = elapsed;
                hit.clears_guide = true;
                self.seats.retain(|s| *s != seat);
                self.apply_end_arrival(hit, None)?;
                for (at, old) in points.into_iter().zip(previous) {
                    let change = self.body(at.body).unwrap().constraint_impulse_n_s - old;
                    impulses[at.body.slot] = impulses[at.body.slot] + change;
                }
                self.end_events.push(hit);
                self.split_oversized_pieces(
                    self.split_candidates(MeshState::Accepted),
                    remaining,
                    &mut mesh_impulses,
                )?;
                continue;
            }
            // Removing a higher-index guide first preserves the indices of
            // other simultaneous arrivals on the same path.
            for (hit, (_, normal, heat)) in hits.iter().zip(arrivals).rev() {
                self.rope_paths[hit.path.0].passage[hit.guide_index].friction_loss_j = heat;
                self.apply_end_arrival(*hit, normal)?;
            }
            if hits.iter().any(|e| e.kind != super::RopeEndKind::Bare) {
                self.resolve_arrival_contacts(part)?;
            }
            for hit in &mut hits {
                hit.offset_s = end;
            }
            self.end_events.extend_from_slice(&hits);
            self.split_oversized_pieces(
                self.split_candidates(MeshState::Accepted),
                part,
                &mut mesh_impulses,
            )?;
            impulses.resize(self.slots.len(), Vec3::ZERO);
            first_forces.resize(self.slots.len(), Vec3::ZERO);
            generations.resize(self.slots.len(), 0);
            for (i, slot) in self.slots.iter().enumerate() {
                if let Some(b) = &slot.body {
                    if generations[i] != slot.generation {
                        impulses[i] = Vec3::ZERO;
                        first_forces[i] = Vec3::ZERO;
                        generations[i] = slot.generation;
                    }
                    impulses[i] = impulses[i] + b.constraint_impulse_n_s;
                    if !impulses[i].is_finite() {
                        return Err(StepError::NonFiniteLoad);
                    }
                    if elapsed == 0.0 {
                        first_forces[i] = b.applied_force_n;
                    }
                }
            }
            impacts.extend(self.events.iter().map(|e| super::ConstraintEvent {
                offset_s: elapsed + e.offset_s,
                ..*e
            }));
            for c in &self.contacts {
                if let Some(old) = contacts
                    .iter_mut()
                    .find(|old| old.body == c.body && old.plane == c.plane)
                {
                    old.impulse_on_body_n_s = old.impulse_on_body_n_s + c.impulse_on_body_n_s;
                    if !old.impulse_on_body_n_s.is_finite() {
                        return Err(StepError::NonFiniteLoad);
                    }
                } else {
                    contacts.push(*c);
                }
            }
            for (sum, s) in sling_loads.iter_mut().zip(&self.slings) {
                sum.0 = sum.0 + s.load.impulse_on_a_n_s;
                sum.1 += s.load.mean_tension_n * (part / h);
                if !sum.0.is_finite() || !sum.1.is_finite() {
                    return Err(StepError::NonFiniteLoad);
                }
            }
            if !hits.is_empty() {
                self.step_interval(0.0, gravity, false, &[], |_| Ok(()))?;
            }
            self.step_intervals_s.push(part);
            if end == h {
                break;
            }
            if end == boundary {
                next += 1;
            }
            intermediate(self);
            elapsed = end;
        }
        self.events = impacts;
        self.contacts = contacts;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if let Some(b) = &mut slot.body {
                b.constraint_impulse_n_s = impulses[i];
                b.applied_force_n = first_forces[i];
            }
        }
        for (s, (impulse, mean)) in self.slings.iter_mut().zip(sling_loads) {
            s.load = super::SlingLoad {
                impulse_on_a_n_s: impulse,
                mean_tension_n: mean,
            };
        }
        self.add_mesh_impulses(mesh_impulses)
    }

    /// Durations (s) of all accepted force kicks in the last positive call.
    /// Includes end events, short-piece and post-split refinement. Zero-time
    /// observations and failed calls preserve the previous record.
    pub fn last_step_intervals_s(&self) -> &[f64] {
        &self.step_intervals_s
    }

    /// Advance by `dt_s` seconds, using uniform gravity in m/s². Use zero
    /// gravity to isolate internal forces. Registered ropes apply material, bending and damping forces,
    /// then the callback adds other loads using the same starting geometry
    /// and may prescribe the next position and velocity of a support.
    ///
    /// A moving mass receives impulse F Δt (N·s), then drifts with its new
    /// velocity. This is the componentwise velocity-first rule used by
    /// [`crate::motion::PointMass1D::step`]. A zero-duration call evaluates
    /// the smooth loads at the current positions and preserves the last impulses.
    /// During the drift the first closing plane or sling gap sets the next
    /// impact time. Solve at that geometry, advance the trial rope histories
    /// through the interval, then drift with the new velocities for the time left.
    /// [`World::constraint_events`] reports impact offsets within the accepted step.
    /// A bare end clearing a guide splits the step at the forecast arrival.
    /// The external force stays constant and driven supports follow their
    /// prescribed chord. Tied and blocked ends retain a unilateral stop at
    /// the eye until material pays back into the tail.
    /// After guide feed and contact, an adaptive path bisects pieces above
    /// 1.5 initial spacings unloaded or two spacings along the current chord.
    /// A fast response after a cut beside an eye can subdivide subsequent
    /// steps in 1 ms blocks. See `docs/physics/split-refinement.tex`.
    /// At the end of a positive step an eligible short pair may also merge
    /// or redistribute its common boundary. See `docs/physics/ordinary-merges.tex`.
    /// Before each kick, an unstable short piece on an adaptive path first
    /// tries a forced merge. If its nodes must survive, shorten the interval
    /// for the whole world and retry the remaining time from each accepted
    /// state. [`World::last_step_intervals_s`] records the actual durations.
    /// A zero-duration force sample preserves the mesh.
    ///
    /// # Errors
    /// If an input, force sum or trajectory is invalid, or the callback returns
    /// an error, bodies, ropes and slings keep their preceding states and loads. On retry the
    /// world starts fresh force sums. The caller owns any state in the callback.
    pub fn step(
        &mut self,
        dt_s: f64,
        gravity_m_s2: Vec3,
        assemble: impl FnOnce(&mut StepForces<'_>) -> Result<(), StepError>,
    ) -> Result<(), StepError> {
        self.advance_step(dt_s, gravity_m_s2, assemble, |_| {})
    }

    /// Append one observation per accepted force interval, in the same order
    /// as [`World::last_step_intervals_s`]. Pair these samples with their actual
    /// durations to integrate a load or locate peaks between playback frames.
    /// Sample instantaneous state such as guide forces or positions. The final
    /// observation includes end-of-step coarsening, and its stored impulse and
    /// mean sling load already cover the whole nominal step. Zero-duration
    /// and failed calls append nothing. Keep the sampler free of side effects
    /// because a later kick can invalidate an intermediate state.
    pub fn step_sampled<T>(
        &mut self,
        dt_s: f64,
        gravity_m_s2: Vec3,
        assemble: impl FnOnce(&mut StepForces<'_>) -> Result<(), StepError>,
        sample: impl Fn(&World) -> T,
        out: &mut Vec<T>,
    ) -> Result<(), StepError> {
        let start = out.len();
        let result = self.advance_step(dt_s, gravity_m_s2, assemble, |w| out.push(sample(w)));
        if result.is_err() {
            out.truncate(start);
        } else if dt_s > 0.0 {
            out.push(sample(self));
        }
        result
    }

    fn advance_step(
        &mut self,
        dt_s: f64,
        gravity_m_s2: Vec3,
        assemble: impl FnOnce(&mut StepForces<'_>) -> Result<(), StepError>,
        intermediate: impl FnMut(&World),
    ) -> Result<(), StepError> {
        if !dt_s.is_finite() || dt_s < 0.0 {
            return Err(StepError::InvalidDuration);
        }
        if !gravity_m_s2.is_finite() {
            return Err(StepError::NonFiniteLoad);
        }
        let mut reports = Vec::new();
        let event = !self.split_windows.is_empty()
            || (dt_s > 0.0 && !self.terminal_sites().is_empty())
            || !self.predict_rope_end_arrivals(dt_s)?.is_empty()
            || !self.seats.is_empty();
        let mut preflight = || self.mesh_action(dt_s, gravity_m_s2, &[], &[], |_| false);
        if dt_s > 0.0 && (event || !matches!(preflight()?, super::stability::MeshAction::Advance)) {
            // Assemble external loads on the original handles before editing the mesh.
            let mut staged = self.clone();
            staged.step_in_intervals(dt_s, gravity_m_s2, assemble, &mut reports, intermediate)?;
            *self = staged;
        } else {
            self.step_interval(dt_s, gravity_m_s2, true, &[], assemble)?;
            if dt_s > 0.0 {
                self.end_events.clear();
                self.step_intervals_s.clear();
                self.step_intervals_s.push(dt_s);
            }
        }
        if dt_s > 0.0 {
            self.forced_merges = reports;
            self.coarsen_short_pieces(dt_s);
            self.finish_split_windows(dt_s);
        }
        Ok(())
    }

    pub(super) fn assemble_smooth(
        &mut self,
        dt_s: f64,
        gravity_m_s2: Vec3,
        terminal_force: impl Fn(super::RopeId) -> Option<Vec3>,
    ) -> Result<(), StepError> {
        self.trial.clear();
        for slot in &self.slots {
            let mass = slot
                .body
                .as_ref()
                .map_or(0.0, |b| b.mass_kg.unwrap_or(b.rope_mass_kg));
            let weight_n = gravity_m_s2 * mass;
            if !weight_n.is_finite() {
                return Err(StepError::NonFiniteLoad);
            }
            self.trial.push(TrialBody {
                mass_change_kg: 0.0,
                incoming_relative_momentum: Vec3::ZERO,
                force_n: weight_n,
                constraint_impulse_n_s: Vec3::ZERO,
                next: None,
                start_m: slot
                    .body
                    .as_ref()
                    .map_or(Vec3::ZERO, |b| b.centre.position_m),
                support_end: None,
            });
        }
        // The zero-length strand carries the limiting tensile pull along its
        // last tangent. The opposite smooth force acts on the guide.
        let mut pulls = Vec::with_capacity(self.seats.len());
        for &s in &self.seats {
            let path = s.hit.path;
            let sample = self
                .strand_sample(path, s.index(&self.rope_paths[path.0]))
                .ok_or(StepError::NonFiniteLoad)?;
            pulls.push((s, sample.strands[s.side()].force_on_guide_n));
        }
        let mut forces = StepForces {
            slots: &self.slots,
            trial: &mut self.trial,
            dt_s,
        };
        for (seat, pull) in pulls {
            forces.add_force_pair(seat.guide, seat.tip, pull)?;
        }
        for path in self.rope_paths.iter().filter(|p| p.contact_m.is_some()) {
            for i in 0..path.passage.len() {
                let bend = path.bend(&self.ropes, i);
                for (at, load) in bend
                    .nodes
                    .into_iter()
                    .zip(bend.sample(&self.slots)?.forces_n)
                {
                    forces.add_force(at, load)?;
                }
            }
        }
        for (i, rope) in self.ropes.iter_mut().enumerate() {
            rope.trial_cells.clear();
            rope.add_forces(&mut forces, terminal_force(super::RopeId(i)))?;
        }
        Ok(())
    }

    fn step_interval(
        &mut self,
        dt_s: f64,
        gravity_m_s2: Vec3,
        split_on_accept: bool,
        legs: &[TerminalLeg],
        assemble: impl FnOnce(&mut StepForces<'_>) -> Result<(), StepError>,
    ) -> Result<Option<super::rope_end::EndSeat>, StepError> {
        self.assemble_smooth(dt_s, gravity_m_s2, |id| {
            legs.iter()
                .find(|l| l.site.rope == id)
                .map(TerminalLeg::first_node_force)
        })?;
        assemble(&mut StepForces {
            slots: &self.slots,
            trial: &mut self.trial,
            dt_s,
        })?;

        // Compute and validate every candidate before accepting any of them.
        // A large force on the last body must not leave the first one advanced.
        for (slot, trial) in self.slots.iter().zip(&mut self.trial) {
            let Some(body) = &slot.body else { continue };
            if let Some(mass_kg) = body.mass_kg {
                let velocity_m_s = body.centre.velocity_m_s + trial.force_n * dt_s / mass_kg;
                let position_m = body.centre.position_m + velocity_m_s * dt_s;
                if !velocity_m_s.is_finite() || !position_m.is_finite() {
                    return Err(StepError::NonFiniteMotion);
                }
                trial.next = Some(PointState {
                    position_m,
                    velocity_m_s,
                });
            } else if trial.next.is_none() {
                // A zero-step sample preserves the instantaneous fixture speed.
                // An undriven support holds its position for the next step.
                let mut held = body.centre;
                if dt_s > 0.0 {
                    held.velocity_m_s = Vec3::ZERO;
                }
                trial.next = Some(held);
            }
        }
        if dt_s > 0.0 {
            self.prepare_passage(dt_s, legs)?;
            if let Some(seat) = self.advance_constraints(dt_s, gravity_m_s2)? {
                return Ok(Some(seat));
            }
            self.reopen_tails(dt_s)?;
        } else {
            self.prepare_ropes(0.0, 1.0)?;
        }
        if dt_s > 0.0 && split_on_accept {
            let pieces = self.split_candidates(MeshState::Trial);
            if !pieces.is_empty() {
                // Splits depend on the accepted drift. Stage only intervals
                // that need one, so even a failure in the last cut rolls
                // back the motion, contacts, guide feed and earlier cuts.
                let mut staged = self.clone();
                staged.accept_interval(dt_s);
                let mut impulses = Vec::new();
                staged.split_oversized_pieces(pieces, dt_s, &mut impulses)?;
                staged.add_mesh_impulses(impulses)?;
                *self = staged;
                return Ok(None);
            }
        }
        self.accept_interval(dt_s);
        Ok(None)
    }

    fn accept_interval(&mut self, dt_s: f64) {
        for rope in &mut self.ropes {
            rope.accept_step();
        }
        if dt_s > 0.0 {
            for path in &mut self.rope_paths {
                for (state, trial) in path.passage.iter_mut().zip(&path.trial_passage) {
                    *state = trial.end;
                }
            }
            std::mem::swap(&mut self.events, &mut self.trial_events);
            std::mem::swap(&mut self.contacts, &mut self.trial_contacts);
            for sling in &mut self.slings {
                sling.load = sling.trial_load;
                std::mem::swap(&mut sling.shape, &mut sling.trial_shape);
            }
        }
        self.accept_bodies(dt_s > 0.0);
    }

    pub(super) fn accept_bodies(&mut self, advance: bool) {
        for (slot, trial) in self.slots.iter_mut().zip(&self.trial) {
            if let Some(body) = &mut slot.body {
                body.applied_force_n = trial.force_n;
                body.centre = trial.next.unwrap();
                if advance {
                    body.rope_mass_kg += trial.mass_change_kg;
                    body.mass_kg = body.mass_kg.map(|m| m + trial.mass_change_kg);
                    body.constraint_impulse_n_s = trial.constraint_impulse_n_s;
                }
            }
        }
    }

    /// Advance trial material history through each accepted piece of the drift.
    /// A later failure still discards the entire external step.
    pub(super) fn prepare_ropes(&mut self, dt_s: f64, fraction: f64) -> Result<(), StepError> {
        for rope in &mut self.ropes {
            rope.prepare_step(dt_s, fraction, |at| {
                self.trial[at.body.slot].next.unwrap().position_m
            })?;
        }
        Ok(())
    }
}
