use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{EventSource, StepError, World};

fn x(v: f64) -> Vec3 {
    Vec3::new(v, 0.0, 0.0)
}

fn y(v: f64) -> Vec3 {
    Vec3::new(0.0, v, 0.0)
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-13, "{a} vs {b}");
}

fn same(a: Vec3, b: Vec3) {
    close((a - b).length_and_direction().0, 0.0);
}

#[test]
fn two_moving_ends_catch_at_full_span_and_preserve_momentum_on_each_mesh() {
    // At 2.5 m/s relative speed, 0.25 m of slack lasts exactly 0.1 s.
    // The pair is also drifting in y and z. Neither component should change.
    let drift = Vec3::new(0.0, 0.25, -0.5);
    for (steps_per_s, catch_step) in [(16, 2), (32, 4), (64, 7), (128, 13)] {
        let h = 1.0 / f64::from(steps_per_s);
        let mut world = World::new();
        let a = world.add_moving(2.0, Vec3::ZERO, drift - x(1.0));
        let b = world.add_moving(3.0, x(0.75), drift + x(1.5));
        let id = world
            .add_static_sling([a.centre(), b.centre()], 1.0)
            .unwrap();
        for i in 1..=steps_per_s {
            let t = f64::from(i) * h;
            world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
            let p = world.body(a).unwrap();
            let q = world.body(b).unwrap();
            let span = q.centre.position_m - p.centre.position_m;
            same(span, x((0.75 + 2.5 * t).min(1.0)));
            same(
                p.centre.velocity_m_s * 2.0 + q.centre.velocity_m_s * 3.0,
                drift * 5.0 + x(2.5),
            );
            let centre = (p.centre.position_m * 2.0 + q.centre.position_m * 3.0) / 5.0;
            same(centre, x(0.45) + (drift + x(0.5)) * t);
            let load = world.sling(id).unwrap().load;
            let expected = if i == catch_step { 3.0 } else { 0.0 };
            same(load.impulse_on_a_n_s, x(expected));
            same(p.constraint_impulse_n_s, x(expected));
            same(q.constraint_impulse_n_s, -x(expected));
            close(load.mean_tension_n, expected / h);
            if i >= catch_step {
                same(p.centre.velocity_m_s, drift + x(0.5));
                same(q.centre.velocity_m_s, drift + x(0.5));
            }
            if i == catch_step {
                let [event] = world.constraint_events() else {
                    panic!("one new engagement")
                };
                assert_eq!(event.source, EventSource::Sling(id));
                let catch_time = t - h + event.offset_s;
                close(catch_time, 0.1);
                same(event.impulse_n_s, x(3.0));
                println!(
                    "h={h:.7} s, catch at {catch_time:.7} s, J=3 N s, mean {:.1} N",
                    load.mean_tension_n
                );
            }
        }
    }
}

#[test]
fn fixed_support_catches_exactly_at_limit_carries_weight_then_releases() {
    let mut world = World::new();
    let mass = world.add_moving(2.0, y(-0.75), y(-1.0)).centre();
    let bolt = world.add_fixed(Vec3::ZERO).centre();
    let id = world.add_static_sling([mass, bolt], 1.0).unwrap();
    let h = 0.125;
    for (height, tension) in [(-0.875, 0.0), (-1.0, 16.0)] {
        world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
        same(world.attachment_state(mass).unwrap().position_m, y(height));
        close(world.sling(id).unwrap().load.mean_tension_n, tension);
    }
    for _ in 0..8 {
        world.step(h, y(-9.81), |_| Ok(())).unwrap();
        let load = world.sling(id).unwrap().load;
        same(world.attachment_state(mass).unwrap().position_m, y(-1.0));
        same(
            world.attachment_state(mass).unwrap().velocity_m_s,
            Vec3::ZERO,
        );
        close(load.mean_tension_n, 19.62);
        same(
            world.body(bolt.body_id()).unwrap().constraint_impulse_n_s,
            y(-19.62 * h),
        );
        world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(world.sling(id).unwrap().load, load);
        same(
            world.body(bolt.body_id()).unwrap().constraint_impulse_n_s,
            -load.impulse_on_a_n_s,
        );
    }
    // A load back towards the support makes the sling go slack immediately.
    world.step(h, y(4.0), |_| Ok(())).unwrap();
    same(world.attachment_state(mass).unwrap().velocity_m_s, y(0.5));
    close(world.sling(id).unwrap().load.mean_tension_n, 0.0);
    same(
        world.body(bolt.body_id()).unwrap().constraint_impulse_n_s,
        Vec3::ZERO,
    );
}

#[test]
fn oblique_catch_uses_the_hit_axis_then_advances_tangentially() {
    check_oblique_catch(Vec3::ZERO, x(2.0));
}

#[test]
fn translated_catch_preserves_the_time_impulse_and_tangential_drift() {
    check_oblique_catch(Vec3::new(0.0, 1000.0, -1800.0), Vec3::new(0.0, 1.6, -1.2));
}

fn check_oblique_catch(origin: Vec3, tangent: Vec3) {
    let axis = Vec3::new(0.0, 0.6, 0.8);
    let incoming = axis * 2.0 + tangent;
    let h = 0.25;
    let mut world = World::new();
    let bolt = world.add_fixed(origin);
    let jaw = world.add_moving(3.0, origin + axis - incoming * 0.125, incoming);
    let id = world
        .add_static_sling([bolt.centre(), jaw.centre()], 1.0)
        .unwrap();
    world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    let [hit] = world.constraint_events() else {
        panic!("one sling catch")
    };
    assert_eq!(hit.source, EventSource::Sling(id));
    close(hit.offset_s, 0.125);
    let near =
        |p: Vec3, q: Vec3| assert!((p - q).length_and_direction().0 < 5e-12, "{p:?} vs {q:?}");
    near(hit.impulse_n_s, axis * 6.0);
    // The following half-step starts with the tangential speed. The taut
    // sling projects the drift back onto the sphere along its new axis.
    let (_, end_axis) = (axis + tangent * 0.125).length_and_direction();
    let end_axis = end_axis.unwrap();
    let radial = tangent.dot(end_axis);
    let end = world.body(jaw).unwrap().centre;
    near(end.position_m, origin + end_axis);
    near(end.velocity_m_s, tangent - end_axis * radial);
    let load = world.sling(id).unwrap().load;
    near(
        load.impulse_on_a_n_s,
        axis * 6.0 + end_axis * (3.0 * radial),
    );
    assert!((load.mean_tension_n - (6.0 + 3.0 * radial) / h).abs() < 1e-10);
}

#[test]
fn rope_sharing_a_sling_endpoint_sees_its_projected_position_and_total_inertia() {
    let mut world = World::new();
    let bolt = world.add_fixed(Vec3::ZERO).centre();
    let jaw = world.add_moving(0.75, x(1.0), x(2.0)).centre();
    let sling = world.add_static_sling([bolt, jaw], 1.0).unwrap();
    // Add the rope after the sling. Its share brings the jaw's mass to 1 kg.
    let sls = StandardLinearSolid::from_compliance(0.1, 0.5, 0.02);
    let rope = world
        .add_straight_rope([bolt, jaw], 1.0, 0.5, 1, sls)
        .unwrap();
    world.step(0.125, Vec3::ZERO, |_| Ok(())).unwrap();
    close(world.body(jaw.body_id()).unwrap().mass_kg.unwrap(), 1.0);
    same(world.sling(sling).unwrap().load.impulse_on_a_n_s, x(2.0));
    let piece = world.segment_sample(rope, 0).unwrap();
    close(piece.strain, 0.0);
    close(piece.history.retarded_strain(), 0.0);
    close(piece.axial_force_n, 0.0);
}

#[test]
fn setup_validates_geometry_and_keeps_registered_endpoints_live() {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO);
    let b = world.add_fixed(x(0.5));
    let gone = world.add_fixed(x(0.25));
    world.remove_body(gone).unwrap();
    let c = world.add_moving(1.0, Vec3::ZERO, Vec3::ZERO);
    for length in [-1.0, 0.0, 0.25, f64::INFINITY, f64::NAN] {
        assert!(
            world
                .add_static_sling([a.centre(), b.centre()], length)
                .is_none()
        );
    }
    for other in [a, gone] {
        assert!(
            world
                .add_static_sling([a.centre(), other.centre()], 0.5)
                .is_none()
        );
    }
    let taut = world
        .add_static_sling([a.centre(), b.centre()], 0.5)
        .unwrap();
    let slack = world
        .add_static_sling([a.centre(), c.centre()], 0.5)
        .unwrap();
    assert!(world.remove_body(c).is_none());
    world.step(0.25, Vec3::ZERO, |_| Ok(())).unwrap();
    for id in [taut, slack] {
        close(world.sling(id).unwrap().load.mean_tension_n, 0.0);
    }
}

#[test]
fn a_rope_geometry_failure_after_the_catch_discards_the_sling_impulse() {
    let mut world = World::new();
    let bolt = world.add_fixed(Vec3::ZERO).centre();
    let anchor = world.add_fixed(x(1.0)).centre();
    let jaw = world.add_moving(1.0, x(0.75), x(4.0)).centre();
    let id = world.add_static_sling([bolt, jaw], 1.0).unwrap();
    let sls = StandardLinearSolid::from_compliance(0.1, 0.5, 0.02);
    world
        .add_straight_rope([jaw, anchor], 0.25, 0.1, 1, sls)
        .unwrap();
    // The projected jaw would land exactly on the other end of the rope.
    assert_eq!(
        world.step(0.125, Vec3::ZERO, |_| Ok(())),
        Err(StepError::UndefinedRopeAxis)
    );
    same(world.attachment_state(jaw).unwrap().position_m, x(0.75));
    close(world.sling(id).unwrap().load.mean_tension_n, 0.0);
    same(
        world.body(bolt.body_id()).unwrap().constraint_impulse_n_s,
        Vec3::ZERO,
    );
    world.step(0.03125, Vec3::ZERO, |_| Ok(())).unwrap();
    same(world.attachment_state(jaw).unwrap().position_m, x(0.875));
    close(world.sling(id).unwrap().load.mean_tension_n, 0.0);
}

#[test]
fn two_slings_share_the_load_at_a_common_endpoint() {
    let mut world = World::new();
    let left = world.add_fixed(x(-1.0)).centre();
    let below = world.add_fixed(y(-1.0)).centre();
    let point = world.add_moving(1.0, Vec3::ZERO, x(1.0)).centre();
    let first = world.add_static_sling([left, point], 1.0).unwrap();
    let second = world.add_static_sling([below, point], 1.0).unwrap();
    world.step(0.125, Vec3::ZERO, |_| Ok(())).unwrap();
    let old_load = world.sling(first).unwrap().load;
    same(old_load.impulse_on_a_n_s, x(1.0));
    // Both slings start taut. Each must balance its own component of
    // the applied force even though correcting one changes the other's axis.
    world
        .step(0.125, Vec3::ZERO, |f| {
            f.add_force(point, Vec3::new(8.0, 8.0, 0.0))
        })
        .unwrap();
    same(
        world.attachment_state(point).unwrap().position_m,
        Vec3::ZERO,
    );
    same(
        world.attachment_state(point).unwrap().velocity_m_s,
        Vec3::ZERO,
    );
    same(world.sling(first).unwrap().load.impulse_on_a_n_s, x(1.0));
    same(world.sling(second).unwrap().load.impulse_on_a_n_s, y(1.0));
    same(
        world.body(point.body_id()).unwrap().constraint_impulse_n_s,
        -x(1.0) - y(1.0),
    );
    world.step(0.125, Vec3::ZERO, |_| Ok(())).unwrap();
    close(world.sling(first).unwrap().load.mean_tension_n, 0.0);
    close(world.sling(second).unwrap().load.mean_tension_n, 0.0);
}
