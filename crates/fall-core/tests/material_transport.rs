use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{PointState, RopeMaterial, SegmentHistory, StepError, World};

#[path = "../examples/fixtures/marked_rope.rs"]
mod fixture;

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

fn near(got: f64, expected: f64, tolerance: f64) {
    assert!((got - expected).abs() <= tolerance, "{got} vs {expected}");
}

#[test]
fn two_guides_preserve_material_order_when_both_reverse_across_a_boundary() {
    let mut w = World::new();
    let ends = [-1.0, 0.0, 1.06, 2.06].map(|x| w.add_fixed(X * x).centre());
    let densities = [0.05, 0.07, 0.09];
    let spans = [0, 1, 2].map(|i| {
        w.add_straight_rope(
            [ends[i], ends[i + 1]],
            1.0,
            densities[i],
            1,
            StandardLinearSolid::from_compliance(0.001, 1.0, 0.01),
        )
        .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    let h = 0.001;
    w.step(h, Vec3::ZERO, |f| {
        for (at, x) in [(ends[0], -1.35), (ends[3], 2.41)] {
            f.prescribe_support(
                at,
                PointState {
                    position_m: X * x,
                    velocity_m_s: Vec3::ZERO,
                },
            )?;
        }
        Ok(())
    })
    .unwrap();
    let middle = w.rope(spans[1]).unwrap().material_sections(0).unwrap();
    assert_eq!(
        middle
            .iter()
            .map(|s| s.origin.unwrap().0)
            .collect::<Vec<_>>(),
        spans
    );
    w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    let q = [0, 1].map(|i| {
        w.rope_path(path)
            .unwrap()
            .passage(i)
            .unwrap()
            .paid_through_m
    });
    assert!(q[0] < 0.0 && q[1] > 0.0);
    let mut origins = [0.0; 3];
    let expected = [
        vec![spans[0], spans[1]],
        vec![spans[1]],
        vec![spans[1], spans[2]],
    ];
    for (i, rope) in spans.iter().enumerate() {
        let parts = w.rope(*rope).unwrap().material_sections(0).unwrap();
        assert_eq!(
            parts
                .iter()
                .map(|s| s.origin.unwrap().0)
                .collect::<Vec<_>>(),
            expected[i]
        );
        let cell = w.segment_sample(*rope, 0).unwrap();
        near(cell.mass_kg, parts.iter().map(|s| s.mass_kg()).sum(), 1e-14);
        for part in parts {
            let j = spans
                .iter()
                .position(|id| *id == part.origin.unwrap().0)
                .unwrap();
            origins[j] += part.rest_length_m;
            near(part.mass_kg(), densities[j] * part.rest_length_m, 1e-14);
        }
    }
    for len in origins {
        near(len, 1.0, 1e-14);
    }
}

#[test]
fn finite_softened_mark_crosses_the_guide_in_full_in_both_directions() {
    let mut width = 0.0;
    let mut was_wholly_left = false;
    let mut returned_right = false;
    fixture::run(20, |t, world, spans, passage| {
        let mut mark = [0.0; 2];
        let mut original_lengths = [0.0; 2];
        let mut total_mass = 0.0;
        let mut found_original_right = false;
        for (i, rope) in spans.iter().enumerate() {
            let mesh = world.rope(*rope).unwrap();
            let cell = world.segment_sample(*rope, 0).unwrap();
            let mut rest = 0.0;
            let mut mass = 0.0;
            let mut force = 0.0;
            let mut energy = 0.0;
            for s in mesh.material_sections(0).unwrap() {
                let original = usize::from(s.origin.unwrap().0 == spans[1]);
                // Material order must survive a cut crossing several sections.
                assert!(original == 1 || !found_original_right);
                found_original_right |= original == 1;
                let density = [fixture::INCOMING_DENSITY, fixture::OUTGOING_DENSITY][original];
                near(s.mass_kg(), s.rest_length_m * density, 3e-14);
                original_lengths[original] += s.rest_length_m;
                let z = s.history().retarded_strain();
                let softened = s.history().is_softened();
                if original == 0 && softened {
                    mark[i] += s.rest_length_m;
                    assert!(z > 0.0);
                }
                let elastic = (cell.strain - z).max(0.0);
                let compression = cell.strain.min(0.0);
                let kc = RopeMaterial::REFERENCE_COMPRESSION_N;
                force += s.rest_length_m * (1_000.0 * elastic + kc * compression);
                energy += s.rest_length_m
                    * 0.5
                    * (1_000.0 * elastic.powi(2)
                        + (if softened { 1_500.0 } else { 3_000.0 }) * z.powi(2)
                        + kc * compression.powi(2));
                rest += s.rest_length_m;
                mass += s.mass_kg();
            }
            near(force / rest, cell.axial_force_n, 1e-10);
            near(energy, cell.stored_energy_j, 1e-11);
            near(rest, cell.rest_length_m, 4e-14);
            near(mass, cell.mass_kg, 3e-14);
            total_mass += mass;
        }
        near(original_lengths[0], 1.0, 4e-14);
        near(original_lengths[1], 1.0, 4e-14);
        near(total_mass, 0.150, 4e-14);
        if (t - 0.011).abs() < 1e-12 {
            width = mark[1];
            assert!((0.025..0.055).contains(&width));
            near(mark[0], 0.0, 1e-14);
        }
        if t > 0.011 && width > 0.0 {
            // Independent interval intersection in original rope coordinates.
            let right = passage.paid_through_m.clamp(0.0, width);
            near(mark[1], right, 4e-14);
            near(mark[0], width - right, 4e-14);
            was_wholly_left |= mark[1] == 0.0;
            returned_right |= was_wholly_left && mark[0] == 0.0;
        }
    });
    assert!(was_wholly_left && returned_right);
}

#[test]
fn joining_sls_sections_preserves_their_total_dashpot_extension() {
    let mut w = World::new();
    let a = w.add_fixed(-X * 1.04).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(Y * 1.12).centre();
    let left = w
        .add_straight_rope(
            [a, g],
            1.0,
            0.06,
            1,
            StandardLinearSolid::from_compliance(0.001, 0.5, 0.005),
        )
        .unwrap();
    let right = w
        .add_straight_rope(
            [g, b],
            1.0,
            0.09,
            1,
            (
                PowerLawRope::new(1_000.0, 1.0),
                Retardation::new(3_000.0, 0.1, 0.0).with_impact_softening(200.0, 1_500.0),
            ),
        )
        .unwrap();
    let path = w.add_rope_path(&[left, right]).unwrap();
    let h = 0.001;
    let relax = |z: f64, strain: f64| z + (strain - z) * (-(-h / 0.005_f64).exp_m1());
    let mut q_old = 0.0;
    let mut z_old = 0.04;
    for _ in 0..4 {
        let donor_z = w.segment_sample(left, 0).unwrap().history.retarded_strain();
        let receiver_strain = w.segment_sample(right, 0).unwrap().strain;
        w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
        let q = w
            .rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m;
        assert!(q > q_old);
        let material = w.rope(right).unwrap().material_sections(0).unwrap();
        assert_eq!(material.len(), 2);
        assert_eq!(material[0].origin, Some((left, 0)));
        assert!(matches!(
            material[0].history(),
            SegmentHistory::SignedSls(_)
        ));
        assert!(matches!(material[1].history(), SegmentHistory::PowerLaw(_)));
        // Independent superposition, evolving the old and incoming intervals
        // separately with the donor's SLS relaxation time inside the recipient.
        let extension =
            q_old * relax(z_old, receiver_strain) + (q - q_old) * relax(donor_z, receiver_strain);
        z_old = extension / q;
        q_old = q;
        near(material[0].history().retarded_strain(), z_old, 3e-15);
        near(material[0].rest_length_m, q, 3e-15);
    }
}

#[test]
fn an_initially_massless_support_share_can_give_all_arriving_mass_back() {
    let mut w = World::new();
    let a = w.add_fixed(-X * 1.125).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(Y * 1.125).centre();
    let elastic = || StandardLinearSolid::from_compliance(1.0 / 800.0, 1.0, 0.05);
    let left = w
        .add_straight_rope([a, g], 1.0, 0.064, 1, elastic())
        .unwrap();
    let right = w
        .add_shaped_rope([(g, 0.064), (b, 0.0)], 1.0, &[], elastic())
        .unwrap();
    let path = w.add_rope_path(&[left, right]).unwrap();
    let h = 0.0001;
    for i in 1..=2000 {
        let shift = 0.006 * (79.0 * h * f64::from(i)).sin();
        w.step(h, Vec3::ZERO, |f| {
            for (at, pos) in [(a, -X * (1.125 - shift)), (b, Y * (1.125 + shift))] {
                f.prescribe_support(
                    at,
                    PointState {
                        position_m: pos,
                        velocity_m_s: Vec3::ZERO,
                    },
                )?;
            }
            Ok(())
        })
        .unwrap();
        let q = w
            .rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m;
        // Only incoming material supplies a share on b. Its other half stays on g.
        near(
            w.body(b.body_id()).unwrap().rope_mass_kg,
            0.032 * q.max(0.0),
            2e-15,
        );
    }
}

#[test]
fn failed_step_discards_a_cut_and_its_upward_threshold_crossing() {
    let mut w = World::new();
    let a = w.add_fixed(-X * 1.05).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(Y * 1.35).centre();
    let spans = [[a, g], [g, b]].map(|ends| {
        w.add_straight_rope(
            ends,
            1.0,
            0.07,
            1,
            (
                PowerLawRope::new(1_000.0, 1.0),
                Retardation::new(3_000.0, 0.10, 0.0).with_impact_softening(200.0, 1_500.0),
            ),
        )
        .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    let h = 0.001;
    // The donor has been cut before this prescribed end creates a coincident pair.
    let outcome = w.step(h, Vec3::ZERO, |f| {
        f.prescribe_support(
            b,
            PointState {
                position_m: Vec3::ZERO,
                velocity_m_s: Vec3::ZERO,
            },
        )
    });
    assert_eq!(outcome, Err(StepError::UndefinedRopeAxis));
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    for id in spans {
        let parts = w.rope(id).unwrap().material_sections(0).unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].rest_length_m, 1.0);
        assert!(!parts[0].history().is_softened());
        assert_eq!(parts[0].history().retarded_strain(), 0.0);
    }
    assert_eq!(
        w.rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m,
        0.0
    );
    w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    let r = w.rope(spans[1]).unwrap().material_sections(0).unwrap();
    assert_eq!(r.len(), 2);
    assert!(r[0].history().is_softened());
    assert!(!r[1].history().is_softened()); // initially overloaded, no upward crossing
}
