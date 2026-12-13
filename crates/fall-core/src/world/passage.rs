//! Transfer material, mass and momentum between the two sides of a point guide.
//! The scalar stick/slip calculation lives in `guide_friction.rs`.

use super::{
    Attachment, PathEnd, RopeId, RopePathId, StepError, World, guide_friction::GuideStep, sections,
};
use crate::vec3::Vec3;

/// Each piece owns a length of material and its two contributions to nodal
/// rope mass in mesh order. The endpoint hardware owns its separate bare mass.
#[derive(Clone, Copy, Default)]
pub(super) struct RopeCell {
    pub rest_m: f64,
    pub rest_rate: f64, // signed change of unloaded length in m/s
    /// A geometrically merged piece uses one state even after fresh guide feed.
    pub single_state: bool,
    pub kg: [f64; 2],
}

impl RopeCell {
    pub(super) fn reduce_sections(
        &self,
        parts: &mut Vec<super::MaterialSection>,
    ) -> Result<(), StepError> {
        if self.single_state && parts.len() > 1 {
            let state = super::MaterialSection::representative(parts.iter())?;
            parts.clear();
            parts.push(state);
        }
        Ok(())
    }

    fn apply(&mut self, parcel: Self, sign: f64) -> Result<(), StepError> {
        self.rest_m += sign * parcel.rest_m;
        for (share, change) in self.kg.iter_mut().zip(parcel.kg) {
            *share += sign * change;
        }
        if self.rest_m > 0.0
            && self.rest_m.is_finite()
            && self.rest_rate.is_finite()
            && (self.kg[0] + self.kg[1]).is_finite()
            && self.kg.iter().all(|m| *m >= 0.0)
        {
            Ok(())
        } else {
            Err(StepError::UnresolvedRopePassage)
        }
    }
}

impl World {
    /// Sample all guides before withdrawing material. The largest excursion
    /// at each end determines how much rope must be available during the step.
    pub(super) fn prepare_passage(
        &mut self,
        h: f64,
        legs: &[super::terminal_interval::TerminalLeg],
    ) -> Result<(), StepError> {
        self.passage_deposits.clear();
        self.section_deposits.clear();
        let mut rezoned = false;
        let mut reverses = false;
        for p in 0..self.rope_paths.len() {
            self.rope_paths[p].trial_passage.clear();
            for i in 0..self.rope_paths[p].passage.len() {
                let next = self.interval_passage(p, i, h, legs)?;
                reverses |= next.travel.legs_m[1] != 0.0;
                self.rope_paths[p].trial_passage.push(next);
            }
            // Reserve both withdrawals before either guide can take material.
            for i in 0..self.rope_paths[p].spans.len() {
                let path = &self.rope_paths[p];
                let left = i.checked_sub(1).map(|j| &path.trial_passage[j]);
                let right = path.trial_passage.get(i);
                let feed = [left, right].map(|q| q.map(|step| step.travel).unwrap_or_default());
                let take = [feed[0].withdrawal(-1.0), feed[1].withdrawal(1.0)];
                let [inflow, outflow] =
                    [left, right].map(|q| q.map_or(0.0, |step| step.end.speed_m_s));
                let id = path.spans[i];
                let rope = &mut self.ropes[id.0];
                rope.trial_feed = feed;
                rope.trial_cells.clone_from(&rope.cells);
                for cell in &mut rope.trial_cells {
                    cell.rest_rate = 0.0;
                }
                rezoned |= self.reserve_guide_material(id, take, h)?;
                // The axial damper needs the final feed speed, even when
                // the rope paid out during the step and then came to rest.
                // With a single element both guides change the same length.
                let cells = &mut self.ropes[id.0].trial_cells;
                cells[0].rest_rate = inflow;
                let last = cells.last_mut().unwrap();
                last.rest_rate -= outflow;
                if !last.rest_rate.is_finite() {
                    return Err(StepError::UnresolvedRopePassage);
                }
            }
        }
        if rezoned {
            self.mix_transferred_mass(h)?;
        }
        self.transfer_leg(0, h)?;
        if reverses {
            self.transfer_leg(1, h)?;
        }
        Ok(())
    }

    /// A reversing guide can return material it received on the first leg.
    /// Within each leg withdrawals at different guides remain simultaneous.
    fn transfer_leg(&mut self, leg: usize, h: f64) -> Result<(), StepError> {
        for p in 0..self.rope_paths.len() {
            for i in 0..self.rope_paths[p].passage.len() {
                let dq = self.rope_paths[p].trial_passage[i].travel.legs_m[leg];
                self.transfer_at_guide(p, i, dq)?;
            }
        }
        self.finish_transfers(h)
    }

    fn finish_transfers(&mut self, h: f64) -> Result<(), StepError> {
        if self.passage_deposits.is_empty() {
            return Ok(());
        }
        // Defer all deposits so concurrent withdrawals cannot use material
        // which has yet to reach the donor from the other side of a guide.
        for (id, i, front, cut) in self.section_deposits.drain(..) {
            let rope = &mut self.ropes[id.0];
            if rope.trial_cells[i].single_state {
                // A merged cell takes the mean of this whole batch. Appending
                // avoids shifting old entries for every parcel from the front.
                rope.trial_sections[i].push(cut);
            } else {
                sections::deposit(&mut rope.trial_sections[i], front, cut);
            }
        }
        for (id, i, parcel) in self.passage_deposits.drain(..) {
            let rope = &mut self.ropes[id.0];
            rope.trial_cells[i].apply(parcel, 1.0)?;
            // Both guide deposits have arrived before choosing a branch.
            rope.trial_cells[i].reduce_sections(&mut rope.trial_sections[i])?;
        }
        self.mix_transferred_mass(h)
    }

    /// At first separation give the emerging piece the same stretch as the
    /// neighbouring one. With combined unloaded length R, outer tail distance
    /// d and inner distance l, its share is R d/(l+d) metres. Move marked
    /// material and momentum with the ordinary guide transfer operation.
    pub(super) fn reopen_tails(&mut self, h: f64) -> Result<(), StepError> {
        let seated = self.seats.len();
        for k in (0..seated).rev() {
            let s = self.seats[k];
            let p = s.hit.path.0;
            let i = s.index(&self.rope_paths[p]);
            let pos = |at: Attachment| self.trial[at.body.slot].next.unwrap().position_m;
            let eye = pos(s.guide);
            let d = (pos(s.tip) - eye).length_and_direction().0;
            let ends = self.guide_cells(p, i);
            let (inner, j, outer) = ends[1 - s.side()];
            let rope = &self.ropes[inner.0];
            let r = rope.trial_cells[j].rest_m;
            if d <= 32.0 * f64::EPSILON * r.max(eye.max_abs_component()) {
                continue;
            }
            let l = (pos(rope.nodes[j + outer]) - eye).length_and_direction().0;
            let q = r * (d / (l + d));
            let signed = if s.hit.end == PathEnd::Start { -q } else { q };
            let (tail, t, _) = ends[s.side()];
            let strain = (l + d) / r - 1.0;
            if !strain.is_finite() || !(q > 0.0 && q < r) {
                return Err(StepError::UnresolvedRopePassage);
            }
            self.ropes[tail.0].start_strains[t] = strain;
            // This zero-time remap uses the accepted contact geometry. A
            // parcel can change a velocity but must not cause another drift.
            for body in &mut self.trial {
                if let Some(state) = body.next {
                    body.start_m = state.position_m;
                }
            }
            self.transfer_at_guide(p, i, signed)?;
            let donor = &mut self.ropes[inner.0];
            for section in &mut donor.trial_sections[j] {
                section.enter_element(donor.start_strains[j], strain);
            }
            self.finish_transfers(0.0)?;
            let feed = &mut self.rope_paths[p].trial_passage[i].end;
            feed.paid_through_m += signed;
            feed.speed_m_s = signed / h;
            if !feed.speed_m_s.is_finite() {
                return Err(StepError::NonFiniteMotion);
            }
            self.ropes[tail.0].trial_cells[t].rest_rate = q / h;
            self.ropes[inner.0].trial_cells[j].rest_rate -= q / h;
            self.ropes[tail.0].draining = false;
            self.seats.remove(k);
        }
        if self.seats.len() != seated {
            self.prepare_ropes(0.0, 1.0)?;
        }
        Ok(())
    }

    /// Finish one conservative mass remap before its receivers can become donors.
    pub(super) fn mix_transferred_mass(&mut self, h: f64) -> Result<(), StepError> {
        for (slot, trial) in self.slots.iter().zip(&mut self.trial) {
            let Some(body) = &slot.body else { continue };
            let rope_mass = body.rope_mass_kg + trial.mass_change_kg;
            let impulse = std::mem::replace(&mut trial.incoming_relative_momentum, Vec3::ZERO);
            if !rope_mass.is_finite() || rope_mass < 0.0 || !impulse.is_finite() {
                return Err(StepError::UnresolvedRopePassage);
            }
            let Some(old_mass) = body.mass_kg else {
                trial.constraint_impulse_n_s = trial.constraint_impulse_n_s + impulse;
                if !trial.constraint_impulse_n_s.is_finite() {
                    return Err(StepError::NonFiniteLoad);
                }
                continue;
            };
            let mass = old_mass + trial.mass_change_kg;
            if !mass.is_finite() || mass <= 0.0 {
                return Err(StepError::UnresolvedRopePassage);
            }
            // Outflow takes its own velocity. Inflow mixes its momentum
            // with the receiving mass before the position drift and contacts.
            if impulse != Vec3::ZERO {
                let state = trial.next.as_mut().unwrap();
                state.velocity_m_s = state.velocity_m_s + impulse / mass;
                state.position_m = trial.start_m + state.velocity_m_s * h;
                if !state.velocity_m_s.is_finite() || !state.position_m.is_finite() {
                    return Err(StepError::NonFiniteMotion);
                }
            }
        }
        Ok(())
    }

    /// Span, terminal piece and end of that piece facing away from the guide.
    fn guide_cells(&self, p: usize, i: usize) -> [(RopeId, usize, usize); 2] {
        let spans = &self.rope_paths[p].spans;
        let (left, right) = (spans[i], spans[i + 1]);
        [(left, self.ropes[left.0].cells.len() - 1, 0), (right, 0, 1)]
    }

    pub(super) fn next_passage(&self, p: usize, i: usize, h: f64) -> Result<GuideStep, StepError> {
        // The end remap transfers the final tail in one parcel at arrival.
        let pair = &self.rope_paths[p].spans[i..i + 2];
        if pair.iter().any(|id| self.ropes[id.0].draining) {
            let mut end = self.rope_paths[p].passage[i];
            end.speed_m_s = 0.0;
            return Ok(GuideStep {
                end,
                travel: Default::default(),
            });
        }
        let sample = self
            .strand_sample(RopePathId(p), i)
            .ok_or(StepError::NonFiniteLoad)?;
        let path = &self.rope_paths[p];
        path.friction[i].advance(path.passage[i], sample, self.sliding_mass(p, i), h)
    }

    /// Half the mass of each adjoining piece participates in sliding at the eye.
    pub(super) fn sliding_mass(&self, p: usize, i: usize) -> f64 {
        let [ml, mr] = self
            .guide_cells(p, i)
            .map(|(id, j, _)| self.ropes[id.0].cells[j].kg.iter().sum::<f64>());
        ml.midpoint(mr)
    }

    fn transfer_at_guide(&mut self, p: usize, i: usize, dq: f64) -> Result<(), StepError> {
        if dq == 0.0 {
            return Ok(());
        }

        // 'outer' is the end of the piece away from this guide.
        // The share carried at the guide stays on the same body.
        let donor = usize::from(dq < 0.0);
        let ends = self.guide_cells(p, i);
        let (from, f, outer) = ends[donor];
        let (to, t, other) = ends[1 - donor];
        let strains = ends.map(|(id, j, _)| self.ropes[id.0].start_strains[j]);
        let src = &mut self.ropes[from.0];
        if dq.abs() >= src.trial_cells[f].rest_m {
            return Err(StepError::UnresolvedRopePassage);
        }
        let mut parcel = RopeCell {
            rest_m: dq.abs(),
            rest_rate: 0.0,
            single_state: false,
            kg: [0.0; 2],
        };
        // Take sections nearest the guide first. Depositing them in the same
        // sequence at the opposite end preserves their order along the rope.
        let mut remaining = dq.abs();
        while remaining > 0.0 {
            let mut cut = sections::withdraw(&mut src.trial_sections[f], outer == 1, remaining)?;
            remaining -= cut.rest_length_m;
            cut.enter_element(strains[donor], strains[1 - donor]);
            for (m, add) in parcel.kg.iter_mut().zip(cut.kg) {
                *m += add;
            }
            cut.kg.swap(0, 1);
            self.section_deposits.push((to, t, other == 1, cut));
        }
        if src.trial_sections[f].is_empty() {
            return Err(StepError::UnresolvedRopePassage);
        }
        src.trial_cells[f].apply(parcel, -1.0)?;
        let source = src.nodes()[f + outer].body_id().slot;
        let dest = self.ropes[to.0].nodes()[t + other].body_id().slot;
        let moved = parcel.kg[outer];
        parcel.kg.swap(0, 1);
        self.passage_deposits.push((to, t, parcel));
        Self::carry_mass(&mut self.trial, source, dest, moved);
        Ok(())
    }

    /// The donor's share carries its current linear momentum to the receiver.
    pub(super) fn carry_mass(
        trial: &mut [super::step::TrialBody],
        source: usize,
        dest: usize,
        moved: f64,
    ) {
        if source != dest && moved > 0.0 {
            let relative =
                trial[source].next.unwrap().velocity_m_s - trial[dest].next.unwrap().velocity_m_s;
            trial[source].mass_change_kg -= moved;
            let receiver = &mut trial[dest];
            receiver.mass_change_kg += moved;
            receiver.incoming_relative_momentum =
                receiver.incoming_relative_momentum + relative * moved;
        }
    }
}
