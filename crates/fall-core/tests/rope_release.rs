#[path = "../examples/fixtures/rope_end.rs"]
mod feed_fixture;
#[path = "../examples/fixtures/rope_release.rs"]
mod fixture;

use fall_core::vec3::Vec3;
use fall_core::world::{PathEnd, PointState, StepError};
use fixture::{H, X, Y, rig};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 5e-13, "{a} vs {b}");
}

#[test]
fn bare_exit_restores_the_mass_share_of_an_independent_rope_on_the_eye() {
    use fall_core::sls::StandardLinearSolid;

    // The main fixture uses binary-exact masses. Add a non-binary share
    // so removing the main rope by subtracting nodal totals loses digits.
    for reverse in [false, true] {
        let fixture::Fixture {
            mut world,
            path,
            at: [_, eye, _],
            ..
        } = rig(reverse, false, true, 1);
        let other = world.add_fixed(-Y).centre();
        let density = 0.0017;
        world
            .add_straight_rope(
                [other, eye],
                1.0,
                density,
                1,
                StandardLinearSolid::from_compliance(0.5, 1.0, 0.05),
            )
            .unwrap();
        world.step(H, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(world.rope_path(path).unwrap().spans().len(), 1);
        let body = world.body(eye.body_id()).unwrap();
        assert_eq!(body.rope_mass_kg, density / 2.0);
        near(body.mass_kg.unwrap(), 2.0 + density / 2.0);
    }
}

#[test]
fn passing_tip_replaces_only_the_eye_and_finishes_the_external_step() {
    for reverse in [false, true] {
        let fixture::Fixture {
            mut world,
            path,
            spans: [tail, receiver],
            at: [tip, draw, outer],
        } = rig(reverse, false, false, 1);
        let forecast = world.predict_rope_end_arrivals(H).unwrap()[0];
        assert_eq!(forecast.offset_s, H / 2.0);
        assert_eq!(forecast.outward_speed_m_s, 8.0);
        let mut calls = 0;
        // Cancel the initial 16 N compression on the tip so it reaches the
        // eye at precisely H/2. Its exit velocity points along +Y.
        world
            .step(H, Vec3::ZERO, |f| {
                calls += 1;
                f.add_force(tip, X * 16.0)
            })
            .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(world.rope_end_events(), &[forecast]);
        assert_eq!(
            forecast.end,
            if reverse {
                PathEnd::Finish
            } else {
                PathEnd::Start
            }
        );
        assert_eq!(world.rope_path(path).unwrap().spans(), &[receiver]);
        assert!(world.guide_sample(path, 0).is_none());
        assert!(world.rope(tail).is_none());
        let remaining = world.rope(receiver).unwrap();
        let mut nodes = [tip, outer];
        let mut origins = [(tail, 0), (receiver, 0)];
        if reverse {
            nodes.reverse();
            origins.reverse();
        }
        assert_eq!(remaining.nodes(), nodes);
        let sections = remaining.material_sections(0).unwrap();
        assert_eq!(
            sections
                .iter()
                .map(|s| s.origin.unwrap())
                .collect::<Vec<_>>(),
            origins
        );
        near(sections.iter().map(|s| s.rest_length_m).sum(), 1.0);
        near(sections.iter().map(|s| s.mass_kg()).sum(), 0.125);
        let cell = world.segment_sample(receiver, 0).unwrap();
        near(cell.rest_length_m, 1.0);
        near(cell.mass_kg, 0.125);
        near(world.body(draw.body_id()).unwrap().rope_mass_kg, 0.0);
        // The surviving 0.984375 m span starts 2 N in compression. Its
        // force on the free tip acts for the remaining H/2 only.
        let m = world.body(tip.body_id()).unwrap().mass_kg.unwrap();
        let v = Y * (0.984375 * 8.0 - 2.0 * H * 0.5 / m) + X * (16.0 * H * 0.5 / m);
        let state = world.attachment_state(tip).unwrap();
        near((state.velocity_m_s - v).length_and_direction().0, 0.0);
        near(
            (state.position_m - v * (H / 2.0)).length_and_direction().0,
            0.0,
        );
        world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(world.rope_end_events(), &[forecast]);
        world.step(H / 100.0, Vec3::ZERO, |_| Ok(())).unwrap();
        assert!(world.rope_end_events().is_empty());
    }
}

#[test]
fn a_multi_element_tail_keeps_every_material_label_and_its_mass() {
    for reverse in [false, true] {
        let fixture::Fixture {
            mut world,
            path,
            spans: [tail, keep],
            at,
        } = rig(reverse, false, true, 4);
        let retired = world.rope(tail).unwrap().nodes()[1..4].to_vec();
        let expected = world.predict_rope_end_arrivals(H).unwrap();
        world.step(H, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(world.rope_end_events(), expected);
        assert_eq!(world.rope_path(path).unwrap().spans(), &[keep]);
        assert!(retired.iter().all(|n| world.body(n.body_id()).is_none()));
        let sections = world.rope(keep).unwrap().material_sections(0).unwrap();
        assert_eq!(sections.len(), 5);
        let labels: Vec<_> = sections
            .iter()
            .filter(|s| s.origin.unwrap().0 == tail)
            .map(|s| s.origin.unwrap().1)
            .collect();
        assert_eq!(labels, [0, 1, 2, 3]);
        for s in sections.iter().filter(|s| s.origin.unwrap().0 == tail) {
            near(s.rest_length_m, 0.125 / 4.0);
        }
        near(
            at.iter()
                .map(|n| world.body(n.body_id()).unwrap().rope_mass_kg)
                .sum(),
            0.125,
        );
    }
}

#[test]
fn a_failed_remainder_rolls_back_the_already_released_clip() {
    let fixture::Fixture {
        mut world,
        path,
        spans,
        at: [tip, _, outer],
    } = rig(false, true, false, 1);
    let target = PointState {
        position_m: X * (0.125 * 0.875),
        velocity_m_s: X * 7.0,
    };
    let before = world.predict_rope_end_arrivals(H).unwrap();
    let run = world.step(H, Vec3::ZERO, |f| {
        f.prescribe_support(tip, target)?;
        f.prescribe_support(outer, target)
    });
    assert_eq!(run, Err(StepError::UndefinedRopeAxis));
    assert_eq!(world.rope_path(path).unwrap().spans(), spans);
    assert!(world.rope_end_events().is_empty());
    assert_eq!(world.predict_rope_end_arrivals(H).unwrap(), before);
    world
        .step(H, Vec3::ZERO, |f| f.prescribe_support(tip, target))
        .unwrap();
    assert_eq!(world.rope_end_events(), before);
    assert_eq!(world.attachment_state(tip), Some(target));
}

#[test]
fn release_on_a_two_draw_route_preserves_the_next_draw_and_total_momentum() {
    use fall_core::sls::StandardLinearSolid;
    use fall_core::world::{RopeEndKind, World};

    // Both draws and both rope ends can move. With no gravity, supports
    // or external forces, the complete system must keep its momentum.
    let mut world = World::new();
    let positions = [
        -X * (0.125 * 0.875),
        Vec3::ZERO,
        Y * (0.4375 * 1.125),
        Y * (0.875 * 1.125),
    ];
    let mut bodies = Vec::new();
    for (i, p) in positions.into_iter().enumerate() {
        let v = X * if i == 0 { 7.0 } else { 0.0 };
        bodies.push(world.add_moving(1.0, p, v).centre());
    }
    let mut spans = Vec::new();
    for (i, r) in [0.125, 0.4375, 0.4375].into_iter().enumerate() {
        let law = StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05);
        spans.push(
            world
                .add_straight_rope([bodies[i], bodies[i + 1]], r, 0.125, 1, law)
                .unwrap(),
        );
    }
    let path = world
        .add_rope_path_with_ends(&spans, [RopeEndKind::Bare, RopeEndKind::Tied])
        .unwrap();
    let momentum = |w: &World| {
        bodies.iter().fold(Vec3::ZERO, |p, at| {
            let b = w.body(at.body_id()).unwrap();
            p + b.centre.velocity_m_s * b.mass_kg.unwrap()
        })
    };
    let before = momentum(&world);
    let h = 0.018;
    let hits = world.predict_rope_end_arrivals(h).unwrap();
    assert_eq!(hits.len(), 1);
    world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(world.rope_end_events(), hits);
    assert_eq!(world.rope_path(path).unwrap().spans(), &spans[1..]);
    assert_eq!(world.guide_sample(path, 0).unwrap().attachment, bodies[2]);
    near((momentum(&world) - before).length_and_direction().0, 0.0);
    near(
        bodies
            .iter()
            .map(|n| world.body(n.body_id()).unwrap().rope_mass_kg)
            .sum(),
        0.125,
    );
}

#[test]
fn release_before_feed_reverses_survives_the_rest_of_the_step() {
    // The full proposal would reverse the feed and finish with less net
    // travel than the initial tail. Only the earlier crossing counts.
    let (mut world, path, spans) =
        feed_fixture::after_pulse(0.0625 + 3.0 / 128.0, [1.1875, 1.0625]);
    let tip = world.rope(spans[0]).unwrap().nodes()[0];
    let initial = world.attachment_state(tip).unwrap().position_m;
    let expected = world.predict_rope_end_arrivals(H).unwrap();
    near(expected[0].offset_s, H / 4.0);
    near(expected[0].outward_speed_m_s, 2.0);
    let target = PointState {
        position_m: -initial * 3.0,
        velocity_m_s: -initial * (4.0 / H),
    };
    world
        .step(H, Vec3::ZERO, |f| f.prescribe_support(tip, target))
        .unwrap();
    assert_eq!(world.rope_end_events(), expected);
    assert_eq!(world.rope_path(path).unwrap().spans(), &[spans[1]]);
    assert_eq!(world.attachment_state(tip).unwrap(), target);
}

#[test]
fn a_release_step_keeps_the_whole_steps_sling_and_plane_impulses() {
    use fall_core::world::{EventSource, Plane};
    let fixture::Fixture {
        mut world,
        at: [tip, _, _],
        ..
    } = rig(false, false, false, 1);
    let z = Vec3::new(0.0, 0.0, 1.0);
    let plane = world.add_plane(Plane::new(-z, z).unwrap());
    let resting = world.add_moving(1.0, -z, Vec3::ZERO);
    let falling = world.add_moving(1.0, -z * (1.0 - 0.75 * H), -z);
    let anchor = world.add_fixed(z);
    let weight = world.add_moving(1.0, z + X, Vec3::ZERO);
    let sling = world
        .add_static_sling([anchor.centre(), weight.centre()], 1.0)
        .unwrap();
    world
        .step(H, Vec3::ZERO, |f| {
            f.add_force(tip, X * 16.0)?;
            f.add_force(weight.centre(), X * 5.0)?;
            f.add_force(resting.centre(), -z * 3.0)
        })
        .unwrap();
    near(world.rope_end_events()[0].offset_s, H / 2.0);
    let impulse = |id| world.body(id).unwrap().constraint_impulse_n_s;
    near(impulse(resting).z, 3.0 * H);
    near(impulse(falling).z, 1.0);
    near(impulse(weight).x, -5.0 * H);
    let load = world.sling(sling).unwrap().load;
    near(load.mean_tension_n, 5.0);
    near(load.impulse_on_a_n_s.x, 5.0 * H);
    let contact = world
        .plane_contacts()
        .iter()
        .find(|c| c.body == resting)
        .unwrap();
    near(contact.impulse_on_body_n_s.z, 3.0 * H);
    let impact = world
        .constraint_events()
        .iter()
        .find(|e| {
            e.source
                == EventSource::Plane {
                    body: falling,
                    plane,
                }
        })
        .unwrap();
    near(impact.offset_s, 0.75 * H);
    near(impact.impulse_n_s.z, 1.0);
}

#[test]
fn separated_prescribed_points_cannot_seat_a_grazing_tip() {
    use fall_core::world::RopeEndKind;
    let (mut world, path, spans) = feed_fixture::after_pulse(0.0625 + 1.0 / 32.0, [1.1875, 1.0625]);
    let hit = world.predict_rope_end_arrivals(H).unwrap()[0];
    assert_eq!(hit.kind, RopeEndKind::Bare);
    assert_eq!(hit.outward_speed_m_s, 0.0);
    assert_eq!(
        world.step(H, Vec3::ZERO, |_| Ok(())),
        Err(StepError::UnresolvedRopePassage)
    );
    assert_eq!(world.rope_path(path).unwrap().spans(), spans);
    assert!(world.rope_end_events().is_empty());
}
