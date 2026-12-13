//! Two single-piece spans turning through 90° at a moving eye. The explicit
//! world supplies independent trajectories for local implicit forecasts.
use fall_core::power_law::{ImpactSoftening, PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    BodyId, GuideFriction, GuideMesh, PathEnd, RopeEndKind, RopeMaterial, RopePathId,
    SegmentDamping, World,
};

pub const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
pub const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

pub fn linear() -> RopeMaterial {
    StandardLinearSolid::from_compliance(0.001, 1.0, 0.1).into()
}

pub fn power_law() -> RopeMaterial {
    coefficients().into()
}

pub fn coefficients() -> (PowerLawRope, ImpactSoftening) {
    let spring = PowerLawRope::new(17_300.0, 1.25);
    let recovery = Retardation::new(32_900.0, 1.04, 1.06).with_impact_softening(1570.0, 3500.0);
    (spring, recovery)
}

pub struct Rig {
    pub world: World,
    pub path: RopePathId,
    pub tip: BodyId,
    pub eye: BodyId,
    pub end: PathEnd,
    pub side: usize,
}

pub fn rig(
    length: f64,
    stretch: [f64; 2],
    eye_speed: Vec3,
    material: RopeMaterial,
    reverse: bool,
) -> Rig {
    rig_with_tip(length, stretch, eye_speed, material, reverse, false)
}

pub fn rig_with_tip(
    length: f64,
    stretch: [f64; 2],
    eye_speed: Vec3,
    material: RopeMaterial,
    reverse: bool,
    fixed_tip: bool,
) -> Rig {
    rig_with_end(
        length,
        stretch,
        eye_speed,
        material,
        reverse,
        fixed_tip,
        RopeEndKind::Tied,
    )
}

pub fn rig_with_end(
    length: f64,
    stretch: [f64; 2],
    eye_speed: Vec3,
    material: RopeMaterial,
    reverse: bool,
    fixed_tip: bool,
    kind: RopeEndKind,
) -> Rig {
    let mut world = World::new();
    let start = -X * (length * stretch[0]);
    let tip = if fixed_tip {
        world.add_fixed(start)
    } else {
        world.add_moving(0.8, start, Vec3::ZERO)
    };
    let eye = world.add_moving(0.04, Vec3::ZERO, eye_speed);
    let far = world.add_fixed(Y * (0.12 * stretch[1]));
    let spans = [
        (
            tip,
            eye,
            length,
            material.clone().with_damping(SegmentDamping::JS_BASELINE),
        ),
        (eye, far, 0.12, material),
    ]
    .map(|(a, b, r, law)| {
        let pair = if reverse {
            [b.centre(), a.centre()]
        } else {
            [a.centre(), b.centre()]
        };
        world.add_straight_rope(pair, r, 0.062, 1, law).unwrap()
    });
    let mut ends = [RopeEndKind::Tied; 2];
    ends[usize::from(reverse)] = kind;
    let path = world
        .add_rope_path_with_ends(&if reverse { [spans[1], spans[0]] } else { spans }, ends)
        .unwrap();
    world.set_guide_mesh(path, GuideMesh::Fixed).unwrap();
    world.set_guide_contact_length(path, None).unwrap(); // Phase D local-kick reference.
    world
        .set_guide_friction(path, 0, GuideFriction::new(0.1, 0.08).unwrap())
        .unwrap();
    Rig {
        world,
        path,
        tip,
        eye,
        end: if reverse {
            PathEnd::Finish
        } else {
            PathEnd::Start
        },
        side: usize::from(reverse),
    }
}

impl Rig {
    pub fn other_accel(&self) -> Vec3 {
        let inner = self.world.guide_sample(self.path, 0).unwrap().strands[1 - self.side];
        inner.force_on_guide_n / self.world.body(self.eye).unwrap().mass_kg.unwrap()
    }

    pub fn feed(&self) -> f64 {
        let u = self
            .world
            .rope_path(self.path)
            .unwrap()
            .passage(0)
            .unwrap()
            .speed_m_s;
        if self.side == 0 { u } else { -u }
    }
}

/// Forecast one window from each accepted reference state. Accumulate the
/// tip impulse directly from fine-step forces, independently of the kick.
pub fn windows(
    inner_stretch: f64,
    window: f64,
    fine_steps: usize,
    count: usize,
    mut record: impl FnMut([f64; 7]),
) {
    let mut r = rig(
        0.04,
        [1.02, inner_stretch],
        Vec3::new(0.01, 0.04, 0.12),
        power_law(),
        false,
    );
    let dt = window / fine_steps as f64;
    for i in 0..count {
        let kick = r
            .world
            .predict_terminal_kick(r.path, r.end, window, r.other_accel())
            .unwrap();
        assert_eq!(kick.duration_s, window);
        let mut reference = Vec3::ZERO;
        for _ in 0..fine_steps {
            let strand = r.world.guide_sample(r.path, 0).unwrap().strands[0];
            reference = reference - strand.force_on_guide_n * dt;
            r.world.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
        }
        record([
            (i + 1) as f64 * window,
            kick.outward_speed_m_s,
            r.feed(),
            kick.impulse_on_tip_n_s.x / window,
            reference.x / window,
            (kick.impulse_on_tip_n_s - reference)
                .length_and_direction()
                .0,
            kick.damping_loss_j,
        ]);
    }
}
