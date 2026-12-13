//! Read the public resolved JSON directly. Named route nodes share a single
//! body on both incident spans, just as in the comparison harness. The core
//! owns the mesh and initializes each piece's history for its material law.
mod material;
use fall_core::vec3::Vec3;
use fall_core::world::*;
use material::Material;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
pub struct Scenario {
    format: String,
    pub version: u32,
    pub id: String,
    pub run: Run,
    pub gravity_m_s2: [f64; 3],
    pub planes: Vec<BoundaryInput>,
    /// Since version 5, an independent tether to the moving start harness.
    belayer_sling: Option<Mount>,
    bodies: Vec<BodyInput>,
    pub rope: RopeInput,
}
#[derive(Deserialize)]
pub struct Run {
    pub step_s: f64,
    pub duration_s: f64,
    pub capture_interval_s: f64,
    pub force_average_s: f64,
    /// Optional pre-release duration in physical seconds, independent of FPS.
    #[serde(default)]
    pub settle_s: f64,
}
#[derive(Deserialize)]
pub struct BoundaryInput {
    pub id: String,
    pub normal: [f64; 3],
    pub offset_m: f64,
}
#[derive(Deserialize)]
struct BodyInput {
    id: String,
    motion: String,
    bare_mass_kg: f64,
    position_m: [f64; 3],
    velocity_m_s: [f64; 3],
}
#[derive(Deserialize)]
pub struct RopeInput {
    material: Material,
    pub ends: [End; 2],
    guides: Vec<Guide>,
    mesh: Mesh,
    // Explicit null selects a freely turning guide in the archived schema.
    #[serde(deserialize_with = "Option::deserialize")]
    guide_contact_length_m: Option<f64>,
    pub rest_length_m: f64,
    density_kg_m: f64,
    slack_m: f64,
}
#[derive(Deserialize)]
pub struct End {
    pub body: String,
    pub kind: String,
}
#[derive(Deserialize)]
struct Guide {
    body: String,
    initial_speed_m_s: f64,
    static_mu: f64,
    kinetic_mu: f64,
    sling: Option<Mount>,
}
#[derive(Deserialize)]
struct Mount {
    bolt_position_m: [f64; 3],
    length_m: f64,
}

impl Mount {
    /// End A is always the fixed bolt. End B is an existing point, so the
    /// sling and rope act on the same mass and share its contact constraints.
    fn attach(&self, world: &mut World, at: Attachment) -> Result<SlingId, String> {
        let p = vector(self.bolt_position_m);
        let chord = (world.attachment_state(at).unwrap().position_m - p)
            .length_and_direction()
            .0;
        if world.body(at.body_id()).unwrap().mass_kg.is_none()
            || self.length_m <= 0.0
            || chord > self.length_m + 1e-13
        {
            return Err("sling needs a moving endpoint and enough length to reach it".into());
        }
        let bolt = world.add_fixed(p).centre();
        world
            .add_static_sling([bolt, at], self.length_m.max(chord))
            .ok_or_else(|| {
                "invalid sling geometry, check both attachments against the wall and floor".into()
            })
    }
}
#[derive(Deserialize)]
struct Mesh {
    policy: String,
    nominal_piece_m: f64,
    nodes: Vec<Node>,
    pieces: Vec<Piece>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Node {
    Named {
        body: String,
    },
    Internal {
        position_m: [f64; 3],
        velocity_m_s: [f64; 3],
    },
}
#[derive(Deserialize)]
struct Piece {
    rest_length_m: f64,
    end_mass_kg: [f64; 2],
}

pub struct Rig {
    pub world: World,
    pub path: RopePathId,
    pub gravity: Vec3,
    pub route: Vec<(String, Attachment)>,
    pub slings: Vec<Option<SlingId>>,
    pub belayer_sling: Option<SlingId>,
    pub planes: Vec<PlaneId>,
}

impl Rig {
    /// Route index and sling ID, in display order. The start harness has
    /// index zero. It never acquires an extra guide in the rope path.
    pub fn mounts(&self) -> impl Iterator<Item = (usize, SlingId)> + '_ {
        self.slings
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.map(|id| (i + 1, id)))
            .chain(self.belayer_sling.map(|id| (0, id)))
    }
}

pub fn vector([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}
pub fn xyz(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
}

impl Scenario {
    pub fn build(&self) -> Result<Rig, String> {
        if self.format != "fall-scenario" || !(1..=6).contains(&self.version) {
            return Err("expected fall-scenario version 1 through 6".into());
        }
        if self.id.is_empty() {
            return Err("missing scenario ID".into());
        }
        let r = &self.rope;
        // A bare tip can leave its guide during preparation. Such a run
        // must keep its original event clock from the first instant.
        if self.run.settle_s != 0.0 && (self.version < 6 || r.ends.iter().any(|e| e.kind != "tied"))
        {
            return Err("settling requires version 6 and two tied rope ends".into());
        }
        let law = r.material.build(self.version)?;
        let mut world = World::new();
        let mut planes = Vec::new();
        let mut plane_ids = HashSet::new();
        for plane in &self.planes {
            let n = vector(plane.normal);
            if !close(n.length_and_direction().0, 1.0) || !plane_ids.insert(&plane.id) {
                return Err("invalid plane normal or duplicate plane ID".into());
            }
            planes.push(world.add_plane(Plane::new(n * plane.offset_m, n).ok_or("invalid plane")?));
        }
        let mut kinds = [RopeEndKind::Tied; 2];
        for (i, end) in r.ends.iter().enumerate() {
            kinds[i] = match end.kind.as_str() {
                "tied" => RopeEndKind::Tied,
                "bare" if self.version >= 3 => RopeEndKind::Bare,
                _ => return Err("invalid end hardware for scenario version".into()),
            };
        }
        let names: Vec<_> = std::iter::once(&r.ends[0].body)
            .chain(r.guides.iter().map(|g| &g.body))
            .chain(std::iter::once(&r.ends[1].body))
            .collect();
        let mut bodies: HashMap<_, _> = self.bodies.iter().map(|b| (&b.id, b)).collect();
        if bodies.len() != names.len() || bodies.len() != self.bodies.len() {
            return Err("route and body IDs disagree".into());
        }
        let mut route = Vec::new();
        let mut tip_mass = 0.0;
        for name in &names {
            let b = bodies
                .remove(name)
                .ok_or("missing or repeated body on route")?;
            if name.is_empty()
                || name.split_whitespace().next() != Some(name.as_str())
                || name.as_str() == "-"
            {
                return Err("invalid body ID".into());
            }
            let p = vector(b.position_m);
            let id = match b.motion.as_str() {
                "fixed" if b.bare_mass_kg == 0.0 && b.velocity_m_s == [0.0; 3] => {
                    world.add_fixed(p)
                }
                "moving" if b.bare_mass_kg > 0.0 => {
                    world.add_moving(b.bare_mass_kg, p, vector(b.velocity_m_s))
                }
                _ => return Err(format!("invalid mass or motion for {name}")),
            };
            if r.ends
                .iter()
                .any(|end| end.kind == "bare" && end.body == b.id)
            {
                tip_mass += b.bare_mass_kg;
            }
            world.name_attachment(name, id.centre());
            route.push((b.id.clone(), id.centre()));
        }
        let mesh = &r.mesh;
        if mesh.pieces.len() + 1 != mesh.nodes.len() || mesh.nominal_piece_m <= 0.0 {
            return Err("invalid rope mesh".into());
        }
        let mut spans = Vec::new();
        let mut interior = Vec::new();
        let mut first = 0;
        let mut named = 0;
        let mut previous = None;
        let mut contour = 0.0;
        let pieces: Vec<_> = mesh
            .pieces
            .iter()
            .map(|p| RopePieceInput {
                rest_length_m: p.rest_length_m,
                end_mass_kg: p.end_mass_kg,
            })
            .collect();
        if pieces
            .iter()
            .any(|p| p.end_mass_kg.iter().sum::<f64>() <= 0.0)
        {
            return Err("each rope piece must carry positive total mass".into());
        }
        for (i, node) in mesh.nodes.iter().enumerate() {
            let p = match node {
                Node::Named { body } => {
                    if names.get(named).copied() != Some(body) || (named == 0 && i != 0) {
                        return Err("invalid mesh attachment order".into());
                    }
                    let at = route[named].1;
                    if named > 0 {
                        spans.push(
                            world
                                .add_resolved_rope(
                                    [route[named - 1].1, at],
                                    mesh.nominal_piece_m,
                                    &interior,
                                    &pieces[first..i],
                                    law.clone(),
                                )
                                .ok_or("invalid resolved rope span")?,
                        );
                        interior.clear();
                    }
                    first = i;
                    named += 1;
                    world.attachment_state(at).unwrap().position_m
                }
                Node::Internal {
                    position_m,
                    velocity_m_s,
                } => {
                    let p = vector(*position_m);
                    interior.push(PointState {
                        position_m: p,
                        velocity_m_s: vector(*velocity_m_s),
                    });
                    p
                }
            };
            if let Some(last) = previous {
                contour += (p - last).length_and_direction().0;
            }
            previous = Some(p);
        }
        let rest: f64 = pieces.iter().map(|p| p.rest_length_m).sum();
        let mass: f64 = pieces.iter().flat_map(|p| p.end_mass_kg).sum();
        if named != names.len()
            || !interior.is_empty()
            || !close(rest, r.rest_length_m)
            || r.rest_length_m <= 0.0
            || r.density_kg_m <= 0.0
            || !close(mass + tip_mass, rest * r.density_kg_m)
            || !close(rest - contour, r.slack_m)
        {
            return Err("inconsistent rope route, rest length, density or slack".into());
        }
        let path = world
            .add_rope_path_with_ends(&spans, kinds)
            .ok_or("invalid rope path")?;
        let policy = match mesh.policy.as_str() {
            "adaptive" => GuideMesh::Adaptive,
            "fixed" => GuideMesh::Fixed,
            _ => return Err("unknown mesh policy".into()),
        };
        world
            .set_guide_mesh(path, policy)
            .ok_or("invalid mesh policy")?;
        world
            .set_guide_contact_length(path, r.guide_contact_length_m)
            .ok_or("invalid guide contact length")?;
        let mut slings = Vec::new();
        for (i, g) in r.guides.iter().enumerate() {
            if g.initial_speed_m_s != 0.0 {
                return Err("guide must start at rest".into());
            }
            let friction =
                GuideFriction::new(g.static_mu, g.kinetic_mu).ok_or("invalid guide friction")?;
            world
                .set_guide_friction(path, i, friction)
                .ok_or("invalid guide")?;
            if self.version < 2 && g.sling.is_some() {
                return Err("guide sling requires version 2".into());
            }
            slings.push(
                g.sling
                    .as_ref()
                    .map(|s| s.attach(&mut world, route[i + 1].1))
                    .transpose()?,
            );
        }
        let belayer_sling = if let Some(tether) = &self.belayer_sling {
            if self.version < 5 || r.ends[0].kind != "tied" {
                return Err("belayer sling requires version 5 and a tied rope start".into());
            }
            Some(tether.attach(&mut world, route[0].1)?)
        } else {
            None
        };
        Ok(Rig {
            world,
            path,
            route,
            slings,
            belayer_sling,
            planes,
            gravity: vector(self.gravity_m_s2),
        })
    }
}
