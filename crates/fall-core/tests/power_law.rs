use fall_core::power_law::{PowerLawRope, PowerLawState};

#[test]
fn tension_begins_when_total_strain_exceeds_retarded_strain() {
    let rope = PowerLawRope::new(16_000.0, 1.25);
    let state = PowerLawState::from_retarded_strain(0.125);
    for strain in [-0.125, 0.0, 0.0625, 0.125] {
        assert_eq!(rope.tension_n(strain, &state), 0.0);
    }
    // At 3/16 total strain the elastic strain is 1/16. Raising it to
    // the power 5/4 gives 1/32, so the rope carries 500 N.
    assert!((rope.tension_n(0.1875, &state) - 500.0).abs() < 1e-10);
}

#[test]
fn different_piece_lengths_reproduce_the_python_drop_material() {
    // Drop 2, conditioned rebound fit in measurements/drop_fit/rating-fits.csv.
    // Its k is in kN/m^p for a 2.60 m span. The reference tensions below come
    // from models.py::state_rate at x = 0.52 m, with z = 0 or 0.13 m.
    let k = 8.4089845;
    let p = 1.25;
    let rope = PowerLawRope::new(1000.0 * k * 2.60_f64.powf(p), p);
    let recovered = PowerLawState::from_retarded_strain(0.0);
    let stretched = PowerLawState::from_retarded_strain(0.05);

    for (rest_length_m, length_m) in [(2.0, 2.4), (5.0, 6.0)] {
        let strain = (length_m - rest_length_m) / rest_length_m;
        assert!((rope.tension_n(strain, &recovered) - 3713.194782155).abs() < 1e-8);
        assert!((rope.tension_n(strain, &stretched) - 2591.637830300).abs() < 1e-8);
    }
}
