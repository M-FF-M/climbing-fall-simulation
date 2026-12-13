//! Sample a resolved SLS fall on the archive clock. For the host driver and
//! the matching JavaScript channel definitions see `scenarios/compare_default.py`.
#[path = "fixtures/fall_observables.rs"]
mod fall_observables;
#[path = "fixtures/resolved_scenario.rs"]
mod resolved_scenario;

use fall_core::vec3::Vec3;
use fall_core::world::{PlaneId, RopeId, RopePathId, SlingId, World};
use fall_observables::{climber_force, intervals};
use resolved_scenario::{ResolvedFall, read};
use std::io::{self, Read};
use std::time::{Duration, Instant};

/// Largest positive violation in metres on the reporting grid. Inspect each
/// rope vertex against both half-spaces and the endpoint chord of each sling.
fn constraint_gaps(
    world: &World,
    spans: &[RopeId],
    planes: &[PlaneId],
    slings: &[Option<SlingId>],
) -> [f64; 2] {
    let mut penetration: f64 = 0.0;
    for &span in spans {
        for &at in world.rope(span).unwrap().nodes() {
            let p = world.attachment_state(at).unwrap().position_m;
            for &id in planes {
                penetration =
                    penetration.max(-world.plane(id).unwrap().query(p).unwrap().signed_gap_m);
            }
        }
    }
    let mut excess: f64 = 0.0;
    for &id in slings.iter().flatten() {
        let s = world.sling(id).unwrap();
        let [a, b] = s
            .ends
            .map(|at| world.attachment_state(at).unwrap().position_m);
        excess = excess.max((a - b).length_and_direction().0 - s.max_length_m);
    }
    [penetration, excess]
}

/// Signed SLS force at either end of a span. A positive value pulls.
fn material_force(world: &World, span: RopeId, at_finish: bool) -> f64 {
    let nodes = world.rope(span).unwrap().nodes();
    let i = if at_finish { nodes.len() - 2 } else { 0 };
    world
        .segment_sample(span, i)
        .expect("missing endpoint piece")
        .axial_force_n
}

/// Match the JS recorder's material coordinate at each eye by adding the
/// unloaded lengths from the belayer. Mesh splits keep both children in
/// this sum. The separate passage counter gives an independent sign check.
fn eye_coordinates(world: &World, spans: &[RopeId]) -> Vec<f64> {
    let mut coordinate = 0.0;
    spans
        .windows(2)
        .map(|pair| {
            let rope = world.rope(pair[0]).unwrap();
            for i in 0..rope.nodes().len() - 1 {
                coordinate += world.segment_sample(pair[0], i).unwrap().rest_length_m;
            }
            coordinate
        })
        .collect()
}

fn write_draw_channels(
    world: &World,
    path: RopePathId,
    release: &[f64],
    bolt_impulses: &[Option<Vec3>],
    window_s: f64,
) {
    let route = world.rope_path(path).unwrap();
    let spans = route.spans();
    let coordinates = eye_coordinates(world, spans);
    for (i, pair) in spans.windows(2).enumerate() {
        let coordinate = coordinates[i];
        let feed = route.passage(i).unwrap().paid_through_m;
        assert!(
            (release[i] - coordinate - feed).abs() < 1e-9,
            "draw {} material balance",
            i + 1
        );
        let incoming = material_force(world, pair[0], true);
        let outgoing = material_force(world, pair[1], false);
        print!(",{coordinate},{incoming},{outgoing}");
        if let Some(impulse) = bolt_impulses[i] {
            // The archive sums the signed material forces alone. Rust's
            // guide reaction also includes velocity damping, a separate load.
            let guide = world.guide_sample(path, i).unwrap();
            let [a, b] = guide.strands;
            let f = a.outward * incoming + b.outward * outgoing;
            let bolt = impulse.length_and_direction().0 / window_s;
            let eye = guide.rope_force_n().length_and_direction().0;
            print!(",{},{},{},{bolt},{eye}", f.x, f.y, f.z);
        }
    }
}

fn main() {
    let mut with_draws = false;
    let mut record_impact = false;
    let mut convergence = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--draws" => with_draws = true,
            "--first-impact" => record_impact = true,
            "--convergence" => {
                convergence = true;
                record_impact = true;
            }
            other => panic!("unknown option {other}"),
        }
    }
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let ResolvedFall {
        mut world,
        path,
        slings,
        planes,
        attachments,
        gravity,
        run,
    } = read(&input);
    let body = |name| {
        attachments
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap()
            .1
            .body_id()
    };
    let (climber, belayer) = (body("climber"), body("belayer"));
    let stride = intervals(run.capture_interval_s, run.step_s);
    let steps = intervals(run.duration_s, run.capture_interval_s) * stride;
    eprintln!(
        "{} planes; raw force samples (configured averaging window {} s)",
        planes.len(),
        run.force_average_s
    );
    print!("time_s,climber_y_m,belayer_y_m,climber_span_N,belayer_span_N,climber_rope_force_N");
    let release =
        with_draws.then(|| eye_coordinates(&world, world.rope_path(path).unwrap().spans()));
    // Accumulate the vector reaction over the preceding capture interval.
    // A bare guide has no separate sling-to-bolt channel.
    let mut bolt_impulses: Vec<_> = slings.iter().map(|s| s.map(|_| Vec3::ZERO)).collect();
    if let Some(coordinates) = &release {
        for i in 1..=coordinates.len() {
            print!(",draw{i}_material_m,draw{i}_incoming_N,draw{i}_outgoing_N");
            if slings[i - 1].is_some() {
                print!(
                    ",draw{i}_rope_Fx_N,draw{i}_rope_Fy_N,draw{i}_rope_Fz_N,draw{i}_bolt_mean_N,draw{i}_eye_N"
                );
            }
        }
    }
    println!();
    let mut last_vy = 0.0;
    let mut turns = 0;
    let mut peak_force = 0.0;
    let mut peak_time = 0.0;
    let mut runtime = Duration::ZERO;
    let mut gaps = [0.0_f64; 2];
    for step in 0..=steps {
        let t = step as f64 * run.step_s;
        let dt = if step == 0 { 0.0 } else { run.step_s };
        let start = convergence.then(Instant::now);
        world
            .step(dt, gravity, |_| Ok(()))
            .unwrap_or_else(|e| panic!("at {t:.9} s: {e:?}"));
        if let Some(start) = start {
            runtime += start.elapsed();
        }
        if with_draws {
            for (sum, id) in bolt_impulses.iter_mut().zip(&slings) {
                if let (Some(sum), Some(id)) = (sum, id) {
                    *sum = *sum + world.sling(*id).unwrap().load.impulse_on_a_n_s;
                }
            }
        }
        let climber_state = world.body(climber).unwrap().centre;
        // Use the archive's velocity sign crossings at physics cadence. A
        // bottom or apex can fall between neighbouring 1 ms capture frames.
        let vy = climber_state.velocity_m_s.y;
        let climber_y = climber_state.position_m.y;
        // For a rating fall the raw maximum also includes steps between
        // frames, through the first rebound apex (before updating 'turns').
        let frame = step % stride == 0;
        let first_catch = record_impact && turns < 2;
        if turns == 0 && last_vy < 0.0 && vy >= 0.0 {
            println!("#firstBottom,{t},{climber_y}");
            turns = 1;
        } else if turns == 1 && last_vy > 0.0 && vy <= 0.0 {
            println!("#firstRebound,{t},{climber_y}");
            turns = 2;
        }
        last_vy = vy;
        if !frame && !first_catch {
            continue;
        }
        let magnitude = climber_force(&world, climber, gravity);
        if first_catch && magnitude > peak_force {
            peak_force = magnitude;
            peak_time = t;
        }
        if frame {
            let spans = world.rope_path(path).unwrap().spans();
            if convergence {
                let current = constraint_gaps(&world, spans, &planes, &slings);
                for (peak, value) in gaps.iter_mut().zip(current) {
                    *peak = peak.max(value);
                }
            }
            let climber_strand = material_force(&world, *spans.last().unwrap(), true);
            let belayer_strand = material_force(&world, spans[0], false);
            let belayer_y = world.body(belayer).unwrap().centre.position_m.y;
            print!("{t},{climber_y},{belayer_y},{climber_strand},{belayer_strand},{magnitude}");
            if let Some(coordinates) = &release {
                write_draw_channels(
                    &world,
                    path,
                    coordinates,
                    &bolt_impulses,
                    run.capture_interval_s,
                );
                bolt_impulses
                    .iter_mut()
                    .flatten()
                    .for_each(|sum| *sum = Vec3::ZERO);
            }
            println!();
        }
    }
    if record_impact {
        assert_eq!(turns, 2, "fall ended before the first rebound apex");
        println!("#firstImpact,{peak_time},{peak_force}");
    }
    if convergence {
        println!(
            "#convergence,{},{},{}",
            runtime.as_secs_f64(),
            gaps[0],
            gaps[1]
        );
    }
}
