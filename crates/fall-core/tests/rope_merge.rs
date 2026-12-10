use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    Attachment, Plane, PointState, RopeId, RopeMaterial, SegmentDamping, StepError, World,
};

#[path = "../examples/fixtures/split_piece.rs"]
mod feed;
#[path = "../examples/fixtures/rope_release.rs"]
mod release;

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn sls() -> StandardLinearSolid {
    StandardLinearSolid::from_compliance(0.001, 0.6, 1.0)
}

fn near(got: f64, expected: f64, tolerance: f64) {
    assert!((got - expected).abs() <= tolerance, "{got} vs {expected}");
}

fn vector(got: Vec3, expected: Vec3) {
    near((got - expected).length_and_direction().0, 0.0, 3e-14);
}

fn momentum(w: &World, points: &[Attachment]) -> Vec3 {
    points.iter().fold(Vec3::ZERO, |p, at| {
        let b = w.body(at.body_id()).unwrap();
        p + b.centre.velocity_m_s * b.mass_kg.unwrap_or(b.rope_mass_kg)
    })
}

fn kinetic(w: &World, points: &[Attachment]) -> f64 {
    points
        .iter()
        .map(|at| {
            let b = w.body(at.body_id()).unwrap();
            let v = b.centre.velocity_m_s;
            0.5 * b.mass_kg.unwrap_or(b.rope_mass_kg) * v.dot(v)
        })
        .sum()
}

fn stored_metres(w: &World, id: RopeId, i: usize) -> f64 {
    w.rope(id)
        .unwrap()
        .material_sections(i)
        .unwrap()
        .iter()
        .map(|s| s.rest_length_m * s.history().retarded_strain())
        .sum()
}

#[test]
fn unequal_material_lengths_transfer_the_actual_middle_mass_and_its_momentum() {
    for driven in [true, false] {
        for boost in [Vec3::ZERO, Vec3::new(1.5, 2.0, -0.75)] {
            let mut w = World::new();
            let va = Y * 2.0 + boost;
            let vb = X + boost;
            let a = if driven {
                let a = w.add_fixed(Vec3::ZERO);
                w.step(0.01, Vec3::ZERO, |f| {
                    f.prescribe_support(
                        a.centre(),
                        PointState {
                            position_m: Vec3::ZERO,
                            velocity_m_s: va,
                        },
                    )
                })
                .unwrap();
                a
            } else {
                w.add_moving(2.0, Vec3::ZERO, va)
            };
            let b = w.add_moving(3.0, X * 1.25, vb);
            let ends = [a.centre(), b.centre()];
            let id = w
                .add_shaped_rope([(ends[0], 0.0), (ends[1], 0.8)], 1.0, &[], sls())
                .unwrap();
            let cut = w.split_rope_piece(id, 0, 0.25).unwrap();
            let coords = w.rope(id).unwrap().nodes().to_vec();
            let before = momentum(&w, &coords);
            let initial_kinetic = kinetic(&w, &coords);
            let mid = w.body(cut.node).unwrap().clone();
            let outer = [a, b].map(|id| w.body(id).unwrap().clone());
            let marks = [0, 1].map(|i| w.rope(id).unwrap().material_sections(i).unwrap()[0].origin);
            assert_eq!(marks[0], marks[1]);
            let merged = w.merge_rope_pieces(id, 0).unwrap();
            assert_eq!(merged.removed_node, cut.node);
            assert!(w.body(cut.node).is_none());
            assert_eq!(w.rope(id).unwrap().nodes(), &ends);
            assert_eq!(
                w.rope(id).unwrap().material_sections(0).unwrap()[0].origin,
                marks[0]
            );
            let reactions = merged.support_impulses_n_s;
            vector(momentum(&w, &ends) + reactions[0] + reactions[1], before);
            let mut work = 0.0;
            let mut mixing_loss = 0.0;
            for (j, at) in ends.iter().enumerate() {
                let new = w.body(at.body_id()).unwrap();
                let m = mid.mass_kg.unwrap() * [0.75, 0.25][j];
                near(new.rope_mass_kg, outer[j].rope_mass_kg + m, 2e-15);
                let impulse = (mid.centre.velocity_m_s - outer[j].centre.velocity_m_s) * m;
                let relative = mid.centre.velocity_m_s - outer[j].centre.velocity_m_s;
                let reduced_mass = outer[j].mass_kg.map_or(m, |old| m * old / (old + m));
                mixing_loss += 0.5 * reduced_mass * relative.dot(relative);
                work -= new.centre.velocity_m_s.dot(reactions[j]);
                if let Some(total) = new.mass_kg {
                    vector(
                        new.centre.velocity_m_s,
                        outer[j].centre.velocity_m_s + impulse / total,
                    );
                    assert_eq!(reactions[j], Vec3::ZERO);
                } else {
                    vector(new.centre.velocity_m_s, va);
                    vector(reactions[j], impulse);
                    assert!(impulse.length_and_direction().0 > 0.1);
                }
                assert_eq!(new.constraint_impulse_n_s, outer[j].constraint_impulse_n_s);
            }
            near(
                kinetic(&w, &ends) - initial_kinetic,
                work - mixing_loss,
                2e-14,
            );
            if driven && boost == Vec3::ZERO {
                near(work, 1.20, 2e-15);
                near(mixing_loss, 0.75, 2e-15);
            }
            near(w.segment_sample(id, 0).unwrap().mass_kg, 0.8, 2e-15);
            w.split_rope_piece(id, 0, 0.5).unwrap();
            assert!(w.body(cut.node).is_none());
        }
    }
}

#[test]
fn merged_sls_piece_keeps_one_state_during_later_feed_and_after_resplitting() {
    let (mut w, id, path) = feed::mixed_piece(SegmentDamping::JS_BASELINE);
    let before = w.segment_sample(id, 0).unwrap();
    assert_eq!(w.rope(id).unwrap().material_sections(0).unwrap().len(), 2);
    w.split_rope_piece(id, 0, 0.5).unwrap();
    let z_m = stored_metres(&w, id, 0) + stored_metres(&w, id, 1);
    w.merge_rope_pieces(id, 0).unwrap();
    let merged = w.segment_sample(id, 0).unwrap();
    near(merged.axial_force_n, before.axial_force_n, 1e-12);
    near(
        merged.damping.stretch_force_n,
        before.damping.stretch_force_n,
        1e-12,
    );
    assert!(merged.stored_energy_j < before.stored_energy_j);
    near(stored_metres(&w, id, 0), z_m, 2e-15);
    assert_eq!(
        w.rope(id).unwrap().material_sections(0).unwrap()[0].origin,
        None
    );
    let start_q = w
        .rope_path(path)
        .unwrap()
        .passage(0)
        .unwrap()
        .paid_through_m;
    for _ in 0..10 {
        w.step(0.0001, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(w.rope(id).unwrap().material_sections(0).unwrap().len(), 1);
    }
    assert!(
        w.rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m
            > start_q
    );
    let z = w.segment_sample(id, 0).unwrap().history.retarded_strain();
    w.split_rope_piece(id, 0, 0.3).unwrap();
    for i in [0, 1] {
        let parts = w.rope(id).unwrap().material_sections(i).unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].origin, None);
        assert_eq!(parts[0].history().retarded_strain(), z);
    }
    w.step(0.0001, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(w.rope(id).unwrap().material_sections(0).unwrap().len(), 1);
}

// Drive one piece across the impact threshold while its equally long
// neighbour stays at its recovered length during the same step.
fn fresh_and_softened() -> (World, RopeId) {
    let mut w = World::new();
    let a = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(X).centre();
    let rope = w
        .add_straight_rope(
            [a, b],
            1.0,
            1.0,
            2,
            (
                PowerLawRope::new(1000.0, 1.25),
                Retardation::new(3000.0, 0.1, 0.0).with_impact_softening(80.0, 1500.0),
            ),
        )
        .unwrap();
    w.step(0.01, Vec3::ZERO, |f| {
        f.prescribe_support(
            b,
            PointState {
                position_m: X * 1.125,
                velocity_m_s: X * 12.5,
            },
        )
    })
    .unwrap();
    assert!(!w.segment_sample(rope, 0).unwrap().history.is_softened());
    let soft = w.segment_sample(rope, 1).unwrap().history;
    assert!(soft.is_softened() && soft.retarded_strain() > 0.0);
    (w, rope)
}

#[test]
fn the_longer_unloaded_branch_wins_and_an_exact_tie_softens() {
    let (base, id) = fresh_and_softened();
    for (shorten, i, expected) in [(None, 0, true), (Some(0), 1, true), (Some(1), 0, false)] {
        let mut w = base.clone();
        if let Some(piece) = shorten {
            // In the fresh-majority case the retained softened piece is
            // 0.45 m unloaded and 0.5625 m stretched. Voting by chord would
            // incorrectly soften the 0.50 m fresh piece.
            w.split_rope_piece(id, piece, 0.90).unwrap();
        }
        let z_m = stored_metres(&w, id, i) + stored_metres(&w, id, i + 1);
        let length: f64 = [i, i + 1]
            .map(|k| w.segment_sample(id, k).unwrap().rest_length_m)
            .iter()
            .sum();
        w.merge_rope_pieces(id, i).unwrap();
        let sample = w.segment_sample(id, i).unwrap();
        assert_eq!(sample.history.is_softened(), expected);
        near(sample.rest_length_m, length, 2e-15);
        near(sample.history.retarded_strain(), z_m / length, 2e-15);
        near(
            sample.tension_n,
            1000.0 * (sample.strain - z_m / length).max(0.0).powf(1.25),
            2e-12,
        );
        let elastic = (sample.strain - z_m / length).max(0.0);
        let stiffness = if expected { 1500.0 } else { 3000.0 };
        near(
            sample.stored_energy_j,
            length * (sample.tension_n * elastic / 2.25 + 0.5 * stiffness * (z_m / length).powi(2)),
            2e-12,
        );
        w.split_rope_piece(id, i, 0.55).unwrap();
        for k in [i, i + 1] {
            let parts = w.rope(id).unwrap().material_sections(k).unwrap();
            assert_eq!(parts.len(), 1);
            assert_eq!(parts[0].origin, None);
            assert_eq!(parts[0].history().is_softened(), expected);
            near(parts[0].history().retarded_strain(), z_m / length, 2e-15);
        }
    }
}

#[test]
fn bend_updates_match_a_fresh_geometry_on_both_sides_of_the_removed_node() {
    let mut w = World::new();
    let a = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(X * 2.0 + Y * 2.0).centre();
    let inner = [X, X + Y, X * 2.0 + Y].map(|p| {
        (
            PointState {
                position_m: p,
                velocity_m_s: Vec3::ZERO,
            },
            1.0,
        )
    });
    let rigidity = 0.4;
    let id = w
        .add_shaped_rope(
            [(a, 0.5), (b, 0.5)],
            4.0,
            &inner,
            RopeMaterial::from(sls()).with_bending_rigidity(rigidity),
        )
        .unwrap();
    w.merge_rope_pieces(id, 1).unwrap();
    let r = w.rope(id).unwrap();
    let old = [1, 2].map(|k| r.bend_sample(k).unwrap());
    for sample in &old {
        let q = 2.0 * (std::f64::consts::PI / 8.0).tan();
        near(
            sample.stored_energy_j,
            rigidity * q * q / (2.0 * 1.5),
            1e-15,
        );
    }
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    for (j, cached) in old.iter().enumerate() {
        assert_eq!(*cached, w.rope(id).unwrap().bend_sample(j + 1).unwrap());
    }
    w.step(1e-6, Vec3::ZERO, |_| Ok(())).unwrap();
}

#[test]
fn a_merge_cannot_remove_an_attachment_or_a_contact_carrying_load() {
    for kind in ["sling", "rope", "name", "floor"] {
        let mut w = World::new();
        let [a, b] = [Vec3::ZERO, X].map(|pos| w.add_fixed(pos).centre());
        let id = w.add_straight_rope([a, b], 1.0, 1.0, 2, sls()).unwrap();
        let m = w.rope(id).unwrap().nodes()[1];
        match kind {
            "sling" => {
                w.add_static_sling([a, m], 1.0).unwrap();
            }
            "rope" => {
                w.add_straight_rope([m, b], 0.5, 1.0, 1, sls()).unwrap();
            }
            "name" => assert!(w.name_attachment("mark", m)),
            _ => {
                w.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
                w.step(0.001, -Y * 9.81, |_| Ok(())).unwrap();
                assert!(w.plane_contacts().iter().any(|c| c.body == m.body_id()));
            }
        }
        let state = w.attachment_state(m);
        assert_eq!(
            w.merge_rope_pieces(id, 0).unwrap_err(),
            StepError::InvalidRopeMerge
        );
        assert_eq!(w.rope(id).unwrap().nodes(), &[a, m, b]);
        assert_eq!(w.attachment_state(m), state);
    }
}

#[test]
fn rejected_crease_or_bad_index_leaves_the_mesh_and_live_handles_intact() {
    let mut w = World::new();
    let [a, b] = [Vec3::ZERO, X * 0.5].map(|p| w.add_fixed(p).centre());
    // The old two bends have finite angles. Skipping the off-axis point
    // makes the tangent reverse exactly at x=1.
    let inner = [X, X + Y].map(|p| {
        (
            PointState {
                position_m: p,
                velocity_m_s: Y,
            },
            1.0,
        )
    });
    let id = w
        .add_shaped_rope(
            [(a, 0.5), (b, 0.5)],
            3.0,
            &inner,
            RopeMaterial::from(sls()).with_bending_rigidity(0.4),
        )
        .unwrap();
    let nodes = w.rope(id).unwrap().nodes().to_vec();
    let mut reference = w.clone();
    for (i, error) in [
        (1, StepError::FoldedRopeJoint),
        (2, StepError::InvalidRopeMerge),
        (usize::MAX, StepError::InvalidRopeMerge),
    ] {
        assert_eq!(w.merge_rope_pieces(id, i).unwrap_err(), error);
        assert_eq!(w.rope(id).unwrap().nodes(), nodes);
        for at in &nodes {
            assert_eq!(w.attachment_state(*at), reference.attachment_state(*at));
            assert_eq!(
                w.body(at.body_id()).unwrap().rope_mass_kg,
                reference.body(at.body_id()).unwrap().rope_mass_kg
            );
        }
        for k in [1, 2] {
            assert_eq!(
                w.rope(id).unwrap().bend_sample(k),
                reference.rope(id).unwrap().bend_sample(k)
            );
        }
    }
    assert_eq!(w.add_fixed(X), reference.add_fixed(X));
}

#[test]
fn physical_splice_between_unequal_sls_coefficients_cannot_be_averaged() {
    let mut w = World::new();
    let [a, eye, b] = [-X, Vec3::ZERO, Y * 1.3].map(|p| w.add_fixed(p).centre());
    let left = w.add_straight_rope([a, eye], 1.0, 1.0, 1, sls()).unwrap();
    let right = w
        .add_straight_rope(
            [eye, b],
            1.0,
            1.0,
            1,
            StandardLinearSolid::from_compliance(0.001, 0.6, 2.0),
        )
        .unwrap();
    w.add_rope_path(&[left, right]).unwrap();
    w.step(1.0 / 30.0, Vec3::ZERO, |_| Ok(())).unwrap();
    let cut = w.split_rope_piece(right, 0, 0.5).unwrap();
    let before = stored_metres(&w, right, 0) + stored_metres(&w, right, 1);
    assert_eq!(
        w.merge_rope_pieces(right, 0).unwrap_err(),
        StepError::IncompatibleRopeMaterial
    );
    assert!(w.body(cut.node).is_some());
    assert_eq!(
        stored_metres(&w, right, 0) + stored_metres(&w, right, 1),
        before
    );
}

#[test]
fn bare_end_release_deposits_into_a_merged_piece_at_either_end() {
    for reverse in [false, true] {
        let release::Fixture {
            mut world,
            spans: [_, keep],
            path,
            at,
        } = release::rig(reverse, false, true, 1);
        world.split_rope_piece(keep, 0, 0.5).unwrap();
        world.merge_rope_pieces(keep, 0).unwrap();
        world.step(release::H, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(world.rope_path(path).unwrap().spans(), &[keep]);
        assert!(world.rope(keep).unwrap().nodes().contains(&at[0]));
        let parts = world.rope(keep).unwrap().material_sections(0).unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].origin, None);
        near(parts[0].rest_length_m, 1.0, 2e-15);
        near(parts[0].mass_kg(), 0.125, 2e-15);
    }
}

#[test]
fn reserving_a_large_withdrawal_keeps_one_state_on_both_sides_of_the_eye() {
    let mut w = World::new();
    let rho = 0.064;
    let [a, eye, b] = [-X * 1.0625, Vec3::ZERO, X * 1.125].map(|p| w.add_fixed(p).centre());
    let spans = [[a, eye], [eye, b]].map(|ends| {
        w.add_straight_rope(
            ends,
            1.0,
            rho,
            4,
            StandardLinearSolid::from_compliance(1.0 / 800.0, 0.8, 0.01),
        )
        .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    w.set_guide_splitting(path, false).unwrap();
    // Keep the original spatial mesh and masses while marking the two
    // guide-side cells as having a representative mechanical state.
    for (id, i) in [(spans[0], 3), (spans[1], 0)] {
        w.split_rope_piece(id, i, 0.5).unwrap();
        w.merge_rope_pieces(id, i).unwrap();
    }
    // The D11 guide reserve borrows several cells before this withdrawal.
    // The start-of-step force difference is 40 N, sliding mass 0.25*rho kg.
    let h = (0.57 * 0.25 * rho * (1.0625 + 1.125) * 0.5 / 40.0).sqrt();
    w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    near(
        w.rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m,
        0.57,
        2e-14,
    );
    for (id, i) in [(spans[0], 3), (spans[1], 0)] {
        let parts = w.rope(id).unwrap().material_sections(i).unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].origin, None);
        let sample = w.segment_sample(id, i).unwrap();
        near(parts[0].rest_length_m, sample.rest_length_m, 2e-14);
        near(parts[0].mass_kg(), sample.mass_kg, 2e-14);
    }
}

#[test]
fn incoming_different_law_rejects_the_step_before_overwriting_the_merged_history() {
    let mut w = World::new();
    let [a, eye, b] = [-X, Vec3::ZERO, Y * 1.3].map(|p| w.add_fixed(p).centre());
    let left = w.add_straight_rope([a, eye], 1.0, 1.0, 1, sls()).unwrap();
    let right = w
        .add_straight_rope(
            [eye, b],
            1.0,
            1.0,
            2,
            StandardLinearSolid::from_compliance(0.001, 0.6, 2.0),
        )
        .unwrap();
    let path = w.add_rope_path(&[left, right]).unwrap();
    w.merge_rope_pieces(right, 0).unwrap();
    let before = w.clone();
    for _ in 0..2 {
        assert_eq!(
            w.step(1.0 / 30.0, Vec3::ZERO, |_| Ok(())),
            Err(StepError::IncompatibleRopeMaterial)
        );
        assert_eq!(
            w.rope_path(path)
                .unwrap()
                .passage(0)
                .unwrap()
                .paid_through_m,
            0.0
        );
        for id in [left, right] {
            assert_eq!(stored_metres(&w, id, 0), stored_metres(&before, id, 0));
            let parts = w.rope(id).unwrap().material_sections(0).unwrap();
            assert_eq!(parts.len(), 1);
            assert_eq!(parts[0].rest_length_m, 1.0);
            for at in w.rope(id).unwrap().nodes() {
                assert_eq!(w.attachment_state(*at), before.attachment_state(*at));
                assert_eq!(
                    w.body(at.body_id()).unwrap().rope_mass_kg,
                    before.body(at.body_id()).unwrap().rope_mass_kg
                );
            }
        }
    }
}
