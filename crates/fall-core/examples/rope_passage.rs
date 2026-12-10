//! Frictionless two-span fixture for docs/physics/plots/rope_passage.py.
//! Exchange a small sinusoidal length between the two stretched strands.

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{PointState, World};

fn main() {
    let k: f64 = 800.0; // N per unit strain, exactly elastic SLS
    let density = 0.064; // kg/m
    let omega = (2.0 * k / density).sqrt() / 2.0; // half the linear natural frequency
    let period = std::f64::consts::TAU / omega;
    println!(
        "steps,time_s,paid_m,speed_m_s,left_rest_m,right_rest_m,left_mass_kg,right_mass_kg,left_N,right_N"
    );
    for steps in [200, 400, 800] {
        let mut world = World::new();
        let x = Vec3::new(1.0, 0.0, 0.0);
        let y = Vec3::new(0.0, 1.0, 0.0);
        let a = world.add_fixed(-x * 1.125).centre();
        let g = world.add_fixed(Vec3::ZERO).centre();
        let b = world.add_fixed(y * 1.125).centre();
        let spans = [[a, g], [g, b]].map(|ends| {
            let law = StandardLinearSolid::from_compliance(1.0 / k, 1.0, 0.05);
            world.add_straight_rope(ends, 1.0, density, 1, law).unwrap()
        });
        let path = world.add_rope_path(&spans).unwrap();
        let h = period / f64::from(steps);
        for i in 0..=steps {
            let t = f64::from(i) * h;
            if i > 0 {
                let offset = 1.125 * 0.005 * (omega * t).sin();
                let speed = 1.125 * 0.005 * omega * (omega * t).cos();
                world
                    .step(h, Vec3::ZERO, |f| {
                        f.prescribe_support(
                            a,
                            PointState {
                                position_m: -x * (1.125 - offset),
                                velocity_m_s: x * speed,
                            },
                        )?;
                        f.prescribe_support(
                            b,
                            PointState {
                                position_m: y * (1.125 + offset),
                                velocity_m_s: y * speed,
                            },
                        )
                    })
                    .unwrap();
            }
            let pass = world.rope_path(path).unwrap().passage(0).unwrap();
            let [l, r] = spans.map(|id| world.segment_sample(id, 0).unwrap());
            println!(
                "{steps},{t:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15}",
                pass.paid_through_m,
                pass.speed_m_s,
                l.rest_length_m,
                r.rest_length_m,
                l.mass_kg,
                r.mass_kg,
                l.tension_n,
                r.tension_n
            );
        }
    }
}
