use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    Attachment, BodyId, PointState, RopeId, RopeMaterial, SegmentDamping, StepError, World,
};

#[path = "../examples/fixtures/marked_rope.rs"]
mod marked_fixture;
#[path = "../examples/fixtures/split_piece.rs"]
mod split_fixture;

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn near(got: f64, expected: f64, tol: f64) {
    assert!((got - expected).abs() <= tol, "{got} vs {expected}");
}

fn vector(got: Vec3, expected: Vec3, tol: f64) {
    assert!(
        (got - expected).length_and_direction().0 <= tol,
        "{got:?} vs {expected:?}"
    );
}

fn sls() -> StandardLinearSolid {
    StandardLinearSolid::from_compliance(0.001, 0.6, 1.0)
}

// Include material carried by a prescribed support at its prescribed velocity.
fn momentum(world: &World, points: &[Attachment]) -> Vec3 {
    points.iter().fold(Vec3::ZERO, |p, at| {
        let b = world.body(at.body_id()).unwrap();
        p + b.centre.velocity_m_s * b.mass_kg.unwrap_or(b.rope_mass_kg)
    })
}

#[test]
fn uniform_cut_preserves_strain_load_damping_power_and_momentum_in_3d() {
    let mut w = World::new();
    let a = Vec3::new(1.0, 2.0, -3.0);
    let b = a + Vec3::new(0.75, 0.0, 1.0);
    let va = Vec3::new(-1.0, 2.0, 0.5);
    let vb = Vec3::new(3.0, -2.0, 1.5);
    let ends = [
        w.add_moving(2.0, a, va).centre(),
        w.add_moving(3.0, b, vb).centre(),
    ];
    let law = RopeMaterial::from(sls()).with_damping(SegmentDamping::JS_BASELINE);
    let rope = w.add_straight_rope(ends, 1.0, 0.8, 1, law).unwrap();
    let parent = w.segment_sample(rope, 0).unwrap();
    let before = momentum(&w, &ends);
    let kinetic = |w: &World| {
        w.rope(rope)
            .unwrap()
            .nodes()
            .iter()
            .map(|at| {
                let b = w.body(at.body_id()).unwrap();
                0.5 * b.mass_kg.unwrap() * b.centre.velocity_m_s.dot(b.centre.velocity_m_s)
            })
            .sum::<f64>()
    };
    let initial_kinetic = kinetic(&w);
    let f = 0.25;
    let split = w.split_rope_piece(rope, 0, f).unwrap();
    let node = split.node.centre();
    assert_eq!(split.support_impulses_n_s, [Vec3::ZERO; 2]);
    let mesh = w.rope(rope).unwrap();
    assert_eq!(mesh.nodes(), &[ends[0], node, ends[1]]);
    near(mesh.piece_rest_m, 1.0, 0.0);
    vector(momentum(&w, mesh.nodes()), before, 2e-15);
    near(
        initial_kinetic - kinetic(&w),
        0.8 * f * (1.0 - f) * (vb - va).dot(vb - va) / 4.0,
        5e-15,
    );
    let inserted = w.body(split.node).unwrap();
    near(inserted.mass_kg.unwrap(), 0.4, 1e-15);
    vector(inserted.centre.position_m, a + (b - a) * f, 0.0);
    vector(inserted.centre.velocity_m_s, va + (vb - va) * f, 1e-15);
    for (i, weight) in [f, 1.0 - f].into_iter().enumerate() {
        let c = w.segment_sample(rope, i).unwrap();
        near(c.rest_length_m, weight, 0.0);
        near(c.mass_kg, 0.8 * weight, 1e-15);
        near(c.strain, 0.25, 2e-15);
        near(c.axial_force_n, 150.0, 1e-12);
        near(c.stored_energy_j, parent.stored_energy_j * weight, 2e-14);
        near(
            c.damping.stretch_force_n,
            parent.damping.stretch_force_n,
            1e-14,
        );
        vector(
            c.damping.transverse_force_on_a_n,
            parent.damping.transverse_force_on_a_n,
            1e-14,
        );
        near(
            c.damping.stretch_loss_w,
            weight * parent.damping.stretch_loss_w,
            1e-14,
        );
        near(
            c.damping.transverse_loss_w,
            weight * parent.damping.transverse_loss_w,
            1e-14,
        );
    }
    let original_velocity = inserted.centre.velocity_m_s;
    w.step(0.0001, Vec3::ZERO, |_| Ok(())).unwrap();
    vector(
        w.body(split.node).unwrap().applied_force_n,
        Vec3::ZERO,
        3e-13,
    );
    vector(
        w.body(split.node).unwrap().centre.velocity_m_s,
        original_velocity,
        2e-15,
    );
}

// A deliberately one-sided resolved mesh. Relumping transfers material with
// the opposite end's velocity onto the left end as well as onto the new node.
fn asymmetric(fixed: bool, boost: Vec3) {
    let mut w = World::new();
    let va = boost + Y * 2.0;
    let vb = boost + Vec3::new(1.0, -1.0, 3.0);
    let a = if fixed {
        w.add_fixed(Vec3::ZERO)
    } else {
        w.add_moving(2.0, Vec3::ZERO, va)
    };
    if fixed {
        w.step(0.01, Vec3::ZERO, |f| {
            f.prescribe_support(
                a.centre(),
                PointState {
                    position_m: Vec3::ZERO,
                    velocity_m_s: va,
                },
            )
        })
        .unwrap();
    }
    let b = w.add_moving(3.0, X, vb);
    let ends = [a.centre(), b.centre()];
    let rope = w
        .add_shaped_rope([(ends[0], 0.0), (ends[1], 1.0)], 1.0, &[], sls())
        .unwrap();
    let before = momentum(&w, &ends);
    let cut = w.split_rope_piece(rope, 0, 0.25).unwrap();
    vector(w.body(cut.node).unwrap().centre.velocity_m_s, vb, 1e-15);
    let left = w.body(a).unwrap();
    near(left.rope_mass_kg, 0.125, 0.0);
    near(w.body(b).unwrap().rope_mass_kg, 0.375, 0.0);
    let incoming = (vb - va) * 0.125;
    let reported = cut.support_impulses_n_s;
    if fixed {
        vector(reported[0], incoming, 1e-15);
        assert_eq!(left.centre.velocity_m_s, va);
        assert_eq!(left.constraint_impulse_n_s, Vec3::ZERO);
    } else {
        vector(left.centre.velocity_m_s, va + incoming / 2.125, 1e-15);
        assert_eq!(reported[0], Vec3::ZERO);
    }
    vector(
        momentum(&w, w.rope(rope).unwrap().nodes()) + reported[0],
        before,
        1e-14,
    );
    assert_eq!(reported[1], Vec3::ZERO);
}

#[test]
fn asymmetric_lumps_mix_momentum_or_deliver_it_to_a_driven_support() {
    for fixed in [false, true] {
        for boost in [Vec3::ZERO, Vec3::new(3.0, 1.5, -2.0)] {
            asymmetric(fixed, boost);
        }
    }
}

#[derive(Clone, Debug)]
struct Mark {
    origin: (RopeId, usize),
    length: f64,
    kg: f64,
    z: f64,
    softened: bool,
}

fn marks(w: &World, rope: RopeId, i: usize) -> Vec<Mark> {
    w.rope(rope)
        .unwrap()
        .material_sections(i)
        .unwrap()
        .iter()
        .map(|s| Mark {
            origin: s.origin.unwrap(),
            length: s.rest_length_m,
            kg: s.mass_kg(),
            z: s.history().retarded_strain(),
            softened: s.history().is_softened(),
        })
        .collect()
}

// Match every portion to its original material coordinate. Just checking
// total z*r would miss an accidental reversal of the two sections.
fn verify_history(old: &[Mark], new: &[Mark]) {
    let mut cursor = 0;
    let mut unconsumed = old[0].length;
    for s in new {
        assert!(s.length > 0.0);
        let source = &old[cursor];
        assert_eq!(
            (s.origin, s.z, s.softened),
            (source.origin, source.z, source.softened)
        );
        near(s.kg, source.kg * (s.length / source.length), 2e-14);
        unconsumed -= s.length;
        assert!(unconsumed >= -2e-14);
        if unconsumed.abs() < 2e-14 {
            cursor += 1;
            unconsumed = old.get(cursor).map_or(0.0, |p| p.length);
        }
    }
    assert_eq!(cursor, old.len());
}

#[test]
fn mixed_sls_resolves_two_axial_forces_and_the_new_nodes_next_kick() {
    let (base, id, path) = split_fixture::mixed_piece(SegmentDamping::OFF);
    let old = marks(&base, id, 0);
    let parent = base.segment_sample(id, 0).unwrap();
    assert_eq!(old.len(), 2);
    assert!((old[0].z - old[1].z).abs() > 0.25);
    let boundary = old[0].length / parent.rest_length_m;
    for f in [0.5 * boundary, boundary, 0.5] {
        let mut w = base.clone();
        let cut = w.split_rope_piece(id, 0, f).unwrap();
        let [a, b] = [0, 1].map(|i| w.segment_sample(id, i).unwrap());
        near(
            a.axial_force_n * f + b.axial_force_n * (1.0 - f),
            parent.axial_force_n,
            3e-12,
        );
        near(
            a.stored_energy_j + b.stored_energy_j,
            parent.stored_energy_j,
            1e-13,
        );
        near(
            w.guide_sample(path, 0).unwrap().strands[1].tension_n,
            a.axial_force_n,
            2e-12,
        );
        let new = [marks(&w, id, 0), marks(&w, id, 1)];
        for (c, parts) in [(&a, &new[0]), (&b, &new[1])] {
            let rz: f64 = parts.iter().map(|m| m.length * m.z).sum();
            near(
                c.axial_force_n,
                1000.0 * c.strain - 400.0 * rz / c.rest_length_m,
                2e-12,
            );
        }
        verify_history(&old, &new.concat());
        let h = 1e-6;
        let v = w.body(cut.node).unwrap().centre.velocity_m_s;
        w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
        let body = w.body(cut.node).unwrap();
        let net = Y * (b.axial_force_n - a.axial_force_n);
        vector(body.applied_force_n, net, 2e-12);
        // Guide feed during the drift can change the mass and velocity after the kick.
        assert!((body.centre.velocity_m_s - v).dot(net) > 0.0);
    }
}

#[test]
fn power_law_split_keeps_fresh_and_softened_histories() {
    let mut checked = false;
    marked_fixture::run(20, |_, world, spans, _| {
        if checked {
            return;
        }
        for id in spans {
            let old = marks(world, id, 0);
            if old.iter().any(|s| s.softened) && old.iter().any(|s| !s.softened) {
                let mut w = world.clone();
                let p = w.segment_sample(id, 0).unwrap();
                let f = old[0].length * 0.5 / p.rest_length_m;
                w.split_rope_piece(id, 0, f).unwrap();
                verify_history(&old, &[marks(&w, id, 0), marks(&w, id, 1)].concat());
                let [a, b] = [0, 1].map(|i| w.segment_sample(id, i).unwrap());
                near(
                    f * a.axial_force_n + (1.0 - f) * b.axial_force_n,
                    p.axial_force_n,
                    2e-11,
                );
                near(
                    a.stored_energy_j + b.stored_energy_j,
                    p.stored_energy_j,
                    2e-12,
                );
                w.step(1e-7, Vec3::ZERO, |_| Ok(())).unwrap();
                checked = true;
                break;
            }
        }
    });
    assert!(checked);
}

#[test]
fn split_at_an_interior_piece_refreshes_both_neighbouring_bends() {
    let mut w = World::new();
    let a = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(X * 2.0 + Y).centre();
    let interior = [X, X + Y].map(|position_m| {
        (
            PointState {
                position_m,
                velocity_m_s: Vec3::ZERO,
            },
            1.0,
        )
    });
    let rigidity = 0.4;
    let rope = w
        .add_shaped_rope(
            [(a, 0.5), (b, 0.5)],
            3.0,
            &interior,
            RopeMaterial::from(sls()).with_bending_rigidity(rigidity),
        )
        .unwrap();
    let old = w.rope(rope).unwrap().nodes().to_vec();
    let cut = w.split_rope_piece(rope, 1, 0.25).unwrap();
    let r = w.rope(rope).unwrap();
    assert_eq!(
        r.nodes(),
        &[old[0], old[1], cut.node.centre(), old[2], old[3]]
    );
    let [l, m, h] = [1, 2, 3].map(|i| r.bend_sample(i).unwrap());
    near(l.stored_energy_j, 2.0 * rigidity / 0.625, 1e-15);
    near(h.stored_energy_j, 2.0 * rigidity / 0.875, 1e-15);
    near(m.stored_energy_j, 0.0, 0.0);
    let load = l.forces_n[2] + h.forces_n[0];
    w.step(1e-5, Vec3::ZERO, |_| Ok(())).unwrap();
    vector(w.body(cut.node).unwrap().applied_force_n, load, 2e-14);
}

#[test]
fn rejected_cuts_preserve_world_and_the_next_allocated_id() {
    let mut w = World::new();
    // At this offset there is no representable position a quarter of the
    // way along the 2 m chord. A failed operation must not consume a slot.
    let a = w.add_fixed(X * 1e16).centre();
    let b = w.add_fixed(X * (1e16 + 2.0)).centre();
    let id = w.add_straight_rope([a, b], 2.0, 1.0, 1, sls()).unwrap();
    let c = w.add_fixed(Vec3::ZERO).centre();
    let d = w.add_fixed(X * 2.0).centre();
    let empty_mass = w
        .add_shaped_rope([(c, 0.0), (d, 0.0)], 2.0, &[], sls())
        .unwrap();
    let reference = w.clone();
    for (rope, i, f) in [
        (id, 0, 0.0),
        (id, 0, 1.0),
        (id, 0, f64::NAN),
        (id, usize::MAX, 0.5),
        (id, 0, 0.25),
        (empty_mass, 0, 0.25),
    ] {
        assert_eq!(
            w.split_rope_piece(rope, i, f).unwrap_err(),
            StepError::InvalidRopeSplit
        );
    }
    for (rope, ends) in [(id, [a, b]), (empty_mass, [c, d])] {
        assert_eq!(w.rope(rope).unwrap().nodes(), &ends);
        near(w.segment_sample(rope, 0).unwrap().strain, 0.0, 0.0);
    }
    let next = |mut world: World| -> BodyId { world.add_fixed(Vec3::ZERO) };
    assert_eq!(next(w), next(reference));
}

#[test]
fn current_guide_feed_enters_both_children_damping_forces() {
    let (mut w, id, path) = split_fixture::mixed_piece(SegmentDamping::JS_BASELINE);
    let parent = w.segment_sample(id, 0).unwrap();
    let feed = w.rope_path(path).unwrap().passage(0).unwrap().speed_m_s;
    let expected = -0.1 * (1.0 + parent.strain) * feed / parent.rest_length_m;
    assert!(expected < -0.1);
    near(parent.damping.stretch_force_n, expected, 1e-14);
    w.split_rope_piece(id, 0, 0.3).unwrap();
    for i in [0, 1] {
        near(
            w.segment_sample(id, i).unwrap().damping.stretch_force_n,
            expected,
            5e-14,
        );
    }
    let guide_load = w.segment_sample(id, 0).unwrap().axial_force_n + expected;
    near(
        w.guide_sample(path, 0).unwrap().strands[1].tension_n,
        guide_load.max(0.0),
        1e-13,
    );
}

#[test]
fn a_representable_cut_next_to_the_end_retains_the_light_tails_density() {
    let mut w = World::new();
    let ends = [Vec3::ZERO, X].map(|p| w.add_fixed(p).centre());
    let rho = 0.07;
    let rope = w.add_straight_rope(ends, 1.0, rho, 1, sls()).unwrap();
    let f = f64::from_bits(1.0f64.to_bits() - 1);
    w.split_rope_piece(rope, 0, f).unwrap();
    let tail = w.segment_sample(rope, 1).unwrap();
    near(tail.rest_length_m, 1.0 - f, 0.0);
    near(tail.mass_kg / tail.rest_length_m, rho, 2e-17);
    near(tail.strain, 0.0, 0.0);
}

#[test]
fn a_failed_bending_check_preserves_the_previous_corner_and_permits_a_retry() {
    // The true cut lies 0.5 m higher, which rounds to the same y at 10^16 m.
    // Both child chords exist, but the first exactly reverses the preceding edge.
    let mut w = World::new();
    let height = Y * 1e16;
    let a = w.add_fixed(height).centre();
    let c = w.add_fixed(height + Y * 2.0).centre();
    let b = PointState {
        position_m: height + X * 8.0,
        velocity_m_s: Vec3::ZERO,
    };
    let id = w
        .add_shaped_rope(
            [(a, 0.5), (c, 0.5)],
            16.0,
            &[(b, 1.0)],
            RopeMaterial::from(sls()).with_bending_rigidity(1e-4),
        )
        .unwrap();
    let before = w.clone();
    let old = before.rope(id).unwrap();
    assert_eq!(
        w.split_rope_piece(id, 1, 0.25).unwrap_err(),
        StepError::FoldedRopeJoint
    );
    assert_eq!(w.rope(id).unwrap().nodes(), old.nodes());
    assert_eq!(w.rope(id).unwrap().bend_sample(1), old.bend_sample(1));
    for at in old.nodes() {
        let body = w.body(at.body_id()).unwrap();
        let prev = before.body(at.body_id()).unwrap();
        assert_eq!(body.centre, prev.centre);
        assert_eq!(body.rope_mass_kg, prev.rope_mass_kg);
    }
    let cut = w.split_rope_piece(id, 0, 0.5).unwrap();
    let mut direct = before;
    assert_eq!(direct.split_rope_piece(id, 0, 0.5).unwrap().node, cut.node);
    w.step(1e-6, Vec3::ZERO, |_| Ok(())).unwrap();
    direct.step(1e-6, Vec3::ZERO, |_| Ok(())).unwrap();
    for at in w.rope(id).unwrap().nodes() {
        assert_eq!(w.attachment_state(*at), direct.attachment_state(*at));
    }
}
