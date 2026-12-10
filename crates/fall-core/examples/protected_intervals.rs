//! Compare draw and sling loads with a successively finer nominal interval.
#[path = "fixtures/protected_span.rs"]
mod fixture;
use fall_core::vec3::Vec3;
use fall_core::world::GuideMesh;

fn main() {
    println!("dt_ms,time_ms,kicks,short_mm,draw_n,sling_n,draw_y_mm");
    for subdivisions in [1, 2, 4, 8, 32, 128] {
        let mut rig = fixture::rig(GuideMesh::Adaptive);
        let dt = 0.002 / f64::from(subdivisions);
        for frame in 1..=30 {
            let mut kicks = 0;
            let mut sling_n = 0.0;
            for _ in 0..subdivisions {
                rig.world.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
                kicks += rig.world.last_step_intervals_s().len();
                sling_n += rig.world.sling(rig.sling).unwrap().load.mean_tension_n
                    / f64::from(subdivisions);
            }
            let draw = rig.world.guide_sample(rig.path, 0).unwrap();
            let rest = rig
                .world
                .segment_sample(rig.short, 0)
                .unwrap()
                .rest_length_m;
            let y = rig.world.attachment_state(rig.draw).unwrap().position_m.y;
            println!(
                "{},{},{kicks},{},{},{sling_n},{}",
                dt * 1000.0,
                frame * 2,
                rest * 1000.0,
                draw.rope_force_n().length_and_direction().0,
                y * 1000.0
            );
        }
    }
}
