use fall_core::vec3::Vec3;
use fall_core::world::{Plane, PointState, StepError, World};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn near(actual: Vec3, expected: Vec3, tolerance: f64) {
    let error = (actual - expected).length_and_direction().0;
    assert!(
        error < tolerance,
        "got {actual:?}, expected {expected:?}, error {error:e}"
    );
}

#[test]
fn slung_carabiner_on_a_wall_balances_both_forces_and_releases() {
    // At the contact, the 20 cm sling points (0.6, 0.8) towards the
    // projecting anchor. T_y=20 N gives T=25 N. The sling supplies 15 N
    // outwards, so the wall supplies the remaining 12 N of the 27 N pull.
    let anchor = X * 0.12 + Y * 0.16;
    for h in [0.02, 0.01, 0.005] {
        let mut world = World::new();
        let bolt = world.add_fixed(anchor);
        let carabiner = world.add_moving(2.0, Vec3::ZERO, Vec3::ZERO);
        let id = world
            .add_static_sling([bolt.centre(), carabiner.centre()], 0.2)
            .unwrap();
        let wall = world.add_plane(Plane::new(Vec3::ZERO, X).unwrap());
        let mut worst = [0.0_f64; 4];
        for _ in 0..50 {
            world
                .step(h, Y * -10.0, |f| f.add_force(carabiner.centre(), X * -27.0))
                .unwrap();
            let body = world.body(carabiner).unwrap();
            let gap = world
                .plane(wall)
                .unwrap()
                .query(body.centre.position_m)
                .unwrap()
                .signed_gap_m;
            let span = (anchor - body.centre.position_m).length_and_direction().0;
            let load = world.sling(id).unwrap().load;
            let [contact] = world.plane_contacts() else {
                panic!("expected one wall contact")
            };
            assert_eq!((contact.plane, contact.body), (wall, carabiner));
            let wall_force = contact.impulse_on_body_n_s.x / h;
            for (bound, error) in worst.iter_mut().zip([
                (-gap).max(0.0),
                (span - 0.2).abs(),
                (load.mean_tension_n - 25.0).abs(),
                (wall_force - 12.0).abs(),
            ]) {
                *bound = bound.max(error);
            }
            near(body.centre.position_m, Vec3::ZERO, 3e-14);
            near(body.centre.velocity_m_s, Vec3::ZERO, 3e-14);
            near(body.constraint_impulse_n_s / h, X * 27.0 + Y * 20.0, 1e-11);
            near(
                world.body(bolt).unwrap().constraint_impulse_n_s / h,
                X * -15.0 - Y * 20.0,
                1e-11,
            );
        }
        println!(
            "h={h:.3} s, max penetration {:.2e} m, max length error {:.2e} m, max force errors {:.2e} N (sling), {:.2e} N (wall)",
            worst[0], worst[1], worst[2], worst[3]
        );
        assert!(worst[0] < 2e-15 && worst[1] < 3e-14);
        assert!(worst[2] < 1e-11 && worst[3] < 1e-11);
        let last = world.sling(id).unwrap().load;
        let contact = world.plane_contacts()[0];
        world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(world.sling(id).unwrap().load, last);
        assert_eq!(world.plane_contacts(), &[contact]);

        // Move the hanger more than an entire sling length behind the wall.
        // The rejected target must preserve both nonzero accepted reactions.
        let held = world.body(carabiner).unwrap().centre;
        let unreachable = PointState {
            position_m: -X,
            velocity_m_s: Vec3::ZERO,
        };
        assert!(
            world
                .step(h, Vec3::ZERO, |f| f
                    .prescribe_support(bolt.centre(), unreachable))
                .is_err()
        );
        assert_eq!(world.body(carabiner).unwrap().centre, held);
        assert_eq!(world.sling(id).unwrap().load, last);
        assert_eq!(world.plane_contacts(), &[contact]);

        // Remove the horizontal pull. Gravity tensions the sling and its
        // outward component now lifts the carabiner off the wall.
        world.step(h, Y * -10.0, |_| Ok(())).unwrap();
        assert!(world.plane_contacts().is_empty());
        assert!(world.sling(id).unwrap().load.mean_tension_n > 0.0);
        assert!(world.body(carabiner).unwrap().centre.position_m.x > 0.0);
    }
}

#[test]
fn shared_moving_end_uses_both_inertias_and_delivers_the_floor_impulse() {
    let axis = Vec3::new(0.6, 0.8, 0.0);
    let h = 0.01;
    for reverse in [false, true] {
        let mut world = World::new();
        let a = world.add_moving(2.0, Vec3::ZERO, Vec3::ZERO);
        let b = world.add_moving(3.0, axis, Vec3::ZERO);
        let ends = if reverse { [b, a] } else { [a, b] };
        let sling = world
            .add_static_sling(ends.map(|id| id.centre()), 1.0)
            .unwrap();
        world.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
        // The sling balances a 5 N pull on b. Its other end lifts a while
        // the floor supplies the remaining 6 N to that mass.
        world
            .step(h, Vec3::ZERO, |f| {
                f.add_force(a.centre(), -axis * 5.0 - Y * 6.0)?;
                f.add_force(b.centre(), axis * 5.0)
            })
            .unwrap();
        near(world.body(a).unwrap().centre.position_m, Vec3::ZERO, 2e-14);
        near(world.body(b).unwrap().centre.position_m, axis, 2e-14);
        for id in [a, b] {
            near(
                world.body(id).unwrap().centre.velocity_m_s,
                Vec3::ZERO,
                1e-14,
            );
        }
        let [contact] = world.plane_contacts() else {
            panic!("only the lower mass touches")
        };
        assert_eq!(contact.body, a);
        near(contact.impulse_on_body_n_s / h, Y * 6.0, 1e-12);
        let tension = world.sling(sling).unwrap().load;
        assert!((tension.mean_tension_n - 5.0).abs() < 1e-12);
        near(
            tension.impulse_on_a_n_s / h,
            axis * if reverse { -5.0 } else { 5.0 },
            1e-12,
        );
    }
}

#[test]
fn unnecessary_impulse_releases_in_either_plane_order() {
    let normal = Vec3::new(0.6, 0.8, 0.0);
    let tangent = Vec3::new(-0.16, 0.12, 0.0);
    let incoming = tangent - normal;
    let h = 0.125;
    for reverse in [false, true] {
        let mut world = World::new();
        // The free motion reaches both planes at exactly the same instant.
        // The inclined face alone leaves an upward tangential velocity.
        let mass = world.add_moving(1.0, -incoming * h, incoming);
        let directions = if reverse { [normal, Y] } else { [Y, normal] };
        let ids = directions.map(|n| world.add_plane(Plane::new(Vec3::ZERO, n).unwrap()));
        world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
        let [active] = world.plane_contacts() else {
            panic!("only the incline carries load")
        };
        assert_eq!(active.plane, ids[usize::from(!reverse)]);
        near(active.impulse_on_body_n_s, normal, 2e-14);
        near(
            world.body(mass).unwrap().centre.velocity_m_s,
            tangent,
            2e-14,
        );
    }
}

#[test]
fn impossible_prescribed_position_or_velocity_rolls_back_both_reactions() {
    let mut world = World::new();
    let bolt = world.add_fixed(-X);
    let mass = world.add_moving(1.0, Vec3::ZERO, Vec3::ZERO);
    let sling = world
        .add_static_sling([bolt.centre(), mass.centre()], 1.0)
        .unwrap();
    world.add_plane(Plane::new(Vec3::ZERO, X).unwrap());
    // Establish a nonzero contact history before either failure.
    let h = 0.01;
    world.step(h, -X, |_| Ok(())).unwrap();
    let contact = world.plane_contacts()[0];
    let before = world.body(mass).unwrap().centre;
    let old_load = world.sling(sling).unwrap().load;
    for position in [-X * 1.1, -X] {
        // The first target leaves no feasible endpoint position. The
        // second fits exactly, but the specified velocity requires the
        // moving mass to enter the wall to stay within the sling limit.
        let target = PointState {
            position_m: position,
            velocity_m_s: -X,
        };
        let result = world.step(h, Vec3::ZERO, |f| {
            f.prescribe_support(bolt.centre(), target)
        });
        assert!(matches!(
            result,
            Err(StepError::UnresolvedSlingConstraint | StepError::UnresolvedPlaneContact)
        ));
        assert_eq!(world.body(bolt).unwrap().centre.position_m, -X);
        assert_eq!(world.body(mass).unwrap().centre, before);
        assert_eq!(
            world.body(mass).unwrap().constraint_impulse_n_s,
            contact.impulse_on_body_n_s
        );
        assert_eq!(world.plane_contacts(), &[contact]);
        assert_eq!(world.sling(sling).unwrap().load, old_load);
    }
    // A compatible request must not inherit any of the rejected impulses.
    world.step(h, X, |_| Ok(())).unwrap();
    assert!(world.plane_contacts().is_empty());
    near(
        world.sling(sling).unwrap().load.impulse_on_a_n_s,
        X * h,
        1e-15,
    );
}
