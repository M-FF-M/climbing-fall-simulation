#[path = "../examples/fixtures/rope_end.rs"]
mod fixture;

use RopeEndKind::{Bare, Blocked, Tied};
use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    GuideFriction, PathEnd, RopeEndKind, RopeId, RopeMaterial, RopePathId, StepError, World,
};
use std::f64::consts::FRAC_PI_2;

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const H: f64 = 1.0 / 32.0;

fn near(got: f64, expected: f64) {
    assert!((got - expected).abs() < 3e-13, "{got} vs {expected}");
}

fn law() -> StandardLinearSolid {
    StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05)
}

/// Oriented straight spans with prescribed end positions and free interior
/// nodes. Supply unloaded length, initial stretch and piece count per span.
fn line(
    w: &mut World,
    specs: &[(f64, f64, usize)],
    kinds: [RopeEndKind; 2],
) -> (RopePathId, Vec<RopeId>) {
    let mut a = w.add_fixed(Vec3::ZERO).centre();
    let mut x = 0.0;
    let mut spans = Vec::new();
    for &(r, stretch, n) in specs {
        x += r * stretch;
        let b = w.add_fixed(X * x).centre();
        spans.push(w.add_straight_rope([a, b], r, 0.125, n, law()).unwrap());
        a = b;
    }
    (w.add_rope_path_with_ends(&spans, kinds).unwrap(), spans)
}

#[test]
fn both_ends_are_kept_even_on_a_path_without_guides() {
    let mut w = World::new();
    let (path, _) = line(&mut w, &[(1.0, 1.0, 3)], [Blocked, Bare]);
    assert_eq!(w.rope_path(path).unwrap().ends(), [Blocked, Bare]);
    let a = w.add_fixed(X).centre();
    let b = w.add_fixed(Y).centre();
    let span = w.add_straight_rope([a, b], 1.0, 0.125, 1, law()).unwrap();
    let old = w.add_rope_path(&[span]).unwrap();
    assert_eq!(w.rope_path(old).unwrap().ends(), [Tied, Tied]);
    for h in [0.0, 1.0] {
        assert!(w.predict_rope_end_arrivals(h).unwrap().is_empty());
    }
    for h in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            w.predict_rope_end_arrivals(h),
            Err(StepError::InvalidDuration)
        );
    }
}

#[test]
fn known_constant_feed_reaches_the_tip_at_the_inclusive_step_boundary() {
    let (mut w, path, spans) = fixture::after_pulse(0.125, [0.875; 2]);
    let start = w.rope_path(path).unwrap().passage(0).unwrap();
    assert_eq!(start.speed_m_s, 4.0);
    assert_eq!(start.paid_through_m, 0.0625);
    let t = 0.0625_f64 / 4.0; // 62.5 mm of tail still upstream
    assert!(
        w.predict_rope_end_arrivals(t.next_down())
            .unwrap()
            .is_empty()
    );
    let arrivals = w.predict_rope_end_arrivals(t).unwrap();
    assert_eq!(w.predict_rope_end_arrivals(2.0 * t).unwrap(), arrivals);
    let [hit] = arrivals.as_slice() else {
        panic!("expected one arrival")
    };
    assert_eq!(
        (hit.path, hit.end, hit.kind, hit.guide_index),
        (path, PathEnd::Start, Bare, 0)
    );
    assert_eq!(hit.offset_s, t);
    assert_eq!(hit.outward_speed_m_s, 4.0);
    assert_eq!(w.rope_path(path).unwrap().passage(0).unwrap(), start);
    assert_eq!(w.segment_sample(spans[0], 0).unwrap().rest_length_m, 0.0625);
    w.step(t / 8.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(
        w.predict_rope_end_arrivals(t).unwrap()[0].offset_s,
        t * 7.0 / 8.0
    );
}

#[test]
fn reversal_hits_on_the_way_out_even_when_the_net_feed_is_too_short() {
    let tail = 3.0 / 128.0;
    let (w, path, _) = fixture::after_pulse(0.0625 + tail, [1.1875, 1.0625]);
    // Frozen loads give du/dt = −256 m/s² until stopping, then −1792/9.
    // q(1/128 s) = 4/128 − 128/128² = 3/128 m. The later return
    // crossing of the same coordinate cannot supersede the first arrival.
    let t = 1.0 / 128.0;
    assert!(w.predict_rope_end_arrivals(t * 0.99).unwrap().is_empty());
    for h in [t, 1.0 / 64.0, H] {
        let arrivals = w.predict_rope_end_arrivals(h).unwrap();
        assert_eq!(arrivals.len(), 1);
        assert_eq!(arrivals[0].path, path);
        near(arrivals[0].offset_s, t);
        near(arrivals[0].outward_speed_m_s, 2.0);
    }
    let net = 1.0 / 32.0 - 0.5 * (1792.0 / 9.0) * (H - 1.0 / 64.0).powi(2);
    assert!(net < tail);
}

#[test]
fn a_grazing_tip_arrives_at_rest_and_a_longer_tail_stays_threaded() {
    let peak = 1.0 / 32.0;
    let (w, _, _) = fixture::after_pulse(0.0625 + peak, [1.1875, 1.0625]);
    for h in [1.0 / 64.0, H] {
        let hit = w.predict_rope_end_arrivals(h).unwrap()[0];
        assert_eq!(hit.offset_s, 1.0 / 64.0);
        assert_eq!(hit.outward_speed_m_s, 0.0);
    }
    // An exactly representable increment also preserves the prescribed
    // tensions. Less than one additional nanometre is enough to miss the eye.
    let (longer, _, _) = fixture::after_pulse(0.0625 + peak + 2.0_f64.powi(-30), [1.1875, 1.0625]);
    assert!(longer.predict_rope_end_arrivals(H).unwrap().is_empty());
}

#[test]
fn an_already_moving_rope_can_accelerate_further_before_arrival() {
    let tail = 0.0625;
    let (w, _, _) = fixture::after_pulse(0.0625 + tail, [1.0625, 1.1875]);
    let acceleration = 14.0 / (0.0625 * 1.125);
    let speed = (16.0_f64 + 2.0 * acceleration * tail).sqrt();
    let t = (speed - 4.0) / acceleration;
    let hit = w.predict_rope_end_arrivals(H).unwrap()[0];
    near(hit.offset_s, t);
    near(hit.outward_speed_m_s, speed);
}

#[test]
fn the_return_leg_must_take_back_its_entire_initial_inward_excursion() {
    let (w, _, _) = fixture::after_pulse(31.0 / 32.0, [1.1875, 1.0625]);
    // The short right span gained 62.5 mm in the setup. It gains a further
    // 31.25 mm before reversal, then loses all 125 mm from rest.
    let acceleration: f64 = 1792.0 / 9.0;
    let after_stop = (2.0 * 0.125 / acceleration).sqrt();
    let arrivals = w.predict_rope_end_arrivals(1.0 / 16.0).unwrap();
    assert_eq!(arrivals.len(), 1);
    let hit = arrivals[0];
    assert_eq!((hit.end, hit.kind), (PathEnd::Finish, Blocked));
    near(hit.offset_s, 1.0 / 64.0 + after_stop);
    near(hit.outward_speed_m_s, acceleration * after_stop);
}

#[test]
fn accelerating_from_rest_gives_the_same_relative_arrival_on_a_moving_draw() {
    let simulate = |boost| {
        let mut w = World::new();
        let tail = 1.0 / 32.0;
        let [a, g, b] = [
            -X * (tail * 1.0625),
            Vec3::ZERO,
            Y * ((1.0 - tail) * 1.1875),
        ]
        .map(|p| w.add_moving(1.0, p, boost).centre());
        let spans = [([a, g], tail), ([g, b], 1.0 - tail)]
            .map(|(ends, r)| w.add_straight_rope(ends, r, 0.125, 1, law()).unwrap());
        let path = w.add_rope_path_with_ends(&spans, [Bare, Tied]).unwrap();
        let mu = 1.25_f64.ln() / FRAC_PI_2;
        w.set_guide_friction(path, 0, GuideFriction::new(mu, mu).unwrap())
            .unwrap();
        let acceleration: f64 = 14.0 / (0.0625 * 1.125);
        let expected = (2.0 * tail / acceleration).sqrt();
        let hit = w.predict_rope_end_arrivals(H).unwrap()[0];
        near(hit.offset_s, expected);
        near(hit.outward_speed_m_s, expected * acceleration);
        w.step(H / 32.0, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_ne!(w.attachment_state(g).unwrap().velocity_m_s, boost);
        w.predict_rope_end_arrivals(H).unwrap()[0]
    };
    let a = simulate(Vec3::ZERO);
    let b = simulate(Vec3::new(2.0, -3.0, 4.0));
    near(a.offset_s, b.offset_s);
    near(a.outward_speed_m_s, b.outward_speed_m_s);
}

#[test]
fn reaching_the_last_mesh_piece_is_distinct_from_reaching_the_end() {
    let mut w = World::new();
    let (p, spans) = line(
        &mut w,
        &[(0.125, 0.875, 4), (0.875, 1.125, 1)],
        [Bare, Tied],
    );
    let m = 0.5 * 0.125 * (0.125 / 4.0 + 0.875);
    let acceleration: f64 = 16.0 / m;
    let half = (0.0625 / acceleration).sqrt();
    assert!(w.predict_rope_end_arrivals(half).unwrap().is_empty());
    let hit = w.predict_rope_end_arrivals(H).unwrap()[0];
    assert_eq!(hit.path, p);
    near(hit.offset_s, 0.125 / (acceleration * H));
    // An attachment to an interior material point intercepts the tail.
    let knot = w.rope(spans[0]).unwrap().nodes()[1];
    let anchor = w.add_fixed(Y).centre();
    w.add_static_sling([knot, anchor], 2.0).unwrap();
    assert!(w.predict_rope_end_arrivals(H).unwrap().is_empty());
}

#[test]
fn outer_visits_are_ordered_by_time_and_simultaneous_events_are_retained() {
    let mut w = World::new();
    let (a, _) = line(
        &mut w,
        &[(0.125, 0.875, 1), (0.75, 1.125, 1), (0.125, 0.875, 1)],
        [Bare, Blocked],
    );
    let (b, _) = line(
        &mut w,
        &[(0.0625, 0.875, 1), (0.9375, 1.125, 1)],
        [Tied, Bare],
    );
    let hits = w.predict_rope_end_arrivals(H).unwrap();
    assert_eq!(hits.len(), 3);
    assert!(hits[0].offset_s < hits[1].offset_s);
    assert_eq!(hits[1].offset_s, hits[2].offset_s);
    let labels: Vec<_> = hits
        .iter()
        .map(|e| (e.path, e.end, e.guide_index, e.kind))
        .collect();
    assert_eq!(
        labels,
        [
            (b, PathEnd::Start, 0, Tied),
            (a, PathEnd::Start, 0, Bare),
            (a, PathEnd::Finish, 1, Blocked)
        ]
    );
    // Both guides withdraw from the middle span. Neither tip reaches an eye.
    let mut interior = World::new();
    line(
        &mut interior,
        &[(0.4375, 1.125, 1), (0.125, 0.875, 1), (0.4375, 1.125, 1)],
        [Bare; 2],
    );
    assert!(interior.predict_rope_end_arrivals(H).unwrap().is_empty());
}

#[test]
fn a_slack_tip_at_the_guide_in_space_stays_threaded() {
    let mut w = World::new();
    let [a, g, b] = [Vec3::ZERO, Vec3::ZERO, Y * 0.75].map(|p| w.add_moving(0.001, p, X).centre());
    let spans = [[a, g], [g, b]].map(|ends| {
        let recovery = Retardation::new(30000.0, 1.0, 2.0).with_impact_softening(500.0, 7000.0);
        let law = RopeMaterial::with_compression(PowerLawRope::new(8000.0, 1.25), recovery, 0.0)
            .with_bending_rigidity(0.0);
        w.add_straight_rope(ends, 1.0, 0.064, 1, law).unwrap()
    });
    let p = w.add_rope_path_with_ends(&spans, [Bare; 2]).unwrap();
    for _ in 0..5 {
        assert!(w.predict_rope_end_arrivals(H).unwrap().is_empty());
        w.step(H, Vec3::ZERO, |_| Ok(())).unwrap();
    }
    assert_eq!(w.attachment_state(a), w.attachment_state(g));
    assert_eq!(w.rope_path(p).unwrap().spans(), spans);
    assert_eq!(w.segment_sample(spans[0], 0).unwrap().rest_length_m, 1.0);
}
