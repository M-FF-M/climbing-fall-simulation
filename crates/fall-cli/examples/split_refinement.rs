//! Offline first-catch sweep. Change only how the example calls World::step.
//! No request to the production solver for special treatment of a split.
use fall_core::world::{Attachment, RopeId, World};
use fall_runner::Scenario;
use serde_json::json;
use std::time::Instant;

struct Side {
    span: RopeId,
    start: bool,
    neighbor: Attachment,
    until: usize,
}

impl Side {
    fn new(world: &World, span: RopeId, start: bool) -> Self {
        let nodes = world.rope(span).unwrap().nodes();
        Self {
            span,
            start,
            until: 0,
            neighbor: nodes[if start { 1 } else { nodes.len() - 2 }],
        }
    }

    // A bisected terminal piece inserts a new nearest neighbour. The old
    // neighbour moves one index away from the guide, unlike in a merge.
    // These runs all have tied ends, so guide membership cannot change.
    fn split(&mut self, world: &World) -> bool {
        let nodes = world.rope(self.span).unwrap().nodes();
        let n = nodes.len() - 1;
        let old = self.neighbor;
        self.neighbor = nodes[if self.start { 1 } else { n - 1 }];
        old != self.neighbor && n >= 2 && nodes[if self.start { 2 } else { n - 2 }] == old
    }

    // h sqrt(T/(m L)) is the ratio of one nominal interval to a local
    // transverse response time. T is material pull, L the stretched chord.
    // Always use the original h even while the trial is taking half steps.
    fn load(&self, world: &World, h: f64) -> (f64, f64, f64) {
        let i = if self.start {
            0
        } else {
            world.rope(self.span).unwrap().nodes().len() - 2
        };
        let s = world.segment_sample(self.span, i).unwrap();
        let length = s.rest_length_m * (1. + s.strain);
        let ratio = if s.tension_n > 0. {
            h * (s.tension_n / (s.mass_kg * length)).sqrt()
        } else {
            0.
        };
        (s.tension_n, s.rest_length_m, ratio)
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input: Scenario = serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    let duration: f64 = args[2].parse().unwrap();
    // mode: uniform subdivision, or temporary subdivision after a guide split.
    let parts: usize = args[3].parse().unwrap();
    let window: f64 = args[4].parse().unwrap();
    let threshold: f64 = args[5].parse().unwrap();
    let follow = args.iter().any(|s| s == "follow");
    let timing = args.iter().any(|s| s == "time");
    let dt = input.run.step_s;
    let steps = (duration / dt).round() as usize;
    let stride = (0.001 / dt).round() as usize;
    let hold = (window / dt).ceil() as usize;
    let mut rig = input.build().unwrap();
    assert_eq!(input.run.settle_s, 0.);
    let w = &mut rig.world;
    w.step(0., rig.gravity, |_| Ok(())).unwrap();
    let spans = w.rope_path(rig.path).unwrap().spans().to_vec();
    let mut sides = Vec::new();
    for pair in spans.windows(2) {
        sides.push(Side::new(w, pair[0], false));
        sides.push(Side::new(w, pair[1], true));
    }
    let end = *spans.last().unwrap();
    let climber = rig.route.last().unwrap().1;
    let mut until = 0;
    let mut renewals = 0usize;
    let mut calls = 0usize;
    let mut intervals = 0usize;
    let mut events = Vec::new();
    let mut windows: Vec<(usize, usize)> = Vec::new();
    let mut frames = Vec::new();
    let mut peak = 0_f64;
    let mut low = f64::INFINITY;
    let mut bottom = 0.;
    let start = Instant::now();
    for tick in 1..=steps {
        let count = if hold == 0 || tick <= until { parts } else { 1 };
        let before = intervals;
        for sub in 1..=count {
            let time = (tick as f64 - 1. + sub as f64 / count as f64) * dt;
            if let Err(e) = w.step(dt / count as f64, rig.gravity, |_| Ok(())) {
                println!("{}", json!({"error":format!("{e:?} at {time} s")}));
                return;
            }
            calls += 1;
            intervals += w.last_step_intervals_s().len();
            if !timing || hold != 0 {
                for (i, side) in sides.iter_mut().enumerate() {
                    let split = side.split(w);
                    // Only retest a side whose window has just expired. An
                    // overlapping window never multiplies the subdivision.
                    let check = follow && tick == side.until && sub == count;
                    if split || check {
                        let (force, rest, ratio) = side.load(w, dt);
                        let activate = hold != 0
                            && if follow {
                                ratio >= threshold
                            } else {
                                force >= threshold
                            };
                        if activate {
                            side.until = tick + hold;
                            until = until.max(side.until);
                            if !split {
                                renewals += 1;
                            }
                        }
                        if !timing && split {
                            events.push((time, i, force, rest, activate, ratio));
                        }
                    }
                }
            }
            if timing {
                continue;
            }
            let point = w.attachment_state(climber).unwrap();
            let last = w.rope(end).unwrap().nodes().len() - 2;
            let load = w.segment_sample(end, last).unwrap().axial_force_n;
            if bottom == 0. {
                low = low.min(point.position_m.y);
                peak = peak.max(load);
                if point.velocity_m_s.y >= 0. && time > 0.1 {
                    bottom = time;
                }
            }
            if tick % stride == 0 && sub == count {
                // Same current signed spatial mean as the UI. Sample on a
                // common 1 ms clock independent of the number of force kicks.
                let mut total = 0.;
                for &span in &spans {
                    for i in 0..w.rope(span).unwrap().nodes().len() - 1 {
                        let s = w.segment_sample(span, i).unwrap();
                        total += s.axial_force_n * s.rest_length_m;
                    }
                }
                frames.push((total / input.rope.rest_length_m, load, point.position_m.y));
            }
        }
        // H1a subdivides outside the solver. H1b calls the solver just
        // once per tick and observes the intervals accepted inside it.
        if !timing && intervals - before > 1 && (hold != 0 || parts == 1) {
            if let Some(last) = windows.last_mut().filter(|w| w.1 == tick - 1) {
                last.1 = tick;
            } else {
                windows.push((tick - 1, tick));
            }
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    let y = w.attachment_state(climber).unwrap().position_m.y;
    println!(
        "{}",
        json!({"seconds":elapsed,"renewals":renewals,"calls":calls,"intervals":intervals,"final_y":y,
        "peak":peak,"bottom":bottom,"low":if timing{0.}else{low},"events":events,
        "windows":windows,"frames":frames})
    );
}
