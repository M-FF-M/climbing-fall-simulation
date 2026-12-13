//! Decode the axial law independently of the spatial damping and bending
//! shared by both materials. Field names and units match the resolved JSON.
use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG};
use fall_core::power_law::{PowerLawRope, Retardation};
use fall_core::sls::StandardLinearSolid;
use fall_core::world::{RopeMaterial, SegmentDamping};
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Material {
    model_version: u32,
    initial_memory: String,
    #[serde(flatten)]
    axial: AxialLaw,
    #[serde(rename = "axial_damping_N_s")]
    axial_damping_n_s: f64,
    #[serde(rename = "transverse_damping_N_s")]
    transverse_damping_n_s: f64,
    #[serde(rename = "flexural_rigidity_N_m2")]
    flexural_rigidity_n_m2: f64,
}

#[derive(Deserialize)]
#[serde(tag = "model", rename_all = "kebab-case")]
enum AxialLaw {
    SignedSls {
        #[serde(rename = "compliance_per_N")]
        compliance_per_n: f64,
        equilibrium_fraction: f64,
        relaxation_s: f64,
    },
    FittedPowerLaw {
        #[serde(rename = "K_N")]
        force_scale_n: f64,
        p: f64,
        #[serde(rename = "Kr0_N")]
        initial_stiffness_n: f64,
        #[serde(rename = "Kr1_N")]
        softened_stiffness_n: f64,
        tau_s: f64,
        b_s: f64,
    },
}

impl Material {
    pub(super) fn build(&self, scenario_version: u32) -> Result<RopeMaterial, String> {
        if self.model_version != 1 {
            return Err("unsupported rope material model_version".into());
        }
        let axial = match self.axial {
            AxialLaw::SignedSls {
                compliance_per_n,
                equilibrium_fraction,
                relaxation_s,
            } => {
                if self.initial_memory != "equilibrated"
                    || compliance_per_n <= 0.0
                    || !(0.0..=1.0).contains(&equilibrium_fraction)
                    || relaxation_s <= 0.0
                {
                    return Err("expected a valid equilibrated signed SLS material".into());
                }
                RopeMaterial::from(StandardLinearSolid::from_compliance(
                    compliance_per_n,
                    equilibrium_fraction,
                    relaxation_s,
                ))
            }
            AxialLaw::FittedPowerLaw {
                force_scale_n,
                p,
                initial_stiffness_n,
                softened_stiffness_n,
                tau_s,
                b_s,
            } => {
                if scenario_version < 4 {
                    return Err("fitted-power-law requires fall-scenario version 4".into());
                }
                if self.initial_memory != "recovered" {
                    return Err("fitted-power-law requires recovered initial memory".into());
                }
                if force_scale_n <= 0.0
                    || p <= 0.0
                    || tau_s <= 0.0
                    || b_s < 0.0
                    || softened_stiffness_n <= 0.0
                    || softened_stiffness_n >= initial_stiffness_n
                {
                    return Err("expected K_N, p, tau_s > 0, b_s >= 0 and 0 < Kr1_N < Kr0_N".into());
                }
                // The fitted law uses two standard test weights even in a scene
                // with different gravity or a climber of a different mass.
                // Use the fitter's kN-to-N conversion for identical rounding.
                let test_weight_kn = (MASS_KG / 1000.0) * GRAVITY_M_S2;
                let threshold_n = 2.0 * (1000.0 * test_weight_kn);
                let recovery = Retardation::new(initial_stiffness_n, tau_s, b_s)
                    .with_impact_softening(threshold_n, softened_stiffness_n);
                RopeMaterial::from((PowerLawRope::new(force_scale_n, p), recovery))
            }
        };
        if self.axial_damping_n_s < 0.0
            || self.transverse_damping_n_s < 0.0
            || self.flexural_rigidity_n_m2 < 0.0
        {
            return Err("damping and bending coefficients must be nonnegative".into());
        }
        Ok(axial
            .with_damping(SegmentDamping::new(
                self.axial_damping_n_s,
                self.transverse_damping_n_s,
            ))
            .with_bending_rigidity(self.flexural_rigidity_n_m2))
    }
}
