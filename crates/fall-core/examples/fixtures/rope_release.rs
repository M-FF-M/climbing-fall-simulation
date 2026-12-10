//! A controlled arrival at a right-angle draw. The 125 mm tail starts at
//! 87.5% of its unloaded length. The other span starts at 112.5%.
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{Attachment, RopeEndKind, RopeId, RopePathId, World};

pub const H: f64 = 1.0 / 32.0;
pub const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
pub const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

pub struct Fixture {
    pub world: World,
    pub path: RopePathId,
    pub spans: [RopeId; 2], // short tail, receiving span, independent of route order
    pub at: [Attachment; 3],
}

pub fn rig(reverse: bool, fixed_tip: bool, moving_draw: bool, pieces: usize) -> Fixture {
    with_terminal(reverse, fixed_tip, moving_draw, pieces, RopeEndKind::Bare)
}

pub fn with_terminal(
    reverse: bool,
    fixed_tip: bool,
    moving_draw: bool,
    pieces: usize,
    tip_kind: RopeEndKind,
) -> Fixture {
    let mut world = World::new();
    let p = -X * (0.125 * 0.875);
    let tip = if fixed_tip {
        world.add_fixed(p)
    } else {
        world.add_moving(0.03, p, X * 7.0)
    }
    .centre();
    let draw = if moving_draw {
        world.add_moving(2.0, Vec3::ZERO, Vec3::ZERO)
    } else {
        world.add_fixed(Vec3::ZERO)
    }
    .centre();
    let outer = world.add_fixed(Y * (0.875 * 1.125)).centre();
    let spans =
        [([tip, draw], 0.125, pieces), ([draw, outer], 0.875, 1)].map(|(mut ends, rest, n)| {
            if reverse {
                ends.reverse();
            }
            world
                .add_straight_rope(
                    ends,
                    rest,
                    0.125,
                    n,
                    StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05),
                )
                .unwrap()
        });
    let mut route = spans;
    let mut ends = [tip_kind, RopeEndKind::Tied];
    if reverse {
        route.reverse();
        ends.reverse();
    }
    let path = world.add_rope_path_with_ends(&route, ends).unwrap();
    Fixture {
        world,
        path,
        spans,
        at: [tip, draw, outer],
    }
}
