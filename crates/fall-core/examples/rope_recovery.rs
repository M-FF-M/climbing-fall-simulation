//! Emit the material-only comparison on page 6 of the handbook.
//! Times are integer milliseconds so the coarse and fine runs sample exactly
//! the same prescribed lengths at the hold, release and recovery boundaries.

mod common;
use fall_core::power_law::PowerLawState;

fn prescribed_strain(time_ms: u32) -> (f64, f64) {
    // The sample is taken at the right end of the step. The signed rate
    // applies over the interval ending there (also at the end of the ramp).
    match time_ms {
        0..=1000 => (0.20, 0.0),
        1001..=1300 => {
            let rate = (0.012 - 0.20) / 0.30;
            (0.20 + rate * f64::from(time_ms - 1000) / 1000.0, rate)
        }
        _ => (0.012, 0.0),
    }
}

fn main() {
    // Drop 2, conditioned rebound fit in measurements/drop_fit/rating-fits.csv.
    // Keep its initial Kᵣ throughout this experiment to isolate retardation.
    let (rope, retardation, _) = common::drop_two_material();
    println!("step_ms,time_s,strain,rate_per_s,retarded_strain,force_n");
    for step_ms in [10, 1] {
        let mut state = PowerLawState::from_retarded_strain(0.0);
        for ms in (0..=5000).step_by(step_ms) {
            let (strain, rate) = prescribed_strain(ms);
            if ms > 0 {
                rope.advance(
                    &mut state,
                    &retardation,
                    strain,
                    rate,
                    step_ms as f64 / 1000.0,
                );
            }
            if ms % 50 == 0 {
                println!(
                    "{},{},{},{},{},{}",
                    step_ms,
                    f64::from(ms) / 1000.0,
                    strain,
                    rate,
                    state.retarded_strain(),
                    rope.tension_n(strain, &state)
                );
            }
        }
    }
}
