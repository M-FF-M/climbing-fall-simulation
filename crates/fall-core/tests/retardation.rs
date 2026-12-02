use fall_core::power_law::{PowerLawRope, PowerLawState, Retardation};

#[test]
fn linear_taut_step_matches_backward_euler_while_holding_or_shortening() {
    let rope = PowerLawRope::new(12_000.0, 1.0);
    let retardation = Retardation::new(6_000.0, 2.0, 3.0);
    // At ε = 0.15 and K/Kᵣ = 2 the equilibrium strain is 0.10. Starting
    // above equilibrium makes z decrease. The shortening factor speeds this up.
    for (rate, dt_s, mobility) in [
        (0.0, 0.4, 1.0),
        (0.5, 0.4, 1.0),
        (-0.5, 0.4, 2.5),
        (-0.5, 1e6, 2.5),
        (-0.5, 0.0, 2.5),
    ] {
        let mut state = PowerLawState::from_retarded_strain(0.13);
        rope.advance(&mut state, &retardation, 0.15, rate, dt_s);
        let a = dt_s * mobility / 2.0;
        let expected = (0.13 + a * 2.0 * 0.15) / (1.0 + a * 3.0);
        assert!((state.retarded_strain() - expected).abs() < 2e-15);
        assert!((0.10..=0.13).contains(&state.retarded_strain()));
    }
}

#[test]
fn nonlinear_taut_step_balances_both_elements_during_shortening() {
    let rope = PowerLawRope::new(16_000.0, 1.25);
    let retardation = Retardation::new(8_000.0, 0.5, 2.0);
    let mut state = PowerLawState::from_retarded_strain(0.125);
    // With h M / τ = 1 the new z is halfway between 0.125 and T(z)/Kᵣ.
    // For z = 3/32 the elastic strain is 1/16, giving T = 500 N and T/Kᵣ = 1/16.
    rope.advance(&mut state, &retardation, 0.15625, -0.5, 0.25);
    assert!((state.retarded_strain() - 0.09375).abs() < 1e-15);
    assert!((rope.tension_n(0.15625, &state) - 500.0).abs() < 1e-11);
}

#[test]
fn slack_decay_is_exact_and_ignores_shortening_speed() {
    let rope = PowerLawRope::new(12_000.0, 1.25);
    let retardation = Retardation::new(6_000.0, 2.0, 3.0);
    for strain in [-0.2, 0.0, 0.01] {
        let mut state = PowerLawState::from_retarded_strain(0.12);
        rope.advance(&mut state, &retardation, strain, -2.0, 1.0);
        assert_eq!(state.retarded_strain(), 0.12 * (-0.5_f64).exp());
        assert_eq!(rope.tension_n(strain, &state), 0.0);
    }
}

#[test]
fn slack_to_taut_step_uses_only_the_time_after_engagement_for_the_taut_solve() {
    let rope = PowerLawRope::new(12_000.0, 1.0);
    let retardation = Retardation::new(6_000.0, 2.0, 3.0);
    let strain = 0.05;
    let crossing_s = 2.0 * 2.0_f64.ln(); // 0.10 exp(−t/2) = 0.05
    let mut at_crossing = PowerLawState::from_retarded_strain(0.10);
    rope.advance(&mut at_crossing, &retardation, strain, 0.0, crossing_s);
    assert!((at_crossing.retarded_strain() - strain).abs() < 1e-16);

    let mut state = PowerLawState::from_retarded_strain(0.10);
    rope.advance(&mut state, &retardation, strain, 0.0, crossing_s + 0.4);
    let a = 0.4 / 2.0;
    let expected = (strain + a * 2.0 * strain) / (1.0 + a * 3.0);
    assert!((state.retarded_strain() - expected).abs() < 2e-15);
    assert!((rope.tension_n(strain, &state) - 75.0).abs() < 1e-10);
}
