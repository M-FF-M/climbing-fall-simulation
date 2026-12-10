//! A 25 cm marked section has 35 mm of dashpot extension before release.
//! The long relaxation time isolates transport of history from its evolution.
#[path = "pull_reversal.rs"]
mod drive;

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{Attachment, GuideMesh, PointState, RopeId, RopePathId, World};

pub const PIECES: usize = 8;
pub const REST_M: f64 = 0.25;
pub const DENSITY_KG_M: f64 = 0.064;
pub const MARK_STRAIN: f64 = 0.14;
pub const TAU_S: f64 = 1.0e12;

/// Drive both supports around the stationary frictionless guide. The last
/// incoming piece is the marker. It retains its original material label
/// even while its sections occupy different spatial elements or spans.
pub fn run(
    steps: usize,
    automatic_splits: bool,
    observe: impl FnMut(f64, &World, [RopeId; 2], RopePathId),
) {
    let mode = if automatic_splits {
        GuideMesh::SplitOnly
    } else {
        GuideMesh::Fixed
    };
    run_cycles(steps, 1, mode, observe);
}

pub fn run_cycles(
    steps: usize,
    cycles: usize,
    mode: GuideMesh,
    mut observe: impl FnMut(f64, &World, [RopeId; 2], RopePathId),
) {
    assert!(steps > 0);
    let mut world = World::new();
    let initial = drive::support_targets(0.0);
    let [a, b] = initial.map(|state| world.add_fixed(state.position_m).centre());
    let guide = world.add_fixed(Vec3::ZERO).centre();
    let mass = REST_M * DENSITY_KG_M;
    let law = || StandardLinearSolid::from_compliance(0.001, 0.8, TAU_S);
    let mut interior = Vec::new();
    for i in 1..PIECES {
        let mut x = initial[0].position_m.x + i as f64 * REST_M * 1.1;
        // Move only the inner joint next to the eye. Its two adjoining
        // pieces equilibrate at 6% and 14%, while all others start at 10%.
        if i == PIECES - 1 {
            x = -REST_M * (1.0 + MARK_STRAIN);
        }
        interior.push((
            PointState {
                position_m: drive::X * x,
                velocity_m_s: Vec3::ZERO,
            },
            mass,
        ));
    }
    let left = world
        .add_shaped_rope(
            [(a, mass * 0.5), (guide, mass * 0.5)],
            2.0,
            &interior,
            law(),
        )
        .unwrap();
    let right = world
        .add_straight_rope([guide, b], 2.0, DENSITY_KG_M, PIECES, law())
        .unwrap();
    let spans = [left, right];
    let path = world.add_rope_path(&spans).unwrap();
    world.set_guide_mesh(path, mode).unwrap();
    let dt = drive::PERIOD / steps as f64;
    observe(0.0, &world, spans, path);
    for step in 1..=steps * cycles {
        let time = step as f64 * dt;
        advance(&mut world, [a, b], dt, time);
        observe(time, &world, spans, path);
    }
}

pub fn advance(world: &mut World, ends: [Attachment; 2], dt: f64, time: f64) {
    world
        .step(dt, Vec3::ZERO, |forces| {
            for (at, target) in ends.into_iter().zip(drive::support_targets(time)) {
                forces.prescribe_support(at, target)?;
            }
            Ok(())
        })
        .unwrap();
}

/// Total marker length and internal extension (m) in each strand. A
/// midpoint history alone misses small portions that have just crossed.
pub fn marker(world: &World, spans: [RopeId; 2]) -> [(f64, f64); 2] {
    spans.map(|id| {
        let rope = world.rope(id).unwrap();
        let mut length = 0.0;
        let mut extension = 0.0;
        for i in 0..rope.nodes().len() - 1 {
            for portion in rope.material_sections(i).unwrap() {
                if portion.origin == Some((spans[0], PIECES - 1)) {
                    length += portion.rest_length_m;
                    extension += portion.rest_length_m * portion.history().retarded_strain();
                }
            }
        }
        (length, extension)
    })
}
