//! A fixed support stretches only the short end of a one-metre piece.
//! Register the frictionless eye after loading to isolate the mesh change.
use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::vec3::Vec3;
use fall_core::world::{
    Attachment, GuideMesh, PointState, RopeId, RopeMaterial, RopePathId, World,
};

pub const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
pub const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

pub fn loaded(fraction: f64, mode: GuideMesh) -> (World, RopeId, Attachment, RopePathId) {
    let mut w = World::new();
    let [a, eye, b] = [Vec3::ZERO, X, X + Y].map(|x| w.add_fixed(x).centre());
    let material = RopeMaterial::with_compression(
        PowerLawRope::new(1000.0, 1.25),
        Retardation::new(3000.0, 0.1, 0.0).with_impact_softening(80.0, 1500.0),
        600.0,
    )
    .with_bending_rigidity(0.0);
    let id = w
        .add_straight_rope([a, eye], 1.0, 1.0, 1, material.clone())
        .unwrap();
    let mid = w.split_rope_piece(id, 0, fraction).unwrap().node;
    // At release the short piece has 25% strain, the long one is fresh.
    // A transverse component gives the forced merge a measurable contour loss.
    let offset = Y * (0.75 * fraction); // chord length = hypot(1, 0.75) R = 1.25 R
    w.step(0.001, Vec3::ZERO, |f| {
        f.prescribe_support(
            a,
            PointState {
                position_m: offset,
                velocity_m_s: Vec3::ZERO,
            },
        )
    })
    .unwrap();
    let other = w
        .add_straight_rope([eye, b], 1.0, 1.0, 1, material)
        .unwrap();
    let path = w.add_rope_path(&[id, other]).unwrap();
    w.set_guide_mesh(path, mode).unwrap();
    (w, id, mid.centre(), path)
}
