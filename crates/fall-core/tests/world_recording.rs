#[path = "../examples/fixtures/rope_release.rs"]
mod release;

use fall_core::vec3::Vec3;
use fall_core::world::recording::{WorldEvent, WorldRecorder};
use fall_core::world::{EventSource, Plane, StepError, World};
use release::{H, X, Y};

#[test]
fn recording_less_often_preserves_between_frame_catches_and_peaks() {
    let run = |stride| {
        let mut world = World::new();
        let anchor = world.add_fixed(Y);
        let moving = world.add_moving(1.0, Y + X * 0.985, X);
        let sling = world
            .add_static_sling([anchor.centre(), moving.centre()], 1.0)
            .unwrap();
        let falling = world.add_moving(2.0, Y * 0.025, -Y);
        let floor = world.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
        let mut rec = WorldRecorder::new(&world, 0.01, stride).unwrap();
        let initial = rec.sample(&world);
        let mut samples = vec![initial];
        for _ in 0..6 {
            if let Some(frame) = rec.step(&mut world, Vec3::ZERO, |_| Ok(())).unwrap() {
                samples.push(frame);
            }
        }
        let first = &samples[0].slings[0];
        let last = &samples.last().unwrap().slings[0];
        assert_eq!(first.id, sling);
        assert_eq!(last.ends, first.ends);
        assert_ne!(first.centreline_m, last.centreline_m);
        assert_eq!(last.centreline_m.last(), Some(&(X + Y)));
        let [
            (t1, WorldEvent::Contact(catch)),
            (t2, WorldEvent::Contact(landing)),
        ] = rec.events()
        else {
            panic!("expected sling catch followed by landing")
        };
        assert!((t1 - 0.015).abs() < 1e-14);
        assert!((t2 - 0.025).abs() < 1e-14);
        assert_eq!(catch.source, EventSource::Sling(sling));
        assert_eq!(
            landing.source,
            EventSource::Plane {
                plane: floor,
                body: falling
            }
        );
        assert_eq!(landing.impulse_n_s, Y * 2.0);
        let peak = rec.peaks().sling_mean_tension_n.unwrap();
        assert_eq!(peak.source, sling);
        assert_eq!(peak.time_s, 0.02);
        assert!((peak.value - 100.0).abs() < 1e-12);
        let largest_saved = samples
            .iter()
            .map(|f| f.slings[0].load.mean_tension_n)
            .fold(0.0, f64::max);
        (
            rec.peaks().clone(),
            rec.events().to_vec(),
            samples.len(),
            largest_saved,
        )
    };
    let a = run(1);
    let b = run(3);
    assert_eq!((&a.0, &a.1), (&b.0, &b.1));
    assert_eq!((a.2, b.2), (7, 3));
    assert!(a.3 > 99.0 && b.3 == 0.0);
}

#[test]
fn released_clip_identifies_the_eye_even_after_the_span_retires() {
    for reverse in [false, true] {
        let release::Fixture {
            mut world,
            path,
            spans: [tail, receiver],
            at: [tip, draw, _],
        } = release::rig(reverse, false, false, 1);
        let mut rec = WorldRecorder::new(&world, H, 5).unwrap();
        let before = rec.sample(&world);
        let short = before.spans.iter().find(|s| s.id == tail).unwrap();
        assert_eq!(short.pieces[0].as_ref().unwrap().rest_length_m, 0.125);
        assert_eq!(before.paths[0].id, path);
        assert_eq!(before.paths[0].guides, [draw]);
        assert!(
            rec.step(&mut world, Vec3::ZERO, |f| f.add_force(tip, X * 16.0))
                .unwrap()
                .is_none()
        );
        let after = rec.sample(&world);
        assert_eq!(after.paths[0].spans, [receiver]);
        assert!(after.paths[0].guides.is_empty());
        assert!(!after.spans.iter().any(|s| s.id == tail));
        assert!(before.spans.iter().any(|s| s.id == tail));
        assert!(after.spans[0].nodes.contains(&tip));
        let [(time, WorldEvent::RopeEnd(hit))] = rec.events() else {
            panic!("expected release")
        };
        assert_eq!(
            (*time, hit.path, hit.guide, hit.clears_guide),
            (H / 2.0, path, draw, true)
        );
        assert!(rec.peaks().axial_tension_n.unwrap().value >= 16.0);
        assert!(rec.peaks().guide_rope_force_n.is_some());
        let peaks = rec.peaks().clone();
        let events = rec.events().to_vec();
        assert!(matches!(
            rec.step(&mut world, Vec3::ZERO, |_| Err(StepError::NonFiniteLoad)),
            Err(StepError::NonFiniteLoad)
        ));
        assert_eq!(
            (&peaks, events.as_slice(), H),
            (rec.peaks(), rec.events(), rec.sample(&world).time_s)
        );
    }
}

#[test]
fn body_slot_reuse_does_not_alias_an_earlier_sample() {
    let mut world = World::new();
    let old = world.add_moving(1.0, Vec3::ZERO, X);
    assert!(WorldRecorder::new(&world, 0.0, 1).is_none());
    assert!(WorldRecorder::new(&world, f64::NAN, 1).is_none());
    assert!(WorldRecorder::new(&world, 0.01, 0).is_none());
    let mut rec = WorldRecorder::new(&world, 0.01, 1).unwrap();
    let first = rec.sample(&world);
    world.remove_body(old).unwrap();
    let new = world.add_fixed(Y);
    let next = rec
        .step(&mut world, Vec3::ZERO, |_| Ok(()))
        .unwrap()
        .unwrap();
    assert_ne!(old, new);
    assert_eq!(first.bodies[0].0, old);
    assert_eq!(next.bodies[0].0, new);
    assert_eq!(rec.peaks().speed_m_s.unwrap().source, old);
}
