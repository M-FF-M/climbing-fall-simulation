use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG};
use fall_core::power_law::{PowerLawRope, PowerLawState};
use fall_core::ratings::{CalibrationDefaults, RatingError, SingleRopeRatings};

#[test]
fn shortening_uses_the_trial_time_and_clamps_the_negative_branch() {
    let defaults = CalibrationDefaults::IFT_TWO_CATCH_V1;
    assert_eq!(defaults.shortening_factor_s(0.5), 0.0);
    // The four-rope Python estimator at a trial recovery time of 2 seconds.
    assert!((defaults.shortening_factor_s(2.0) - 5.556581410251298).abs() < 1e-12);
}

#[test]
fn drop_two_coefficients_reproduce_both_gauge_loads_and_the_reported_ratio() {
    // Conditioned rebound fit, drop 2, measurements/drop_fit/rating-fits.csv.
    let ratings = SingleRopeRatings::from_catalogue(8.10, 33.24, 6.70).unwrap();
    assert_eq!(ratings.impact_force_n(), 8100.0);
    assert!((ratings.dynamic_elongation() - 0.3324).abs() < 1e-15);
    assert!((ratings.static_elongation() - 0.067).abs() < 1e-15);
    let p = 1.25;
    let c = ratings.static_coefficients(p, 0.760753423).unwrap();
    // The independently archived coefficients use extension in metres and kN
    // for a 2.60 m span. Allow for the CSV's rounding of the split and stiffness.
    assert!((c.force_scale_n - 1000.0 * 8.4089845 * 2.6_f64.powf(p)).abs() < 0.0001);
    assert!((c.retarded_stiffness_n - 1000.0 * 17.5688713 * 2.6).abs() < 0.0001);

    let spring = PowerLawRope::new(c.force_scale_n, p);
    let gauge_length_m = |mass_kg: f64| {
        let load = mass_kg * GRAVITY_M_S2;
        let z = load / c.retarded_stiffness_n;
        let strain = (load / c.force_scale_n).powf(1.0 / p) + z;
        let tension = spring.tension_n(strain, &PowerLawState::from_retarded_strain(z));
        assert!((tension - load).abs() < 1e-10);
        1.0 + strain // This example uses a gauge 1 m long when unloaded.
    };
    let light = gauge_length_m(5.0);
    let heavy = gauge_length_m(MASS_KG);
    assert!((light - 1.007348583).abs() < 1e-9);
    assert!((heavy - 1.074840938).abs() < 1e-9);
    assert!((100.0 * (heavy / light - 1.0) - 6.70).abs() < 1e-12);
}

#[test]
fn changing_the_trial_split_preserves_the_static_target() {
    let ratings = SingleRopeRatings::from_catalogue(6.5, 40.0, 10.0).unwrap();
    for (p, share) in [(1.0, 0.005), (1.25, 0.5), (2.0, 0.995)] {
        let c = ratings.static_coefficients(p, share).unwrap();
        let q = 5.0 / MASS_KG;
        let light = 1.0 + c.instant_strain_80kg * q.powf(1.0 / p) + c.retarded_strain_80kg * q;
        let heavy = 1.0 + c.instant_strain_80kg + c.retarded_strain_80kg;
        assert!((heavy / light - 1.10).abs() < 1e-14);
    }
}

#[test]
fn synthetic_ratings_preserve_the_peak_static_and_finiteness_checks() {
    use RatingError::*;
    for (peak, dynamic, gauge, error) in [
        (0.784532, 45.0, 7.0, ImpactForce),
        (f64::MAX, 45.0, 7.0, ImpactForce),
        (8.0, 0.0, 7.0, DynamicElongation),
        (8.0, f64::NAN, 7.0, DynamicElongation),
        (8.0, f64::INFINITY, 7.0, DynamicElongation),
        (8.0, 45.0, 10.01, StaticElongation),
        (8.0, 45.0, f64::NAN, StaticElongation),
    ] {
        assert_eq!(
            SingleRopeRatings::from_synthetic(peak, dynamic, gauge).unwrap_err(),
            error
        );
    }
}

#[test]
fn catalogue_errors_identify_the_field_and_trial_errors_allow_another_split() {
    use RatingError::*;
    for (peak, dynamic, static_pct, error) in [
        (0.784532, 35.0, 8.0, ImpactForce),
        (f64::MAX, 35.0, 8.0, ImpactForce),
        (f64::NAN, 35.0, 8.0, ImpactForce),
        (8.0, 0.0, 8.0, DynamicElongation),
        (8.0, 43.736, 8.0, DynamicElongation),
        (8.0, f64::NAN, 8.0, DynamicElongation),
        (8.0, 35.0, -0.5, StaticElongation),
        (8.0, 35.0, 10.01, StaticElongation),
        (8.0, 35.0, f64::INFINITY, StaticElongation),
    ] {
        assert_eq!(
            SingleRopeRatings::from_catalogue(peak, dynamic, static_pct).unwrap_err(),
            error
        );
    }
    let ratings = SingleRopeRatings::from_catalogue(7.5, 35.0, 8.0).unwrap();
    for (p, share) in [
        (1.0, 0.0),
        (1.0, 1.0),
        (0.0, 0.5),
        (50.0, 0.5),
        (f64::NAN, 0.5),
    ] {
        assert!(ratings.static_coefficients(p, share).is_none());
    }
}
