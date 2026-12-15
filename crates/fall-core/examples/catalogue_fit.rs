//! Fit a catalogue rope, replay the returned coefficients, and print one CSV record.

use fall_core::ratings::{CalibrationDefaults, SingleRopeRatings, fit_single_rope};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "catalogue_fit peak_kN dynamic_pct static_pct [--v1 | --synthetic | --synthetic-v1 | (--defaults | --policy) p rho tau_seed_s b_slope b_intercept_s substeps_per_ms]";
    let [peak, dynamic, gauge, options @ ..] = args.as_slice() else {
        return Err(usage.into());
    };
    let (peak, dynamic, gauge) = (peak.parse()?, dynamic.parse()?, gauge.parse()?);
    // The usual three-argument call uses the deployed calibration. For validation
    // the host supplies training-only defaults and may refine the integration step.
    let (fit, substeps) = match options {
        [] => (fit_single_rope(peak, dynamic, gauge)?, 20),
        [flag] if matches!(flag.as_str(), "--v1" | "--synthetic" | "--synthetic-v1") => {
            let target = if flag == "--v1" {
                SingleRopeRatings::from_catalogue(peak, dynamic, gauge)
            } else {
                SingleRopeRatings::from_synthetic(peak, dynamic, gauge)
            }
            .map_err(|e| format!("invalid rating {e:?}"))?;
            let fit = if flag == "--synthetic" {
                target.fit()?
            } else {
                target.fit_v1()?
            };
            (fit, 20)
        }
        [flag, p, rho, seed, slope, intercept, steps]
            if flag == "--defaults" || flag == "--policy" =>
        {
            let defaults = CalibrationDefaults {
                version: "supplied",
                exponent: p.parse()?,
                set_fraction: rho.parse()?,
                recovery_time_seed_s: seed.parse()?,
                shortening_slope: slope.parse()?,
                shortening_intercept_s: intercept.parse()?,
            };
            let target = SingleRopeRatings::from_catalogue(peak, dynamic, gauge)
                .map_err(|e| format!("invalid catalogue rating {e:?}"))?;
            let steps = steps.parse()?;
            // Same calibration and grid for both comparisons. Only the
            // eligibility of additional exponents changes.
            let fit = if flag == "--policy" {
                target.fit_with_exponents(&defaults, steps, 270, 4)?
            } else {
                target.fit_with_defaults(&defaults, steps, 270)?
            };
            (fit, steps)
        }
        _ => return Err(usage.into()),
    };
    let m = &fit.material;
    let p = m
        .predict_ratings(substeps)
        .ok_or("returned material could not be replayed")?;
    let reported = fit.prediction;
    assert_eq!(p.impact_force_n, reported.impact_force_n);
    assert_eq!(p.dynamic_elongation, reported.dynamic_elongation);
    assert_eq!(p.static_elongation, reported.static_elongation);
    let r = fit.residuals;
    println!(
        "status,version,outside_ift,peak_kN,dynamic_pct,static_pct,force_error_kN,dynamic_error_pp,static_error_pp,p,K_N,Kr0_N,Kr1_N,tau_s,b_s"
    );
    println!(
        "{:?},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        fit.status,
        fit.calibration_version,
        fit.outside_ift_rating_ranges,
        p.impact_force_n / 1000.0,
        100.0 * p.dynamic_elongation,
        100.0 * p.static_elongation,
        r.impact_force_n / 1000.0,
        100.0 * r.dynamic_elongation,
        100.0 * r.static_elongation,
        m.exponent,
        m.initial.force_scale_n,
        m.initial.retarded_stiffness_n,
        m.softened_stiffness_n,
        m.recovery_time_s,
        m.shortening_factor_s
    );
    Ok(())
}
