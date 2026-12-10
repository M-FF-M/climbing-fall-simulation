//! Physical observations of a fixed-step world. The host chooses how often
//! to keep a frame and how to display it. Sampling never advances the world.

use super::{
    Attachment, Body, BodyId, ConstraintEvent, PathEnd, RopeEndArrival, RopeId, RopePathId,
    SlingId, SlingLoad, StepError, StepForces, World,
};
use crate::vec3::Vec3;

/// Spatial mesh nodes in traversal order. Look up their positions in the
/// same frame. Several spans may refer to a single moving guide body.
pub struct SpanSample {
    pub id: RopeId,
    pub nodes: Vec<Attachment>,
    /// Entry j describes the piece from nodes j to j+1 at the frame time,
    /// including unloaded length, signed material force and damping. An
    /// empty seated tail has no material sample.
    pub pieces: Vec<Option<super::SegmentSample>>,
}

/// Current threading of one rope. A repeated visit to the same hardware
/// appears twice. A seated end retains its visit until it physically clears.
pub struct PathSample {
    pub id: RopePathId,
    pub spans: Vec<RopeId>,
    pub guides: Vec<Attachment>,
    /// In start, finish order.
    pub seated: [bool; 2],
}

/// Accepted light-chain profile in metres, with its endpoint impulse and
/// mean tensile load over the preceding integration interval.
pub struct SlingSample {
    pub id: SlingId,
    pub ends: [Attachment; 2],
    pub centreline_m: Vec<Vec3>,
    pub load: SlingLoad,
}

/// Owned sample. IDs can be compared across frames of the same run, even
/// when release removes a spatial mesh or a body slot is reused.
pub struct WorldSample {
    pub time_s: f64,
    pub bodies: Vec<(BodyId, Body)>,
    pub spans: Vec<SpanSample>,
    pub paths: Vec<PathSample>,
    pub slings: Vec<SlingSample>,
}

impl World {
    /// Enumerate live bodies, including fixed supports and internal rope nodes.
    fn live_bodies(&self) -> impl Iterator<Item = (BodyId, &Body)> {
        self.slots.iter().enumerate().filter_map(|(slot, entry)| {
            let id = BodyId {
                slot,
                generation: entry.generation,
            };
            Some((id, entry.body.as_ref()?))
        })
    }

    fn sample_at(&self, time_s: f64) -> WorldSample {
        let bodies = self.live_bodies().map(|(id, b)| (id, b.clone())).collect();
        let spans = self
            .ropes
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.nodes.is_empty())
            .map(|(i, r)| SpanSample {
                id: RopeId(i),
                nodes: r.nodes.clone(),
                pieces: (0..r.cells.len())
                    .map(|j| self.segment_sample(RopeId(i), j))
                    .collect(),
            })
            .collect();
        let paths = self
            .rope_paths
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let id = RopePathId(i);
                PathSample {
                    id,
                    spans: path.spans.clone(),
                    guides: path
                        .spans
                        .iter()
                        .skip(1)
                        .map(|s| self.ropes[s.0].nodes[0])
                        .collect(),
                    seated: [PathEnd::Start, PathEnd::Finish]
                        .map(|end| self.rope_end_is_seated(id, end)),
                }
            })
            .collect();
        let slings = self
            .slings
            .iter()
            .enumerate()
            .map(|(i, s)| SlingSample {
                id: SlingId(i),
                ends: s.ends,
                centreline_m: s.centreline_m().to_vec(),
                load: s.load,
            })
            .collect();
        WorldSample {
            time_s,
            bodies,
            spans,
            paths,
            slings,
        }
    }
}

/// Largest observed value and the first integration sample attaining it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak<Id> {
    pub source: Id,
    pub time_s: f64,
    pub value: f64,
}

/// Extrema across the world. A missing channel has no eligible source.
/// A spatial piece is identified by its span and index at the recorded time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldPeaks {
    pub speed_m_s: Option<Peak<BodyId>>,
    pub axial_tension_n: Option<Peak<(RopeId, usize)>>,
    /// Path, visit index at the recorded time and stable hardware attachment.
    pub guide_rope_force_n: Option<Peak<(RopePathId, usize, Attachment)>>,
    pub sling_mean_tension_n: Option<Peak<SlingId>>,
}

fn observe<Id>(peak: &mut Option<Peak<Id>>, source: Id, time_s: f64, value: f64) {
    if peak.as_ref().is_none_or(|old| value > old.value) {
        *peak = Some(Peak {
            source,
            time_s,
            value,
        });
    }
}

impl WorldPeaks {
    fn update(&mut self, world: &World, t: f64) {
        for (id, body) in world.live_bodies() {
            observe(
                &mut self.speed_m_s,
                id,
                t,
                body.centre.velocity_m_s.length_and_direction().0,
            );
        }
        for (i, rope) in world.ropes.iter().enumerate() {
            for j in 0..rope.cells.len() {
                // A zero-material seated tail has no axial force sample.
                if let Some(s) = world.segment_sample(RopeId(i), j) {
                    let tension = (s.axial_force_n + s.damping.stretch_force_n).max(0.0);
                    observe(&mut self.axial_tension_n, (RopeId(i), j), t, tension);
                }
            }
        }
        for (p, path) in world.rope_paths.iter().enumerate() {
            let id = RopePathId(p);
            for i in 0..path.passage.len() {
                if let Some(g) = world.guide_sample(id, i) {
                    observe(
                        &mut self.guide_rope_force_n,
                        (id, i, g.attachment),
                        t,
                        g.rope_force_n().length_and_direction().0,
                    );
                }
            }
        }
        for (i, sling) in world.slings.iter().enumerate() {
            observe(
                &mut self.sling_mean_tension_n,
                SlingId(i),
                t,
                sling.load.mean_tension_n,
            );
        }
    }
}

/// Each event retains its solver-local offset in addition to the absolute
/// time. Contacts carry impulses (N·s), distinct from smooth tensile forces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WorldEvent {
    Contact(ConstraintEvent),
    RopeEnd(RopeEndArrival),
}

impl WorldEvent {
    fn offset_s(self) -> f64 {
        match self {
            Self::Contact(e) => e.offset_s,
            Self::RopeEnd(e) => e.offset_s,
        }
    }
}

/// Recorder for one world, starting at t=0. Only full frames follow the
/// capture stride. Event timestamps and peak observations use every step.
pub struct WorldRecorder {
    dt_s: f64,
    stride: u64,
    steps: u64,
    peaks: WorldPeaks,
    events: Vec<(f64, WorldEvent)>,
}

impl WorldRecorder {
    /// Observe the initial state, including preloaded ropes. Return None
    /// for an invalid integration interval or a zero sample stride.
    pub fn new(world: &World, dt_s: f64, stride: u64) -> Option<Self> {
        if !dt_s.is_finite() || dt_s <= 0.0 || stride == 0 {
            return None;
        }
        let mut peaks = WorldPeaks::default();
        peaks.update(world, 0.0);
        Some(Self {
            dt_s,
            stride,
            steps: 0,
            peaks,
            events: Vec::new(),
        })
    }

    /// Make a frame on demand, e.g. before the first step or at shutdown.
    pub fn sample(&self, world: &World) -> WorldSample {
        world.sample_at(self.steps as f64 * self.dt_s)
    }

    /// Running extrema through the last accepted step, including the initial sample.
    pub fn peaks(&self) -> &WorldPeaks {
        &self.peaks
    }

    /// Chronological contacts and arrivals, including those between frames.
    pub fn events(&self) -> &[(f64, WorldEvent)] {
        &self.events
    }

    /// Advance the same world by one physics interval. A rejected step
    /// leaves the recorder's clock, events and extrema unchanged.
    pub fn step(
        &mut self,
        world: &mut World,
        gravity: Vec3,
        assemble: impl FnOnce(&mut StepForces<'_>) -> Result<(), StepError>,
    ) -> Result<Option<WorldSample>, StepError> {
        world.step(self.dt_s, gravity, assemble)?;
        let start = self.steps as f64 * self.dt_s;
        let first = self.events.len();
        let events = world
            .constraint_events()
            .iter()
            .copied()
            .map(WorldEvent::Contact)
            .chain(
                world
                    .rope_end_events()
                    .iter()
                    .copied()
                    .map(WorldEvent::RopeEnd),
            );
        self.events
            .extend(events.map(|e| (start + e.offset_s(), e)));
        self.events[first..].sort_by(|a, b| a.0.total_cmp(&b.0));
        self.steps += 1;
        self.peaks.update(world, self.steps as f64 * self.dt_s);
        Ok(self
            .steps
            .is_multiple_of(self.stride)
            .then(|| self.sample(world)))
    }
}
