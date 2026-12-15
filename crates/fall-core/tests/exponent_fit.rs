use fall_core::ratings::{
    CalibrationDefaults, CatalogueFit, CatalogueFitError, CatalogueFitStatus, SingleRopeRatings,
};

const DEFAULTS: CalibrationDefaults = CalibrationDefaults::IFT_TWO_CATCH_V1;

fn target(peak: f64, dynamic: f64, gauge: f64) -> SingleRopeRatings {
    SingleRopeRatings::from_catalogue(peak, dynamic, gauge).unwrap()
}

fn material(fit: &CatalogueFit) -> [u64; 8] {
    let m = &fit.material;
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
}

#[test]
fn the_original_full_match_survives_even_an_unlimited_request() {
    for input in [target(8.8, 32.0, 5.5), target(8.35, 32.0, 8.5)] {
        let control = input.fit_with_defaults(&DEFAULTS, 20, 270).unwrap();
        let actual = input
            .fit_with_exponents(&DEFAULTS, 20, 270, usize::MAX)
            .unwrap();
        assert_eq!(actual.status, CatalogueFitStatus::Matched);
        assert_eq!(material(&actual), material(&control));
    }
}

#[test]
fn an_empty_budget_cannot_be_mistaken_for_a_poor_match() {
    let input = target(8.8, 32.0, 9.3);
    for (substeps, trials, powers) in [(0, 270, 4), (20, 0, 4), (20, 270, 0)] {
        assert_eq!(
            input
                .fit_with_exponents(&DEFAULTS, substeps, trials, powers)
                .unwrap_err(),
            CatalogueFitError::NumericallyInconclusive
        );
    }
    let one = input.fit_with_exponents(&DEFAULTS, 20, 270, 1).unwrap();
    assert_eq!(one.status, CatalogueFitStatus::DynamicMatch);
    assert_eq!(one.material.exponent, 1.25);
    assert!((one.prediction.static_elongation - 0.0762621).abs() < 1e-7);
}

#[test]
fn a_second_upward_step_only_runs_if_the_first_could_not_match() {
    let input = target(8.85, 32.5, 9.35);
    let limited = input.fit_with_exponents(&DEFAULTS, 20, 270, 2).unwrap();
    assert_eq!(limited.material.exponent, 1.40);
    assert_eq!(limited.status, CatalogueFitStatus::DynamicMatch);
    let full = input.fit_with_exponents(&DEFAULTS, 20, 270, 3).unwrap();
    assert_eq!(full.material.exponent, 1.50);
    assert_eq!(full.status, CatalogueFitStatus::Matched);
}

#[test]
fn exhausted_inner_searches_can_still_return_the_best_finite_replay() {
    // Each fixed-time search can only evaluate its initial point.
    let input = target(8.35, 32.0, 2.0);
    let one = input.fit_with_exponents(&DEFAULTS, 20, 1, 1).unwrap();
    let many = input.fit_with_exponents(&DEFAULTS, 20, 1, 4).unwrap();
    let norm = |fit: &CatalogueFit| {
        (fit.residuals.impact_force_n / 100.0).hypot(fit.residuals.dynamic_elongation / 0.01)
    };
    assert_eq!(one.status, CatalogueFitStatus::Approximate);
    assert!(norm(&many) <= norm(&one));
}

#[test]
fn screening_can_find_a_dynamic_match_and_cannot_supply_the_final_replay() {
    let input = target(8.8, 36.0, 7.0);
    let selected = input.fit_with_exponents(&DEFAULTS, 20, 270, 4).unwrap();
    assert_eq!(selected.status, CatalogueFitStatus::DynamicMatch);
    assert_eq!(selected.material.exponent, 1.50);
    let full = input
        .fit_with_defaults(
            &CalibrationDefaults {
                exponent: 1.50,
                ..DEFAULTS
            },
            20,
            270,
        )
        .unwrap();
    assert_eq!(material(&selected), material(&full));
}

#[test]
fn a_failed_initial_trial_still_allows_the_other_powers() {
    let input = target(8.8, 32.0, 5.5);
    let invalid = CalibrationDefaults {
        exponent: f64::NAN,
        ..DEFAULTS
    };
    assert!(input.fit_with_exponents(&invalid, 20, 270, 1).is_err());
    let recovered = input.fit_with_exponents(&invalid, 20, 270, 2).unwrap();
    assert_eq!(recovered.status, CatalogueFitStatus::Matched);
    assert_eq!(recovered.material.exponent, 1.40);
}
