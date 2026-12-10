use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{Plane, StepError, World};

const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const OUT: Vec3 = Vec3::new(1.0, 0.0, 0.0);

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 5e-13, "{a} vs {b}");
}

fn same(a: Vec3, b: Vec3) {
    close((a - b).length_and_direction().0, 0.0);
}

#[test]
fn translated_plane_returns_signed_distance_unit_normal_and_nearest_point() {
    let origin = Vec3::new(2.0, -4.0, 7.0);
    let normal = Vec3::new(0.8, -0.6, 0.0);
    let tangent = Vec3::new(0.6, 0.8, 2.0);
    for magnitude in [1.0, f64::MIN_POSITIVE, f64::MAX] {
        let plane = Plane::new(origin, normal * magnitude).unwrap();
        for offset in [-1.25, 0.0, 2.5] {
            let query = plane.query(origin + tangent + normal * offset).unwrap();
            close(query.signed_gap_m, offset);
            same(query.normal, normal);
            same(query.closest_point_m, origin + tangent);
        }
        assert!(plane.query(Vec3::new(f64::INFINITY, 0.0, 0.0)).is_none());
    }
    assert!(Plane::new(origin, Vec3::ZERO).is_none());
    assert!(Plane::new(origin, UP * f64::NAN).is_none());
    assert!(Plane::new(Vec3::new(0.0, f64::INFINITY, 0.0), UP).is_none());
    // The first subtraction from this distant point rounds off the 1 m
    // offset. The returned closest point must still lie on the actual floor.
    let floor = Plane::new(UP, UP).unwrap();
    same(
        floor.query(OUT - UP * 1e17).unwrap().closest_point_m,
        OUT + UP,
    );
}

#[test]
fn falling_mass_lands_without_bounce_and_keeps_sideways_velocity() {
    // A dyadic height and step give exact floor coordinates in this fixture.
    // Velocity-first Euler predicts y_free = y0 - 8 h² k(k+1)/2.
    let floor_y = 0.125;
    let drift = Vec3::new(0.5, 0.0, -1.0);
    for (steps_per_s, first_contact) in [(8, 4), (16, 7), (32, 14), (64, 29)] {
        let h = 1.0 / f64::from(steps_per_s);
        let mut world = World::new();
        let mass = world.add_moving(2.0, UP * (floor_y + 0.8125), drift);
        let floor = world.add_plane(Plane::new(UP * floor_y, UP).unwrap());
        for k in 1..=steps_per_s {
            world.step(h, UP * -8.0, |_| Ok(())).unwrap();
            let t = f64::from(k) * h;
            let free_gap = 0.8125 - 4.0 * t * (t + h);
            let point = world.body(mass).unwrap();
            same(
                point.centre.position_m,
                drift * t + UP * (floor_y + free_gap.max(0.0)),
            );
            if k < first_contact {
                same(point.centre.velocity_m_s, drift - UP * (8.0 * t));
                assert!(world.plane_contacts().is_empty());
                continue;
            }
            same(point.centre.velocity_m_s, drift);
            let [contact] = world.plane_contacts() else {
                panic!("expected one floor impulse")
            };
            assert_eq!((contact.plane, contact.body), (floor, mass));
            let impulse = if k == first_contact {
                16.0 * t
            } else {
                16.0 * h
            };
            same(contact.impulse_on_body_n_s, UP * impulse);
            same(point.constraint_impulse_n_s, UP * impulse);
            if k == first_contact {
                let [hit] = world.constraint_events() else {
                    panic!("one floor arrival")
                };
                let gap_before = 0.8125 - 4.0 * h * h * f64::from(k - 1) * f64::from(k);
                close(hit.offset_s, gap_before / (8.0 * t));
                same(hit.impulse_n_s, UP * impulse);
                let arrival = t - h + hit.offset_s;
                println!("h={h:.7} s, contact at {arrival:.9} s, impulse {impulse:.3} N s");
            }
        }
    }
}

#[test]
fn resting_floor_carries_the_weight_and_releases_under_an_outward_load() {
    let mut world = World::new();
    let mass = world.add_moving(2.0, Vec3::ZERO, Vec3::ZERO);
    world.add_plane(Plane::new(Vec3::ZERO, UP).unwrap());
    let h = 0.01;
    let gravity = UP * -9.81;
    for _ in 0..100 {
        world.step(h, gravity, |_| Ok(())).unwrap();
        let point = world.body(mass).unwrap();
        same(point.centre.position_m, Vec3::ZERO);
        same(point.centre.velocity_m_s, Vec3::ZERO);
        same(point.applied_force_n, gravity * 2.0);
        same(point.constraint_impulse_n_s / h, UP * 19.62);
    }
    let last = world.plane_contacts()[0];
    world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(world.plane_contacts(), &[last]);
    world
        .step(h, gravity, |f| f.add_force(mass.centre(), UP * 23.62))
        .unwrap();
    let point = world.body(mass).unwrap();
    same(point.centre.velocity_m_s, UP * (2.0 * h));
    same(point.centre.position_m, UP * (2.0 * h * h));
    same(point.constraint_impulse_n_s, Vec3::ZERO);
    assert!(world.plane_contacts().is_empty());
}

#[test]
fn overhang_supports_an_inward_pull_and_releases_the_mass_under_gravity_alone() {
    // Gravity alone accelerates the point AWAY from an overhanging wall.
    // A 30 N horizontal pull keeps it sliding on the wall for the first 12 steps.
    let normal = Vec3::new(0.8, -0.6, 0.0);
    let tangent = Vec3::new(0.6, 0.8, 0.0);
    let sideways = Vec3::new(0.0, 0.0, 0.5);
    let mut world = World::new();
    let mass = world.add_moving(2.0, Vec3::ZERO, sideways);
    let wall = world.add_plane(Plane::new(Vec3::ZERO, normal).unwrap());
    let gravity = UP * -10.0;
    let h = 1.0 / 64.0;
    for k in 1..=12 {
        world
            .step(h, gravity, |f| f.add_force(mass.centre(), OUT * -30.0))
            .unwrap();
        let point = world.body(mass).unwrap();
        let t = f64::from(k) * h;
        same(point.centre.velocity_m_s, sideways - tangent * (17.0 * t));
        same(
            point.centre.position_m,
            sideways * t - tangent * (8.5 * t * (t + h)),
        );
        let query = world
            .plane(wall)
            .unwrap()
            .query(point.centre.position_m)
            .unwrap();
        close(query.signed_gap_m, 0.0);
        same(point.constraint_impulse_n_s / h, normal * 12.0);
        if k == 1 {
            // Same free trial fed to the JS PhysicsWorld.ensureBarrierConstraints().
            same(
                point.centre.position_m,
                Vec3::new(-0.002490234375, -0.0033203125, 0.0078125),
            );
            same(
                point.centre.velocity_m_s,
                Vec3::new(-0.159375, -0.2125, 0.5),
            );
        }
    }
    world.step(h, gravity, |_| Ok(())).unwrap();
    let point = world.body(mass).unwrap();
    close(normal.dot(point.centre.position_m), 6.0 * h * h);
    close(normal.dot(point.centre.velocity_m_s), 6.0 * h);
    assert!(world.plane_contacts().is_empty());
}

#[test]
fn initial_overlap_is_repaired_without_braking_an_emerging_point_or_moving_a_bolt() {
    let mut world = World::new();
    world.add_plane(Plane::new(Vec3::ZERO, UP).unwrap());
    let bolt = world.add_fixed(-UP);
    let point = world.add_moving(1.0, -UP, UP + OUT);
    world.step(0.25, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(world.body(bolt).unwrap().centre.position_m, -UP);
    let point = world.body(point).unwrap();
    same(point.centre.position_m, OUT * 0.25);
    same(point.centre.velocity_m_s, UP + OUT);
    assert!(world.plane_contacts().is_empty());
}

#[test]
fn orthogonal_planes_report_individual_impulses_and_the_body_receives_the_sum() {
    let mut world = World::new();
    let mass = world.add_moving(2.0, Vec3::ZERO, -OUT - UP * 2.0);
    let wall = world.add_plane(Plane::new(Vec3::ZERO, OUT).unwrap());
    let floor = world.add_plane(Plane::new(Vec3::ZERO, UP).unwrap());
    world.step(0.125, Vec3::ZERO, |_| Ok(())).unwrap();
    let [a, b] = world.plane_contacts() else {
        panic!("expected both planes")
    };
    assert_eq!((a.plane, b.plane), (wall, floor));
    same(a.impulse_on_body_n_s, OUT * 2.0);
    same(b.impulse_on_body_n_s, UP * 4.0);
    let point = world.body(mass).unwrap();
    same(point.centre.position_m, Vec3::ZERO);
    same(
        point.constraint_impulse_n_s,
        a.impulse_on_body_n_s + b.impulse_on_body_n_s,
    );
}

#[test]
fn floor_supports_an_interior_rope_node_using_its_lumped_mass() {
    let mut world = World::new();
    world.add_plane(Plane::new(Vec3::ZERO, UP).unwrap());
    let a = world.add_fixed(-OUT);
    let b = world.add_fixed(OUT);
    let sls = StandardLinearSolid::from_compliance(0.1, 0.5, 0.02);
    let id = world
        .add_straight_rope([a.centre(), b.centre()], 2.0, 0.1, 2, sls)
        .unwrap();
    let node = world.rope(id).unwrap().nodes()[1].body_id();
    let h = 0.01;
    world.step(h, UP * -9.81, |_| Ok(())).unwrap();
    let [contact] = world.plane_contacts() else {
        panic!("only the middle node moves")
    };
    assert_eq!(contact.body, node);
    same(contact.impulse_on_body_n_s / h, UP * 0.981);
    same(world.body(node).unwrap().centre.position_m, Vec3::ZERO);
    for i in 0..2 {
        let piece = world.segment_sample(id, i).unwrap();
        close(piece.strain, 0.0);
        close(piece.history.retarded_strain(), 0.0);
    }
}

#[test]
fn two_oblique_planes_support_a_point_in_their_corner() {
    let mut world = World::new();
    world.add_plane(Plane::new(Vec3::ZERO, UP).unwrap());
    world.add_plane(Plane::new(Vec3::ZERO, OUT - UP).unwrap());
    let mass = world.add_moving(1.0, Vec3::ZERO, -UP);
    let h = 0.125;
    world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    // The diagonal pushes right and down. The floor must supply the
    // balancing upward impulse, although the smooth load is only horizontal.
    world
        .step(h, Vec3::ZERO, |f| f.add_force(mass.centre(), -OUT * 8.0))
        .unwrap();
    same(world.body(mass).unwrap().centre.position_m, Vec3::ZERO);
    same(world.body(mass).unwrap().centre.velocity_m_s, Vec3::ZERO);
    same(world.body(mass).unwrap().constraint_impulse_n_s, OUT);
    let [floor, diagonal] = world.plane_contacts() else {
        panic!("both faces carry load")
    };
    same(floor.impulse_on_body_n_s, UP);
    same(diagonal.impulse_on_body_n_s, OUT - UP);
    world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    same(world.body(mass).unwrap().constraint_impulse_n_s, Vec3::ZERO);
}

#[test]
fn floor_projection_cannot_publish_a_sling_pull_that_it_has_made_slack() {
    let mut world = World::new();
    let mass = world.add_moving(1.0, Vec3::ZERO, Vec3::ZERO);
    let bolt = world.add_fixed(OUT + UP);
    let sling = world
        .add_static_sling([bolt.centre(), mass.centre()], 2.0_f64.sqrt())
        .unwrap();
    world.add_plane(Plane::new(Vec3::ZERO, UP).unwrap());
    // The floor alone balances the weight. The radial correction proposed
    // on the first geometry sweep must be returned to the sling endpoint.
    world.step(0.125, -UP * 8.0, |_| Ok(())).unwrap();
    let [floor] = world.plane_contacts() else {
        panic!("expected the floor impulse")
    };
    same(floor.impulse_on_body_n_s, UP);
    same(
        world.sling(sling).unwrap().load.impulse_on_a_n_s,
        Vec3::ZERO,
    );
    same(world.body(mass).unwrap().centre.position_m, Vec3::ZERO);
    world.step(0.125, Vec3::ZERO, |_| Ok(())).unwrap();
    same(world.body(mass).unwrap().constraint_impulse_n_s, Vec3::ZERO);
}

#[test]
fn unrepresentable_impact_rolls_back_other_bodies_and_previous_contact_samples() {
    let mut world = World::new();
    world.add_plane(Plane::new(Vec3::ZERO, UP).unwrap());
    let first = world.add_moving(1.0, Vec3::ZERO, -UP);
    world.step(0.25, Vec3::ZERO, |_| Ok(())).unwrap();
    let original = world.plane_contacts()[0];
    let huge = world.add_moving(f64::MAX, Vec3::ZERO, -UP * 2.0);
    assert_eq!(
        world.step(0.25, Vec3::ZERO, |_| Ok(())),
        Err(StepError::NonFiniteLoad)
    );
    assert_eq!(world.plane_contacts(), &[original]);
    same(world.body(first).unwrap().constraint_impulse_n_s, UP);
    same(world.body(huge).unwrap().centre.velocity_m_s, -UP * 2.0);
    world.remove_body(huge).unwrap();
    world.step(0.25, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(world.plane_contacts().is_empty());
}
