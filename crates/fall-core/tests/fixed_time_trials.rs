use fall_core::ratings::{CalibrationDefaults, FitStop, SingleRopeRatings};

const DEFAULTS: CalibrationDefaults = CalibrationDefaults::IFT_TWO_CATCH_V1;

#[test]
fn releasing_the_static_gauge_recovers_the_synthetic_dynamic_pair() {
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.0, 8.5).unwrap();
    let exact = ratings.fit_exact_static(&DEFAULTS, 20, 270).unwrap();
    assert_eq!(exact.stop, FitStop::StartsExhausted);
    assert!((exact.trial.prediction.static_elongation - 0.085).abs() < 1e-14);
    assert!(exact.trial.prediction.dynamic_elongation < 0.315);
    let [fast, middle, slow] = ratings
        .fixed_time_trials(&DEFAULTS, exact.trial.share, 5.0, 20, 270)
        .map(Option::unwrap);
    for (fit, tau) in [(fast, 0.1), (middle, 1.0)] {
        assert_eq!(fit.stop, FitStop::StartsExhausted);
        assert_eq!(fit.trial.recovery_time_s, tau);
        assert!((fit.trial.share - 0.995).abs() < 1e-8);
        assert!((fit.trial.prediction.dynamic_elongation - 0.32).abs() > 0.01);
    }
    let t = slow.trial;
    assert_eq!(slow.stop, FitStop::Matched);
    assert_eq!(t.recovery_time_s, 5.0);
    assert!((t.prediction.impact_force_n - 8350.0).abs() < 0.001);
    assert!((t.prediction.dynamic_elongation - 0.32).abs() < 1e-7);
    // Independent Python fit at 5 s, using the report's adaptive first catch.
    assert!((t.share - 0.66579318).abs() < 0.0002);
    assert!((t.prediction.static_elongation - 0.08017009).abs() < 0.00003);
    assert!((t.prediction.static_elongation - t.trial_static_elongation).abs() < 1e-14);
    let replay = ratings
        .trial_material_at_static(
            &DEFAULTS,
            t.share,
            t.recovery_time_s,
            t.trial_static_elongation,
        )
        .unwrap()
        .predict_ratings(20)
        .unwrap();
    assert_eq!(replay.dynamic_elongation, t.prediction.dynamic_elongation);
    assert_eq!(replay.impact_force_n, t.prediction.impact_force_n);
    assert_eq!(replay.static_elongation, t.prediction.static_elongation);
}

#[test]
fn a_trial_gauge_above_ten_percent_still_uses_the_rated_dynamic_strain() {
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.0, 8.5).unwrap();
    assert!(SingleRopeRatings::from_catalogue(8.35, 32.0, 20.0).is_err());
    let trial = ratings
        .trial_material_at_static(&DEFAULTS, 0.45, 1.0, 0.20)
        .unwrap();
    let a = trial.initial.instant_strain_80kg;
    let b = trial.initial.retarded_strain_80kg;
    let light = a * (5.0_f64 / 80.0).powf(1.0 / DEFAULTS.exponent) + b * 5.0 / 80.0;
    assert!(((a + b - light) / (1.0 + light) - 0.20).abs() < 1e-14);
    let soft_strain = b + DEFAULTS.set_fraction * 0.32 * (1.0 + a + b);
    assert!((trial.softened_stiffness_n * soft_strain - 80.0 * 9.80665).abs() < 1e-10);
    assert_eq!(ratings.static_elongation(), 0.085);
}

#[test]
fn each_time_has_its_own_budget_and_the_trial_floor_preserves_the_input() {
    let target = SingleRopeRatings::from_catalogue(8.35, 32.0, 0.05).unwrap();
    let trials = target.fixed_time_trials(&DEFAULTS, 0.6, 4.0, 20, 1);
    for (result, tau) in trials.into_iter().zip([0.1, 1.0, 4.0]) {
        let fit = result.unwrap();
        assert_eq!((fit.stop, fit.evaluations), (FitStop::EvaluationLimit, 1));
        assert_eq!(fit.trial.recovery_time_s, tau);
        assert_eq!(fit.trial.trial_static_elongation, 0.001);
    }
    assert_eq!(target.static_elongation(), 0.0005);
    for (share, cap, budget) in [(0.6, 5.0, 0), (0.0, 5.0, 1), (0.6, f64::NAN, 1)] {
        assert!(
            target
                .fixed_time_trials(&DEFAULTS, share, cap, 20, budget)
                .iter()
                .all(Option::is_none)
        );
    }
}
