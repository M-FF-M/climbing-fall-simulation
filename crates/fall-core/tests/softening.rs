use fall_core::power_law::{PowerLawRope, PowerLawState, Retardation};

#[test]
fn crossing_preserves_the_state_and_uses_the_softer_branch_for_the_remainder() {
    let rope = PowerLawRope::new(1024.0, 1.0);
    let initial = || Retardation::new(1024.0, 1.0, 0.0);
    let material = initial().with_impact_softening(144.0, 256.0);
    let fresh = PowerLawState::from_retarded_strain(0.0);
    // At 0.5 s, ε = 3/16. One backward-Euler trial gives z = 3/64,
    // hence T = 1024 (3/16 − 3/64) = 144 N exactly.
    let mut before = fresh;
    rope.advance(&mut before, &initial(), 0.1875, 0.375, 0.5);
    let mut switched = fresh;
    let crossing = material.advance(&rope, &mut switched, 0.0, 0.1875, 0.5);
    assert_eq!(crossing, Some(0.5));
    assert!(switched.is_softened());
    assert_eq!(before.retarded_strain(), switched.retarded_strain());
    assert_eq!(rope.tension_n(0.1875, &switched), 144.0);
    assert!(!fresh.is_softened());

    // Reconstruct the moving jaw's position from the material at threshold
    // on a 2 m piece. Both parts of the prescribed ramp meet there at 0.75 m/s.
    let t = crossing.unwrap();
    let jaw_m = 2.0 * (1.0 + switched.retarded_strain() + 144.0 / 1024.0);
    assert_eq!(jaw_m, 2.0 + 0.75 * t);
    assert_eq!((jaw_m - 2.0) / t, (2.75 - jaw_m) / (1.0 - t));

    // Starting from the same crossing, manually apply the post-impact law
    // to the remaining half second. A single unsplit call must agree.
    let mut expected = switched;
    rope.advance(
        &mut expected,
        &Retardation::new(256.0, 1.0, 0.0),
        0.375,
        0.375,
        0.5,
    );
    let mut full = fresh;
    let crossing = material.advance(&rope, &mut full, 0.0, 0.375, 1.0).unwrap();
    assert!((crossing - 0.5).abs() < 1e-13);
    assert!((full.retarded_strain() - expected.retarded_strain()).abs() < 1e-14);
    for (start, end) in [(0.375, 0.0), (0.0, 0.75)] {
        assert_eq!(material.advance(&rope, &mut full, start, end, 0.5), None);
        assert!(full.is_softened());
    }
    assert!(rope.tension_n(0.75, &full) > 144.0);
}

#[test]
fn equality_requires_a_rising_load_and_zero_time_leaves_history_untouched() {
    let rope = PowerLawRope::new(1024.0, 1.0);
    let material = Retardation::new(1024.0, 1.0, 0.0).with_impact_softening(128.0, 256.0);
    let at_threshold = PowerLawState::from_retarded_strain(0.125);
    for end in [0.125, 0.25] {
        let mut state = at_threshold;
        assert_eq!(material.advance(&rope, &mut state, 0.25, end, 0.25), None);
        assert!(!state.is_softened());
    }
    let mut state = at_threshold;
    assert_eq!(material.advance(&rope, &mut state, 0.25, 0.5, 0.0), None);
    assert_eq!(state.retarded_strain(), 0.125);
    assert_eq!(
        material.advance(&rope, &mut state, 0.25, 0.5, 0.25),
        Some(0.0)
    );

    // An initially overloaded piece can unload through the threshold.
    let mut overloaded = PowerLawState::from_retarded_strain(0.0);
    assert_eq!(
        material.advance(&rope, &mut overloaded, 0.5, 0.0, 0.25),
        None
    );
    assert!(
        material
            .advance(&rope, &mut overloaded, 0.0, 0.5, 0.25)
            .is_some()
    );
}

#[test]
fn recovery_can_cross_upwards_while_the_rope_shortens() {
    let rope = PowerLawRope::new(1000.0, 1.0);
    let before = Retardation::new(1000.0, 1.0, 0.0);
    let start = PowerLawState::from_retarded_strain(0.45);
    let mut end = start;
    rope.advance(&mut end, &before, 0.25, -0.1, 2.5);
    assert!(rope.tension_n(0.50, &start) < 120.0 && rope.tension_n(0.25, &end) < 120.0);
    // Both endpoints are below threshold. As z recovers, tension can first
    // cross upwards, then fall again. The direction at threshold changes
    // at ε = 0.34 (t = 1.6 s); the event must lie in the first interval.
    let material = before.with_impact_softening(120.0, 500.0);
    let mut state = start;
    let offset = material
        .advance(&rope, &mut state, 0.50, 0.25, 2.5)
        .unwrap();
    assert!(0.0 < offset && offset < 1.6);
    assert!(state.is_softened());
}

#[test]
fn a_fixed_length_can_reach_threshold_after_an_initial_slack_interval() {
    let rope = PowerLawRope::new(1000.0, 1.0);
    let material = Retardation::new(1000.0, 1.0, 0.0).with_impact_softening(100.0, 500.0);
    let mut state = PowerLawState::from_retarded_strain(0.40);
    // At ε = 0.30 slack ends after ln(4/3) s. The backward-Euler trial
    // then takes one more second to reach z = 0.20, T = 100 N.
    let crossing = material
        .advance(&rope, &mut state, 0.30, 0.30, 2.0)
        .unwrap();
    assert!((crossing - ((4.0_f64 / 3.0).ln() + 1.0)).abs() < 2e-13);
}
