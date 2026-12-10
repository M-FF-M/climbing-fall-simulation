//! Rotate the second of two pieces through a prescribed angle, then merge
//! the two at zero elapsed time. The handbook plots the native measurements.
use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{PointState, RopeMaterial, World};

fn main() {
    println!(
        "law,angle_deg,contour_m,chord_m,mean_force_n,force_n,axial_before_j,bend_before_j,axial_after_j"
    );
    for deg in 0..=90 {
        let angle = f64::from(deg).to_radians();
        let vertex = Vec3::new(0.55, 0.0, 0.0);
        let end = vertex + Vec3::new(angle.cos(), angle.sin(), 0.0) * 0.65;
        let sls = RopeMaterial::from(StandardLinearSolid::from_compliance(0.001, 0.6, 1.0));
        let fitted = RopeMaterial::with_compression(
            PowerLawRope::new(1_000.0, 1.25),
            Retardation::new(3_000.0, 0.1, 0.0).with_impact_softening(200.0, 1_500.0),
            600.0,
        );
        for (name, law) in [("sls", sls), ("power", fitted)] {
            let mut world = World::new();
            let left = world.add_fixed(Vec3::ZERO).centre();
            let right = world.add_fixed(end).centre();
            let middle = PointState {
                position_m: vertex,
                velocity_m_s: Vec3::ZERO,
            };
            let rope = world
                .add_shaped_rope(
                    [(left, 0.25), (right, 0.25)],
                    1.0,
                    &[(middle, 0.5)],
                    law.with_bending_rigidity(RopeMaterial::REFERENCE_BENDING_N_M2),
                )
                .unwrap();
            let [a, b] = [0, 1].map(|i| world.segment_sample(rope, i).unwrap());
            let contour = a.rest_length_m * (1.0 + a.strain) + b.rest_length_m * (1.0 + b.strain);
            let mean = a.axial_force_n.midpoint(b.axial_force_n);
            let stored = a.stored_energy_j + b.stored_energy_j;
            let bend = world
                .rope(rope)
                .unwrap()
                .bend_sample(1)
                .unwrap()
                .stored_energy_j;
            world.merge_rope_pieces(rope, 0).unwrap();
            let c = world.segment_sample(rope, 0).unwrap();
            println!(
                "{name},{deg},{contour},{},{mean},{},{stored},{bend},{}",
                c.rest_length_m * (1.0 + c.strain),
                c.axial_force_n,
                c.stored_energy_j
            );
        }
    }
}
