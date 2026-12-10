//! Move spatial mesh boundaries in unloaded material coordinates near a draining
//! guide. This zero-time change of discretization precedes actual passage and drift.

use super::{Attachment, MaterialSection, RopeId, StepError, World, passage::RopeCell, sections};

impl World {
    /// An interior point tied to another rope or sling retains its material
    /// coordinate. Naming a mesh node for observation has no mechanical effect.
    pub(super) fn pinned_to_material(&self, at: Attachment) -> bool {
        self.slings.iter().any(|s| s.ends.contains(&at))
            || self
                .ropes
                .iter()
                .any(|r| r.nodes().first() == Some(&at) || r.nodes().last() == Some(&at))
    }

    /// Reserve both guide withdrawals (unloaded metres). Only boundaries
    /// within reach of a short end move. The end retains up to half a nominal
    /// element after the transfer. Reduce this spacing when the span itself
    /// runs short, so a numerical spacing never blocks a physical rope end.
    pub(super) fn reserve_guide_material(
        &mut self,
        id: RopeId,
        take: [f64; 2],
        h: f64,
    ) -> Result<bool, StepError> {
        let rope = &self.ropes[id.0];
        let n = rope.cells.len();
        let target = 0.5 * rope.piece_rest_m;
        if n == 1
            || [0, n - 1]
                .into_iter()
                .zip(take)
                .all(|(i, d)| d == 0.0 || rope.cells[i].rest_m - d >= target)
        {
            return Ok(false);
        }
        let mut old = vec![0.0];
        for cell in &rope.cells {
            let start = *old.last().unwrap();
            let end = start + cell.rest_m;
            if !end.is_finite() || end <= start {
                return Err(StepError::UnresolvedRopePassage);
            }
            old.push(end);
        }
        let mut new = old.clone();
        let mut first = 0;
        for last in 1..=n {
            if last < n && !self.pinned_to_material(rope.nodes()[last]) {
                continue;
            }
            let left = if first == 0 { take[0] } else { 0.0 };
            let right = if last == n { take[1] } else { 0.0 };
            let free = old[last] - old[first] - left - right;
            if !free.is_finite() || free <= 0.0 {
                return Err(StepError::UnresolvedRopePassage);
            }
            let spacing = target.min(0.5 * free / (last - first) as f64);
            for j in first + 1..last {
                // Limit mesh travel to this step's feed. Restarting a pull on
                // an uneven mesh must not produce a finite jump as h tends to zero.
                if left > 0.0 {
                    let reserve = old[first] + left + (j - first) as f64 * spacing;
                    new[j] = new[j].max(reserve.min(old[j] + left));
                }
                if right > 0.0 {
                    let reserve = old[last] - right - (last - j) as f64 * spacing;
                    new[j] = new[j].min(reserve.max(old[j] - right));
                }
            }
            first = last;
        }
        if new == old {
            return Ok(false);
        }
        if new.windows(2).any(|p| p[0] >= p[1]) {
            return Err(StepError::UnresolvedRopePassage);
        }

        let nodes: Vec<_> = rope.nodes().iter().map(|a| a.body_id().slot).collect();
        self.rezone_positions(&nodes, &old, &new, h)?;
        self.rezone_sections(id, &nodes, &old, &new)?;
        Ok(true)
    }

    fn rezone_positions(
        &mut self,
        nodes: &[usize],
        old: &[f64],
        new: &[f64],
        h: f64,
    ) -> Result<(), StepError> {
        // Sample the old 3D polyline at the new material coordinates. The
        // shift changes the mesh, so it never enters velocity as shift / h.
        // A straight, uniformly strained element patch retains its strain.
        let slots = &self.slots;
        let position = |slot: usize| slots[slot].body.as_ref().unwrap().centre.position_m;
        for j in 1..nodes.len() - 1 {
            if new[j] == old[j] {
                continue;
            }
            let i = old.partition_point(|s| *s <= new[j]) - 1;
            if i + 1 >= nodes.len() {
                return Err(StepError::UnresolvedRopePassage);
            }
            let fraction = (new[j] - old[i]) / (old[i + 1] - old[i]);
            let a = position(nodes[i]);
            let start = a + (position(nodes[i + 1]) - a) * fraction;
            let trial = &mut self.trial[nodes[j]];
            trial.start_m = start;
            let state = trial.next.as_mut().unwrap();
            state.position_m = start + state.velocity_m_s * h;
            if !state.position_m.is_finite() {
                return Err(StepError::NonFiniteMotion);
            }
        }

        Ok(())
    }

    fn rezone_sections(
        &mut self,
        id: RopeId,
        nodes: &[usize],
        old: &[f64],
        new: &[f64],
    ) -> Result<(), StepError> {
        // Intersect old material sections with the new spatial intervals. The
        // final cut retains the residual mass and length from floating-point
        // subtraction. Each nodal share brings momentum from its actual donor.
        let rope = &mut self.ropes[id.0];
        let n = nodes.len() - 1;
        let changed = |i: usize| old[i..=i + 1] != new[i..=i + 1];
        for j in (0..n).filter(|&j| changed(j)) {
            rope.trial_sections[j].clear();
            rope.trial_cells[j] = RopeCell {
                single_state: rope.cells[j].single_state,
                rest_m: 0.0,
                kg: [0.0; 2],
                rest_rate: 0.0,
            };
        }
        for i in (0..n).filter(|&i| changed(i)) {
            let mut s = old[i];
            let mut j = new.partition_point(|x| *x <= s) - 1;
            for (k, original) in rope.sections[i].iter().enumerate() {
                let mut tail = original.clone();
                let end = if k + 1 == rope.sections[i].len() {
                    old[i + 1]
                } else {
                    (s + tail.rest_length_m).min(old[i + 1])
                };
                let mut assign = |j: usize, cut: MaterialSection| {
                    let cell = &mut rope.trial_cells[j];
                    cell.rest_m += cut.rest_length_m;
                    for (side, kg) in cut.kg.into_iter().enumerate() {
                        cell.kg[side] += kg;
                        Self::carry_mass(&mut self.trial, nodes[i + side], nodes[j + side], kg);
                    }
                    sections::deposit(&mut rope.trial_sections[j], false, cut);
                };
                while new[j + 1] < end {
                    // Cut off the shorter portion: a boundary one ulp from
                    // the end must leave a positive, representable remainder.
                    let prefix = new[j + 1] - s;
                    let suffix = end - new[j + 1];
                    let length = tail.rest_length_m * (prefix.min(suffix) / (end - s));
                    if !(0.0 < length && length < tail.rest_length_m) {
                        return Err(StepError::UnresolvedRopePassage);
                    }
                    let mut cut = tail.cut(length);
                    if prefix > suffix {
                        std::mem::swap(&mut cut, &mut tail);
                    }
                    assign(j, cut);
                    s = new[j + 1];
                    j += 1;
                }
                assign(j, tail);
                s = end;
                if s == new[j + 1] && s < old[i + 1] {
                    j += 1;
                }
            }
        }
        rope.rezoned_rest_m
            .extend(rope.trial_cells.iter().map(|c| c.rest_m));
        for i in (0..n).filter(|&i| changed(i)) {
            let edge = self.trial[nodes[i + 1]].start_m - self.trial[nodes[i]].start_m;
            rope.trial_cells[i].reduce_sections(&mut rope.trial_sections[i])?;
            let r = rope.rezoned_rest_m[i];
            let strain = (edge.length_and_direction().0 - r) / r;
            if !strain.is_finite() || !rope.trial_cells[i].kg.iter().sum::<f64>().is_finite() {
                return Err(StepError::UnresolvedRopePassage);
            }
            rope.start_strains[i] = strain;
        }
        Ok(())
    }
}
