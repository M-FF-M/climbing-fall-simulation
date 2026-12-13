//! A force-controlled tensile machine for the archived static gauge schedule.
//! The Python host supplies the material, specimen length, gravity and load
//! knots from the reference run. No jaw inertia or rope weight enters this test.
use fall_core::sls::{SlsState, StandardLinearSolid};
use std::io::{self, BufWriter, Write};

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    let mut fields = input.split_whitespace();
    let mut number = || {
        fields
            .next()
            .expect("missing fixture value")
            .parse::<f64>()
            .unwrap()
    };
    let (compliance, fraction, tau_s) = (number(), number(), number());
    let (length_m, gravity, step_s) = (number(), number(), number());
    let mut schedule = Vec::new();
    while let Some(step) = fields.next() {
        let kg = fields
            .next()
            .expect("missing load in kg")
            .parse::<f64>()
            .unwrap();
        schedule.push((step.parse::<usize>().unwrap(), kg));
    }
    assert!(schedule.len() >= 2 && schedule[0] == (0, 0.0));

    let material = StandardLinearSolid::from_compliance(compliance, fraction, tau_s);
    let mut state = SlsState::equilibrated(0.0);
    let mut strain = 0.0;
    let mut out = BufWriter::new(io::stdout().lock());
    writeln!(out, "step,applied_kg,jaw_distance_m,tension_N")?;
    writeln!(out, "0,0,{length_m},0")?;
    for pair in schedule.windows(2) {
        let [(start, kg0), (end, kg1)] = [pair[0], pair[1]];
        assert!(end > start);
        for step in start + 1..=end {
            let kg = kg0 + (kg1 - kg0) * (step - start) as f64 / (end - start) as f64;
            // Advance memory at the preceding jaw position, in the same
            // order as the JS machine. Then impose the new force F = mg.
            material.relax(&mut state, strain, step_s);
            // T = (strain - (1-p) z) / C. Inverting it at known z gives
            // the jaw position; the core independently evaluates its load.
            strain = compliance * kg * gravity + (1.0 - fraction) * state.dashpot_strain();
            let jaw_m = length_m * (1.0 + strain);
            let tension_n = material.axial_force_n(strain, &state);
            writeln!(out, "{step},{kg},{jaw_m},{tension_n}")?;
        }
    }
    out.flush()
}
