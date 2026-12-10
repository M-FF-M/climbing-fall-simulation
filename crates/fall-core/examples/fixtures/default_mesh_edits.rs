//! Measure the guide force immediately on either side of a mesh change.
//! A first pass locates steps that change node identity. On a second pass
//! only those steps need a temporary world with end-of-step edits disabled.
use fall_core::vec3::Vec3;
use fall_core::world::{GuideMesh, RopePathId, World};

pub fn write(world: &mut World, path: RopePathId, gravity: Vec3, dt: f64, steps: usize) {
    let spans = world.rope_path(path).unwrap().spans().to_vec();
    let mut probe = world.clone();
    let mut nodes: Vec<_> = spans
        .iter()
        .map(|&id| probe.rope(id).unwrap().nodes().to_vec())
        .collect();
    let mut edits = Vec::new();
    for step in 1..=steps {
        probe.step(dt, gravity, |_| Ok(())).unwrap();
        let mut changed = false;
        for (&span, previous) in spans.iter().zip(&mut nodes) {
            let current = probe.rope(span).unwrap().nodes();
            if current != previous {
                previous.clear();
                previous.extend_from_slice(current);
                changed = true;
            }
        }
        if changed {
            edits.push(step);
        }
    }

    println!("step,time_s,draw,before_N,after_N,vector_jump_N,pieces_before,pieces_after");
    let count = |w: &World| -> usize {
        spans
            .iter()
            .map(|&s| w.rope(s).unwrap().nodes().len() - 1)
            .sum()
    };
    let forces = |w: &World| -> [Vec3; 3] {
        std::array::from_fn(|i| w.guide_sample(path, i).unwrap().rope_force_n())
    };
    let mut edits = edits.into_iter().peekable();
    for step in 1..=steps {
        let before = if edits.peek() == Some(&step) {
            edits.next();
            let mut reference = world.clone();
            reference.set_guide_mesh(path, GuideMesh::Fixed).unwrap();
            reference.step(dt, gravity, |_| Ok(())).unwrap();
            assert_eq!(reference.last_step_intervals_s(), &[dt]);
            Some((forces(&reference), count(&reference)))
        } else {
            None
        };
        world.step(dt, gravity, |_| Ok(())).unwrap();
        if let Some((before, n)) = before {
            // The difference is a zero-time mesh change only for a common
            // motion interval. Reject comparisons that also change that motion.
            assert!(world.forced_merges().is_empty() && world.rope_end_events().is_empty());
            assert_eq!(world.last_step_intervals_s(), &[dt]);
            let after = forces(world);
            for i in 0..3 {
                println!(
                    "{step},{},{i},{},{},{},{n},{}",
                    step as f64 * dt,
                    before[i].length_and_direction().0,
                    after[i].length_and_direction().0,
                    (after[i] - before[i]).length_and_direction().0,
                    count(world)
                );
            }
        }
    }
}
