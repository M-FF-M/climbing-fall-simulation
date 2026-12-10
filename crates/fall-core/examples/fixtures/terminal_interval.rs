//! Prepare a depleted, positive-length span using one ordinary guide transfer.
//! All subsequent data come from full world steps, independently per time grid.
use super::terminal_kick::{Rig, Y, power_law, rig_with_end};
use fall_core::vec3::Vec3;
use fall_core::world::{GuideFriction, GuideMesh, PointState, RopeEndKind, RopeId};

pub const REST: f64 = 0.00032;
pub const OUTER: f64 = 0.04;
pub const DENSITY: f64 = 0.062;

pub fn spans(r: &Rig) -> [RopeId; 2] {
    let path = r.world.rope_path(r.path).unwrap().spans();
    [path[r.side], path[1 - r.side]]
}

pub fn depleted(reverse: bool, inner_stretch: f64) -> Rig {
    depleted_with_tip(reverse, inner_stretch, false)
}

pub fn depleted_with_tip(reverse: bool, inner_stretch: f64, fixed_tip: bool) -> Rig {
    depleted_with_end(reverse, inner_stretch, fixed_tip, RopeEndKind::Tied)
}

pub fn depleted_with_end(
    reverse: bool,
    inner_stretch: f64,
    fixed_tip: bool,
    kind: RopeEndKind,
) -> Rig {
    let mut r = rig_with_end(
        OUTER,
        [1.035 * REST / OUTER, 1.0001],
        Vec3::ZERO,
        power_law(),
        reverse,
        fixed_tip,
        kind,
    );
    r.world
        .set_guide_friction(r.path, 0, GuideFriction::default())
        .unwrap();
    let [tail, inner] = spans(&r);
    let far = r.world.rope(inner).unwrap().nodes()[1 - r.side];
    let sample = r.world.guide_sample(r.path, 0).unwrap();
    let [a, b] = [sample.strands[r.side], sample.strands[1 - r.side]];
    let mass = 0.5 * (OUTER + 0.12) * DENSITY;
    let paid = OUTER - REST;
    // The frictionless explicit guide starts at rest: q = h² ΔT/(m λ).
    let h = (paid * mass * a.stretch_ratio.midpoint(b.stretch_ratio) / (b.tension_n - a.tension_n))
        .sqrt();
    r.world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    let hold = [r.tip, r.eye].map(|id| -r.world.body(id).unwrap().applied_force_n);
    r.world
        .step(h, Vec3::ZERO, |f| {
            f.add_force(r.tip.centre(), hold[0])?;
            f.add_force(r.eye.centre(), hold[1])?;
            f.prescribe_support(
                far,
                PointState {
                    position_m: Y * ((0.12 + paid) * inner_stretch),
                    velocity_m_s: Vec3::ZERO,
                },
            )
        })
        .unwrap();
    assert!((r.world.segment_sample(tail, 0).unwrap().rest_length_m - REST).abs() < 1e-14);
    r.world
        .set_guide_friction(r.path, 0, GuideFriction::new(0.1, 0.08).unwrap())
        .unwrap();
    r.world.set_guide_mesh(r.path, GuideMesh::Adaptive).unwrap();
    r
}

/// Sum the retarded extension of all marked parcels in metres.
pub fn internal_extension(r: &Rig) -> f64 {
    spans(r)
        .into_iter()
        .flat_map(|id| r.world.rope(id).unwrap().material_sections(0).unwrap())
        .map(|s| s.rest_length_m * s.history().retarded_strain())
        .sum()
}

/// Sample feed, terminal rest length, tip velocity and material memory every 4 µs.
pub fn trace(inner_stretch: f64, mesh: GuideMesh, steps_per_sample: usize) -> Vec<[f64; 5]> {
    let mut r = depleted(false, inner_stretch);
    r.world.set_guide_mesh(r.path, mesh).unwrap();
    let dt = 4e-6 / steps_per_sample as f64;
    let tail = spans(&r)[0];
    let mut rows = vec![[
        0.0,
        r.feed(),
        r.world.segment_sample(tail, 0).unwrap().rest_length_m,
        r.world.body(r.tip).unwrap().centre.velocity_m_s.x,
        internal_extension(&r),
    ]];
    for i in 1..=10 {
        for _ in 0..steps_per_sample {
            r.world.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
        }
        rows.push([
            i as f64 * 4e-6,
            r.feed(),
            r.world.segment_sample(tail, 0).unwrap().rest_length_m,
            r.world.body(r.tip).unwrap().centre.velocity_m_s.x,
            internal_extension(&r),
        ]);
    }
    rows
}
