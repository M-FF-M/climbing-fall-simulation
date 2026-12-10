//! Short time-window experiment at the first eye of the slung default fall.
//! Fork the accepted world so all local step sizes start with identical
//! guide feed, material histories, body velocities and sling constraints.
use fall_core::vec3::Vec3;
use fall_core::world::{PathEnd, RopePathId, World};

/// Save SI units throughout. A zero-material seat has no segment sample.
pub(super) fn row(w: &World, p: RopePathId, case: &str, phase: &str, h: f64, t: f64) {
    let path = w.rope_path(p).unwrap();
    let [tail, inner] = [path.spans()[0], path.spans()[1]];
    let nodes = w.rope(tail).unwrap().nodes();
    assert_eq!(nodes.len(), 2);
    let [tip, eye] = [nodes[0], nodes[1]].map(|at| w.body(at.body_id()).unwrap());
    let piece = w.segment_sample(tail, 0);
    let piece = piece.as_ref();
    let adjacent = w.segment_sample(inner, 0).unwrap();
    let (gap, n) = (tip.centre.position_m - eye.centre.position_m).length_and_direction();
    // At a seat the last exterior tangent supplies the contact normal.
    let guide = w.guide_sample(p, 0).unwrap();
    let n = n.unwrap_or(guide.strands[0].outward);
    let dv = tip.centre.velocity_m_s - eye.centre.velocity_m_s;
    let axial_speed = dv.dot(n);
    let speed_across = (dv - n * axial_speed).length_and_direction().0;
    let forecast = w.predict_rope_end_arrivals(8e-6).unwrap();
    let first = forecast
        .iter()
        .find(|e| e.end == PathEnd::Start && e.path == p);
    let total: f64 = path
        .spans()
        .iter()
        .map(|&id| {
            let r = w.rope(id).unwrap();
            (0..r.nodes().len() - 1)
                .flat_map(|i| r.material_sections(i).unwrap())
                .map(|s| s.rest_length_m)
                .sum::<f64>()
        })
        .sum();
    // The harness has no sling of its own. Subtract any wall/floor impulse
    // so the reported vector isolates tied-end contact even near a plane.
    let plane_impulse = w
        .plane_contacts()
        .iter()
        .filter(|contact| contact.body == nodes[0].body_id())
        .fold(Vec3::ZERO, |sum, contact| sum + contact.impulse_on_body_n_s);
    let j = tip.constraint_impulse_n_s - plane_impulse;
    let remaining = piece.map_or(0.0, |s| s.rest_length_m);
    let values = [
        h,
        t,
        remaining,
        gap,
        axial_speed,
        speed_across,
        path.passage(0).unwrap().speed_m_s,
        tip.mass_kg.unwrap(),
        eye.mass_kg.unwrap(),
        adjacent.mass_kg,
        piece.map_or(0.0, |s| s.axial_force_n),
        piece.map_or(0.0, |s| s.damping.stretch_force_n),
        piece.map_or(0.0, |s| {
            s.damping.transverse_force_on_a_n.length_and_direction().0
        }),
        guide.strands[1].tension_n,
        total,
        j.x,
        j.y,
        j.z,
        first.map_or(-1.0, |e| e.offset_s),
        adjacent.rest_length_m,
    ];
    print!("{case},{phase}");
    for v in values {
        print!(",{v:.16e}");
    }
    println!();
}

pub(super) fn branch(mut w: World, p: RopePathId, g: Vec3, h: f64, start: f64, open_control: bool) {
    // Capture the exact post-impact state even if the remaining fraction
    // of the same outer step has already returned material to the tail.
    let mut t = start;
    let mut arrival_time = None;
    let stride = (0.3125e-6 / h).round().max(1.0) as usize;
    for i in 0..(32e-6 / h).ceil() as usize {
        let mut seats = Vec::new();
        let result = w.step_sampled(
            h,
            g,
            |_| Ok(()),
            |s| {
                let hit = s
                    .rope_end_events()
                    .iter()
                    .find(|e| e.path == p && e.end == PathEnd::Start)?;
                s.rope_end_is_seated(p, PathEnd::Start)
                    .then(|| (hit.offset_s, s.clone()))
            },
            &mut seats,
        );
        if let Err(e) = result {
            row(&w, p, "adaptive", "rejected_next", h, t);
            eprintln!("h={h:e}: {e:?} at {t:.12} s");
            return;
        }
        if arrival_time.is_none()
            && let Some((offset, seat)) = seats.into_iter().flatten().next()
        {
            let time = t + offset;
            row(&seat, p, "adaptive", "seated", h, time);
            arrival_time = Some(time);
            if open_control {
                // In the collinear rig, also reproduce the D15k1 opening
                // pulse on a separate copy of the exact seated state.
                let mut opening = seat;
                let id = opening.rope_path(p).unwrap().spans()[0];
                let pair = opening.rope(id).unwrap().nodes();
                let (tip, eye) = (pair[0], pair[1]);
                for i in 1..=(2.5e-6 / h).round() as usize {
                    let pull = if i as f64 * h <= 0.625e-6 {
                        -10000.0
                    } else {
                        0.0
                    };
                    opening
                        .step(h, g, |f| {
                            f.add_force_pair(tip, eye, Vec3::new(pull, 0.0, 0.0))
                        })
                        .unwrap();
                    row(
                        &opening,
                        p,
                        "opening_control",
                        "after",
                        h,
                        time + i as f64 * h,
                    );
                }
            }
        }
        t += h;
        let finished = arrival_time.is_some_and(|time| t - time >= 4e-6);
        if i % stride == 0 || !w.rope_end_events().is_empty() || finished {
            row(
                &w,
                p,
                "adaptive",
                if arrival_time.is_some() {
                    "after"
                } else {
                    "accepted"
                },
                h,
                t,
            );
        }
        if finished {
            return;
        }
    }
    panic!("the tied end did not reach the eye in the observation window");
}

pub(super) fn header() {
    println!(
        "case,phase,local_step_s,time_s,tail_rest_m,gap_m,gap_speed_m_s,transverse_speed_m_s,feed_m_s,tip_kg,eye_kg,next_piece_kg,elastic_N,axial_damping_N,transverse_damping_N,next_tension_N,route_rest_m,eye_on_tip_x_Ns,eye_on_tip_y_Ns,eye_on_tip_z_Ns,predicted_arrival_s,next_rest_m"
    );
}

/// Advance the actual fall from release, retaining all solver and material
/// state. Every local refinement starts from this same positive-length tail.
pub fn checkpoint(w: &mut World, path: RopePathId, g: Vec3, dt: f64) -> f64 {
    let tail = w.rope_path(path).unwrap().spans()[0];
    for i in 1..=(2.0 / dt).ceil() as usize {
        w.step(dt, g, |_| Ok(())).unwrap();
        let t = i as f64 * dt;
        if t > 1.90
            && w.rope(tail).unwrap().nodes().len() == 2
            && w.segment_sample(tail, 0)
                .is_some_and(|s| s.rest_length_m < 8e-6)
        {
            return t;
        }
    }
    panic!("the tied end did not reach the checkpoint");
}

pub fn run(w: &mut World, path: RopePathId, g: Vec3, dt: f64) {
    let t = checkpoint(w, path, g, dt);
    header();
    row(w, path, "shared", "start", dt, t);
    for halvings in 0..=10 {
        branch(w.clone(), path, g, dt / 2.0_f64.powi(halvings), t, false);
    }
}
