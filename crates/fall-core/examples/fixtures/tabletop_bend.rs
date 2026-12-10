//! At full jaw travel, refine a chord next to the sharpest bend. Compare
//! the two freely evolving centrelines during the remaining stationary hold.
use fall_core::vec3::Vec3;
use fall_core::world::{Attachment, RopeId, World};
use std::io::{BufWriter, Result, Write};

fn shape(w: &World, rope: RopeId) -> Vec<Vec3> {
    w.rope(rope)
        .unwrap()
        .nodes()
        .iter()
        .map(|&at| w.attachment_state(at).unwrap().position_m)
        .collect()
}

fn geometry(p: &[Vec3]) -> (f64, usize, f64) {
    let edges: Vec<_> = p
        .windows(2)
        .map(|p| (p[1] - p[0]).length_and_direction())
        .collect();
    let (joint, turn) = edges
        .windows(2)
        .enumerate()
        .map(|(i, e)| {
            let [a, b] = [e[0].1.unwrap(), e[1].1.unwrap()];
            (
                i + 1,
                a.cross(b)
                    .length_and_direction()
                    .0
                    .atan2(a.dot(b))
                    .to_degrees(),
            )
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    (edges.iter().map(|e| e.0).sum(), joint, turn)
}

pub fn write(
    path: &str,
    initial: &World,
    rope: RopeId,
    jaw: Attachment,
    gravity: Vec3,
    dt: f64,
    sampling: (usize, usize),
) -> Result<()> {
    let (stride, steps) = sampling;
    let (mut original, mut cut) = (initial.clone(), initial.clone());
    let (_, edge, _) = geometry(&shape(initial, rope));
    let fraction = 0.3;
    let node = cut
        .split_rope_piece(rope, edge, fraction)
        .unwrap()
        .node
        .centre();
    let mut out = BufWriter::new(std::fs::File::create(path)?);
    writeln!(
        out,
        "hold_s,edge,pieces,cut_pieces,largest_displacement_m,contour_change_m,max_turn_deg,cut_max_turn_deg,jaw_N,cut_jaw_N"
    )?;
    for step in 0..=steps {
        if step > 0 {
            for w in [&mut original, &mut cut] {
                w.step(dt, gravity, |_| Ok(())).unwrap();
            }
        }
        if step.is_multiple_of(stride) {
            for w in [&mut original, &mut cut] {
                w.step(0.0, gravity, |_| Ok(())).unwrap();
            }
            let mut reference = shape(&original, rope);
            let refined = shape(&cut, rope);
            let (contour, _, turn) = geometry(&reference);
            let (new_contour, _, new_turn) = geometry(&refined);
            let count = reference.len() - 1;
            assert_eq!(cut.rope(rope).unwrap().nodes()[edge + 1], node);
            // Same unloaded coordinate on both meshes, including the new node.
            reference.insert(
                edge + 1,
                reference[edge] + (reference[edge + 1] - reference[edge]) * fraction,
            );
            assert_eq!(reference.len(), refined.len());
            let dx = reference
                .iter()
                .zip(&refined)
                .map(|(&a, &b)| (a - b).length_and_direction().0)
                .fold(0.0, f64::max);
            let load = |w: &World| w.body(jaw.body_id()).unwrap().applied_force_n.x;
            writeln!(
                out,
                "{},{edge},{count},{},{dx},{},{turn},{new_turn},{},{}",
                step as f64 * dt,
                refined.len() - 1,
                new_contour - contour,
                load(&original),
                load(&cut)
            )?;
        }
    }
    out.flush()
}
