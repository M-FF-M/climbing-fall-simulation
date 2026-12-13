use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    BendSample, GuideFriction, GuideMesh, RopeEndKind, RopeMaterial, SegmentDamping, World,
};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);
const B: f64 = 0.0004;

fn material(b: f64) -> RopeMaterial {
    RopeMaterial::from(StandardLinearSolid::from_compliance(1.0 / 128.0, 1.0, 0.05))
        .with_bending_rigidity(b)
        .with_damping(SegmentDamping::OFF)
}

fn near(got: f64, expected: f64, tol: f64) {
    assert!((got - expected).abs() <= tol, "{got} vs {expected}");
}

fn sample(x: [Vec3; 3], rigidities: [f64; 2]) -> BendSample {
    let mut w = World::new();
    let at = x.map(|p| w.add_fixed(p).centre());
    let spans = [0, 1].map(|i| {
        w.add_straight_rope([at[i], at[i + 1]], 0.1, 0.064, 1, material(rigidities[i]))
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    w.guide_bend_sample(path, 0).unwrap()
}

#[test]
fn analytic_forces_are_energy_gradients_including_a_disappearing_tail() {
    // Both sides of the short-chord transition and an oblique 3D geometry.
    for scale in [1.0, 0.12, 0.05] {
        let x = [
            -X * (0.12 * scale) + Z * (0.02 * scale),
            Vec3::ZERO,
            Y * 0.1 - Z * 0.03,
        ];
        let s = sample(x, [B, 2.0 * B]);
        let mut net_torque = Vec3::ZERO;
        for i in 0..3 {
            net_torque = net_torque + x[i].cross(s.forces_n[i]);
            for axis in [X, Y, Z] {
                let h = 2e-8;
                let mut plus = x;
                let mut minus = x;
                plus[i] = plus[i] + axis * h;
                minus[i] = minus[i] - axis * h;
                let derivative = (sample(plus, [B, 2.0 * B]).stored_energy_j
                    - sample(minus, [B, 2.0 * B]).stored_energy_j)
                    / (2.0 * h);
                near(s.forces_n[i].dot(axis), -derivative, 2e-9);
            }
        }
        near(net_torque.length_and_direction().0, 0.0, 1e-16);
        near(
            (s.forces_n[0] + s.forces_n[1] + s.forces_n[2])
                .length_and_direction()
                .0,
            0.0,
            1e-15,
        );
        let reversed = sample([x[2], x[1], x[0]], [2.0 * B, B]);
        near(reversed.stored_energy_j, s.stored_energy_j, 1e-16);
        assert_eq!(
            reversed.forces_n,
            [s.forces_n[2], s.forces_n[1], s.forces_n[0]]
        );
    }
}

#[test]
fn straight_and_folded_rope_have_finite_limits_and_the_turn_unloads_on_collapse() {
    let k = B / 0.12;
    for (out, energy) in [(X, 0.0), (-X, 2.0 * k), (Y, k)] {
        let s = sample([-X * 0.1, Vec3::ZERO, out * 0.1], [B; 2]);
        near(s.stored_energy_j, energy, 1e-16);
        if out != Y {
            assert_eq!(s.forces_n, [Vec3::ZERO; 3]);
        }
    }
    let floppy = sample([-X * 0.1, Vec3::ZERO, Y * 0.1], [B, 0.0]);
    assert_eq!(floppy.forces_n, [Vec3::ZERO; 3]);
    for l in [1e-7, 1e-10] {
        let s = sample([-X * l, Vec3::ZERO, Y * 0.1], [B; 2]);
        assert!(s.stored_energy_j <= 3.0 * k * (l / 0.02).powi(2));
        assert!(
            s.forces_n
                .iter()
                .all(|f| f.length_and_direction().0 < 80.0 * l)
        );
    }
    // Zero compression permits coincident spatial endpoints with distinct IDs.
    let mut w = World::new();
    let at = [Vec3::ZERO, Vec3::ZERO, Y * 0.1].map(|p| w.add_fixed(p).centre());
    let law = RopeMaterial::with_compression(
        PowerLawRope::new(8000.0, 1.25),
        Retardation::new(30000.0, 1.0, 2.0).with_impact_softening(500.0, 7000.0),
        0.0,
    )
    .with_bending_rigidity(B);
    let spans = [0, 1].map(|i| {
        w.add_straight_rope([at[i], at[i + 1]], 0.1, 0.064, 1, law.clone())
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    assert_eq!(w.guide_bend_sample(path, 0).unwrap(), floppy);
}

#[test]
fn neighbouring_eyes_share_endpoint_loads_once_and_obey_the_contact_setting() {
    let mut w = World::new();
    let at = [-X * 0.1, Vec3::ZERO, Y * 0.1, (Y + Z) * 0.1]
        .map(|p| w.add_moving(0.01, p, Vec3::ZERO).centre());
    let spans = [0, 1, 2].map(|i| {
        w.add_straight_rope([at[i], at[i + 1]], 0.1, 0.064, 1, material(B))
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    for l in [0.0, -0.01, f64::INFINITY, f64::NAN] {
        assert!(w.set_guide_contact_length(path, Some(l)).is_none());
    }
    let s = w.guide_bend_sample(path, 0).unwrap();
    near(s.stored_energy_j, B / 0.12, 1e-16);
    w.set_guide_contact_length(path, Some(0.04)).unwrap();
    near(
        w.guide_bend_sample(path, 0).unwrap().stored_energy_j,
        B / 0.14,
        1e-16,
    );
    for contact in [Some(0.02), None] {
        w.set_guide_contact_length(path, contact).unwrap();
        let [a, b] = [0, 1].map(|i| w.guide_bend_sample(path, i).unwrap().forces_n);
        let expected = [a[0], a[1] + b[0], a[2] + b[1], b[2]];
        w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        for i in 0..4 {
            assert_eq!(
                w.body(at[i].body_id()).unwrap().applied_force_n,
                expected[i]
            );
        }
        for i in 0..2 {
            let g = w.guide_sample(path, i).unwrap();
            assert_eq!(g.tension_resultant_n(), Vec3::ZERO);
            assert_eq!(g.rope_force_n(), expected[i + 1]);
        }
    }
}

#[test]
fn bending_leaves_stick_slip_thresholds_and_passage_work_at_fixed_geometry_intact() {
    for (length, slips) in [(1.11, false), (1.25, true)] {
        let mut w = World::new();
        let at = [-X * 1.1, Vec3::ZERO, Y * length].map(|p| w.add_fixed(p).centre());
        let spans = [0, 1].map(|i| {
            w.add_straight_rope([at[i], at[i + 1]], 1.0, 0.064, 1, material(B))
                .unwrap()
        });
        let path = w.add_rope_path(&spans).unwrap();
        w.set_guide_friction(path, 0, GuideFriction::new(0.125, 0.125).unwrap())
            .unwrap();
        let mut free = w.clone();
        free.set_guide_contact_length(path, None).unwrap();
        for _ in 0..10 {
            for world in [&mut w, &mut free] {
                world.step(0.0001, Vec3::ZERO, |_| Ok(())).unwrap();
            }
            let a = w.rope_path(path).unwrap().passage(0).unwrap();
            assert_eq!(a, free.rope_path(path).unwrap().passage(0).unwrap());
            assert_eq!(a.paid_through_m > 0.0, slips);
            assert_eq!(a.friction_loss_j > 0.0, slips);
        }
    }
}

#[test]
fn bare_tip_clears_a_loaded_bend_and_the_eye_loses_its_reaction() {
    for reversed in [false, true] {
        let mut w = World::new();
        let tip = w.add_moving(0.03, -X * (0.125 * 0.875), X * 7.0).centre();
        let eye = w.add_fixed(Vec3::ZERO).centre();
        let end = w.add_fixed(Y * (0.875 * 1.125)).centre();
        let mut kinds = [RopeEndKind::Bare, RopeEndKind::Tied];
        let mut spans = [([tip, eye], 0.125), ([eye, end], 0.875)].map(|(mut pair, l)| {
            if reversed {
                pair.reverse();
            }
            w.add_straight_rope(pair, l, 0.125, 1, material(B)).unwrap()
        });
        if reversed {
            spans.reverse();
            kinds.reverse();
        }
        let path = w.add_rope_path_with_ends(&spans, kinds).unwrap();
        let s = w.guide_bend_sample(path, 0).unwrap();
        assert!(s.stored_energy_j > 0.0);
        // Cancel the tip's initial loads so that it reaches the fixed eye
        // exactly at the independently forecast guide-passage event.
        w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        let hold = -w.body(tip.body_id()).unwrap().applied_force_n;
        let h = 1.0 / 32.0;
        let forecast = w.predict_rope_end_arrivals(h).unwrap();
        w.step(h, Vec3::ZERO, |f| f.add_force(tip, hold)).unwrap();
        assert_eq!(w.rope_end_events(), forecast);
        assert_eq!(w.rope_path(path).unwrap().spans().len(), 1);
        assert!(w.guide_bend_sample(path, 0).is_none());
        w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(w.body(eye.body_id()).unwrap().applied_force_n, Vec3::ZERO);
    }
}

#[test]
fn adaptive_eye_bending_reduces_the_step_when_axial_stiffness_is_negligible() {
    let mut w = World::new();
    let eye = w.add_moving(0.001, Vec3::ZERO, Vec3::ZERO).centre();
    let [a, b] = [-X * 0.02, Y * 0.02].map(|p| w.add_fixed(p).centre());
    let law = RopeMaterial::from(StandardLinearSolid::from_compliance(100.0, 1.0, 0.1))
        .with_bending_rigidity(B);
    let spans = [[a, eye], [eye, b]].map(|pair| {
        w.add_straight_rope(pair, 0.02, 0.064, 1, law.clone())
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    let mut free = w.clone();
    free.set_guide_contact_length(path, None).unwrap();
    let mut fine = w.clone();
    fine.set_guide_mesh(path, GuideMesh::Fixed).unwrap();
    let mut coarse = fine.clone();
    let h = 0.005;
    free.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(free.last_step_intervals_s(), &[h]);
    w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    assert!(w.last_step_intervals_s().len() > 1);
    coarse.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    for _ in 0..128 {
        fine.step(h / 128.0, Vec3::ZERO, |_| Ok(())).unwrap();
    }
    let shifted = |world: &World| world.attachment_state(eye).unwrap().position_m;
    let error = |world: &World| (shifted(world) - shifted(&fine)).length_and_direction().0;
    assert!(
        error(&w) < 0.65 * error(&coarse),
        "adaptive {}, coarse {}",
        error(&w),
        error(&coarse)
    );
}

#[test]
fn forced_merge_accounts_for_the_changed_bearing_energy_at_a_splice() {
    let mut w = World::new();
    let [a, eye, b] = [-X * 0.1, Vec3::ZERO, Y * 0.2].map(|p| w.add_fixed(p).centre());
    let left = w
        .add_straight_rope([a, eye], 0.1, 0.064, 1, material(B))
        .unwrap();
    let right = w
        .add_straight_rope([eye, b], 0.2, 0.064, 1, material(2.0 * B))
        .unwrap();
    let path = w.add_rope_path(&[left, right]).unwrap();
    let joined = w.guide_bend_sample(path, 0).unwrap().stored_energy_j;
    let compliance = (0.1 + 0.02) / (2.0 * B) + (0.2 + 0.02) / (4.0 * B);
    near(joined, 1.0 / compliance, 1e-16);
    // Both spans start straight and unstretched. Only the eye stores energy.
    // The short chord is inside the taper before repair, outside it afterwards.
    w.split_rope_piece(left, 0, 0.995).unwrap();
    let before = w.guide_bend_sample(path, 0).unwrap().stored_energy_j;
    w.step(1e-6, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(w.forced_merges().len(), 1);
    near(w.forced_merges()[0].stored_change_j, joined - before, 1e-15);
}
