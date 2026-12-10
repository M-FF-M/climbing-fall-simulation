//! Three repetitions of the marked-rope drive. On a step which retires a
//! node, repeat the same step from its actual starting state with splits
//! alone. This isolates the zero-time edit from ongoing motion at the guide.
#[allow(dead_code)]
#[path = "fixtures/mesh_reversal.rs"]
mod reversal;

use fall_core::world::{Attachment, GuideMesh, World};

fn main() {
    let mut args = std::env::args().skip(1);
    let steps: usize = args
        .next()
        .expect("steps per 1.6 s period")
        .parse()
        .unwrap();
    let mode = match args.next().as_deref() {
        Some("ordinary") => GuideMesh::Ordinary,
        Some("split") => GuideMesh::SplitOnly,
        Some("adaptive") => GuideMesh::Adaptive,
        _ => panic!("choose ordinary, split or adaptive"),
    };
    let dt = 1.6 / steps as f64;
    let mut previous: Option<World> = None;
    let mut births: Vec<(Attachment, Option<f64>)> = Vec::new();
    let (mut added, mut retired) = (0, 0);
    let (mut merges, mut rebalances) = (0, 0);
    let mut youngest = f64::INFINITY;
    let (mut peak, mut worst_jump) = (0.0_f64, 0.0_f64);
    let mut minimum = f64::INFINITY;
    let mut max_z_error = 0.0_f64;
    let columns = "time_s,pieces,shortest_m,guide_n,paid_m,added,retired,min_birth_age_s,peak_n,max_edit_jump_n,min_rest_m,max_internal_error_m,merges,rebalances";
    if mode == GuideMesh::Adaptive {
        println!(
            "{columns},left_pieces,right_pieces,mark_left_m,mark_right_m,mark_left_internal_m,mark_right_internal_m"
        );
    } else {
        println!("{columns}");
    }
    reversal::run_cycles(steps, 3, mode, |t, w, spans, path| {
        let route = spans.map(|id| w.rope(id).unwrap().nodes());
        let nodes: Vec<_> = route[0].iter().chain(&route[1][1..]).copied().collect();
        let count = nodes.len() - 1;
        let removed = births.iter().filter(|(at, _)| !nodes.contains(at)).count();
        births.retain(|(at, birth)| {
            if nodes.contains(at) {
                return true;
            }
            if let Some(birth) = birth {
                youngest = youngest.min(t - birth);
            }
            false
        });
        let previous_added = added;
        for at in nodes {
            if !births.iter().any(|(old, _)| *old == at) {
                added += usize::from(t > 0.0);
                births.push((at, (t > 0.0).then_some(t)));
            }
        }
        retired += removed;
        let force = w.guide_sample(path, 0).unwrap().rope_force_n();
        let guide = force.length_and_direction().0;
        peak = peak.max(guide);
        if removed > 0 {
            let mut reference = previous.take().unwrap();
            reference
                .set_guide_mesh(path, GuideMesh::SplitOnly)
                .unwrap();
            let ends = [route[0][0], *route[1].last().unwrap()];
            reversal::advance(&mut reference, ends, dt, t);
            let old_count: usize = spans
                .iter()
                .map(|id| reference.rope(*id).unwrap().nodes().len() - 1)
                .sum();
            let joined = old_count - count;
            merges += joined;
            rebalances += removed - joined;
            let diff = force - reference.guide_sample(path, 0).unwrap().rope_force_n();
            worst_jump = worst_jump.max(diff.length_and_direction().0);
        }
        previous = Some(w.clone());
        let mut shortest = f64::INFINITY;
        let (mut rest, mut mass, mut z_m) = (0.0, 0.0, 0.0);
        for id in spans {
            let r = w.rope(id).unwrap();
            for i in 0..r.nodes().len() - 1 {
                let c = w.segment_sample(id, i).unwrap();
                shortest = shortest.min(c.rest_length_m);
                rest += c.rest_length_m;
                mass += c.mass_kg;
                for s in r.material_sections(i).unwrap() {
                    z_m += s.rest_length_m * s.history().retarded_strain();
                }
            }
        }
        assert!((rest - 4.0).abs() < 2e-12 && (mass - 0.256).abs() < 2e-12);
        max_z_error = max_z_error.max((z_m - 0.4).abs());
        minimum = minimum.min(shortest);
        let step = (t / dt).round() as usize;
        if step.is_multiple_of((steps / 400).max(1)) || removed > 0 || previous_added != added {
            let paid = w
                .rope_path(path)
                .unwrap()
                .passage(0)
                .unwrap()
                .paid_through_m;
            let row = format!(
                "{t},{count},{shortest},{guide},{paid},{added},{retired},{youngest},{peak},{worst_jump},{minimum},{max_z_error},{merges},{rebalances}"
            );
            if mode == GuideMesh::Adaptive {
                let [(left, z_left), (right, z_right)] = reversal::marker(w, spans);
                println!(
                    "{row},{},{},{left},{right},{z_left},{z_right}",
                    route[0].len() - 1,
                    route[1].len() - 1
                );
            } else {
                println!("{row}");
            }
        }
    });
}
