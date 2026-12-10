use fall_core::vec3::Vec3;

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-12,
        "{actual} versus {expected}"
    );
}

#[test]
fn world_axes_and_endpoint_order() {
    let outward = Vec3::new(1.0, 0.0, 0.0);
    let up = Vec3::new(0.0, 1.0, 0.0);
    let sideways = Vec3::new(0.0, 0.0, 1.0);
    let a = Vec3::new(2.0, 1.0, -3.0);
    let b = Vec3::new(-1.0, 5.0, 2.0);
    let span = b - a;
    assert_eq!(span.dot(outward), -3.0);
    assert_eq!(span.dot(up), 4.0);
    assert_eq!(span.dot(sideways), 5.0);
    assert_eq!(a + span, b);
    assert_eq!(-span, a - b);
    assert_eq!(span + -span, Vec3::ZERO);
    assert_eq!((span * 4.0) / 2.0, Vec3::new(-6.0, 8.0, 10.0));
}

#[test]
fn downward_force_resolves_along_an_inclined_span() {
    let span = Vec3::new(3.0, 4.0, 0.0);
    let (length, direction) = span.length_and_direction();
    let n = direction.unwrap();
    let force = Vec3::new(0.0, -100.0, 0.0);
    near(length, 5.0);
    near(n.dot(n), 1.0);
    near(force.dot(n), -80.0);
    let parallel = n * force.dot(n);
    near(parallel.x, -48.0);
    near(parallel.y, -64.0);
    near(parallel.z, 0.0);
    near((force - parallel).dot(n), 0.0);
    let reverse = (-span).length_and_direction().1.unwrap();
    near(force.dot(reverse), 80.0);
    assert_eq!(reverse * force.dot(reverse), parallel);
}

#[test]
fn oblique_projection_uses_all_three_components() {
    let (length, direction) = Vec3::new(2.0, 3.0, 6.0).length_and_direction();
    let n = direction.unwrap();
    let force = Vec3::new(7.0, -14.0, 21.0);
    near(length, 7.0);
    let along = force.dot(n);
    near(along, 14.0);
    let parallel = n * along;
    near(parallel.x, 4.0);
    near(parallel.y, 6.0);
    near(parallel.z, 12.0);
    near((force - parallel).dot(n), 0.0);
}

#[test]
fn only_coincident_finite_endpoints_have_no_direction() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!((a - a).length_and_direction(), (0.0, None));
    // The direction of a diagonal is independent of its scale, even when
    // the length itself rounds to a subnormal value or exceeds f64::MAX.
    let tiny = f64::from_bits(1);
    for (scale, expected_length) in [(tiny, 2.0 * tiny), (f64::MAX, f64::INFINITY)] {
        let (length, direction) = Vec3::new(scale, -scale, scale).length_and_direction();
        let n = direction.unwrap();
        assert_eq!(length, expected_length);
        near(n.x, 1.0 / 3.0_f64.sqrt());
        near(n.y, -n.x);
        near(n.z, n.x);
    }
}

#[test]
#[should_panic]
fn nonfinite_coordinates_are_rejected_by_the_geometry_query() {
    Vec3::new(f64::NAN, 0.0, 0.0).length_and_direction();
}
