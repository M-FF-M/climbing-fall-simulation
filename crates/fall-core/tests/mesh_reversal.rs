#[path = "../examples/fixtures/mesh_reversal.rs"]
mod fixture;

use fall_core::vec3::Vec3;
use fixture::{DENSITY_KG_M, MARK_STRAIN, PIECES, REST_M};

fn near(got: f64, expected: f64, tolerance: f64) {
    assert!((got - expected).abs() <= tolerance, "{got} vs {expected}");
}

#[test]
fn a_mark_crosses_and_returns_with_its_dashpot_extension_and_load() {
    let mut crossed = false;
    let mut returned = false;
    fixture::run(16_000, false, |_, world, spans, path| {
        // The mark initially ends exactly at the eye. Paid length gives an
        // independent prediction for its intersection with the outgoing strand.
        let q = world
            .rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m;
        let expected_right = q.clamp(0.0, REST_M);
        let parts = fixture::marker(world, spans);
        for ((length, extension), expected) in parts
            .into_iter()
            .zip([REST_M - expected_right, expected_right])
        {
            near(length, expected, 1e-12);
            near(extension, MARK_STRAIN * expected, 1e-11);
        }
        returned |= crossed && expected_right == 0.0;
        crossed |= expected_right == REST_M;

        let mut total_mass = 0.0;
        let mut total_rest = 0.0;
        let guide = world.guide_sample(path, 0).unwrap();
        let mut expected_load = Vec3::ZERO;
        for (side, id) in spans.into_iter().enumerate() {
            let rope = world.rope(id).unwrap();
            let n = rope.nodes().len() - 1;
            let at_eye = if side == 0 { n - 1 } else { 0 };
            for i in 0..n {
                let piece = world.segment_sample(id, i).unwrap();
                total_rest += piece.rest_length_m;
                total_mass += piece.mass_kg;
                // Reconstruct the expected tensile force from the original
                // label and the current measured strain. Tau is so long that
                // physical relaxation is below this comparison's tolerance.
                let mut internal_m = 0.0;
                for s in rope.material_sections(i).unwrap() {
                    let (origin, index) = s.origin.unwrap();
                    let z = if origin == spans[0] && index == PIECES - 1 {
                        MARK_STRAIN
                    } else if origin == spans[0] && index == PIECES - 2 {
                        0.06
                    } else {
                        0.10
                    };
                    near(s.history().retarded_strain(), z, 1e-11);
                    internal_m += s.rest_length_m * z;
                }
                let force = 1000.0 * piece.strain - 200.0 * internal_m / piece.rest_length_m;
                near(piece.axial_force_n, force, 3e-9);
                if i == at_eye {
                    near(guide.strands[side].tension_n, force.max(0.0), 3e-9);
                    // The moving nodes can carry transverse momentum. Use
                    // the measured tangents at the eye throughout the cycle.
                    let pos = |j| world.attachment_state(rope.nodes()[j]).unwrap().position_m;
                    let away = if side == 0 {
                        pos(i) - pos(i + 1)
                    } else {
                        pos(i + 1) - pos(i)
                    };
                    expected_load = expected_load + away.length_and_direction().1.unwrap() * force;
                }
            }
        }
        near(total_rest, 4.0, 1e-12);
        near(total_mass, 4.0 * DENSITY_KG_M, 1e-12);
        near(
            (guide.rope_force_n() - expected_load)
                .length_and_direction()
                .0,
            0.0,
            6e-9,
        );
    });
    assert!(crossed && returned);
}
