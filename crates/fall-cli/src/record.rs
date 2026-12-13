//! Project the accepted world into the named points and rope curves of a replay.
//! Samples are on the capture clock. Force means and maxima use the solver clock.
use crate::channels::{BodyHistory, rope_values};
use crate::scenario::{Rig, Scenario, vector, xyz};
use fall_core::vec3::Vec3;
use fall_core::world::{EventSource, PathEnd};
use serde_json::{Value, json};

pub struct Recorder {
    points: Vec<BodyHistory>,
    // Indexed by route point, including gaps for fixed eyes.
    bolts: Vec<BodyHistory>,
    rope: [f64; 5],
    peaks: [f64; 5],
}

impl Recorder {
    pub fn new(rig: &Rig, rest: f64) -> Self {
        let spans = rig.world.rope_path(rig.path).unwrap().spans();
        let rope = rope_values(&rig.world, spans, rest);
        let points: Vec<_> = rig
            .route
            .iter()
            .map(|(_, at)| {
                let speed = rig
                    .world
                    .attachment_state(*at)
                    .unwrap()
                    .velocity_m_s
                    .length_and_direction()
                    .0;
                BodyHistory::at_release(speed)
            })
            .collect();
        let end_speed = points.last().unwrap().peak_speed;
        Self {
            points,
            bolts: rig.route.iter().map(|_| BodyHistory::default()).collect(),
            rope,
            peaks: [
                end_speed,
                rope[1],
                rope[2],
                rope[3],
                (rope[0] / rest).max(0.0),
            ],
        }
    }

    pub fn observe(&mut self, rig: &Rig, rest: f64, width: usize) {
        // mean_tension_n already includes every constraint substep divided
        // by the outer step duration. Average magnitudes, since a swinging
        // sling can change direction within the window without unloading.
        for (index, id) in rig.mounts() {
            let tension = rig.world.sling(id).unwrap().load.mean_tension_n;
            self.bolts[index].observe_force(tension, width, false);
        }
        for ((_, at), h) in rig.route.iter().zip(&mut self.points) {
            let b = rig.world.body(at.body_id()).unwrap();
            h.observe(
                b.applied_force_n.length_and_direction().0,
                b.centre.velocity_m_s.length_and_direction().0,
                width,
            );
        }
        self.rope = rope_values(
            &rig.world,
            rig.world.rope_path(rig.path).unwrap().spans(),
            rest,
        );
        let [elongation, mean, start, end, _] = self.rope;
        self.peaks[0] = self.points.last().unwrap().peak_speed;
        for (peak, value) in self.peaks[1..]
            .iter_mut()
            .zip([mean, start, end, elongation / rest])
        {
            *peak = peak.max(value);
        }
    }

    pub fn frame(&self, rig: &Rig, window: f64) -> Vec<Value> {
        let world = &rig.world;
        let spans = world.rope_path(rig.path).unwrap().spans();
        let mut bodies = Vec::new();
        for (i, ((name, at), h)) in rig.route.iter().zip(&self.points).enumerate() {
            let eye = i > 0 && i + 1 < rig.route.len();
            let role = if eye { "quickdraw" } else { name.as_str() };
            let b = world.body(at.body_id()).unwrap();
            let v = b.centre.velocity_m_s;
            let p = b.centre.position_m;
            let mass = b.mass_kg.map_or(0.0, |kg| kg - b.rope_mass_kg);
            let ke = 0.5 * mass * v.dot(v);
            let pe = -mass * rig.gravity.dot(p);
            let mut point = json!({"id":format!("body:{name}"),"name":role,"type":"point mass",
                "visibleState":{"position":xyz(p)},"speed":{"current":v.length_and_direction().0},
                "forces":{"current":b.applied_force_n.length_and_direction().0,"average":h.average,"averageWindow":window},
                "runningMaxima":{"speed":h.peak_speed,"force":h.peak_average,"forceAvgWindow":window},
                "energy":{"kinetic":ke,"potential":pe,"overall":ke+pe}});
            if eye {
                // A bare end can clear an eye. The remaining piece indices change,
                // but the hardware ID persists and its rope load then becomes zero.
                let force = (0..spans.len() - 1)
                    .filter_map(|j| world.guide_sample(rig.path, j))
                    .find(|g| g.attachment == *at)
                    .map_or(Vec3::ZERO, |g| g.rope_force_n());
                point["forces"]["ropeForce_N"] = json!(xyz(force));
            }
            bodies.push(point);
        }
        for (index, id) in rig.mounts() {
            let i = mount_key(index);
            let s = world.sling(id).unwrap();
            let h = &self.bolts[index];
            let line: Vec<_> = s.centreline_m().iter().copied().map(xyz).collect();
            bodies.push(json!({"id":format!("bolt:{i}"),"name":"bolt","type":"point mass",
                "forces":{"current":s.load.mean_tension_n,"average":h.average,"averageWindow":window},
                "runningMaxima":{"force":h.peak_average,"forceAvgWindow":window},
                "visibleState":{"position":xyz(world.attachment_state(s.ends[0]).unwrap().position_m)}}));
            bodies.push(
                json!({"id":format!("sling:{i}"),"name":"sling","type":"rope",
                "visibleState":{"segmentPositions":line},"forces":{"current":s.load.mean_tension_n,
                "impulseOnBolt_Ns":xyz(s.load.impulse_on_a_n_s)}}),
            );
        }
        let [elongation, mean, _, end, mut elastic] = self.rope;
        let mut vertices = Vec::new();
        let (mut ke, mut pe) = (0.0, 0.0);
        for (i, &span) in spans.iter().enumerate() {
            let rope = world.rope(span).unwrap();
            if i > 0 {
                elastic += world
                    .guide_bend_sample(rig.path, i - 1)
                    .unwrap()
                    .stored_energy_j;
            }
            for joint in 1..rope.nodes().len() - 1 {
                elastic += rope.bend_sample(joint).unwrap().stored_energy_j;
            }
            for at in rope.nodes().iter().skip(usize::from(i > 0)) {
                let b = world.body(at.body_id()).unwrap();
                let v = b.centre.velocity_m_s;
                let p = b.centre.position_m;
                vertices.push(xyz(p));
                ke += 0.5 * b.rope_mass_kg * v.dot(v);
                pe -= b.rope_mass_kg * rig.gravity.dot(p);
            }
        }
        let [speed, force, belayer, climber, relative] = self.peaks;
        bodies.push(json!({"id":"rope:0","name":"rope","type":"rope",
            "visibleState":{"segmentPositions":vertices,"elongation":elongation},
            "forces":{"current":mean,"climberStretching":end},
            "runningMaxima":{"speed":speed,"force":force,"belayerStretching":belayer,
                "climberStretching":climber,"relativeElongation":relative},
            "energy":{"elastic":elastic,"kinetic":ke,"potential":pe,"overall":elastic+ke+pe}}));
        bodies
    }
}

/// Keep all existing guide IDs and use a separate stable name for the
/// belayer even if a bare rope tip later clears the last guide.
fn mount_key(route_index: usize) -> String {
    match route_index {
        0 => "belayer".into(),
        i => (i - 1).to_string(),
    }
}

pub fn scene(rig: &Rig, scenario: &Scenario, bodies: &[Value]) -> Value {
    let mut roles = json!({});
    for b in bodies {
        roles[b["id"].as_str().unwrap()] = b["name"].clone();
    }
    let planes: Vec<_> = scenario
        .planes
        .iter()
        .map(|p| {
            json!({"id":p.id,"normal":p.normal,
        "point_m":xyz(vector(p.normal)*p.offset_m)})
        })
        .collect();
    let mut attachments = Vec::new();
    for (end, port) in scenario.rope.ends.iter().zip(["start", "finish"]) {
        attachments.push(json!({"id":format!("rope-{port}"),"from":["rope:0",port],
            "to":[format!("body:{}",end.body),"centre"],"kind":end.kind}));
    }
    for i in 0..rig.slings.len() {
        let eye = format!("body:{}", rig.route[i + 1].0);
        attachments.push(
            json!({"id":format!("thread:{i}"),"from":["rope:0",format!("guide:{i}")],
            "to":[eye,"eye"]}),
        );
    }
    for (index, _) in rig.mounts() {
        let i = mount_key(index);
        let sling = format!("sling:{i}");
        let end = format!("body:{}", rig.route[index].0);
        let pin = if index == 0 { "harness-pin" } else { "eye-pin" };
        attachments.push(json!({"id":format!("bolt-pin:{i}"),"from":[format!("bolt:{i}"),"centre"],"to":[sling,"start"]}));
        attachments
            .push(json!({"id":format!("{pin}:{i}"),"from":[end,"centre"],"to":[sling,"finish"]}));
    }
    json!({"roles":roles,"planes":planes,"events":[],"lifetimes":[],"attachments":attachments})
}

/// Constraint impulses have their own clock. Retain the contacts of named
/// objects and all tip arrivals even if neither coincides with a saved frame.
pub fn events(
    rig: &Rig,
    scenario: &Scenario,
    start: f64,
    end_time: f64,
    destination: &mut Vec<Value>,
    links: &mut [Value],
) {
    // At an exact end-of-step impact the two clock calculations can differ
    // by one floating-point rounding. Include that impact in this frame.
    let time = |offset| f64::clamp(start + offset, start, end_time);
    for event in rig.world.constraint_events() {
        let mut item = match event.source {
            EventSource::Sling(id) => {
                let (index, _) = rig.mounts().find(|(_, s)| *s == id).unwrap();
                let i = mount_key(index);
                json!({"type":"sling.taut","id":format!("sling:{i}")})
            }
            EventSource::Plane { body, plane } => {
                let Some((name, _)) = rig.route.iter().find(|(_, at)| at.body_id() == body) else {
                    continue;
                };
                let i = rig.planes.iter().position(|p| *p == plane).unwrap();
                json!({"type":"plane.contact","body":format!("body:{name}"),"plane":scenario.planes[i].id})
            }
        };
        item["time"] = json!(time(event.offset_s));
        item["impulse_Ns"] = json!(xyz(event.impulse_n_s));
        destination.push(item);
    }
    for event in rig.world.rope_end_events() {
        let i = rig
            .route
            .iter()
            .position(|(_, at)| *at == event.guide)
            .unwrap();
        let name = &rig.route[i].0;
        if event.clears_guide {
            let id = format!("thread:{}", i - 1);
            let link = links.iter_mut().find(|link| link["id"] == id).unwrap();
            link["end"] = json!(time(event.offset_s));
        }
        let end = match event.end {
            PathEnd::Start => 0,
            PathEnd::Finish => 1,
        };
        destination.push(
            json!({"type":if event.clears_guide {"rope.clear"} else {"rope.seat"},
            "time":time(event.offset_s),"eye":format!("body:{name}"),
            "end":format!("body:{}",scenario.rope.ends[end].body)}),
        );
    }
}
