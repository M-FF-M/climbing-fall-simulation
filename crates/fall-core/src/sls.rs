//! Standard linear solid used for comparison with the JavaScript rope.
//! An equilibrium spring acts in parallel with a Maxwell arm (a second spring
//! in series with a dashpot). Both branches experience the same total strain.

/// Material coefficients shared by segments of the same rope.
/// The stiffnesses relate axial force in newtons to *strain*. Dividing by the
/// segment's unloaded length gives its stiffness in N/m.
#[derive(PartialEq)]
pub struct StandardLinearSolid {
    equilibrium_stiffness_n: f64,
    maxwell_stiffness_n: f64,
    relaxation_time_s: f64,
}

/// History of one piece of material. Strain is extension divided by unloaded length.
#[derive(Clone, Copy)]
pub struct SlsState {
    dashpot_strain: f64,
}

impl SlsState {
    /// Signed strain of the Maxwell dashpot, relative to unloaded material length.
    pub fn dashpot_strain(&self) -> f64 {
        self.dashpot_strain
    }

    /// Initialize at a strain held long enough for the Maxwell spring to relax.
    /// This matches the JS constructor, including when a segment starts stretched.
    ///
    /// # Panics
    ///
    /// The initial strain must be finite.
    pub fn equilibrated(strain: f64) -> Self {
        assert!(strain.is_finite());
        Self {
            dashpot_strain: strain,
        }
    }
}

impl StandardLinearSolid {
    /// Map the JS material inputs to the two spring coefficients.
    ///
    /// The instantaneous stiffness is 1/C, where C is compliance in 1/N.
    /// The equilibrium spring takes fraction p of that stiffness and the Maxwell
    /// spring takes 1 − p. The JS dashpot viscosity is τ times the Maxwell
    /// stiffness (N·s in strain units). The state equation needs only τ.
    ///
    /// # Panics
    ///
    /// Compliance and relaxation time must be finite and positive. The equilibrium
    /// fraction must be in [0, 1].
    pub fn from_compliance(
        compliance_per_n: f64,
        equilibrium_fraction: f64,
        relaxation_time_s: f64,
    ) -> Self {
        assert!(compliance_per_n.is_finite() && compliance_per_n > 0.0);
        assert!((0.0..=1.0).contains(&equilibrium_fraction));
        assert!(relaxation_time_s.is_finite() && relaxation_time_s > 0.0);
        Self {
            equilibrium_stiffness_n: equilibrium_fraction / compliance_per_n,
            maxwell_stiffness_n: (1.0 - equilibrium_fraction) / compliance_per_n,
            relaxation_time_s,
        }
    }

    /// Signed axial force in N. Positive means tension. As in the JS reference,
    /// a sudden unloading can leave a negative force while the dashpot recovers.
    ///
    /// # Panics
    ///
    /// The supplied strain must be finite.
    pub fn axial_force_n(&self, strain: f64, state: &SlsState) -> f64 {
        assert!(strain.is_finite());
        self.equilibrium_stiffness_n * strain
            + self.maxwell_stiffness_n * (strain - state.dashpot_strain)
    }

    /// Elastic energy in J. For each spring integrate force with respect to
    /// extension. Its energy per metre of unloaded rope is ½ K (elastic strain)².
    ///
    /// # Panics
    ///
    /// The unloaded length must be finite and positive, and the strain finite.
    pub fn stored_energy_j(&self, rest_length_m: f64, strain: f64, state: &SlsState) -> f64 {
        assert!(rest_length_m.is_finite() && rest_length_m > 0.0);
        assert!(strain.is_finite());
        let maxwell_strain = strain - state.dashpot_strain;
        0.5 * rest_length_m
            * (self.equilibrium_stiffness_n * strain.powi(2)
                + self.maxwell_stiffness_n * maxwell_strain.powi(2))
    }

    /// Relax the dashpot for dt seconds with the supplied strain held fixed.
    ///
    /// The Maxwell spring's strain (total minus dashpot strain) decays as
    /// exp(−dt/τ). Using exp_m1 retains precision for small steps. For a varying
    /// strain history, the caller chooses the value held over each interval.
    /// See the fixed-extension derivation in `docs/physics/sls.tex`.
    ///
    /// # Panics
    ///
    /// The strain must be finite and the duration finite and nonnegative.
    pub fn relax(&self, state: &mut SlsState, strain: f64, dt_s: f64) {
        assert!(strain.is_finite());
        assert!(dt_s.is_finite() && dt_s >= 0.0);
        let relaxed_fraction = -(-dt_s / self.relaxation_time_s).exp_m1();
        state.dashpot_strain += (strain - state.dashpot_strain) * relaxed_fraction;
    }
}
