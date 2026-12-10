//! Axial response of a short 3D piece. A positive signed force pulls the
//! ends together, a negative force pushes them apart along the same line.
//! See the piecewise force and release check in `docs/physics/axial-compression.tex`.

use super::sections::MaterialSection;
use super::{RopeId, SegmentDamping, bending::RopeBends};
use crate::power_law::{ImpactSoftening, PowerLawRope, PowerLawState};
use crate::sls::{SlsState, StandardLinearSolid};
use std::sync::Arc;

/// Material history at one instant. The Maxwell dashpot in the signed SLS
/// and the retarded element of the fitted law obey different equations.
#[derive(Clone, Copy)]
pub enum SegmentHistory {
    /// State of the series power spring and recovering element.
    PowerLaw(PowerLawState),
    /// Dashpot state in the Maxwell arm.
    SignedSls(SlsState),
}

impl SegmentHistory {
    /// Strain across the dashpot. For the power law this is the nonnegative
    /// retarded strain z. The Maxwell dashpot of the SLS can also shorten below zero.
    pub fn retarded_strain(self) -> f64 {
        match self {
            Self::PowerLaw(s) => s.retarded_strain(),
            Self::SignedSls(s) => s.dashpot_strain(),
        }
    }

    /// Whether this piece has undergone impact softening. Only the fitted law can soften.
    pub fn is_softened(self) -> bool {
        matches!(self, Self::PowerLaw(s) if s.is_softened())
    }
}

/// Coefficients shared by every section cut from the same fitted rope.
#[derive(PartialEq)]
pub(super) struct FittedLaw {
    spring: PowerLawRope,
    recovery: ImpactSoftening,
    compression_n: f64,
}

#[derive(Clone)]
pub(super) enum Material {
    PowerLaw(Arc<FittedLaw>, PowerLawState),
    SignedSls(Arc<StandardLinearSolid>, SlsState),
}

/// Physical properties of a 3D rope. Its axial law and bending rigidity
/// describe independent responses to elongation and curvature.
#[derive(Clone)]
pub struct RopeMaterial {
    axial: Material,
    pub(super) bends: RopeBends,
    pub(super) damping: SegmentDamping,
}

impl RopeMaterial {
    /// Quasistatic signed stiffness of the JS baseline: equilibrium spring
    /// fraction 0.6 divided by compliance 0.079e-3 /N. This provisional
    /// comparison value is independent of the three manufacturer ratings.
    pub const REFERENCE_COMPRESSION_N: f64 = 0.6 / 0.079e-3;

    /// Effective flexural rigidity reported for an 8 mm braided climbing rope
    /// by Sabater et al. (2026), §3, doi:10.1016/j.jmps.2026.106628.
    /// An adjustable starting value for the fitted law. The IFT tensile
    /// ratings do not determine the rigidity of the tested ropes.
    pub const REFERENCE_BENDING_N_M2: f64 = 0.0004;

    /// Set B in N·m². For an unstretched, smoothly bent rope the moment
    /// required to hold curvature κ (1/m) is Bκ (N·m). Zero gives free joints.
    ///
    /// # Panics
    /// B must be finite and nonnegative.
    pub fn with_bending_rigidity(mut self, rigidity_n_m2: f64) -> Self {
        assert!(rigidity_n_m2.is_finite() && rigidity_n_m2 >= 0.0);
        self.bends = RopeBends::new(rigidity_n_m2);
        self
    }

    /// Add the requested velocity-dependent loads to the 3D material.
    /// Both laws start with these channels off. Select
    /// [`SegmentDamping::JS_BASELINE`] explicitly to reproduce the JS settings.
    pub fn with_damping(mut self, damping: SegmentDamping) -> Self {
        self.damping = damping;
        self
    }

    /// Supply Kc in N per unit of compressive strain. Zero enables a direct
    /// tension-only comparison with the scalar rig through a slack rebound.
    ///
    /// # Panics
    /// Kc must be finite and nonnegative.
    pub fn with_compression(
        spring: PowerLawRope,
        recovery: ImpactSoftening,
        stiffness_n: f64,
    ) -> Self {
        assert!(stiffness_n.is_finite() && stiffness_n >= 0.0);
        Self {
            axial: Material::PowerLaw(
                Arc::new(FittedLaw {
                    spring,
                    recovery,
                    compression_n: stiffness_n,
                }),
                PowerLawState::from_retarded_strain(0.0),
            ),
            bends: RopeBends::new(Self::REFERENCE_BENDING_N_M2),
            damping: SegmentDamping::OFF,
        }
    }

    pub(super) fn needs_axis(&self) -> bool {
        self.damping != SegmentDamping::OFF || self.axial.needs_axis()
    }

    pub(super) fn section(
        &self,
        origin: (RopeId, usize),
        rest_length_m: f64,
        strain: f64,
    ) -> MaterialSection {
        let mut axial = self.axial.clone();
        if let Material::SignedSls(_, s) = &mut axial {
            *s = SlsState::equilibrated(strain);
        }
        MaterialSection {
            origin: Some(origin),
            rest_length_m,
            axial,
            kg: [0.0; 2],
        }
    }
}

impl Material {
    /// Two separately constructed spans may carry exactly the same rope law.
    /// A physical change of coefficients is a boundary for homogenization.
    pub(super) fn same_law(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::PowerLaw(a, _), Self::PowerLaw(b, _)) => a == b,
            (Self::SignedSls(a, _), Self::SignedSls(b, _)) => a == b,
            _ => false,
        }
    }

    pub(super) fn needs_axis(&self) -> bool {
        match self {
            Self::PowerLaw(law, _) => law.compression_n > 0.0,
            Self::SignedSls(..) => true,
        }
    }
}

impl MaterialSection {
    pub(super) fn enter_element(&mut self, from: f64, to: f64) {
        if let Material::PowerLaw(law, s) = &mut self.axial {
            law.recovery.cross_boundary(&law.spring, s, from, to);
        }
    }

    /// Local dimensionless dashpot strain and impact-softening state.
    pub fn history(&self) -> SegmentHistory {
        match &self.axial {
            Material::PowerLaw(_, s) => SegmentHistory::PowerLaw(*s),
            Material::SignedSls(_, s) => SegmentHistory::SignedSls(*s),
        }
    }

    /// Assign the representative internal strain and, for the fitted law,
    /// its selected branch. A zero-time merge does no physical relaxation.
    pub(super) fn set_joined_history(&mut self, z: f64, softened: bool) {
        match &mut self.axial {
            Material::PowerLaw(_, s) => *s = PowerLawState::joined(z, softened),
            Material::SignedSls(_, s) => *s = SlsState::equilibrated(z),
        }
    }

    /// The material length defines the start of compression at ε = 0. The
    /// retarded strain z defines the start of tensile loading at ε = z.
    pub(super) fn force_n(&self, strain: f64) -> f64 {
        match &self.axial {
            Material::PowerLaw(law, s) => {
                law.spring.tension_n(strain, s) + law.compression_n * strain.min(0.0)
            }
            Material::SignedSls(law, s) => law.axial_force_n(strain, s),
        }
    }

    pub(super) fn energy_j(&self, strain: f64) -> f64 {
        let r = self.rest_length_m;
        match &self.axial {
            Material::PowerLaw(law, s) => {
                let compression_j = (0.5 * law.compression_n * strain.min(0.0).powi(2)) * r;
                law.recovery.stored_energy_j(&law.spring, s, strain, r) + compression_j
            }
            Material::SignedSls(law, s) => law.stored_energy_j(r, strain, s),
        }
    }

    pub(super) fn advance(&mut self, start: f64, end: f64, dt_s: f64) {
        match &mut self.axial {
            Material::PowerLaw(law, s) => {
                law.recovery.advance(&law.spring, s, start, end, dt_s);
            }
            // The baseline SLS holds the interval's starting strain during relaxation.
            Material::SignedSls(law, s) => law.relax(s, start, dt_s),
        }
    }
}

impl From<(PowerLawRope, ImpactSoftening)> for RopeMaterial {
    fn from((spring, recovery): (PowerLawRope, ImpactSoftening)) -> Self {
        Self::with_compression(spring, recovery, Self::REFERENCE_COMPRESSION_N)
    }
}

impl From<StandardLinearSolid> for RopeMaterial {
    fn from(law: StandardLinearSolid) -> Self {
        // The JS reference has transverse damping and freely hinged joints.
        Self {
            axial: Material::SignedSls(Arc::new(law), SlsState::equilibrated(0.0)),
            bends: RopeBends::new(0.0),
            damping: SegmentDamping::OFF,
        }
    }
}
