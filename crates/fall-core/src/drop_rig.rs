//! Vertical single-mass drop used to check a fitted rope against its ratings.
//! The 80 kg mass and a single massless active span follow the Python fitter's
//! geometry. A rigid, frictionless change of direction transmits the same
//! tension to the whole span. The host chooses the step and sampling interval.

use crate::motion::PointMass1D;
use crate::power_law::{ImpactSoftening, PowerLawRope, PowerLawState};

/// Falling mass in kg used by the single-rope fitter.
pub const MASS_KG: f64 = 80.0;
/// Downward acceleration due to gravity, expressed as a positive magnitude.
pub const GRAVITY_M_S2: f64 = 9.80665;
pub(crate) const FIXED_SIDE_M: f64 = 0.30;
const RELEASE_HEIGHT_M: f64 = 2.30;

/// Speed (m/s) after free fall from release until a span of this length engages.
pub(crate) fn engagement_speed_m_s(rest_length_m: f64) -> f64 {
    let free_fall_m = RELEASE_HEIGHT_M + (rest_length_m - FIXED_SIDE_M);
    (2.0 * GRAVITY_M_S2).sqrt() * free_fall_m.sqrt()
}

/// Instantaneous quantities measured at the same accepted time.
pub struct DropSample {
    /// Seconds since the recovered rope first became taut.
    pub time_s: f64,
    /// Height in metres, positive upwards, with zero at the rig orifice.
    pub height_m: f64,
    /// Vertical velocity in m/s, positive on ascent.
    pub velocity_m_s: f64,
    /// Total extension divided by unloaded active rope length (dimensionless).
    pub strain: f64,
    /// Axial rope tension in N, excluding the weight of the mass.
    pub tension_n: f64,
}

/// One reference drop with its own mass and material history.
pub struct SingleMassDrop {
    rope: PowerLawRope,
    softening: ImpactSoftening,
    history: PowerLawState,
    mass: PointMass1D,
    rest_length_m: f64,
    time_s: f64,
}

impl SingleMassDrop {
    /// Begin at first engagement using already fitted strain-form coefficients.
    /// Of the unloaded active length L, 0.30 m lies on the fixed side. The
    /// mass engages at height 0.30 − L after release from rest at +2.30 m.
    /// Free fall through H metres gives downward speed √(2gH). Internally x
    /// measures downward travel *from engagement*, so initially x = z = 0.
    ///
    /// # Panics
    ///
    /// L must be finite and exceed the fixed-side length.
    pub fn at_engagement(
        rest_length_m: f64,
        rope: PowerLawRope,
        softening: ImpactSoftening,
    ) -> Self {
        assert!(rest_length_m.is_finite() && rest_length_m > FIXED_SIDE_M);
        Self {
            rope,
            softening,
            history: PowerLawState::from_retarded_strain(0.0),
            mass: PointMass1D {
                mass_kg: MASS_KG,
                position_m: 0.0,
                velocity_m_s: engagement_speed_m_s(rest_length_m),
            },
            rest_length_m,
            time_s: 0.0,
        }
    }

    /// Read the mass and the rope at the same instant, including the initial
    /// state at t = 0. The upward height is the negative of depth below the
    /// orifice. The mass has fallen x metres since the rope first engaged.
    pub fn sample(&self) -> DropSample {
        let strain = self.mass.position_m / self.rest_length_m;
        DropSample {
            time_s: self.time_s,
            height_m: FIXED_SIDE_M - self.rest_length_m - self.mass.position_m,
            velocity_m_s: -self.mass.velocity_m_s,
            strain,
            tension_n: self.rope.tension_n(strain, &self.history),
        }
    }

    /// Advance the coupled equations by h = dt_s seconds. Gravity acts
    /// downwards and tension upwards, so m dv/dt = mg − T. Use tension at
    /// the start of the step to update velocity, then drift with that velocity.
    /// Advance the material along the resulting strain ramp. Its end tension
    /// is ready for the next velocity update. This coupling is first order.
    ///
    /// Returns the offset in seconds of a first softening event in this step.
    /// The material solver splits its update there. The change in stiffness
    /// is continuous in tension and applies no impulse to the mass.
    /// See the coupled equations in `docs/physics/drop-rig.tex`.
    ///
    /// # Panics
    ///
    /// The step duration must be finite and nonnegative and the resulting time
    /// and trajectory must be representable.
    pub fn step(&mut self, dt_s: f64) -> Option<f64> {
        let start_strain = self.mass.position_m / self.rest_length_m;
        let tension_n = self.rope.tension_n(start_strain, &self.history);
        // Compute both candidate states before accepting the step, so the mass
        // and material history always describe the same instant.
        let next_time_s = self.time_s + dt_s;
        assert!(next_time_s.is_finite());
        let mut next_mass = self.mass;
        let mut next_history = self.history;
        next_mass.step(MASS_KG * GRAVITY_M_S2 - tension_n, dt_s);
        let end_strain = next_mass.position_m / self.rest_length_m;
        let crossing = self.softening.advance(
            &self.rope,
            &mut next_history,
            start_strain,
            end_strain,
            dt_s,
        );
        self.mass = next_mass;
        self.history = next_history;
        self.time_s = next_time_s;
        crossing
    }
}
