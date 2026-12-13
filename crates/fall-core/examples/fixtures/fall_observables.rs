use fall_core::vec3::Vec3;
use fall_core::world::{BodyId, World};

/// Count whole solver intervals on the archive's capture clock.
pub fn intervals(duration: f64, step: f64) -> usize {
    let n = (duration / step).round();
    assert!(n >= 1.0 && (n * step - duration).abs() < 1e-12);
    n as usize
}

/// Evaluate the smooth force on the climber at the accepted geometry, in N.
/// A zero-time probe on a copy excludes gravity and leaves the next step intact.
pub fn climber_force(world: &World, climber: BodyId, gravity: Vec3) -> f64 {
    let mut probe = world.clone();
    probe.step(0.0, gravity, |_| Ok(())).unwrap();
    let body = probe.body(climber).unwrap();
    (body.applied_force_n - gravity * body.mass_kg.unwrap())
        .length_and_direction()
        .0
}
