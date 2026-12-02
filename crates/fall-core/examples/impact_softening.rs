//! Prescribe a ramp and hold on one piece of IFT rope 2. Report both the fitted
//! material and a control piece which keeps the initial stiffness throughout.

mod common;
use fall_core::power_law::PowerLawState;

fn main() {
    let (rope, control, material) = common::drop_two_material();
    println!("step_ms,time_s,strain,retarded_strain,force_n,control_n,crossing_s");
    for step_ms in [20_u32, 10, 5, 1] {
        let mut state = PowerLawState::from_retarded_strain(0.0);
        let mut control_state = state;
        let mut previous = 0.0;
        let mut crossing_s = f64::NAN;
        let dt_s = f64::from(step_ms) / 1000.0;
        for ms in (0..=1000).step_by(step_ms as usize) {
            let time_s = f64::from(ms) / 1000.0;
            let strain = 0.5 * time_s.min(0.4);
            if ms > 0 {
                if let Some(offset) = material.advance(&rope, &mut state, previous, strain, dt_s) {
                    assert!(crossing_s.is_nan());
                    crossing_s = time_s - dt_s + offset;
                }
                rope.advance(
                    &mut control_state,
                    &control,
                    strain,
                    (strain - previous) / dt_s,
                    dt_s,
                );
            }
            if ms % 20 == 0 {
                println!(
                    "{step_ms},{time_s},{strain},{},{},{},{crossing_s}",
                    state.retarded_strain(),
                    rope.tension_n(strain, &state),
                    rope.tension_n(strain, &control_state)
                );
            }
            previous = strain;
        }
    }
}
