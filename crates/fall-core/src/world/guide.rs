//! A point carabiner connects the ends of two meshed spans of one routed rope.
//! Each span already applies its force to that body during the world step.
//! See the force polygon and turning angle in `docs/physics/rope-guides.tex`.

use super::{
    Attachment, GuideFriction, GuidePassage, RopeEndKind, RopeId, SegmentedRope, World,
    guide_friction::GuideStep,
};
use crate::vec3::Vec3;

/// Stable index of an ordered rope path within the world that created it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RopePathId(pub(super) usize);

/// Spatial mesh policy. Fixed, split-only and ordinary coarsening reproduce
/// the three reference experiments. Adaptive also repairs unstable short pieces.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GuideMesh {
    Fixed,
    SplitOnly,
    Ordinary,
    Adaptive,
}

/// Spans follow the material from one rope end to the other. Guide i is the
/// shared attachment of spans i and i+1. Their adjacent tangents determine
/// the rope's elastic turn through the eye and the wrap angle for friction.
#[derive(Clone)]
pub struct RopePath {
    pub(super) contact_m: Option<f64>,
    pub(super) mesh: GuideMesh,
    pub(super) uniform_law: bool,
    pub(super) spans: Vec<RopeId>,
    pub(super) ends: [RopeEndKind; 2],
    pub(super) passage: Vec<GuidePassage>,
    pub(super) friction: Vec<GuideFriction>,
    pub(super) trial_passage: Vec<GuideStep>,
}

impl RopePath {
    /// Spatial meshes in traversal order. Material sections can cross their shared guides.
    pub fn spans(&self) -> &[RopeId] {
        &self.spans
    }

    /// End conditions in traversal order, first the start, then the finish.
    pub fn ends(&self) -> [RopeEndKind; 2] {
        self.ends
    }

    /// Accepted material displacement, speed and frictional work at guide i.
    pub fn passage(&self, i: usize) -> Option<GuidePassage> {
        self.passage.get(i).copied()
    }
}

/// Load from the piece immediately beside the guide, in world coordinates.
#[derive(Clone, Copy, Debug)]
pub struct GuideStrand {
    /// Unit vector from the guide towards the nearest node on this strand.
    /// Zero for a coincident slack piece with no defined direction.
    pub outward: Vec3,
    /// Pull in N, the positive part of the signed material and axial damping sum.
    pub tension_n: f64,
    /// Current length divided by unloaded length of the adjacent piece.
    pub stretch_ratio: f64,
    /// Force from this span on the guide (N), including compression,
    /// transverse damping and the nearest bending joint inside the span.
    pub force_on_guide_n: Vec3,
}

/// Instantaneous rope loads on one visit to a fixed or moving guide.
#[derive(Clone, Copy, Debug)]
pub struct GuideSample {
    /// The shared carabiner body receives both strand forces.
    pub attachment: Attachment,
    /// Elastic force (N) on this eye from turns through it and neighbouring
    /// eyes sharing a single-piece span. Excluded from capstan tension.
    pub guide_bending_n: Vec3,
    /// Incoming strand first, outgoing strand second in rope traversal order.
    pub strands: [GuideStrand; 2],
}

impl GuideSample {
    /// Deflection in radians along the route, from zero straight through to
    /// π at a reversal. atan2 resolves small angles through their sine.
    /// A zero-length adjacent piece leaves the angle undefined.
    pub fn turning_angle_rad(&self) -> Option<f64> {
        let incoming = -self.strands[0].outward;
        let outgoing = self.strands[1].outward;
        if incoming == Vec3::ZERO || outgoing == Vec3::ZERO {
            return None;
        }
        let sine = incoming.cross(outgoing).length_and_direction().0;
        Some(sine.atan2(incoming.dot(outgoing)))
    }

    /// Vector sum of the tensile pulls (N). With equal tensions T its
    /// magnitude is 2 T sin(θ/2), where θ is the turning angle.
    pub fn tension_resultant_n(&self) -> Vec3 {
        let [a, b] = self.strands;
        a.outward * a.tension_n + b.outward * b.tension_n
    }

    /// Smooth force (N) delivered by this rope at this visit. Gravity, a
    /// sling impulse and any other rope on the same body have their own loads.
    pub fn rope_force_n(&self) -> Vec3 {
        self.strands[0].force_on_guide_n + self.strands[1].force_on_guide_n + self.guide_bending_n
    }
}

impl World {
    /// Register a path tied to its two endpoint bodies. A path with a free
    /// tip or stopper uses [`World::add_rope_path_with_ends`].
    pub fn add_rope_path(&mut self, spans: &[RopeId]) -> Option<RopePathId> {
        self.add_rope_path_with_ends(spans, [RopeEndKind::Tied; 2])
    }

    /// Register existing straight or shaped spans in route order. Build each
    /// mesh in that direction, ending at the attachment where the next begins.
    /// A single span has zero guides. Each span may occur in just one path.
    /// Empty, disconnected or reused spans return None before registration.
    /// Each visit starts frictionless. Use [`World::set_guide_friction`] to
    /// configure an individual carabiner. Bending uses the rope's rigidity and
    /// the route's bearing length (see [`World::set_guide_contact_length`]).
    /// The end conditions describe hardware at the existing outer nodes.
    pub fn add_rope_path_with_ends(
        &mut self,
        spans: &[RopeId],
        ends: [RopeEndKind; 2],
    ) -> Option<RopePathId> {
        if spans.is_empty() {
            return None;
        }
        let mut previous_end = None;
        for (i, &id) in spans.iter().enumerate() {
            let nodes = self.rope(id)?.nodes();
            if previous_end.is_some_and(|end| end != nodes[0])
                || spans[..i].contains(&id)
                || self.rope_paths.iter().any(|path| path.spans.contains(&id))
            {
                return None;
            }
            previous_end = nodes.last().copied();
        }
        let id = RopePathId(self.rope_paths.len());
        // All future feed comes from this route. A different axial law can
        // later reach even a presently homogeneous pair. Keep the ordered
        // sections wherever a physical splice may pass through a guide.
        let mut sections = spans
            .iter()
            .flat_map(|id| self.ropes[id.0].sections.iter().flatten());
        let uniform_law = sections
            .next()
            .is_some_and(|first| sections.all(|s| first.axial.same_law(&s.axial)));
        self.rope_paths.push(RopePath {
            contact_m: Some(0.02),
            mesh: if spans.len() > 1 {
                GuideMesh::Adaptive
            } else {
                GuideMesh::Fixed
            },
            uniform_law,
            spans: spans.to_vec(),
            ends,
            passage: vec![GuidePassage::default(); spans.len() - 1],
            friction: vec![GuideFriction::default(); spans.len() - 1],
            trial_passage: Vec::new(),
        });
        Some(id)
    }

    /// Select the historical split-only or fixed-node reference experiment.
    pub fn set_guide_splitting(&mut self, path: RopePathId, enabled: bool) -> Option<()> {
        self.set_guide_mesh(
            path,
            if enabled {
                GuideMesh::SplitOnly
            } else {
                GuideMesh::Fixed
            },
        )
    }

    /// Threaded paths start adaptive and keep their policy after release.
    /// Routes with different axial laws retain ordered splice transport and
    /// subdivision in adaptive mode. Ordinary homogenizing merges are skipped.
    pub fn set_guide_mesh(&mut self, path: RopePathId, mesh: GuideMesh) -> Option<()> {
        let route = self.rope_paths.get_mut(path.0)?;
        route.mesh = mesh;
        if mesh != GuideMesh::Adaptive {
            self.split_windows
                .retain(|w| !route.spans.contains(&w.span));
        }
        Some(())
    }

    /// Set the coefficients of visit i on this path. Its material position,
    /// speed and accumulated work carry over when the coefficients change.
    pub fn set_guide_friction(
        &mut self,
        path: RopePathId,
        i: usize,
        friction: GuideFriction,
    ) -> Option<()> {
        *self.rope_paths.get_mut(path.0)?.friction.get_mut(i)? = friction;
        Some(())
    }

    /// Retrieve the ordered meshes of a registered path.
    pub fn rope_path(&self, id: RopePathId) -> Option<&RopePath> {
        self.rope_paths.get(id.0)
    }

    /// Sample the instantaneous strand loads at the accepted geometry and
    /// velocities. The implicit terminal kick averages force over its interval.
    /// An absent guide or an unrepresentable force returns None.
    pub fn guide_sample(&self, path: RopePathId, i: usize) -> Option<GuideSample> {
        let mut sample = self.strand_sample(path, i)?;
        let route = self.rope_path(path)?;
        if route.contact_m.is_some() {
            let [a, b] = [route.spans[i], route.spans[i + 1]];
            let mut bending = self.guide_bend_sample(path, i)?.forces_n[1];
            if self.ropes[a.0].cells.len() == 1 && i > 0 {
                bending = bending + self.guide_bend_sample(path, i - 1)?.forces_n[2];
            }
            if self.ropes[b.0].cells.len() == 1 && i + 1 < route.passage.len() {
                bending = bending + self.guide_bend_sample(path, i + 1)?.forces_n[0];
            }
            sample.guide_bending_n = bending;
        }
        sample.rope_force_n().is_finite().then_some(sample)
    }

    /// Friction and terminal passage use strand tensions and directions.
    /// The elastic eye moment does no frictional work in that calculation.
    pub(super) fn strand_sample(&self, path: RopePathId, i: usize) -> Option<GuideSample> {
        let pair = self.rope_path(path)?.spans.get(i..)?.get(..2)?;
        let [before, after] = [self.rope(pair[0])?, self.rope(pair[1])?];
        let guide = after.nodes()[0];
        let mut sample = GuideSample {
            attachment: guide,
            guide_bending_n: Vec3::ZERO,
            strands: [
                self.guide_strand(before, guide)?,
                self.guide_strand(after, guide)?,
            ],
        };
        for seat in &self.seats {
            if seat.hit.path == path && seat.index(self.rope_path(path)?) == i {
                let side = seat.side();
                let inner = sample.strands[1 - side];
                sample.strands[side] = GuideStrand {
                    outward: seat.normal,
                    force_on_guide_n: seat.normal * inner.tension_n,
                    ..inner
                };
            }
        }
        (sample.tension_resultant_n().is_finite() && sample.rope_force_n().is_finite())
            .then_some(sample)
    }

    fn guide_strand(&self, span: &SegmentedRope, guide: Attachment) -> Option<GuideStrand> {
        let nodes = span.nodes();
        // Only the nearest piece and (if present) the nearest interior
        // bending joint apply force at this end. A one-piece span has no joint.
        let (piece, sign, joint, corner) = if nodes[0] == guide {
            (0, 1.0, 1, 0)
        } else {
            let last_piece = nodes.len() - 2;
            (last_piece, -1.0, last_piece, 2)
        };
        let a = self.body(nodes[piece].body_id())?;
        let b = self.body(nodes[piece + 1].body_id())?;
        let load = span.piece_force(piece, a, b).ok()?;
        let bending = span
            .bend_sample(joint)
            .map_or(Vec3::ZERO, |s| s.forces_n[corner]);
        Some(GuideStrand {
            outward: load.axis * sign,
            tension_n: load.signed_axial_n.max(0.0),
            stretch_ratio: 1.0 + load.strain,
            force_on_guide_n: load.on_a_n * sign + bending,
        })
    }
}
