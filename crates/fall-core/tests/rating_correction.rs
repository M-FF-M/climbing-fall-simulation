use fall_core::ratings::{CalibrationDefaults, PredictedRatings, SingleRopeRatings};

// Appendix D power-law defaults for predicting IFT rope 3 from ropes 1, 2 and 4.
const OTHER_THREE: CalibrationDefaults = CalibrationDefaults {
    version: "IFT 1, 2, 4",
    exponent: 1.25,
    set_fraction: 0.4187720691786895,
    recovery_time_seed_s: 1.4654234215672064,
    shortening_slope: 3.9859352059499065,
    shortening_intercept_s: -2.946073297945996,
};

fn error(target: &SingleRopeRatings, p: &PredictedRatings) -> f64 {
    ((p.impact_force_n - target.impact_force_n()) / 100.0)
        .hypot((p.dynamic_elongation - target.dynamic_elongation()) / 0.01)
}

#[test]
fn drop_three_one_correction_agrees_with_the_python_first_step() {
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.03, 6.00).unwrap();
    let start = ratings.quarter_sine_seed(&OTHER_THREE).unwrap();
    let result = ratings
        .correct_once(&OTHER_THREE, start.share, start.recovery_time_s, 20)
        .unwrap();
    // Independent adaptive forward solver and SciPy's first accepted update,
    // recorded by docs/physics/plots/rating_correction.py.
    assert!((result.share - 0.7256668158559452).abs() < 0.0002);
    assert!((result.recovery_time_s - 1.9701044297298647).abs() < 0.001);
    assert!((result.prediction.impact_force_n - 8207.088913670216).abs() < 0.2);
    assert!((100.0 * result.prediction.dynamic_elongation - 31.33121838731632).abs() < 0.003);
    assert!((result.prediction.static_elongation - 0.06).abs() < 1e-14);
    let replay = ratings
        .trial_material(&OTHER_THREE, result.share, result.recovery_time_s)
        .unwrap()
        .predict_ratings(20)
        .unwrap();
    assert_eq!(result.prediction.impact_force_n, replay.impact_force_n);
    assert_eq!(
        result.prediction.dynamic_elongation,
        replay.dynamic_elongation
    );
}

#[test]
fn an_outward_step_at_both_bounds_retains_the_finite_corner_trial() {
    // At this corner the target favours a still larger share and a shorter time.
    let ratings = SingleRopeRatings::from_catalogue(20.0, 1.0, 6.0).unwrap();
    let result = ratings.correct_once(&OTHER_THREE, 0.995, 0.01, 20).unwrap();
    assert_eq!((result.share, result.recovery_time_s), (0.995, 0.01));
    assert!(result.prediction.impact_force_n.is_finite());
    // A valid boundary start and an out-of-range start have different outcomes.
    for (share, tau, substeps) in [(0.996, 0.01, 20), (0.7, 5.01, 20), (0.7, 1.0, 0)] {
        assert!(
            ratings
                .correct_once(&OTHER_THREE, share, tau, substeps)
                .is_none()
        );
    }
}

#[test]
fn a_time_of_one_second_has_a_resolvable_logarithmic_sensitivity() {
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.03, 6.00).unwrap();
    let result = ratings.correct_once(&OTHER_THREE, 0.65, 1.0, 20).unwrap();
    assert!(result.recovery_time_s > 1.0 && result.recovery_time_s <= 5.0);
    let old = ratings
        .trial_material(&OTHER_THREE, 0.65, 1.0)
        .unwrap()
        .predict_ratings(20)
        .unwrap();
    assert!(error(&ratings, &result.prediction) < error(&ratings, &old));
}

#[test]
fn a_worse_full_proposal_is_replaced_by_an_improving_half_step() {
    let ratings = SingleRopeRatings::from_catalogue(0.79, 40.0, 6.0).unwrap();
    let (u, tau) = (0.1, 0.2);
    let result = ratings.correct_once(&OTHER_THREE, u, tau, 20).unwrap();
    // Independent Python probes on this synthetic trial give a half step near
    // (0.06629, 0.26034 s). Double it in (u, log τ) to replay the rejected one.
    assert!((result.share - 0.06629).abs() < 0.001);
    assert!((result.recovery_time_s - 0.26034).abs() < 0.001);
    let replay_error = |u, tau| {
        let material = ratings.trial_material(&OTHER_THREE, u, tau).unwrap();
        error(&ratings, &material.predict_ratings(20).unwrap())
    };
    let start = replay_error(u, tau);
    let full = replay_error(2.0 * result.share - u, result.recovery_time_s.powi(2) / tau);
    assert!(error(&ratings, &result.prediction) < start && start < full);
}
