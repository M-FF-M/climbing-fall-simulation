//! Report ratings at two substeps for a material supplied in strain-form SI units.

use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG};
use fall_core::ratings::{StaticCoefficients, TrialMaterial};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let values: Vec<f64> = std::env::args()
        .skip(1)
        .map(|s| s.parse())
        .collect::<Result<_, _>>()?;
    let [k, p, initial, softened, tau, b] = values[..] else {
        return Err("usage: rating_prediction K_N p Kr_initial_N Kr_soft_N tau_s b_s".into());
    };
    if !values.iter().all(|v| v.is_finite())
        || !(k > 0.0 && p > 0.0 && initial > softened && softened > 0.0 && tau > 0.0 && b >= 0.0)
    {
        return Err("expected positive finite stiffnesses, p and tau, and nonnegative b".into());
    }
    let weight_n = MASS_KG * GRAVITY_M_S2;
    let trial = TrialMaterial {
        initial: StaticCoefficients {
            force_scale_n: k,
            retarded_stiffness_n: initial,
            instant_strain_80kg: (weight_n / k).powf(1.0 / p),
            retarded_strain_80kg: weight_n / initial,
        },
        exponent: p,
        softened_stiffness_n: softened,
        recovery_time_s: tau,
        shortening_factor_s: b,
    };
    println!("step_us,peak_N,dynamic_pct,static_pct,hanging_depth_m,first_bottom_depth_m");
    for substeps in [10, 20] {
        let r = trial
            .predict_ratings(substeps)
            .ok_or("unbracketed first arrest")?;
        println!(
            "{},{},{},{},{},{}",
            1000 / substeps,
            r.impact_force_n,
            100.0 * r.dynamic_elongation,
            100.0 * r.static_elongation,
            r.hanging_depth_m,
            r.first_bottom_depth_m
        );
    }
    Ok(())
}
