//! Sample the free-end traverse without changing the state under observation.
//! See `scenarios/compare_traverse.py` for the release fixture and output units.
#[path = "fixtures/resolved_scenario.rs"]
mod resolved_scenario;

use fall_core::world::{EventSource, PathEnd};
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let setup = resolved_scenario::read(&input);
    let mut world = setup.world;
    let path = setup.path;
    let run = setup.run;
    let attachments = setup.attachments;
    assert_eq!(attachments.first().unwrap().0, "belayer");
    assert_eq!(attachments.last().unwrap().0, "tip");
    assert_eq!(setup.slings.iter().flatten().count(), 4);
    assert_eq!(run.force_average_s, 0.05);
    let belayer = attachments[0].1;
    let tip = attachments.last().unwrap().1;
    let floor = setup.planes[1];
    let stride = (run.capture_interval_s / run.step_s).round() as usize;
    assert!((stride as f64 * run.step_s - run.capture_interval_s).abs() < 1e-14);
    let frames = (run.duration_s / run.capture_interval_s).round() as usize;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut landed = false;
    let mut load_impulse = 0.0;
    // Arguments are output frame indices at which to retain a full centreline.
    let shapes: Vec<usize> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    for step in 0..=stride * frames {
        let t = step as f64 * run.step_s;
        let dt = if step == 0 { 0.0 } else { run.step_s };
        let start = t - dt;
        if let Err(error) = world.step(dt, setup.gravity, |_| Ok(())) {
            println!("stop {t} {error:?}");
            break;
        }
        // Integrate the magnitude of the applied body force (including
        // gravity, before the floor reaction), as in JS bodyStep.
        let body = world.body(belayer.body_id()).unwrap();
        let force = body.applied_force_n.length_and_direction().0;
        load_impulse += dt * force;
        let h = body.centre.position_m.y;
        min_y = min_y.min(h);
        max_y = max_y.max(h);
        for event in world.rope_end_events() {
            if event.clears_guide {
                assert_eq!(event.path, path);
                assert_eq!(event.end, PathEnd::Finish);
                let name = attachments
                    .iter()
                    .find(|(_, at)| *at == event.guide)
                    .unwrap()
                    .0;
                println!("exit {} {name}", start + event.offset_s);
            }
        }
        if !landed {
            let source = EventSource::Plane {
                plane: floor,
                body: tip.body_id(),
            };
            if let Some(hit) = world
                .constraint_events()
                .iter()
                .find(|e| e.source == source)
            {
                println!("land {}", start + hit.offset_s);
                landed = true;
            }
        }
        if step % stride != 0 {
            continue;
        }
        let p = world.attachment_state(tip).unwrap().position_m;
        let spans = world.rope_path(path).unwrap().spans();
        let tension = world.segment_sample(spans[0], 0).unwrap().axial_force_n;
        println!(
            "frame {t} {} {} {} {h} {} {tension} {}",
            p.x,
            p.y,
            p.z,
            spans.len() - 1,
            if step == 0 {
                force
            } else {
                load_impulse / run.capture_interval_s
            }
        );
        load_impulse = 0.0;
        if shapes.contains(&(step / stride)) {
            print!("shape {t}");
            for (i, &id) in spans.iter().enumerate() {
                // Consecutive spans share one eye. Keep its vertex just once.
                for &at in world
                    .rope(id)
                    .unwrap()
                    .nodes()
                    .iter()
                    .skip(usize::from(i > 0))
                {
                    let p = world.attachment_state(at).unwrap().position_m;
                    print!(" {} {} {}", p.x, p.y, p.z);
                }
            }
            println!();
        }
    }
    println!("belayer {min_y} {max_y}");
}
