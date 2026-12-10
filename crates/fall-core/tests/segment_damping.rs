use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{RopeMaterial, SegmentDamping, World};

fn x(m: f64) -> Vec3 {
    Vec3::new(m, 0.0, 0.0)
}

fn elastic() -> RopeMaterial {
    // Exactly Hookean. The Maxwell spring has zero stiffness.
    StandardLinearSolid::from_compliance(0.2, 1.0, 0.1).into()
}

fn fitted() -> RopeMaterial {
    let recover = Retardation::new(30_000.0, 0.1, 0.0).with_impact_softening(2_000.0, 7_000.0);
    (PowerLawRope::new(8_000.0, 1.25), recover).into()
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!(
        (a - b).abs() <= tolerance,
        "{a} vs {b}, tolerance {tolerance}"
    );
}

fn close_vec(a: Vec3, b: Vec3) {
    close((a - b).length_and_direction().0, 0.0, 2e-14);
}

#[test]
fn oblique_loads_match_js_for_two_moving_ends_and_for_a_fixed_support() {
    // Reference loads from RopeSegment.applyRopeForces(), L=L0=5 m, no draw
    // or gravity. Both cases have the same relative velocity (2,1,4) m/s.
    let axis = Vec3::new(0.6, 0.8, 0.0);
    let relative = Vec3::new(2.0, 1.0, 4.0);
    for (fixed, js_force, side_loss) in [
        (false, Vec3::new(0.0272, 0.0296, 0.016), 0.068),
        (true, Vec3::new(0.024, 0.032, 0.0), 0.0),
    ] {
        let mut world = World::new();
        let velocity = if fixed {
            Vec3::ZERO
        } else {
            Vec3::new(-1.0, 2.0, -3.0)
        };
        let a = if fixed {
            world.add_fixed(Vec3::ZERO)
        } else {
            world.add_moving(1.0, Vec3::ZERO, velocity)
        };
        let b = world.add_moving(1.0, Vec3::new(3.0, 4.0, 0.0), velocity + relative);
        let material = elastic().with_damping(SegmentDamping::JS_BASELINE);
        let id = world
            .add_straight_rope([a.centre(), b.centre()], 5.0, 0.06, 1, material)
            .unwrap();
        let s = world.segment_sample(id, 0).unwrap();
        assert_eq!(
            (s.strain, s.axial_force_n, s.stored_energy_j),
            (0.0, 0.0, 0.0)
        );
        close(s.damping.stretch_force_n, 0.04, 1e-14);
        close_vec(
            axis * s.damping.stretch_force_n + s.damping.transverse_force_on_a_n,
            js_force,
        );
        close(s.damping.stretch_loss_w, 0.08, 1e-14);
        close(s.damping.transverse_loss_w, side_loss, 1e-14);
        world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        close_vec(world.body(a).unwrap().applied_force_n, js_force);
        close_vec(world.body(b).unwrap().applied_force_n, -js_force);
        close(
            relative.dot(js_force),
            s.damping.stretch_loss_w + s.damping.transverse_loss_w,
            1e-14,
        );
        if fixed {
            close_vec(
                world.body(a).unwrap().support_reaction_n().unwrap(),
                -js_force,
            );
        }
    }
}

#[test]
fn rigid_translation_has_zero_loss_and_both_extra_channels_are_opt_in() {
    let common = Vec3::new(-1.0, 5.0, -7.0);
    for material in [
        fitted().with_damping(SegmentDamping::JS_BASELINE),
        elastic(),
        fitted(),
    ] {
        let mut world = World::new();
        let a = world.add_moving(1.0, x(0.0), common);
        let b = world.add_moving(1.0, x(2.0), common);
        let id = world
            .add_straight_rope([a.centre(), b.centre()], 2.0, 0.06, 4, material)
            .unwrap();
        world.step(0.015625, Vec3::ZERO, |_| Ok(())).unwrap();
        for i in 0..4 {
            let d = world.segment_sample(id, i).unwrap().damping;
            assert_eq!((d.stretch_loss_w, d.transverse_loss_w), (0.0, 0.0));
            assert_eq!(d.transverse_force_on_a_n, Vec3::ZERO);
            assert_eq!(d.stretch_force_n, 0.0);
        }
        close_vec(world.body(a).unwrap().centre.velocity_m_s, common);
        close_vec(world.body(b).unwrap().centre.velocity_m_s, common);
    }
    // Under relative motion, a bare material still reports only constitutive loads.
    for material in [elastic(), fitted()] {
        let mut world = World::new();
        let a = world.add_moving(1.0, x(0.0), Vec3::ZERO);
        let b = world.add_moving(1.0, x(2.0), common);
        let id = world
            .add_straight_rope([a.centre(), b.centre()], 2.0, 0.06, 1, material)
            .unwrap();
        let d = world.segment_sample(id, 0).unwrap().damping;
        assert_eq!((d.stretch_loss_w, d.transverse_loss_w), (0.0, 0.0));
    }
}

#[test]
fn each_channel_can_act_alone_and_total_power_is_independent_of_subdivision() {
    // Shorten the whole 2 m rope at 3 m/s while moving sideways at 4 m/s.
    // Straight-rope initialization interpolates the end velocities linearly.
    for (damp, axial, transverse) in [
        (SegmentDamping::new(2.0, 0.0), -3.0, 0.0),
        (SegmentDamping::new(0.0, 1.0), 0.0, 2.0),
    ] {
        for count in [1, 2, 8] {
            let mut world = World::new();
            let a = world.add_moving(1.0, x(0.0), Vec3::ZERO);
            let b = world.add_moving(1.0, x(2.0), Vec3::new(-3.0, 4.0, 0.0));
            let id = world
                .add_straight_rope(
                    [a.centre(), b.centre()],
                    2.0,
                    0.05,
                    count,
                    elastic().with_damping(damp),
                )
                .unwrap();
            let mut powers = (0.0, 0.0);
            for i in 0..count {
                let d = world.segment_sample(id, i).unwrap().damping;
                close(d.stretch_force_n, axial, 1e-14);
                close_vec(d.transverse_force_on_a_n, Vec3::new(0.0, transverse, 0.0));
                powers.0 += d.stretch_loss_w;
                powers.1 += d.transverse_loss_w;
            }
            close(powers.0, -3.0 * axial, 1e-14);
            close(powers.1, 4.0 * transverse, 1e-14);
        }
    }
}

#[test]
fn rigid_rotation_exposes_the_transverse_baseline_torque() {
    let mut world = World::new();
    let a = world.add_moving(1.0, x(-0.5), Vec3::new(0.0, -0.5, 0.0));
    let b = world.add_moving(1.0, x(0.5), Vec3::new(0.0, 0.5, 0.0));
    let law = elastic().with_damping(SegmentDamping::JS_BASELINE);
    let rope = world
        .add_straight_rope([a.centre(), b.centre()], 1.0, 0.02, 1, law)
        .unwrap();
    world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    let d = world.segment_sample(rope, 0).unwrap().damping;
    close(d.stretch_loss_w, 0.0, 0.0);
    close(d.transverse_loss_w, 0.02, 1e-14);
    let moment: Vec3 = [a, b].iter().fold(Vec3::ZERO, |sum, id| {
        let body = world.body(*id).unwrap();
        sum + body.centre.position_m.cross(body.applied_force_n)
    });
    close_vec(moment, Vec3::new(0.0, 0.0, -0.02));
}

#[test]
fn axial_oscillation_matches_the_analytic_decay_and_the_energy_balance_converges() {
    // Reduced mass 0.025 kg, k=5 N/m, c=0.1 N·s/m give decay rate 2/s
    // and damped frequency 14 rad/s. Start 10 cm longer than rest at zero speed.
    let time = std::f64::consts::TAU / 14.0;
    let exact_extension = 0.10 * (-2.0 * time).exp();
    let exact_loss = 0.5 * 5.0 * (0.1_f64.powi(2) - exact_extension.powi(2));
    let mut previous_residual = f64::INFINITY;
    for steps in [1000, 2000, 4000] {
        let mut world = World::new();
        let a = world.add_moving(0.04, x(0.0), Vec3::ZERO);
        let b = world.add_moving(0.04, x(1.1), Vec3::ZERO);
        let id = world
            .add_straight_rope(
                [a.centre(), b.centre()],
                1.0,
                0.02,
                1,
                elastic().with_damping(SegmentDamping::JS_BASELINE),
            )
            .unwrap();
        let dt = time / steps as f64;
        let mut loss = 0.0;
        for _ in 0..steps {
            let d = world.segment_sample(id, 0).unwrap().damping;
            assert_eq!(d.transverse_loss_w, 0.0);
            loss += dt * d.stretch_loss_w;
            world.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
        }
        let end = world.segment_sample(id, 0).unwrap();
        let kinetic: f64 = [a, b]
            .iter()
            .map(|&id| {
                let v = world.body(id).unwrap().centre.velocity_m_s;
                0.5 * 0.05 * v.dot(v)
            })
            .sum();
        close(end.strain, exact_extension, 2e-5);
        close(loss, exact_loss, 1e-5);
        let residual = (0.025 - end.stored_energy_j - kinetic - loss).abs();
        assert!(
            residual < 0.6 * previous_residual,
            "energy residual {residual}"
        );
        previous_residual = residual;
    }
}
