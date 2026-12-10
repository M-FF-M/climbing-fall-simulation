use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG, SingleMassDrop};
use fall_core::power_law::{ImpactSoftening, PowerLawRope, PowerLawState, Retardation};
use fall_core::spring::LinearSpring;
use fall_core::vec3::Vec3;
use fall_core::world::{RopeMaterial, StepError, World};

fn law(exponent: f64) -> (PowerLawRope, ImpactSoftening) {
    (
        PowerLawRope::new(8_000.0, exponent),
        Retardation::new(30_000.0, 1.0, 2.0).with_impact_softening(500.0, 7_000.0),
    )
}

fn x(metres: f64) -> Vec3 {
    Vec3::new(metres, 0.0, 0.0)
}

fn close(value: f64, expected: f64, tolerance: f64) {
    assert!(
        (value - expected).abs() <= tolerance,
        "{value} vs {expected}"
    );
}

#[test]
fn uniform_stretch_preserves_mass_tension_and_elastic_energy() {
    // At 25% extension the linear strain-form law is also a whole-span
    // Hookean spring with k = K / L0. Test that independent implementation.
    let linear = LinearSpring::new(4.0, 2_000.0);
    for p in [1.0, 1.25] {
        for count in [1, 2, 4, 8, 32] {
            let mut world = World::new();
            let a = world.add_fixed(x(0.0)).centre();
            let b = world.add_fixed(x(5.0)).centre();
            let id = world
                .add_straight_rope([a, b], 4.0, 0.0625, count, law(p))
                .unwrap();
            world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
            let mesh = world.rope(id).unwrap();
            assert_eq!(mesh.nodes().len(), count + 1);
            close(mesh.piece_rest_m * count as f64, 4.0, 0.0);
            let force = 8_000.0 * 0.25_f64.powf(p);
            let mut total_mass = 0.0;
            let mut total_energy = 0.0;
            for (i, &node) in mesh.nodes().iter().enumerate() {
                let body = world.body(node.body_id()).unwrap();
                let piece_mass = 0.25 / count as f64;
                let moving = i > 0 && i < count;
                assert_eq!(body.mass_kg, moving.then_some(piece_mass));
                close(
                    body.rope_mass_kg,
                    if moving { piece_mass } else { piece_mass / 2.0 },
                    0.0,
                );
                total_mass += body.rope_mass_kg;
                if moving {
                    assert_eq!(body.applied_force_n, Vec3::ZERO);
                }
                if i < count {
                    let piece = world.segment_sample(id, i).unwrap();
                    close(piece.strain, 0.25, 0.0);
                    close(piece.tension_n, force, 1e-10);
                    total_energy += piece.stored_energy_j;
                }
            }
            close(total_mass, 0.25, 0.0);
            close(total_energy, force * (5.0 - 4.0) / (p + 1.0), 1e-10);
            close(
                world
                    .body(a.body_id())
                    .unwrap()
                    .support_reaction_n()
                    .unwrap()
                    .x,
                -force,
                1e-10,
            );
            close(
                world
                    .body(b.body_id())
                    .unwrap()
                    .support_reaction_n()
                    .unwrap()
                    .x,
                force,
                1e-10,
            );
            if p == 1.0 {
                close(force, linear.tension_n(5.0), 1e-10);
                close(total_energy, linear.stored_energy_j(5.0), 1e-10);
            }
            assert!(world.segment_sample(id, count).is_none());
        }
    }
}

#[test]
fn uniform_hold_relaxes_like_one_piece_and_preserves_both_spring_energy_terms() {
    let (spring, recovery) = law(1.25);
    let mut reference = PowerLawState::from_retarded_strain(0.0);
    recovery.advance(&spring, &mut reference, 0.25, 0.25, 0.01);
    let z = reference.retarded_strain();
    assert!(z > 0.0 && !reference.is_softened());
    // Both jaws were already held above threshold at initialization. Relaxation
    // decreases tension, so the recovering spring still has its initial stiffness.
    let strain = 0.25 - z;
    let energy_j = 4.0 * (8_000.0 * strain.powf(2.25) / 2.25 + 0.5 * 30_000.0 * z * z);
    for count in [1, 2, 4, 8, 32] {
        let mut world = World::new();
        let a = world.add_fixed(x(0.0)).centre();
        let b = world.add_fixed(x(5.0)).centre();
        let id = world
            .add_straight_rope([a, b], 4.0, 0.0625, count, law(1.25))
            .unwrap();
        world.step(0.01, Vec3::ZERO, |_| Ok(())).unwrap();
        let mut total_energy = 0.0;
        for i in 0..count {
            let sample = world.segment_sample(id, i).unwrap();
            close(sample.history.retarded_strain(), z, 1e-14);
            close(sample.tension_n, spring.tension_n(0.25, &reference), 1e-10);
            total_energy += sample.stored_energy_j;
        }
        close(total_energy, energy_j, 1e-10);
    }
}

#[test]
fn neighbours_can_be_in_different_material_states_and_store_different_energies() {
    let mut world = World::new();
    let a = world.add_fixed(x(0.0)).centre();
    let b = world.add_fixed(x(2.0)).centre();
    let id = world
        .add_straight_rope([a, b], 2.0, 1.0, 2, law(1.25))
        .unwrap();
    let mid = world.rope(id).unwrap().nodes()[1];
    // One 1 kg midpoint moves 0.20 m to the right in a single substep.
    world
        .step(0.01, Vec3::ZERO, |f| f.add_force(mid, x(2_000.0)))
        .unwrap();
    let left = world.segment_sample(id, 0).unwrap();
    let right = world.segment_sample(id, 1).unwrap();
    close(left.strain, 0.20, 1e-15);
    close(right.strain, -0.20, 1e-15);
    let z = left.history.retarded_strain();
    assert!(left.history.is_softened() && z > 0.0);
    let elastic = left.strain - z;
    let expected_energy = 8_000.0 * elastic.powf(2.25) / 2.25 + 0.5 * 7_000.0 * z * z;
    close(left.stored_energy_j, expected_energy, 1e-11);
    assert!(!right.history.is_softened());
    assert_eq!(right.history.retarded_strain(), 0.0);
    assert_eq!(right.tension_n, 0.0);
    let compression = RopeMaterial::REFERENCE_COMPRESSION_N * right.strain;
    close(right.axial_force_n, compression, 1e-12);
    close(
        right.stored_energy_j,
        0.5 * compression * right.strain,
        1e-12,
    );
    world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    close(
        world.body(mid.body_id()).unwrap().applied_force_n.x,
        compression - left.tension_n,
        1e-12,
    );
}

#[test]
fn one_piece_matches_the_scalar_catch_and_rebound_vertically_and_after_rotation() {
    let length = 2.60;
    let density = 0.0625;
    let h = 0.00005;
    let material = || {
        (
            PowerLawRope::new(30_000.0, 1.25),
            Retardation::new(35_000.0, 2.0, 6.0)
                .with_impact_softening(2.0 * MASS_KG * GRAVITY_M_S2, 5_000.0),
        )
    };
    let vertical = Vec3::new(0.0, -1.0, 0.0);
    let rotated = Vec3::new(0.6, 0.0, 0.8);
    for (axis, kc) in [
        (vertical, 0.0),
        (rotated, 0.0),
        (vertical, RopeMaterial::REFERENCE_COMPRESSION_N),
        (rotated, RopeMaterial::REFERENCE_COMPRESSION_N),
    ] {
        let (spring, recovery) = material();
        let mut rig = SingleMassDrop::at_engagement(length, spring, recovery);
        let mut world = World::new();
        let a = world.add_fixed(Vec3::ZERO).centre();
        // The scalar rig has exactly 80 kg of inertia at the free endpoint.
        let b = world
            .add_moving(
                MASS_KG - density * length / 2.0,
                axis * length,
                axis * -rig.sample().velocity_m_s,
            )
            .centre();
        let (spring, recovery) = material();
        let law = RopeMaterial::with_compression(spring, recovery, kc);
        let id = world
            .add_straight_rope([a, b], length, density, 1, law)
            .unwrap();
        let mut peak_force_error: f64 = 0.0;
        let mut peak_position_error: f64 = 0.0;
        let mut saw_rebound = false;
        for _ in 0..12_000 {
            world.step(h, axis * GRAVITY_M_S2, |_| Ok(())).unwrap();
            rig.step(h);
            let reference = rig.sample();
            let point = world.attachment_state(b).unwrap();
            let distance = 0.30 - reference.height_m;
            let position_error = (point.position_m - axis * distance)
                .length_and_direction()
                .0;
            peak_position_error = peak_position_error.max(position_error);
            let force_error =
                (world.segment_sample(id, 0).unwrap().tension_n - reference.tension_n).abs();
            peak_force_error = peak_force_error.max(force_error);
            close(point.velocity_m_s.dot(axis), -reference.velocity_m_s, 1e-9);
            saw_rebound |= reference.velocity_m_s > 0.0;
            // Until the first geometrical compression the scalar and vector
            // equations coincide. Disabling compression compares the full rebound.
            if kc > 0.0 && reference.strain < 0.0 {
                assert!(world.segment_sample(id, 0).unwrap().axial_force_n < 0.0);
                break;
            }
        }
        if kc > 0.0 {
            assert!(rig.sample().strain < 0.0);
        } else {
            close(rig.sample().time_s, 0.60, 1e-12);
        }
        assert!(saw_rebound && world.segment_sample(id, 0).unwrap().history.is_softened());
        println!(
            "axis {axis:?}, Kc={kc:.2} N, t={:.5} s: maximum errors {peak_position_error:.3e} m, {peak_force_error:.3e} N",
            rig.sample().time_s
        );
        assert!(peak_position_error < 1e-9 && peak_force_error < 1e-6);
    }
}

#[test]
fn shared_endpoints_receive_mass_and_weight_once_and_internal_nodes_interpolate_velocity() {
    let mut world = World::new();
    let a = world.add_fixed(x(0.0)).centre();
    let b = world.add_moving(2.0, x(2.0), x(4.0)).centre();
    let c = world.add_fixed(x(4.0)).centre();
    let id = world
        .add_straight_rope([a, b], 2.0, 1.0, 2, law(1.25))
        .unwrap();
    world
        .add_straight_rope([b, c], 2.0, 1.5, 1, law(1.25))
        .unwrap();
    let mid = world.rope(id).unwrap().nodes()[1];
    let point = world.attachment_state(mid).unwrap();
    assert_eq!(point.position_m, x(1.0));
    assert_eq!(point.velocity_m_s, x(2.0));
    assert!(world.remove_body(mid.body_id()).is_none());
    assert!(world.remove_body(b.body_id()).is_none());
    let g = Vec3::new(0.0, -10.0, 0.0);
    world.step(0.0, g, |_| Ok(())).unwrap();
    let harness = world.body(b.body_id()).unwrap();
    assert_eq!(harness.mass_kg, Some(4.0));
    assert_eq!(harness.rope_mass_kg, 2.0);
    assert_eq!(harness.applied_force_n, g * 4.0);
    assert_eq!(
        world.body(a.body_id()).unwrap().support_reaction_n(),
        Some(g * -0.5)
    );
    assert_eq!(
        world.body(c.body_id()).unwrap().support_reaction_n(),
        Some(g * -1.5)
    );
}

#[test]
fn invalid_meshes_leave_endpoints_available_and_unchanged() {
    let mut world = World::new();
    let a = world.add_fixed(x(0.0)).centre();
    let b = world.add_moving(3.0, x(2.0), Vec3::ZERO).centre();
    let gone = world.add_fixed(x(0.0));
    world.remove_body(gone).unwrap();
    for (ends, rest, density, count) in [
        ([a, b], 0.0, 0.5, 2),
        ([a, b], 2.0, -0.1, 2),
        ([a, b], 2.0, 0.5, 0),
        ([b, b], 2.0, 0.5, 2),
        ([b, gone.centre()], 2.0, 0.5, 2),
        ([a, b], f64::MAX, 2.0, 2),
        ([a, b], 2.0, 0.5, usize::MAX),
    ] {
        assert!(
            world
                .add_straight_rope(ends, rest, density, count, law(1.25))
                .is_none()
        );
    }
    assert_eq!(world.remove_body(a.body_id()).unwrap().rope_mass_kg, 0.0);
    let body = world.remove_body(b.body_id()).unwrap();
    assert_eq!((body.mass_kg, body.rope_mass_kg), (Some(3.0), 0.0));
}

#[test]
fn rejected_end_geometry_discards_trials_on_other_ropes_before_retry() {
    let mut world = World::new();
    let a = world.add_fixed(x(0.0)).centre();
    let b = world.add_fixed(x(1.25)).centre();
    let first = world
        .add_straight_rope([a, b], 1.0, 1.0, 1, law(1.25))
        .unwrap();
    let c = world.add_moving(1.0, x(1e-200), Vec3::ZERO).centre();
    world
        .add_straight_rope([a, c], 1e-200, 1.0, 1, law(1.25))
        .unwrap();
    world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    let load = world.body(a.body_id()).unwrap().applied_force_n;
    let point = world.attachment_state(c).unwrap();
    let result = world.step(0.01, Vec3::ZERO, |f| f.add_force(c, x(1e120)));
    assert_eq!(result, Err(StepError::NonFiniteMotion));
    assert_eq!(world.attachment_state(c).unwrap(), point);
    assert_eq!(world.body(a.body_id()).unwrap().applied_force_n, load);
    assert_eq!(
        world
            .segment_sample(first, 0)
            .unwrap()
            .history
            .retarded_strain(),
        0.0
    );
    world.step(0.01, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(
        world
            .segment_sample(first, 0)
            .unwrap()
            .history
            .retarded_strain()
            > 0.0
    );
}
