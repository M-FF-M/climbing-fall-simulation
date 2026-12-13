//! Observer for scenarios/comparisons/uiaa-damping. Read the UI's resolved
//! scenario and write accepted states as CSV. Like FallRun, sample after
//! the release force evaluation and use one World::step per 10 µs by default.
//! Optional arguments give the last common step, subsequent subdivision and
//! last subdivided step. "fixed" keeps the nodes but still allows rope passage.
use fall_core::world::GuideMesh;
use fall_runner::Scenario;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input: Scenario = serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    let common = args.get(2).map_or(usize::MAX, |v| v.parse().unwrap());
    let mode = args.get(3).map_or("1", String::as_str);
    let until = args.get(4).map_or(usize::MAX, |v| v.parse().unwrap());
    let freeze = mode == "fixed";
    let parts: usize = if freeze { 1 } else { mode.parse().unwrap() };
    assert!(parts > 0);
    // Stop the fixed-mesh probe before a short piece could require a merge.
    let stop = if freeze { 1.10 } else { 1.20 };
    let mut rig = input.build().unwrap();
    assert_eq!(input.run.settle_s, 0.0);
    let w = &mut rig.world;
    let dt = input.run.step_s;
    w.step(0.0, rig.gravity, |_| Ok(())).unwrap();
    let mut out = BufWriter::new(std::io::stdout().lock());
    writeln!(
        out,
        "t,mean,anchor,climber,extension,z_m,soft_m,paid,speed,angle,\
        in_t,out_t,in_len,out_len,in_strain,out_strain,in_z,out_z,mass,n0,n1,\
        forced,steps,y,vy,body"
    )
    .unwrap();
    for step in 1..=(stop / dt).round() as usize {
        if freeze && step - 1 == common {
            w.set_guide_mesh(rig.path, GuideMesh::Fixed).unwrap();
        }
        let count = if step > common && step <= until {
            parts
        } else {
            1
        };
        for sub in 1..=count {
            w.step(dt / count as f64, rig.gravity, |_| Ok(())).unwrap();
            let t = (step as f64 - 1. + sub as f64 / count as f64) * dt;
            if t < 0.92 {
                continue;
            }
            let path = w.rope_path(rig.path).unwrap();
            let spans = path.spans();
            let feed = path.passage(0).unwrap();
            let guide = w.guide_sample(rig.path, 0).unwrap();
            let [a, b] = guide.strands;
            let (mut length, mut mean, mut z, mut soft, mut mass) = (0., 0., 0., 0., 0.);
            let mut ends = [0.; 2];
            let mut lens = [0.; 2];
            let mut eye_z = [0.; 2];
            let mut counts = [0; 2];
            for (side, &span) in spans.iter().enumerate() {
                let rope = w.rope(span).unwrap();
                let n = rope.nodes().len() - 1;
                counts[side] = n;
                for i in 0..n {
                    let s = w.segment_sample(span, i).unwrap();
                    let l = s.rest_length_m;
                    // Same signed and length-weighted material force as channels.rs.
                    mean += s.axial_force_n * l;
                    length += s.strain * l;
                    // Multiple parcels can share a piece during passage. Sum z times
                    // unloaded length across all of them, including partial transfers.
                    let mut internal = 0.;
                    for part in rope.material_sections(i).unwrap() {
                        let state = part.history();
                        internal += state.retarded_strain() * part.rest_length_m;
                        if state.is_softened() {
                            soft += part.rest_length_m;
                        }
                    }
                    z += internal;
                    if i == [0, n - 1][side] {
                        ends[side] = s.axial_force_n;
                    }
                    if i == [n - 1, 0][side] {
                        lens[side] = l;
                        eye_z[side] = internal / l;
                        mass += 0.5 * s.mass_kg;
                    }
                }
            }
            let c = w.body(rig.route.last().unwrap().1.body_id()).unwrap();
            let values = [
                t,
                mean / input.rope.rest_length_m,
                ends[0],
                ends[1],
                length,
                z,
                soft,
                feed.paid_through_m,
                feed.speed_m_s,
                guide.turning_angle_rad().unwrap(),
                a.tension_n,
                b.tension_n,
                lens[0],
                lens[1],
                a.stretch_ratio - 1.,
                b.stretch_ratio - 1.,
                eye_z[0],
                eye_z[1],
                mass,
                counts[0] as f64,
                counts[1] as f64,
                w.forced_merges().len() as f64,
                w.last_step_intervals_s().len() as f64,
                c.centre.position_m.y,
                c.centre.velocity_m_s.y,
                c.applied_force_n.length_and_direction().0,
            ];
            for (i, x) in values.iter().enumerate() {
                if i > 0 {
                    write!(out, ",").unwrap();
                }
                write!(out, "{x:.10}").unwrap();
            }
            writeln!(out).unwrap();
        }
    }
}
