use fall_core::motion::PointMass1D;

#[test]
fn supplied_force_updates_velocity_before_position() {
    let mut body = PointMass1D {
        mass_kg: 2.0,
        position_m: 3.0,
        velocity_m_s: -1.0,
    };
    body.step(8.0, 0.0);
    assert_eq!((body.velocity_m_s, body.position_m), (-1.0, 3.0));

    // A 4 N·s impulse reverses the motion. During this step the solver
    // uses the new +1 m/s velocity for the displacement.
    body.step(8.0, 0.5);
    assert_eq!((body.velocity_m_s, body.position_m), (1.0, 3.5));
}

#[test]
fn halving_the_free_fall_step_halves_the_height_error() {
    let g = 9.807;
    let start_height = 10.0;
    let duration = 1.0;
    let exact_height = start_height - 0.5 * g * duration * duration;

    for steps in [50, 100] {
        let dt = duration / f64::from(steps);
        let mut body = PointMass1D {
            mass_kg: 80.0,
            position_m: start_height,
            velocity_m_s: 0.0,
        };
        for _ in 0..steps {
            body.step(-body.mass_kg * g, dt);
        }

        // For a fixed total time the signed height error is proportional to dt.
        let expected_error = -0.5 * g * duration * dt;
        assert!((body.velocity_m_s + g * duration).abs() < 1e-12);
        assert!(((body.position_m - exact_height) - expected_error).abs() < 1e-12);
    }
}
