use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    Attachment, Plane, PointState, RopeId, RopeMaterial, SegmentDamping, StepError, World,
};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const RHO: f64 = 0.064;

fn elastic() -> RopeMaterial {
    StandardLinearSolid::from_compliance(1.0 / 800.0, 1.0, 0.05).into()
}
fn span(w: &mut World, a: Attachment, b: Attachment) -> RopeId {
    w.add_straight_rope([a, b], 1.0, RHO, 1, elastic()).unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 3e-12, "{a} vs {b}");
}
fn same(a: Vec3, b: Vec3) {
    near((a - b).length_and_direction().0, 0.0);
}
fn held(position_m: Vec3) -> PointState {
    PointState {
        position_m,
        velocity_m_s: Vec3::ZERO,
    }
}

#[test]
fn transporting_rope_between_moving_nodes_preserves_mass_and_linear_momentum() {
    let mut w = World::new();
    let ids = [
        w.add_moving(1.0, -X * 1.0625, Y * 0.75),
        w.add_moving(0.5, Vec3::ZERO, -Y),
        w.add_moving(2.0, X * 1.125, Y * 2.0),
    ];
    let [a, g, b] = ids.map(|id| id.centre());
    let spans = [span(&mut w, a, g), span(&mut w, g, b)];
    let path = w.add_rope_path(&spans).unwrap();
    let before = ids.map(|id| {
        let body = w.body(id).unwrap();
        (body.mass_kg.unwrap(), body.centre.velocity_m_s)
    });
    let h = 0.0005;
    let speed = h * 50.0 / (RHO * (1.0625 + 1.125) * 0.5);
    let dq = h * speed;
    w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    let flow = w.rope_path(path).unwrap().passage(0).unwrap();
    near(flow.speed_m_s, speed);
    near(flow.paid_through_m, dq);
    let [left, right] = spans.map(|id| w.segment_sample(id, 0).unwrap());
    near(left.rest_length_m, 1.0 - dq);
    near(right.rest_length_m, 1.0 + dq);
    near(left.mass_kg, RHO * (1.0 - dq));
    near(right.mass_kg, RHO * (1.0 + dq));
    let moved = 0.5 * RHO * dq; // the other half stays on the common guide
    let [source, guide, receiver] = ids.map(|id| w.body(id).unwrap());
    near(source.mass_kg.unwrap(), before[0].0 - moved);
    near(guide.mass_kg.unwrap(), before[1].0);
    near(receiver.mass_kg.unwrap(), before[2].0 + moved);
    let velocity = |i: usize, force| before[i].1 + force * (h / before[i].0);
    let donor_v = velocity(0, X * 50.0);
    let receiver_v = velocity(2, -X * 100.0);
    same(source.centre.velocity_m_s, donor_v);
    same(
        receiver.centre.velocity_m_s,
        (receiver_v * before[2].0 + donor_v * moved) / (before[2].0 + moved),
    );
    let total = [source, guide, receiver].iter().fold(Vec3::ZERO, |p, b| {
        p + b.centre.velocity_m_s * b.mass_kg.unwrap()
    });
    same(
        total,
        before.iter().fold(Vec3::ZERO, |p, (m, v)| p + *v * *m),
    );
}

#[test]
fn material_coasts_at_equal_tension_then_reverses_under_the_opposite_pull() {
    let mut w = World::new();
    let a = w.add_fixed(-X * 1.0625).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(Y * 1.125).centre();
    let spans = [span(&mut w, a, g), span(&mut w, g, b)];
    let path = w.add_rope_path(&spans).unwrap();
    let h = 0.001;
    let dq = h * h * 50.0 / (RHO * 1.09375);
    w.step(h, Vec3::ZERO, |f| {
        // Put both pieces at the same strain after the first transfer.
        f.prescribe_support(a, held(-X * (1.0 - dq) * 1.125))?;
        f.prescribe_support(b, held(Y * (1.0 + dq) * 1.125))
    })
    .unwrap();
    let p = |w: &World| w.rope_path(path).unwrap().passage(0).unwrap();
    near(p(&w).paid_through_m, dq);
    let [left, right] = w.guide_sample(path, 0).unwrap().strands;
    near(left.tension_n, right.tension_n);
    w.step(h, Vec3::ZERO, |f| {
        f.prescribe_support(a, held(-X * 1.25))?;
        f.prescribe_support(b, held(Y * 1.01))
    })
    .unwrap();
    near(p(&w).paid_through_m, 2.0 * dq);
    for _ in 0..3 {
        w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    }
    let q = p(&w);
    assert!(q.speed_m_s < 0.0 && q.paid_through_m < 0.0);
    for (id, rest) in spans
        .into_iter()
        .zip([1.0 - q.paid_through_m, 1.0 + q.paid_through_m])
    {
        let cell = w.segment_sample(id, 0).unwrap();
        near(cell.rest_length_m, rest);
        near(cell.mass_kg, RHO * rest);
    }
}

#[test]
fn two_guides_cannot_overdraw_one_piece_and_a_retry_uses_the_accepted_state() {
    let mut w = World::new();
    let pts = [-1.25, 0.0, 1.0, 2.25].map(|x| w.add_fixed(X * x).centre());
    let spans = [
        span(&mut w, pts[0], pts[1]),
        span(&mut w, pts[1], pts[2]),
        span(&mut w, pts[2], pts[3]),
    ];
    let path = w.add_rope_path(&spans).unwrap();
    let snapshot = |w: &World| {
        (
            spans.map(|id| {
                let s = w.segment_sample(id, 0).unwrap();
                (s.rest_length_m, s.mass_kg)
            }),
            pts.map(|at| w.body(at.body_id()).unwrap().rope_mass_kg),
            [0, 1].map(|i| w.rope_path(path).unwrap().passage(i).unwrap()),
        )
    };
    let start = snapshot(&w);
    // At 15 ms each request is 0.625 m out of the same initially 1 m span.
    // Adaptive time subdivision resolves the two competing withdrawals.
    let mut adaptive = w.clone();
    adaptive.step(0.015, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(adaptive.last_step_intervals_s().len() > 1);
    near(adaptive.last_step_intervals_s().iter().sum(), 0.015);
    let (cells, masses, slips) = snapshot(&adaptive);
    near(slips[0].paid_through_m, -slips[1].paid_through_m);
    assert!(cells[1].0 > 0.0);
    near(cells.iter().map(|c| c.1).sum(), 3.0 * RHO);
    near(masses.iter().sum(), 3.0 * RHO);
    // The fixed-step reference still rejects the overdraw atomically.
    w.set_guide_mesh(path, fall_core::world::GuideMesh::Fixed)
        .unwrap();
    assert_eq!(
        w.step(0.015, Vec3::ZERO, |_| Ok(())),
        Err(StepError::UnresolvedRopePassage)
    );
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(snapshot(&w), start);
    w.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
    let (cells, masses, slips) = snapshot(&w);
    let q = 0.001_f64.powi(2) * 200.0 / (RHO * 1.125);
    near(slips[0].paid_through_m, -q);
    near(slips[1].paid_through_m, q);
    near(cells[1].0, 1.0 - 2.0 * q);
    near(cells.iter().map(|c| c.1).sum(), 3.0 * RHO);
    near(masses.iter().sum(), 3.0 * RHO);
}

#[test]
fn stretch_damping_responds_to_payout_with_stationary_nodes() {
    let mut w = World::new();
    let pts = [-1.0625, 0.0, 1.125].map(|x| w.add_fixed(X * x).centre());
    let spans = [0, 1].map(|i| {
        w.add_straight_rope(
            [pts[i], pts[i + 1]],
            1.0,
            RHO,
            1,
            elastic().with_damping(SegmentDamping::new(0.125, 0.0)),
        )
        .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    w.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
    let speed = w.rope_path(path).unwrap().passage(0).unwrap().speed_m_s;
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    for (id, rate) in spans.into_iter().zip([-speed, speed]) {
        let s = w.segment_sample(id, 0).unwrap();
        let stretching = -(1.0 + s.strain) * rate;
        near(
            s.damping.stretch_force_n,
            0.125 * stretching / s.rest_length_m,
        );
        near(
            s.damping.stretch_loss_w,
            s.damping.stretch_force_n * stretching,
        );
    }
}

#[test]
fn material_history_at_a_midstep_impact_sees_the_partial_transfer() {
    let mut w = World::new();
    let pts = [-1.0625, 0.0, 1.125].map(|x| w.add_fixed(Y + X * x).centre());
    let spans = [0, 1].map(|i| {
        w.add_straight_rope(
            [pts[i], pts[i + 1]],
            1.0,
            RHO,
            1,
            StandardLinearSolid::from_compliance(0.001, 0.8, 0.01),
        )
        .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    w.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
    w.add_moving(1.0, Y * 0.0005, -Y);
    w.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
    near(w.constraint_events()[0].offset_s, 0.0005);
    let q = w
        .rope_path(path)
        .unwrap()
        .passage(0)
        .unwrap()
        .paid_through_m;
    let halfway_strain = 1.0625 / (1.0 - q * 0.5) - 1.0;
    let expected = 0.0625 + (halfway_strain - 0.0625) * (-(-0.05_f64).exp_m1());
    near(
        w.segment_sample(spans[0], 0)
            .unwrap()
            .history
            .retarded_strain(),
        expected,
    );
}

#[test]
fn shaped_mesh_keeps_its_endpoint_mass_convention_and_only_terminal_pieces_exchange() {
    let mut w = World::new();
    let a = w.add_fixed(-X * 3.1875).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(Y * 1.125).centre();
    // Three 1 m pieces, with the two nominal endpoint half-lumps carried
    // by their nearest mobile nodes (the archived tabletop convention).
    let interior = [
        (held(-X * 2.125), 1.5 * RHO),
        (held(-X * 1.0625), 1.5 * RHO),
    ];
    let left = w
        .add_shaped_rope([(a, 0.0), (g, 0.0)], 3.0, &interior, elastic())
        .unwrap();
    let right = span(&mut w, g, b);
    let path = w.add_rope_path(&[left, right]).unwrap();
    w.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
    let q = w
        .rope_path(path)
        .unwrap()
        .passage(0)
        .unwrap()
        .paid_through_m;
    for (i, len) in [1.0, 1.0, 1.0 - q].into_iter().enumerate() {
        let piece = w.segment_sample(left, i).unwrap();
        near(piece.rest_length_m, len);
        near(piece.mass_kg, len * RHO);
    }
    let mesh = w.rope(left).unwrap().nodes();
    near(w.body(mesh[1].body_id()).unwrap().rope_mass_kg, 1.5 * RHO);
    near(
        w.body(mesh[2].body_id()).unwrap().rope_mass_kg,
        (1.5 - q) * RHO,
    );
    near(w.body(g.body_id()).unwrap().rope_mass_kg, 0.5 * RHO);
    near(w.body(b.body_id()).unwrap().rope_mass_kg, (0.5 + q) * RHO);
}

#[test]
fn fixed_receiver_reports_the_transported_momentum_it_absorbs() {
    let mut w = World::new();
    let a = w.add_moving(1.0, -X * 1.0625, Y * 3.0).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(X * 1.125).centre();
    let spans = [span(&mut w, a, g), span(&mut w, g, b)];
    let path = w.add_rope_path(&spans).unwrap();
    w.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
    let q = w
        .rope_path(path)
        .unwrap()
        .passage(0)
        .unwrap()
        .paid_through_m;
    let v = w.attachment_state(a).unwrap().velocity_m_s;
    same(
        w.body(b.body_id()).unwrap().constraint_impulse_n_s,
        v * (RHO * q / 2.0),
    );
    same(w.attachment_state(b).unwrap().velocity_m_s, Vec3::ZERO);
}

#[test]
fn curved_power_law_span_uses_the_new_local_length_for_bending() {
    let mut w = World::new();
    let a = w.add_fixed(-X * 0.6 - Y * 0.6).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(Y * 1.25).centre();
    let material = || {
        RopeMaterial::from((
            PowerLawRope::new(8_000.0, 1.25),
            Retardation::new(30_000.0, 1.0, 2.0).with_impact_softening(500.0, 7000.0),
        ))
        .with_bending_rigidity(0.04)
    };
    let left = w
        .add_shaped_rope(
            [(a, RHO / 4.0), (g, RHO / 4.0)],
            1.0,
            &[(held(-X * 0.6), RHO / 2.0)],
            material(),
        )
        .unwrap();
    let right = w
        .add_straight_rope([g, b], 1.0, RHO, 1, material())
        .unwrap();
    let path = w.add_rope_path(&[left, right]).unwrap();
    w.step(0.0002, Vec3::ZERO, |_| Ok(())).unwrap();
    let q = w
        .rope_path(path)
        .unwrap()
        .passage(0)
        .unwrap()
        .paid_through_m;
    assert!(q > 0.0);
    let [l0, l1] = [0, 1].map(|i| w.segment_sample(left, i).unwrap().rest_length_m);
    near(l0, 0.5);
    near(l1, 0.5 - q);
    let mesh = w.rope(left).unwrap();
    let point = |i| w.attachment_state(mesh.nodes()[i]).unwrap().position_m;
    let u = (point(1) - point(0)).length_and_direction().1.unwrap();
    let v = (point(2) - point(1)).length_and_direction().1.unwrap();
    let theta = u.dot(v).acos();
    let curvature = 2.0 * (theta / 2.0).tan();
    let reference = 0.04 * curvature.powi(2) / (l0 + l1);
    near(mesh.bend_sample(1).unwrap().stored_energy_j, reference);
}
