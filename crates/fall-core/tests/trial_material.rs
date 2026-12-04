use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG, SingleMassDrop};
use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::ratings::{CalibrationDefaults, SingleRopeRatings};

// Appendix D, catalogue-defaults.csv, held_out=2, law=power.
const OTHER_THREE: CalibrationDefaults = CalibrationDefaults {
    version: "IFT 1, 3, 4",
    exponent: 1.25,
    recovery_time_seed_s: 1.874429348922358,
    set_fraction: 0.4187720691786895,
    shortening_slope: 4.420872625482744,
    shortening_intercept_s: -3.2155081055192656,
};

#[test]
fn drop_two_trial_reproduces_the_archived_material_and_switch() {
    // Appendix D, catalogue-fits.csv, drop=2, name=power. Its stiffnesses
    // multiply dimensionless strain in kN and ratio means Kr_after / Kr_before.
    let ratings = SingleRopeRatings::from_catalogue(8.10, 33.24, 6.70).unwrap();
    let (k, kr0) = (27763.5429837531, 45675.14594124638);
    let kr1 = kr0 * 0.10297937650748508;
    let tau = 2.883386350980466;
    let b = 9.531575682220854;
    let w = MASS_KG * GRAVITY_M_S2;
    let p = OTHER_THREE.exponent;

    // Recover u from the instantaneous coefficient alone. The slow spring
    // coefficients and shortening factor remain independent comparison values.
    let s = ratings.static_elongation();
    let a = (w / k).powf(1.0 / p);
    let share = a * (1.0 - (1.0 + s) * (5.0 / MASS_KG).powf(1.0 / p)) / s;
    let trial = ratings.trial_material(&OTHER_THREE, share, tau).unwrap();
    assert!((trial.initial.force_scale_n - k).abs() < 1e-7);
    assert!((trial.initial.retarded_stiffness_n - kr0).abs() < 1e-7);
    assert!((trial.softened_stiffness_n - kr1).abs() < 1e-7);
    assert!((trial.shortening_factor_s - b).abs() < 1e-12);

    // Give the existing rig both materials and compare through loading and
    // unloading. Locate the new trial's event in its actual rising force trace.
    let (rope, softening) = trial.material_law();
    let mut fitted = SingleMassDrop::at_engagement(2.60, rope, softening);
    let mut archived = SingleMassDrop::at_engagement(
        2.60,
        PowerLawRope::new(k, p),
        Retardation::new(kr0, tau, b).with_impact_softening(2.0 * w, kr1),
    );
    let dt = 0.0001;
    let mut switches = 0;
    for _ in 0..4500 {
        let before = fitted.sample();
        let crossing = fitted.step(dt);
        archived.step(dt);
        let actual = fitted.sample();
        let expected = archived.sample();
        assert!((actual.tension_n - expected.tension_n).abs() < 1e-6);
        assert!((actual.height_m - expected.height_m).abs() < 1e-10);
        if let Some(offset) = crossing {
            assert!(before.tension_n < 2.0 * w && actual.tension_n >= 2.0 * w);
            // The rig advances along a linear strain ramp, and the retarded
            // stiffness changes inside this step. At a 2W crossing the initial
            // branch's backward-Euler equation gives z* = (τ z0 + h 2W/Kr0)/(τ+h).
            let z0 = before.strain - (before.tension_n / k).powf(1.0 / p);
            let z_star = (tau * z0 + offset * 2.0 * w / kr0) / (tau + offset);
            let strain_star = before.strain + (actual.strain - before.strain) * offset / dt;
            let force_at_switch = k * (strain_star - z_star).powf(p);
            assert!((force_at_switch - 2.0 * w).abs() < 1e-8);
            switches += 1;
        }
    }
    assert_eq!(switches, 1);
}

#[test]
fn trial_rejects_invalid_search_inputs_or_unrepresentable_coefficients() {
    let ratings = SingleRopeRatings::from_catalogue(8.10, 33.24, 6.70).unwrap();
    for (share, time) in [(0.0, 1.0), (0.5, 0.0), (0.5, f64::NAN), (0.5, f64::MAX)] {
        assert!(ratings.trial_material(&OTHER_THREE, share, time).is_none());
    }
    // A strain increment too small to distinguish the two floating-point
    // stiffnesses must not reach the core's strict softening constructor.
    let tiny = SingleRopeRatings::from_catalogue(8.10, 1e-25, 6.70).unwrap();
    assert!(tiny.trial_material(&OTHER_THREE, 0.5, 2.0).is_none());
    let invalid = CalibrationDefaults {
        shortening_slope: f64::NAN,
        ..OTHER_THREE
    };
    assert!(ratings.trial_material(&invalid, 0.5, 2.0).is_none());
}
