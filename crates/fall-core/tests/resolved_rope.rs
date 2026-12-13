use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::recording::WorldRecorder;
use fall_core::world::{PointState, RopeMaterial, RopePieceInput, World};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn piece(rest_length_m: f64, end_mass_kg: [f64; 2]) -> RopePieceInput {
    RopePieceInput {
        rest_length_m,
        end_mass_kg,
    }
}

fn law() -> RopeMaterial {
    RopeMaterial::from(StandardLinearSolid::from_compliance(0.001, 0.5, 0.1))
        .with_bending_rigidity(0.002)
}

#[test]
fn actual_unloaded_lengths_set_strain_memory_and_the_bending_length() {
    let mut w = World::new();
    let a = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_moving(2.0, X * 0.25 + Y * 1.125, Vec3::ZERO).centre();
    let state = PointState {
        position_m: X * 0.25,
        velocity_m_s: Y * 0.3,
    };
    let pieces = [piece(0.25, [0.0, 0.03]), piece(1.0, [0.07, 0.04])];
    let rope = w
        .add_resolved_rope([a, b], 0.5, &[state], &pieces, law())
        .unwrap();
    let mesh = w.rope(rope).unwrap();
    assert_eq!(mesh.piece_rest_m, 0.5);
    assert_eq!(w.attachment_state(mesh.nodes()[1]), Some(state));
    assert_eq!(
        w.body(mesh.nodes()[1].body_id()).unwrap().rope_mass_kg,
        0.03 + 0.07
    );
    assert_eq!(w.body(b.body_id()).unwrap().mass_kg, Some(2.04));
    assert_eq!(w.segment_sample(rope, 0).unwrap().strain, 0.0);
    let loaded = w.segment_sample(rope, 1).unwrap();
    assert_eq!(
        (
            loaded.strain,
            loaded.history.retarded_strain(),
            loaded.axial_force_n
        ),
        (0.125, 0.125, 62.5)
    );
    // At 90 degrees the discrete curvature magnitude is 2. The joint
    // represents half of each actual rest length, here 0.625 m.
    let energy = mesh.bend_sample(1).unwrap().stored_energy_j;
    assert!((energy - 2.0 * 0.002 / 0.625).abs() < 1e-14);
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(
        w.rope(rope)
            .unwrap()
            .bend_sample(1)
            .unwrap()
            .stored_energy_j,
        energy
    );
}

#[test]
fn invalid_last_piece_cannot_leak_interior_nodes_or_mass_onto_the_ends() {
    let mut w = World::new();
    let a = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_moving(2.0, X, Vec3::ZERO).centre();
    let q = PointState {
        position_m: X * 0.4,
        velocity_m_s: Vec3::ZERO,
    };
    let good = piece(0.4, [0.02, 0.05]);
    for bad in [
        piece(-0.2, [0.03, 0.0]),
        piece(f64::NAN, [0.03, 0.0]),
        piece(0.6, [-0.01, 0.05]),
        piece(0.6, [0.01, f64::INFINITY]),
    ] {
        assert!(
            w.add_resolved_rope([a, b], 0.5, &[q], &[good, bad], law())
                .is_none()
        );
    }
    assert!(
        w.add_resolved_rope([a, b], 0.5, &[q], &[good], law())
            .is_none()
    );
    assert!(
        w.add_resolved_rope([a, b], 0.0, &[], &[good], law())
            .is_none()
    );
    assert_eq!(w.remove_body(a.body_id()).unwrap().rope_mass_kg, 0.0);
    let end = w.remove_body(b.body_id()).unwrap();
    assert_eq!((end.mass_kg, end.rope_mass_kg), (Some(2.0), 0.0));
    assert!(
        WorldRecorder::new(&w, 0.001, 1)
            .unwrap()
            .sample(&w)
            .bodies
            .is_empty()
    );
}
