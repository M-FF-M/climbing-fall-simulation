#[path = "../examples/fixtures/terminal_interval.rs"]
mod fixture;
#[path = "../examples/fixtures/terminal_kick.rs"]
#[allow(dead_code)]
mod terminal_kick;

use fall_core::vec3::Vec3;
use fall_core::world::{GuideMesh, PointState, RopeEndKind, StepError};
use fixture::{depleted, internal_extension, spans, trace};
use terminal_kick::{Rig, X};

fn near(got: f64, expected: f64, tolerance: f64) {
    assert!(
        (got - expected).abs() <= tolerance,
        "{got} vs {expected} ± {tolerance}"
    );
}

fn near_vector(got: Vec3, expected: Vec3, tolerance: f64) {
    near((got - expected).length_and_direction().0, 0.0, tolerance);
}

fn momentum(r: &Rig) -> Vec3 {
    [r.tip, r.eye]
        .into_iter()
        .map(|id| {
            let b = r.world.body(id).unwrap();
            b.centre.velocity_m_s * b.mass_kg.unwrap()
        })
        .fold(Vec3::ZERO, |sum, p| sum + p)
}

/// Count unloaded metres by their origin across both spans, including the
/// marked parcels that have already crossed the guide during preparation.
fn marked_lengths(r: &Rig) -> [f64; 2] {
    let ids = spans(r);
    let mut lengths = [0.0; 2];
    for id in ids {
        for section in r.world.rope(id).unwrap().material_sections(0).unwrap() {
            let origin = section.origin.unwrap().0;
            lengths[ids.iter().position(|&id| id == origin).unwrap()] += section.rest_length_m;
        }
    }
    lengths
}

#[test]
fn world_applies_the_same_impulse_feed_heat_and_mass_remap_at_both_ends() {
    for reverse in [false, true] {
        for returning in [false, true] {
            let mut r = depleted(reverse, if returning { 1.001 } else { 1.12 });
            if returning {
                for _ in 0..32 {
                    r.world.step(1e-6, Vec3::ZERO, |_| Ok(())).unwrap();
                }
            }
            let [tail, inner] = spans(&r);
            let far = r.world.rope(inner).unwrap().nodes()[1 - r.side].body_id();
            let initial = r.world.segment_sample(tail, 0).unwrap();
            let previous = r.world.rope_path(r.path).unwrap().passage(0).unwrap();
            let tip_load = Vec3::new(21.0, -9.0, 8.0);
            let eye_load = Vec3::new(-8.0, 12.0, -3.0);
            let accel = r.other_accel() + eye_load / r.world.body(r.eye).unwrap().mass_kg.unwrap()
                - tip_load / r.world.body(r.tip).unwrap().mass_kg.unwrap();
            let h = 1e-6;
            let k = r
                .world
                .predict_terminal_kick(r.path, r.end, h, accel)
                .unwrap();
            assert_eq!(k.duration_s, h);
            assert_eq!(k.outward_travel_m < 0.0, returning);
            let before = momentum(&r);
            let marks = marked_lengths(&r);
            r.world
                .step(h, Vec3::ZERO, |f| {
                    f.add_force(r.eye.centre(), eye_load)?;
                    f.add_force(r.tip.centre(), tip_load)
                })
                .unwrap();
            assert_eq!(r.world.last_step_intervals_s(), &[h]);
            let now = r.world.rope_path(r.path).unwrap().passage(0).unwrap();
            let sign = if reverse { -1.0 } else { 1.0 };
            near(r.feed(), k.outward_speed_m_s, 2e-13);
            near(
                sign * (now.paid_through_m - previous.paid_through_m),
                k.outward_travel_m,
                1e-17,
            );
            near(
                now.friction_loss_j - previous.friction_loss_j,
                k.friction_loss_j,
                1e-16,
            );
            let tip = r.world.body(r.tip).unwrap();
            near_vector(
                (tip.applied_force_n - tip_load) * h,
                k.impulse_on_tip_n_s,
                1e-16,
            );
            let remaining = r.world.segment_sample(tail, 0).unwrap();
            near(
                remaining.rest_length_m,
                initial.rest_length_m - k.outward_travel_m,
                1e-18,
            );
            near(
                remaining.mass_kg,
                initial.mass_kg - fixture::DENSITY * k.outward_travel_m,
                2e-17,
            );
            for (a, b) in marked_lengths(&r).into_iter().zip(marks) {
                near(a, b, 2e-15);
            }
            // External impulse includes the reaction to rope mass captured
            // at the far, fixed endpoint. Forces used in the kick cancel in pairs.
            let fixed = r.world.body(far).unwrap();
            let external = (tip_load + eye_load + fixed.support_reaction_n().unwrap()) * h
                - fixed.constraint_impulse_n_s;
            near_vector(momentum(&r) - before, external, 2e-15);
        }
    }
}

#[test]
fn prescribed_tip_uses_its_chord_velocity_and_records_the_support_reaction() {
    let mut r = fixture::depleted_with_tip(false, 1.12, true);
    let h = 1e-6;
    let start = r.world.body(r.tip).unwrap().centre.position_m;
    let target = start + X * (0.25 * h);
    let chord_speed = (target - start) / h;
    let k = r
        .world
        .predict_terminal_kick(r.path, r.end, h, r.other_accel() - chord_speed / h)
        .unwrap();
    assert_eq!(k.duration_s, h);
    r.world
        .step(h, Vec3::ZERO, |f| {
            f.prescribe_support(
                r.tip.centre(),
                fall_core::world::PointState {
                    position_m: target,
                    velocity_m_s: Vec3::ZERO,
                },
            )
        })
        .unwrap();
    let tip = r.world.body(r.tip).unwrap();
    assert_eq!(tip.centre.position_m, target);
    assert_eq!(tip.centre.velocity_m_s, Vec3::ZERO);
    near_vector(
        tip.support_reaction_n().unwrap() * h,
        -k.impulse_on_tip_n_s,
        1e-16,
    );
    near(r.feed(), k.outward_speed_m_s, 3e-13);
}

#[test]
fn stopping_splits_the_world_step_and_reassesses_the_guide_from_rest() {
    let mut r = depleted(false, 1.001);
    for _ in 0..12 {
        r.world.step(1e-6, Vec3::ZERO, |_| Ok(())).unwrap();
    }
    let h = 4e-6;
    let stop = r
        .world
        .predict_terminal_kick(r.path, r.end, h, r.other_accel())
        .unwrap();
    assert!(stop.duration_s > 0.0 && stop.duration_s < h);
    let mut manual = r.world.clone();
    let mut calls = 0;
    let mut speeds = Vec::new();
    r.world
        .step_sampled(
            h,
            Vec3::ZERO,
            |_| {
                calls += 1;
                Ok(())
            },
            |w| w.rope_path(r.path).unwrap().passage(0).unwrap().speed_m_s,
            &mut speeds,
        )
        .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(speeds[0], 0.0);
    assert!(*speeds.last().unwrap() < 0.0);
    near(r.world.last_step_intervals_s()[0], stop.duration_s, 1e-18);
    for part in [stop.duration_s, h - stop.duration_s] {
        manual.step(part, Vec3::ZERO, |_| Ok(())).unwrap();
    }
    for body in [r.tip, r.eye] {
        assert_eq!(
            manual.body(body).unwrap().centre,
            r.world.body(body).unwrap().centre
        );
    }
    assert_eq!(
        manual.rope_path(r.path).unwrap().passage(0),
        r.world.rope_path(r.path).unwrap().passage(0)
    );
}

#[test]
fn independent_world_trajectories_converge_to_fine_explicit_steps_in_both_directions() {
    for stretch in [1.12, 1.001] {
        let reference = trace(stretch, GuideMesh::Fixed, 80);
        let mut previous = [f64::INFINITY; 4];
        for substeps in [1, 2, 4] {
            let series = trace(stretch, GuideMesh::Adaptive, substeps);
            assert_eq!(series.last().unwrap()[1].is_sign_negative(), stretch < 1.01);
            let mut error = [0.0_f64; 4];
            for (a, b) in series.iter().zip(&reference) {
                for k in 0..4 {
                    error[k] = error[k].max((a[k + 1] - b[k + 1]).abs());
                }
                assert!(a[2] > 0.0);
            }
            for i in 0..4 {
                assert!(error[i] < previous[i], "{error:?} vs {previous:?}");
            }
            previous = error;
        }
        assert!(previous[0] < 0.044 && previous[1] < 0.9e-6 && previous[2] < 0.00029);
        assert!(previous[3] < 2e-8); // integrated retarded extension, metres
    }
}

#[test]
fn a_second_rope_keeps_its_explicit_bending_stability_check() {
    use fall_core::sls::StandardLinearSolid;
    use fall_core::world::RopeMaterial;
    let mut r = depleted(false, 1.12);
    let mut control = r.world.clone();
    let ends = [X * 5.0, X * 6.0].map(|p| r.world.add_fixed(p).centre());
    let material = RopeMaterial::from(StandardLinearSolid::from_compliance(1.0, 1.0, 0.1))
        .with_bending_rigidity(RopeMaterial::REFERENCE_BENDING_N_M2);
    let span = r
        .world
        .add_straight_rope(ends, 1.0, 1.0, 1, material)
        .unwrap();
    let boundary = r
        .world
        .split_rope_piece(span, 0, 15e-6)
        .unwrap()
        .node
        .centre();
    assert!(r.world.name_attachment("marked", boundary));
    let extra_route = r.world.add_rope_path(&[span]).unwrap();
    r.world
        .set_guide_mesh(extra_route, GuideMesh::Adaptive)
        .unwrap();
    let h = 4e-6;
    control.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(control.last_step_intervals_s(), &[h]);
    r.world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    let parts = r.world.last_step_intervals_s();
    assert!(parts.len() > 1 && parts.iter().all(|&part| part > 0.0 && part < h));
    near(parts.iter().sum(), h, 1e-20);
    assert_eq!(r.world.rope(span).unwrap().nodes()[1], boundary);
}

#[test]
fn the_implicit_feed_locates_both_ends_and_moves_the_last_parcel_once() {
    let force = X * 1.0e6;
    for reverse in [false, true] {
        for kind in [RopeEndKind::Tied, RopeEndKind::Blocked, RopeEndKind::Bare] {
            let mut r = fixture::depleted_with_end(reverse, 1.12, false, kind);
            let [tail, inner] = spans(&r);
            let before = r.world.segment_sample(tail, 0).unwrap();
            let marked = marked_lengths(&r);
            let passage = r.world.rope_path(r.path).unwrap().passage(0).unwrap();
            let accel = r.other_accel() - force / r.world.body(r.tip).unwrap().mass_kg.unwrap();
            // Locate the physical boundary from unloaded travel alone. Use a
            // public force forecast, independently of the world's event list.
            let (mut lo, mut hi) = (0.0_f64, 0.001_f64);
            while lo.next_up() < hi {
                let t = lo.midpoint(hi);
                let k = r
                    .world
                    .predict_terminal_kick(r.path, r.end, t, accel)
                    .unwrap();
                if k.outward_travel_m < before.rest_length_m {
                    lo = t
                } else {
                    hi = t
                }
            }
            let forecast = r
                .world
                .predict_terminal_kick(r.path, r.end, hi, accel)
                .unwrap();
            let mut early = r.world.clone();
            early
                .step(0.999 * hi, Vec3::ZERO, |f| {
                    f.add_force(r.tip.centre(), force)
                })
                .unwrap();
            assert!(early.rope_end_events().is_empty());
            assert!(early.segment_sample(tail, 0).unwrap().rest_length_m > 0.0);
            let mut snapshots = Vec::new();
            r.world
                .step_sampled(
                    1.001 * hi,
                    Vec3::ZERO,
                    |f| f.add_force(r.tip.centre(), force),
                    |w| w.clone(),
                    &mut snapshots,
                )
                .unwrap();
            let seat = &snapshots[0];
            let hits = seat.rope_end_events();
            assert_eq!(hits.len(), 1);
            let hit = hits[0];
            near(hit.offset_s, hi, 3e-15);
            assert_eq!(
                (hit.end, hit.kind, hit.clears_guide),
                (r.end, kind, kind == RopeEndKind::Bare)
            );
            let receiver = seat.rope(inner).unwrap().material_sections(0).unwrap();
            let arrived = if reverse {
                receiver.last()
            } else {
                receiver.first()
            }
            .unwrap();
            assert_eq!(arrived.origin, Some((tail, 0)));
            near(arrived.rest_length_m, before.rest_length_m, 1e-18);
            near(arrived.mass_kg(), before.mass_kg, 1e-17);
            // While the parcel drains its material evolves at its last
            // finite strain. Crossing into the new geometry may trigger
            // impact softening, but cannot reset or jump the dashpot strain.
            let fall_core::world::SegmentHistory::PowerLaw(mut state) = before.history else {
                unreachable!()
            };
            let (spring, recovery) = terminal_kick::coefficients();
            recovery.advance(
                &spring,
                &mut state,
                before.strain,
                before.strain,
                hit.offset_s,
            );
            near(
                arrived.history().retarded_strain(),
                state.retarded_strain(),
                1e-12,
            );
            for (id, length) in [tail, inner].into_iter().zip(marked) {
                near(
                    receiver
                        .iter()
                        .filter(|s| s.origin == Some((id, 0)))
                        .map(|s| s.rest_length_m)
                        .sum(),
                    length,
                    1e-15,
                );
            }
            if kind == RopeEndKind::Bare {
                assert_eq!(seat.rope_path(r.path).unwrap().spans(), &[inner]);
                continue;
            }
            assert!(seat.rope_end_is_seated(r.path, r.end));
            let tip = seat.body(r.tip).unwrap();
            let eye = seat.body(r.eye).unwrap();
            assert!(tip.constraint_impulse_n_s.x < 0.0);
            near_vector(
                tip.constraint_impulse_n_s,
                -eye.constraint_impulse_n_s,
                1e-12,
            );
            near(tip.centre.velocity_m_s.x, eye.centre.velocity_m_s.x, 1e-11);
            assert!(
                seat.rope(tail)
                    .unwrap()
                    .material_sections(0)
                    .unwrap()
                    .is_empty()
            );
            assert_eq!(
                seat.body(r.tip).unwrap().centre.position_m,
                seat.body(r.eye).unwrap().centre.position_m
            );
            near(hit.outward_speed_m_s, forecast.outward_speed_m_s, 1e-10);
            let end = seat.rope_path(r.path).unwrap().passage(0).unwrap();
            let sign = if reverse { -1.0 } else { 1.0 };
            near(
                end.paid_through_m - passage.paid_through_m,
                sign * before.rest_length_m,
                1e-16,
            );
            near(
                end.friction_loss_j - passage.friction_loss_j,
                forecast.friction_loss_j,
                1e-12,
            );
            let mut opening = seat.clone();
            opening
                .step(1e-6, Vec3::ZERO, |f| {
                    f.add_force_pair(r.tip.centre(), r.eye.centre(), -force)
                })
                .unwrap();
            assert!(!opening.rope_end_is_seated(r.path, r.end));
            let returned = opening.rope(tail).unwrap().material_sections(0).unwrap();
            assert!(!returned.is_empty());
            assert_eq!(returned[0].origin, arrived.origin);
            let length = opening.segment_sample(tail, 0).unwrap().rest_length_m;
            let paid = opening
                .rope_path(r.path)
                .unwrap()
                .passage(0)
                .unwrap()
                .paid_through_m;
            near(end.paid_through_m - paid, sign * length, 1e-16);
        }
    }
}

#[test]
fn a_seating_impulse_reaches_the_sling_and_respects_the_touching_plane() {
    use fall_core::world::Plane;
    use terminal_kick::Y;
    let mut r = depleted(false, 1.12);
    // The bolt limits rightward eye motion and the plane limits upward
    // motion. Apply a small rightward preload so the sling is already taut
    // when the fast tip arrives. Measure the state at the actual event.
    let eye_position = r.world.body(r.eye).unwrap().centre.position_m;
    let bolt = r.world.add_fixed(eye_position - X).centre();
    let sling = r
        .world
        .add_static_sling([bolt, r.eye.centre()], 1.0)
        .unwrap();
    let plane = r.world.add_plane(Plane::new(eye_position, -Y).unwrap());
    let mut frames = Vec::new();
    r.world
        .step_sampled(
            0.001,
            Vec3::ZERO,
            |f| {
                f.add_force(r.eye.centre(), X * 5000.0)?;
                f.add_force(r.tip.centre(), X * 1.0e6)
            },
            |w| w.clone(),
            &mut frames,
        )
        .unwrap();
    let seat = frames
        .iter()
        .find(|f| f.rope_end_is_seated(r.path, r.end))
        .unwrap();
    let eye = seat.body(r.eye).unwrap();
    let tip = seat.body(r.tip).unwrap();
    near_vector(tip.centre.position_m, eye.centre.position_m, 1e-14);
    near_vector(eye.centre.velocity_m_s, Vec3::ZERO, 1e-11);
    near(tip.centre.velocity_m_s.x, 0.0, 1e-11);
    let support = seat.sling(sling).unwrap().load.impulse_on_a_n_s;
    assert!(support.x > 0.0);
    let wall = seat
        .plane_contacts()
        .iter()
        .find(|c| c.plane == plane && c.body == r.eye)
        .unwrap();
    assert!(wall.impulse_on_body_n_s.y < 0.0);
    // The impulses on the two bodies sum to the two external reactions.
    let all_planes = seat
        .plane_contacts()
        .iter()
        .fold(Vec3::ZERO, |v, c| v + c.impulse_on_body_n_s);
    near_vector(
        tip.constraint_impulse_n_s + eye.constraint_impulse_n_s,
        all_planes - support,
        1e-10,
    );
}

#[test]
fn a_later_infeasible_sling_rolls_back_the_already_sampled_seat() {
    let mut r = depleted(false, 1.12);
    let h = 0.001;
    let force = X * 1.0e6;
    let k = r
        .world
        .predict_terminal_kick(
            r.path,
            r.end,
            h,
            r.other_accel() - force / r.world.body(r.tip).unwrap().mass_kg.unwrap(),
        )
        .unwrap();
    assert!(k.outward_travel_m > fixture::REST);
    let anchors = [X * 5.0, X * 5.1].map(|p| r.world.add_fixed(p).centre());
    r.world.add_static_sling(anchors, 1.0).unwrap();
    let before = r.world.clone();
    let marks = marked_lengths(&r);
    let memory = internal_extension(&r);
    let mut frames = vec![3];
    let sampled_seat = std::cell::Cell::new(false);
    let err = r.world.step_sampled(
        h,
        Vec3::ZERO,
        |f| {
            f.add_force(r.tip.centre(), force)?;
            f.prescribe_support(
                anchors[1],
                PointState {
                    position_m: X * 6.1,
                    velocity_m_s: Vec3::ZERO,
                },
            )
        },
        |w| {
            if w.rope_end_is_seated(r.path, r.end) {
                sampled_seat.set(true)
            }
            4
        },
        &mut frames,
    );
    assert_eq!(err, Err(StepError::UnresolvedSlingConstraint));
    assert!(sampled_seat.get());
    assert_eq!(frames, [3]);
    assert_eq!(
        r.world.last_step_intervals_s(),
        before.last_step_intervals_s()
    );
    for id in [r.tip, r.eye] {
        let b = r.world.body(id).unwrap();
        let old = before.body(id).unwrap();
        assert_eq!(
            (b.centre, b.mass_kg, b.applied_force_n),
            (old.centre, old.mass_kg, old.applied_force_n)
        );
    }
    assert_eq!(
        r.world.rope_path(r.path).unwrap().passage(0),
        before.rope_path(r.path).unwrap().passage(0)
    );
    assert_eq!(marked_lengths(&r), marks);
    assert_eq!(internal_extension(&r), memory);
}
