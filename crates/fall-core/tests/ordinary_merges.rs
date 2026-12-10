use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    Attachment, GuideMesh, Plane, PointState, RopeId, RopeMaterial, SegmentDamping, World,
};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn law() -> StandardLinearSolid {
    StandardLinearSolid::from_compliance(0.001, 0.6, 1.0)
}

#[test]
fn repeated_feed_from_a_merged_donor_keeps_the_untouched_receiver_compact() {
    let mut w = World::new();
    let [a, eye, b] = [X * -2.0, Vec3::ZERO, Y * 1.3].map(|p| w.add_fixed(p).centre());
    let material = || StandardLinearSolid::from_compliance(0.001, 0.6, 1e12);
    let donor = w
        .add_straight_rope([a, eye], 2.0, 1.0, 2, material())
        .unwrap();
    let receiver = w
        .add_straight_rope([eye, b], 1.0, 1.0, 1, material())
        .unwrap();
    let path = w.add_rope_path(&[donor, receiver]).unwrap();
    w.set_guide_mesh(path, GuideMesh::Fixed).unwrap();
    w.merge_rope_pieces(donor, 0).unwrap();
    for _ in 0..100 {
        step(&mut w, 0.0001);
    }
    let parts = w.rope(receiver).unwrap().material_sections(0).unwrap();
    assert_eq!(parts.len(), 2);
    let paid = w
        .rope_path(path)
        .unwrap()
        .passage(0)
        .unwrap()
        .paid_through_m;
    assert!(paid > 0.001);
    assert_eq!(parts[0].origin, None);
    assert!((parts[0].rest_length_m - paid).abs() < 1e-12);
    assert_eq!(parts[1].origin, Some((receiver, 0)));
    let z_m: f64 = parts
        .iter()
        .map(|p| p.rest_length_m * p.history().retarded_strain())
        .sum();
    assert!((z_m - 0.3).abs() < 1e-12);
}

fn step(w: &mut World, dt: f64) {
    w.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
}

fn nodes(w: &World, id: RopeId) -> &[Attachment] {
    w.rope(id).unwrap().nodes()
}

fn lengths(w: &World, id: RopeId) -> Vec<f64> {
    (0..nodes(w, id).len() - 1)
        .map(|i| w.segment_sample(id, i).unwrap().rest_length_m)
        .collect()
}

fn near(got: f64, expected: f64) {
    assert!((got - expected).abs() < 2e-12, "{got} != {expected}");
}

#[test]
fn short_threshold_modes_and_stationary_hold_have_no_split_merge_cycle() {
    for (mode, cut, joins) in [
        (GuideMesh::Adaptive, 0.499, true),
        (GuideMesh::Adaptive, 0.5, false),
        (GuideMesh::SplitOnly, 0.25, false),
        (GuideMesh::Fixed, 0.25, false),
    ] {
        let mut w = World::new();
        let [a, g, b] = [-X, Vec3::ZERO, Y].map(|p| w.add_fixed(p).centre());
        let spans =
            [[a, g], [g, b]].map(|ends| w.add_straight_rope(ends, 1.0, 1.0, 1, law()).unwrap());
        let path = w.add_rope_path(&spans).unwrap();
        w.set_guide_mesh(path, mode).unwrap();
        let middle = w.split_rope_piece(spans[0], 0, cut).unwrap().node;
        step(&mut w, 0.0);
        assert!(w.body(middle).is_some());
        step(&mut w, 0.00005);
        assert_eq!(w.body(middle).is_none(), joins);
        let expected = nodes(&w, spans[0]).to_vec();
        for _ in 0..200 {
            step(&mut w, 0.00005);
            assert_eq!(nodes(&w, spans[0]), expected);
        }
    }
}

// Under an isolated, steady load put a 0.4 m piece between a protected
// boundary and a 1 m neighbour. The 1.4 m pair is too long to coarsen.
fn unequal_pair(reverse: bool, turn: f64, middle_velocity: Vec3) -> (World, RopeId, Attachment) {
    let mut w = World::new();
    let left = w.add_fixed(Vec3::ZERO).centre();
    let end = X + X * turn.cos() + Y * turn.sin();
    let right = w.add_fixed(end).centre();
    let middle = PointState {
        position_m: X,
        velocity_m_s: middle_velocity,
    };
    let id = w
        .add_shaped_rope([(left, 0.5), (right, 0.5)], 2.0, &[(middle, 1.0)], law())
        .unwrap();
    let path = w.add_rope_path(&[id]).unwrap();
    w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
    let original = nodes(&w, id)[1];
    let cut = if reverse {
        w.split_rope_piece(id, 1, 0.4)
    } else {
        w.split_rope_piece(id, 0, 0.6)
    }
    .unwrap();
    assert!(w.name_attachment("material mark", cut.node.centre()));
    (w, id, original)
}

#[test]
fn redistribution_works_in_either_direction_and_preserves_the_far_fragment() {
    for reverse in [true, false] {
        let (mut w, id, old) = unequal_pair(reverse, 0.0, Vec3::ZERO);
        let before = nodes(&w, id).to_vec();
        step(&mut w, 0.0001);
        assert!(w.body(old.body_id()).is_none());
        assert_eq!(nodes(&w, id).len(), before.len());
        let expected = if reverse {
            [0.7, 0.7, 0.6]
        } else {
            [0.6, 0.7, 0.7]
        };
        for (r, expected) in lengths(&w, id).into_iter().zip(expected) {
            near(r, expected);
        }
        let (pure, mixed) = if reverse { (0, 1) } else { (2, 1) };
        let parts = |i| w.rope(id).unwrap().material_sections(i).unwrap();
        assert_eq!(parts(pure)[0].origin, Some((id, usize::from(!reverse))));
        assert_eq!(parts(mixed).len(), 1);
        assert_eq!(parts(mixed)[0].origin, None);
        assert_eq!(nodes(&w, id).first(), before.first());
        assert_eq!(nodes(&w, id).last(), before.last());
        assert!(nodes(&w, id).contains(&w.named_attachment("material mark").unwrap()));
        for (i, length) in expected.iter().enumerate() {
            near(w.segment_sample(id, i).unwrap().mass_kg, *length);
        }
        let mesh = nodes(&w, id).to_vec();
        for _ in 0..30 {
            step(&mut w, 0.001);
            assert_eq!(nodes(&w, id), mesh);
        }
    }
}

#[test]
fn a_sharp_bend_a_velocity_gradient_or_a_contact_can_veto_redistribution() {
    for (angle, velocity, floor) in [
        (20_f64.to_radians(), Vec3::ZERO, false),
        (0.0, Y * 0.4, false),
        (0.0, Vec3::ZERO, true),
    ] {
        let (mut w, id, old) = unequal_pair(false, angle, velocity);
        if floor {
            w.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
        }
        let before = nodes(&w, id).to_vec();
        step(&mut w, 1e-6);
        assert_eq!(nodes(&w, id), before);
        assert!(w.body(old.body_id()).is_some());
        if floor {
            assert!(w.plane_contacts().is_empty());
        }
    }
}

#[test]
fn of_two_neighbours_the_smoother_one_is_selected() {
    // Both neighbours of the 0.2 m piece are straight and short enough to
    // merge. Only the left pair experiences the prescribed axial motion.
    let mut w = World::new();
    let ends = [Vec3::ZERO, X * 2.0].map(|p| w.add_fixed(p).centre());
    let id = w.add_straight_rope(ends, 2.0, 1.0, 2, law()).unwrap();
    let path = w.add_rope_path(&[id]).unwrap();
    w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
    let original = nodes(&w, id)[1];
    let cut = w.split_rope_piece(id, 0, 0.8).unwrap().node;
    w.step(0.0001, Vec3::ZERO, |f| {
        f.prescribe_support(
            ends[0],
            PointState {
                position_m: X * 0.00001,
                velocity_m_s: X * 0.1,
            },
        )
    })
    .unwrap();
    assert!(w.body(cut).is_some());
    assert!(w.body(original.body_id()).is_none());
    assert_eq!(lengths(&w, id), [0.8, 1.2]);
}

#[test]
fn a_damping_load_at_the_eye_can_reject_an_otherwise_smooth_patch() {
    for (damping, joins) in [(0.0, true), (100.0, false)] {
        let mut w = World::new();
        let [a, eye, b] = [-X, Vec3::ZERO, Y].map(|p| w.add_fixed(p).centre());
        let spans = [[a, eye], [eye, b]].map(|ends| {
            w.add_straight_rope(
                ends,
                1.0,
                1.0,
                1,
                RopeMaterial::from(law()).with_damping(SegmentDamping::new(damping, 0.0)),
            )
            .unwrap()
        });
        let path = w.add_rope_path(&spans).unwrap();
        let mid = w.split_rope_piece(spans[1], 0, 0.25).unwrap().node;
        let mut reference = w.clone();
        reference
            .set_guide_mesh(path, GuideMesh::SplitOnly)
            .unwrap();
        let advance = |w: &mut World| {
            w.step(1e-6, Vec3::ZERO, |f| {
                f.add_force(mid.centre(), Y * 50_000.0)
            })
            .unwrap()
        };
        advance(&mut w);
        advance(&mut reference);
        assert_eq!(w.body(mid).is_none(), joins);
        let force = |w: &World| w.guide_sample(path, 0).unwrap().rope_force_n();
        if !joins {
            assert!(force(&w).y > 39.0);
            assert_eq!(force(&w), force(&reference));
            assert_eq!(nodes(&w, spans[1]), nodes(&reference, spans[1]));
            // Staging consumed neither the next free handle nor a support impulse.
            assert_eq!(w.add_fixed(X), reference.add_fixed(X));
            assert_eq!(
                w.body(eye.body_id()).unwrap().constraint_impulse_n_s,
                Vec3::ZERO
            );
        } else {
            near(
                w.body(eye.body_id()).unwrap().constraint_impulse_n_s.y,
                0.0375,
            );
            near(
                w.body(b.body_id()).unwrap().constraint_impulse_n_s.y,
                0.0125,
            );
        }
    }
}

#[test]
fn a_material_splice_travels_while_other_routed_rope_can_still_coarsen() {
    let mut w = World::new();
    let [a, eye, b] = [-X, Vec3::ZERO, Y * 1.3].map(|p| w.add_fixed(p).centre());
    let left = w.add_straight_rope([a, eye], 1.0, 1.0, 1, law()).unwrap();
    let right = w
        .add_straight_rope(
            [eye, b],
            1.0,
            1.0,
            1,
            StandardLinearSolid::from_compliance(0.001, 0.6, 2.0),
        )
        .unwrap();
    let route = w.add_rope_path(&[left, right]).unwrap();
    let mid = w.split_rope_piece(right, 0, 0.3).unwrap();
    let [c, g, d] = [X * 3.0, X * 4.0, X * 5.0].map(|p| w.add_fixed(p).centre());
    let other = [[c, g], [g, d]].map(|ends| w.add_straight_rope(ends, 1.0, 1.0, 1, law()).unwrap());
    w.add_rope_path(&other).unwrap();
    let free = w.split_rope_piece(other[0], 0, 0.25).unwrap();
    for _ in 0..20 {
        step(&mut w, 0.0005);
    }
    assert!(w.body(mid.node).is_some() && w.body(free.node).is_none());
    let q = w
        .rope_path(route)
        .unwrap()
        .passage(0)
        .unwrap()
        .paid_through_m;
    assert!(q > 0.005);
    let parts = w.rope(right).unwrap().material_sections(0).unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].origin, Some((left, 0)));
    assert_eq!(parts[1].origin, Some((right, 0)));
    near(parts[0].rest_length_m, q);
}

#[test]
fn a_neighbouring_bend_can_veto_an_edit_inside_a_straight_pair() {
    for (rigidity, joins) in [(0.0, true), (0.1, false)] {
        let mut w = World::new();
        let [a, b] = [Vec3::ZERO, X + Y].map(|p| w.add_fixed(p).centre());
        let centre = PointState {
            position_m: X,
            velocity_m_s: Vec3::ZERO,
        };
        let id = w
            .add_shaped_rope(
                [(a, 0.5), (b, 0.5)],
                2.0,
                &[(centre, 1.0)],
                RopeMaterial::from(law()).with_bending_rigidity(rigidity),
            )
            .unwrap();
        let path = w.add_rope_path(&[id]).unwrap();
        w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
        let mid = w.split_rope_piece(id, 1, 0.25).unwrap().node;
        // The straight 0.25 + 0.75 pair has zero angle and axial force.
        // Its first endpoint is a right-angle bend whose integration length
        // would jump from 0.625 to 1 m when the straight pair joins.
        step(&mut w, 1e-7);
        assert_eq!(w.body(mid).is_none(), joins);
        if !joins {
            let old = w.rope(id).unwrap().bend_sample(1).unwrap().stored_energy_j;
            w.merge_rope_pieces(id, 1).unwrap();
            let new = w.rope(id).unwrap().bend_sample(1).unwrap().stored_energy_j;
            assert!((old - new) / old > 0.37);
        }
    }
}

fn isolate_history(w: &mut World, id: RopeId) -> Attachment {
    // Pin the artificial boundary so the only available edit compares the
    // short 0.4 m piece with the original right-hand 1 m piece.
    let mid = nodes(w, id)[1];
    let cut = w.split_rope_piece(id, 0, 0.6).unwrap().node;
    assert!(w.name_attachment("mark", cut.centre()));
    mid
}

#[test]
fn ordinary_selection_preserves_a_softening_front_even_at_low_force() {
    for (threshold, softens) in [(0.02, true), (80.0, false)] {
        let mut w = World::new();
        let [a, b] = [Vec3::ZERO, X * 2.0].map(|p| w.add_fixed(p).centre());
        let id = w
            .add_straight_rope(
                [a, b],
                2.0,
                1.0,
                2,
                (
                    PowerLawRope::new(1000.0, 1.25),
                    Retardation::new(3000.0, 0.1, 0.0).with_impact_softening(threshold, 1500.0),
                ),
            )
            .unwrap();
        let path = w.add_rope_path(&[id]).unwrap();
        let mid = isolate_history(&mut w, id);
        for x in [2.001, 2.0] {
            w.step(1e-4, Vec3::ZERO, |f| {
                f.prescribe_support(
                    b,
                    PointState {
                        position_m: X * x,
                        velocity_m_s: Vec3::ZERO,
                    },
                )
            })
            .unwrap();
        }
        let old = w.segment_sample(id, 2).unwrap();
        assert_eq!(old.history.is_softened(), softens);
        assert!(old.history.retarded_strain() < 0.001 && old.tension_n < 0.01);
        w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
        step(&mut w, 0.001);
        assert_eq!(w.body(mid.body_id()).is_some(), softens);
    }
}

#[test]
fn a_dashpot_gradient_is_protected_even_at_equal_geometric_strain() {
    for (z, joins) in [(0.005, true), (0.015, false)] {
        let mut w = World::new();
        let [a, b] = [Vec3::ZERO, X * (2.0 + z)].map(|p| w.add_fixed(p).centre());
        let centre = PointState {
            position_m: X,
            velocity_m_s: Vec3::ZERO,
        };
        let id = w
            .add_shaped_rope(
                [(a, 0.5), (b, 0.5)],
                2.0,
                &[(centre, 1.0)],
                StandardLinearSolid::from_compliance(1.0, 1.0, 1e12),
            )
            .unwrap();
        let path = w.add_rope_path(&[id]).unwrap();
        let mid = isolate_history(&mut w, id);
        w.step(1e-6, Vec3::ZERO, |f| {
            f.prescribe_support(
                b,
                PointState {
                    position_m: X * 2.0,
                    velocity_m_s: Vec3::ZERO,
                },
            )
        })
        .unwrap();
        assert!(w.segment_sample(id, 2).unwrap().strain.abs() < 1e-10);
        near(
            w.segment_sample(id, 2).unwrap().history.retarded_strain(),
            z,
        );
        w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
        step(&mut w, 0.001);
        assert_eq!(w.body(mid.body_id()).is_none(), joins);
    }
}
