use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{PointState, StepError, World};

fn x(m: f64) -> Vec3 {
    Vec3::new(m, 0.0, 0.0)
}
fn state(position_m: Vec3, velocity_m_s: Vec3) -> PointState {
    PointState {
        position_m,
        velocity_m_s,
    }
}
fn sls() -> StandardLinearSolid {
    StandardLinearSolid::from_compliance(0.1, 0.6, 0.1)
}

#[test]
fn shaped_mesh_preserves_resolved_positions_masses_and_relaxed_sls_strain() {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO);
    let b = world.add_moving(1.0, x(1.0), Vec3::ZERO);
    let ends = [(a.centre(), 0.0), (b.centre(), 0.125)];
    let mid = state(Vec3::new(0.5, 0.0, 0.375), x(0.2));
    // Both pieces are 0.625 m long with 0.5 m rest length.
    let id = world
        .add_shaped_rope(ends, 1.0, &[(mid, 0.25)], sls())
        .unwrap();
    let joint = world.rope(id).unwrap().nodes()[1];
    assert_eq!(world.attachment_state(joint), Some(mid));
    assert_eq!(world.body(joint.body_id()).unwrap().mass_kg, Some(0.25));
    assert_eq!(world.body(b).unwrap().mass_kg, Some(1.125));
    for i in [0, 1] {
        let piece = world.segment_sample(id, i).unwrap();
        assert_eq!(piece.strain, 0.25);
        assert_eq!(piece.history.retarded_strain(), piece.strain);
    }
    assert!(world.remove_body(a).is_none());
}

#[test]
fn invalid_last_node_leaves_both_attachments_available_and_their_inertias_unchanged() {
    let mut world = World::new();
    let a = world.add_moving(3.0, Vec3::ZERO, Vec3::ZERO);
    let b = world.add_fixed(x(1.0));
    let ends = [(a.centre(), 0.5), (b.centre(), 0.25)];
    let mid = state(x(0.25), Vec3::ZERO);
    for bad in [(state(x(0.5), x(f64::NAN)), 1.0), (mid, -1.0), (mid, 1.0)] {
        assert!(
            world
                .add_shaped_rope(ends, 1.0, &[(mid, 1.0), bad], sls())
                .is_none()
        );
    }
    assert_eq!(world.remove_body(a).unwrap().mass_kg, Some(3.0));
    assert_eq!(world.remove_body(b).unwrap().rope_mass_kg, 0.0);
}

#[test]
fn drive_updates_geometry_and_material_together_and_zero_step_reads_current_jaw_load() {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO).centre();
    let b = world.add_fixed(x(1.0)).centre();
    let id = world.add_straight_rope([a, b], 1.0, 0.1, 1, sls()).unwrap();
    let target = state(x(1.125), x(1.0));
    world
        .step(0.125, Vec3::ZERO, |f| {
            f.prescribe_support(b, target)?;
            assert_eq!(f.state(b)?.position_m, x(1.0));
            Ok(())
        })
        .unwrap();
    assert_eq!(world.segment_sample(id, 0).unwrap().strain, 0.125);
    assert_eq!(world.body(b.body_id()).unwrap().applied_force_n, Vec3::ZERO);
    world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(world.attachment_state(b), Some(target));
    assert_eq!(world.body(b.body_id()).unwrap().applied_force_n, x(-1.25));
    world.step(0.1, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(
        world.attachment_state(b),
        Some(state(target.position_m, Vec3::ZERO))
    );
}

#[test]
fn failed_or_invalid_drive_preserves_the_accepted_fixture_state() {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO).centre();
    let b = world.add_moving(1.0, x(1.0), Vec3::ZERO).centre();
    world.add_straight_rope([a, b], 1.0, 0.1, 1, sls()).unwrap();
    let collision = state(x(1.0), x(1.0));
    let start = world.attachment_state(a);
    for (dt, at, target, expected) in [
        (0.0, a, collision, StepError::InvalidSupportMotion),
        (0.1, b, collision, StepError::InvalidSupportMotion),
        (
            0.1,
            a,
            state(x(f64::NAN), x(1.0)),
            StepError::InvalidSupportMotion,
        ),
        (0.1, a, collision, StepError::UndefinedRopeAxis),
    ] {
        assert_eq!(
            world.step(dt, Vec3::ZERO, |f| f.prescribe_support(at, target)),
            Err(expected)
        );
        assert_eq!(world.attachment_state(a), start);
    }
}
