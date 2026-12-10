//! Optional losses from relative endpoint velocity on a straight 3D piece.
//! See `docs/physics/segment-damping.tex` for the mechanical power balance.

use super::Body;
use crate::vec3::Vec3;

/// Coefficients in N·s. Dividing by the unloaded piece length gives the
/// dashpot coefficients in N·s/m. Each channel can be enabled independently.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentDamping {
    pub(super) stretch_n_s: f64,
    pub(super) transverse_n_s: f64,
}

impl SegmentDamping {
    /// Use only the losses already present in the selected material law.
    pub const OFF: Self = Self {
        stretch_n_s: 0.0,
        transverse_n_s: 0.0,
    };

    /// Values of the JavaScript setup's rope-stretch-damping and rope-bend-damping.
    pub const JS_BASELINE: Self = Self {
        stretch_n_s: 0.1,
        transverse_n_s: 0.02,
    };

    /// Supply stretch followed by transverse damping, both in N·s.
    ///
    /// # Panics
    /// Both coefficients must be finite and nonnegative.
    pub fn new(stretch_n_s: f64, transverse_n_s: f64) -> Self {
        assert!(stretch_n_s.is_finite() && stretch_n_s >= 0.0);
        assert!(transverse_n_s.is_finite() && transverse_n_s >= 0.0);
        Self {
            stretch_n_s,
            transverse_n_s,
        }
    }

    /// Project vB−vA along and across the current A-to-B unit tangent.
    /// Equal and opposite loads do work at rate −F_on_A · (vB−vA).
    pub(super) fn sample(
        self,
        a: &Body,
        b: &Body,
        axis: Vec3,
        rest_m: f64,
        feed_speed: f64,
    ) -> DampingSample {
        let mut sample = DampingSample::ZERO;
        // The JS transverse damper acts only between two moving bodies.
        // A fixed support can still transmit the axial dashpot reaction.
        let transverse = self.transverse_n_s > 0.0 && a.mass_kg.is_some() && b.mass_kg.is_some();
        if self.stretch_n_s == 0.0 && !transverse {
            return sample;
        }
        let relative = b.centre.velocity_m_s - a.centre.velocity_m_s;
        let speed = relative.dot(axis);
        if self.stretch_n_s > 0.0 {
            // Material feed changes strain even at fixed node positions:
            // rest_length * strain_rate = geometric_speed - stretch * rest_rate.
            let stretching = speed - feed_speed;
            sample.stretch_force_n = self.stretch_n_s * stretching / rest_m;
            sample.stretch_loss_w = sample.stretch_force_n * stretching;
        }
        if transverse {
            // This JS comparison term also damps rigid rotation, which has
            // transverse relative velocity even at constant angle between pieces.
            let across = relative - axis * speed;
            sample.transverse_force_on_a_n = across * self.transverse_n_s / rest_m;
            sample.transverse_loss_w = sample.transverse_force_on_a_n.dot(across);
        }
        sample
    }
}

/// Instantaneous additional damping loads and positive rates of energy loss.
/// A host can integrate each power channel over physical time to obtain joules.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DampingSample {
    /// Signed force along A→B on the first end (N), positive during lengthening.
    pub stretch_force_n: f64,
    /// Force perpendicular to the piece on the first end (N).
    pub transverse_force_on_a_n: Vec3,
    /// Power removed from axial relative motion (W).
    pub stretch_loss_w: f64,
    /// Power removed from transverse relative motion (W).
    pub transverse_loss_w: f64,
}

impl DampingSample {
    const ZERO: Self = Self {
        stretch_force_n: 0.0,
        transverse_force_on_a_n: Vec3::ZERO,
        stretch_loss_w: 0.0,
        transverse_loss_w: 0.0,
    };
}
