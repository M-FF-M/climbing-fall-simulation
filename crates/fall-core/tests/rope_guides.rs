use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{Attachment, PointState, RopeId, RopeMaterial, SegmentDamping, World};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);

fn law() -> RopeMaterial {
    // At initialization the Maxwell arm is relaxed, leaving K_eq = 800 N.
    StandardLinearSolid::from_compliance(0.001, 0.8, 0.05).into()
}

fn span(w: &mut World, a: Attachment, b: Attachment) -> RopeId {
    w.add_straight_rope([a, b], 1.0, 0.064, 4, law()).unwrap()
}

fn near(v: f64, expected: f64, tolerance: f64) {
    assert!((v - expected).abs() <= tolerance, "{v} vs {expected}");
}

fn same(a: Vec3, b: Vec3) {
    near((a - b).length_and_direction().0, 0.0, 2e-10);
}

#[test]
fn fixed_guide_turns_through_zero_right_angle_and_reversal() {
    for (direction, angle, magnitude) in [
        (X, 0.0, 0.0),
        (Z, std::f64::consts::FRAC_PI_2, 100.0 * 2.0_f64.sqrt()),
        (-X, std::f64::consts::PI, 200.0),
    ] {
        let mut w = World::new();
        let a = w.add_fixed(-X * 1.125).centre();
        let g = w.add_fixed(Vec3::ZERO).centre();
        let b = w.add_fixed(direction * 1.125).centre();
        let left = span(&mut w, a, g);
        let right = span(&mut w, g, b);
        let path = w.add_rope_path(&[left, right]).unwrap();
        w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        let s = w.guide_sample(path, 0).unwrap();
        assert_eq!(s.attachment, g);
        assert_eq!(s.strands.map(|s| s.outward), [-X, direction]);
        assert_eq!(s.strands.map(|s| s.tension_n), [100.0; 2]);
        near(s.turning_angle_rad().unwrap(), angle, 1e-14);
        let load = s.tension_resultant_n();
        near(load.length_and_direction().0, magnitude, 1e-12);
        same(load, (direction - X) * 100.0);
        same(s.rope_force_n(), load);
        same(
            w.body(g.body_id()).unwrap().support_reaction_n().unwrap(),
            -load,
        );
        println!(
            "turn {:.0} degrees, guide load {:.6} N",
            angle.to_degrees(),
            magnitude
        );
    }
}

#[test]
fn moving_guide_receives_the_two_pulls_once_alongside_an_external_load() {
    let mut w = World::new();
    let velocity = Vec3::new(0.1, 0.3, -0.5);
    let a = w.add_fixed(-X * 1.125).centre();
    let g = w.add_moving(0.8, Vec3::ZERO, velocity).centre();
    let b = w.add_fixed(Z * 1.0625).centre();
    let left = span(&mut w, a, g);
    let right = span(&mut w, g, b);
    let mass = w.body(g.body_id()).unwrap().mass_kg.unwrap();
    near(mass, 0.816, 1e-15); // Two half-pieces of 8 g each.
    let path = w.add_rope_path(&[left, right]).unwrap();
    let h = 0.0005;
    let pull = -X * 100.0 + Z * 50.0;
    same(w.guide_sample(path, 0).unwrap().rope_force_n(), pull);
    let other = Y * 2.0;
    w.step(h, Vec3::ZERO, |f| f.add_force(g, other)).unwrap();
    let body = w.body(g.body_id()).unwrap();
    same(body.applied_force_n, pull + other);
    same(
        body.centre.velocity_m_s,
        velocity + (pull + other) * (h / mass),
    );
    // The sample at the new positions also agrees with a fresh force evaluation.
    let next = w.guide_sample(path, 0).unwrap().rope_force_n();
    assert!((next - pull).length_and_direction().0 > 0.01);
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    same(w.body(g.body_id()).unwrap().applied_force_n, next);
}

#[test]
fn two_strands_load_a_moving_carabiner_on_a_taut_sling() {
    let mut w = World::new();
    let bolt = w.add_fixed(Y * 0.2).centre();
    let g = w.add_moving(0.05, Vec3::ZERO, Vec3::ZERO).centre();
    let sling = w.add_static_sling([bolt, g], 0.2).unwrap();
    // At 6.25% equilibrium strain each strand pulls with 50 N. The equal
    // sideways components cancel, and each strand pulls down with 40 N.
    let a = w.add_fixed(Vec3::new(-0.6, -0.8, 0.0) * 1.0625).centre();
    let b = w.add_fixed(Vec3::new(0.6, -0.8, 0.0) * 1.0625).centre();
    let left = span(&mut w, a, g);
    let right = span(&mut w, g, b);
    let path = w.add_rope_path(&[left, right]).unwrap();
    for _ in 0..10 {
        let load = w.guide_sample(path, 0).unwrap().rope_force_n();
        same(load, -Y * 80.0);
        w.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
        same(w.attachment_state(g).unwrap().position_m, Vec3::ZERO);
        same(w.body(g.body_id()).unwrap().applied_force_n, load);
        near(w.sling(sling).unwrap().load.mean_tension_n, 80.0, 1e-10);
    }
}

#[test]
fn bent_spans_use_local_tangents_and_include_bending_and_damping_in_the_body_load() {
    let mut w = World::new();
    let a = w.add_fixed(-X - Y).centre();
    let g = w.add_moving(1.0, Vec3::ZERO, Vec3::ZERO).centre();
    let b = w.add_fixed(Z + Y).centre();
    let material = || {
        law()
            .with_bending_rigidity(0.04)
            .with_damping(SegmentDamping::new(2.0, 3.0))
    };
    let left_node = PointState {
        position_m: -X * 0.6,
        velocity_m_s: X * 0.5 + Y,
    };
    let right_node = PointState {
        position_m: Z * 0.55,
        velocity_m_s: -X,
    };
    let left = w
        .add_shaped_rope(
            [(a, 0.01), (g, 0.01)],
            1.0,
            &[(left_node, 0.02)],
            material(),
        )
        .unwrap();
    let right = w
        .add_shaped_rope(
            [(g, 0.01), (b, 0.01)],
            1.0,
            &[(right_node, 0.02)],
            material(),
        )
        .unwrap();
    let path = w.add_rope_path(&[left, right]).unwrap();
    let s = w.guide_sample(path, 0).unwrap();
    near(
        s.turning_angle_rad().unwrap(),
        std::f64::consts::FRAC_PI_2,
        1e-14,
    );
    // Left material pull 160 N and axial damping −2 N. Right pull 80 N.
    same(s.tension_resultant_n(), -X * 158.0 + Z * 80.0);
    let bend = w.rope(left).unwrap().bend_sample(1).unwrap().forces_n[2]
        + w.rope(right).unwrap().bend_sample(1).unwrap().forces_n[0];
    same(
        s.rope_force_n(),
        s.tension_resultant_n()
            + (Y - X) * 6.0
            + bend
            + w.guide_bend_sample(path, 0).unwrap().forces_n[1],
    );
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    same(
        w.body(g.body_id()).unwrap().applied_force_n,
        s.rope_force_n(),
    );
}

#[test]
fn compressed_and_coincident_strands_have_zero_tensile_pull() {
    for coincident in [false, true] {
        let mut w = World::new();
        let a = w
            .add_fixed(-X * if coincident { 0.0 } else { 0.875 })
            .centre();
        let g = w.add_fixed(Vec3::ZERO).centre();
        let b = w.add_fixed(Y * 1.125).centre();
        // A tension-only material permits a collapsed piece. A compressed
        // signed SLS still exerts its full local pushing force on the guide.
        let material = if coincident {
            let recovery =
                Retardation::new(30_000.0, 1.0, 2.0).with_impact_softening(500.0, 7000.0);
            RopeMaterial::with_compression(PowerLawRope::new(8000.0, 1.25), recovery, 0.0)
                .with_bending_rigidity(0.0)
        } else {
            law()
        };
        let left = w
            .add_straight_rope([a, g], 1.0, 0.064, 1, material)
            .unwrap();
        let right = span(&mut w, g, b);
        let path = w.add_rope_path(&[left, right]).unwrap();
        let s = w.guide_sample(path, 0).unwrap();
        assert_eq!(s.strands[0].tension_n, 0.0);
        assert_eq!(s.turning_angle_rad().is_none(), coincident);
        same(s.tension_resultant_n(), Y * 100.0);
        same(
            s.rope_force_n(),
            if coincident {
                Y * 100.0
            } else {
                (X + Y) * 100.0
            },
        );
        w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        same(
            w.body(g.body_id()).unwrap().applied_force_n,
            s.rope_force_n(),
        );
    }
}

#[test]
fn path_registration_checks_identity_connectivity_and_unique_span_membership_atomically() {
    let mut w = World::new();
    let a = w.add_fixed(-X).centre();
    let g = w.add_fixed(Vec3::ZERO).centre();
    let other = w.add_fixed(Vec3::ZERO).centre();
    let b = w.add_fixed(Z).centre();
    let left = span(&mut w, a, g);
    let middle = span(&mut w, g, b);
    let right = span(&mut w, b, a);
    let separate = span(&mut w, other, b);
    for invalid in [
        &[][..],
        &[left, separate],
        &[middle, left],
        &[left, middle, right, left],
    ] {
        assert!(w.add_rope_path(invalid).is_none());
    }
    let spans = [left, middle, right];
    let path = w.add_rope_path(&spans).unwrap();
    assert_eq!(w.rope_path(path).unwrap().spans(), spans);
    assert_eq!(w.guide_sample(path, 0).unwrap().attachment, g);
    assert_eq!(w.guide_sample(path, 1).unwrap().attachment, b);
    assert!(w.guide_sample(path, 2).is_none());
    assert!(w.guide_sample(path, usize::MAX).is_none());
    assert!(w.add_rope_path(&[separate, right]).is_none());
    let plain = w.add_rope_path(&[separate]).unwrap();
    assert!(w.guide_sample(plain, 0).is_none());
}
