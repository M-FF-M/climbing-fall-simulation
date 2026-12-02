use fall_core::drop_rig::{GRAVITY_M_S2, MASS_KG};
use fall_core::power_law::{ImpactSoftening, PowerLawRope, Retardation};

/// Conditioned drop 2 fit in measurements/drop_fit/rating-fits.csv.
/// Convert the 2.60 m displacement-form rig coefficients (kN) to strain form (N).
pub const LENGTH_M: f64 = 2.60;

/// Supply the instantaneous law, the original branch for control runs, and
/// the fitted one-time stiffness change used in the coupled rating drop.
pub fn drop_two_material() -> (PowerLawRope, Retardation, ImpactSoftening) {
    let rope = PowerLawRope::new(1000.0 * 8.4089845 * LENGTH_M.powf(1.25), 1.25);
    let initial = || Retardation::new(1000.0 * 17.5688713 * LENGTH_M, 2.93693745, 9.83833493);
    let threshold_n = 2.0 * MASS_KG * GRAVITY_M_S2;
    let softening = initial().with_impact_softening(threshold_n, 1000.0 * 1.77692295 * LENGTH_M);
    (rope, initial(), softening)
}
