//! Matched-time impulses and harness motion around the first tied-end contact.
use super::terminal_contact;
use fall_core::vec3::Vec3;
use fall_core::world::{BodyId, PathEnd, RopePathId, World};

struct Window {
    checkpoint_s: f64,
    elapsed_s: f64,
    step_s: f64,
    first_hit_s: Option<f64>,
    seats: usize,
    eye_impulse: Vec3,
}

impl Window {
    fn write(&self, world: &World, path: RopePathId, ids: &[BodyId; 5], status: &str) {
        let tail = world.rope_path(path).unwrap().spans()[0];
        let rope = world.rope(tail).unwrap();
        let remaining: f64 = (0..rope.nodes().len() - 1)
            .filter_map(|i| world.segment_sample(tail, i))
            .map(|s| s.rest_length_m)
            .sum();
        let [belayer, eye, climber] =
            [ids[0], ids[1], ids[4]].map(|id| world.body(id).unwrap().centre);
        let gap = (belayer.position_m - eye.position_m)
            .length_and_direction()
            .0;
        print!(
            "{status},{:.16e},{:.16e},{:.16e},{:.16e},{},{remaining:.16e},{gap:.16e}",
            self.checkpoint_s,
            self.step_s,
            self.elapsed_s,
            self.first_hit_s.unwrap_or(-1.0),
            self.seats
        );
        for vector in [
            self.eye_impulse,
            belayer.velocity_m_s,
            climber.velocity_m_s,
            belayer.position_m,
            climber.position_m,
        ] {
            print!(",{:.16e},{:.16e},{:.16e}", vector.x, vector.y, vector.z);
        }
        println!();
    }
}

pub fn run(w: &mut World, path: RopePathId, ids: [BodyId; 5], g: Vec3, dt: f64) {
    let start = terminal_contact::checkpoint(w, path, g, dt);
    println!(
        "status,checkpoint_s,step_s,elapsed_s,first_seat_elapsed_s,seats,tail_rest_m,gap_m,eye_Jx_Ns,eye_Jy_Ns,eye_Jz_Ns,belayer_vx_m_s,belayer_vy_m_s,belayer_vz_m_s,climber_vx_m_s,climber_vy_m_s,climber_vz_m_s,belayer_x_m,belayer_y_m,belayer_z_m,climber_x_m,climber_y_m,climber_z_m"
    );
    let playback = ((start * 100.0).floor() + 1.0) / 100.0 - start;
    for halvings in [0, 1, 2, 3, 5, 7, 9, 10] {
        let h = dt / 2.0_f64.powi(halvings);
        let mut world = w.clone();
        let mut result = Window {
            checkpoint_s: start,
            elapsed_s: 0.0,
            step_s: h,
            first_hit_s: None,
            seats: 0,
            eye_impulse: Vec3::ZERO,
        };
        result.write(&world, path, &ids, "start");
        // The narrow windows resolve the impact on all grids. Carry the
        // four playback-scale grids through to the next saved video frame.
        let targets = [12.5e-6, 20e-6, 100e-6, 1e-3, playback];
        let mut step = 0;
        'window: for &target in &targets[..if halvings <= 3 { 5 } else { 2 }] {
            // These endpoints lie on every selected grid for the reference
            // run. Multiplying an integer index keeps the replay's exact h.
            let last = (target / h).round() as usize;
            while step < last {
                if let Err(e) = world.step(h, g, |_| Ok(())) {
                    result.write(
                        &world,
                        path,
                        &ids,
                        &format!("rejected_{e:?}").replace(',', " "),
                    );
                    break 'window;
                }
                for e in world
                    .rope_end_events()
                    .iter()
                    .filter(|e| e.path == path && e.end == PathEnd::Start)
                {
                    result
                        .first_hit_s
                        .get_or_insert(result.elapsed_s + e.offset_s);
                    result.seats += 1;
                }
                // Each completed world step includes every internal substep.
                // A moving harness has no sling of its own. Subtract the
                // independent wall/floor reactions to isolate eye contact.
                let planes = world
                    .plane_contacts()
                    .iter()
                    .filter(|c| c.body == ids[0])
                    .fold(Vec3::ZERO, |sum, c| sum + c.impulse_on_body_n_s);
                result.eye_impulse = result.eye_impulse
                    + (world.body(ids[0]).unwrap().constraint_impulse_n_s - planes);
                step += 1;
                result.elapsed_s = step as f64 * h;
            }
            result.write(&world, path, &ids, "accepted");
        }
    }
}
