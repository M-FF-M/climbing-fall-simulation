//! Bodies and their attachment points in one 3D world. Connections keep an
//! attachment handle and read the body's current state through the world.
//! See the shared harness example in `docs/physics/world-bodies.tex`.

use crate::vec3::Vec3;
use std::collections::BTreeMap;

mod axial;
pub use axial::{RopeMaterial, SegmentHistory};
mod bending;
pub use bending::BendSample;
mod constraints;
pub use constraints::{ConstraintEvent, EventSource};
mod damping;
pub use damping::{DampingSample, SegmentDamping};
mod guide;
mod guide_bend;
pub use guide::{GuideMesh, GuideSample, GuideStrand, RopePath, RopePathId};
mod guide_friction;
pub use guide_friction::{GuideFriction, GuidePassage};
mod adaptive;
mod refinement;
mod stability;
pub use stability::ForcedMerge;
mod terminal_interval;
mod terminal_kick;
pub use terminal_kick::TerminalKick;
mod coarsening;
mod passage;
mod plane;
pub mod recording;
mod remesh;
pub use plane::{Plane, PlaneContact, PlaneId, SurfaceQuery};
mod rope;
pub use rope::{RopeId, RopeMerge, RopePieceInput, RopeSplit, SegmentSample, SegmentedRope};
mod rope_end;
pub use rope_end::{PathEnd, RopeEndArrival, RopeEndKind};
mod sections;
mod settling;
pub use sections::MaterialSection;
mod sling;
pub use sling::{SlingId, SlingLoad, StaticSling};
mod step;
pub use step::{StepError, StepForces};

/// Identifies a body for its lifetime in the world that created it. The
/// generation distinguishes successive occupants of the same storage slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyId {
    slot: usize,
    generation: u64,
}

impl BodyId {
    /// Both fixed points and moving point masses expose their centre.
    pub fn centre(self) -> Attachment {
        Attachment { body: self }
    }

    fn lookup(self, slots: &[Slot]) -> Option<&Body> {
        slots
            .get(self.slot)
            .filter(|s| s.generation == self.generation)?
            .body
            .as_ref()
    }
}

/// A point on a body where a rope or sling can connect. For the present
/// point bodies every attachment coincides with the centre. Keeping the
/// point distinct from the body ID leaves room for offsets on future links.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attachment {
    body: BodyId,
}

impl Attachment {
    /// The world-owned body that would receive a force at this point.
    pub fn body_id(self) -> BodyId {
        self.body
    }
}

/// Position and velocity at the same instant, in the world axes of [`Vec3`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointState {
    /// Position relative to the scenario's origin, in metres.
    pub position_m: Vec3,
    /// Translational velocity in metres per second.
    pub velocity_m_s: Vec3,
}

/// One world-owned point. Connections to it all share this one state.
#[derive(Clone, Debug)]
pub struct Body {
    /// Total inertial mass in kg for a moving point, including its rope share.
    /// A fixed support has prescribed position and carries `None` here.
    pub mass_kg: Option<f64>,
    /// Rope mass lumped at this point (kg). At a fixed support its weight
    /// contributes to the reaction even though the point cannot accelerate.
    pub rope_mass_kg: f64,
    /// Current kinematics of the centre.
    pub centre: PointState,
    /// Smooth force (N) for the first kick of the last accepted step, including
    /// the interval-mean force of any implicitly stepped terminal piece and
    /// the weight of the mass carried here. Zero until the first force evaluation.
    pub applied_force_n: Vec3,
    /// Net constraint impulse on this point (N·s) in the last positive-duration
    /// step. Includes sling pulls, plane pushes and rope momentum received at a fixture.
    pub constraint_impulse_n_s: Vec3,
}

#[derive(Clone)]
struct Slot {
    generation: u64,
    body: Option<Body>,
}

/// Owns the bodies for one simulation. Body and attachment handles are local
/// to that world. Setup resolves a name such as `climber.harness` once.
/// A connection can then keep the handle and use direct slot lookup.
#[derive(Clone, Default)]
pub struct World {
    slots: Vec<Slot>,
    vacant: Vec<usize>,
    named: BTreeMap<String, Attachment>,
    // Reuse trial storage across substeps. Only accepted values reach a body.
    trial: Vec<step::TrialBody>,
    ropes: Vec<SegmentedRope>,
    rope_paths: Vec<RopePath>,
    // Physical seconds until the next optional short-piece inspection.
    merge_wait_s: f64,
    forced_merges: Vec<ForcedMerge>,
    step_intervals_s: Vec<f64>,
    split_windows: Vec<refinement::SplitWindow>,
    end_events: Vec<RopeEndArrival>,
    seats: Vec<rope_end::EndSeat>,
    // Incoming material is deposited after all donors have been checked.
    passage_deposits: Vec<(RopeId, usize, passage::RopeCell)>,
    section_deposits: Vec<(RopeId, usize, bool, MaterialSection)>,
    slings: Vec<StaticSling>,
    planes: Vec<Plane>,
    contacts: Vec<PlaneContact>,
    trial_contacts: Vec<PlaneContact>,
    constraints: Vec<constraints::Constraint>,
    events: Vec<ConstraintEvent>,
    trial_events: Vec<ConstraintEvent>,
}

impl World {
    /// An empty world, before placement of bodies or connections.
    pub fn new() -> Self {
        Self::default()
    }

    /// Place a support at rest, for example a bolt. A fixture driver can
    /// later prescribe its motion with [`StepForces::prescribe_support`].
    ///
    /// # Panics
    /// All coordinates must be finite.
    pub fn add_fixed(&mut self, position_m: Vec3) -> BodyId {
        self.insert(None, position_m, Vec3::ZERO)
    }

    /// Place a moving point mass with the given initial position and velocity.
    /// A moving point may start at rest.
    ///
    /// # Panics
    /// The mass must be finite and positive, and both vectors must be finite.
    pub fn add_moving(&mut self, mass_kg: f64, position_m: Vec3, velocity_m_s: Vec3) -> BodyId {
        assert!(mass_kg.is_finite() && mass_kg > 0.0);
        self.insert(Some(mass_kg), position_m, velocity_m_s)
    }

    fn insert(&mut self, mass_kg: Option<f64>, position_m: Vec3, velocity_m_s: Vec3) -> BodyId {
        assert!(position_m.is_finite() && velocity_m_s.is_finite());
        let index = self.vacant.pop().unwrap_or_else(|| {
            self.slots.push(Slot {
                generation: 0,
                body: None,
            });
            self.slots.len() - 1
        });
        let slot = &mut self.slots[index];
        slot.body = Some(Body {
            mass_kg,
            rope_mass_kg: 0.0,
            applied_force_n: Vec3::ZERO,
            constraint_impulse_n_s: Vec3::ZERO,
            centre: PointState {
                position_m,
                velocity_m_s,
            },
        });
        BodyId {
            slot: index,
            generation: slot.generation,
        }
    }

    /// Read a live body. Removing a different body leaves this ID valid.
    pub fn body(&self, id: BodyId) -> Option<&Body> {
        id.lookup(&self.slots)
    }

    /// Read the current position and velocity of the attachment. For a point
    /// mass they equal the centre state. A removed endpoint returns `None`.
    pub fn attachment_state(&self, attachment: Attachment) -> Option<PointState> {
        Some(self.body(attachment.body)?.centre)
    }

    /// Bind a nonempty scenario name to a live point. Multiple names may
    /// refer to the same point. An occupied name, an empty name or a stale
    /// handle returns false and leaves existing bindings intact.
    pub fn name_attachment(&mut self, name: &str, attachment: Attachment) -> bool {
        if name.is_empty() || self.body(attachment.body).is_none() || self.named.contains_key(name)
        {
            return false;
        }
        self.named.insert(name.to_owned(), attachment);
        true
    }

    /// Resolve a scenario name to the handle that a connection can retain.
    pub fn named_attachment(&self, name: &str) -> Option<Attachment> {
        self.named.get(name).copied()
    }

    /// Remove a live body and its names. Already-held attachments will fail
    /// lookup even if a new body takes the slot and is given the same name.
    /// A node of a registered rope or an endpoint of a sling stays live.
    pub fn remove_body(&mut self, id: BodyId) -> Option<Body> {
        let slot = self
            .slots
            .get_mut(id.slot)
            .filter(|s| s.generation == id.generation)?;
        if slot.body.as_ref()?.rope_mass_kg > 0.0
            || self.ropes.iter().any(|r| r.nodes().contains(&id.centre()))
            || self.slings.iter().any(|s| s.ends.contains(&id.centre()))
        {
            return None;
        }
        self.retire_body(id)
    }

    /// Caller has verified that no live connection still needs this node.
    fn retire_body(&mut self, id: BodyId) -> Option<Body> {
        let slot = &mut self.slots[id.slot];
        let body = slot.body.take()?;
        // Retire the slot permanently if its generation would wrap. This
        // keeps even the earliest ID from ever identifying a replacement.
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.vacant.push(id.slot);
        }
        self.named.retain(|_, point| point.body != id);
        Some(body)
    }
}
