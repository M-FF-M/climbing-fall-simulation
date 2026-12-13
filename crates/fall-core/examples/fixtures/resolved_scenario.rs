//! Construct a native world from the resolved scenario adapter.
//! The persistent, versioned JSON is documented in `scenarios/README.md`.
use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG};
use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    Attachment, GuideFriction, GuideMesh, Plane, PlaneId, PointState, RopeEndKind, RopeMaterial,
    RopePathId, RopePieceInput, SegmentDamping, SlingId, World,
};
use std::str::SplitWhitespace;

struct Input<'a>(SplitWhitespace<'a>);

impl<'a> Input<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().expect("truncated scenario stream")
    }
    fn count(&mut self) -> usize {
        self.token().parse().expect("expected an unsigned count")
    }
    fn value(&mut self) -> f64 {
        self.token().parse().expect("expected a physical quantity")
    }
    fn vector(&mut self) -> Vec3 {
        Vec3::new(self.value(), self.value(), self.value())
    }
    fn state(&mut self) -> PointState {
        PointState {
            position_m: self.vector(),
            velocity_m_s: self.vector(),
        }
    }
}

/// Clock used by both comparison hosts, in physical seconds.
pub struct RunSettings {
    pub step_s: f64,
    pub duration_s: f64,
    pub capture_interval_s: f64,
    pub force_average_s: f64,
}

pub struct ResolvedFall<'a> {
    pub world: World,
    pub path: RopePathId,
    pub slings: Vec<Option<SlingId>>,
    pub planes: Vec<PlaneId>,
    pub gravity: Vec3,
    pub attachments: Vec<(&'a str, Attachment)>,
    pub run: RunSettings,
}

/// Read K, p, initial and softened recovery stiffnesses, tau, b and threshold
/// from the fit record. The three stiffnesses are in N, both times in s and
/// the threshold in 80 kg test weights. Start every piece fully recovered.
pub fn fitted_material([k, p, initial, softened, tau, b, weights]: [f64; 7]) -> RopeMaterial {
    let threshold = weights * (1000.0 * ((MASS_KG / 1000.0) * GRAVITY_M_S2));
    let recovery = Retardation::new(initial, tau, b).with_impact_softening(threshold, softened);
    RopeMaterial::from((PowerLawRope::new(k, p), recovery))
}

/// Load a scene at release. The caller chooses whether and how far to advance it.
pub fn read(input: &str) -> ResolvedFall<'_> {
    let mut data = Input(input.split_whitespace());
    let version = match data.token() {
        "fall-scenario-v1" => 1,
        "fall-scenario-v2" => 2,
        "fall-scenario-v3" => 3,
        other => panic!("unsupported scenario {other}"),
    };
    let run = RunSettings {
        step_s: data.value(),
        duration_s: data.value(),
        capture_interval_s: data.value(),
        force_average_s: data.value(),
    };
    let gravity = data.vector();
    let mut world = World::new();
    let mut planes = Vec::new();
    for _ in 0..data.count() {
        let n = data.vector();
        let offset = data.value();
        planes.push(world.add_plane(Plane::new(n * offset, n).unwrap()));
    }
    // The historical stream starts with SLS compliance in inverse newtons.
    // A material comparison replaces just the axial law and its initial memory.
    let material = match data.token() {
        "fitted-power-law" => fitted_material(std::array::from_fn(|_| data.value())),
        compliance => RopeMaterial::from(StandardLinearSolid::from_compliance(
            compliance
                .parse()
                .expect("expected SLS compliance or fitted-power-law"),
            data.value(),
            data.value(),
        )),
    };
    let material = material
        .with_damping(SegmentDamping::new(data.value(), data.value()))
        .with_bending_rigidity(data.value());
    let nominal_m = data.value();
    let mesh = match data.token() {
        "adaptive" => GuideMesh::Adaptive,
        "fixed" => GuideMesh::Fixed,
        other => panic!("unsupported mesh policy {other}"),
    };
    let contact_m = match data.token() {
        "free" => None,
        v => Some(v.parse().expect("expected a bearing length in metres")),
    };

    // Only named bodies are created separately. An eye appears just once in
    // the world and becomes the common attachment of two consecutive spans.
    let mut attachments = Vec::new();
    for _ in 0..data.count() {
        let name = data.token();
        let motion = data.token();
        let mass = data.value();
        let state = data.state();
        let id = match motion {
            "fixed" => world.add_fixed(state.position_m),
            "moving" => world.add_moving(mass, state.position_m, state.velocity_m_s),
            _ => panic!("unsupported body motion {motion}"),
        };
        assert!(world.name_attachment(name, id.centre()));
        attachments.push((name, id.centre()));
    }
    let mut spans = Vec::new();
    for pair in attachments.windows(2) {
        let count = data.count();
        let interior: Vec<_> = (1..count).map(|_| data.state()).collect();
        let pieces: Vec<_> = (0..count)
            .map(|_| RopePieceInput {
                rest_length_m: data.value(),
                end_mass_kg: [data.value(), data.value()],
            })
            .collect();
        let ends = [pair[0].1, pair[1].1];
        spans.push(
            world
                .add_resolved_rope(ends, nominal_m, &interior, &pieces, material.clone())
                .expect("invalid resolved rope span"),
        );
    }
    let mut ends = [RopeEndKind::Tied; 2];
    if version >= 3 {
        for end in &mut ends {
            *end = match data.token() {
                "tied" => RopeEndKind::Tied,
                "bare" => RopeEndKind::Bare,
                other => panic!("unknown rope end {other}"),
            };
        }
    }
    let path = world.add_rope_path_with_ends(&spans, ends).unwrap();
    world.set_guide_mesh(path, mesh).unwrap();
    world.set_guide_contact_length(path, contact_m).unwrap();
    let mut slings = Vec::new();
    for (i, &(_, eye)) in attachments[1..attachments.len() - 1].iter().enumerate() {
        let friction = GuideFriction::new(data.value(), data.value()).unwrap();
        world.set_guide_friction(path, i, friction).unwrap();
        let mount = if version >= 2 { data.token() } else { "bare" };
        slings.push(match mount {
            "bare" => None,
            "sling" => {
                let position = data.vector();
                let length = data.value();
                let chord = (world.attachment_state(eye).unwrap().position_m - position)
                    .length_and_direction()
                    .0;
                // Subtracting the archived endpoints can round an initially
                // taut 0.2 m chord a fraction of a picometre above its limit.
                assert!(chord <= length + 1e-13);
                let bolt = world.add_fixed(position).centre();
                Some(
                    world
                        .add_static_sling([bolt, eye], length.max(chord))
                        .unwrap(),
                )
            }
            other => panic!("unknown guide mount {other}"),
        });
    }
    assert!(
        data.0.next().is_none(),
        "unexpected data after the last guide"
    );
    ResolvedFall {
        world,
        path,
        slings,
        planes,
        gravity,
        attachments,
        run,
    }
}
