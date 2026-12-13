//! Read the resolved world back at time zero. See `scenarios/README.md`.
#[path = "fixtures/resolved_scenario.rs"]
mod resolved_scenario;

use fall_core::vec3::Vec3;
use resolved_scenario::{ResolvedFall, read};
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let ResolvedFall {
        mut world,
        path,
        slings,
        planes,
        gravity,
        attachments,
        run,
    } = read(&input);
    for (i, id) in slings.iter().enumerate() {
        if let Some(s) = id.and_then(|id| world.sling(id)) {
            let p = world.attachment_state(s.ends[0]).unwrap().position_m;
            println!(
                "sling {} {} {} {} {}",
                attachments[i + 1].0,
                p.x,
                p.y,
                p.z,
                s.max_length_m
            );
        }
    }
    world.step(0.0, gravity, |_| Ok(())).unwrap();
    println!(
        "clock {} {} {} {}",
        run.step_s, run.duration_s, run.capture_interval_s, run.force_average_s
    );
    println!("gravity {} {} {}", gravity.x, gravity.y, gravity.z);
    for plane in planes {
        let surface = world.plane(plane).unwrap().query(Vec3::ZERO).unwrap();
        let n = surface.normal;
        println!("plane {} {} {} {}", n.x, n.y, n.z, -surface.signed_gap_m);
    }
    // Read every field from the constructed world. Include each shared eye
    // only once in the node stream, exactly as in the JS playback centreline.
    for (i, &id) in world.rope_path(path).unwrap().spans().iter().enumerate() {
        let nodes = world.rope(id).unwrap().nodes();
        for &at in nodes.iter().skip(usize::from(i > 0)) {
            let b = world.body(at.body_id()).unwrap();
            let p = b.centre.position_m;
            let v = b.centre.velocity_m_s;
            let name = attachments
                .iter()
                .find(|(_, a)| *a == at)
                .map_or("-", |(n, _)| *n);
            println!(
                "node {name} {} {} {} {} {} {} {} {}",
                p.x,
                p.y,
                p.z,
                v.x,
                v.y,
                v.z,
                b.rope_mass_kg,
                b.mass_kg.unwrap_or(0.0)
            );
        }
        for j in 0..nodes.len() - 1 {
            let s = world.segment_sample(id, j).unwrap();
            println!(
                "piece {} {} {} {}",
                s.rest_length_m,
                s.mass_kg,
                s.history.retarded_strain(),
                s.axial_force_n
            );
        }
        if i + 2 < attachments.len() {
            let guide = world.guide_sample(path, i).unwrap();
            assert_eq!(guide.attachment, attachments[i + 1].1);
            let f = guide.rope_force_n();
            let feed = world.rope_path(path).unwrap().passage(i).unwrap();
            println!(
                "guide {} {} {} {} {} {}",
                attachments[i + 1].0,
                feed.paid_through_m,
                feed.speed_m_s,
                f.x,
                f.y,
                f.z
            );
        }
    }
}
