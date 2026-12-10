//! Prepare a known material feed for the handbook and the endpoint tests.
use std::f64::consts::FRAC_PI_2;

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{GuideFriction, PointState, RopeEndKind, RopeId, RopePathId, World};

/// Two single-element spans with 1 m total unloaded length and 125 g total
/// mass. A 15.625 ms initial pull sets u = 4 m/s and transfers 62.5 mm.
/// Prescribe the end distances for the next pair of stretches at that instant.
pub fn after_pulse(
    initial_left_m: f64,
    next_stretch: [f64; 2],
) -> (World, RopePathId, [RopeId; 2]) {
    with_tip(initial_left_m, next_stretch, RopeEndKind::Bare)
}

pub fn with_tip(
    initial_left_m: f64,
    next_stretch: [f64; 2],
    tip: RopeEndKind,
) -> (World, RopePathId, [RopeId; 2]) {
    let mut w = World::new();
    let x = Vec3::new(1.0, 0.0, 0.0);
    let y = Vec3::new(0.0, 1.0, 0.0);
    let rest = [initial_left_m, 1.0 - initial_left_m];
    let [a, g, b] = [-x * (0.875 * rest[0]), Vec3::ZERO, y * (1.125 * rest[1])]
        .map(|p| w.add_fixed(p).centre());
    let spans = [([a, g], rest[0]), ([g, b], rest[1])].map(|(ends, r)| {
        let law = StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05);
        w.add_straight_rope(ends, r, 0.125, 1, law).unwrap()
    });
    let path = w
        .add_rope_path_with_ends(&spans, [tip, RopeEndKind::Blocked])
        .unwrap();
    // The analytic arrival times use the sliding mass of these two whole spans.
    w.set_guide_splitting(path, false).unwrap();
    let friction = GuideFriction::new(2.0_f64.ln() / FRAC_PI_2, 1.25_f64.ln() / FRAC_PI_2).unwrap();
    w.set_guide_friction(path, 0, friction).unwrap();
    let q = 0.0625;
    w.step(1.0 / 64.0, Vec3::ZERO, |f| {
        for (at, p) in [
            (a, -x * ((rest[0] - q) * next_stretch[0])),
            (b, y * ((rest[1] + q) * next_stretch[1])),
        ] {
            f.prescribe_support(
                at,
                PointState {
                    position_m: p,
                    velocity_m_s: Vec3::ZERO,
                },
            )?;
        }
        Ok(())
    })
    .unwrap();
    (w, path, spans)
}
