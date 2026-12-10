use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{RopeId, RopeMaterial, StepError, World};
use std::f64::consts::FRAC_PI_2;

const B: f64 = RopeMaterial::REFERENCE_BENDING_N_M2;

fn fitted() -> RopeMaterial {
    let spring = PowerLawRope::new(8_000.0, 1.25);
    let recovery = Retardation::new(30_000.0, 1.0, 2.0).with_impact_softening(500.0, 7_000.0);
    RopeMaterial::from((spring, recovery))
}

fn sls() -> RopeMaterial {
    StandardLinearSolid::from_compliance(0.001, 0.6, 0.1).into()
}

fn x(m: f64) -> Vec3 {
    Vec3::new(m, 0.0, 0.0)
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!(
        (a - b).abs() <= tolerance,
        "{a} vs {b}, tolerance {tolerance}"
    );
}

fn norm(v: Vec3) -> f64 {
    v.length_and_direction().0
}

// Use the public step so the energy sampled by the test is the energy of the
// actual world. Choose the external force on each interior node that will put
// it at its target after one velocity-first step. The two endpoints are fixed.
fn impose(world: &mut World, rope: RopeId, positions: &[Vec3]) -> Result<(), StepError> {
    world.step(0.0, Vec3::ZERO, |_| Ok(()))?;
    let mut loads = Vec::new();
    let dt = 0.125;
    for (i, &point) in world.rope(rope).unwrap().nodes().iter().enumerate() {
        let body = world.body(point.body_id()).unwrap();
        if let Some(mass) = body.mass_kg {
            let velocity = (positions[i] - body.centre.position_m) / dt;
            let required = (velocity - body.centre.velocity_m_s) * (mass / dt);
            loads.push((point, required - body.applied_force_n));
        }
    }
    world.step(dt, Vec3::ZERO, |f| {
        for (node, force) in loads {
            f.add_force(node, force)?;
        }
        Ok(())
    })
}

fn shaped(positions: &[Vec3], rest_m: f64, law: RopeMaterial) -> (World, RopeId) {
    let mut world = World::new();
    let a = world.add_fixed(positions[0]).centre();
    let b = world.add_fixed(*positions.last().unwrap()).centre();
    let id = world
        .add_straight_rope([a, b], rest_m, 1.0, positions.len() - 1, law)
        .unwrap();
    impose(&mut world, id, positions).unwrap();
    (world, id)
}

fn total_energy(world: &World, id: RopeId) -> f64 {
    let rope = world.rope(id).unwrap();
    (1..rope.nodes().len() - 1)
        .map(|i| rope.bend_sample(i).unwrap().stored_energy_j)
        .sum()
}

#[test]
fn straight_free_joints_have_zero_energy_and_a_stationary_bow_pushes_back() {
    let a = x(-1.0);
    let c = x(1.0);
    let (world, id) = shaped(&[a, Vec3::ZERO, c], 2.0, fitted());
    let rope = world.rope(id).unwrap();
    let sample = rope.bend_sample(1).unwrap();
    assert_eq!(sample.stored_energy_j, 0.0);
    assert_eq!(sample.forces_n, [Vec3::ZERO; 3]);
    assert!(rope.bend_sample(0).is_none() && rope.bend_sample(2).is_none());
    let bow = [a, Vec3::new(0.0, 1.0, 0.0), c];
    let rest = 2.0 * 2.0_f64.sqrt();
    let (mut world, id) = shaped(&bow, rest, fitted());
    impose(&mut world, id, &bow).unwrap(); // bring the midpoint to rest at the same position
    let mid = world.rope(id).unwrap().nodes()[1];
    let joint = world.rope(id).unwrap().bend_sample(1).unwrap();
    assert!(joint.forces_n[1].y < 0.0);
    close(joint.stored_energy_j, 2.0 * B / (rest / 2.0), 1e-14); // 90° turn
    world.step(0.001, Vec3::ZERO, |_| Ok(())).unwrap();
    let body = world.body(mid.body_id()).unwrap();
    close(body.applied_force_n.y, joint.forces_n[1].y, 1e-12);
    assert!(body.centre.position_m.y < 1.0 && total_energy(&world, id) < joint.stored_energy_j);
    let (baseline, id) = shaped(&bow, rest, sls());
    assert_eq!(total_energy(&baseline, id), 0.0);
    let (custom, id) = shaped(&bow, rest, sls().with_bending_rigidity(2.0 * B));
    close(
        total_energy(&custom, id),
        2.0 * joint.stored_energy_j,
        1e-14,
    );
}

#[test]
fn assembled_forces_are_the_negative_energy_gradient_with_zero_net_force_and_torque() {
    let positions = [
        Vec3::new(-0.2, 0.1, 0.4),
        Vec3::new(0.3, 0.8, 0.5),
        Vec3::new(0.7, 0.4, 1.0),
        Vec3::new(1.1, 0.6, 0.8),
    ];
    let rest = 2.4;
    // Both worlds have the same axial history. Subtract the bare SLS loads to
    // isolate bending even where the joint is shared by two neighbouring bends.
    let (mut active, id) = shaped(&positions, rest, sls().with_bending_rigidity(B));
    let (mut bare, bare_id) = shaped(&positions, rest, sls());
    active.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    bare.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    let h = 1e-5;
    let mut force = Vec3::ZERO;
    let mut torque = Vec3::ZERO;
    for (i, &position) in positions.iter().enumerate() {
        let node = active.rope(id).unwrap().nodes()[i];
        let other = bare.rope(bare_id).unwrap().nodes()[i];
        let applied = active.body(node.body_id()).unwrap().applied_force_n
            - bare.body(other.body_id()).unwrap().applied_force_n;
        force = force + applied;
        torque = torque + position.cross(applied);
        for axis in [x(1.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)] {
            let energy_at = |offset| {
                let mut perturbed = positions;
                perturbed[i] = position + axis * offset;
                let (world, id) = shaped(&perturbed, rest, sls().with_bending_rigidity(B));
                total_energy(&world, id)
            };
            let predicted = -(energy_at(h) - energy_at(-h)) / (2.0 * h);
            close(applied.dot(axis), predicted, 1e-10);
        }
    }
    close(norm(force), 0.0, 2e-12);
    close(norm(torque), 0.0, 2e-12);
}

#[test]
fn the_same_quarter_circle_converges_to_its_continuum_bending_energy() {
    let radius = 0.1;
    let length = radius * FRAC_PI_2;
    let continuum = B * length / (2.0 * radius * radius);
    let mut previous_error = f64::INFINITY;
    for n in [2, 4, 8, 16, 32, 64] {
        // The energy belongs to the interval between edge midpoints. An
        // extra half edge at either end keeps this interval exactly πR/2
        // in material coordinates for every mesh, with free endpoint tangents.
        let angle = FRAC_PI_2 / n as f64;
        let points: Vec<_> = (0..n + 2)
            .map(|i| {
                let theta = (i as f64 - 0.5) * angle;
                Vec3::new(radius * theta.cos(), radius * theta.sin(), 0.0)
            })
            .collect();
        let (world, id) = shaped(
            &points,
            (n + 1) as f64 * length / n as f64,
            sls().with_bending_rigidity(B),
        );
        let energy = total_energy(&world, id);
        let ratio = ((angle / 2.0).tan() / (angle / 2.0)).powi(2);
        close(energy / continuum, ratio, 2e-11);
        let error = energy / continuum - 1.0;
        assert!(error > 0.0 && error < 0.26 * previous_error);
        previous_error = error;
        println!("{n} joints: {energy:.10} J, error {:.5}%", 100.0 * error);
    }
    assert!(previous_error < 0.00011);
}

#[test]
fn three_point_bending_recovers_rigidity_from_the_small_deflection_shape() {
    let span = 0.10;
    let deflection = 0.0001;
    let count = 64;
    // The small-deflection beam solution on either half, mirrored at midspan,
    // gives a known shape independently of the discrete rod energy.
    let points: Vec<_> = (0..=count)
        .map(|i| {
            let fraction = i as f64 / count as f64;
            let s = fraction.min(1.0 - fraction);
            Vec3::new(span * fraction, -deflection * s * (3.0 - 4.0 * s * s), 0.0)
        })
        .collect();
    let (world, id) = shaped(&points, span, fitted());
    // For a linearly elastic simply supported beam, U = Fδ/2 and
    // F/δ = 48B/L³. Recover B from the bending component alone.
    let recovered = total_energy(&world, id) * span.powi(3) / (24.0 * deflection * deflection);
    println!("three-point shape: recovered B = {recovered:.9} N m²");
    close(recovered, B, 0.001 * B);
}

#[test]
fn an_exact_reversal_is_rejected_atomically_but_a_resolved_tight_turn_has_a_force() {
    let (mut world, id) = shaped(&[x(0.0), x(1.0), x(2.0)], 2.0, fitted());
    let mid = world.rope(id).unwrap().nodes()[1];
    let before = world.attachment_state(mid).unwrap();
    let result = impose(&mut world, id, &[x(0.0), x(3.0), x(2.0)]);
    assert_eq!(result, Err(StepError::FoldedRopeJoint));
    assert_eq!(world.attachment_state(mid).unwrap(), before);
    assert_eq!(total_energy(&world, id), 0.0);
    // At this angle the dot product can round to -1. The cross product
    // still resolves the plane, so the finite energy grows without a cutoff.
    impose(&mut world, id, &[x(0.0), Vec3::new(3.0, 1e-9, 0.0), x(2.0)]).unwrap();
    let joint = world.rope(id).unwrap().bend_sample(1).unwrap();
    assert!(joint.stored_energy_j > 1e12 && joint.forces_n[1].y > 0.0);
    let (world, id) = shaped(
        &[x(0.0), x(3.0), x(2.0)],
        2.0,
        fitted().with_bending_rigidity(0.0),
    );
    assert_eq!(total_energy(&world, id), 0.0);
}

#[test]
fn a_rejected_later_joint_preserves_the_preceding_bends_and_allows_a_retry() {
    let start = [x(0.0), x(1.0), x(2.0), x(3.0)];
    let (mut world, id) = shaped(&start, 3.0, sls().with_bending_rigidity(B));
    let saved = world.rope(id).unwrap().bend_sample(1);
    // At the last joint the two edges reverse exactly. The first joint
    // has already been recomputed on the proposed shape when the step fails.
    // Use dyadic positions, masses and loads so the reversal is exactly representable.
    let invalid = [
        x(0.0),
        Vec3::new(2.0, 1.0, 0.0),
        Vec3::new(4.0, -1.0, 0.0),
        x(3.0),
    ];
    assert_eq!(
        impose(&mut world, id, &invalid),
        Err(StepError::FoldedRopeJoint)
    );
    assert_eq!(world.rope(id).unwrap().bend_sample(1), saved);
    let retry = [x(0.0), Vec3::new(1.0, 0.125, 0.0), x(2.0), x(3.0)];
    impose(&mut world, id, &retry).unwrap();
    assert!(total_energy(&world, id) > 0.0);
}
