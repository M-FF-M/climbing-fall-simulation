//! Strand spacing in the default fall; impulse-like load transients can
//! fall entirely between two frames. Observe each draw at every physics step.
use super::mesh_spacing;
use fall_core::vec3::Vec3;
use fall_core::world::{BodyId, RopePathId, World};

/// Record the actual two pieces touching each eye at each output time.
/// A span-wide minimum could also belong to a piece far from that eye.
pub fn guide_sides(
    world: &mut World,
    path: RopePathId,
    gravity: Vec3,
    dt: f64,
    stride: usize,
    steps: usize,
) {
    let spans = world.rope_path(path).unwrap().spans().to_vec();
    println!("time_s,draw,in_pieces,out_pieces,in_rest_m,out_rest_m,in_chord_m,out_chord_m");
    for step in 0..=steps {
        if step > 0 {
            world.step(dt, gravity, |_| Ok(())).unwrap();
        }
        if !step.is_multiple_of(stride) {
            continue;
        }
        for (i, pair) in spans.windows(2).enumerate() {
            let [a, b] = [pair[0], pair[1]].map(|id| world.rope(id).unwrap().nodes().len() - 1);
            let [left, right] = [(pair[0], a - 1), (pair[1], 0)].map(|(id, k)| {
                let c = world.segment_sample(id, k).unwrap();
                let nodes = world.rope(id).unwrap().nodes();
                let point = |j| world.attachment_state(nodes[j]).unwrap().position_m;
                (
                    c.rest_length_m,
                    (point(k + 1) - point(k)).length_and_direction().0,
                )
            });
            println!(
                "{},{i},{a},{b},{},{},{},{}",
                step as f64 * dt,
                left.0,
                right.0,
                left.1,
                right.1
            );
        }
    }
}

#[derive(Clone, Copy, Default)]
struct LoadWindow {
    current: f64,
    sum: f64,
    peak: f64,
    peak_time_s: f64,
}

/// One row per strand and saved instant. The ith guide terminates the ith
/// strand on the way up from the belayer. The final strand ends at the climber.
pub fn write(
    world: &mut World,
    path: RopePathId,
    ids: [BodyId; 5],
    gravity: Vec3,
    dt: f64,
    stride: usize,
    steps: usize,
) {
    println!(
        "time_s,span,pieces,min_rest_m,max_rest_m,min_chord_m,max_chord_m,min_node_kg,guide_N,belayer_y_m,climber_y_m,mean_guide_N,peak_guide_N,peak_time_s"
    );
    let mut windows = [LoadWindow::default(); 3];
    let loads = |w: &World| -> [f64; 3] {
        std::array::from_fn(|i| {
            w.guide_sample(path, i)
                .unwrap()
                .rope_force_n()
                .length_and_direction()
                .0
        })
    };
    let mut samples = Vec::new();
    let mut extra_kicks = 0;
    let mut max_kicks = 0;
    for step in 0..=steps {
        let time = step as f64 * dt;
        if step > 0 {
            samples.clear();
            world
                .step_sampled(dt, gravity, |_| Ok(()), loads, &mut samples)
                .unwrap_or_else(|e| panic!("at step {step}, t={time} s: {e:?}"));
            let intervals = world.last_step_intervals_s();
            assert_eq!(samples.len(), intervals.len());
            extra_kicks += intervals.len() - 1;
            max_kicks = max_kicks.max(intervals.len());
            let mut elapsed = 0.0;
            for (j, (&h, values)) in intervals.iter().zip(&samples).enumerate() {
                elapsed += h;
                let t = if j + 1 == samples.len() {
                    time
                } else {
                    (step - 1) as f64 * dt + elapsed
                };
                for (w, &load) in windows.iter_mut().zip(values) {
                    w.current = load;
                    // Sum in nominal-step units. Equal durations reproduce the
                    // reference CSV exactly; a fractional kick contributes h/dt.
                    w.sum += load * (h / dt);
                    if (j == 0 && (step - 1).is_multiple_of(stride)) || load > w.peak {
                        w.peak = load;
                        w.peak_time_s = t;
                    }
                }
            }
            for event in world.forced_merges() {
                eprintln!("Step ending at {time:.9} s: {event:?}");
            }
        } else {
            for (w, load) in windows.iter_mut().zip(loads(world)) {
                w.current = load;
            }
        }
        if !step.is_multiple_of(stride) {
            continue;
        }
        for (i, &id) in world.rope_path(path).unwrap().spans().iter().enumerate() {
            let m = mesh_spacing::measure(world, id);
            let count = world.rope(id).unwrap().nodes().len() - 1;
            let height = |end: usize| world.body(ids[end]).unwrap().centre.position_m.y;
            let w = windows.get(i);
            // The interval is (previous frame, this frame]. Leave the
            // window fields empty at release and the guide fields empty at the harness.
            let interval = w.filter(|_| step > 0);
            let field = |v: Option<f64>| v.map_or(String::new(), |x| x.to_string());
            println!(
                "{time},{i},{count},{},{},{},{},{},{},{},{},{},{},{}",
                m.min_rest_m,
                m.max_rest_m,
                m.min_chord_m,
                m.max_chord_m,
                field(m.lightest_interior_kg),
                field(w.map(|w| w.current)),
                height(0),
                height(4),
                field(interval.map(|w| w.sum / stride as f64)),
                field(interval.map(|w| w.peak)),
                field(interval.map(|w| w.peak_time_s))
            );
        }
        windows.fill(LoadWindow::default());
    }
    eprintln!(
        "{steps} nominal steps, {extra_kicks} additional kicks, maximum {max_kicks} kicks per call"
    );
}
