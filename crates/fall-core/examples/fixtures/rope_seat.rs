//! A 30 g stopper at a right-angle draw. After seating, stretch the 1 m
//! surviving strand to 1.25 m for a known constant initial pull of 32 N.
#[path = "rope_release.rs"]
#[allow(dead_code)] // the bare-release driver uses the other fixture entry point
mod approach;
pub use approach::{Fixture, H, X, Y};
use fall_core::vec3::Vec3;
use fall_core::world::{PointState, RopeEndKind};

pub fn loaded(reverse: bool, kind: RopeEndKind, pieces: usize) -> Fixture {
    let mut setup = approach::with_terminal(reverse, false, false, pieces, kind);
    let [tip, _, outer] = setup.at;
    setup
        .world
        .step(H, Vec3::ZERO, |f| f.add_force(tip, X * 16.0))
        .unwrap();
    setup
        .world
        .step(0.001, Vec3::ZERO, |f| {
            f.prescribe_support(
                outer,
                PointState {
                    position_m: Y * 1.25,
                    velocity_m_s: Vec3::ZERO,
                },
            )
        })
        .unwrap();
    setup
}
