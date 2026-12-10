#[path = "../examples/fixtures/rope_end.rs"]
mod feed;
#[path = "../examples/fixtures/rope_seat.rs"]
mod fixture;

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{PathEnd, PointState, RopeEndKind, StepError, World};
use fixture::{H, X, Y};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 3e-12, "{a} vs {b}");
}
fn target(p: Vec3) -> PointState {
    PointState {
        position_m: p,
        velocity_m_s: Vec3::ZERO,
    }
}

#[test]
fn subthreshold_pull_holds_and_overload_opens_a_material_tail() {
    for (reverse, kind) in [(false, RopeEndKind::Tied), (true, RopeEndKind::Blocked)] {
        let setup = fixture::loaded(reverse, kind, 4);
        let end = if reverse {
            PathEnd::Finish
        } else {
            PathEnd::Start
        };
        let [tip, eye, _] = setup.at;
        let [tail, inner] = setup.spans;
        for pull in [0.0, 12.0, 32.0, 48.0] {
            let mut w = setup.world.clone();
            let guide = w.guide_sample(setup.path, 0).unwrap();
            for s in guide.strands {
                near(s.tension_n, 32.0);
            }
            let h = 0.001;
            w.step(h, Vec3::ZERO, |f| f.add_force(tip, -X * pull))
                .unwrap();
            let excess = (pull - 32.0).max(0.0);
            let gap = excess * h * h / 0.03;
            near(w.attachment_state(tip).unwrap().position_m.x, -gap);
            assert_eq!(w.rope_end_is_seated(setup.path, end), pull <= 32.0);
            near(
                -w.body(tip.body_id()).unwrap().constraint_impulse_n_s.x / h,
                (32.0 - pull).max(0.0),
            );
            near(
                w.body(eye.body_id()).unwrap().constraint_impulse_n_s.x / h,
                (32.0 - pull).max(0.0),
            );
            let remaining = w.segment_sample(inner, 0).unwrap();
            let q = gap / (1.25 + gap);
            near(remaining.rest_length_m, 1.0 - q);
            if gap == 0.0 {
                assert!(
                    w.rope(tail)
                        .unwrap()
                        .material_sections(0)
                        .unwrap()
                        .is_empty()
                );
                assert!(w.predict_rope_end_arrivals(h).unwrap().is_empty());
            } else {
                let grown = w.segment_sample(tail, 0).unwrap();
                near(grown.rest_length_m, q);
                near(grown.mass_kg + remaining.mass_kg, 0.125);
                near(grown.strain, remaining.strain);
                let x = w.rope(tail).unwrap().material_sections(0).unwrap();
                assert_eq!(x[0].origin.unwrap().0, tail);
                near(
                    w.rope_path(setup.path)
                        .unwrap()
                        .passage(0)
                        .unwrap()
                        .speed_m_s,
                    if reverse { q / h } else { -q / h },
                );
                w.step(0.00001, Vec3::ZERO, |f| f.add_force(tip, -X * pull))
                    .unwrap();
                assert!(!w.rope_end_is_seated(setup.path, end));
            }
        }
    }
}

#[test]
fn a_grazing_tip_can_hold_then_retreat_or_pass_from_rest() {
    let (mut world, path, spans) = feed::after_pulse(0.0625 + 1.0 / 32.0, [1.1875, 1.0625]);
    let tip = world.rope(spans[0]).unwrap().nodes()[0];
    world
        .step(H / 2.0, Vec3::ZERO, |f| {
            f.prescribe_support(tip, target(Vec3::ZERO))
        })
        .unwrap();
    assert_eq!(world.rope_end_events().len(), 1);
    near(world.rope_end_events()[0].outward_speed_m_s, 0.0);
    assert!(!world.rope_end_events()[0].clears_guide);
    let eye = world.rope_end_events()[0].guide;
    assert!(world.rope_end_is_seated(path, PathEnd::Start));
    let last = world.rope_path(path).unwrap().passage(0).unwrap();
    near(last.friction_loss_j, 2.0 * 1.125 / 32.0);
    near(last.paid_through_m, 0.0625 + 1.0 / 32.0);
    world.step(H / 16.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(world.rope_end_events().is_empty());
    for sign in [-1.0, 1.0] {
        let mut w = world.clone();
        let t = target(X * (0.001 * sign));
        w.step(0.001, Vec3::ZERO, |f| f.prescribe_support(tip, t))
            .unwrap();
        assert_eq!(w.attachment_state(tip), Some(t));
        assert!(!w.rope_end_is_seated(path, PathEnd::Start));
        if sign < 0.0 {
            assert_eq!(w.rope_path(path).unwrap().spans(), spans);
            assert!(w.segment_sample(spans[0], 0).unwrap().rest_length_m > 0.0);
        } else {
            assert_eq!(w.rope_path(path).unwrap().spans(), &[spans[1]]);
            assert_eq!(w.rope_end_events()[0].offset_s, 0.0);
            assert!(w.rope_end_events()[0].clears_guide);
            assert_eq!(w.rope_end_events()[0].guide, eye);
        }
    }
}

#[test]
fn a_moving_draw_takes_the_opposite_impact_and_can_release_the_stop() {
    let mut w = World::new();
    let boost = Y * 0.5;
    let a = w
        .add_moving(1.0, -X * (0.125 * 0.875), boost + X * 3.5)
        .centre();
    let g = w.add_moving(2.0, Vec3::ZERO, boost).centre();
    let b = w.add_moving(3.0, Y * (0.875 * 1.125), boost).centre();
    let spans = [([a, g], 0.125), ([g, b], 0.875)].map(|(ends, r)| {
        w.add_straight_rope(
            ends,
            r,
            0.25,
            1,
            StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05),
        )
        .unwrap()
    });
    let p = w
        .add_rope_path_with_ends(&spans, [RopeEndKind::Blocked, RopeEndKind::Tied])
        .unwrap();
    let momentum = |w: &World| {
        [a, g, b].iter().fold(Vec3::ZERO, |sum, at| {
            let body = w.body(at.body_id()).unwrap();
            sum + body.centre.velocity_m_s * body.mass_kg.unwrap()
        })
    };
    let before = momentum(&w);
    assert_eq!(w.predict_rope_end_arrivals(H).unwrap()[0].offset_s, H);
    w.step(H, Vec3::ZERO, |f| {
        f.add_force_pair(a, g, X * 16.0)?;
        f.add_force_pair(b, g, Y * 16.0)
    })
    .unwrap();
    assert!(w.rope_end_is_seated(p, PathEnd::Start));
    let states = [a, g].map(|at| w.attachment_state(at).unwrap());
    near(
        (states[0].velocity_m_s - states[1].velocity_m_s)
            .length_and_direction()
            .0,
        0.0,
    );
    assert_eq!(states[0].position_m, states[1].position_m);
    near((momentum(&w) - before).length_and_direction().0, 0.0);
    let impulses = [a, g].map(|at| w.body(at.body_id()).unwrap().constraint_impulse_n_s);
    near((impulses[0] + impulses[1]).length_and_direction().0, 0.0);
    assert!(impulses[0].x < 0.0);
    // Cancel the compressed interior strand to isolate horizontal retreat.
    w.step(0.001, Vec3::ZERO, |f| {
        f.add_force_pair(a, g, -X * 4.0)?;
        f.add_force_pair(g, b, Y * 2.0)
    })
    .unwrap();
    assert!(!w.rope_end_is_seated(p, PathEnd::Start));
    near((momentum(&w) - before).length_and_direction().0, 0.0);
}

#[test]
fn a_prescribed_tip_can_push_a_moving_draw_and_an_incompatible_drive_rolls_back() {
    for moving in [true, false] {
        let mut w = World::new();
        let a = w.add_fixed(-X * (0.125 * 0.875)).centre();
        let g = if moving {
            w.add_moving(2.0, Vec3::ZERO, Vec3::ZERO)
        } else {
            w.add_fixed(Vec3::ZERO)
        }
        .centre();
        let b = w.add_fixed(X * (0.875 * 1.125)).centre();
        let spans = [([a, g], 0.125), ([g, b], 0.875)].map(|(ends, r)| {
            w.add_straight_rope(
                ends,
                r,
                0.25,
                1,
                StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05),
            )
            .unwrap()
        });
        let path = w
            .add_rope_path_with_ends(&spans, [RopeEndKind::Tied; 2])
            .unwrap();
        w.step(H, Vec3::ZERO, |f| {
            f.prescribe_support(
                a,
                PointState {
                    position_m: Vec3::ZERO,
                    velocity_m_s: X * 3.5,
                },
            )?;
            f.add_force(g, -X * 32.0)
        })
        .unwrap();
        assert!(w.rope_end_is_seated(path, PathEnd::Start));
        if moving {
            near(w.attachment_state(g).unwrap().velocity_m_s.x, 3.5);
            assert!(w.body(g.body_id()).unwrap().constraint_impulse_n_s.x > 0.0);
        } else {
            let before = w.rope_end_events().to_vec();
            let passage = w.rope_path(path).unwrap().passage(0);
            assert_eq!(
                w.step(0.001, Vec3::ZERO, |f| f
                    .prescribe_support(a, target(X * 0.001))),
                Err(StepError::UnresolvedRopePassage)
            );
            assert_eq!(w.rope_end_events(), before);
            assert_eq!(w.rope_path(path).unwrap().passage(0), passage);
            assert!(w.rope_end_is_seated(path, PathEnd::Start));
            w.step(0.001, Vec3::ZERO, |f| {
                f.prescribe_support(a, target(-X * 0.001))
            })
            .unwrap();
            assert!(w.segment_sample(spans[0], 0).unwrap().rest_length_m > 0.0);
        }
    }
}

#[test]
fn a_taut_sling_bears_the_load_of_a_stop_pressed_against_its_draw() {
    let mut w = World::new();
    let a = w.add_moving(0.03, -X * (0.125 * 0.875), X * 7.0).centre();
    let g = w.add_moving(2.0, Vec3::ZERO, Vec3::ZERO).centre();
    let b = w.add_fixed(X * (0.875 * 1.125)).centre();
    let anchor = w.add_fixed(-X).centre();
    let sling = w.add_static_sling([anchor, g], 1.0).unwrap();
    let spans = [([a, g], 0.125), ([g, b], 0.875)].map(|(ends, r)| {
        w.add_straight_rope(
            ends,
            r,
            0.125,
            1,
            StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05),
        )
        .unwrap()
    });
    let path = w
        .add_rope_path_with_ends(&spans, [RopeEndKind::Blocked, RopeEndKind::Tied])
        .unwrap();
    w.step(H, Vec3::ZERO, |f| f.add_force(a, X * 16.0)).unwrap();
    let h = 0.001;
    w.step(h, Vec3::ZERO, |f| {
        f.add_force(a, X * 5.0)?;
        f.prescribe_support(b, target(X * 1.25))
    })
    .unwrap();
    // Both strands pull at 32 N. The additional 5 N push needs a
    // 37 N reaction from the eye, passed on to the sling and its bolt.
    w.step(h, Vec3::ZERO, |f| f.add_force(a, X * 5.0)).unwrap();
    assert!(w.rope_end_is_seated(path, PathEnd::Start));
    near(w.attachment_state(g).unwrap().position_m.x, 0.0);
    near(w.attachment_state(a).unwrap().position_m.x, 0.0);
    near(w.sling(sling).unwrap().load.mean_tension_n, 37.0);
    near(
        -w.body(a.body_id()).unwrap().constraint_impulse_n_s.x / h,
        37.0,
    );
    near(
        w.body(anchor.body_id()).unwrap().constraint_impulse_n_s.x / h,
        37.0,
    );
}

#[test]
fn newly_exposed_power_law_material_keeps_its_softening_and_retarded_strain() {
    use fall_core::power_law::{PowerLawRope, Retardation};
    use fall_core::world::RopeMaterial;
    let mut w = World::new();
    let [a, g, b] =
        [-X * (0.125 * 0.875), Vec3::ZERO, Y * (0.875 * 1.125)].map(|p| w.add_fixed(p).centre());
    let spans = [([a, g], 0.125), ([g, b], 0.875)].map(|(ends, r)| {
        let recovery = Retardation::new(1_000.0, 0.3, 1.0).with_impact_softening(24.0, 500.0);
        let law = RopeMaterial::with_compression(PowerLawRope::new(128.0, 1.0), recovery, 0.0);
        w.add_straight_rope(ends, r, 0.25, 1, law).unwrap()
    });
    let path = w
        .add_rope_path_with_ends(&spans, [RopeEndKind::Tied; 2])
        .unwrap();
    w.step(H, Vec3::ZERO, |f| {
        f.prescribe_support(a, target(Vec3::ZERO))
    })
    .unwrap();
    assert!(w.rope_end_is_seated(path, PathEnd::Start));
    w.step(0.001, Vec3::ZERO, |f| {
        f.prescribe_support(b, target(Y * 1.25))
    })
    .unwrap();
    w.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
    let mut held = w.clone();
    held.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
    w.step(0.001, Vec3::ZERO, |f| {
        f.prescribe_support(a, target(-X * 0.0005))
    })
    .unwrap();
    let expected = held.rope(spans[1]).unwrap().material_sections(0).unwrap();
    let mut mass = 0.0;
    for id in spans {
        for section in w.rope(id).unwrap().material_sections(0).unwrap() {
            let original = expected
                .iter()
                .find(|s| s.origin == section.origin)
                .unwrap();
            let state = section.history();
            assert!(state.is_softened());
            assert!(state.retarded_strain() > 0.0);
            near(
                state.retarded_strain(),
                original.history().retarded_strain(),
            );
            mass += section.mass_kg();
        }
    }
    near(mass, 0.25);
}
