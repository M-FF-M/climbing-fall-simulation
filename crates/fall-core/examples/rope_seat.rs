//! Sample the first millisecond of retreat under a range of exterior pulls.
#[path = "fixtures/rope_seat.rs"]
mod fixture;

use fall_core::vec3::Vec3;
use fall_core::world::{PathEnd, RopeEndKind};
use fixture::X;

fn main() {
    let setup = fixture::loaded(false, RopeEndKind::Blocked, 1);
    if std::env::args().nth(1).as_deref() == Some("--return") {
        return_pulse(&setup);
        return;
    }
    let [tip, _, _] = setup.at;
    let h = 0.001;
    println!("pull_n,reaction_n,gap_m,tail_rest_m,seated");
    for pull in 0..=48 {
        let mut world = setup.world.clone();
        world
            .step(h, Vec3::ZERO, |f| f.add_force(tip, -X * f64::from(pull)))
            .unwrap();
        let reaction = -world.body(tip.body_id()).unwrap().constraint_impulse_n_s.x / h;
        let gap = -world.attachment_state(tip).unwrap().position_m.x;
        let rest = world
            .rope(setup.spans[0])
            .unwrap()
            .material_sections(0)
            .unwrap()
            .iter()
            .map(|s| s.rest_length_m)
            .sum::<f64>();
        let seated = world.rope_end_is_seated(setup.path, PathEnd::Start);
        println!("{pull},{reaction},{gap},{rest},{seated}");
    }
}

/// Pull for 5 ms, let go, and measure the first return to the eye. Each
/// step divides the pulse exactly. Event offsets include the final substep.
fn return_pulse(setup: &fixture::Fixture) {
    println!("step_ms,max_gap_mm,return_ms");
    for subdivisions in [1, 2, 4, 8, 16, 32, 64, 128] {
        let h = 0.001 / f64::from(subdivisions);
        let mut world = setup.world.clone();
        let tip = setup.at[0];
        let mut maximum = 0.0_f64;
        let mut time = None;
        for i in 0..50 * subdivisions {
            let pull = if i < 5 * subdivisions { 48.0 } else { 0.0 };
            world
                .step(h, Vec3::ZERO, |f| f.add_force(tip, -X * pull))
                .unwrap();
            maximum = maximum.max(-world.attachment_state(tip).unwrap().position_m.x);
            if let Some(hit) = world.rope_end_events().first() {
                time = Some(f64::from(i) * h + hit.offset_s);
                break;
            }
        }
        let hit = time.map(|t| (1000.0 * t).to_string()).unwrap_or_default();
        println!("{},{},{hit}", 1000.0 * h, 1000.0 * maximum);
    }
}
