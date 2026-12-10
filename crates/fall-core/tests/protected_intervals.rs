#[path = "../examples/fixtures/protected_span.rs"]
mod fixture;
#[path = "../examples/fixtures/rope_end.rs"]
#[allow(dead_code)]
mod release;
#[path = "../examples/fixtures/short_piece.rs"]
mod short_piece;

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{GuideMesh, PathEnd, PointState, RopeEndKind, StepError, World};

fn near(got: f64, expected: f64, tolerance: f64) {
    assert!((got - expected).abs() <= tolerance, "{got} vs {expected}");
}

#[test]
fn a_free_turn_at_an_eye_has_no_bending_time_scale() {
    use fall_core::world::RopeMaterial;
    // Both spans have one piece. The eye turns the rope through 90 degrees
    // and carries load even though there is no elastic joint at the eye.
    let trace = |rigidity| {
        let mut rig = fixture::rig_with_rigidity(GuideMesh::Adaptive, rigidity);
        let mut loads = Vec::new();
        rig.world
            .step_sampled(
                0.002,
                Vec3::ZERO,
                |_| Ok(()),
                |w| {
                    (
                        w.guide_sample(rig.path, 0).unwrap().rope_force_n(),
                        w.sling(rig.sling).unwrap().load,
                    )
                },
                &mut loads,
            )
            .unwrap();
        (rig.world.last_step_intervals_s().to_vec(), loads)
    };
    let reference = trace(0.0);
    assert!(reference.0.len() > 1);
    assert!(reference.1.iter().any(|(force, _)| *force != Vec3::ZERO));
    assert_eq!(trace(RopeMaterial::REFERENCE_BENDING_N_M2), reference);
}

#[test]
fn a_short_piece_with_an_interior_joint_retains_its_bending_time_scale() {
    use fall_core::world::RopeMaterial;
    let trace = |rigidity| {
        let mut w = World::new();
        let ends = [Vec3::ZERO, fixture::X].map(|p| w.add_fixed(p).centre());
        let weak_axial = StandardLinearSolid::from_compliance(1.0, 1.0, 0.1);
        let material = RopeMaterial::from(weak_axial).with_bending_rigidity(rigidity);
        let span = w.add_straight_rope(ends, 1.0, 1.0, 1, material).unwrap();
        let mid = w.split_rope_piece(span, 0, 0.004).unwrap().node.centre();
        // Keep the 4 mm piece and its interior joint during this comparison.
        // The small transverse load bends a rope that is initially straight.
        assert!(w.name_attachment("mark", mid));
        let path = w.add_rope_path(&[span]).unwrap();
        w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
        w.step(0.004, Vec3::ZERO, |f| {
            f.add_force(mid, Vec3::new(0.0, 0.1, 0.0))
        })
        .unwrap();
        assert_eq!(w.rope(span).unwrap().nodes().len(), 3);
        let bend = w.rope(span).unwrap().bend_sample(1).unwrap();
        (w.last_step_intervals_s().to_vec(), bend.stored_energy_j)
    };
    assert_eq!(trace(0.0), (vec![0.004], 0.0));
    let (intervals, energy) = trace(RopeMaterial::REFERENCE_BENDING_N_M2);
    assert!(intervals.len() > 1 && energy > 0.0);
}

#[test]
fn protected_draw_matches_explicit_kicks_with_one_callback_and_one_frame_endpoint() {
    let mut rig = fixture::rig(GuideMesh::Adaptive);
    let tip = rig.world.rope(rig.short).unwrap().nodes()[0];
    let start = rig.world.attachment_state(tip).unwrap().position_m;
    let dt = 0.002;
    let end = start - fixture::X * 0.0002;
    let toward = (end - start) / dt;
    let mut reference = rig.world.clone();
    reference
        .set_guide_mesh(rig.path, GuideMesh::Fixed)
        .unwrap();
    let mut calls = 0;
    let load = |w: &World| w.guide_sample(rig.path, 0).unwrap().rope_force_n();
    let mut loads = Vec::new();
    rig.world
        .step_sampled(
            dt,
            Vec3::ZERO,
            |f| {
                calls += 1;
                f.add_force(rig.draw, fixture::X * 3.0)?;
                f.prescribe_support(
                    tip,
                    PointState {
                        position_m: end,
                        velocity_m_s: Vec3::ZERO,
                    },
                )
            },
            load,
            &mut loads,
        )
        .unwrap();
    let intervals = rig.world.last_step_intervals_s().to_vec();
    assert_eq!(loads.len(), intervals.len());
    assert_eq!(calls, 1);
    assert!(intervals.len() > 1 && intervals.iter().all(|&h| h > 0.0 && h < dt));
    near(intervals.iter().sum(), dt, f64::EPSILON * dt);
    let mut elapsed = 0.0;
    let mut sling_mean = 0.0;
    let mut draw_impulse = Vec3::ZERO;
    for (i, &h) in intervals.iter().enumerate() {
        elapsed += h;
        let last = i + 1 == intervals.len();
        let position_m = if last {
            end
        } else {
            start + (end - start) * (elapsed / dt)
        };
        let velocity_m_s = if last { Vec3::ZERO } else { toward };
        reference
            .step(h, Vec3::ZERO, |f| {
                f.add_force(rig.draw, fixture::X * 3.0)?;
                f.prescribe_support(
                    tip,
                    PointState {
                        position_m,
                        velocity_m_s,
                    },
                )
            })
            .unwrap();
        sling_mean += reference.sling(rig.sling).unwrap().load.mean_tension_n * (h / dt);
        assert_eq!(loads[i], load(&reference));
        draw_impulse = draw_impulse
            + reference
                .body(rig.draw.body_id())
                .unwrap()
                .constraint_impulse_n_s;
    }
    assert_eq!(
        rig.world.attachment_state(rig.draw),
        reference.attachment_state(rig.draw)
    );
    assert_eq!(rig.world.attachment_state(tip).unwrap().position_m, end);
    assert_eq!(
        rig.world.rope_path(rig.path).unwrap().passage(0),
        reference.rope_path(rig.path).unwrap().passage(0)
    );
    assert_eq!(
        rig.world
            .body(rig.draw.body_id())
            .unwrap()
            .constraint_impulse_n_s,
        draw_impulse
    );
    assert_eq!(
        rig.world.sling(rig.sling).unwrap().load.mean_tension_n,
        sling_mean
    );
    assert!(sling_mean > 0.0 && rig.world.forced_merges().is_empty());
    rig.world
        .step_sampled(0.0, Vec3::ZERO, |_| Ok(()), load, &mut loads)
        .unwrap();
    assert_eq!(loads.len(), intervals.len());
    assert_eq!(rig.world.last_step_intervals_s(), intervals);
}

#[test]
fn a_subfloor_piece_with_a_named_node_can_take_one_full_kick() {
    let (mut w, id, mid, _) = short_piece::loaded(0.005, GuideMesh::Adaptive);
    assert!(w.name_attachment("mark", mid));
    w.step(0.0001, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(w.last_step_intervals_s(), &[0.0001]);
    w.step(0.004, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(w.last_step_intervals_s().len() > 1);
    assert!(w.forced_merges().is_empty());
    assert_eq!(w.rope(id).unwrap().nodes()[1], mid);
}

#[test]
fn temporary_refinement_ends_as_soon_as_the_short_strand_goes_slack() {
    use fall_core::power_law::{PowerLawRope, Retardation};
    use fall_core::world::RopeMaterial;
    let mut w = World::new();
    let [a, b] = [Vec3::ZERO, fixture::X * 1.2].map(|p| w.add_fixed(p).centre());
    let material = RopeMaterial::with_compression(
        PowerLawRope::new(1000.0, 1.0),
        Retardation::new(3000.0, 0.1, 0.0).with_impact_softening(500.0, 1500.0),
        0.0,
    )
    .with_bending_rigidity(0.0);
    let id = w.add_straight_rope([a, b], 1.0, 1.0, 1, material).unwrap();
    let mid = w.split_rope_piece(id, 0, 0.01).unwrap().node.centre();
    w.name_attachment("mark", mid);
    let route = w.add_rope_path(&[id]).unwrap();
    w.set_guide_mesh(route, GuideMesh::Adaptive).unwrap();
    let h = 0.006;
    let counter = -fixture::X * w.segment_sample(id, 1).unwrap().axial_force_n;
    w.step(h, Vec3::ZERO, |f| {
        f.add_force(mid, counter)?;
        f.prescribe_support(
            a,
            PointState {
                position_m: fixture::X * 0.009,
                velocity_m_s: Vec3::ZERO,
            },
        )
    })
    .unwrap();
    let kicks = w.last_step_intervals_s();
    assert!(kicks.len() > 1 && kicks.last().unwrap() > &kicks[0]);
    near(kicks.iter().sum(), h, 1e-17);
    assert!(w.segment_sample(id, 0).unwrap().strain < 0.0, "{kicks:?}");
    w.step(h, Vec3::ZERO, |f| f.add_force(mid, counter))
        .unwrap();
    assert_eq!(w.last_step_intervals_s(), &[h]);
}

#[test]
fn both_loads_on_the_slung_draw_converge_at_common_output_times() {
    fn trace(n: usize) -> Vec<[f64; 2]> {
        let mut rig = fixture::rig(GuideMesh::Adaptive);
        assert_eq!(rig.world.rope(rig.short).unwrap().nodes().len(), 2);
        near(
            rig.world
                .segment_sample(rig.short, 0)
                .unwrap()
                .rest_length_m,
            0.004,
            1e-14,
        );
        (0..30)
            .map(|_| {
                let mut sling = 0.0;
                for _ in 0..n {
                    rig.world
                        .step(0.002 / n as f64, Vec3::ZERO, |_| Ok(()))
                        .unwrap();
                    sling += rig.world.sling(rig.sling).unwrap().load.mean_tension_n / n as f64;
                    assert!(rig.world.forced_merges().is_empty());
                }
                [
                    rig.world
                        .guide_sample(rig.path, 0)
                        .unwrap()
                        .rope_force_n()
                        .length_and_direction()
                        .0,
                    sling,
                ]
            })
            .collect()
    }
    let reference = trace(128);
    for (n, bounds) in [(1, [5.0, 15.0]), (8, [3.0, 8.0]), (32, [0.65, 1.5])] {
        for (samples, expected) in trace(n).iter().zip(&reference) {
            for i in 0..2 {
                near(samples[i], expected[i], bounds[i]);
            }
        }
    }
}

#[test]
fn refinement_limit_rolls_back_accepted_kicks_and_their_diagnostics() {
    let mut w = World::new();
    let [a, b] = [Vec3::ZERO, fixture::X].map(|p| w.add_fixed(p).centre());
    let faller = w.add_moving(1.0, Vec3::ZERO, fixture::X).centre();
    let stiff = StandardLinearSolid::from_compliance(1e-12, 1.0, 0.05);
    let id = w.add_straight_rope([a, b], 1.0, 1.0, 1, stiff).unwrap();
    let path = w.add_rope_path(&[id]).unwrap();
    w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
    let mid = w.split_rope_piece(id, 0, 0.005).unwrap().node.centre();
    assert!(w.name_attachment("protected", mid));
    w.step(1e-10, Vec3::ZERO, |_| Ok(())).unwrap();
    let before = w.attachment_state(faller);
    let mut samples = vec![before];
    assert_eq!(
        w.step_sampled(
            0.01,
            Vec3::ZERO,
            |f| f.add_force(faller, fixture::X),
            |w| w.attachment_state(faller),
            &mut samples
        ),
        Err(StepError::UnresolvedRopeStability)
    );
    assert_eq!(samples, [before]);
    assert_eq!(w.attachment_state(faller), before);
    assert_eq!(w.last_step_intervals_s(), &[1e-10]);
    assert_eq!(w.named_attachment("protected"), Some(mid));
    w.step(1e-9, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(w.last_step_intervals_s(), &[1e-9]);
}

#[test]
fn a_physical_splice_refines_without_homogenizing_its_material() {
    let mut w = World::new();
    let [a, g, b] = [Vec3::ZERO, fixture::X, fixture::X * 2.0].map(|p| w.add_fixed(p).centre());
    let [left, right] = [([a, g], 1000.0), ([g, b], 120.0)].map(|(ends, k)| {
        w.add_straight_rope(
            ends,
            1.0,
            1.0,
            1,
            StandardLinearSolid::from_compliance(1.0 / k, 1.0, 0.05),
        )
        .unwrap()
    });
    let mid = w.split_rope_piece(left, 0, 0.005).unwrap().node.centre();
    w.add_rope_path(&[left, right]).unwrap();
    w.step(0.005, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(w.last_step_intervals_s().len() > 1 && w.forced_merges().is_empty());
    assert_eq!(w.rope(left).unwrap().nodes(), [a, mid, g]);
    for id in [left, right] {
        for i in 0..w.rope(id).unwrap().nodes().len() - 1 {
            assert!(
                w.rope(id)
                    .unwrap()
                    .material_sections(i)
                    .unwrap()
                    .iter()
                    .all(|s| s.origin.unwrap().0 == id)
            );
        }
    }
}

#[test]
fn ground_impact_keeps_its_physical_time_and_total_impulse() {
    use fall_core::world::{EventSource, Plane};
    let mut rig = fixture::rig(GuideMesh::Adaptive);
    let w = &mut rig.world;
    let y = short_piece::Y;
    let floor = w.add_plane(Plane::new(-y, y).unwrap());
    // At 2 m/s this body strikes after 1.25 ms, inside a refined 2 ms call.
    let mass = w.add_moving(0.5, -y * (1.0 - 0.0025), -y * 2.0);
    w.step(0.002, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(w.last_step_intervals_s().len() > 1);
    let hits: Vec<_> = w
        .constraint_events()
        .iter()
        .filter(|hit| {
            hit.source
                == EventSource::Plane {
                    plane: floor,
                    body: mass,
                }
        })
        .collect();
    assert_eq!(hits.len(), 1);
    near(hits[0].offset_s, 0.00125, 1e-14);
    near(hits[0].impulse_n_s.y, 1.0, 1e-14);
    let body = w.body(mass).unwrap();
    near(body.constraint_impulse_n_s.y, 1.0, 1e-14);
    near(body.centre.position_m.y, -1.0, 1e-14);
    near(body.centre.velocity_m_s.y, 0.0, 1e-14);
}

#[test]
fn physical_end_arrivals_keep_their_order_during_unrelated_refinement() {
    for kind in [RopeEndKind::Bare, RopeEndKind::Blocked, RopeEndKind::Tied] {
        // A 31.25 mm unloaded tail coasts at 4 m/s. Prescribe both supports
        // to keep both pieces unstrained up to the exact 7.8125 ms arrival.
        let (mut w, route, spans) = release::with_tip(0.09375, [1.0; 2], kind);
        w.set_guide_mesh(route, GuideMesh::Adaptive).unwrap();
        let tip = w.rope(spans[0]).unwrap().nodes()[0];
        let eye = w.rope(spans[0]).unwrap().nodes()[1];
        let outer = w.rope(spans[1]).unwrap().nodes()[1];
        let [a, b] = [fixture::X * 3.0, fixture::X * 4.0].map(|p| w.add_fixed(p).centre());
        let id = w
            .add_straight_rope(
                [a, b],
                1.0,
                1.0,
                1,
                StandardLinearSolid::from_compliance(0.01, 1.0, 0.05),
            )
            .unwrap();
        let mid = w.split_rope_piece(id, 0, 0.005).unwrap().node.centre();
        let protected = w.add_rope_path(&[id]).unwrap();
        w.set_guide_mesh(protected, GuideMesh::Adaptive).unwrap();
        w.name_attachment("material mark", mid);
        let h = 1.0 / 128.0;
        w.step(h, Vec3::ZERO, |f| {
            for (at, position_m) in [(tip, Vec3::ZERO), (outer, short_piece::Y)] {
                f.prescribe_support(
                    at,
                    PointState {
                        position_m,
                        velocity_m_s: Vec3::ZERO,
                    },
                )?;
            }
            Ok(())
        })
        .unwrap();
        assert!(w.last_step_intervals_s().len() > 1);
        near(w.last_step_intervals_s().iter().sum(), h, 2e-17);
        let events = w.rope_end_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].guide, eye);
        assert_eq!(events[0].end, PathEnd::Start);
        near(events[0].offset_s, h, 1e-14);
        assert_eq!(events[0].clears_guide, kind == RopeEndKind::Bare);
        assert_eq!(
            w.rope_end_is_seated(route, PathEnd::Start),
            kind != RopeEndKind::Bare
        );
        assert_eq!(
            w.rope_path(route).unwrap().spans().len(),
            if kind == RopeEndKind::Bare { 1 } else { 2 }
        );
    }
}
