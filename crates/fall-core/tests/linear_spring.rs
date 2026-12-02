use fall_core::{motion::PointMass1D, spring::LinearSpring};
use std::f64::consts::TAU;

#[test]
fn slack_and_taut_tension_and_energy() {
    let spring = LinearSpring::new(2.0, 8000.0);
    for length in [0.0, 1.5, 2.0] {
        assert_eq!(spring.tension_n(length), 0.0);
        assert_eq!(spring.stored_energy_j(length), 0.0);
    }

    // At 0.125 m extension the area under the force curve is
    // half the final 1000 N tension times the extension, or 62.5 J.
    assert_eq!(spring.tension_n(2.125), 1000.0);
    assert_eq!(spring.stored_energy_j(2.125), 62.5);
}

const MASS_KG: f64 = 80.0;
const STIFFNESS_N_PER_M: f64 = 8000.0;

fn hanging_period_s(dt_s: f64) -> f64 {
    // Distance below the fixed anchor is positive. Gravity increases this
    // distance and the spring pulls back towards the anchor.
    let weight_n = MASS_KG * 9.807;
    let rest_length_m = 2.0;
    let equilibrium_m = rest_length_m + weight_n / STIFFNESS_N_PER_M;
    let spring = LinearSpring::new(rest_length_m, STIFFNESS_N_PER_M);
    let mut body = PointMass1D {
        mass_kg: MASS_KG,
        position_m: equilibrium_m + 0.04,
        velocity_m_s: 0.0,
    };

    let mut first_crossing = None;
    for step in 0..(2.0 / dt_s).ceil() as u32 {
        let before = body.position_m;
        let tension = spring.tension_n(before);
        assert!(tension > 0.0, "the analytic period requires a taut spring");
        body.step(weight_n - tension, dt_s);

        // Interpolate two successive upward crossings of equilibrium so that
        // rounding each crossing to a whole step cannot mask the period error.
        if before > equilibrium_m && body.position_m <= equilibrium_m {
            let fraction = (before - equilibrium_m) / (before - body.position_m);
            let crossing = (f64::from(step) + fraction) * dt_s;
            if let Some(first) = first_crossing {
                return crossing - first;
            }
            first_crossing = Some(crossing);
        }
    }
    panic!("expected two upward crossings within two seconds");
}

#[test]
fn taut_oscillation_agrees_with_the_analytic_period() {
    let exact = TAU * (MASS_KG / STIFFNESS_N_PER_M).sqrt();
    let coarse = hanging_period_s(0.01);
    let fine = hanging_period_s(0.001);
    println!("period (s): 10 ms step {coarse:.9}, 1 ms step {fine:.9}, exact {exact:.9}");
    assert!((coarse - exact).abs() < 0.0003);
    assert!((fine - exact).abs() < 0.000003);
    assert!((fine - exact).abs() < (coarse - exact).abs());
}
