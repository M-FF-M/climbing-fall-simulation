//! Motion along one axis. Position, velocity and force share a positive direction.

/// A moving point described by its inertial mass and its state at the current time.
#[derive(Clone, Copy)]
pub struct PointMass1D {
    /// Mass in kilograms, constant during a step.
    pub mass_kg: f64,
    /// Position in metres along the chosen axis.
    pub position_m: f64,
    /// Signed velocity in metres per second.
    pub velocity_m_s: f64,
}

impl PointMass1D {
    /// Advance by `dt_s` seconds with the supplied **net** force in newtons.
    ///
    /// The caller evaluates the force at the beginning of the step and includes
    /// gravity if appropriate. With height positive upwards, weight is `-m * g`.
    /// The impulse `F * dt` changes the velocity by `F * dt / m`. Using this
    /// new velocity for the displacement gives the velocity-first Euler method.
    /// See “Advancing a point mass” in `docs/physics/point-mass.tex` for its error.
    ///
    /// # Panics
    ///
    /// Mass must be finite and positive, force finite, and duration finite and
    /// nonnegative. A zero-duration step leaves the state at its current time.
    pub fn step(&mut self, force_n: f64, dt_s: f64) {
        assert!(
            self.mass_kg.is_finite() && self.mass_kg > 0.0,
            "expected positive finite mass"
        );
        assert!(force_n.is_finite(), "expected finite net force");
        assert!(
            dt_s.is_finite() && dt_s >= 0.0,
            "expected nonnegative finite duration"
        );

        self.velocity_m_s += force_n * dt_s / self.mass_kg;
        self.position_m += self.velocity_m_s * dt_s;
    }
}
