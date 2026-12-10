//! Measurements of one strand between attachments. Rest lengths follow
//! material transfer. Chord lengths also include the current elastic strain.
use fall_core::world::{RopeId, World};

pub struct Spacing {
    pub min_rest_m: f64,
    pub max_rest_m: f64,
    pub min_chord_m: f64,
    pub max_chord_m: f64,
    pub lightest_interior_kg: Option<f64>,
}

pub fn measure(world: &World, span: RopeId) -> Spacing {
    let nodes = world.rope(span).unwrap().nodes();
    let mut spacing = Spacing {
        min_rest_m: f64::INFINITY,
        max_rest_m: 0.0,
        min_chord_m: f64::INFINITY,
        max_chord_m: 0.0,
        lightest_interior_kg: None,
    };
    for (i, pair) in nodes.windows(2).enumerate() {
        let a = world.body(pair[0].body_id()).unwrap();
        let b = world.body(pair[1].body_id()).unwrap();
        if i > 0 {
            let kg = a.mass_kg.unwrap();
            spacing.lightest_interior_kg =
                Some(spacing.lightest_interior_kg.map_or(kg, |m| m.min(kg)));
        }
        let chord = (b.centre.position_m - a.centre.position_m)
            .length_and_direction()
            .0;
        // A seated tail owns no unloaded material, and still has two endpoints.
        let rest = world.segment_sample(span, i).map_or_else(
            || {
                assert!(
                    world
                        .rope(span)
                        .unwrap()
                        .material_sections(i)
                        .unwrap()
                        .is_empty()
                );
                0.0
            },
            |p| p.rest_length_m,
        );
        spacing.min_rest_m = spacing.min_rest_m.min(rest);
        spacing.max_rest_m = spacing.max_rest_m.max(rest);
        spacing.min_chord_m = spacing.min_chord_m.min(chord);
        spacing.max_chord_m = spacing.max_chord_m.max(chord);
    }
    spacing
}
