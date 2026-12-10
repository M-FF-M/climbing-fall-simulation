use fall_core::vec3::Vec3;
use fall_core::world::{PointState, World};

#[test]
fn rope_and_sling_can_share_a_moving_harness() {
    let mut world = World::new();
    let position_m = Vec3::new(0.5, 6.0, -0.2);
    let velocity_m_s = Vec3::new(0.0, -2.0, 0.3);
    let climber = world.add_moving(80.0, position_m, velocity_m_s);
    let belayer = world.add_moving(70.0, Vec3::ZERO, Vec3::ZERO);
    let bolt = world.add_fixed(Vec3::new(0.0, 7.0, 0.0));

    assert!(world.name_attachment("climber.harness", climber.centre()));
    assert!(world.name_attachment("belayer.harness", belayer.centre()));
    let rope = [
        world.named_attachment("belayer.harness").unwrap(),
        world.named_attachment("climber.harness").unwrap(),
    ];
    let sling = [
        bolt.centre(),
        world.named_attachment("climber.harness").unwrap(),
    ];
    let expected = PointState {
        position_m,
        velocity_m_s,
    };
    for endpoint in [rope[1], sling[1]] {
        assert_eq!(endpoint.body_id(), climber);
        assert_eq!(world.attachment_state(endpoint), Some(expected));
        assert_eq!(world.body(endpoint.body_id()).unwrap().mass_kg, Some(80.0));
    }

    // Both endpoints are at rest, but only the bolt is a fixed support.
    for (endpoint, mass) in [(rope[0], Some(70.0)), (sling[0], None)] {
        assert_eq!(
            world.attachment_state(endpoint).unwrap().velocity_m_s,
            Vec3::ZERO
        );
        assert_eq!(world.body(endpoint.body_id()).unwrap().mass_kg, mass);
    }
}

#[test]
fn removed_handles_stay_invalid_after_reusing_the_slot_and_name() {
    let mut world = World::new();
    let first = world.add_fixed(Vec3::ZERO);
    let kept = world.add_fixed(Vec3::new(1.0, 2.0, 3.0));
    assert!(world.name_attachment("keep", kept.centre()));
    assert!(world.name_attachment("anchor", first.centre()));
    assert!(world.name_attachment("backup", first.centre()));
    let old_end = world.named_attachment("anchor").unwrap();

    // Grow the storage while the two original IDs are in use.
    for x in 0..100 {
        world.add_fixed(Vec3::new(f64::from(x), 0.0, 0.0));
    }
    assert_eq!(
        world.attachment_state(old_end).unwrap().position_m,
        Vec3::ZERO
    );
    assert!(world.remove_body(first).is_some());
    assert!(world.named_attachment("anchor").is_none());
    assert!(world.named_attachment("backup").is_none());
    let new = world.add_moving(2.0, Vec3::ZERO, Vec3::new(0.0, 5.0, 0.0));
    assert_ne!(first, new);
    assert!(world.name_attachment("anchor", new.centre()));
    assert!(world.body(first).is_none());
    assert!(world.attachment_state(old_end).is_none());
    assert!(world.remove_body(first).is_none());
    assert!(!world.name_attachment("backup", old_end));
    assert_eq!(world.named_attachment("anchor"), Some(new.centre()));
    assert_eq!(world.named_attachment("keep"), Some(kept.centre()));
    assert_eq!(
        world.body(kept).unwrap().centre.position_m,
        Vec3::new(1.0, 2.0, 3.0)
    );
}

#[test]
fn a_duplicate_name_preserves_the_original_endpoint() {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO).centre();
    let b = world.add_fixed(Vec3::ZERO).centre();
    assert_ne!(a, b); // Coordinates alone do not identify a physical endpoint.
    assert!(world.name_attachment("bolt", a));
    assert!(!world.name_attachment("bolt", b));
    assert!(!world.name_attachment("", b));
    assert_eq!(world.named_attachment("bolt"), Some(a));
    assert!(world.named_attachment("").is_none());
}

#[test]
fn invalid_mass_or_kinematics_are_rejected_at_insertion() {
    use std::panic::catch_unwind;
    for mass in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert!(catch_unwind(|| World::new().add_moving(mass, Vec3::ZERO, Vec3::ZERO)).is_err());
    }
    let invalid = Vec3::new(0.0, f64::INFINITY, 0.0);
    assert!(catch_unwind(|| World::new().add_fixed(invalid)).is_err());
    assert!(catch_unwind(|| World::new().add_moving(1.0, Vec3::ZERO, invalid)).is_err());
}
