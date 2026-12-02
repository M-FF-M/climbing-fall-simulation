use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG, SingleMassDrop};
use fall_core::power_law::{PowerLawRope, Retardation};

fn test_rig(length_m: f64) -> SingleMassDrop {
    let rope = PowerLawRope::new(30_000.0, 1.0);
    let branches = Retardation::new(40_000.0, 1.0, 2.0)
        .with_impact_softening(2.0 * MASS_KG * GRAVITY_M_S2, 6_000.0);
    SingleMassDrop::at_engagement(length_m, rope, branches)
}

#[test]
fn engagement_geometry_has_the_right_height_and_free_fall_speed() {
    for (length, height, fall) in [(2.6, -2.3, 4.6), (2.5, -2.2, 4.5)] {
        let mut rig = test_rig(length);
        assert_eq!(rig.step(0.0), None);
        let s = rig.sample();
        assert_eq!((s.time_s, s.strain, s.tension_n), (0.0, 0.0, 0.0));
        assert!((s.height_m - height).abs() < 1e-14);
        assert!((s.velocity_m_s + (2.0 * GRAVITY_M_S2 * fall).sqrt()).abs() < 1e-14);
    }
}

#[test]
fn the_force_at_each_sample_drives_the_next_step_through_the_first_catch() {
    let mut rig = test_rig(2.6);
    let dt_s = 0.0001;
    let mut crossings = 0;
    let mut reversed = false;
    for _ in 0..3000 {
        let old = rig.sample();
        if let Some(t) = rig.step(dt_s) {
            assert!((0.0..=dt_s).contains(&t));
            crossings += 1;
        }
        let new = rig.sample();
        // Check the CSV's upward convention against Newton's law. The first
        // acceleration is pure gravity. Once tension exceeds weight it is upward.
        let acceleration = old.tension_n / MASS_KG - GRAVITY_M_S2;
        assert!((new.velocity_m_s - (old.velocity_m_s + acceleration * dt_s)).abs() < 1e-13);
        assert!((new.height_m - (old.height_m + new.velocity_m_s * dt_s)).abs() < 1e-13);
        assert!((new.strain - (-2.3 - new.height_m) / 2.6).abs() < 1e-14);
        reversed |= old.velocity_m_s < 0.0 && new.velocity_m_s >= 0.0;
    }
    assert!(reversed);
    assert_eq!(crossings, 1);
    assert!((rig.sample().time_s - 0.3).abs() < 1e-12);
}
