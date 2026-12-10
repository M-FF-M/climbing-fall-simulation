//! Additional inputs and capture channels for the fitted, slung-draw replay.

use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG};
use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::vec3::Vec3;
use fall_core::world::recording::WorldSample;
use fall_core::world::{BodyId, RopeMaterial, RopePathId, World};

/// The six law coefficients and the threshold in test weights come directly
/// from the D15j material record. Each segment starts on its recovered branch.
pub fn material([k, p, initial, softened, tau, b, weights]: [f64; 7]) -> RopeMaterial {
    let threshold = weights * (1000.0 * ((MASS_KG / 1000.0) * GRAVITY_M_S2));
    let recovery = Retardation::new(initial, tau, b).with_impact_softening(threshold, softened);
    RopeMaterial::from((PowerLawRope::new(k, p), recovery))
}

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
    for (i, sling) in sample.slings.iter().enumerate() {
        let guide = world.guide_sample(path, i).unwrap();
        assert_eq!(sling.ends[1], guide.attachment);
        let f = guide.rope_force_n();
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
