use fall_core::motion::PointMass1D;
use fall_core::spring::LinearSpring;
use fall_core::vec3::Vec3;
use fall_core::world::{Attachment, StepError, StepForces, World};

/// Evaluate an existing tension law on two endpoints at the start of the step.
fn add_spring(
    forces: &mut StepForces<'_>,
    a: Attachment,
    b: Attachment,
    spring: &LinearSpring,
) -> Result<(), StepError> {
    let span = forces.state(b)?.position_m - forces.state(a)?.position_m;
    let (length, direction) = span.length_and_direction();
    if let Some(n) = direction {
        let pull = n * spring.tension_n(length);
        forces.add_force_pair(a, b, pull)?;
    }
    Ok(())
}

#[test]
fn two_moving_ends_exchange_equal_and_opposite_impulses() {
    let mut world = World::new();
    let a = world.add_moving(2.0, Vec3::ZERO, Vec3::ZERO);
    let b = world.add_moving(4.0, Vec3::new(3.0, 4.0, 0.0), Vec3::ZERO);
    let spring = LinearSpring::new(4.0, 20.0);
    world
        .step(0.25, Vec3::ZERO, |f| {
            add_spring(f, a.centre(), b.centre(), &spring)
        })
        .unwrap();
    let a = world.body(a).unwrap();
    let b = world.body(b).unwrap();
    assert_eq!(a.applied_force_n, Vec3::new(12.0, 16.0, 0.0));
    assert_eq!(b.applied_force_n, -a.applied_force_n);
    let momentum_a = a.centre.velocity_m_s * 2.0;
    let momentum_b = b.centre.velocity_m_s * 4.0;
    assert_eq!(momentum_a, Vec3::new(3.0, 4.0, 0.0));
    assert_eq!(momentum_a + momentum_b, Vec3::ZERO);
    assert_eq!(a.centre.position_m, Vec3::new(0.375, 0.5, 0.0));
    assert_eq!(b.centre.position_m, Vec3::new(2.8125, 3.75, 0.0));
    assert_eq!(a.support_reaction_n(), None);
}

#[test]
fn two_connections_read_one_geometry_and_the_shared_mass_drifts_once() {
    for reverse in [false, true] {
        let mut world = World::new();
        let joint = world.add_moving(2.0, Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0));
        let wall = world.add_fixed(Vec3::new(2.0, 0.0, 0.0));
        let ceiling = world.add_fixed(Vec3::new(0.0, 3.0, 0.0));
        let start = world.attachment_state(joint.centre()).unwrap();
        let ceiling_state = world.attachment_state(ceiling.centre()).unwrap();
        let spring = LinearSpring::new(1.0, 8.0);
        let order = if reverse {
            [ceiling, wall]
        } else {
            [wall, ceiling]
        };
        world
            .step(0.5, Vec3::new(0.0, -10.0, 0.0), |f| {
                for anchor in order {
                    assert_eq!(f.state(joint.centre())?, start);
                    add_spring(f, joint.centre(), anchor.centre(), &spring)?;
                }
                f.add_force(ceiling.centre(), Vec3::new(2.0, 0.0, 3.0))
            })
            .unwrap();
        let moving = world.body(joint).unwrap();
        assert_eq!(moving.applied_force_n, Vec3::new(8.0, -4.0, 0.0));
        assert_eq!(moving.centre.velocity_m_s, Vec3::new(2.0, -1.0, 1.0));
        assert_eq!(moving.centre.position_m, Vec3::new(1.0, -0.5, 0.5));
        let fixed = world.body(ceiling).unwrap();
        assert_eq!(fixed.centre, ceiling_state);
        assert_eq!(fixed.applied_force_n, Vec3::new(2.0, -16.0, 3.0));
        assert_eq!(fixed.support_reaction_n(), Some(-fixed.applied_force_n));
        // A new step starts with fresh loads. With gravity off, the mass coasts.
        world.step(0.5, Vec3::ZERO, |_| Ok(())).unwrap();
        assert_eq!(
            world.body(ceiling).unwrap().support_reaction_n(),
            Some(Vec3::ZERO)
        );
        assert_eq!(
            world.body(joint).unwrap().centre.position_m,
            Vec3::new(2.0, -1.0, 1.0)
        );
    }
}

#[test]
fn vertical_free_fall_matches_the_scalar_integrator_at_every_step() {
    let mut world = World::new();
    let id = world.add_moving(80.0, Vec3::new(0.0, 3.5, 0.0), Vec3::new(0.0, 0.125, 0.0));
    let mut scalar = PointMass1D {
        mass_kg: 80.0,
        position_m: 3.5,
        velocity_m_s: 0.125,
    };
    let gravity = Vec3::new(0.0, -9.80665, 0.0);
    for _ in 0..100 {
        scalar.step(gravity.y * scalar.mass_kg, 0.001);
        world.step(0.001, gravity, |_| Ok(())).unwrap();
        let centre = world.body(id).unwrap().centre;
        assert_eq!(centre.position_m, Vec3::new(0.0, scalar.position_m, 0.0));
        assert_eq!(
            centre.velocity_m_s,
            Vec3::new(0.0, scalar.velocity_m_s, 0.0)
        );
    }
}

#[test]
fn rejected_or_self_connected_pairs_leave_other_loads_intact() {
    let mut world = World::new();
    let a = world.add_fixed(Vec3::ZERO).centre();
    let gone = world.add_fixed(Vec3::ZERO);
    world.remove_body(gone).unwrap();
    let load = Vec3::new(0.0, -4.0, 0.0);
    world
        .step(0.25, Vec3::ZERO, |f| {
            f.add_force(a, load)?;
            f.add_force_pair(a, a, Vec3::new(0.0, f64::MAX, 0.0))?;
            assert_eq!(
                f.add_force_pair(a, gone.centre(), load),
                Err(StepError::MissingAttachment(gone.centre()))
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(world.body(a.body_id()).unwrap().applied_force_n, load);
}

#[test]
fn rejected_assembly_or_motion_preserves_states_and_previous_loads() {
    let mut world = World::new();
    let anchor = world.add_fixed(Vec3::ZERO).centre();
    let first = world
        .add_moving(1.0, Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0))
        .centre();
    let stale = world.add_fixed(Vec3::ZERO);
    world.remove_body(stale).unwrap();
    let last = world
        .add_moving(f64::MIN_POSITIVE, Vec3::ZERO, Vec3::ZERO)
        .centre();
    let initial = world.attachment_state(first).unwrap();
    let load = Vec3::new(0.0, -5.0, 0.0);
    // Sample a support at t = 0 while a moving point already has velocity.
    world
        .step(0.0, Vec3::ZERO, |f| f.add_force(anchor, load))
        .unwrap();
    assert_eq!(world.attachment_state(first), Some(initial));
    let stale_error = world.step(1.0, Vec3::ZERO, |f| {
        f.add_force(anchor, -load)?;
        f.add_force(stale.centre(), load)
    });
    assert_eq!(
        stale_error,
        Err(StepError::MissingAttachment(stale.centre()))
    );
    let huge = Vec3::new(0.0, f64::MAX, 0.0);
    assert_eq!(
        world.step(1.0, Vec3::ZERO, |f| f.add_force(last, huge)),
        Err(StepError::NonFiniteMotion)
    );
    assert_eq!(
        world.step(1.0, Vec3::ZERO, |f| {
            f.add_force(anchor, huge)?;
            f.add_force(anchor, huge)
        }),
        Err(StepError::NonFiniteLoad)
    );
    assert_eq!(
        world.step(-1.0, Vec3::ZERO, |_| Ok(())),
        Err(StepError::InvalidDuration)
    );
    assert_eq!(world.attachment_state(first), Some(initial));
    assert_eq!(world.body(anchor.body_id()).unwrap().applied_force_n, load);
    world.step(1.0, Vec3::ZERO, |_| Ok(())).unwrap();
    assert_eq!(
        world.attachment_state(first).unwrap().position_m,
        initial.velocity_m_s
    );
    assert_eq!(
        world.body(anchor.body_id()).unwrap().applied_force_n,
        Vec3::ZERO
    );
    assert_eq!(
        world.attachment_state(last).unwrap().velocity_m_s,
        Vec3::ZERO
    );
}
