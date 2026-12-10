//! Two straight, taut spans. The fixtures trade length slowly enough that
//! a uniform 10% stretch and 80 N pull are useful quasistatic references.
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{PointState, RopeId, World};

pub const CELL_M: f64 = 0.25;
#[path = "pull_reversal.rs"]
mod drive;
pub use drive::PERIOD;
const K: f64 = 800.0;

struct Mesh {
    rest: Vec<f64>,
    distance: Vec<f64>,
    guide_pull: f64,
}

impl Mesh {
    // Measure reference and geometric coordinates outwards from the guide.
    fn sample(w: &World, id: RopeId, incoming: bool) -> Self {
        let nodes = w.rope(id).unwrap().nodes();
        let count = nodes.len() - 1;
        let mut rest = vec![0.0];
        let mut distance = vec![0.0];
        for k in 0..count {
            let i = if incoming { count - 1 - k } else { k };
            let cell = w.segment_sample(id, i).unwrap();
            rest.push(rest[k] + cell.rest_length_m);
            let position = |j| w.attachment_state(nodes[j]).unwrap().position_m;
            distance.push(distance[k] + (position(i + 1) - position(i)).length_and_direction().0);
        }
        let end = if incoming { count - 1 } else { 0 };
        Self {
            rest,
            distance,
            guide_pull: w.segment_sample(id, end).unwrap().tension_n,
        }
    }

    fn remap_jump(&self, new_terminal: f64) -> f64 {
        let i = self.rest.partition_point(|s| *s < new_terminal) - 1;
        let t = (new_terminal - self.rest[i]) / (self.rest[i + 1] - self.rest[i]);
        let length = self.distance[i] + t * (self.distance[i + 1] - self.distance[i]);
        (K * (length / new_terminal - 1.0)).max(0.0) - self.guide_pull
    }
}

pub struct Sample {
    pub time: f64,
    pub paid: f64,
    pub right_mark: f64,
    pub total_mass: f64,
    pub total_rest: f64,
    pub pulls: [f64; 2],
    pub remaps: usize,
    pub jump: f64,
}

pub fn run(steps: usize, zero_end_shares: bool, mut record: impl FnMut(Sample)) {
    let mut world = World::new();
    let x = Vec3::new(1.0, 0.0, 0.0);
    let y = Vec3::new(0.0, 1.0, 0.0);
    let a = world.add_fixed(-x * 2.2).centre();
    let g = world.add_fixed(Vec3::ZERO).centre();
    let b = world.add_fixed(y * 2.2).centre();
    let spans = [[a, g], [g, b]].map(|ends| {
        let law = StandardLinearSolid::from_compliance(1.0 / K, 1.0, 0.05);
        if zero_end_shares {
            // The archived tabletop convention assigns each fixture's half
            // element to its nearest moving neighbour.
            let [p, q] = ends.map(|a| world.attachment_state(a).unwrap().position_m);
            let points: Vec<_> = (1..8)
                .map(|i| {
                    let position_m = p + (q - p) * (f64::from(i) / 8.0);
                    let share = if i == 1 || i == 7 { 1.5 } else { 1.0 };
                    (
                        PointState {
                            position_m,
                            velocity_m_s: Vec3::ZERO,
                        },
                        0.064 * CELL_M * share,
                    )
                })
                .collect();
            world
                .add_shaped_rope(ends.map(|a| (a, 0.0)), 2.0, &points, law)
                .unwrap()
        } else {
            world.add_straight_rope(ends, 2.0, 0.064, 8, law).unwrap()
        }
    });
    let path = world.add_rope_path(&spans).unwrap();
    // This reference isolates redistribution among the original nodes.
    world.set_guide_splitting(path, false).unwrap();
    let meshes = |world: &World| [0, 1].map(|i| Mesh::sample(world, spans[i], i == 0));
    let mut old_mesh = meshes(&world);
    let mut old_paid = 0.0;
    let h = PERIOD / steps as f64;
    for i in 0..=steps {
        let time = i as f64 * h;
        if i > 0 {
            world
                .step(h, Vec3::ZERO, |force| {
                    for (at, target) in [a, b].into_iter().zip(drive::support_targets(time)) {
                        force.prescribe_support(at, target)?;
                    }
                    Ok(())
                })
                .unwrap_or_else(|e| panic!("at step {i}, t={time}, q={old_paid}: {e:?}"));
        }
        let mesh = meshes(&world);
        let paid = world
            .rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m;
        let mut result = Sample {
            time,
            paid,
            right_mark: 0.0,
            total_mass: 0.0,
            total_rest: 0.0,
            pulls: [mesh[0].guide_pull, mesh[1].guide_pull],
            remaps: 0,
            jump: 0.0,
        };
        for side in 0..2 {
            // Undo this step's guide flux to find the mesh boundary immediately
            // after pure rezoning. Evaluate the spring there on the old polyline.
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let terminal = mesh[side].rest[1] - sign * (paid - old_paid);
            if (terminal - old_mesh[side].rest[1]).abs() > 1e-12 {
                result.remaps += 1;
                result.jump = result.jump.max(old_mesh[side].remap_jump(terminal).abs());
            }
            for j in 0..8 {
                let cell = world.segment_sample(spans[side], j).unwrap();
                result.total_rest += cell.rest_length_m;
                result.total_mass += cell.mass_kg;
                if side == 1 {
                    for s in world
                        .rope(spans[side])
                        .unwrap()
                        .material_sections(j)
                        .unwrap()
                    {
                        if s.origin == Some((spans[0], 7)) {
                            result.right_mark += s.rest_length_m;
                        }
                    }
                }
            }
        }
        old_mesh = mesh;
        old_paid = paid;
        record(result);
    }
}
