//! Write instantaneous samples from the 80 kg reference rig as CSV.
//! Defaults reproduce the conditioned IFT drop 2 fit. Use --help for overrides.

mod common;

use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG, SingleMassDrop};
use fall_core::power_law::{PowerLawRope, Retardation};
use std::io::{self, BufWriter, Write};
use std::str::FromStr;

const USAGE: &str = "single_mass_drop [--step-us N] [--duration-ms N] [--sample-us N]
                 [--material K_N p Kr_initial_N Kr_soft_N tau_s b_s]
The default run uses IFT rope 2 with 100 µs steps over 450 ms from engagement.
The output interval defaults to one step and must be a positive multiple of it.
The initial and final states are always included. Supply all six coefficients together.
The force threshold is twice the test weight. Height and velocity are positive
upwards, with zero height at the rig orifice.";

fn number<T: FromStr>(args: &mut impl Iterator<Item = String>, name: &str) -> Result<T, String> {
    let raw = args.next().ok_or_else(|| format!("missing {name}"))?;
    raw.parse().map_err(|_| format!("invalid {name}: {raw}"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut rope, _, mut softening) = common::drop_two_material();
    let mut step_us = 100_u64;
    let mut sample_us = None;
    let mut duration_ms = 450_u64;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--step-us" => step_us = number(&mut args, "step in microseconds")?,
            "--sample-us" => {
                sample_us = Some(number(&mut args, "sample interval in microseconds")?)
            }
            "--duration-ms" => duration_ms = number(&mut args, "duration in milliseconds")?,
            "--material" => {
                let k: f64 = number(&mut args, "K_N")?;
                let p = number(&mut args, "p")?;
                let initial = number(&mut args, "Kr_initial_N")?;
                let softened = number(&mut args, "Kr_soft_N")?;
                let tau = number(&mut args, "tau_s")?;
                let b: f64 = number(&mut args, "b_s")?;
                if ![k, p, initial, softened, tau]
                    .iter()
                    .all(|v| v.is_finite() && *v > 0.0)
                    || softened >= initial
                    || !b.is_finite()
                    || b < 0.0
                {
                    return Err("expected positive finite K, p, Kr and tau, Kr_soft < Kr_initial, and finite b >= 0".into());
                }
                rope = PowerLawRope::new(k, p);
                softening = Retardation::new(initial, tau, b)
                    .with_impact_softening(2.0 * MASS_KG * GRAVITY_M_S2, softened);
            }
            _ => return Err(format!("unknown argument {flag}\n{USAGE}").into()),
        }
    }
    if step_us == 0 {
        return Err("--step-us must be positive".into());
    }
    let sample_us: u64 = sample_us.unwrap_or(step_us);
    if sample_us == 0 || !sample_us.is_multiple_of(step_us) {
        return Err("--sample-us must be a positive multiple of --step-us".into());
    }
    let end_us = duration_ms
        .checked_mul(1000)
        .ok_or("duration is too large")?;
    let mut rig = SingleMassDrop::at_engagement(common::LENGTH_M, rope, softening);
    let mut output = BufWriter::new(io::stdout().lock());
    writeln!(output, "time_s,height_m,velocity_m_s,strain,tension_n")?;
    let mut elapsed_us = 0_u64;
    loop {
        if elapsed_us.is_multiple_of(sample_us) || elapsed_us == end_us {
            let s = rig.sample();
            writeln!(
                output,
                "{:.9},{:.12},{:.12},{:.12},{:.9}",
                s.time_s, s.height_m, s.velocity_m_s, s.strain, s.tension_n
            )?;
        }
        if elapsed_us == end_us {
            break;
        }
        let h_us = step_us.min(end_us - elapsed_us);
        rig.step(h_us as f64 * 1e-6);
        elapsed_us += h_us;
    }
    output.flush()?;
    Ok(())
}
