//! A prescribed pull through a right-angle guide for the physics handbook.
//! CSV rows contain accepted world samples with unaveraged strand tensions.

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{GuideFriction, PointState, World};

fn main() {
    let steps: u32 = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(5000);
    let h = 0.5 / f64::from(steps);
    let x = Vec3::new(1.0, 0.0, 0.0);
    let y = Vec3::new(0.0, 1.0, 0.0);
    let mut world = World::new();
    let [a, g, b] = [-x * 1.125, Vec3::ZERO, y * 1.125].map(|p| world.add_fixed(p).centre());
    let spans = [[a, g], [g, b]].map(|ends| {
        let material = StandardLinearSolid::from_compliance(1.0 / 800.0, 1.0, 0.05);
        world
            .add_straight_rope(ends, 1.0, 0.064, 1, material)
            .unwrap()
    });
    let path = world.add_rope_path(&spans).unwrap();
    let friction = GuideFriction::new(0.25, 0.16).unwrap();
    world.set_guide_friction(path, 0, friction).unwrap();
    println!("time_s,in_N,out_N,paid_m,speed_m_s,heat_J");
    for i in 0..=steps {
        let t = f64::from(i) * h;
        if i > 0 {
            let omega = std::f64::consts::TAU / 0.4;
            let phase = omega * t.min(0.4);
            let offset = 0.045 * phase.sin().powi(3);
            let rate = if t < 0.4 {
                0.135 * omega * phase.sin().powi(2) * phase.cos()
            } else {
                0.0
            };
            world
                .step(h, Vec3::ZERO, |f| {
                    for (at, p, v) in [
                        (a, -x * (1.125 - offset), x * rate),
                        (b, y * (1.125 + offset), y * rate),
                    ] {
                        f.prescribe_support(
                            at,
                            PointState {
                                position_m: p,
                                velocity_m_s: v,
                            },
                        )?;
                    }
                    Ok(())
                })
                .unwrap();
        }
        let [left, right] = world.guide_sample(path, 0).unwrap().strands;
        let flow = world.rope_path(path).unwrap().passage(0).unwrap();
        println!(
            "{t:.12},{:.12},{:.12},{:.15},{:.15},{:.15}",
            left.tension_n,
            right.tension_n,
            flow.paid_through_m,
            flow.speed_m_s,
            flow.friction_loss_j
        );
    }
}
