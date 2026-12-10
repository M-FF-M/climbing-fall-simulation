use fall_core::power_law::{ImpactSoftening, PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{Attachment, RopeId, RopeMaterial, SegmentHistory, StepError, World};

fn fitted_law() -> (PowerLawRope, ImpactSoftening) {
    let recover = Retardation::new(30_000.0, 0.1, 0.0).with_impact_softening(2_000.0, 7_000.0);
    (PowerLawRope::new(8_000.0, 1.25), recover)
}

fn x(m: f64) -> Vec3 {
    Vec3::new(m, 0.0, 0.0)
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} vs {b}");
}

// A 1 m piece with a 1 kg moving jaw (including its share of rope mass).
fn fixture(law: impl Into<RopeMaterial>, length: f64) -> (World, RopeId, Attachment) {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO).centre();
    let b = world.add_moving(0.75, x(length), Vec3::ZERO).centre();
    let id = world.add_straight_rope([a, b], 1.0, 0.5, 1, law).unwrap();
    (world, id, b)
}

// Supply the external force needed to reach the prescribed end position in
// one velocity-first step. The signed rope load on the right jaw is -F.
fn drive(world: &mut World, id: RopeId, jaw: Attachment, length: f64, dt: f64) {
    let point = world.attachment_state(jaw).unwrap();
    let v_next = (length - point.position_m.x) / dt;
    let axial = world.segment_sample(id, 0).unwrap().axial_force_n;
    let force = axial + (v_next - point.velocity_m_s.x) / dt;
    world
        .step(dt, Vec3::ZERO, |f| f.add_force(jaw, x(force)))
        .unwrap();
}

#[test]
fn finite_compression_pushes_both_ends_apart_and_scales_with_strain() {
    let axis = Vec3::new(0.6, 0.0, 0.8);
    let kc = RopeMaterial::REFERENCE_COMPRESSION_N;
    for (count, strain) in [
        (1, -0.01),
        (8, -0.01),
        (1, -1e-8),
        (1, 0.0),
        (1, 1e-8),
        (1, 0.01),
    ] {
        let mut world = World::new();
        let a = world.add_fixed(Vec3::ZERO).centre();
        let b = world.add_fixed(axis * (2.0 * (1.0 + strain))).centre();
        let rope = world
            .add_straight_rope([a, b], 2.0, 0.05, count, fitted_law())
            .unwrap();
        world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
        let elastic = 8_000.0 * strain.max(0.0_f64).powf(1.25);
        let signed = elastic + kc * strain.min(0.0);
        let energy_j =
            2.0 * (elastic * strain.max(0.0) / 2.25 + 0.5 * kc * strain.min(0.0).powi(2));
        let mut total_energy = 0.0;
        for i in 0..count {
            let sample = world.segment_sample(rope, i).unwrap();
            close(sample.axial_force_n, signed, 2e-11);
            close(sample.tension_n, elastic, 2e-11);
            total_energy += sample.stored_energy_j;
        }
        close(total_energy, energy_j, 1e-12);
        let on_a = world.body(a.body_id()).unwrap().applied_force_n;
        let on_b = world.body(b.body_id()).unwrap().applied_force_n;
        close((on_a - axis * signed).length_and_direction().0, 0.0, 2e-11);
        close((on_b + axis * signed).length_and_direction().0, 0.0, 2e-11);
    }
}

#[test]
fn releasing_a_compressed_piece_returns_its_energy_to_the_jaw() {
    let (spring, recovery) = fitted_law();
    let (mut world, id, jaw) = fixture(
        RopeMaterial::with_compression(spring, recovery, 400.0),
        0.98,
    );
    let h = 0.00001;
    // For x = L-L0 < 0, m x'' = -(Kc/L0) x. Starting at rest at x=-0.02 m
    // gives a quarter-period π/(2ω) to the zero crossing, and speed ω·0.02.
    let omega = 20.0;
    let crossing_s = std::f64::consts::FRAC_PI_2 / omega;
    let initial_j = world.segment_sample(id, 0).unwrap().stored_energy_j;
    close(initial_j, 0.08, 1e-14);
    for step in 1..=8_000 {
        world.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
        let sample = world.segment_sample(id, 0).unwrap();
        let v = world.attachment_state(jaw).unwrap().velocity_m_s.x;
        if sample.strain >= 0.0 {
            close(step as f64 * h, crossing_s, h);
            close(v, 0.4, 1e-7);
            close(0.5 * v * v + sample.stored_energy_j, initial_j, 1e-8);
            println!("release at {:.5} s, {:.8} m/s", step as f64 * h, v);
            return;
        }
        assert!(sample.axial_force_n < 0.0 && sample.tension_n == 0.0);
    }
    panic!("the jaw did not reach the unloaded length");
}

#[test]
fn a_recovering_piece_can_go_slack_above_rest_and_push_only_below_rest() {
    let (mut world, id, jaw) = fixture(fitted_law(), 1.25);
    drive(&mut world, id, jaw, 1.25, 0.2);
    let z = world
        .segment_sample(id, 0)
        .unwrap()
        .history
        .retarded_strain();
    assert!(z > 0.01);
    drive(&mut world, id, jaw, 1.0 + z * 0.5, 0.001);
    let slack = world.segment_sample(id, 0).unwrap();
    assert!(0.0 < slack.strain && slack.strain < slack.history.retarded_strain());
    assert_eq!(slack.axial_force_n, 0.0);
    assert!(slack.stored_energy_j > 0.0);
    drive(&mut world, id, jaw, 0.99, 0.001);
    let compressed = world.segment_sample(id, 0).unwrap();
    close(
        compressed.axial_force_n,
        -0.01 * RopeMaterial::REFERENCE_COMPRESSION_N,
        1e-9,
    );
    assert!(compressed.history.retarded_strain() > 0.0);
    drive(&mut world, id, jaw, 1.10, 0.001);
    let taut = world.segment_sample(id, 0).unwrap();
    close(
        taut.axial_force_n,
        8_000.0 * (taut.strain - taut.history.retarded_strain()).powf(1.25),
        1e-12,
    );
    assert!(taut.tension_n > 0.0);
}

#[test]
fn signed_sls_alone_gives_the_instantaneous_and_relaxed_reference_forces() {
    let compliance = 0.079e-3;
    let fraction = 0.6;
    let tau_s = 0.1;
    let sls = || StandardLinearSolid::from_compliance(compliance, fraction, tau_s);
    let (mut world, id, jaw) = fixture(sls(), 1.0);
    drive(&mut world, id, jaw, 0.99, 0.001);
    let immediate = world.segment_sample(id, 0).unwrap();
    assert!(matches!(immediate.history, SegmentHistory::SignedSls(_)));
    close(immediate.axial_force_n, -0.01 / compliance, 1e-10);
    assert_eq!(immediate.tension_n, 0.0);
    drive(&mut world, id, jaw, 0.99, tau_s);
    let held = world.segment_sample(id, 0).unwrap();
    let k_eq = fraction / compliance;
    let k_maxwell = (1.0 - fraction) / compliance;
    let maxwell_strain = -0.01 * (-1.0_f64).exp();
    close(
        held.axial_force_n,
        -0.01 * k_eq + maxwell_strain * k_maxwell,
        1e-9,
    );
    close(
        held.stored_energy_j,
        0.5 * (k_eq * 0.01_f64.powi(2) + k_maxwell * maxwell_strain.powi(2)),
        1e-11,
    );
    // A piece initialized after a long hold already has an equilibrated dashpot.
    let (relaxed, id, _) = fixture(sls(), 0.99);
    close(
        relaxed.segment_sample(id, 0).unwrap().axial_force_n,
        -0.01 * k_eq,
        1e-10,
    );
    // The signed SLS can even push above the unloaded length on rapid unloading.
    let (mut world, id, jaw) = fixture(sls(), 1.125);
    drive(&mut world, id, jaw, 1.02, 0.001);
    close(
        world.segment_sample(id, 0).unwrap().axial_force_n,
        0.02 * k_eq + (0.02 - 0.125) * k_maxwell,
        1e-10,
    );
}

#[test]
fn coincidence_is_rejected_before_an_undefined_axial_force_can_be_accepted() {
    let mut world = World::new();
    let a = world.add_fixed(x(0.0)).centre();
    let b = world.add_moving(0.75, x(0.0), Vec3::ZERO).centre();
    assert!(
        world
            .add_straight_rope([a, b], 1.0, 0.5, 1, fitted_law())
            .is_none()
    );
    assert_eq!(world.body(b.body_id()).unwrap().mass_kg, Some(0.75));
    let (mut world, id, jaw) = fixture(fitted_law(), 1.0);
    let result = world.step(1.0, Vec3::ZERO, |f| f.add_force(jaw, x(-1.0)));
    assert_eq!(result, Err(StepError::UndefinedRopeAxis));
    assert_eq!(world.attachment_state(jaw).unwrap().position_m, x(1.0));
    assert_eq!(world.segment_sample(id, 0).unwrap().axial_force_n, 0.0);
    world
        .step(0.5, Vec3::ZERO, |f| f.add_force(jaw, x(-1.0)))
        .unwrap();
    close(
        world.segment_sample(id, 0).unwrap().axial_force_n,
        -0.25 * RopeMaterial::REFERENCE_COMPRESSION_N,
        1e-12,
    );
}
