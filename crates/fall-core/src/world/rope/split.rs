//! Subdivide one straight spatial element at zero elapsed time. The material
//! coordinate, its history and the geometric mesh have independent identities.
use super::{Body, MaterialSection, RopeCell, RopeId, StepError, World};
use crate::vec3::Vec3;
use crate::world::BodyId;

/// Result of a split between two accepted steps.
#[derive(Clone, Copy, Debug)]
pub struct RopeSplit {
    /// New moving rope node. All previously live body and span IDs survive.
    /// Later piece indices in this span shift by one. Material origins stay fixed.
    pub node: BodyId,
    /// Momentum received by each prescribed support, in rope order (N·s).
    /// Moving endpoints take the transferred momentum in their velocity.
    /// These zero-time reactions are separate from the last physical step.
    pub support_impulses_n_s: [Vec3; 2],
}

/// Cut in unloaded metres. A cut copies intensive state (strain and branch)
/// and divides extensive quantities (length and mass). A cut at a section
/// boundary just separates the lists. Never mix the histories of neighbours.
fn partition(sections: &[MaterialSection], mut remaining: f64) -> [Vec<MaterialSection>; 2] {
    let mut halves = [Vec::new(), Vec::new()];
    for mut part in sections.iter().cloned() {
        if remaining >= part.rest_length_m {
            remaining -= part.rest_length_m;
            halves[0].push(part);
        } else {
            if remaining > 0.0 {
                // Scale the shorter portion directly. Subtracting nearly the
                // entire original mass can erase a representable light tail.
                let suffix = part.rest_length_m - remaining;
                let mut prefix = part.cut(remaining.min(suffix));
                if suffix < remaining {
                    std::mem::swap(&mut prefix, &mut part);
                }
                halves[0].push(prefix);
                remaining = 0.0;
            }
            halves[1].push(part);
        }
    }
    halves
}

struct ChildMass {
    /// Lumped mass on the two child nodes in traversal order (kg).
    kg: [f64; 2],
    /// Rope mass carried from the opposite old endpoint to this outer end.
    from_opposite_kg: f64,
    /// Contributions from the two old endpoints to the inserted node (kg).
    to_middle_kg: [f64; 2],
}

/// Each material portion gives half its mass to each new bounding node.
/// Keep as much as possible at the endpoint shared with the old piece.
/// This identifies actual momentum donors even for asymmetric input lumps.
fn lump(parts: &mut [MaterialSection], outer: usize) -> ChildMass {
    let mut mass = ChildMass {
        kg: [0.0; 2],
        from_opposite_kg: 0.0,
        to_middle_kg: [0.0; 2],
    };
    for s in parts {
        let old = s.kg;
        let total = s.mass_kg();
        let half = total * 0.5;
        s.kg = [half, total - half];
        let retained = old[outer].min(s.kg[outer]);
        let crosses = s.kg[outer] - retained;
        mass.from_opposite_kg += crosses;
        mass.to_middle_kg[outer] += old[outer] - retained;
        mass.to_middle_kg[1 - outer] += old[1 - outer] - crosses;
        for (sum, add) in mass.kg.iter_mut().zip(s.kg) {
            *sum += add;
        }
    }
    mass
}

/// Outgoing mass leaves with the donor's velocity. Incoming mass changes a
/// receiver's momentum relative to its own motion by dm (v_donor − v_end).
pub(super) fn update_endpoint(
    body: &mut Body,
    old_kg: f64,
    new_kg: f64,
    relative_impulse: Vec3,
    invalid_mass: StepError,
) -> Result<Vec3, StepError> {
    body.rope_mass_kg = (body.rope_mass_kg - old_kg) + new_kg;
    if !body.rope_mass_kg.is_finite() || body.rope_mass_kg < 0.0 || !relative_impulse.is_finite() {
        return Err(invalid_mass);
    }
    if let Some(total) = &mut body.mass_kg {
        *total = (*total - old_kg) + new_kg;
        if !total.is_finite() || *total <= 0.0 {
            return Err(invalid_mass);
        }
        body.centre.velocity_m_s = body.centre.velocity_m_s + relative_impulse / *total;
        if !body.centre.velocity_m_s.is_finite() {
            return Err(StepError::NonFiniteMotion);
        }
        Ok(Vec3::ZERO)
    } else {
        Ok(relative_impulse)
    }
}

impl World {
    /// Split the chosen live 3D piece at a fraction of its unloaded length,
    /// strictly between 0 and 1, measured from its first node. Its children
    /// have the same instantaneous geometric strain. Individual material
    /// portions retain their strain memory and impact-softening state.
    ///
    /// The inserted node lies at the same fraction of the current chord.
    /// Its velocity interpolates the actual donors' velocities by mass.
    /// For uniform line density and equal lumping this is exactly linear
    /// interpolation along the chord. Splitting can reduce lumped kinetic
    /// energy for a velocity gradient and changes the integration lengths
    /// of neighbouring bends. The operation advances no physical time.
    ///
    /// # Errors
    /// Reject a missing or empty piece, an unrepresentable subdivision, or
    /// nonfinite loads or kinematics before publishing any topology change.
    pub fn split_rope_piece(
        &mut self,
        id: RopeId,
        index: usize,
        fraction: f64,
    ) -> Result<RopeSplit, StepError> {
        let rope = self.rope(id).ok_or(StepError::InvalidRopeSplit)?;
        let parent = *rope.cells.get(index).ok_or(StepError::InvalidRopeSplit)?;
        let cut = parent.rest_m * fraction;
        if !(0.0 < fraction && fraction < 1.0 && 0.0 < cut && cut < parent.rest_m) {
            return Err(StepError::InvalidRopeSplit);
        }
        let ends = [rope.nodes[index], rope.nodes[index + 1]];
        let mut bodies = ends.map(|a| self.body(a.body_id()).unwrap().clone());
        let [a, b] = bodies.each_ref().map(|b| b.centre);
        let position = a.position_m + (b.position_m - a.position_m) * fraction;
        if !position.is_finite()
            || (a.position_m != b.position_m
                && (position == a.position_m || position == b.position_m))
        {
            return Err(StepError::InvalidRopeSplit);
        }

        let mut parts = partition(&rope.sections[index], cut);
        if parts.iter().any(Vec::is_empty) {
            return Err(StepError::InvalidRopeSplit);
        }
        let [left, right] = &mut parts;
        let mass = [lump(left, 0), lump(right, 1)];
        let donors = [0, 1].map(|i| mass[0].to_middle_kg[i] + mass[1].to_middle_kg[i]);
        let middle_kg = mass[0].kg[1] + mass[1].kg[0];
        if !(middle_kg > 0.0 && middle_kg.is_finite())
            || donors.iter().any(|m| !m.is_finite() || *m < 0.0)
        {
            return Err(StepError::InvalidRopeSplit);
        }
        let dv = b.velocity_m_s - a.velocity_m_s;
        let velocity = a.velocity_m_s + dv * (donors[1] / middle_kg);
        if !velocity.is_finite() {
            return Err(StepError::NonFiniteMotion);
        }
        let mut impulses = [Vec3::ZERO; 2];
        for (i, relative) in [dv, -dv].into_iter().enumerate() {
            impulses[i] = update_endpoint(
                &mut bodies[i],
                parent.kg[i],
                mass[i].kg[i],
                relative * mass[i].from_opposite_kg,
                StepError::InvalidRopeSplit,
            )?;
        }
        let middle = Body {
            centre: super::PointState {
                position_m: position,
                velocity_m_s: velocity,
            },
            mass_kg: Some(middle_kg),
            rope_mass_kg: middle_kg,
            applied_force_n: Vec3::ZERO,
            constraint_impulse_n_s: Vec3::ZERO,
        };

        // Distribute instantaneous guide feed in the cut ratio so an affine
        // velocity field retains its strain rate. Only the cut piece's
        // material histories need copying, even after long guide passages.
        let left_rate = fraction * parent.rest_rate;
        let children = [
            RopeCell {
                rest_m: cut,
                single_state: parent.single_state,
                rest_rate: left_rate,
                kg: mass[0].kg,
            },
            RopeCell {
                rest_m: parent.rest_m - cut,
                single_state: parent.single_state,
                rest_rate: parent.rest_rate - left_rate,
                kg: mass[1].kg,
            },
        ];
        for (i, (a, b)) in [(&bodies[0], &middle), (&middle, &bodies[1])]
            .into_iter()
            .enumerate()
        {
            let load = rope.force_from_parts(a, b, children[i], &parts[i])?;
            if !load.on_a_n.is_finite() {
                return Err(StepError::NonFiniteLoad);
            }
        }
        let rope = &mut self.ropes[id.0];
        let mut cells = rope.cells.clone();
        cells.splice(index..=index, children);
        let pos = |at: &super::Attachment| at.body.lookup(&self.slots).unwrap().centre.position_m;
        let positions = rope.nodes[..=index]
            .iter()
            .map(pos)
            .chain(std::iter::once(position))
            .chain(rope.nodes[index + 1..].iter().map(pos));
        rope.material
            .bends
            .prepare(|i| cells[i].rest_m.midpoint(cells[i + 1].rest_m), positions)?;

        // Allocate the handle only after the load and curvature checks. A failed
        // split leaves even the next free body slot available for the retry.
        let node = self.add_moving(middle_kg, position, velocity);
        self.slots[node.slot].body = Some(middle);
        for (at, body) in ends.into_iter().zip(bodies) {
            self.slots[at.body_id().slot].body = Some(body);
        }
        let rope = &mut self.ropes[id.0];
        rope.cells = cells;
        rope.sections.splice(index..=index, parts);
        rope.start_strains.insert(index, 0.0);
        rope.nodes.insert(index + 1, node.centre());
        rope.material.bends.accept();
        Ok(RopeSplit {
            node,
            support_impulses_n_s: impulses,
        })
    }
}
