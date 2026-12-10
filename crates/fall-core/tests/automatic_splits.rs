use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::recording::WorldRecorder;
use fall_core::world::{Attachment, PointState, RopeId, RopeMaterial, StepError, World};

#[path = "../examples/fixtures/rope_release.rs"]
mod release;
#[path = "../examples/fixtures/mesh_reversal.rs"]
mod reversal;

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn law() -> StandardLinearSolid {
    StandardLinearSolid::from_compliance(0.001, 1.0, 1.0)
}

fn near(got: f64, expected: f64, tol: f64) {
    assert!((got - expected).abs() <= tol, "{got} vs {expected}");
}

fn count(w: &World, id: RopeId) -> usize {
    w.rope(id).unwrap().nodes().len() - 1
}

fn bounded(w: &World, id: RopeId) {
    let rope = w.rope(id).unwrap();
    for (i, pair) in rope.nodes().windows(2).enumerate() {
        let pos = |at| w.attachment_state(at).unwrap().position_m;
        let length = (pos(pair[1]) - pos(pair[0])).length_and_direction().0;
        assert!(length <= 2.0 * rope.piece_rest_m + 1e-14);
        assert!(w.segment_sample(id, i).unwrap().rest_length_m <= 1.5 * rope.piece_rest_m + 1e-14);
    }
}

#[test]
fn marked_rope_crosses_in_both_directions_while_spans_gain_nodes() {
    let mut original = [Vec::<Attachment>::new(), Vec::new()];
    let mut across = false;
    let mut back = false;
    let mut counts = [0; 2];
    reversal::run(16_000, true, |t, w, spans, path| {
        if t == 0.0 {
            original = spans.map(|id| w.rope(id).unwrap().nodes().to_vec());
        }
        let q = w
            .rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m;
        let expected = q.clamp(0.0, 0.25);
        for ((length, extension), r) in reversal::marker(w, spans)
            .into_iter()
            .zip([0.25 - expected, expected])
        {
            near(length, r, 1e-12);
            near(extension, 0.14 * r, 1e-11);
        }
        across |= expected == 0.25;
        back |= across && expected == 0.0;
        assert_eq!(w.rope_path(path).unwrap().spans(), spans);
        for (i, id) in spans.into_iter().enumerate() {
            bounded(w, id);
            let nodes = w.rope(id).unwrap().nodes();
            // Every original handle still occurs in traversal order.
            let mut cursor = nodes.iter();
            assert!(original[i].iter().all(|at| cursor.any(|n| n == at)));
            counts[i] = nodes.len() - 1;
        }
    });
    assert!(across && back && counts.iter().all(|n| *n > 8));
}

#[test]
fn both_guides_can_fill_the_same_single_piece_in_one_step() {
    let mut w = World::new();
    let ends = [-1.0, 0.0, 1.125, 2.125].map(|x| w.add_fixed(X * x).centre());
    let spans = [0, 1, 2].map(|i| {
        w.add_straight_rope([ends[i], ends[i + 1]], 1.0, 1.0, 1, law())
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    // Both guides feed 0.30 m into a 1 m span. Neither separate transfer
    // reaches the 1.5 m threshold. Decide once on the final 1.60 m.
    let h = (0.30_f64 * 1.0625 / 125.0).sqrt();
    let mut recorder = WorldRecorder::new(&w, h, 1).unwrap();
    let before = recorder.sample(&w);
    let after = recorder
        .step(&mut w, Vec3::ZERO, |_| Ok(()))
        .unwrap()
        .unwrap();
    assert_eq!(before.spans[1].pieces.len(), 1);
    assert_eq!(after.spans[1].pieces.len(), 2);
    assert_eq!(after.spans[1].id, before.spans[1].id);
    assert_eq!(after.paths[0].guides, before.paths[0].guides);
    assert_eq!(after.bodies.len(), before.bodies.len() + 1);
    let added = after.spans[1].nodes[1].body_id();
    assert!(after.bodies.iter().any(|(id, _)| *id == added));
    assert!(!before.bodies.iter().any(|(id, _)| *id == added));
    assert_eq!(spans.map(|s| count(&w, s)), [1, 2, 1]);
    let path_state = w.rope_path(path).unwrap();
    near(path_state.passage(0).unwrap().paid_through_m, 0.30, 1e-14);
    near(path_state.passage(1).unwrap().paid_through_m, -0.30, 1e-14);
    let r = w.rope(spans[1]).unwrap();
    for (i, expected) in [
        ([spans[0], spans[1]], [0.3, 0.5]),
        ([spans[1], spans[2]], [0.5, 0.3]),
    ]
    .into_iter()
    .enumerate()
    {
        let s = r.material_sections(i).unwrap();
        assert_eq!(
            s.iter().map(|s| s.origin.unwrap().0).collect::<Vec<_>>(),
            expected.0
        );
        for (portion, l) in s.iter().zip(expected.1) {
            near(portion.rest_length_m, l, 1e-14);
        }
        near(
            w.segment_sample(spans[1], i).unwrap().rest_length_m,
            0.8,
            1e-14,
        );
    }
    assert_eq!(r.nodes()[0], ends[1]);
    assert_eq!(r.nodes()[2], ends[2]);
}

#[test]
fn geometric_limit_is_strict_and_large_steps_bisect_all_oversize_children() {
    for (length, expected) in [(2.0, 1), (2.01, 2), (4.1, 4), (9.0, 8)] {
        let mut w = World::new();
        let [a, g, b] = [Vec3::ZERO, X, X + Y].map(|p| w.add_fixed(p).centre());
        let spans =
            [[a, g], [g, b]].map(|ends| w.add_straight_rope(ends, 1.0, 1.0, 1, law()).unwrap());
        let path = w.add_rope_path(&spans).unwrap();
        let mut fixed = w.clone();
        fixed.set_guide_splitting(path, false).unwrap();
        for world in [&mut w, &mut fixed] {
            world
                .step(0.001, Vec3::ZERO, |f| {
                    f.prescribe_support(
                        b,
                        PointState {
                            position_m: X + Y * length,
                            velocity_m_s: Vec3::ZERO,
                        },
                    )
                })
                .unwrap();
            near(
                world
                    .rope_path(path)
                    .unwrap()
                    .passage(0)
                    .unwrap()
                    .paid_through_m,
                0.0,
                0.0,
            );
        }
        bounded(&w, spans[1]);
        assert_eq!(count(&w, spans[1]), expected);
        assert_eq!(count(&fixed, spans[1]), 1);
        fixed.set_guide_splitting(path, true).unwrap();
        fixed.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(count(&fixed, spans[1]), 1);
    }
}

#[test]
fn a_late_failed_split_rolls_back_motion_feed_earlier_splits_and_body_ids() {
    let mut w = World::new();
    // The prospective midpoint on the returning chord rounds to an exact
    // hairpin in y. Its parent has a defined turning plane.
    let height = Y * 1e16;
    let a = w.add_fixed(height).centre();
    let b = w.add_fixed(height + Y * 2.0).centre();
    let corner = PointState {
        position_m: height + X * 8.0,
        velocity_m_s: Vec3::ZERO,
    };
    let bad = w
        .add_shaped_rope(
            [(a, 0.5), (b, 0.5)],
            4.0,
            &[(corner, 1.0)],
            RopeMaterial::from(law()).with_bending_rigidity(1e-4),
        )
        .unwrap();
    let bad_path = w.add_rope_path(&[bad]).unwrap();
    w.set_guide_splitting(bad_path, true).unwrap();
    let ends = [Vec3::ZERO, X, X + Y * 3.0].map(|p| w.add_fixed(p).centre());
    let spans = [0, 1].map(|i| {
        w.add_straight_rope([ends[i], ends[i + 1]], 1.0, 1.0, 1, law())
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    let mut reference = w.clone();
    let dt = 1e-12;
    let mut calls = 0;
    assert_eq!(
        w.step(dt, Vec3::ZERO, |_| {
            calls += 1;
            Ok(())
        }),
        Err(StepError::FoldedRopeJoint)
    );
    assert_eq!(calls, 1);
    for id in [bad, spans[0], spans[1]] {
        let nodes = reference.rope(id).unwrap().nodes();
        assert_eq!(w.rope(id).unwrap().nodes(), nodes);
        for at in nodes {
            assert_eq!(w.attachment_state(*at), reference.attachment_state(*at));
            let bb = |world: &World| world.body(at.body_id()).unwrap().rope_mass_kg;
            assert_eq!(bb(&w), bb(&reference));
        }
    }
    assert_eq!(
        w.rope_path(path).unwrap().passage(0),
        reference.rope_path(path).unwrap().passage(0)
    );
    for world in [&mut w, &mut reference] {
        world.set_guide_splitting(bad_path, false).unwrap();
        world.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
    }
    assert_eq!(count(&w, spans[1]), 2);
    assert_eq!(
        w.rope(spans[1]).unwrap().nodes(),
        reference.rope(spans[1]).unwrap().nodes()
    );
}

#[test]
fn end_release_and_split_in_one_step_do_not_reapply_a_retired_nodes_force() {
    let mut rig = release::rig(false, false, false, 2);
    let retired = rig.world.rope(rig.spans[0]).unwrap().nodes()[1];
    // This independent overstretched chord will split immediately after the
    // tip clears. One of its new nodes reuses the released interior slot.
    let ends = [X * 10.0, X * 15.0].map(|p| rig.world.add_fixed(p).centre());
    let long = rig
        .world
        .add_straight_rope(ends, 1.0, 1.0, 1, law())
        .unwrap();
    let path = rig.world.add_rope_path(&[long]).unwrap();
    rig.world.set_guide_splitting(path, true).unwrap();
    let mut comparison = rig.world.clone();
    let hits = rig.world.predict_rope_end_arrivals(release::H).unwrap();
    assert_eq!(hits.len(), 1);
    let mut calls = 0;
    rig.world
        .step(release::H, Vec3::ZERO, |f| {
            calls += 1;
            f.add_force(retired, Y * 0.0001)
        })
        .unwrap();
    comparison.step(release::H, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(calls, 1);
    assert!(rig.world.attachment_state(retired).is_none());
    assert_eq!(rig.world.rope_end_events().len(), 1);
    assert_eq!(
        rig.world.rope_path(rig.path).unwrap().spans(),
        &rig.spans[1..]
    );
    assert_eq!(count(&rig.world, long), 4);
    for at in rig.world.rope(long).unwrap().nodes() {
        assert_eq!(
            rig.world.attachment_state(*at),
            comparison.attachment_state(*at)
        );
    }
    assert!(rig.world.attachment_state(rig.at[0]).is_some());
}

#[test]
fn driving_a_support_reports_the_split_impulse_once_on_its_external_step() {
    let mut automatic = World::new();
    let [a, b] = [Vec3::ZERO, X].map(|p| automatic.add_fixed(p).centre());
    // With all old rope mass at B, relumping sends material moving at B's
    // speed to A. This is a genuine reaction at a prescribed support.
    let id = automatic
        .add_shaped_rope([(a, 0.0), (b, 1.0)], 1.0, &[], law())
        .unwrap();
    let path = automatic.add_rope_path(&[id]).unwrap();
    let mut manual = automatic.clone();
    automatic.set_guide_splitting(path, true).unwrap();
    let va = Y * 2.0;
    let vb = X * 4.0 + Y;
    for w in [&mut automatic, &mut manual] {
        w.step(0.01, Vec3::ZERO, |f| {
            f.prescribe_support(
                a,
                PointState {
                    position_m: Vec3::ZERO,
                    velocity_m_s: va,
                },
            )?;
            f.prescribe_support(
                b,
                PointState {
                    position_m: X * 3.0,
                    velocity_m_s: vb,
                },
            )
        })
        .unwrap();
    }
    assert_eq!(count(&manual, id), 1); // unthreaded paths have a fixed count by default
    let reaction = manual.split_rope_piece(id, 0, 0.5).unwrap();
    let expected = (vb - va) * 0.25;
    assert_eq!(reaction.support_impulses_n_s, [expected, Vec3::ZERO]);
    assert_eq!(
        automatic.body(a.body_id()).unwrap().constraint_impulse_n_s,
        expected
    );
    for at in automatic.rope(id).unwrap().nodes() {
        assert_eq!(
            automatic.attachment_state(*at),
            manual.attachment_state(*at)
        );
    }
    automatic.step(1e-6, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(
        automatic.body(a.body_id()).unwrap().constraint_impulse_n_s,
        Vec3::ZERO
    );
}

#[test]
fn excessively_large_trial_chord_rejects_before_allocating_new_nodes() {
    let mut w = World::new();
    let [a, g, b] = [Vec3::ZERO, X, X + Y].map(|p| w.add_fixed(p).centre());
    let spans = [[a, g], [g, b]].map(|ends| w.add_straight_rope(ends, 1.0, 1.0, 1, law()).unwrap());
    let path = w.add_rope_path(&spans).unwrap();
    let before = w.clone();
    assert_eq!(
        w.step(1e-4, Vec3::ZERO, |f| f.prescribe_support(
            b,
            PointState {
                position_m: X + Y * 5000.0,
                velocity_m_s: Vec3::ZERO,
            }
        )),
        Err(StepError::ExcessiveRopeSubdivision {
            rope: spans[1],
            piece: 0
        })
    );
    assert_eq!(w.attachment_state(b), before.attachment_state(b));
    assert_eq!(
        w.rope_path(path).unwrap().passage(0),
        before.rope_path(path).unwrap().passage(0)
    );
    for id in spans {
        assert_eq!(
            w.rope(id).unwrap().nodes(),
            before.rope(id).unwrap().nodes()
        );
    }
}
