//! Additional inputs and capture channels for the fitted, slung-draw replay.

use fall_core::vec3::Vec3;
use fall_core::world::recording::WorldSample;
use fall_core::world::{BodyId, RopePathId, World};

/// All three guides move. The static slings link them to the archived fixed
/// bolt centres. The guide coordinates already include the initial sling drop.
pub fn attach(world: &mut World, ids: &[BodyId; 5], bolts: [Vec3; 3], length: f64) {
    for (i, p) in bolts.into_iter().enumerate() {
        let bolt = world.add_fixed(p);
        world
            .add_static_sling([bolt.centre(), ids[i + 1].centre()], length)
            .unwrap();
    }
}

/// Alongside each centreline, retain the tensile impulse per solver interval
/// and the resultant rope force at the eye. These are different loads when
/// the guide is accelerating or the sling is slack.
pub fn frame(world: &World, sample: &WorldSample, path: RopePathId) -> String {
    if sample.slings.is_empty() {
        return String::new();
    }
    let mut rows = Vec::new();
    let guides = &sample.paths.iter().find(|p| p.id == path).unwrap().guides;
    for sling in &sample.slings {
        // Cleared hardware still swings on its sling and has zero rope load.
        let f = guides
            .iter()
            .position(|&at| at == sling.ends[1])
            .map_or(Vec3::ZERO, |i| {
                world.guide_sample(path, i).unwrap().rope_force_n()
            });
        let j = sling.load.impulse_on_a_n_s;
        let points: Vec<_> = sling.centreline_m.iter().map(|p| [p.x, p.y, p.z]).collect();
        rows.push(format!(
            "[{points:?},{},{:?},{:?}]",
            sling.load.mean_tension_n,
            [j.x, j.y, j.z],
            [f.x, f.y, f.z]
        ));
    }
    format!(",[{}]", rows.join(","))
}

/// Report the last accepted geometry if the belayer-to-eye span becomes too
/// short to advance. The rejected trial must never enter a playback frame.
pub fn report_terminal_span(world: &World, path: RopePathId) {
    let span = world.rope_path(path).unwrap().spans()[0];
    let nodes = world.rope(span).unwrap().nodes();
    let rest: f64 = (0..nodes.len() - 1)
        .filter_map(|i| world.segment_sample(span, i))
        .map(|s| s.rest_length_m)
        .sum();
    let point = |i: usize| world.attachment_state(nodes[i]).unwrap().position_m;
    let distance = (point(0) - point(nodes.len() - 1)).length_and_direction().0;
    eprintln!(
        "Last accepted belayer-to-first-eye span: {} pieces, {rest:e} m of material, {distance:e} m between attachments.",
        nodes.len() - 1
    );
}
