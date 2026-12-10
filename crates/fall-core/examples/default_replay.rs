//! Native driver for captures/rust-default/generate.py. The UI adapter supplies
//! the resolved input in SI units. All motion and all loads come from this world.

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::recording::{WorldRecorder, WorldSample};
use fall_core::world::{BodyId, GuideFriction, Plane, RopeId, RopeMaterial, SegmentDamping, World};
use std::collections::VecDeque;
use std::io::{self, Read};
#[path = "fixtures/contact_window.rs"]
mod contact_window;
#[path = "fixtures/default_mesh_edits.rs"]
mod default_mesh_edits;
#[path = "fixtures/default_mesh_trace.rs"]
mod default_mesh_trace;
#[path = "fixtures/mesh_spacing.rs"]
mod mesh_spacing;
#[path = "fixtures/one_eye.rs"]
mod one_eye;
#[path = "fixtures/slung_draws.rs"]
mod slung_draws;
#[path = "fixtures/terminal_contact.rs"]
mod terminal_contact;

/// The UI graphs the trailing 50 ms mean of the smooth body-force magnitude.
/// During startup the first observation fills the part before release.
#[derive(Default)]
struct BodyHistory {
    window: VecDeque<f64>,
    sum: f64,
    average: f64,
    peak_average: f64,
    peak_speed: f64,
}

impl BodyHistory {
    fn observe(&mut self, force: f64, speed: f64, width: usize) {
        if self.window.len() == width {
            self.sum -= self.window.pop_front().unwrap();
        }
        self.window.push_back(force);
        self.sum += force;
        self.average =
            (self.sum + (width - self.window.len()) as f64 * self.window[0]) / width as f64;
        self.peak_average = self.peak_average.max(self.average);
        self.peak_speed = self.peak_speed.max(speed);
    }
}

/// Legacy rope graphs use the rest-length-weighted signed material force,
/// the force in each terminal piece and the change in total contour length.
/// Keep these view-specific averages and conventions out of the core recorder.
fn rope_values(world: &World, spans: &[RopeId], rest: f64) -> [f64; 5] {
    let mut extension = 0.0;
    let mut signed_mean = 0.0;
    let mut first = None;
    let mut last = 0.0;
    let mut elastic = 0.0;
    for &span in spans {
        let rope = world.rope(span).unwrap();
        for i in 0..rope.nodes().len() - 1 {
            if let Some(piece) = world.segment_sample(span, i) {
                let force = piece.axial_force_n;
                first.get_or_insert(force);
                last = force;
                extension += piece.strain * piece.rest_length_m;
                signed_mean += force * piece.rest_length_m;
                elastic += piece.stored_energy_j;
            }
        }
    }
    [extension, signed_mean / rest, first.unwrap(), last, elastic]
}

/// Write a row of numeric data for the legacy JSON adapter. Snapshot body
/// IDs join shared guide nodes once, even if a span's membership has changed.
fn write_frame(
    world: &World,
    frame: &WorldSample,
    ids: &[BodyId; 5],
    histories: &[BodyHistory; 5],
    mut values: [f64; 5],
    peaks: [f64; 5],
) {
    let body = |id| &frame.bodies.iter().find(|(at, _)| *at == id).unwrap().1;
    let points: Vec<_> = ids
        .iter()
        .zip(histories)
        .map(|(&id, h)| {
            let b = body(id);
            let p = b.centre.position_m;
            let v = b.centre.velocity_m_s;
            let bare = b.mass_kg.map_or(0.0, |kg| kg - b.rope_mass_kg);
            [
                p.x,
                p.y,
                p.z,
                b.applied_force_n.length_and_direction().0,
                h.average,
                h.peak_average,
                v.length_and_direction().0,
                h.peak_speed,
                0.5 * bare * v.dot(v),
                bare * 9.807 * p.y,
            ]
        })
        .collect();
    let mut vertices = Vec::new();
    let path = &frame.paths[0];
    assert_eq!(path.spans.len(), ids.len() - 1);
    assert!(
        path.guides
            .iter()
            .copied()
            .eq(ids[1..4].iter().map(|id| id.centre()))
    );
    for (i, id) in path.spans.iter().enumerate() {
        let span = frame.spans.iter().find(|s| s.id == *id).unwrap();
        // The two harnesses and the three eyes keep their identities.
        // Read each strand's interior nodes from this frame's live mesh.
        assert_eq!(span.nodes.first(), Some(&ids[i].centre()));
        assert_eq!(span.nodes.last(), Some(&ids[i + 1].centre()));
        // The fitted rope stores elastic energy in its bends as well as in
        // its axial material. Each interior joint belongs to exactly one span.
        let rope = world.rope(*id).unwrap();
        for joint in 1..span.nodes.len() - 1 {
            values[4] += rope.bend_sample(joint).unwrap().stored_energy_j;
        }
        for at in span.nodes.iter().skip(usize::from(i > 0)) {
            let p = body(at.body_id()).centre.position_m;
            vertices.push([p.x, p.y, p.z]);
        }
    }
    let (mut kinetic, mut potential) = (0.0, 0.0);
    for (_, b) in &frame.bodies {
        let v = b.centre.velocity_m_s;
        kinetic += 0.5 * b.rope_mass_kg * v.dot(v);
        potential += b.rope_mass_kg * 9.807 * b.centre.position_m.y;
    }
    let sling_rows = slung_draws::frame(world, frame, path.id);
    println!(
        "[{},{points:?},{vertices:?},{values:?},{peaks:?},{kinetic},{potential}{sling_rows}]",
        frame.time_s
    );
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    if std::env::args().nth(1).as_deref() == Some("--one-eye") {
        one_eye::run(&input);
        return;
    }
    let mut numbers = input.split_whitespace().map(|x| x.parse::<f64>().unwrap());
    let mut next = || numbers.next().expect("missing default scenario value");
    let [
        dt,
        duration,
        fps,
        compliance,
        density,
        stretch,
        transverse,
        mu,
        rest,
        count,
        angle,
        wall_distance,
        floor,
        belayer_kg,
        climber_kg,
    ] = std::array::from_fn(|_| next());
    let positions: [Vec3; 5] = std::array::from_fn(|_| Vec3::new(next(), next(), next()));
    let output = std::env::args().nth(1);
    let slung = output.as_deref() == Some("--slung-power-law");
    let extra = slung.then(|| {
        let law = slung_draws::material(std::array::from_fn(|_| next()));
        let length = next();
        let eye_mass = next();
        let bolts = std::array::from_fn(|_| Vec3::new(next(), next(), next()));
        (law, length, eye_mass, bolts)
    });
    assert!(numbers.next().is_none());
    let gravity = Vec3::new(0.0, -9.807, 0.0);
    let mut world = World::new();
    let ids = std::array::from_fn(|i| match i {
        0 => world.add_moving(belayer_kg, positions[i], Vec3::ZERO),
        4 => world.add_moving(climber_kg, positions[i], Vec3::ZERO),
        _ if let Some((_, _, mass, _)) = &extra => {
            world.add_moving(*mass, positions[i], Vec3::ZERO)
        }
        _ => world.add_fixed(positions[i]),
    });
    let angle = angle.to_radians();
    world.add_plane(
        Plane::new(
            Vec3::new(-wall_distance, 0.0, 0.0),
            Vec3::new(angle.cos(), -angle.sin(), 0.0),
        )
        .unwrap(),
    );
    world.add_plane(Plane::new(Vec3::new(0.0, floor, 0.0), Vec3::new(0.0, 1.0, 0.0)).unwrap());
    let axial = if let Some((law, length, _, bolts)) = extra {
        slung_draws::attach(&mut world, &ids, bolts, length);
        law
    } else {
        RopeMaterial::from(StandardLinearSolid::from_compliance(compliance, 0.6, 0.1))
    };
    let material = axial.with_damping(SegmentDamping::new(stretch, transverse));
    let lengths: [f64; 4] =
        std::array::from_fn(|i| (positions[i + 1] - positions[i]).length_and_direction().0);
    let total: f64 = lengths.iter().sum();
    // A guide is a shared mesh boundary in Rust. Round cumulative arclength
    // to the nearest node, preserving the total piece count and uniform strain.
    let mut used = 0;
    let mut arc = 0.0;
    let spans = std::array::from_fn::<_, 4, _>(|i| {
        arc += lengths[i];
        let boundary = (count * arc / total).round() as usize;
        let pieces = boundary - used;
        used = boundary;
        world
            .add_straight_rope(
                [ids[i].centre(), ids[i + 1].centre()],
                rest * lengths[i] / total,
                density,
                pieces,
                material.clone(),
            )
            .unwrap()
    });
    let path = world.add_rope_path(&spans).unwrap();
    // Both replays use the same resolved scene. The original holds the node
    // counts fixed. The remeshed replay uses the policy validated in D15h.
    use fall_core::world::GuideMesh;
    let mesh = match output.as_deref() {
        Some("--ordinary-mesh-trace") => GuideMesh::Ordinary,
        Some(
            "--remeshed"
            | "--slung-power-law"
            | "--forced-mesh-trace"
            | "--mesh-edits"
            | "--guide-sides",
        ) => GuideMesh::Adaptive,
        Some("--adaptive-mesh-trace") => GuideMesh::SplitOnly,
        _ => GuideMesh::Fixed,
    };
    world.set_guide_mesh(path, mesh).unwrap();
    for guide in 0..3 {
        world
            .set_guide_friction(path, guide, GuideFriction::new(mu, mu).unwrap())
            .unwrap();
    }
    let stride = (1.0 / (fps * dt)).round() as usize;
    let steps = (duration / dt).round() as usize;
    // At time zero report the preloaded SLS and gravity in the force graphs.
    world.step(0.0, gravity, |_| Ok(())).unwrap();
    if slung && std::env::args().nth(2).as_deref() == Some("--terminal-contact") {
        terminal_contact::run(&mut world, path, gravity, dt);
        return;
    }
    if slung && std::env::args().nth(2).as_deref() == Some("--contact-window") {
        contact_window::run(&mut world, path, ids, gravity, dt);
        return;
    }
    if output.as_deref() == Some("--guide-sides") {
        default_mesh_trace::guide_sides(&mut world, path, gravity, dt, stride, steps);
        return;
    }
    if output.as_deref() == Some("--mesh-edits") {
        default_mesh_edits::write(&mut world, path, gravity, dt, steps);
        return;
    }
    if matches!(
        output.as_deref(),
        Some(
            "--mesh-trace"
                | "--adaptive-mesh-trace"
                | "--ordinary-mesh-trace"
                | "--forced-mesh-trace"
        )
    ) {
        default_mesh_trace::write(&mut world, path, ids, gravity, dt, stride, steps);
        return;
    }
    let mut recorder = WorldRecorder::new(&world, dt, stride as u64).unwrap();
    let mut histories = std::array::from_fn(|_| BodyHistory::default());
    let mut values = rope_values(&world, &spans, rest);
    let mut peaks = [0.0, values[1], values[2], values[3], 0.0];
    let initial = recorder.sample(&world);
    write_frame(&world, &initial, &ids, &histories, values, peaks);
    let width = (0.05 / dt).round() as usize;
    for step in 1..=steps {
        let frame = recorder
            .step(&mut world, gravity, |_| Ok(()))
            .unwrap_or_else(|e| {
                if slung {
                    slung_draws::report_terminal_span(&world, path);
                }
                panic!("at step {step}, t={} s: {e:?}", step as f64 * dt)
            });
        for (&id, h) in ids.iter().zip(&mut histories) {
            let b = world.body(id).unwrap();
            h.observe(
                b.applied_force_n.length_and_direction().0,
                b.centre.velocity_m_s.length_and_direction().0,
                width,
            );
        }
        values = rope_values(&world, world.rope_path(path).unwrap().spans(), rest);
        let speed = world
            .body(ids[4])
            .unwrap()
            .centre
            .velocity_m_s
            .length_and_direction()
            .0;
        for (peak, value) in
            peaks
                .iter_mut()
                .zip([speed, values[1], values[2], values[3], values[0] / rest])
        {
            *peak = peak.max(value);
        }
        if let Some(frame) = frame {
            write_frame(&world, &frame, &ids, &histories, values, peaks);
        }
    }
}
