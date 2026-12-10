//! Smooth support motion shared by the guide-passage experiments.
use fall_core::vec3::Vec3;
use fall_core::world::PointState;

pub const PERIOD: f64 = 1.6;
pub const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
pub const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

/// Two 2 m strands start at 10% stretch. One support approaches the
/// right-angle guide as the other recedes. The cubic sine starts at rest.
pub fn support_targets(time: f64) -> [PointState; 2] {
    let omega = std::f64::consts::TAU / PERIOD;
    let (s, c) = (omega * time).sin_cos();
    let shift = 0.42 * s.powi(3);
    let speed = 3.0 * 0.42 * omega * s.powi(2) * c;
    [
        (-X * (2.0 - shift), X * speed),
        (Y * (2.0 + shift), Y * speed),
    ]
    .map(|(pos, vel)| PointState {
        position_m: pos * 1.1,
        velocity_m_s: vel * 1.1,
    })
}
