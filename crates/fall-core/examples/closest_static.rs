//! Print the retained 5 s fit and the selected fit for a single catalogue triple.

use fall_core::ratings::{CalibrationDefaults, RatingCorrection, SingleRopeRatings};

fn row(stage: &str, widened: bool, t: RatingCorrection) {
    let p = t.prediction;
    println!(
        "{stage},{widened},{},{},{},{},{},{}",
        t.recovery_time_s,
        t.share,
        100.0 * t.trial_static_elongation,
        p.impact_force_n / 1000.0,
        100.0 * p.dynamic_elongation,
        100.0 * p.static_elongation
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [peak, dynamic, gauge, substeps] = args.as_slice() else {
        return Err("usage: closest_static peak_kN dynamic_pct static_pct substeps_per_ms".into());
    };
    let target = SingleRopeRatings::from_catalogue(peak.parse()?, dynamic.parse()?, gauge.parse()?)
        .map_err(|e| format!("{e:?}"))?;
    let fit = target
        .closest_static_fit(
            &CalibrationDefaults::IFT_TWO_CATCH_V1,
            substeps.parse()?,
            270,
        )
        .ok_or("no dynamic match found")?;
    println!("stage,widened,tau_s,share,trial_static_pct,peak_kN,dynamic_pct,static_pct");
    if let Some(t) = fit.within_five_seconds {
        row("5 s", false, t);
    }
    row("selected", fit.widened, fit.selected);
    Ok(())
}
