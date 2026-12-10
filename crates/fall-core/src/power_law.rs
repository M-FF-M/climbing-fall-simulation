//! Tension and recovery of the rope model fitted to the IFT drop measurements.
//! The total extension is shared by a power-law spring and a slowly recovering
//! element in series. Both carry the same tension when the rope is taut.

mod retardation;
mod softening;
pub use retardation::Retardation;
pub use softening::ImpactSoftening;

/// Coefficients shared by every piece cut from the same rope.
#[derive(PartialEq)]
pub struct PowerLawRope {
    /// Force in newtons at unit elastic strain. Strain is dimensionless.
    force_scale_n: f64,
    /// Dimensionless power p. The four measured ropes favor p = 1.25.
    exponent: f64,
}

/// Material history belonging to one piece of rope.
#[derive(Clone, Copy)]
pub struct PowerLawState {
    /// Extension of the slowly recovering element divided by unloaded length.
    retarded_strain: f64,
    /// True once this piece has crossed the impact threshold on a rising load.
    softened: bool,
}

impl PowerLawState {
    /// Specify how much strain the slowly recovering element already carries.
    /// Zero describes the recovered rope at first engagement in the drop tests.
    /// A positive value delays tension on reloading until total strain exceeds it.
    ///
    /// # Panics
    ///
    /// Retarded strain must be finite and nonnegative.
    pub fn from_retarded_strain(retarded_strain: f64) -> Self {
        assert!(retarded_strain.is_finite() && retarded_strain >= 0.0);
        Self {
            retarded_strain,
            softened: false,
        }
    }

    /// Current extension of the recovering element as a fraction of unloaded length.
    pub fn retarded_strain(&self) -> f64 {
        self.retarded_strain
    }

    /// State of a joined length, using its averaged strain and selected branch.
    pub(crate) fn joined(z: f64, softened: bool) -> Self {
        Self {
            softened,
            ..Self::from_retarded_strain(z)
        }
    }

    /// Whether this piece has undergone its one-time reduction in retarded stiffness.
    pub fn is_softened(&self) -> bool {
        self.softened
    }
}

impl PowerLawRope {
    /// Create a material from the strain-form force scale K (in N) and power p.
    ///
    /// A fit expressed in kN as a function of extension in metres has a
    /// length-specific coefficient k. Convert once using K = 1000 k L₀ᵖ,
    /// where L₀ is the unloaded length in metres **of the fitted span**.
    ///
    /// # Panics
    ///
    /// Both coefficients must be finite and positive.
    pub fn new(force_scale_n: f64, exponent: f64) -> Self {
        assert!(force_scale_n.is_finite() && force_scale_n > 0.0);
        assert!(exponent.is_finite() && exponent > 0.0);
        Self {
            force_scale_n,
            exponent,
        }
    }

    /// Tensile force in N at the current total strain and material state.
    ///
    /// For each piece, strain ε = (L − L₀) / L₀ uses its own unloaded length.
    /// Subtract the retarded strain z to find the strain available to the
    /// instantaneous spring. For ε ≤ z the rope is slack. Above this
    /// threshold its tension is K (ε − z)ᵖ. Evaluating force leaves z fixed.
    ///
    /// # Panics
    ///
    /// Total strain must be finite. Negative values represent slack.
    pub fn tension_n(&self, strain: f64, state: &PowerLawState) -> f64 {
        assert!(strain.is_finite());
        self.elastic_tension_n(strain - state.retarded_strain)
    }

    fn elastic_tension_n(&self, elastic_strain: f64) -> f64 {
        self.force_scale_n * elastic_strain.max(0.0).powf(self.exponent)
    }
}
