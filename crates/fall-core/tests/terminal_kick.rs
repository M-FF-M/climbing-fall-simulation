#[path = "../examples/fixtures/terminal_kick.rs"]
mod fixture;

use fall_core::vec3::Vec3;
use fall_core::world::{GuideFriction, PathEnd, SegmentDamping, StepError, World};
use fixture::{X, Y, linear, power_law, rig};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b} (tolerance {tol})");
}

#[test]
fn transverse_decay_conserves_momentum_and_resolves_a_nanometre_piece() {
    for r in [0.04, 1e-9] {
        let rig = rig(r, [1.0, 1.0], Y, linear(), false);
        let m = rig.world.body(rig.tip).unwrap().mass_kg.unwrap();
        let g = rig.world.body(rig.eye).unwrap().mass_kg.unwrap();
        let w = 1.0 / m + 1.0 / g;
        let tau = r / (0.02 * w);
        for fraction in [0.001, 0.1, 1.0, 100.0] {
            let h = fraction * tau;
            let k = rig
                .world
                .predict_terminal_kick(rig.path, rig.end, h, Vec3::ZERO)
                .unwrap();
            let j = k.impulse_on_tip_n_s;
            let tip = j / m;
            let eye = Y - j / g;
            near((eye - tip).y, 1.0 / (1.0 + fraction), 3e-15);
            near(tip.y * m + eye.y * g, g, 1e-15);
            near(k.damping_loss_j, j.y * (eye - tip).y, 1e-16);
            assert_eq!(j.x, 0.0);
            assert_eq!(k.outward_speed_m_s, 0.0);
            assert_eq!(k.friction_loss_j, 0.0);
        }
        // On this linear frozen mode the same attenuation applies each kick.
        // Compare at t=tau, not at a different final time for each refinement.
        let decay = |n: i32| {
            let k = rig
                .world
                .predict_terminal_kick(rig.path, rig.end, tau / f64::from(n), Vec3::ZERO)
                .unwrap();
            (1.0 - w * k.impulse_on_tip_n_s.y).powi(n)
        };
        assert!((decay(128) - (-1.0_f64).exp()).abs() < 0.0015);
        assert!(decay(128) < decay(32));
    }
}

#[test]
fn coupled_axial_force_matches_the_linear_solution_at_either_end() {
    // Independent closed form for a Hookean SLS and a frictionless bend.
    // Both endpoints move. F=F0+(K*h+c)*x enters their relative momentum
    // and the guide momentum with different, known effective masses.
    for reverse in [false, true] {
        for (rest, h, other) in [
            (0.04, 0.0002, 1.06),
            (0.04, 0.0002, 1.14),
            (1e-9, 0.15e-6, 1.06),
            (1e-9, 0.15e-6, 1.14),
        ] {
            let mut r = rig(rest, [1.10, other], X * 0.02, linear(), reverse);
            r.world
                .set_guide_friction(r.path, 0, GuideFriction::default())
                .unwrap();
            let w = [r.tip, r.eye]
                .map(|id| 1.0 / r.world.body(id).unwrap().mass_kg.unwrap())
                .iter()
                .sum::<f64>();
            let inertia = 0.5 * 0.062 * (rest + 0.12) * 0.5 * (1.1 + other);
            let gain = w + 1.1 / inertia;
            let inner = 1000.0 * (other - 1.0);
            let x = (0.02 + h * (1.1 * inner / inertia - gain * 100.0))
                / (rest + h * gain * (1000.0 * h + 0.1));
            let f = 100.0 + (1000.0 * h + 0.1) * x;
            let u = h * (inner - f) / inertia;
            let k = r
                .world
                .predict_terminal_kick(r.path, r.end, h, Vec3::ZERO)
                .unwrap();
            near(k.impulse_on_tip_n_s.x, h * f, 1e-15);
            near(k.outward_speed_m_s, u, 1e-13);
            near(k.outward_travel_m, 0.5 * h * u, 1e-16);
            near(k.damping_loss_j, h * rest * 0.1 * x * x, 1e-15);
            assert_eq!(k.friction_loss_j, 0.0);
            assert_eq!(r.feed(), 0.0); // a prediction cannot consume material
        }
    }
}

#[test]
fn near_equilibrium_the_coupled_linear_response_scales_with_the_external_load() {
    let r = rig(0.04, [1.0, 1.0], Vec3::ZERO, linear(), false);
    let trial = |scale| {
        r.world
            .predict_terminal_kick(r.path, r.end, 1e-6, X * scale)
            .unwrap()
    };
    let full = trial(1.0);
    let tiny = trial(1e-20);
    near(
        tiny.impulse_on_tip_n_s.x / full.impulse_on_tip_n_s.x,
        1e-20,
        1e-32,
    );
    near(
        tiny.outward_speed_m_s / full.outward_speed_m_s,
        1e-20,
        1e-32,
    );
}

#[test]
fn compression_pushes_both_ways_and_a_slack_strand_has_zero_capstan_drag() {
    for reverse in [false, true] {
        let r = rig(0.04, [0.98, 1.001], Vec3::ZERO, power_law(), reverse);
        let k = r
            .world
            .predict_terminal_kick(r.path, r.end, 1e-6, Vec3::ZERO)
            .unwrap();
        assert!(k.impulse_on_tip_n_s.x < 0.0 && k.outward_speed_m_s > 0.0);
        assert_eq!(k.friction_loss_j, 0.0);
    }
}

#[test]
fn breakaway_and_arrest_respect_static_and_kinetic_capstan_bounds() {
    for inner_stretch in [1.06, 1.14] {
        let mut r = rig(0.04, [1.10, inner_stretch], Vec3::ZERO, linear(), false);
        let h = 1e-6;
        r.world
            .set_guide_friction(r.path, 0, GuideFriction::new(1.0, 0.08).unwrap())
            .unwrap();
        let k = r
            .world
            .predict_terminal_kick(r.path, r.end, h, Vec3::ZERO)
            .unwrap();
        assert_eq!(k.outward_speed_m_s, 0.0); // within static but above kinetic bound
        assert_eq!(k.friction_loss_j, 0.0);
        r.world
            .set_guide_friction(r.path, 0, GuideFriction::new(0.1, 0.08).unwrap())
            .unwrap();
        let slip = r
            .world
            .predict_terminal_kick(r.path, r.end, h, Vec3::ZERO)
            .unwrap();
        assert!(slip.friction_loss_j > 0.0);
        assert_eq!(
            slip.outward_speed_m_s.signum(),
            (inner_stretch - 1.10).signum()
        );
        r.world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
        let u0 = r.feed();
        r.world
            .set_guide_friction(r.path, 0, GuideFriction::new(1.0, 0.8).unwrap())
            .unwrap();
        let stop = r
            .world
            .predict_terminal_kick(r.path, r.end, 0.0001, r.other_accel())
            .unwrap();
        assert!(stop.duration_s > 0.0 && stop.duration_s < 0.0001);
        assert_eq!(stop.outward_speed_m_s, 0.0);
        near(stop.outward_travel_m, 0.5 * u0 * stop.duration_s, 1e-20);
        let sample = r.world.guide_sample(r.path, 0).unwrap();
        let [a, b] = sample.strands;
        let drag =
            a.tension_n.min(b.tension_n) * (0.8 * sample.turning_angle_rad().unwrap()).exp_m1();
        let mean = a.stretch_ratio.midpoint(b.stretch_ratio);
        near(
            stop.friction_loss_j,
            drag * mean * stop.outward_travel_m.abs(),
            1e-16,
        );
        let before = r
            .world
            .predict_terminal_kick(r.path, r.end, 0.99 * stop.duration_s, r.other_accel())
            .unwrap();
        assert!(u0 * before.outward_speed_m_s > 0.0);
    }
}

#[test]
fn a_fixed_endpoint_omits_transverse_damping_and_invalid_trials_leave_state_intact() {
    let mut w = World::new();
    let a = w.add_fixed(-X).centre();
    let eye = w.add_moving(1.0, Vec3::ZERO, Y).centre();
    let other = w.add_fixed(Y).centre();
    let mat = linear().with_damping(SegmentDamping::JS_BASELINE);
    let spans = [[a, eye], [eye, other]]
        .map(|ends| w.add_straight_rope(ends, 1.0, 0.1, 1, mat.clone()).unwrap());
    let path = w.add_rope_path(&spans).unwrap();
    let k = w
        .predict_terminal_kick(path, PathEnd::Start, 0.001, Vec3::ZERO)
        .unwrap();
    assert_eq!(k.impulse_on_tip_n_s.y, 0.0);
    assert_eq!(
        w.predict_terminal_kick(path, PathEnd::Start, 0.0, Vec3::ZERO)
            .unwrap_err(),
        StepError::InvalidDuration
    );
    assert_eq!(
        w.predict_terminal_kick(path, PathEnd::Start, 0.001, X * f64::NAN)
            .unwrap_err(),
        StepError::NonFiniteLoad
    );
    w.split_rope_piece(spans[0], 0, 0.5).unwrap();
    assert_eq!(
        w.predict_terminal_kick(path, PathEnd::Start, 0.001, Vec3::ZERO)
            .unwrap_err(),
        StepError::UnresolvedRopePassage
    );
    assert_eq!(
        w.rope_path(path).unwrap().passage(0).unwrap().speed_m_s,
        0.0
    );
}

#[test]
fn local_forecasts_approach_fine_world_impulses_and_feeds_in_both_directions() {
    for stretch in [1.03, 1.012] {
        let mut previous = [f64::INFINITY; 2];
        for width in [100, 50, 25] {
            let mut error = [0.0_f64; 2];
            fixture::windows(stretch, width as f64 * 1e-6, width * 10, 300 / width, |r| {
                error[0] = error[0].max((r[1] - r[2]).abs());
                error[1] = error[1].max(r[5] / (width as f64 * 1e-6));
                assert!(r[6] >= 0.0);
            });
            assert!(
                error[0] < previous[0] && error[1] < previous[1],
                "{error:?} vs {previous:?}"
            );
            previous = error;
        }
        assert!(previous[0] < 0.02 && previous[1] < 4.5, "{previous:?}");
    }
}

#[test]
fn halving_the_explicit_reference_step_resolves_the_plotted_channels() {
    let mut feed_error = 0.0_f64;
    let mut force_error = 0.0_f64;
    for stretch in [1.03, 1.012] {
        let reference = |fine_steps| {
            let mut rows = Vec::new();
            fixture::windows(stretch, 25e-6, fine_steps, 12, |r| rows.push(r));
            rows
        };
        for (a, b) in reference(250).iter().zip(reference(500)) {
            feed_error = feed_error.max((a[2] - b[2]).abs());
            force_error = force_error.max((a[4] - b[4]).abs());
        }
    }
    assert!(
        feed_error < 0.001 && force_error < 0.05,
        "{feed_error} m/s, {force_error} N"
    );
}
