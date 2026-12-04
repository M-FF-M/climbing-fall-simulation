use fall_core::ratings::{CalibrationDefaults, FitStop, SingleRopeRatings};

// Held-out rope 3. Its catalogue triple and defaults are also read independently
// from the IFT header and the report by docs/physics/plots/exact_static_fit.py.
const OTHER_THREE: CalibrationDefaults = CalibrationDefaults {
    version: "IFT 1, 2, 4",
    exponent: 1.25,
    set_fraction: 0.4187720691786895,
    recovery_time_seed_s: 1.4654234215672064,
    shortening_slope: 3.9859352059499065,
    shortening_intercept_s: -2.946073297945996,
};

#[test]
fn rope_three_matches_both_dynamic_ratings_on_the_exact_static_gauge() {
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.03, 6.00).unwrap();
    let fit = ratings.fit_exact_static(&OTHER_THREE, 20, 270).unwrap();
    assert_eq!(fit.stop, FitStop::Matched);
    assert_eq!(fit.starts_tried, 1);
    let t = fit.trial;
    assert!((t.prediction.impact_force_n - 8350.0).abs() < 0.001);
    assert!((t.prediction.dynamic_elongation - 0.3203).abs() < 1e-7);
    assert!((t.prediction.static_elongation - 0.06).abs() < 1e-14);
    // Independent adaptive Python fit to the same three ratings.
    assert!((t.share - 0.7676745).abs() < 0.0002);
    assert!((t.recovery_time_s - 2.488573).abs() < 0.001);
    let replay = ratings
        .trial_material(&OTHER_THREE, t.share, t.recovery_time_s)
        .unwrap()
        .predict_ratings(20)
        .unwrap();
    assert_eq!(t.prediction.impact_force_n, replay.impact_force_n);
    assert_eq!(t.prediction.dynamic_elongation, replay.dynamic_elongation);
    assert_eq!(t.prediction.static_elongation, replay.static_elongation);
    // A match on the last allowed replay is still a match.
    let exact_budget = ratings
        .fit_exact_static(&OTHER_THREE, 20, fit.evaluations)
        .unwrap();
    assert_eq!(exact_budget.stop, FitStop::Matched);
    assert_eq!(exact_budget.evaluations, fit.evaluations);
}

#[test]
fn a_budget_ending_during_differentiation_keeps_the_best_evaluated_probe() {
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.03, 6.00).unwrap();
    let seed = ratings.quarter_sine_seed(&OTHER_THREE).unwrap();
    let (u, tau) = (seed.share, seed.recovery_time_s);
    let log_tau = tau.ln();
    let probe_tau = (log_tau + 0.0002 * log_tau).exp();
    let norm = |share, time| {
        let p = ratings
            .trial_material(&OTHER_THREE, share, time)
            .unwrap()
            .predict_ratings(20)
            .unwrap();
        ((p.impact_force_n - ratings.impact_force_n()) / 100.0)
            .hypot((p.dynamic_elongation - ratings.dynamic_elongation()) / 0.01)
    };
    assert!(norm(u, probe_tau) < norm(u, tau).min(norm(u + 0.0002 * u, tau)));
    let fit = ratings.fit_exact_static(&OTHER_THREE, 20, 3).unwrap();
    assert_eq!(
        (fit.stop, fit.evaluations, fit.starts_tried),
        (FitStop::EvaluationLimit, 3, 1)
    );
    assert_eq!((fit.trial.share, fit.trial.recovery_time_s), (u, probe_tau));
    assert!(ratings.fit_exact_static(&OTHER_THREE, 20, 0).is_none());
    assert!(ratings.fit_exact_static(&OTHER_THREE, 0, 3).is_none());
}

#[test]
fn the_synthetic_triple_exhausts_all_starts_at_the_five_second_bound() {
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.0, 8.5).unwrap();
    let defaults = CalibrationDefaults::IFT_TWO_CATCH_V1;
    let fit = ratings.fit_exact_static(&defaults, 20, 271).unwrap();
    assert_eq!((fit.stop, fit.starts_tried), (FitStop::StartsExhausted, 3));
    assert!(fit.evaluations <= 270);
    let t = fit.trial;
    assert_eq!(t.recovery_time_s, 5.0);
    // At the time bound, SciPy also retains a finite dynamic mismatch.
    assert!((t.prediction.impact_force_n - 8315.592).abs() < 0.2);
    assert!((100.0 * t.prediction.dynamic_elongation - 31.482385).abs() < 0.003);
    assert!((t.prediction.static_elongation - 0.085).abs() < 1e-14);
    // Interrupt a later start while its new proposals can still be worse
    // than those from the first start. The earlier finite fit stays available.
    let mid = ratings.fit_exact_static(&defaults, 20, 91).unwrap();
    assert_eq!((mid.stop, mid.evaluations), (FitStop::EvaluationLimit, 91));
    assert!(mid.starts_tried >= 2);
    assert_eq!(mid.trial.recovery_time_s, 5.0);
    assert!((mid.trial.prediction.impact_force_n - t.prediction.impact_force_n).abs() < 0.2);
}

#[test]
fn a_missing_analytic_seed_allows_the_first_alternative_start() {
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.03, 6.00).unwrap();
    let defaults = CalibrationDefaults {
        recovery_time_seed_s: f64::NAN,
        ..OTHER_THREE
    };
    assert!(ratings.quarter_sine_seed(&defaults).is_none());
    let fit = ratings.fit_exact_static(&defaults, 20, 1).unwrap();
    assert_eq!(
        (fit.stop, fit.evaluations, fit.starts_tried),
        (FitStop::EvaluationLimit, 1, 1)
    );
    assert_eq!((fit.trial.share, fit.trial.recovery_time_s), (0.2, 0.07));
}
