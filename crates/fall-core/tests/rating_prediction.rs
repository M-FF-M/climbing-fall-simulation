use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG};
use fall_core::ratings::{CalibrationDefaults, SingleRopeRatings, TrialMaterial};

fn drop_three() -> TrialMaterial {
    // Appendix D, catalogue-defaults.csv: hold out rope 3. Recover the known
    // trial share from K in catalogue-fits.csv as in the drop 2 material test.
    let defaults = CalibrationDefaults {
        version: "IFT 1, 2, 4",
        exponent: 1.25,
        recovery_time_seed_s: 1.4654234215672064,
        set_fraction: 0.4187720691786895,
        shortening_slope: 3.9859352059499065,
        shortening_intercept_s: -2.946073297945996,
    };
    let ratings = SingleRopeRatings::from_catalogue(8.35, 32.03, 6.00).unwrap();
    let s = ratings.static_elongation();
    let a = (MASS_KG * GRAVITY_M_S2 / 31543.931189604564).powf(1.0 / defaults.exponent);
    let share = a * (1.0 - (1.0 + s) * (5.0 / MASS_KG).powf(1.0 / defaults.exponent)) / s;
    ratings
        .trial_material(&defaults, share, 2.4885728111904486)
        .unwrap()
}

#[test]
fn drop_three_refines_toward_the_archived_ratings_and_gauge_depths() {
    let trial = drop_three();
    let coarse = trial.predict_ratings(10).unwrap();
    let fine = trial.predict_ratings(20).unwrap();
    // Fit row for P,d,s; gauge row for the independent H0 and Hmax values.
    // The tolerances are for this material (see rating-prediction.tex).
    for (a, b, reference, tolerance) in [
        (
            coarse.impact_force_n,
            fine.impact_force_n,
            8349.999951186792,
            0.10,
        ),
        (
            coarse.dynamic_elongation,
            fine.dynamic_elongation,
            32.030000028209685 / 100.0,
            0.000031,
        ),
        (
            coarse.first_bottom_depth_m,
            fine.first_bottom_depth_m,
            3.3627582233206894,
            0.00009,
        ),
    ] {
        assert!((b - reference).abs() < tolerance);
        assert!((b - reference).abs() < (a - reference).abs());
    }
    for r in [&coarse, &fine] {
        assert!((r.static_elongation - 0.06).abs() < 1e-13);
        assert!((r.hanging_depth_m - 2.4741863383610547).abs() < 1e-12);
        let d = (r.first_bottom_depth_m - r.hanging_depth_m) / (r.hanging_depth_m + 0.30);
        assert!((d - r.dynamic_elongation).abs() < 1e-14);
    }
    // Independent Python vertex interpolation of the same 1 ms Rust trace.
    // These tighter same-step bounds distinguish a vertex from its grid sample.
    assert!((fine.impact_force_n - 8350.035829468012).abs() < 1e-6);
    assert!((fine.first_bottom_depth_m - 3.3627995623729854).abs() < 1e-10);
}

#[test]
fn incomplete_arrests_and_zero_substeps_yield_no_rating() {
    let mut trial = drop_three();
    assert!(trial.predict_ratings(0).is_none());
    // With only 1 N at unit elastic strain the mass is still descending at 450 ms.
    trial.initial.force_scale_n = 1.0;
    assert!(trial.predict_ratings(10).is_none());
}
