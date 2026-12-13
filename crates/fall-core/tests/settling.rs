use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{StepError, World};

const G: Vec3 = Vec3::new(0.0, -9.81, 0.0);

#[test]
fn rope_moves_while_ends_and_slung_eye_stay_fixed() {
    let mut world = World::new();
    let moving = |world: &mut World, x, kg| {
        world
            .add_moving(kg, Vec3::new(x, 0.0, 0.0), Vec3::ZERO)
            .centre()
    };
    let a = moving(&mut world, -1.0, 70.0);
    let eye = moving(&mut world, 0.0, 0.04);
    let b = moving(&mut world, 1.0, 80.0);
    let bolt = world.add_fixed(Vec3::new(0.0, 0.2, 0.0)).centre();
    let sling = world.add_static_sling([bolt, eye], 0.2).unwrap();
    let law = || StandardLinearSolid::from_compliance(0.001, 0.5, 0.02);
    let left = world
        .add_straight_rope([a, eye], 1.02, 0.06, 5, law())
        .unwrap();
    let right = world
        .add_straight_rope([eye, b], 1.01, 0.06, 5, law())
        .unwrap();
    let path = world.add_rope_path(&[left, right]).unwrap();
    let held = [a, eye, b, eye, bolt];
    let initial = held.map(|at| world.attachment_state(at).unwrap());
    world.settle_for_release(&held, 1000, 0.00001, G).unwrap();
    assert_eq!(held.map(|at| world.attachment_state(at).unwrap()), initial);
    let joint = world.rope(left).unwrap().nodes()[1];
    let p = world.attachment_state(joint).unwrap();
    assert!(p.position_m.y < 0.0 && p.velocity_m_s.y < 0.0);
    let mut mass = 0.0;
    for (i, id) in [left, right].iter().enumerate() {
        for node in world.rope(*id).unwrap().nodes().iter().skip(i) {
            let body = world.body(node.body_id()).unwrap();
            mass += body.mass_kg.unwrap();
            assert_eq!(body.constraint_impulse_n_s, Vec3::ZERO);
        }
    }
    assert!((mass - (150.04 + 2.03 * 0.06)).abs() < 1e-10);
    assert_eq!(world.sling(sling).unwrap().load.mean_tension_n, 0.0);
    assert!(world.constraint_events().is_empty() && world.last_step_intervals_s().is_empty());
    let passage = world.rope_path(path).unwrap().passage(0).unwrap();
    assert_eq!(passage.paid_through_m, 0.0);
    assert_eq!(passage.friction_loss_j, 0.0);
    assert!(world.body(b.body_id()).unwrap().applied_force_n.y < -780.0);
    world.step(0.00001, G, |_| Ok(())).unwrap();
    for at in [a, b] {
        assert!(world.attachment_state(at).unwrap().position_m.y < 0.0);
    }
    assert!(world.body(eye.body_id()).unwrap().mass_kg.is_some());
    assert!(world.body(bolt.body_id()).unwrap().mass_kg.is_none());
}

#[test]
fn holding_a_guide_keeps_material_free_to_slide() {
    let mut world = World::new();
    let p = Vec3::new(1.0, 0.0, 0.0);
    let a = world.add_fixed(-p).centre();
    let eye = world.add_moving(0.04, Vec3::ZERO, Vec3::ZERO).centre();
    let b = world.add_fixed(p).centre();
    let law = || StandardLinearSolid::from_compliance(0.001, 0.5, 0.02);
    let left = world
        .add_straight_rope([a, eye], 0.98, 0.06, 2, law())
        .unwrap();
    let right = world
        .add_straight_rope([eye, b], 1.0, 0.06, 2, law())
        .unwrap();
    let path = world.add_rope_path(&[left, right]).unwrap();
    world
        .settle_for_release(&[a, eye, b], 50, 0.00001, Vec3::ZERO)
        .unwrap();
    assert_eq!(world.attachment_state(eye).unwrap().position_m, Vec3::ZERO);
    let passage = world.rope_path(path).unwrap().passage(0).unwrap();
    assert!(passage.speed_m_s < 0.0);
    assert_eq!(passage.paid_through_m, 0.0);
    assert!(world.segment_sample(left, 1).unwrap().rest_length_m > 0.49);
    let body = world.body(eye.body_id()).unwrap();
    assert!((body.mass_kg.unwrap() - body.rope_mass_kg - 0.04).abs() < 1e-14);
}

#[test]
fn release_velocity_is_prescribed_and_a_failed_hold_is_atomic() {
    let mut world = World::new();
    let v = Vec3::new(0.0, 1.0, 0.0);
    let at = world.add_moving(1.0, Vec3::ZERO, v).centre();
    let removed = world.add_fixed(v);
    world.remove_body(removed).unwrap();
    assert_eq!(
        world.settle_for_release(&[at, removed.centre()], 5, 0.001, G),
        Err(StepError::MissingAttachment(removed.centre()))
    );
    assert_eq!(world.body(at.body_id()).unwrap().mass_kg, Some(1.0));
    assert_eq!(world.attachment_state(at).unwrap().velocity_m_s, v);
    world.settle_for_release(&[at], 5, 0.001, G).unwrap();
    assert_eq!(world.attachment_state(at).unwrap().position_m, Vec3::ZERO);
    assert_eq!(world.attachment_state(at).unwrap().velocity_m_s, v);
}
