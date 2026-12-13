use fall_core::vec3::Vec3;
use fall_core::world::{Plane, PointState, StepError, World};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);
const G: Vec3 = Vec3::new(0.0, -9.81, 0.0);
const LENGTH: f64 = 0.30;

fn largest_link_error(points: &[Vec3], length: f64) -> f64 {
    let target = length / (points.len() - 1) as f64;
    points
        .windows(2)
        .map(|p| ((p[1] - p[0]).length_and_direction().0 - target).abs())
        .fold(0.0, f64::max)
}

/// For an even number of equal links between level supports the vertical
/// tension increases by one joint weight per joint away from the midpoint.
/// The two innermost links carry half a joint weight vertically. Find the
/// horizontal tension (in units of joint weight) that gives the known span.
fn equilibrium_depth(span: f64, length: f64, links: usize) -> f64 {
    let half = links / 2;
    let link = length / links as f64;
    let (mut lo, mut hi): (f64, f64) = (0.0, 1000.0);
    for _ in 0..60 {
        let h = (lo + hi) / 2.0;
        let half_span: f64 = (0..half).map(|i| link * h / h.hypot(i as f64 + 0.5)).sum();
        if half_span < span / 2.0 {
            lo = h;
        } else {
            hi = h;
        }
    }
    (0..half)
        .map(|i| {
            let vertical = i as f64 + 0.5;
            link * vertical / vertical.hypot(hi)
        })
        .sum()
}

#[test]
fn settled_sag_matches_discrete_equilibrium_without_loading_the_supports() {
    for h in [0.004, 0.002] {
        let mut world = World::new();
        let a = world.add_fixed(Vec3::ZERO).centre();
        let b = world.add_fixed(X * 0.2).centre();
        let id = world.add_static_sling([a, b], LENGTH).unwrap();
        for _ in 0..(4.0 / h) as usize {
            world.step(h, G, |_| Ok(())).unwrap();
        }
        let sling = world.sling(id).unwrap();
        let p = sling.centreline_m();
        let reference = equilibrium_depth(0.2, LENGTH, p.len() - 1);
        let sag = -p[p.len() / 2].y;
        let error = largest_link_error(p, LENGTH);
        println!(
            "h={h} s: sag={sag:.8} m, equilibrium={reference:.8} m, max link error={error:.9} m"
        );
        assert!((sag - reference).abs() < 0.0001);
        assert!(error < 0.00004);
        assert_eq!(sling.load.mean_tension_n, 0.0);
        for pin in [a, b] {
            assert_eq!(
                world.body(pin.body_id()).unwrap().constraint_impulse_n_s,
                Vec3::ZERO
            );
        }
    }
}

#[test]
fn tilted_surface_carries_the_bend_and_the_chain_remembers_a_sideways_push() {
    let mut world = World::new();
    let normal = Y + Z;
    let wall = Plane::new(Vec3::ZERO, normal).unwrap();
    world.add_plane(wall);
    let a = world.add_fixed(Vec3::ZERO).centre();
    let b = world.add_fixed(X * 0.2).centre();
    let id = world.add_static_sling([a, b], LENGTH).unwrap();
    for _ in 0..1000 {
        world.step(0.002, G, |_| Ok(())).unwrap();
        for &p in world.sling(id).unwrap().centreline_m() {
            assert!(wall.query(p).unwrap().signed_gap_m >= -1e-14);
        }
    }
    let sling = world.sling(id).unwrap();
    let p = sling.centreline_m();
    let mid_index = p.len() / 2;
    let mid = p[mid_index];
    assert!(wall.query(mid).unwrap().signed_gap_m.abs() < 1e-7);
    assert!(mid.z > 0.06 && mid.y < -0.06);
    assert!(largest_link_error(p, LENGTH) < 0.00004);
    assert!(world.plane_contacts().is_empty());
    // Lift the chain briefly away from the slope. With zero gravity on
    // the following step the centre still moves with the acquired speed.
    for _ in 0..25 {
        world.step(0.002, normal * 12.0, |_| Ok(())).unwrap();
    }
    let mid_before = world.sling(id).unwrap().centreline_m()[mid_index];
    world.step(0.002, Vec3::ZERO, |_| Ok(())).unwrap();
    let mid_after = world.sling(id).unwrap().centreline_m()[mid_index];
    assert!((mid_before - mid).dot(normal) > 0.01);
    assert!((mid_after - mid_before).dot(normal) > 0.001);
    assert_eq!(world.sling(id).unwrap().load.mean_tension_n, 0.0);
}

#[test]
fn a_catch_pins_the_whole_line_to_two_moving_ends_and_release_restores_a_bend() {
    let mut world = World::new();
    let a = world.add_moving(2.0, Vec3::ZERO, -Y * 0.25).centre();
    let b = world.add_moving(2.0, Y * 0.2, Y * 0.25).centre();
    let id = world.add_static_sling([a, b], LENGTH).unwrap();
    world.step(0.21, Vec3::ZERO, |_| Ok(())).unwrap();
    let sling = world.sling(id).unwrap();
    let p = sling.centreline_m();
    assert!((sling.load.mean_tension_n * 0.21 - 0.5).abs() < 1e-13);
    assert_eq!(p[0], world.attachment_state(a).unwrap().position_m);
    assert_eq!(
        *p.last().unwrap(),
        world.attachment_state(b).unwrap().position_m
    );
    assert!(p.iter().all(|v| v.x == 0.0 && v.z == 0.0));
    assert!(largest_link_error(p, LENGTH) < 1e-14);
    world
        .step(0.05, Vec3::ZERO, |f| f.add_force_pair(a, b, Y * 8.0))
        .unwrap();
    let sling = world.sling(id).unwrap();
    let p = sling.centreline_m();
    assert_eq!(sling.load.mean_tension_n, 0.0);
    assert!(p.iter().any(|v| v.x.abs() > 0.005));
    assert_eq!(p[0], world.attachment_state(a).unwrap().position_m);
    assert_eq!(
        *p.last().unwrap(),
        world.attachment_state(b).unwrap().position_m
    );
}

#[test]
fn failed_event_interval_and_zero_time_preserve_the_geometry_and_its_velocity() {
    fn setup() -> (
        World,
        fall_core::world::SlingId,
        fall_core::world::Attachment,
    ) {
        let mut world = World::new();
        let a = world.add_fixed(Y).centre();
        let b = world.add_fixed(Y + X * 0.2).centre();
        let id = world.add_static_sling([a, b], LENGTH).unwrap();
        world.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
        world.add_moving(1.0, Y * 0.02, -Y);
        (world, id, b)
    }
    let (mut world, id, b) = setup();
    let (mut reference, other, _) = setup();
    let saved = world.sling(id).unwrap().centreline_m().to_vec();
    // Floor impact at 20 ms, then the driven fixed pins exceed their limit.
    let target = PointState {
        position_m: Y + X * 0.4,
        velocity_m_s: X,
    };
    assert_eq!(
        world.step(0.2, Vec3::ZERO, |f| f.prescribe_support(b, target)),
        Err(StepError::UnresolvedSlingConstraint)
    );
    world.step(0.0, G, |_| Ok(())).unwrap();
    assert_eq!(world.sling(id).unwrap().centreline_m(), saved);
    for _ in 0..10 {
        world.step(0.005, G, |_| Ok(())).unwrap();
        reference.step(0.005, G, |_| Ok(())).unwrap();
        assert_eq!(
            world.sling(id).unwrap().centreline_m(),
            reference.sling(other).unwrap().centreline_m()
        );
    }
}

#[test]
fn a_floor_added_after_the_sling_gives_the_same_first_step_as_a_floor_added_first() {
    let floor = Plane::new(Vec3::ZERO, Y).unwrap();
    let sample = |floor_first| {
        let mut world = World::new();
        if floor_first {
            world.add_plane(floor);
        }
        let a = world.add_fixed(Vec3::ZERO).centre();
        let b = world.add_fixed(X * 0.2).centre();
        let id = world.add_static_sling([a, b], LENGTH).unwrap();
        if !floor_first {
            world.add_plane(floor);
        }
        world.step(0.001, G, |_| Ok(())).unwrap();
        world.sling(id).unwrap().centreline_m().to_vec()
    };
    let p = sample(true);
    assert_eq!(p, sample(false));
    assert!(p.iter().all(|v| v.y >= 0.0 && v.y < 1e-12));
    assert!(p.iter().any(|v| v.z.abs() > 0.05));
    assert!(largest_link_error(&p, LENGTH) < 0.000002);
}

#[test]
fn floor_and_overhang_keep_a_long_fold_clear_from_frame_zero() {
    let wall = Plane::new(Vec3::ZERO, X - Y * 2.0).unwrap();
    let floor = Plane::new(Vec3::ZERO, Y).unwrap();
    for planes in [[wall, floor], [floor, wall]] {
        let mut world = World::new();
        for plane in planes {
            world.add_plane(plane);
        }
        let bolt = world.add_fixed(Vec3::ZERO).centre();
        let harness = world.add_moving(1.0, X * 0.1, -X * 0.8).centre();
        // The circular arc would turn back behind the bolt. The midpoint
        // of a folded 1 m sling can lie on the floor to either side.
        let id = world.add_static_sling([bolt, harness], 1.0).unwrap();
        for step in 0..=100 {
            let points = world.sling(id).unwrap().centreline_m();
            if step == 0 {
                assert!(largest_link_error(points, 1.0) < 1e-12);
                assert!(points.iter().any(|p| p.z.abs() > 0.4));
            }
            for p in points {
                for plane in planes {
                    assert!(plane.query(*p).unwrap().signed_gap_m >= -1e-12, "{p:?}");
                }
            }
            world.step(0.002, G, |_| Ok(())).unwrap();
        }
    }
}

#[test]
fn neither_attachment_can_start_behind_a_barrier() {
    let mut world = World::new();
    world.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
    let clear = world.add_fixed(Vec3::ZERO).centre();
    let hidden = world.add_fixed(-Y * 0.01).centre();
    let low = world.add_moving(1.0, -Y * 0.01, Vec3::ZERO).centre();
    assert!(world.add_static_sling([hidden, clear], LENGTH).is_none());
    assert!(world.add_static_sling([clear, low], LENGTH).is_none());
}

#[test]
fn coincident_attachments_leave_room_for_the_entire_slack_loop() {
    let mut world = World::new();
    let a = world.add_fixed(Y).centre();
    let b = world.add_fixed(Y).centre();
    let id = world.add_static_sling([a, b], LENGTH).unwrap();
    for _ in 0..100 {
        world.step(0.002, G, |_| Ok(())).unwrap();
    }
    let s = world.sling(id).unwrap();
    let p = s.centreline_m();
    assert_eq!(p[0], Y);
    assert_eq!(*p.last().unwrap(), Y);
    assert!(p.iter().any(|v| v.y < 0.9));
    assert!(largest_link_error(p, LENGTH) < 0.00004);
    assert_eq!(s.load.mean_tension_n, 0.0);
}

#[test]
fn two_nearly_simultaneous_floor_impacts_do_not_kick_an_unrelated_hanging_sling() {
    let sample = |delay: f64| {
        let mut world = World::new();
        world.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
        let a = world.add_fixed(Y).centre();
        let b = world.add_fixed(Y + X * 0.2).centre();
        let id = world.add_static_sling([a, b], LENGTH).unwrap();
        for _ in 0..500 {
            world.step(0.002, G, |_| Ok(())).unwrap();
        }
        for height in [0.003, 0.003 + delay] {
            world.add_moving(1.0, Y * height, -Y);
        }
        world.step(0.01, Vec3::ZERO, |_| Ok(())).unwrap();
        let events = world.constraint_events();
        assert_eq!(events.len(), 2);
        assert!(((events[1].offset_s - events[0].offset_s) - delay).abs() < 1e-15);
        world.sling(id).unwrap().centreline_m().to_vec()
    };
    let simultaneous = sample(0.0);
    for (p, q) in sample(1e-11).iter().zip(simultaneous) {
        assert!((*p - q).length_and_direction().0 < 1e-5);
    }
}
