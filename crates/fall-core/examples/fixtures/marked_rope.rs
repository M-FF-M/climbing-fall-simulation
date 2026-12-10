//! A brief overload on the outgoing span marks material that came from the
//! incoming span. Later pulls stay below threshold and carry the mark back and forth.
use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::vec3::Vec3;
use fall_core::world::{GuidePassage, PointState, RopeId, World};

pub const INCOMING_DENSITY: f64 = 0.06;
pub const OUTGOING_DENSITY: f64 = 0.09;
pub const PULSE_END_S: f64 = 0.010;

pub fn run(steps_per_ms: u32, mut sample: impl FnMut(f64, &World, [RopeId; 2], GuidePassage)) {
    let mut world = World::new();
    let x = Vec3::new(1.0, 0.0, 0.0);
    let y = Vec3::new(0.0, 1.0, 0.0);
    let a = world.add_fixed(-x).centre();
    let guide = world.add_fixed(Vec3::ZERO).centre();
    let b = world.add_fixed(y * 1.07).centre();
    let spans = [
        ([a, guide], INCOMING_DENSITY),
        ([guide, b], OUTGOING_DENSITY),
    ]
    .map(|(ends, rho)| {
        let spring = PowerLawRope::new(1_000.0, 1.0);
        let recovery = Retardation::new(3_000.0, 0.10, 0.0).with_impact_softening(200.0, 1_500.0);
        world
            .add_straight_rope(ends, 1.0, rho, 1, (spring, recovery))
            .unwrap()
    });
    let path = world.add_rope_path(&spans).unwrap();
    let dt = 0.001 / f64::from(steps_per_ms);
    for i in 0..=49 * steps_per_ms {
        let t = f64::from(i) * dt;
        if i > 0 {
            // Piecewise linear support displacements in m. The 1 ms ramp up
            // to 1.36 m deliberately crosses the 200 N softening threshold.
            let lengths = [
                (0.0, 1.0, 1.07),
                (0.009, 1.0, 1.07),
                (PULSE_END_S, 1.0, 1.36),
                (0.011, 1.11, 1.0),
                (0.033, 1.11, 1.0),
                (0.034, 1.0, 1.11),
                (0.060, 1.0, 1.11),
            ];
            let pair = lengths.windows(2).find(|p| t <= p[1].0 + 1e-14).unwrap();
            let (start, l0, r0) = pair[0];
            let (end, l1, r1) = pair[1];
            let alpha = (t - start) / (end - start);
            world
                .step(dt, Vec3::ZERO, |force| {
                    force.prescribe_support(
                        a,
                        PointState {
                            position_m: -x * (l0 + alpha * (l1 - l0)),
                            velocity_m_s: -x * ((l1 - l0) / (end - start)),
                        },
                    )?;
                    force.prescribe_support(
                        b,
                        PointState {
                            position_m: y * (r0 + alpha * (r1 - r0)),
                            velocity_m_s: y * ((r1 - r0) / (end - start)),
                        },
                    )
                })
                .unwrap();
        }
        let passage = world.rope_path(path).unwrap().passage(0).unwrap();
        sample(t, &world, spans, passage);
    }
}
