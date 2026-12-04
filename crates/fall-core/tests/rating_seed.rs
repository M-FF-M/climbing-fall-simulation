use fall_core::ratings::{CalibrationDefaults, SingleRopeRatings};

#[test]
fn four_starting_splits_match_python_before_any_correction() {
    // The plotting script calls the reference explicit_seed with the raw
    // catalogue triple and the Appendix D defaults for the other three ropes.
    let rows = include_str!("data/quarter-sine-seeds.csv").lines().skip(1);
    assert_eq!(rows.clone().count(), 4);
    for (i, row) in rows.enumerate() {
        let fields: Vec<f64> = row.split(',').map(|v| v.parse().unwrap()).collect();
        let [
            drop,
            impact,
            dynamic,
            static_pct,
            exponent,
            set_fraction,
            median,
            shortening_slope,
            shortening_intercept_s,
            tau,
            share,
        ] = fields[..]
        else {
            panic!("unexpected fixture columns")
        };
        assert_eq!(drop, (i + 1) as f64);
        let ratings = SingleRopeRatings::from_catalogue(impact, dynamic, static_pct).unwrap();
        let defaults = CalibrationDefaults {
            version: "Appendix D, held out",
            exponent,
            set_fraction,
            recovery_time_seed_s: median,
            shortening_slope,
            shortening_intercept_s,
        };
        let seed = ratings.quarter_sine_seed(&defaults).unwrap();
        assert_eq!(seed.recovery_time_s, tau);
        assert!(
            (seed.share - share).abs() < 1e-13,
            "rope {drop}: Rust {}, Python {share}",
            seed.share
        );
        assert!(
            ratings
                .trial_material(&defaults, seed.share, seed.recovery_time_s)
                .is_some()
        );
    }
}

#[test]
fn time_is_bounded_before_computing_and_clipping_the_share() {
    let ratings = SingleRopeRatings::from_catalogue(0.79, 34.0, 6.0).unwrap();
    for (median, tau, share) in [(0.001, 0.01, 0.02), (12.0, 5.0, 0.98)] {
        let defaults = CalibrationDefaults {
            recovery_time_seed_s: median,
            ..CalibrationDefaults::IFT_TWO_CATCH_V1
        };
        let seed = ratings.quarter_sine_seed(&defaults).unwrap();
        assert_eq!((seed.recovery_time_s, seed.share), (tau, share));
    }
    // At 5 s this example has an interior split, so it also catches computing
    // the split at 12 s and only clipping the time returned to the caller.
    let ratings = SingleRopeRatings::from_catalogue(8.10, 33.24, 6.70).unwrap();
    let defaults = CalibrationDefaults {
        recovery_time_seed_s: 12.0,
        ..CalibrationDefaults::IFT_TWO_CATCH_V1
    };
    let seed = ratings.quarter_sine_seed(&defaults).unwrap();
    assert!((seed.share - 0.8017825171071361).abs() < 1e-13);
}
