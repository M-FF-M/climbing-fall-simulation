//! Reproduce the handbook's mixed axial/transverse oscillator without gravity.
//! Run with `cargo run -p fall-core --example segment_damping` for the CSV.

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{RopeMaterial, SegmentDamping, World};

fn run(mode: &str, damping: SegmentDamping, step_us: usize) {
    let dt_s = step_us as f64 * 1e-6;
    let mut world = World::new();
    // Both ends carry 0.05 kg, including 0.01 kg each from the piece. Equal
    // and opposite sideways velocities put the centre of mass at rest.
    let a = world.add_moving(0.04, Vec3::ZERO, Vec3::new(0.0, -0.5, 0.0));
    let b = world.add_moving(0.04, Vec3::new(1.1, 0.0, 0.0), Vec3::new(0.0, 0.5, 0.0));
    // Equilibrium fraction one reduces the SLS to a lossless spring.
    let law = RopeMaterial::from(StandardLinearSolid::from_compliance(0.2, 1.0, 0.1));
    let rope = world
        .add_straight_rope(
            [a.centre(), b.centre()],
            1.0,
            0.02,
            1,
            law.with_damping(damping),
        )
        .unwrap();
    let mut stretch_loss_j = 0.0;
    let mut transverse_loss_j = 0.0;
    for step in 0..=1_000_000 / step_us {
        let s = world.segment_sample(rope, 0).unwrap();
        let time_us = step * step_us;
        if time_us.is_multiple_of(5000) {
            let mut energy = s.stored_energy_j;
            for id in [a, b] {
                let body = world.body(id).unwrap();
                let v = body.centre.velocity_m_s;
                energy += 0.5 * body.mass_kg.unwrap() * v.dot(v);
            }
            // The piece's unloaded length is 1 m, so its extension in metres equals its strain.
            println!(
                "{mode},{step_us},{time_us},{:.12},{energy:.12},{stretch_loss_j:.12},{transverse_loss_j:.12}",
                s.strain
            );
        }
        if time_us < 1_000_000 {
            world.step(dt_s, Vec3::ZERO, |_| Ok(())).unwrap();
            // The power at the start of this accepted step matches the force evaluation.
            stretch_loss_j += dt_s * s.damping.stretch_loss_w;
            transverse_loss_j += dt_s * s.damping.transverse_loss_w;
        }
    }
}

fn main() {
    println!("mode,step_us,time_us,extension_m,mechanical_j,stretch_loss_j,transverse_loss_j");
    for step_us in [50, 25] {
        for (mode, damping) in [
            ("off", SegmentDamping::OFF),
            ("stretch", SegmentDamping::new(0.1, 0.0)),
            ("transverse", SegmentDamping::new(0.0, 0.02)),
            ("both", SegmentDamping::JS_BASELINE),
        ] {
            run(mode, damping, step_us);
        }
    }
}
