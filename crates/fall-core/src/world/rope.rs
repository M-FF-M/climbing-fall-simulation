//! A mesh of point masses linked by axial rope pieces.
//! Unloaded length sets material strain. Node masses may come from the line
//! density of a straight rope or from a resolved mesh.

use super::guide_friction::GuideTravel;
use super::passage::RopeCell;
use super::{
    Attachment, BendSample, Body, DampingSample, PointState, RopeMaterial, SegmentHistory,
    StepError, StepForces, World,
};
use super::{MaterialSection, SegmentDamping, sections};
use crate::vec3::Vec3;

mod merge;
pub use merge::RopeMerge;
mod split;
pub use split::RopeSplit;

/// Identifies a rope within the world that created it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RopeId(pub(super) usize);

/// One initial material interval between consecutive spatial nodes.
#[derive(Clone, Copy, Debug)]
pub struct RopePieceInput {
    /// Unloaded length (m). Current length comes from the two node positions.
    pub rest_length_m: f64,
    /// Mass (kg) assigned to the preceding and following node, respectively.
    /// A fixed eye can carry zero even when it divides a material segment.
    pub end_mass_kg: [f64; 2],
}

/// Pieces in one span share coefficients and evolve independently.
#[derive(Clone)]
pub struct SegmentedRope {
    pub(super) draining: bool, // freeze the final tail strain up to its terminal remap
    pub(super) nodes: Vec<Attachment>,
    // Sampled while assembling the forces, then reused for the material update.
    pub(super) start_strains: Vec<f64>,
    // Reference lengths immediately after any zero-time mesh change.
    pub(super) rezoned_rest_m: Vec<f64>,
    /// Nominal unloaded spacing for remeshing (m). Individual pieces may differ.
    pub piece_rest_m: f64,
    pub(super) cells: Vec<RopeCell>,
    pub(super) trial_cells: Vec<RopeCell>,
    // Guide passage at the first and last attachment during this trial.
    pub(super) trial_feed: [GuideTravel; 2],
    pub(super) sections: Vec<Vec<MaterialSection>>,
    pub(super) trial_sections: Vec<Vec<MaterialSection>>,
    pub(super) material: RopeMaterial,
}

/// Instantaneous quantities from the accepted geometry and material state.
pub struct SegmentSample {
    /// Current unloaded length assigned to this piece (m).
    pub rest_length_m: f64,
    /// Mass of this piece (kg), including its shares on both nodes.
    pub mass_kg: f64,
    /// Extension divided by unloaded piece length.
    pub strain: f64,
    /// Signed material force (N), including compression. Add `damping.stretch_force_n`
    /// for the total axial load. Positive pulls the ends together.
    pub axial_force_n: f64,
    /// Tensile part of the material force (N), zero while pushing.
    pub tension_n: f64,
    /// Axial elastic energy (J), including compression. Bending energy belongs to joints.
    pub stored_energy_j: f64,
    /// State at the unloaded midpoint. For a heterogeneous piece inspect
    /// every section with [`SegmentedRope::material_sections`].
    pub history: SegmentHistory,
    /// Additional velocity-dependent forces and their loss rates, sampled at the same instant.
    pub damping: DampingSample,
}

/// One oriented piece at the instant of force assembly. A guide samples this
/// same calculation at the last piece of one span and the first of the next.
#[derive(Default)]
pub(super) struct PieceForce {
    pub(super) strain: f64,
    pub(super) axis: Vec3,
    pub(super) signed_axial_n: f64,
    pub(super) on_a_n: Vec3,
}

/// Subtract positions in rope order. Compression and velocity projections need a defined axis.
fn geometry(
    a: Vec3,
    b: Vec3,
    rest_m: f64,
    needs_axis: bool,
) -> Result<(f64, Option<Vec3>), StepError> {
    let span = b - a;
    if !span.is_finite() {
        return Err(StepError::NonFiniteMotion);
    }
    let (length, direction) = span.length_and_direction();
    if needs_axis && direction.is_none() {
        return Err(StepError::UndefinedRopeAxis);
    }
    let strain = (length - rest_m) / rest_m;
    if !strain.is_finite() {
        return Err(StepError::NonFiniteMotion);
    }
    Ok((strain, direction))
}

impl World {
    /// Join two distinct live bodies with a straight rope. Interpolate the
    /// positions and velocities of the internal nodes between its endpoints.
    /// Each piece gives half its unloaded mass to each neighbour. Multiple
    /// ropes may consequently contribute inertia to the same moving harness.
    ///
    /// A catalogue `material_law()` starts recovered and uses the reference
    /// compression and bending stiffnesses. Pass a [`RopeMaterial`] to set them, or a
    /// [`crate::sls::StandardLinearSolid`] for an initially equilibrated signed SLS.
    /// Returns None for invalid geometry or masses, including coincident nodes
    /// where compression, bending or damping needs a tangent, before changing any body.
    pub fn add_straight_rope(
        &mut self,
        ends: [Attachment; 2],
        rest_m: f64,
        density_kg_m: f64,
        count: usize,
        law: impl Into<RopeMaterial>,
    ) -> Option<RopeId> {
        let [a, b] = ends;
        if a == b
            || count == 0
            || !rest_m.is_finite()
            || rest_m <= 0.0
            || !density_kg_m.is_finite()
            || density_kg_m <= 0.0
        {
            return None;
        }
        let start = self.attachment_state(a)?;
        let end = self.attachment_state(b)?;
        let piece_rest_m = rest_m / count as f64;
        let mass = density_kg_m * piece_rest_m;
        if mass * 0.5 == 0.0 || !(rest_m * density_kg_m).is_finite() {
            return None;
        }
        let mut interior = Vec::new();
        interior.try_reserve_exact(count - 1).ok()?;
        for i in 1..count {
            let t = i as f64 / count as f64;
            let state = PointState {
                position_m: start.position_m * (1.0 - t) + end.position_m * t,
                velocity_m_s: start.velocity_m_s * (1.0 - t) + end.velocity_m_s * t,
            };
            interior.push((state, mass));
        }
        self.add_shaped_rope(ends.map(|at| (at, mass * 0.5)), rest_m, &interior, law)
    }

    /// Build equal unloaded pieces along supplied 3D positions. The initial
    /// directions and strains come from this geometry. The reference length
    /// of each piece is the total unloaded length (m) divided by the piece count.
    /// A signed SLS starts equilibrated at each piece's actual strain.
    ///
    /// Each tuple supplies one node's share of rope mass (kg). Interior shares
    /// must be positive. An end may carry zero, e.g. when a captured mesh
    /// assigned its half-piece to the neighbour of a prescribed fixture.
    /// Validate the entire mesh before registering nodes or changing end masses.
    pub fn add_shaped_rope(
        &mut self,
        ends: [(Attachment, f64); 2],
        rest_m: f64,
        interior: &[(PointState, f64)],
        law: impl Into<RopeMaterial>,
    ) -> Option<RopeId> {
        let count = interior.len().checked_add(1)?;
        let piece_rest_m = rest_m / count as f64;
        // Partition the supplied nodal lumps among pieces. Fill each piece
        // to the mean mass where possible, including meshes whose end share
        // was assigned to the adjacent mobile node. Keep every supplied kg.
        let lumps = interior.iter().map(|(_, m)| *m).chain([ends[1].1]);
        let scaled = |m| m / count as f64;
        let mean = scaled(ends[0].1) + lumps.clone().map(scaled).sum::<f64>();
        let mut left = ends[0].1;
        let pieces = lumps.enumerate().map(|(i, lump)| {
            let right = if i + 1 == count {
                lump
            } else {
                (mean - left).clamp(0.0, lump)
            };
            let end_mass_kg = [left, right];
            left = lump - right;
            RopePieceInput {
                rest_length_m: piece_rest_m,
                end_mass_kg,
            }
        });
        self.build_rope_mesh(ends, piece_rest_m, interior, pieces, law)
    }

    /// Construct a resolved span, preserving the unloaded length and both nodal
    /// mass shares of each piece. Endpoints keep their existing hardware mass.
    /// Each interior node receives the two adjacent shares and its supplied
    /// velocity. Material memory starts as in [`World::add_shaped_rope`].
    /// The nominal spacing sets later remeshing thresholds. It need not divide
    /// the span evenly, particularly where a guide cuts a material segment.
    /// Invalid geometry, lengths, masses or counts leave the world untouched.
    pub fn add_resolved_rope(
        &mut self,
        ends: [Attachment; 2],
        nominal_piece_m: f64,
        interior: &[PointState],
        pieces: &[RopePieceInput],
        law: impl Into<RopeMaterial>,
    ) -> Option<RopeId> {
        if pieces.len() != interior.len().checked_add(1)? {
            return None;
        }
        let ends = [
            (ends[0], pieces.first()?.end_mass_kg[0]),
            (ends[1], pieces.last()?.end_mass_kg[1]),
        ];
        let interior: Vec<_> = interior
            .iter()
            .zip(pieces.windows(2))
            .map(|(&state, pair)| (state, pair[0].end_mass_kg[1] + pair[1].end_mass_kg[0]))
            .collect();
        self.build_rope_mesh(
            ends,
            nominal_piece_m,
            &interior,
            pieces.iter().copied(),
            law,
        )
    }

    fn build_rope_mesh(
        &mut self,
        ends: [(Attachment, f64); 2],
        piece_rest_m: f64,
        interior: &[(PointState, f64)],
        pieces: impl Iterator<Item = RopePieceInput>,
        law: impl Into<RopeMaterial>,
    ) -> Option<RopeId> {
        let [(a, _), (b, _)] = ends;
        if a == b || !piece_rest_m.is_finite() || piece_rest_m <= 0.0 {
            return None;
        }
        for (at, share) in ends {
            let body = self.body(at.body_id())?;
            if share < 0.0
                || !(body.mass_kg.unwrap_or(0.0) + share).is_finite()
                || !(body.rope_mass_kg + share).is_finite()
            {
                return None;
            }
        }
        let start = self.attachment_state(a)?;
        let end = self.attachment_state(b)?;
        let count = interior.len().checked_add(1)?;
        if interior
            .iter()
            .any(|(s, m)| !m.is_finite() || *m <= 0.0 || !s.velocity_m_s.is_finite())
        {
            return None;
        }
        let mut nodes = Vec::new();
        nodes.try_reserve_exact(count.checked_add(1)?).ok()?;
        let mut material = law.into();
        let id = RopeId(self.ropes.len());
        let mut sections = Vec::with_capacity(count);
        let positions = std::iter::once(start.position_m)
            .chain(interior.iter().map(|(s, _)| s.position_m))
            .chain(std::iter::once(end.position_m));
        let mut cells = Vec::with_capacity(count);
        let mut previous = start.position_m;
        for (i, (piece, next)) in pieces.zip(positions.clone().skip(1)).enumerate() {
            let r = piece.rest_length_m;
            let kg = piece.end_mass_kg;
            if !r.is_finite()
                || r <= 0.0
                || kg.iter().any(|&m| m < 0.0)
                || !(kg[0] + kg[1]).is_finite()
            {
                return None;
            }
            let (strain, _) = geometry(previous, next, r, material.needs_axis()).ok()?;
            let mut section = material.section((id, i), r, strain);
            section.kg = kg;
            sections.push(vec![section]);
            cells.push(RopeCell {
                rest_m: r,
                kg,
                ..RopeCell::default()
            });
            previous = next;
        }
        material
            .bends
            .prepare(|i| cells[i].rest_m.midpoint(cells[i + 1].rest_m), positions)
            .ok()?;
        material.bends.accept();
        nodes.push(a);
        for &(state, mass) in interior {
            let id = self.add_moving(mass, state.position_m, state.velocity_m_s);
            self.slots[id.slot].body.as_mut().unwrap().rope_mass_kg = mass;
            nodes.push(id.centre());
        }
        nodes.push(b);
        for (at, share) in ends {
            let body = self.slots[at.body.slot].body.as_mut().unwrap();
            body.rope_mass_kg += share;
            if let Some(total) = &mut body.mass_kg {
                *total += share;
            }
        }
        self.ropes.push(SegmentedRope {
            draining: false,
            nodes,
            start_strains: vec![0.0; count],
            rezoned_rest_m: Vec::new(),
            piece_rest_m,
            cells,
            trial_feed: [GuideTravel::default(); 2],
            trial_cells: Vec::new(),
            sections,
            trial_sections: Vec::new(),
            material,
        });
        Some(id)
    }

    /// Read the mesh, including its endpoint handles in rope order.
    pub fn rope(&self, id: RopeId) -> Option<&SegmentedRope> {
        self.ropes.get(id.0).filter(|r| !r.nodes.is_empty())
    }

    /// Read one piece at the current instant, using its two accepted node positions.
    pub fn segment_sample(&self, id: RopeId, index: usize) -> Option<SegmentSample> {
        let rope = self.rope(id)?;
        let pair = rope.nodes.get(index..)?.get(..2)?;
        let a = self.body(pair[0].body_id())?;
        let b = self.body(pair[1].body_id())?;
        let cell = rope.cells[index];
        if cell.rest_m == 0.0 {
            return None;
        }
        let sections = &rope.sections[index];
        let (strain, _, damping) = rope.piece_load_geometry(a, b, cell, sections).ok()?;
        let axial_force_n = sections::force_n(sections, cell.rest_m, strain);
        let mut midpoint = 0.5 * cell.rest_m;
        let middle = sections.iter().find(|s| {
            midpoint -= s.rest_length_m;
            midpoint <= 0.0
        })?;
        Some(SegmentSample {
            rest_length_m: cell.rest_m,
            mass_kg: cell.kg.iter().sum(),
            strain,
            damping,
            axial_force_n,
            tension_n: axial_force_n.max(0.0),
            history: middle.history(),
            stored_energy_j: sections.iter().map(|s| s.energy_j(strain)).sum(),
        })
    }
}

impl SegmentedRope {
    /// Accepted material intervals, ordered from the first node towards the last.
    pub fn material_sections(&self, piece: usize) -> Option<&[MaterialSection]> {
        self.sections.get(piece).map(Vec::as_slice)
    }

    fn needs_axis(&self, sections: &[MaterialSection]) -> bool {
        self.material.damping != SegmentDamping::OFF
            || sections.iter().any(|s| s.axial.needs_axis())
    }

    /// Sampling and force assembly use the same positions, velocities and mobility.
    fn piece_load_geometry(
        &self,
        a: &Body,
        b: &Body,
        cell: RopeCell,
        sections: &[MaterialSection],
    ) -> Result<(f64, Vec3, DampingSample), StepError> {
        let (strain, direction) = geometry(
            a.centre.position_m,
            b.centre.position_m,
            cell.rest_m,
            self.needs_axis(sections),
        )?;
        // Only a slack tension-only piece with damping off can reach zero length.
        let axis = direction.unwrap_or(Vec3::ZERO);
        let feed_speed = (1.0 + strain) * cell.rest_rate;
        let damping = self
            .material
            .damping
            .sample(a, b, axis, cell.rest_m, feed_speed);
        Ok((strain, axis, damping))
    }

    /// Endpoints and internal mesh nodes in order. During guide passage an
    /// interior node may move along the material. Track a particular section
    /// of rope by its [`MaterialSection::origin`].
    pub fn nodes(&self) -> &[Attachment] {
        &self.nodes
    }

    /// Bending energy and forces at an interior node, numbered in rope order
    /// starting at 1. Endpoints have free tangents and carry no bending joint.
    pub fn bend_sample(&self, node_index: usize) -> Option<BendSample> {
        (1..self.nodes.len() - 1)
            .contains(&node_index)
            .then(|| self.material.bends.sample(node_index - 1))
    }

    pub(super) fn piece_force(
        &self,
        i: usize,
        a: &Body,
        b: &Body,
    ) -> Result<PieceForce, StepError> {
        self.force_from_parts(a, b, self.cells[i], &self.sections[i])
    }

    /// Also used to validate the two proposed children before accepting a split.
    fn force_from_parts(
        &self,
        a: &Body,
        b: &Body,
        cell: RopeCell,
        parts: &[MaterialSection],
    ) -> Result<PieceForce, StepError> {
        if cell.rest_m == 0.0 {
            return Ok(PieceForce::default()); // the empty tail has no material law
        }
        let (strain, axis, damping) = self.piece_load_geometry(a, b, cell, parts)?;
        let signed_axial_n =
            sections::force_n(parts, cell.rest_m, strain) + damping.stretch_force_n;
        Ok(PieceForce {
            strain,
            axis,
            signed_axial_n,
            on_a_n: axis * signed_axial_n + damping.transverse_force_on_a_n,
        })
    }

    pub(super) fn add_forces(
        &mut self,
        forces: &mut StepForces<'_>,
        terminal_force: Option<Vec3>,
    ) -> Result<(), StepError> {
        self.rezoned_rest_m.clear();
        self.trial_sections.clone_from(&self.sections);
        for (i, pair) in self.nodes.windows(2).enumerate() {
            let load = self.piece_force(i, forces.body(pair[0])?, forces.body(pair[1])?)?;
            self.start_strains[i] = load.strain;
            forces.add_force_pair(pair[0], pair[1], terminal_force.unwrap_or(load.on_a_n))?;
        }
        self.material.bends.add_forces(&self.nodes, forces)
    }

    pub(super) fn prepare_step(
        &mut self,
        dt_s: f64,
        fraction: f64,
        position: impl Fn(Attachment) -> Vec3,
    ) -> Result<(), StepError> {
        // A midstep impact sees the unloaded length reached at that instant.
        // Friction can stop or reverse the feed between the two step boundaries.
        let rest = |i: usize| {
            let start = self
                .rezoned_rest_m
                .get(i)
                .copied()
                .unwrap_or(self.cells[i].rest_m);
            match self.trial_cells.get(i) {
                Some(cell) if fraction == 1.0 => cell.rest_m,
                Some(cell) => {
                    let mut r = start + (cell.rest_m - start) * fraction;
                    if i == 0 {
                        r += self.trial_feed[0].drift_correction(fraction);
                    }
                    if i + 1 == self.cells.len() {
                        r -= self.trial_feed[1].drift_correction(fraction);
                    }
                    r
                }
                None => start,
            }
        };
        for (i, pair) in self.nodes.windows(2).enumerate() {
            if rest(i) == 0.0 {
                continue;
            }
            if self.draining {
                let strain = self.start_strains[i];
                for s in &mut self.trial_sections[i] {
                    s.advance(strain, strain, dt_s);
                }
                continue;
            }
            let (end, _) = geometry(
                position(pair[0]),
                position(pair[1]),
                rest(i),
                self.needs_axis(&self.trial_sections[i]),
            )?;
            let start = self.start_strains[i];
            if dt_s > 0.0 && !((end - start) / dt_s).is_finite() {
                return Err(StepError::NonFiniteMotion);
            }
            for section in &mut self.trial_sections[i] {
                section.advance(start, end, dt_s);
            }
            self.start_strains[i] = end;
        }
        if self.draining {
            return Ok(());
        }
        self.material.bends.prepare(
            |i| rest(i).midpoint(rest(i + 1)),
            self.nodes.iter().copied().map(position),
        )
    }

    pub(super) fn accept_step(&mut self) {
        std::mem::swap(&mut self.sections, &mut self.trial_sections);
        self.material.bends.accept();
        if !self.trial_cells.is_empty() {
            std::mem::swap(&mut self.cells, &mut self.trial_cells);
        }
    }
}
