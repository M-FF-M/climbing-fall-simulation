//! Control the post-split clock with two equally stretched, stationary spans.
//! Constant tension isolates the time-step decision from the fall dynamics.
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{GuideMesh, Plane, RopePathId, StepError, World};

const H: f64 = 10e-6;
const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn advance(w: &mut World, h: f64) -> usize {
    w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    w.last_step_intervals_s().len()
}

fn split(q: f64) -> (World, RopePathId) {
    let mut w = World::new();
    let pts = [-0.0201, 0.0, 0.0201].map(|x| w.add_fixed(X * x).centre());
    // Each parent exceeds two spacings. Its halves have R=5 mm, L=10.05 mm
    // and material force 1010 N. Choose density for the desired child Q.
    let density = H * H * 1010.0 / (q * q * 0.01005 * 0.005);
    let spans = [0, 1].map(|i| {
        let law = StandardLinearSolid::from_compliance(0.001, 1.0, 1.0);
        w.add_straight_rope([pts[i], pts[i + 1]], 0.01, density, 1, law)
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    // Two qualifying sides share the clock. The step that cut them finishes
    // normally. Only the next positive call can be subdivided.
    assert_eq!(advance(&mut w, H), 1);
    for id in spans {
        assert_eq!(w.rope(id).unwrap().nodes().len(), 3);
        assert!((w.segment_sample(id, 0).unwrap().tension_n - 1010.0).abs() < 1e-10);
    }
    (w, path)
}

#[test]
fn uses_child_mass_and_chord_on_both_sides_without_multiplying_the_steps() {
    let (mut below, _) = split(0.0799);
    assert_eq!(advance(&mut below, H), 1);
    // A larger h alone does not start watching an inactive side.
    assert_eq!(advance(&mut below, 2.0 * H), 1);

    let (mut above, path) = split(0.0801);
    assert_eq!(advance(&mut above, H), 2);
    assert_eq!(above.last_step_intervals_s(), [H / 2.0; 2]);
    assert_eq!(advance(&mut above, 2.0 * H), 4);
    assert_eq!(above.last_step_intervals_s().iter().sum::<f64>(), 2.0 * H);
    above.set_guide_mesh(path, GuideMesh::Fixed).unwrap();
    assert_eq!(advance(&mut above, H), 1);
}

#[test]
fn one_millisecond_blocks_use_the_nominal_clock_and_expire_without_a_new_split() {
    let (mut w, _) = split(0.1);
    for _ in 0..100 {
        assert_eq!(advance(&mut w, H), 2);
    }
    // A check with the internal 5 µs step would have seen Q=0.05 and
    // expired too early. The 10 µs nominal step still has Q=0.1.
    // Now request a genuinely finer step. Its Q is below the threshold
    // but we finish the already renewed millisecond first.
    for _ in 0..200 {
        assert_eq!(advance(&mut w, H / 2.0), 2);
    }
    assert_eq!(advance(&mut w, H / 2.0), 1);
}

#[test]
fn one_input_per_nominal_step_and_two_samples_with_the_full_contact_impulse() {
    let (mut w, _) = split(0.1);
    let id = w.add_moving(2.0, Y * (-1.0 + 0.75 * H), -Y);
    w.add_plane(Plane::new(-Y, Y).unwrap());
    let mut calls = 0;
    let mut samples = Vec::new();
    w.step_sampled(
        H,
        Vec3::ZERO,
        |f| {
            calls += 1;
            f.add_force(id.centre(), X * 2.0)
        },
        |w| w.body(id).unwrap().centre.velocity_m_s,
        &mut samples,
    )
    .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(samples.len(), 2);
    assert_eq!(samples[0], X * (0.5 * H) - Y);
    assert!((samples[1].x - H).abs() < 1e-16);
    assert_eq!(w.body(id).unwrap().constraint_impulse_n_s, Y * 2.0);
    assert_eq!(w.constraint_events().len(), 1);
    assert!((w.constraint_events()[0].offset_s - 0.75 * H).abs() < 1e-14);
}

#[test]
fn rejection_and_zero_time_observation_preserve_the_clock_and_last_intervals() {
    let (mut w, _) = split(0.1);
    for _ in 0..199 {
        assert_eq!(advance(&mut w, H / 2.0), 2);
    }
    let previous = w.last_step_intervals_s().to_vec();
    let mut samples = vec![1];
    let result = w.step_sampled(
        H / 2.0,
        Vec3::ZERO,
        |_| Err(StepError::NonFiniteLoad),
        |_| 0,
        &mut samples,
    );
    assert_eq!(result, Err(StepError::NonFiniteLoad));
    assert_eq!(samples, [1]);
    assert_eq!(advance(&mut w, 0.0), 2);
    assert_eq!(w.last_step_intervals_s(), previous);
    assert_eq!(advance(&mut w, H / 2.0), 2);
    assert_eq!(advance(&mut w, H / 2.0), 1);
}

#[test]
fn loaded_cut_at_the_harness_leaves_the_guide_clock_alone() {
    use fall_core::world::PointState;
    let mut w = World::new();
    let [anchor, eye, end] = [-0.01, 0.0, 0.02].map(|x| w.add_fixed(X * x).centre());
    let law = || StandardLinearSolid::from_compliance(0.001, 1.0, 1.0);
    let incoming = w
        .add_straight_rope([anchor, eye], 0.01, 0.2, 1, law())
        .unwrap();
    let outgoing = w
        .add_straight_rope([eye, end], 0.02, 0.2, 2, law())
        .unwrap();
    w.add_rope_path(&[incoming, outgoing]).unwrap();
    // Only the outer piece extends. Its child has Q above 0.08, but
    // neither child touches the guide at the start of this span.
    w.step(H, Vec3::ZERO, |f| {
        f.prescribe_support(
            end,
            PointState {
                position_m: X * 0.0301,
                velocity_m_s: Vec3::ZERO,
            },
        )
    })
    .unwrap();
    assert_eq!(w.rope(outgoing).unwrap().nodes().len(), 4);
    assert!(w.segment_sample(outgoing, 2).unwrap().tension_n > 1000.0);
    assert_eq!(advance(&mut w, H), 1);
}

#[test]
fn a_released_eye_clears_its_window_in_either_direction() {
    use fall_core::world::{PointState, RopeEndKind};

    for reverse in [false, true] {
        let mut w = World::new();
        // Stretch the receiver during the first drift, leaving a short
        // unloaded bare tail. It will run through during the first half step.
        let tail = 5e-6;
        let tip = w.add_moving(0.01, -X * tail, Vec3::ZERO).centre();
        let [eye, end] = [0.0, 0.01].map(|x| w.add_fixed(X * x).centre());
        let mut spans = [([tip, eye], tail), ([eye, end], 0.01)].map(|(mut ends, rest)| {
            if reverse {
                ends.reverse();
            }
            let law = StandardLinearSolid::from_compliance(0.001, 1.0, 1.0);
            w.add_straight_rope(ends, rest, 0.2, 1, law).unwrap()
        });
        let mut kinds = [RopeEndKind::Bare, RopeEndKind::Tied];
        if reverse {
            spans.reverse();
            kinds.reverse();
        }
        let path = w.add_rope_path_with_ends(&spans, kinds).unwrap();
        w.step(H, Vec3::ZERO, |f| {
            f.prescribe_support(
                end,
                PointState {
                    position_m: X * 0.0201,
                    velocity_m_s: Vec3::ZERO,
                },
            )
        })
        .unwrap();
        assert_eq!(advance(&mut w, H), 3);
        assert!(w.rope_end_events()[0].clears_guide);
        assert_eq!(w.rope_path(path).unwrap().spans().len(), 1);
        assert_eq!(w.last_step_intervals_s()[2], H / 2.0);
        // No other eye exists to justify keeping the next 99 pairs.
        assert_eq!(advance(&mut w, H), 1);
    }
}

#[test]
fn failure_in_the_second_half_discards_the_first_half_and_its_sample() {
    let (mut w, _) = split(0.1);
    // The free point reaches a representable coordinate at H/2 only.
    let x = f64::MAX - 0.75 * H * 1e308;
    let id = w.add_moving(1.0, X * x, X * 1e308);
    let mut samples = Vec::new();
    let result = w.step_sampled(
        H,
        Vec3::ZERO,
        |_| Ok(()),
        |w| w.body(id).unwrap().centre.position_m.x,
        &mut samples,
    );
    assert_eq!(result, Err(StepError::NonFiniteMotion));
    assert!(samples.is_empty());
    assert_eq!(w.body(id).unwrap().centre.position_m.x, x);
    assert_eq!(w.last_step_intervals_s(), [H]);
    w.remove_body(id).unwrap();
    assert_eq!(advance(&mut w, H), 2);
}
