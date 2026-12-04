use fall_core::ratings::{CalibrationDefaults, RatingCorrection, SingleRopeRatings};

const DEFAULTS: CalibrationDefaults = CalibrationDefaults::IFT_TWO_CATCH_V1;

fn verify_replay(target: &SingleRopeRatings, t: RatingCorrection) {
    let replay = target
        .trial_material_at_static(
            &DEFAULTS,
            t.share,
            t.recovery_time_s,
            t.trial_static_elongation,
        )
        .unwrap()
        .predict_ratings(20)
        .unwrap();
    assert_eq!(replay.impact_force_n, t.prediction.impact_force_n);
    assert_eq!(replay.dynamic_elongation, t.prediction.dynamic_elongation);
    assert_eq!(replay.static_elongation, t.prediction.static_elongation);
    assert!((replay.impact_force_n - target.impact_force_n()).abs() < 0.001);
    assert!((replay.dynamic_elongation - target.dynamic_elongation()).abs() < 1e-7);
}

#[test]
fn widening_reaches_an_interior_time_with_all_three_ratings() {
    let target = SingleRopeRatings::from_catalogue(8.35, 32.0, 8.5).unwrap();
    let fit = target.closest_static_fit(&DEFAULTS, 20, 270).unwrap();
    let first = fit.within_five_seconds.unwrap();
    verify_replay(&target, first);
    verify_replay(&target, fit.selected);
    assert!(fit.widened);
    assert_eq!(first.recovery_time_s, 5.0);
    // Independent report fit on the adaptive Python trajectory.
    assert!((first.prediction.static_elongation - 0.08017009).abs() < 0.00003);
    assert!((fit.selected.recovery_time_s - 6.37056).abs() < 0.006);
    assert!((fit.selected.prediction.static_elongation - 0.085).abs() < 1e-8);
}

#[test]
fn at_the_share_bound_widening_retains_or_improves_the_previous_match() {
    let target = SingleRopeRatings::from_catalogue(8.35, 32.0, 2.0).unwrap();
    let fit = target.closest_static_fit(&DEFAULTS, 20, 270).unwrap();
    let first = fit.within_five_seconds.unwrap();
    assert!(fit.widened);
    for t in [first, fit.selected] {
        verify_replay(&target, t);
        assert!((t.share - 0.995).abs() < 1e-6);
        assert!((t.recovery_time_s - 1.43365).abs() < 0.001);
        assert!((t.prediction.static_elongation - 0.038609).abs() < 0.00003);
    }
    let error =
        |t: RatingCorrection| (t.prediction.static_elongation - target.static_elongation()).abs();
    assert!(error(fit.selected) <= error(first));
}

#[test]
fn widening_uses_the_fractional_strain_threshold() {
    // Two targets on opposite sides of the 1e-6 residual threshold, both
    // just beyond the static elongation reachable at 5 s on the 50 µs grid.
    for (percent, widened) in [(8.01832, false), (8.01848, true)] {
        let target = SingleRopeRatings::from_catalogue(8.35, 32.0, percent).unwrap();
        let fit = target.closest_static_fit(&DEFAULTS, 20, 270).unwrap();
        let first = fit.within_five_seconds.unwrap();
        let error = (first.prediction.static_elongation - target.static_elongation()).abs();
        assert!(error > 1e-8);
        assert_eq!(error > 1e-6, widened);
        assert_eq!(fit.widened, widened);
        verify_replay(&target, fit.selected);
        if !widened {
            assert_eq!(fit.selected.share, first.share);
            assert_eq!(fit.selected.recovery_time_s, first.recovery_time_s);
        }
    }
}

#[test]
fn an_exact_initial_fit_is_returned_and_zero_allowance_supplies_no_match() {
    let target = SingleRopeRatings::from_catalogue(8.35, 32.0, 6.0).unwrap();
    let exact = target.fit_exact_static(&DEFAULTS, 20, 270).unwrap();
    let fit = target.closest_static_fit(&DEFAULTS, 20, 270).unwrap();
    assert!(!fit.widened);
    assert_eq!(fit.selected.recovery_time_s, exact.trial.recovery_time_s);
    assert_eq!(fit.selected.share, exact.trial.share);
    assert!(target.closest_static_fit(&DEFAULTS, 20, 0).is_none());
}
