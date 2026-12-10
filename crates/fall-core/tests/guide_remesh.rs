use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{Attachment, Plane, PointState, RopeId, RopePathId, StepError, World};

#[path = "../examples/fixtures/long_passage.rs"]
mod fixture;

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const RHO: f64 = 0.064;

fn near(got: f64, expected: f64, tol: f64) {
    assert!((got - expected).abs() <= tol, "{got} vs {expected}");
}

fn law() -> StandardLinearSolid {
    StandardLinearSolid::from_compliance(1.0 / 800.0, 0.8, 0.01)
}

#[test]
fn long_pull_reverses_the_material_and_limits_the_remesh_load_change() {
    let mut bounds = [0.0_f64; 2];
    let mut remaps = 0;
    let mut worst = 0.0_f64;
    fixture::run(8000, false, |row| {
        bounds[0] = bounds[0].min(row.paid);
        bounds[1] = bounds[1].max(row.paid);
        remaps += row.remaps;
        worst = worst.max(row.jump);
        near(row.right_mark, row.paid.clamp(0.0, fixture::CELL_M), 2e-13);
        near(row.total_mass, 4.0 * RHO, 2e-13);
        near(row.total_rest, 4.0, 2e-13);
        assert!(row.pulls.into_iter().all(|pull| (pull - 80.0).abs() < 1.0));
        assert!(row.time <= fixture::PERIOD);
    });
    assert!(bounds[0] < -fixture::CELL_M && bounds[1] > fixture::CELL_M);
    assert!(remaps > 0 && worst < 0.001);
}

#[test]
fn shaped_mesh_with_zero_initial_end_shares_completes_the_reversal() {
    let mut both = [false; 2];
    fixture::run(8000, true, |r| {
        near(r.total_mass, 0.256, 1e-13);
        near(r.total_rest, 4.0, 1e-13);
        near(r.right_mark, r.paid.clamp(0.0, fixture::CELL_M), 1e-13);
        both[0] |= r.paid > fixture::CELL_M;
        both[1] |= r.paid < -fixture::CELL_M;
    });
    assert_eq!(both, [true; 2]);
}

fn two_spans(moving: bool) -> (World, [RopeId; 2], RopePathId) {
    let mut w = World::new();
    let ends = [(-1.0625, 0.2), (0.0, -0.5), (1.125, 0.7)].map(|(x, vy)| {
        let pos = X * x + Y;
        if moving {
            w.add_moving(1.0, pos, Y * vy)
        } else {
            w.add_fixed(pos)
        }
        .centre()
    });
    let spans = [0, 1].map(|i| {
        w.add_straight_rope([ends[i], ends[i + 1]], 1.0, RHO, 4, law())
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    // This fixture measures movement and momentum of the original eight cells.
    w.set_guide_splitting(path, false).unwrap();
    (w, spans, path)
}

fn step_for(dq: f64) -> f64 {
    // Both terminal pieces have r=0.25 m. At equilibrium the 3D SLS pull
    // difference is 640*(0.125-0.0625)=40 N, independent of the time step.
    (dq * (0.25 * RHO) * (1.0625 + 1.125) * 0.5 / 40.0).sqrt()
}

fn nodes(w: &World, spans: [RopeId; 2]) -> Vec<Attachment> {
    let mut points = w.rope(spans[0]).unwrap().nodes().to_vec();
    points.extend_from_slice(&w.rope(spans[1]).unwrap().nodes()[1..]);
    points
}

fn momentum(w: &World, points: &[Attachment]) -> Vec3 {
    points.iter().fold(Vec3::ZERO, |p, at| {
        let b = w.body(at.body_id()).unwrap();
        p + b.centre.velocity_m_s * b.mass_kg.unwrap()
    })
}

#[test]
fn a_single_withdrawal_passes_two_original_pieces_and_preserves_vector_momentum() {
    let (mut w, spans, path) = two_spans(true);
    let points = nodes(&w, spans);
    assert!(w.name_attachment("observed node", points[3]));
    let before = momentum(&w, &points);
    w.step(step_for(0.57), Vec3::ZERO, |_| Ok(())).unwrap();
    near(
        w.rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m,
        0.57,
        1e-14,
    );
    near(
        (momentum(&w, &points) - before).length_and_direction().0,
        0.0,
        1e-14,
    );
    let sections = w.rope(spans[1]).unwrap().material_sections(0).unwrap();
    let ids = sections
        .iter()
        .map(|s| s.origin.unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        ids,
        [(spans[0], 1), (spans[0], 2), (spans[0], 3), (spans[1], 0)]
    );
    for (s, r) in sections.iter().zip([0.07, 0.25, 0.25, 0.25]) {
        near(s.rest_length_m, r, 1e-14);
        near(s.mass_kg(), RHO * r, 1e-14);
    }
    // The test uses symmetric half-lumps. Verify every physical body's
    // recorded rope mass against its two (or one) incident final pieces.
    let masses: Vec<_> = spans
        .into_iter()
        .flat_map(|id| {
            (0..4)
                .map(|i| w.segment_sample(id, i).unwrap().mass_kg)
                .collect::<Vec<_>>()
        })
        .collect();
    for (i, p) in points.iter().enumerate() {
        let expected =
            0.5 * (i.checked_sub(1).map_or(0.0, |j| masses[j]) + masses.get(i).unwrap_or(&0.0));
        near(w.body(p.body_id()).unwrap().rope_mass_kg, expected, 1e-14);
    }
}

#[test]
fn a_midstep_contact_relaxes_from_the_rezoned_reference_length() {
    let (mut w, spans, _) = two_spans(false);
    let dq = 0.33;
    let h = step_for(dq);
    w.add_plane(Plane::new(Vec3::ZERO, Y).unwrap());
    w.add_moving(1.0, Y * (0.5 * h), -Y);
    w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    near(w.constraint_events()[0].offset_s, 0.5 * h, 1e-14);
    let last = w.segment_sample(spans[0], 3).unwrap();
    let before_passage = last.rest_length_m + dq;
    let half_strain = 1.0625 * before_passage / (before_passage - 0.5 * dq) - 1.0;
    let expected = 0.0625 + (half_strain - 0.0625) * (-(-h / 0.02).exp_m1());
    near(last.history.retarded_strain(), expected, 2e-13);
    // Zero elapsed time in the mesh change adds no Maxwell relaxation.
    for i in 0..3 {
        near(
            w.segment_sample(spans[0], i)
                .unwrap()
                .history
                .retarded_strain(),
            0.0625,
            2e-13,
        );
    }
}

#[test]
fn attachment_limits_material_supply_and_a_later_geometry_failure_rolls_back() {
    let (mut w, spans, path) = two_spans(false);
    let points = nodes(&w, spans);
    let material_pin = points[2];
    assert!(w.name_attachment("material pin", material_pin));
    let anchor = w
        .add_fixed(w.attachment_state(material_pin).unwrap().position_m + Y * 0.1)
        .centre();
    w.add_static_sling([anchor, material_pin], 1.0).unwrap();
    let snapshot = |w: &World| {
        let state = points
            .iter()
            .map(|p| {
                let b = w.body(p.body_id()).unwrap();
                (b.centre, b.rope_mass_kg, b.constraint_impulse_n_s)
            })
            .collect::<Vec<_>>();
        let cells = spans.map(|id| {
            (0..4)
                .map(|i| {
                    w.rope(id)
                        .unwrap()
                        .material_sections(i)
                        .unwrap()
                        .iter()
                        .map(|s| (s.origin, s.rest_length_m, s.history().retarded_strain()))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        });
        (state, cells, w.rope_path(path).unwrap().passage(0).unwrap())
    };
    let start = snapshot(&w);
    assert_eq!(
        w.step(step_for(0.55), Vec3::ZERO, |_| Ok(())),
        Err(StepError::UnresolvedRopePassage)
    );
    assert_eq!(snapshot(&w), start);
    // The right end reaches its neighbour after the other span has been rezoned.
    let b = points[8];
    let neighbour = w.attachment_state(points[7]).unwrap().position_m;
    let bad = w.step(step_for(0.33), Vec3::ZERO, |f| {
        f.prescribe_support(
            b,
            PointState {
                position_m: neighbour,
                velocity_m_s: Vec3::ZERO,
            },
        )
    });
    assert_eq!(bad, Err(StepError::UndefinedRopeAxis));
    assert_eq!(snapshot(&w), start);
    w.step(step_for(0.33), Vec3::ZERO, |_| Ok(())).unwrap();
    near(
        w.segment_sample(spans[0], 0).unwrap().rest_length_m,
        0.25,
        1e-15,
    );
    near(
        w.segment_sample(spans[0], 1).unwrap().rest_length_m,
        0.25,
        1e-15,
    );
    assert_eq!(w.named_attachment("material pin"), Some(material_pin));
}

#[test]
fn two_guides_reserve_opposite_ends_without_spending_each_others_material() {
    let mut w = World::new();
    let points = [-1.125, 0.0, 1.0, 2.125].map(|x| w.add_fixed(X * x).centre());
    let spans = [0, 1, 2].map(|i| {
        w.add_straight_rope([points[i], points[i + 1]], 1.0, RHO, 4, law())
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    // This transport benchmark follows the original labels across both
    // eyes. A geometric merge deliberately replaces distinct labels by None.
    w.set_guide_splitting(path, true).unwrap();
    let step = |d: f64| (d * RHO * 0.25 * 1.0625 / 80.0).sqrt();
    assert_eq!(
        w.step(step(0.52), Vec3::ZERO, |_| Ok(())),
        Err(StepError::UnresolvedRopePassage)
    );
    w.step(step(0.37), Vec3::ZERO, |_| Ok(())).unwrap();
    let passed = |i| {
        w.rope_path(path)
            .unwrap()
            .passage(i)
            .unwrap()
            .paid_through_m
    };
    near(passed(0), -0.37, 1e-14);
    near(passed(1), 0.37, 1e-14);
    for (side, expected) in [
        [0.25, 0.12, 0.0, 0.0],
        [0.0, 0.13, 0.13, 0.0],
        [0.0, 0.0, 0.12, 0.25],
    ]
    .iter()
    .enumerate()
    {
        let mut lengths = [0.0; 4];
        let strand = w.rope(spans[side]).unwrap();
        for i in 0..strand.nodes().len() - 1 {
            for s in strand.material_sections(i).unwrap() {
                if s.origin.unwrap().0 == spans[1] {
                    lengths[s.origin.unwrap().1] += s.rest_length_m;
                    near(s.mass_kg(), s.rest_length_m * RHO, 1e-14);
                }
            }
        }
        for (r, want) in lengths.into_iter().zip(expected) {
            near(r, *want, 1e-14);
        }
    }
}

#[test]
fn a_bent_patch_samples_the_old_polyline_without_an_artificial_node_velocity() {
    let mut w = World::new();
    let angle = 20_f64.to_radians();
    let along = X * angle.cos() - Y * angle.sin();
    let mid = -X * 0.53125;
    let a = w.add_fixed(mid - along * 0.53125).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(Y * 1.125).centre();
    let left = w
        .add_shaped_rope(
            [(a, 0.25 * RHO), (g, 0.25 * RHO)],
            1.0,
            &[(
                PointState {
                    position_m: mid,
                    velocity_m_s: Vec3::ZERO,
                },
                0.5 * RHO,
            )],
            law(),
        )
        .unwrap();
    let right = w.add_straight_rope([g, b], 1.0, RHO, 2, law()).unwrap();
    let path = w.add_rope_path(&[left, right]).unwrap();
    // This controlled single kick checks the spatial remap in isolation.
    w.set_guide_mesh(path, fall_core::world::GuideMesh::Fixed)
        .unwrap();
    let point = w.rope(left).unwrap().nodes()[1];
    let dq = 0.6;
    let h = (dq * RHO * 0.5 * 1.09375 / 40.0).sqrt();
    // Cancel the physical nodal pull. All subsequent position change is mesh motion.
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    let counterforce = -w.body(point.body_id()).unwrap().applied_force_n;
    w.step(h, Vec3::ZERO, |f| f.add_force(point, counterforce))
        .unwrap();
    let terminal = w.segment_sample(left, 1).unwrap();
    let before_passage = terminal.rest_length_m + dq;
    let expected = mid - along * ((before_passage - 0.5) * 1.0625);
    let state = w.attachment_state(point).unwrap();
    near(
        (state.position_m - expected).length_and_direction().0,
        0.0,
        3e-14,
    );
    near(state.velocity_m_s.length_and_direction().0, 0.0, 3e-14);
    let chord = expected.length_and_direction().0;
    near(terminal.strain, chord / terminal.rest_length_m - 1.0, 1e-13);
    assert!(chord < before_passage * 1.0625);
    // Frozen Maxwell strain during rezoning. Undo the subsequent guide feed
    // in the reference length to isolate the load change at the kink.
    let mesh_pull = 800.0 * (chord / before_passage - 1.0) - 160.0 * 0.0625;
    near(mesh_pull, 29.47333307619, 1e-10);
}

#[test]
fn previously_softened_interior_material_reaches_the_other_span_with_its_own_strain() {
    let mut w = World::new();
    let ends = [-1.05, 0.0, 1.12].map(|x| w.add_fixed(X * x).centre());
    let spring = || PowerLawRope::new(1_000.0, 1.0);
    let recovery = || Retardation::new(3_000.0, 0.3, 0.0).with_impact_softening(200.0, 1_500.0);
    let spans = [0, 1].map(|i| {
        w.add_straight_rope([ends[i], ends[i + 1]], 1.0, RHO, 4, (spring(), recovery()))
            .unwrap()
    });
    // Impose a brief extension on the penultimate element before clipping.
    // Then return the mesh to its original straight geometry and zero velocity.
    let interior = w.rope(spans[0]).unwrap().nodes()[1..4].to_vec();
    let initial: Vec<_> = interior
        .iter()
        .map(|&a| w.attachment_state(a).unwrap().position_m)
        .collect();
    let dt = 0.0002;
    for offset in [0.07, 0.0, 0.0] {
        w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        let loads: Vec<_> = interior
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let body = w.body(a.body_id()).unwrap();
                let target = initial[i] + if i == 2 { X * offset } else { Vec3::ZERO };
                let velocity = (target - body.centre.position_m) / dt;
                (
                    a,
                    (velocity - body.centre.velocity_m_s) * (body.mass_kg.unwrap() / dt)
                        - body.applied_force_n,
                )
            })
            .collect();
        w.step(dt, Vec3::ZERO, |f| {
            for (a, force) in loads {
                f.add_force(a, force)?;
            }
            Ok(())
        })
        .unwrap();
    }
    let marked = w.segment_sample(spans[0], 2).unwrap().history;
    assert!(marked.is_softened());
    assert!(!w.segment_sample(spans[0], 3).unwrap().history.is_softened());
    let path = w.add_rope_path(&spans).unwrap();
    // Isolate how the incoming section advances in its first receiving cell.
    w.set_guide_splitting(path, false).unwrap();
    let [a, b] = w.guide_sample(path, 0).unwrap().strands;
    let h = (0.53 * RHO * 0.25 * a.stretch_ratio.midpoint(b.stretch_ratio)
        / (b.tension_n - a.tension_n))
        .sqrt();
    let start = w.segment_sample(spans[1], 0).unwrap().strain;
    w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    let cell = w.segment_sample(spans[1], 0).unwrap();
    let sections = w.rope(spans[1]).unwrap().material_sections(0).unwrap();
    let cut = sections
        .iter()
        .find(|s| s.origin == Some((spans[0], 2)))
        .unwrap();
    near(cut.rest_length_m, 0.25, 1e-14);
    assert!(cut.history().is_softened());
    assert!(
        !sections
            .iter()
            .find(|s| s.origin == Some((spans[0], 3)))
            .unwrap()
            .history()
            .is_softened()
    );
    let fall_core::world::SegmentHistory::PowerLaw(mut expected) = marked else {
        unreachable!()
    };
    recovery().advance(&spring(), &mut expected, start, cell.strain, h);
    near(
        cut.history().retarded_strain(),
        expected.retarded_strain(),
        1e-13,
    );
}
