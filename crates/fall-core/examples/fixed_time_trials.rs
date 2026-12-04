//! Replay the exact-static fit and the three fixed-time fits with pooled defaults.

use fall_core::ratings::{CalibrationDefaults, RatingFit, SingleRopeRatings};

fn row(stage: &str, fit: RatingFit) {
    let t = fit.trial;
    let p = t.prediction;
    println!(
        "{stage},{:?},{},{},{},{},{},{},{}",
        fit.stop,
        fit.evaluations,
        t.recovery_time_s,
        t.share,
        100.0 * t.trial_static_elongation,
        p.impact_force_n / 1000.0,
        100.0 * p.dynamic_elongation,
        100.0 * p.static_elongation,
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<f64> = std::env::args()
        .skip(1)
        .map(|s| s.parse())
        .collect::<Result<_, _>>()?;
    let [peak_kn, dynamic_pct, static_pct, cap_s] = args[..] else {
        return Err("usage: fixed_time_trials peak_kN dynamic_pct static_pct cap_s".into());
    };
    let target = SingleRopeRatings::from_catalogue(peak_kn, dynamic_pct, static_pct)
        .map_err(|e| format!("invalid rating {e:?}"))?;
    let defaults = CalibrationDefaults::IFT_TWO_CATCH_V1;
    let exact = target
        .fit_exact_static(&defaults, 20, 270)
        .ok_or("no exact-static trial")?;
    let share = exact.trial.share;
    println!("stage,stop,evaluations,tau_s,share,trial_static_pct,peak_kN,dynamic_pct,static_pct");
    row("exact static", exact);
    for fit in target.fixed_time_trials(&defaults, share, cap_s, 20, 270) {
        row("fixed time", fit.ok_or("no finite fixed-time trial")?);
    }
    Ok(())
}
