use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{EventSource, Plane, PointState, StepError, World};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn near(a: Vec3, b: Vec3) {
    assert!((a - b).length_and_direction().0 < 5e-13, "{a:?} vs {b:?}");
}

#[test]
fn oblique_plane_impact_has_the_same_time_and_impulse_on_three_grids() {
    let normal = Vec3::new(0.8, -0.6, 0.0);
    let tangent = Vec3::new(0.6, 0.8, 0.5);
    for (h, steps) in [(0.2, 1), (0.1, 2), (0.05, 4)] {
        let mut world = World::new();
        let plane = world.add_plane(Plane::new(Vec3::ZERO, normal).unwrap());
        let body = world.add_moving(2.0, normal * 0.3, tangent - normal * 4.0);
        let mut count = 0;
        for i in 0..steps {
            world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
            for hit in world.constraint_events() {
                assert_eq!(hit.source, EventSource::Plane { plane, body });
                let time = f64::from(i) * h + hit.offset_s;
                assert!((time - 0.075).abs() < 1e-14);
                near(hit.impulse_n_s, normal * 8.0);
                count += 1;
                println!(
                    "h={h:.3} s, plane arrival {time:.9} s, impulse {:.9} N s",
                    hit.impulse_n_s.length_and_direction().0
                );
            }
        }
        assert_eq!(count, 1);
        let end = world.body(body).unwrap().centre;
        near(end.position_m, tangent * 0.2);
        near(end.velocity_m_s, tangent);
    }
}

#[test]
fn first_collision_redirects_the_path_to_a_second_plane() {
    for reverse in [false, true] {
        let mut world = World::new();
        let incline = X * 0.6 + Y * 0.8;
        let normals = if reverse { [incline, X] } else { [X, incline] };
        let ids = normals.map(|n| world.add_plane(Plane::new(Vec3::ZERO, n).unwrap()));
        let wall = ids[usize::from(reverse)];
        let slope = ids[usize::from(!reverse)];
        let body = world.add_moving(1.0, X * 0.125 + Y * 0.375, -X - Y * 2.0);
        world.step(0.5, Vec3::ZERO, |_| Ok(())).unwrap();
        let [first, second] = world.constraint_events() else {
            panic!("two impacts")
        };
        assert_eq!(first.source, EventSource::Plane { plane: wall, body });
        assert_eq!(second.source, EventSource::Plane { plane: slope, body });
        assert!((first.offset_s - 0.125).abs() < 1e-14);
        assert!((second.offset_s - 0.1875).abs() < 1e-14);
        near(first.impulse_n_s, X);
        near(second.impulse_n_s, incline * 1.6);
        let out = -Y * 2.0 + incline * 1.6;
        near(world.body(body).unwrap().centre.position_m, out * 0.3125);
        near(
            world.body(body).unwrap().constraint_impulse_n_s,
            X + incline * 1.6,
        );
        assert_eq!(world.plane_contacts().len(), 2);
    }
}

#[test]
fn taut_sling_can_slacken_and_catch_again_across_the_bolt() {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO);
    let b = world.add_moving(1.0, X, -X * 4.0);
    let id = world
        .add_static_sling([a.centre(), b.centre()], 1.0)
        .unwrap();
    world.step(0.75, Vec3::ZERO, |_| Ok(())).unwrap();
    let [hit] = world.constraint_events() else {
        panic!("one new engagement")
    };
    assert_eq!(hit.source, EventSource::Sling(id));
    assert_eq!(hit.offset_s, 0.5);
    near(hit.impulse_n_s, -X * 4.0);
    near(world.body(b).unwrap().centre.position_m, -X);
}

#[test]
fn a_driven_support_catches_at_its_chord_speed_and_finishes_at_its_target() {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO).centre();
    let b = world.add_moving(2.0, X * 0.5, Vec3::ZERO);
    let sling = world.add_static_sling([a, b.centre()], 1.0).unwrap();
    let target = PointState {
        position_m: -X,
        velocity_m_s: Vec3::ZERO,
    };
    world
        .step(0.25, Vec3::ZERO, |f| f.prescribe_support(a, target))
        .unwrap();
    let [hit] = world.constraint_events() else {
        panic!("one moving-support catch")
    };
    assert_eq!(hit.source, EventSource::Sling(sling));
    assert_eq!(hit.offset_s, 0.125);
    near(hit.impulse_n_s, X * 8.0);
    assert_eq!(world.attachment_state(a), Some(target));
    near(world.body(b).unwrap().centre.position_m, Vec3::ZERO);
    near(world.body(b).unwrap().centre.velocity_m_s, -X * 4.0);
}

#[test]
fn simultaneous_arrivals_share_one_time_and_resting_loads_emit_no_new_impacts() {
    let mut world = World::new();
    world.add_plane(Plane::new(Vec3::ZERO, X).unwrap());
    world.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
    let mass = world.add_moving(1.0, X * 0.25 + Y * 0.5, -X - Y * 2.0);
    world.step(0.5, Vec3::ZERO, |_| Ok(())).unwrap();
    let [wall, floor] = world.constraint_events() else {
        panic!("two simultaneous impacts")
    };
    assert_eq!(wall.offset_s, 0.25);
    assert_eq!(floor.offset_s, wall.offset_s);
    near(wall.impulse_n_s, X);
    near(floor.impulse_n_s, Y * 2.0);
    world.step(0.1, -X - Y, |_| Ok(())).unwrap();
    assert!(world.constraint_events().is_empty());
    near(
        world.body(mass).unwrap().constraint_impulse_n_s,
        (X + Y) * 0.1,
    );
    // A body placed on the wall with incoming speed has a genuine impact at zero.
    let incoming = world.add_moving(1.0, Y, -X);
    world.step(0.1, Vec3::ZERO, |_| Ok(())).unwrap();
    let [hit] = world.constraint_events() else {
        panic!("one initial impact")
    };
    assert_eq!(hit.offset_s, 0.0);
    near(hit.impulse_n_s, X);
    near(
        world.body(incoming).unwrap().centre.velocity_m_s,
        Vec3::ZERO,
    );
}

#[test]
fn exceeding_the_interval_budget_rejects_all_partial_advances() {
    let mut world = World::new();
    world.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
    let masses: Vec<_> = (1..=129)
        .map(|k| world.add_moving(1.0, Y * (f64::from(k) / 256.0), -Y))
        .collect();
    assert_eq!(
        world.step(1.0, Vec3::ZERO, |_| Ok(())),
        Err(StepError::UnresolvedConstraintEvent)
    );
    assert!(world.constraint_events().is_empty());
    assert!(world.plane_contacts().is_empty());
    near(world.body(masses[0]).unwrap().centre.position_m, Y / 256.0);
    world.step(0.25, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(world.constraint_events().len(), 64);
}

#[test]
fn material_history_follows_both_parts_and_rejected_steps_preserve_events() {
    let mut world = World::new();
    let a = world.add_fixed(Y).centre();
    let b = world.add_fixed(Y + X).centre();
    let law = StandardLinearSolid::from_compliance(0.1, 0.5, 0.1);
    let rope = world.add_straight_rope([a, b], 1.0, 0.1, 1, law).unwrap();
    world.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
    world.add_moving(1.0, Y * 0.25, -Y);
    let target = PointState {
        position_m: Y + X * 2.0,
        velocity_m_s: X,
    };
    world
        .step(1.0, Vec3::ZERO, |f| f.prescribe_support(b, target))
        .unwrap();
    // At 250 ms the driven rope has reached 25% strain. The SLS holds
    // that strain for the final 750 ms, starting with a relaxed Maxwell arm.
    let piece = world.segment_sample(rope, 0).unwrap();
    let expected = 0.25 * (1.0 - f64::exp(-0.75 / 0.1));
    assert!((piece.history.retarded_strain() - expected).abs() < 1e-13);
    let accepted = world.constraint_events().to_vec();
    assert_eq!(accepted.len(), 1);
    world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(world.constraint_events(), &accepted);
    // Stage a different impact at 100 ms, then collapse the driven rope
    // at the very end. Neither partial material history nor event may escape.
    let mass = world.add_moving(1.0, Y * 0.1, -Y);
    let invalid = PointState {
        position_m: Y,
        velocity_m_s: Vec3::ZERO,
    };
    assert_eq!(
        world.step(1.0, Vec3::ZERO, |f| f.prescribe_support(b, invalid)),
        Err(StepError::UndefinedRopeAxis)
    );
    assert_eq!(world.constraint_events(), &accepted);
    assert_eq!(
        world
            .segment_sample(rope, 0)
            .unwrap()
            .history
            .retarded_strain(),
        piece.history.retarded_strain()
    );
    near(world.body(mass).unwrap().centre.position_m, Y * 0.1);
    world.step(0.2, Vec3::ZERO, |_| Ok(())).unwrap();
    let [retry] = world.constraint_events() else {
        panic!("one contact on retry")
    };
    assert!((retry.offset_s - 0.1).abs() < 1e-14);
}
