//! Short-piece stability of the velocity-first kick. See the handbook
//! sections in `forced-merges.tex` and `protected-intervals.tex`.
use super::terminal_interval::TerminalLeg;
use super::{Attachment, BodyId, GuideMesh, RopeEndArrival, RopeId, StepError, World};
use crate::vec3::Vec3;

/// One zero-time repair in the last accepted positive step. Energy changes
/// are signed (after minus before), separate from material or friction losses.
#[derive(Clone, Copy, Debug)]
pub struct ForcedMerge {
    pub rope: RopeId,
    pub removed_node: BodyId,
    /// Unloaded metres predicted to remain before reserving neighbouring material.
    pub predicted_rest_m: f64,
    /// Largest absolute change from either old signed axial load, including damping.
    pub axial_jump_n: f64,
    pub stored_change_j: f64,
    pub kinetic_change_j: f64,
    pub gravitational_change_j: f64,
    /// Work supplied by prescribed supports during the instantaneous transfer.
    pub support_work_j: f64,
}

type Repair = (usize, ForcedMerge);
type ResolvedInterval = (f64, Vec<RopeEndArrival>, Vec<TerminalLeg>);

/// Fraction of the nominal unloaded spacing at which a piece needs a
/// forced merge or, at an isolated terminal guide, a local implicit step.
pub(super) const SHORT_FRACTION: f64 = 0.01;

/// Contribution of one guide to the stability estimate of its adjacent piece.
#[derive(Clone, Copy, Default)]
struct GuideWithdrawal {
    rest_m: f64,
    inverse_mass: f64,
}

pub(super) enum MeshAction {
    Advance,
    Merge(usize, ForcedMerge),
    Halve,
}

impl World {
    pub fn forced_merges(&self) -> &[ForcedMerge] {
        &self.forced_merges
    }

    /// The two-node oscillator with explicit damping requires h² k/m + 2h c/m < 4.
    /// Trigger at one to leave margin for coupled nodes. A small positive
    /// length alone does not demand smaller steps on a protected span.
    fn unstable_step(&self, id: RopeId, i: usize, r: f64, slide_inv: f64, h: f64) -> bool {
        let rope = &self.ropes[id.0];
        if r <= 0.0 {
            return true;
        }
        let [a, b] = [i, i + 1].map(|j| self.body(rope.nodes[j].body).unwrap());
        let chord = a.centre.position_m - b.centre.position_m;
        let length = chord.length_and_direction().0;
        let strain = length / r - 1.0;
        // A two-sided secant samples the stiffer side of a slack/compression
        // transition. The probe changes only strain, holding all memory fixed.
        let delta = 1e-6 * strain.abs().max(1.0);
        if !(strain + delta).is_finite() {
            return true;
        }
        let mut tangent = 0.0_f64;
        for section in &rope.sections[i] {
            let f = section.force_n(strain);
            let above = section.force_n(strain + delta) - f;
            let below = f - section.force_n(strain - delta);
            tangent = tangent.max(above.max(below) / delta);
        }
        let damping = rope.material.damping;
        let mut c = damping.stretch_n_s;
        if a.mass_kg.is_some() && b.mass_kg.is_some() {
            c = c.max(damping.transverse_n_s);
        }
        // Count interior bending here. The turn through each eye has its
        // own stiffness check in mesh_action, including on single-piece spans.
        let bend = if rope.cells.len() > 1 {
            // A joint has stiffness of order B/(d * chord²), with d >= r/2.
            // Allow for both adjacent joints and the central nodal load.
            8.0 * rope.material.bends.rigidity_n_m2 / length.powi(2).max(f64::MIN_POSITIVE)
        } else {
            0.0
        };
        let inv = a.mass_kg.map_or(0.0, f64::recip) + b.mass_kg.map_or(0.0, f64::recip);
        // Withdrawal can reduce a mass before the next kick. Scaling all
        // inverse masses by the donor's remaining fraction is conservative.
        let inverse_mass = (inv + slide_inv) * (rope.cells[i].rest_m / r).max(1.0);
        h * (h * (tangent + bend) + 2.0 * c) * inverse_mass / r >= 1.0
    }

    pub(super) fn defer_short_cut(&self, id: RopeId, i: usize, rest: f64, h: f64) -> bool {
        self.rope_paths.iter().enumerate().any(|(p, path)| {
            if path.mesh != GuideMesh::Adaptive {
                return false;
            }
            let Some(s) = path.spans.iter().position(|&span| span == id) else {
                return false;
            };
            let last = self.ropes[id.0].cells.len() - 1;
            let mut inv = 0.0;
            if i == 0 && s > 0 {
                inv += 2.0 / self.sliding_mass(p, s - 1);
            }
            if i == last && s < path.passage.len() {
                inv += 2.0 / self.sliding_mass(p, s);
            }
            rest <= SHORT_FRACTION * self.ropes[id.0].piece_rest_m
                || self.unstable_step(id, i, rest, inv, h)
        })
    }

    /// Compare the axial jump (N) plus energy changes per nominal metre (J/m).
    /// Separate support work from energy lost by mixing velocities.
    fn choice(&mut self, id: RopeId, i: usize, r: f64, gravity: Vec3) -> Option<(f64, Repair)> {
        let node = self.ropes[id.0].nodes[i + 1];
        if self.mesh_contact(self.body(node.body)?, self.ropes[id.0].piece_rest_m) {
            return None;
        }
        let merge = self.evaluate_merge(id, i, false).ok()?;
        let rope = &self.ropes[id.0];
        let m = self.body(node.body)?;
        let stored = merge.stored_j - self.patch_energy(id, i, 2)?;
        let mut jump = 0.0_f64;
        let (mut mix, mut work, mut potential) = (0.0, 0.0, 0.0);
        for j in 0..2 {
            let old = self.segment_sample(id, i + j)?;
            jump =
                jump.max((merge.axial_n - (old.axial_force_n + old.damping.stretch_force_n)).abs());
            let b = self.body(rope.nodes[i + 2 * j].body)?;
            let moved = merge.moved[j];
            let dv = m.centre.velocity_m_s - b.centre.velocity_m_s;
            let reduced = b.mass_kg.map_or(moved, |kg| moved / (1.0 + moved / kg));
            mix += 0.5 * reduced * dv.dot(dv);
            work -= b.centre.velocity_m_s.dot(merge.support_impulses_n_s[j]);
            potential -= moved * gravity.dot(b.centre.position_m - m.centre.position_m);
        }
        let score = jump + (stored.abs() + mix + potential.abs()) / rope.piece_rest_m;
        let event = ForcedMerge {
            rope: id,
            removed_node: node.body,
            predicted_rest_m: r,
            axial_jump_n: jump,
            stored_change_j: stored,
            kinetic_change_j: work - mix,
            gravitational_change_j: potential,
            support_work_j: work,
        };
        (score.is_finite() && event.kinetic_change_j.is_finite()).then_some((score, (i, event)))
    }

    /// Forecast both legs of a reversal. At an eye the sliding mass is half
    /// the two adjacent piece masses. The local-to-mean stretch ratio in the
    /// linearized guide equation is at most two. Span endpoints always survive.
    pub(super) fn mesh_action(
        &mut self,
        h: f64,
        gravity: Vec3,
        hits: &[RopeEndArrival],
        legs: &[TerminalLeg],
        protected: impl Fn(Attachment) -> bool,
    ) -> Result<MeshAction, StepError> {
        let mut candidates = Vec::new();
        let mut halve = false;
        for (p, path) in self.rope_paths.iter().enumerate() {
            if path.mesh != GuideMesh::Adaptive {
                continue;
            }
            let pending = hits.iter().any(|e| e.path.0 == p);
            let mut left = GuideWithdrawal::default();
            for (s, &id) in path.spans.iter().enumerate() {
                let rope = &self.ropes[id.0];
                let mut right = GuideWithdrawal::default();
                let mut following = GuideWithdrawal::default();
                if let Some(&next) = path.spans.get(s + 1) {
                    halve |= path.bend(&self.ropes, s).needs_substep(&self.slots, h)?;
                    // A seat or an arrival at the end of this interval freezes
                    // guide feed until the physical terminal remap. A zero
                    // terminal length is never the denominator of a force kick.
                    let arriving =
                        pending && hits.iter().any(|e| e.path.0 == p && e.guide_index == s);
                    if !arriving && !rope.draining && !self.ropes[next.0].draining {
                        let travel = self.interval_passage(p, s, h, legs)?.travel;
                        let inverse_mass = 2.0 / self.sliding_mass(p, s);
                        let withdrawal = |sign| GuideWithdrawal {
                            rest_m: travel.withdrawal(sign),
                            inverse_mass,
                        };
                        right = withdrawal(1.0);
                        following = withdrawal(-1.0);
                    }
                }
                // A one-piece middle span shares both guide coordinates.
                // Reserve the largest withdrawal at each end before crediting
                // any deposits, exactly as the conservative passage remap does.
                for (i, c) in rope.cells.iter().enumerate() {
                    let mut r = c.rest_m;
                    let mut inv = 0.0;
                    if i == 0 {
                        r -= left.rest_m;
                        inv += left.inverse_mass;
                    }
                    if i + 1 == rope.cells.len() {
                        r -= right.rest_m;
                        inv += right.inverse_mass;
                    }
                    if c.rest_m == 0.0 || r >= 0.5 * rope.piece_rest_m {
                        continue;
                    }
                    if legs.iter().any(|l| l.site.rope == id) {
                        // The local solve includes this piece's axial and
                        // transverse stiffness. At exhaustion the event
                        // owns the last parcel; ordinary travel stays zero.
                        if r <= 0.0 {
                            return Err(StepError::UnresolvedRopePassage);
                        }
                        continue;
                    }
                    let unstable = self.unstable_step(id, i, r, inv, h);
                    halve |= unstable;
                    if !pending
                        && path.uniform_law
                        && rope.cells.len() > 1
                        && (unstable || r <= SHORT_FRACTION * rope.piece_rest_m)
                    {
                        candidates.push((id, i, r));
                    }
                }
                left = following;
            }
        }
        for (id, i, r) in candidates {
            let last = self.ropes[id.0].cells.len() - 1;
            let mut best = None;
            for j in [i.checked_sub(1), (i < last).then_some(i)]
                .into_iter()
                .flatten()
            {
                let at = self.ropes[id.0].nodes[j + 1];
                if protected(at) {
                    continue;
                }
                if let Some((score, edit)) = self.choice(id, j, r, gravity)
                    && best.as_ref().is_none_or(|(s, _)| score < *s)
                {
                    best = Some((score, edit));
                }
            }
            if let Some((_, edit)) = best {
                return Ok(MeshAction::Merge(edit.0, edit.1));
            }
        }
        Ok(if halve {
            MeshAction::Halve
        } else {
            MeshAction::Advance
        })
    }

    /// The caller sets the nominal interval. Try its remaining duration on
    /// every pass, shortened by the earliest physical arrival if necessary.
    /// Halving changes the force kick as well as guide travel, so predict
    /// the arrivals again for each candidate horizon.
    pub(super) fn resolved_interval(
        &mut self,
        remaining: f64,
        elapsed: f64,
        gravity: Vec3,
        input: impl Fn(Attachment) -> (Vec3, Vec3),
        impulses: &mut Vec<(Attachment, Vec3)>,
        reports: &mut Vec<ForcedMerge>,
    ) -> Result<ResolvedInterval, StepError> {
        let mut horizon = remaining;
        loop {
            let sites = self.terminal_sites();
            let mut hits = self.explicit_end_arrivals(horizon, |p, i| {
                sites.iter().any(|s| s.path.0 == p && s.guide == i)
            })?;
            let part = hits.first().map_or(horizon, |e| e.offset_s);
            hits.retain(|e| e.offset_s == part);
            let legs = self.terminal_legs(&sites, part, gravity, &input)?;
            let stop = legs.iter().fold(part, |h, l| h.min(l.kick.duration_s));
            if stop < part {
                if elapsed + stop <= elapsed {
                    return Err(StepError::UnresolvedConstraintEvent);
                }
                horizon = stop;
                continue;
            }
            hits.extend(legs.iter().filter_map(|leg| leg.arrival));
            hits.sort_by_key(|hit| (hit.path.0, hit.guide_index));
            match self.mesh_action(part, gravity, &hits, &legs, |at| input(at).0 != Vec3::ZERO)? {
                MeshAction::Advance => return Ok((part, hits, legs)),
                MeshAction::Halve => {
                    horizon = 0.5 * part;
                    // Bound work on an unresolved singular configuration.
                    // A rejected outer step keeps its last accepted state.
                    if elapsed + horizon <= elapsed || self.step_intervals_s.len() >= 4096 {
                        return Err(StepError::UnresolvedRopeStability);
                    }
                }
                MeshAction::Merge(i, event) => {
                    let nodes = self.ropes[event.rope.0].nodes();
                    let ends = [nodes[i], nodes[i + 2]];
                    let merge = self.merge_rope_pieces(event.rope, i)?;
                    impulses.extend(ends.into_iter().zip(merge.support_impulses_n_s));
                    reports.push(event);
                }
            }
        }
    }
}
