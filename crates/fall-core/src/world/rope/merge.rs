//! Replace two adjacent chords by the straight line joining their outer nodes.
//! See `docs/physics/rope-merge.tex` for the lost curvature and strain variance.

use super::{Body, MaterialSection, RopeCell, RopeId, StepError, World, split::update_endpoint};
use crate::vec3::Vec3;
use crate::world::BodyId;

/// Outcome of an instantaneous change of mesh between solver steps.
#[derive(Clone, Copy, Debug)]
pub struct RopeMerge {
    /// Retired interior point. Handles to the two outer points remain valid.
    pub removed_node: BodyId,
    /// Momentum received by prescribed supports (N·s), in traversal order.
    /// Report these separately from the contact impulses of the last step.
    pub support_impulses_n_s: [Vec3; 2],
    // Local quantities used to compare both candidates before choosing one.
    pub(in crate::world) stored_j: f64,
    pub(in crate::world) axial_n: f64,
    pub(in crate::world) moved: [f64; 2],
}

impl World {
    /// Merge pieces `i` and `i+1` in one span. Preserve unloaded length,
    /// rope mass, linear momentum (including fixture reactions), and total
    /// internal extension. The new chord can shorten and the changes in
    /// elastic and kinetic energy are numerical changes of representation.
    /// A later split copies the single representative strain and branch.
    ///
    /// # Errors
    /// Reject a material splice, named or attached middle point, last-step
    /// plane contact, invalid load or singular neighbouring bend before
    /// changing the accepted mesh. Span endpoints always survive.
    pub fn merge_rope_pieces(&mut self, id: RopeId, i: usize) -> Result<RopeMerge, StepError> {
        self.evaluate_merge(id, i, true)
    }

    /// Preview both candidate pairs using the same local calculation as the
    /// actual merge. Only the selected pair changes a body or material state.
    pub(in crate::world) fn evaluate_merge(
        &mut self,
        id: RopeId,
        i: usize,
        apply: bool,
    ) -> Result<RopeMerge, StepError> {
        let invalid = StepError::InvalidRopeMerge;
        let rope = self.rope(id).ok_or(invalid)?;
        let pair = rope
            .cells
            .get(i..)
            .and_then(|tail| tail.get(..2))
            .ok_or(invalid)?;
        let (left, right) = (pair[0], pair[1]);
        let rest = left.rest_m + right.rest_m;
        let rate = left.rest_rate + right.rest_rate;
        if !(left.rest_m > 0.0 && right.rest_m > 0.0 && rest.is_finite() && rate.is_finite()) {
            return Err(invalid);
        }
        let mid = rope.nodes[i + 1];
        if self.pinned_to_material(mid)
            || self.named.values().any(|at| *at == mid)
            || self.contacts.iter().any(|c| c.body == mid.body)
        {
            return Err(invalid);
        }
        let middle = self.body(mid.body).unwrap();
        let mass = middle.mass_kg.ok_or(invalid)?;
        let ends = [rope.nodes[i], rope.nodes[i + 2]];
        let mut bodies = ends.map(|at| self.body(at.body).unwrap().clone());
        // The middle material coordinate lies at r_left/R along the new
        // chord. Give that fraction of its mass to the right end. On a
        // uniformly stretched straight rope this preserves the first mass
        // moment. Compute the smaller share directly to retain light tails.
        let moved = if left.rest_m <= right.rest_m {
            let to_right = mass * (left.rest_m / rest);
            [mass - to_right, to_right]
        } else {
            let to_left = mass * (right.rest_m / rest);
            [to_left, mass - to_left]
        };
        let mut impulses = [Vec3::ZERO; 2];
        for (j, b) in bodies.iter_mut().enumerate() {
            let impulse = (middle.centre.velocity_m_s - b.centre.velocity_m_s) * moved[j];
            impulses[j] = update_endpoint(b, 0.0, moved[j], impulse, invalid)?;
        }
        let cell = RopeCell {
            rest_m: rest,
            rest_rate: rate,
            kg: [left.kg[0] + moved[0], right.kg[1] + moved[1]],
            single_state: true,
        };
        let mut state = MaterialSection::representative(rope.sections[i..i + 2].iter().flatten())?;
        // Guide arithmetic accumulates section and cell metres separately.
        // Put both on the same denominator while preserving internal metres.
        if state.rest_length_m != rest {
            let z = state.history().retarded_strain() * (state.rest_length_m / rest);
            if !z.is_finite() {
                return Err(invalid);
            }
            state.set_joined_history(z, state.history().is_softened());
            state.rest_length_m = rest;
        }
        state.kg = cell.kg;
        let load =
            rope.force_from_parts(&bodies[0], &bodies[1], cell, std::slice::from_ref(&state))?;
        if !load.on_a_n.is_finite()
            || !state.energy_j(load.strain).is_finite()
            || !state.mass_kg().is_finite()
        {
            return Err(StepError::NonFiniteLoad);
        }
        let mut bends = [None; 2];
        // Mixing momentum also changes damping on the immediate neighbours.
        // Other pieces keep their geometry, velocity and material.
        for (j, k) in [i.checked_sub(1), Some(i + 2)].into_iter().enumerate() {
            let Some(k) = k.filter(|&k| k < rope.cells.len()) else {
                continue;
            };
            let outer = self.body(rope.nodes[k + j].body).unwrap();
            let pair: [&Body; 2] = if j == 0 {
                [outer, &bodies[0]]
            } else {
                [&bodies[1], outer]
            };
            if !rope.piece_force(k, pair[0], pair[1])?.on_a_n.is_finite() {
                return Err(StepError::NonFiniteLoad);
            }
            let [a, b] = bodies.each_ref().map(|b| b.centre.position_m);
            let x = outer.centre.position_m;
            bends[j] = Some(rope.material.bends.merged_joint(
                if j == 0 { [x, a, b] } else { [a, b, x] },
                rest.midpoint(rope.cells[k].rest_m),
            )?);
        }

        let joints: f64 = bends.iter().flatten().map(|b| b.stored_energy_j).sum();
        let merge = RopeMerge {
            removed_node: mid.body,
            support_impulses_n_s: impulses,
            stored_j: state.energy_j(load.strain)
                + joints
                + self.guide_patch_energy(id, i, 2, true).ok_or(invalid)?,
            axial_n: load.signed_axial_n,
            moved,
        };
        if !apply {
            return Ok(merge);
        }
        let rope = &mut self.ropes[id.0];
        rope.cells[i] = cell;
        rope.cells.remove(i + 1);
        rope.sections[i] = vec![state];
        rope.sections.remove(i + 1);
        rope.start_strains.remove(i + 1);
        rope.nodes.remove(i + 1);
        rope.material.bends.accept_merge(i, bends);
        for (end, body) in ends.into_iter().zip(bodies) {
            self.slots[end.body.slot].body = Some(body);
        }
        self.retire_body(mid.body);
        Ok(merge)
    }
}
