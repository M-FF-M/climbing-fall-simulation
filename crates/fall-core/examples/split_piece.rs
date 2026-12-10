//! Vary the cut along one captured piece, always starting from the same
//! state. The adjacent carabiner also permits a direct check of its new load.
#[path = "fixtures/split_piece.rs"]
mod fixture;
use fall_core::vec3::Vec3;
use fall_core::world::SegmentDamping;

fn compare_cuts() {
    let (world, id, path) = fixture::mixed_piece(SegmentDamping::OFF);
    let parent = world.segment_sample(id, 0).unwrap();
    let mark = world.rope(id).unwrap().material_sections(0).unwrap()[0].rest_length_m;
    println!(
        "fraction,mark_fraction,parent_N,left_N,right_N,guide_tension_N,mean_N,stored_change_J"
    );
    for i in 1..200 {
        let fraction = f64::from(i) / 200.0;
        let mut cut = world.clone();
        cut.split_rope_piece(id, 0, fraction).unwrap();
        let [a, b] = [0, 1].map(|j| cut.segment_sample(id, j).unwrap());
        let mean = fraction * a.axial_force_n + (1.0 - fraction) * b.axial_force_n;
        let guide = cut.guide_sample(path, 0).unwrap().strands[1].tension_n;
        let energy = a.stored_energy_j + b.stored_energy_j - parent.stored_energy_j;
        println!(
            "{fraction},{},{},{},{},{guide},{mean},{energy}",
            mark / parent.rest_length_m,
            parent.axial_force_n,
            a.axial_force_n,
            b.axial_force_n
        );
    }
}

/// Continue both versions of the same captured state for 12 ms. Only the
/// split run has an extra moving node. The already sliding guide stays free.
fn follow_loads(steps: u32) {
    assert!(steps > 0);
    let (mut original, rope, _) = fixture::mixed_piece(SegmentDamping::OFF);
    let mut divided = original.clone();
    divided.split_rope_piece(rope, 0, 0.5).unwrap();
    let dt = 0.012 / f64::from(steps);
    println!("time_s,original_N,near_N,far_N");
    for i in 0..=steps {
        if i > 0 {
            for world in [&mut original, &mut divided] {
                world.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
            }
        }
        println!(
            "{},{},{},{}",
            dt * f64::from(i),
            original.segment_sample(rope, 0).unwrap().axial_force_n,
            divided.segment_sample(rope, 0).unwrap().axial_force_n,
            divided.segment_sample(rope, 1).unwrap().axial_force_n
        );
    }
}

fn main() {
    match std::env::args().nth(1) {
        Some(count) => follow_loads(count.parse().expect("number of follow-up steps")),
        None => compare_cuts(),
    }
}
