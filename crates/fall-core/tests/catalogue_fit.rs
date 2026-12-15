use fall_core::ratings::{
    CalibrationDefaults, CatalogueFit, CatalogueFitError, CatalogueFitStatus, RatingError,
    SingleRopeRatings, fit_single_rope,
};

const DEFAULTS: CalibrationDefaults = CalibrationDefaults::IFT_TWO_CATCH_V1;

#[test]
fn editing_then_restoring_catalogue_ratings_reproduces_the_material() {
    let fit = || fit_single_rope(8.0, 32.0, 7.0).unwrap();
    let material_bits = |f: &CatalogueFit| {
        let m = &f.material;
        [
            m.exponent,
            m.initial.force_scale_n,
            m.initial.retarded_stiffness_n,
            m.initial.instant_strain_80kg,
            m.initial.retarded_strain_80kg,
            m.softened_stiffness_n,
            m.recovery_time_s,
            m.shortening_factor_s,
        ]
        .map(f64::to_bits)
    };
    let first = fit();
    let edited = fit_single_rope(8.0, 32.5, 7.0).unwrap();
    assert_ne!(material_bits(&first), material_bits(&edited));
    let restored = fit();
    assert_eq!(material_bits(&first), material_bits(&restored));
    assert_eq!(restored.status, CatalogueFitStatus::Matched);
    let target = SingleRopeRatings::from_catalogue(8.0, 32.0, 7.0).unwrap();
    verify_returned_material(&restored, &target, "ift-two-catch-v2");
}

fn verify_returned_material(fit: &CatalogueFit, target: &SingleRopeRatings, version: &str) {
    let m = &fit.material;
    let p = m.predict_ratings(20).unwrap();
    assert_eq!(fit.prediction.impact_force_n, p.impact_force_n);
    assert_eq!(fit.prediction.dynamic_elongation, p.dynamic_elongation);
    assert_eq!(fit.prediction.static_elongation, p.static_elongation);
    assert_eq!(
        fit.residuals.impact_force_n,
        p.impact_force_n - target.impact_force_n()
    );
    assert_eq!(
        fit.residuals.dynamic_elongation,
        p.dynamic_elongation - target.dynamic_elongation()
    );
    assert_eq!(
        fit.residuals.static_elongation,
        p.static_elongation - target.static_elongation()
    );
    assert_eq!(
        m.shortening_factor_s,
        DEFAULTS.shortening_factor_s(m.recovery_time_s)
    );
    assert_eq!(fit.calibration_version, version);
}

#[test]
fn selected_power_replays_all_ratings_including_partial_matches() {
    use CatalogueFitStatus::{Approximate, DynamicMatch, Matched};
    for (peak, dynamic, gauge, power, status) in [
        (8.8, 32.0, 9.3, 1.40, Matched),
        (8.35, 32.0, 2.0, 1.10, DynamicMatch),
        (9.0, 40.0, 6.0, 1.50, Approximate),
    ] {
        let target = SingleRopeRatings::from_catalogue(peak, dynamic, gauge).unwrap();
        let fit = fit_single_rope(peak, dynamic, gauge).unwrap();
        assert_eq!(fit.status, status);
        assert!(fit.outside_ift_rating_ranges);
        assert_eq!(fit.material.exponent, power);
        verify_returned_material(&fit, &target, "ift-two-catch-v2");
        let residual = fit.residuals;
        if status != Approximate {
            assert!(residual.impact_force_n.abs() < 0.001);
            assert!(residual.dynamic_elongation.abs() < 1e-7);
        }
        match status {
            Matched => {
                assert!(residual.static_elongation.abs() <= 1e-6);
                assert!((fit.material.recovery_time_s - 10.253).abs() < 0.002);
            }
            DynamicMatch => assert!((0.010..0.011).contains(&residual.static_elongation)),
            Approximate => {
                // The original dynamic norm was 5.43. Improving that pair
                // has priority over the larger remaining static error.
                let error =
                    (residual.impact_force_n / 100.0).hypot(residual.dynamic_elongation / 0.01);
                assert!((4.3..4.5).contains(&error));
                assert!(residual.static_elongation > 0.01);
            }
        }
    }
}

#[test]
fn fixed_power_coefficients_reproduce_all_signed_errors_across_fit_modes() {
    for (peak, dynamic, gauge, status, outside) in [
        (8.35, 32.0, 8.5, CatalogueFitStatus::Matched, false),
        (8.35, 32.0, 2.0, CatalogueFitStatus::DynamicMatch, true),
        (9.0, 40.0, 6.0, CatalogueFitStatus::Approximate, true),
    ] {
        let target = SingleRopeRatings::from_catalogue(peak, dynamic, gauge).unwrap();
        let fit = target.fit_v1().unwrap();
        verify_returned_material(&fit, &target, DEFAULTS.version);
        assert_eq!(fit.status, status);
        assert_eq!(fit.outside_ift_rating_ranges, outside);
        if status == CatalogueFitStatus::Approximate {
            // Independent, three-coordinate SciPy fit to the same scaled errors.
            assert!((fit.prediction.impact_force_n - 8797.06).abs() < 0.4);
            assert!((100.0 * fit.prediction.dynamic_elongation - 34.96154).abs() < 0.004);
            assert!((100.0 * fit.prediction.static_elongation - 5.39113).abs() < 0.003);
        } else {
            assert!(fit.residuals.impact_force_n.abs() < 0.001);
            assert!(fit.residuals.dynamic_elongation.abs() < 1e-7);
            assert_eq!(
                fit.residuals.static_elongation.abs() <= 1e-6,
                status == CatalogueFitStatus::Matched
            );
        }
    }
}

#[test]
fn an_interior_time_improves_the_dynamic_pair_over_the_reference_starts() {
    let target = SingleRopeRatings::from_catalogue(4.0, 8.0, 6.0).unwrap();
    let fit = target.fit_with_defaults(&DEFAULTS, 20, 270).unwrap();
    verify_returned_material(&fit, &target, DEFAULTS.version);
    assert_eq!(fit.status, CatalogueFitStatus::Approximate);
    assert!((fit.material.recovery_time_s - 0.87456).abs() < 0.002);
    let norm = |p: fall_core::ratings::PredictedRatings| {
        ((p.impact_force_n - 4000.0) / 100.0).hypot((p.dynamic_elongation - 0.08) / 0.01)
    };
    let exact = target.fit_exact_static(&DEFAULTS, 20, 270).unwrap().trial;
    let final_error = norm(fit.prediction);
    assert!(final_error < norm(exact.prediction));
    for cap in [5.0, 15.0] {
        for start in target
            .fixed_time_trials(&DEFAULTS, exact.share, cap, 20, 270)
            .into_iter()
            .flatten()
        {
            assert!(final_error < norm(start.trial.prediction));
        }
    }
}

#[test]
fn invalid_input_and_a_missing_finite_replay_are_distinct() {
    for (peak, dynamic, gauge, field) in [
        (f64::NAN, 32.0, 6.0, RatingError::ImpactForce),
        (8.35, 41.0, 6.0, RatingError::DynamicElongation),
        (8.35, 32.0, 11.0, RatingError::StaticElongation),
    ] {
        assert_eq!(
            fit_single_rope(peak, dynamic, gauge).unwrap_err(),
            CatalogueFitError::InvalidInput(field)
        );
    }
    // This positive dynamic rating passes input validation. The softening
    // increment rounds away in every candidate material on this grid.
    assert_eq!(
        fit_single_rope(8.35, 1e-250, 6.0).unwrap_err(),
        CatalogueFitError::NumericallyInconclusive
    );
    let target = SingleRopeRatings::from_catalogue(8.35, 32.0, 6.0).unwrap();
    for (steps, allowance) in [(0, 270), (20, 0)] {
        assert_eq!(
            target
                .fit_with_defaults(&DEFAULTS, steps, allowance)
                .unwrap_err(),
            CatalogueFitError::NumericallyInconclusive
        );
    }
}

#[test]
fn synthetic_sls_ratings_match_without_relaxing_the_catalogue_limit() {
    // Recorded in baselines/js-sls/ratings.json. The filtered force and both
    // elongations are passed in the same units as a manufacturer's datasheet.
    let (peak, dynamic, gauge) = (5.412096242056, 43.73624882978946, 9.62228836021708);
    assert_eq!(
        fit_single_rope(peak, dynamic, gauge).unwrap_err(),
        CatalogueFitError::InvalidInput(RatingError::DynamicElongation)
    );
    let target = SingleRopeRatings::from_synthetic(peak, dynamic, gauge).unwrap();
    assert_eq!(target.dynamic_elongation(), dynamic / 100.0);
    let fit = target.fit().unwrap();
    assert_eq!(fit.status, CatalogueFitStatus::Matched);
    assert!(fit.outside_ift_rating_ranges);
    verify_returned_material(&fit, &target, "ift-two-catch-v2");
    assert!(fit.residuals.impact_force_n.abs() < 0.001);
    assert!(fit.residuals.dynamic_elongation.abs() < 1e-7);
    assert!(fit.residuals.static_elongation.abs() <= 1e-6);
}

#[test]
fn explicit_defaults_keep_their_own_version() {
    let target = SingleRopeRatings::from_catalogue(8.35, 32.0, 6.0).unwrap();
    let defaults = CalibrationDefaults {
        version: "validation fixture",
        ..DEFAULTS
    };
    assert_eq!(
        target
            .fit_with_defaults(&defaults, 20, 270)
            .unwrap()
            .calibration_version,
        defaults.version
    );
}

#[test]
fn finite_limited_trials_are_returned_and_a_recovered_dynamic_match_has_priority() {
    let target = SingleRopeRatings::from_catalogue(6.0, 5.0, 6.0).unwrap();
    let limited = target.fit_with_defaults(&DEFAULTS, 20, 1).unwrap();
    assert_eq!(limited.status, CatalogueFitStatus::Approximate);
    verify_returned_material(&limited, &target, DEFAULTS.version);
    let exact = target.fit_exact_static(&DEFAULTS, 20, 270).unwrap();
    for cap in [5.0, 15.0] {
        assert!(
            target
                .fixed_time_trials(&DEFAULTS, exact.trial.share, cap, 20, 270)
                .into_iter()
                .flatten()
                .all(|f| f.stop != fall_core::ratings::FitStop::Matched)
        );
    }
    let recovered = target.fit_with_defaults(&DEFAULTS, 20, 270).unwrap();
    assert_eq!(recovered.status, CatalogueFitStatus::DynamicMatch);
    verify_returned_material(&recovered, &target, DEFAULTS.version);
    assert!(recovered.residuals.impact_force_n.abs() < 0.001);
    assert!(recovered.residuals.dynamic_elongation.abs() < 1e-7);
}
