#[path = "../examples/fixtures/short_piece.rs"]
mod fixture;
#[allow(dead_code)]
#[path = "../examples/fixtures/rope_release.rs"]
mod release;
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{GuideMesh, RopeId, StepError, World};
use fall_core::world::{PointState, RopeMaterial, SegmentDamping};

fn stored(w: &World, id: RopeId, n: usize) -> f64 {
    (0..n)
        .map(|i| w.segment_sample(id, i).unwrap().stored_energy_j)
        .sum()
}

#[test]
fn forced_edit_at_a_softening_front_matches_an_explicit_merge_before_the_kick() {
    let (mut w, id, mid, _) = fixture::loaded(0.005, GuideMesh::Adaptive);
    let short = w.segment_sample(id, 0).unwrap();
    let long = w.segment_sample(id, 1).unwrap();
    assert!(short.history.is_softened() && !long.history.is_softened());
    let old = stored(&w, id, 2);
    let mut reference = w.clone();
    reference.merge_rope_pieces(id, 0).unwrap();
    let joined = reference.segment_sample(id, 0).unwrap();
    let du = joined.stored_energy_j - old;
    let df = (joined.axial_force_n - short.axial_force_n)
        .abs()
        .max((joined.axial_force_n - long.axial_force_n).abs());
    assert!(!joined.history.is_softened());
    assert!(
        (joined.history.retarded_strain() - short.rest_length_m * short.history.retarded_strain())
            .abs()
            < 1e-14
    );
    let dt = 1e-4;
    reference.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
    w.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(w.forced_merges().len(), 1);
    let e = w.forced_merges()[0];
    assert_eq!(e.removed_node, mid.body_id());
    assert!((e.stored_change_j - du).abs() < 1e-12 && (e.axial_jump_n - df).abs() < 1e-10);
    assert_eq!(
        w.segment_sample(id, 0).unwrap().axial_force_n,
        reference.segment_sample(id, 0).unwrap().axial_force_n
    );
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(w.forced_merges()[0].removed_node, e.removed_node);
    w.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(w.forced_merges().is_empty());
}

#[test]
fn timestep_and_not_only_the_length_floor_can_trigger_a_merge() {
    for (mode, dt, expected) in [
        (GuideMesh::Adaptive, 0.0001, false),
        (GuideMesh::Adaptive, 0.005, true),
        (GuideMesh::Ordinary, 0.005, false),
    ] {
        let (mut w, _, mid, _) = fixture::loaded(0.025, mode);
        w.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(w.body(mid.body_id()).is_none(), expected);
        assert_eq!(w.forced_merges().len(), usize::from(expected));
    }
}

#[test]
fn forecast_triggers_before_guide_withdrawal_crosses_the_length_floor() {
    let r = 0.011;
    let h = 0.0012;
    for extension in [0.0, 5.0] {
        let mut w = World::new();
        let [a, g, b] = [
            Vec3::ZERO,
            fixture::X,
            fixture::X + fixture::Y * (1.0 + extension),
        ]
        .map(|p| w.add_fixed(p).centre());
        let law = || StandardLinearSolid::from_compliance(0.001, 1.0, 1.0);
        let left = w.add_straight_rope([a, g], 1.0, 1.0, 1, law()).unwrap();
        let right = w.add_straight_rope([g, b], 1.0, 1.0, 1, law()).unwrap();
        w.split_rope_piece(left, 0, 1.0 - r).unwrap();
        w.add_rope_path(&[left, right]).unwrap();
        w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
        if extension == 0.0 {
            assert!(w.forced_merges().is_empty());
        } else {
            let slide_mass = (1.0 + r) * 0.5;
            let mean_stretch = 1.0 + extension * 0.5;
            // Frictionless passage kicks the speed first, then drifts for h.
            let travel = h * h * 1000.0 * extension / (slide_mass * mean_stretch);
            let predicted = w.forced_merges()[0].predicted_rest_m;
            assert!(predicted < 0.01 && (predicted - (r - travel)).abs() < 1e-12);
        }
    }
}

#[test]
fn a_terminal_event_on_one_route_allows_the_other_route_to_repair_before_its_kick() {
    let mut rig = release::rig(false, false, false, 2);
    let hits = rig.world.predict_rope_end_arrivals(release::H).unwrap();
    assert_eq!(hits.len(), 1);
    let w = &mut rig.world;
    let [a, g, b] = [
        fixture::X * 3.0,
        fixture::X * 4.0,
        fixture::X * 4.0 + fixture::Y,
    ]
    .map(|x| w.add_fixed(x).centre());
    let law = || StandardLinearSolid::from_compliance(0.001, 0.6, 1.0);
    let left = w.add_straight_rope([a, g], 1.0, 1.0, 1, law()).unwrap();
    let right = w.add_straight_rope([g, b], 1.0, 1.0, 1, law()).unwrap();
    let removed = w.split_rope_piece(left, 0, 0.005).unwrap().node;
    w.add_rope_path(&[left, right]).unwrap();
    w.step(release::H, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(w.rope_end_events(), hits);
    assert_eq!(w.forced_merges().len(), 1);
    assert_eq!(w.forced_merges()[0].removed_node, removed);
}

#[test]
fn a_newly_overstretched_short_piece_survives_to_the_next_pre_kick_repair() {
    let (mut w, id, node, _) = fixture::loaded(0.025, GuideMesh::Adaptive);
    let a = w.rope(id).unwrap().nodes()[0];
    w.step(0.0025, Vec3::ZERO, |f| {
        f.prescribe_support(
            a,
            PointState {
                position_m: fixture::X * (-3.0),
                velocity_m_s: Vec3::ZERO,
            },
        )
    })
    .unwrap();
    assert!(w.forced_merges().is_empty());
    assert_eq!(w.rope(id).unwrap().nodes().len(), 3);
    assert!(w.segment_sample(id, 0).unwrap().strain > 80.0);
    w.step(0.0025, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(w.forced_merges()[0].removed_node, node.body_id());
}

#[test]
fn a_rejected_force_callback_leaves_geometry_and_last_report_intact() {
    let (mut w, id, mid, _) = fixture::loaded(0.005, GuideMesh::Adaptive);
    let initial = w.segment_sample(id, 0).unwrap();
    assert_eq!(
        w.step(1e-4, Vec3::ZERO, |_| Err(StepError::NonFiniteLoad)),
        Err(StepError::NonFiniteLoad)
    );
    assert!(w.body(mid.body_id()).is_some() && w.forced_merges().is_empty());
    assert_eq!(
        w.segment_sample(id, 0).unwrap().axial_force_n,
        initial.axial_force_n
    );
    // This finite external force is accepted while collecting the inputs.
    // Its subsequent kick overflows, after the unrelated mesh has been edited.
    let light = w.add_moving(1e-100, fixture::Y, Vec3::ZERO).centre();
    assert!(
        w.step(1e-4, Vec3::ZERO, |f| f
            .add_force(light, fixture::X * f64::MAX))
            .is_err()
    );
    assert!(w.body(mid.body_id()).is_some() && w.forced_merges().is_empty());
    assert_eq!(
        w.segment_sample(id, 0).unwrap().stored_energy_j,
        initial.stored_energy_j
    );
    w.step(1e-4, Vec3::ZERO, |f| f.add_force(mid, fixture::Y))
        .unwrap();
    assert!(w.body(mid.body_id()).is_some() && w.forced_merges().is_empty());
}

#[test]
fn guide_inertia_damping_and_bending_can_each_trigger_above_the_length_floor() {
    for (at_eye, stiffness, damping, bending, h, expected) in [
        (false, 1000.0, 0.0, 0.0, 0.005, false),
        (true, 1000.0, 0.0, 0.0, 0.005, true),
        (false, 1.0, 30.0, 0.0, 0.001, true),
        (false, 1.0, 0.0, 1.0, 0.01, true),
    ] {
        let mut w = World::new();
        let [a, g, b] =
            [Vec3::ZERO, fixture::X, fixture::X + fixture::Y].map(|p| w.add_fixed(p).centre());
        let law = RopeMaterial::from(StandardLinearSolid::from_compliance(
            1.0 / stiffness,
            0.6,
            1.0,
        ))
        .with_bending_rigidity(bending)
        .with_damping(SegmentDamping::new(damping, 0.0));
        let left = w
            .add_straight_rope([a, g], 1.0, 1.0, 1, law.clone())
            .unwrap();
        let right = w.add_straight_rope([g, b], 1.0, 1.0, 1, law).unwrap();
        w.split_rope_piece(left, 0, if at_eye { 0.9 } else { 0.1 })
            .unwrap();
        w.add_rope_path(&[left, right]).unwrap();
        w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(!w.forced_merges().is_empty(), expected);
    }
}

#[test]
fn a_short_piece_prefers_its_matching_neighbour_on_either_side() {
    for (piece, cut) in [(0, 0.995), (1, 0.005)] {
        let mut w = World::new();
        let [a, g, b] =
            [Vec3::ZERO, fixture::X, fixture::X + fixture::Y].map(|p| w.add_fixed(p).centre());
        let p = PointState {
            position_m: fixture::X * 0.45 + fixture::Y * 0.1,
            velocity_m_s: Vec3::ZERO,
        };
        let law = || StandardLinearSolid::from_compliance(0.001, 0.6, 1.0);
        let left = w
            .add_shaped_rope([(a, 0.25), (g, 0.25)], 1.0, &[(p, 0.5)], law())
            .unwrap();
        let right = w.add_straight_rope([g, b], 1.0, 1.0, 1, law()).unwrap();
        let original = w.rope(left).unwrap().nodes().to_vec();
        let insert = w.split_rope_piece(left, piece, cut).unwrap().node;
        w.add_rope_path(&[left, right]).unwrap();
        w.step(1e-7, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(w.forced_merges()[0].removed_node, insert);
        assert_eq!(w.rope(left).unwrap().nodes(), original);
    }
}

#[test]
fn event_separates_velocity_mixing_and_the_shift_in_gravitational_energy() {
    let (mut w, id, _, path) = fixture::loaded(0.005, GuideMesh::Ordinary);
    let g = fixture::Y * (-9.81);
    w.step(0.00005, g, |_| Ok(())).unwrap();
    w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
    let energies = |world: &World| {
        let mut k = 0.0;
        let mut v = 0.0;
        for at in world.rope(id).unwrap().nodes() {
            let b = world.body(at.body_id()).unwrap();
            let m = b.mass_kg.unwrap_or(b.rope_mass_kg);
            k += 0.5 * m * b.centre.velocity_m_s.dot(b.centre.velocity_m_s);
            v -= m * g.dot(b.centre.position_m);
        }
        (k, v)
    };
    let before = energies(&w);
    let mut reference = w.clone();
    reference.merge_rope_pieces(id, 0).unwrap();
    let after = energies(&reference);
    w.step(1e-8, g, |_| Ok(())).unwrap();
    let e = w.forced_merges()[0];
    assert!(e.kinetic_change_j < 0.0 && e.gravitational_change_j.abs() > 1e-6);
    assert_eq!(e.support_work_j, 0.0);
    assert!((e.kinetic_change_j - (after.0 - before.0)).abs() < 1e-12);
    assert!((e.gravitational_change_j - (after.1 - before.1)).abs() < 1e-12);
}
