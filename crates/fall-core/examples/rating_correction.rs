//! Replay one correction, or the exact-static fit at the budgets after --budgets.

use fall_core::ratings::{CalibrationDefaults, PredictedRatings, SingleRopeRatings};

fn print_trial(stage: &str, share: f64, tau: f64, p: PredictedRatings) {
    println!(
        "{stage},{share},{tau},{},{},{}",
        p.impact_force_n / 1000.0,
        100.0 * p.dynamic_elongation,
        100.0 * p.static_elongation
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let raw: Vec<_> = std::env::args().skip(1).collect();
    let split = raw
        .iter()
        .position(|s| s == "--budgets")
        .unwrap_or(raw.len());
    let args: Vec<f64> = raw[..split]
        .iter()
        .map(|s| s.parse())
        .collect::<Result<_, _>>()?;
    let [
        peak_kn,
        dynamic_pct,
        static_pct,
        exponent,
        set_fraction,
        recovery_time_seed_s,
        shortening_slope,
        shortening_intercept_s,
    ] = args[..]
    else {
        return Err(
            "usage: rating_correction P_kN d_pct s_pct p rho median_s b_slope b_intercept_s".into(),
        );
    };
    let target = SingleRopeRatings::from_catalogue(peak_kn, dynamic_pct, static_pct)
        .map_err(|e| format!("invalid catalogue rating {e:?}"))?;
    let defaults = CalibrationDefaults {
        version: "supplied",
        exponent,
        set_fraction,
        recovery_time_seed_s,
        shortening_slope,
        shortening_intercept_s,
    };
    if split < raw.len() {
        let budgets = &raw[split + 1..];
        if budgets.is_empty() {
            return Err("--budgets requires one or more evaluation limits".into());
        }
        println!("budget,evaluations,starts,stop,share,tau_s,peak_kN,dynamic_pct,static_pct");
        for value in budgets {
            let budget = value.parse()?;
            let fit = target
                .fit_exact_static(&defaults, 20, budget)
                .ok_or("no finite trial")?;
            let t = fit.trial;
            println!(
                "{budget},{},{},{:?},{},{},{},{},{}",
                fit.evaluations,
                fit.starts_tried,
                fit.stop,
                t.share,
                t.recovery_time_s,
                t.prediction.impact_force_n / 1000.0,
                100.0 * t.prediction.dynamic_elongation,
                100.0 * t.prediction.static_elongation
            );
        }
        return Ok(());
    }
    let seed = target.quarter_sine_seed(&defaults).ok_or("no seed")?;
    let material = target
        .trial_material(&defaults, seed.share, seed.recovery_time_s)
        .ok_or("invalid seed material")?;
    let before = material
        .predict_ratings(20)
        .ok_or("unbracketed first catch")?;
    let after = target
        .correct_once(&defaults, seed.share, seed.recovery_time_s, 20)
        .ok_or("invalid starting point")?;
    println!("stage,share,tau_s,peak_kN,dynamic_pct,static_pct");
    print_trial("seed", seed.share, seed.recovery_time_s, before);
    print_trial(
        "corrected",
        after.share,
        after.recovery_time_s,
        after.prediction,
    );
    Ok(())
}
