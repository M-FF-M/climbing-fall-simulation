//! A single short span between a fixed rope end and a moving, slung draw.
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    Attachment, GuideFriction, GuideMesh, PointState, RopeId, RopeMaterial, RopePathId, SlingId,
    World,
};
use std::f64::consts::FRAC_PI_2;

pub const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

pub struct Rig {
    pub world: World,
    pub path: RopePathId,
    pub draw: Attachment,
    pub sling: SlingId,
    pub short: RopeId,
}

pub fn rig(mode: GuideMesh) -> Rig {
    rig_with_rigidity(mode, 0.0)
}

pub fn rig_with_rigidity(mode: GuideMesh, rigidity_n_m2: f64) -> Rig {
    let mut world = World::new();
    let r = 0.0665;
    let q = 0.0625;
    let tip = world.add_fixed(-X * (0.875 * r)).centre();
    let draw = world.add_moving(0.125, Vec3::ZERO, Vec3::ZERO).centre();
    let outer = world.add_fixed(Y * (1.125 * (1.0 - r))).centre();
    let bolt = world.add_fixed(X * 0.2).centre();
    let sling = world.add_static_sling([draw, bolt], 0.2).unwrap();
    let spans = [([tip, draw], r), ([draw, outer], 1.0 - r)].map(|(ends, rest)| {
        let law = StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05);
        let material = RopeMaterial::from(law).with_bending_rigidity(rigidity_n_m2);
        world
            .add_straight_rope(ends, rest, 0.125, 1, material)
            .unwrap()
    });
    let path = world.add_rope_path(&spans).unwrap();
    world.set_guide_contact_length(path, None).unwrap(); // Isolate the Phase D short-piece guard.
    world.set_guide_mesh(path, GuideMesh::Fixed).unwrap();
    let friction = GuideFriction::new(2.0_f64.ln() / FRAC_PI_2, 1.25_f64.ln() / FRAC_PI_2).unwrap();
    world.set_guide_friction(path, 0, friction).unwrap();
    // Cancel the initial draw load while the two fixed supports put the ends
    // in position. The controlled pulse pays out q metres at 4 m/s.
    world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    let hold = -world.body(draw.body_id()).unwrap().applied_force_n;
    world
        .step(1.0 / 64.0, Vec3::ZERO, |f| {
            f.add_force(draw, hold)?;
            for (at, position_m) in [
                (tip, -X * ((r - q) * 1.30)),
                (outer, Y * ((1.0 - r + q) * 1.08)),
            ] {
                f.prescribe_support(
                    at,
                    PointState {
                        position_m,
                        velocity_m_s: Vec3::ZERO,
                    },
                )?;
            }
            Ok(())
        })
        .unwrap();
    // Brake the prepared feed before it consumes the 4 mm tail. Static
    // friction can subsequently hold the two strands at unequal tensions.
    world
        .set_guide_friction(path, 0, GuideFriction::new(2.5, 2.4).unwrap())
        .unwrap();
    world.set_guide_mesh(path, mode).unwrap();
    Rig {
        world,
        path,
        draw,
        sling,
        short: spans[0],
    }
}
