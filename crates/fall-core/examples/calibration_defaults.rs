//! Print the compiled catalogue defaults for comparison with the report estimator.

use fall_core::ratings::CalibrationDefaults;

fn main() {
    let d = CalibrationDefaults::IFT_TWO_CATCH_V1;
    println!("version,power,tau_seed,set_fraction,b_slope,b_intercept");
    println!(
        "{},{},{},{},{},{}",
        d.version,
        d.exponent,
        d.recovery_time_seed_s,
        d.set_fraction,
        d.shortening_slope,
        d.shortening_intercept_s
    );
}
