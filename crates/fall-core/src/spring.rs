//! Axial elasticity of a single rope segment.

/// A tension-only Hookean spring. The force depends only on the current length,
/// so unloading returns all the energy stored during stretching.
///
/// The caller measures the distance between the ends. This law can therefore
/// serve a vertical drop or a segment between two moving points in space.
pub struct LinearSpring {
    /// Unloaded segment length in metres.
    rest_length_m: f64,
    /// Increase in tension per metre of extension of this segment, in N/m.
    stiffness_n_per_m: f64,
}

impl LinearSpring {
    /// Create a segment with the given rest length and axial stiffness.
    ///
    /// # Panics
    ///
    /// Both parameters must be finite and positive.
    pub fn new(rest_length_m: f64, stiffness_n_per_m: f64) -> Self {
        assert!(rest_length_m.is_finite() && rest_length_m > 0.0);
        assert!(stiffness_n_per_m.is_finite() && stiffness_n_per_m > 0.0);
        Self {
            rest_length_m,
            stiffness_n_per_m,
        }
    }

    /// Tensile force magnitude in newtons. Each end is pulled towards the other.
    /// At or below the rest length the segment carries zero tension.
    ///
    /// # Panics
    ///
    /// The distance between the ends must be finite and nonnegative.
    pub fn tension_n(&self, length_m: f64) -> f64 {
        self.stiffness_n_per_m * self.extension_m(length_m)
    }

    /// Elastic energy in joules, measured from the slack state. Integrating
    /// the linear tension over extension gives the triangle area k * e² / 2.
    /// See “A rope segment that pulls when stretched” in the physics handbook.
    ///
    /// # Panics
    ///
    /// The distance between the ends must be finite and nonnegative.
    pub fn stored_energy_j(&self, length_m: f64) -> f64 {
        let extension = self.extension_m(length_m);
        0.5 * self.stiffness_n_per_m * extension * extension
    }

    /// Positive extension in metres. A shorter end-to-end distance leaves slack.
    fn extension_m(&self, length_m: f64) -> f64 {
        assert!(length_m.is_finite() && length_m >= 0.0);
        (length_m - self.rest_length_m).max(0.0)
    }
}
