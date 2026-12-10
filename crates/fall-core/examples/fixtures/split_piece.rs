//! A single episode of guide feed creates a signed-SLS piece with two
//! distinguishable dashpot strains. Clone this accepted world to compare cuts.
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{RopeId, RopeMaterial, RopePathId, SegmentDamping, World};

pub fn mixed_piece(damping: SegmentDamping) -> (World, RopeId, RopePathId) {
    let mut world = World::new();
    let ends = [
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::ZERO,
        Vec3::new(0.0, 1.3, 0.0),
    ]
    .map(|x| world.add_fixed(x).centre());
    let law = || {
        RopeMaterial::from(StandardLinearSolid::from_compliance(0.001, 0.6, 1.0))
            .with_damping(damping)
    };
    let spans = [0, 1].map(|i| {
        world
            .add_straight_rope([ends[i], ends[i + 1]], 1.0, 1.0, 1, law())
            .unwrap()
    });
    let path = world.add_rope_path(&spans).unwrap();
    world.step(1.0 / 30.0, Vec3::ZERO, |_| Ok(())).unwrap();
    (world, spans[1], path)
}
