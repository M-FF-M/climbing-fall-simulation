//! A light, inextensible sling can pull its ends together at full span.
//! The constraint acts at the attachment points. A light chain follows
//! those points. See `docs/physics/{static-sling,sling-shape}.tex`.

mod shape;
use shape::SlingShape;

use super::{Attachment, StepError, World};
use crate::vec3::Vec3;

/// Index of a sling in the world that created it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlingId(pub(super) usize);

/// Load over the most recent accepted positive-duration step. Initially zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlingLoad {
    /// Pull on the first attachment (N·s). The second receives its opposite.
    pub impulse_on_a_n_s: Vec3,
    /// Sum of impulse magnitudes divided by the whole physics step (N). An ideal catch
    /// has a finite impulse, but its peak force cannot be inferred from this mean.
    pub mean_tension_n: f64,
}

impl SlingLoad {
    pub(super) const ZERO: Self = Self {
        impulse_on_a_n_s: Vec3::ZERO,
        mean_tension_n: 0.0,
    };
}

/// Endpoint load path of an ideal static sling between two point bodies.
#[derive(Clone)]
pub struct StaticSling {
    /// Endpoints in the order used for the sign of the reported impulse.
    pub ends: [Attachment; 2],
    /// Greatest permitted distance between the endpoints (m).
    pub max_length_m: f64,
    /// Accepted load. Failed substeps and zero-duration force samples preserve it.
    pub load: SlingLoad,
    pub(super) trial_load: SlingLoad,
    pub(super) shape: SlingShape,
    pub(super) trial_shape: SlingShape,
}

impl StaticSling {
    /// Ordered centreline points in metres, including both attachments, in the
    /// most recent accepted configuration. Adjacent points delimit one link.
    pub fn centreline_m(&self) -> &[Vec3] {
        &self.shape.positions_m
    }
}

/// A zero span is legitimate slack and needs no direction. Check subtraction
/// and length separately because even a difference of finite points can overflow.
pub(super) fn span(a: Vec3, b: Vec3) -> Result<(f64, Vec3), StepError> {
    let delta = b - a;
    if !delta.is_finite() {
        return Err(StepError::NonFiniteMotion);
    }
    let (length, axis) = delta.length_and_direction();
    if !length.is_finite() {
        return Err(StepError::NonFiniteMotion);
    }
    Ok((length, axis.unwrap_or(Vec3::ZERO)))
}

impl World {
    /// Register a massless sling between distinct live attachments. Fixed bolts
    /// and moving bodies use the same interface. Returns None if the length is
    /// nonpositive or nonfinite, if the initial span already exceeds it,
    /// or if an attachment starts behind an existing barrier.
    pub fn add_static_sling(
        &mut self,
        ends: [Attachment; 2],
        max_length_m: f64,
    ) -> Option<SlingId> {
        if ends[0] == ends[1] || !max_length_m.is_finite() || max_length_m <= 0.0 {
            return None;
        }
        let a = self.attachment_state(ends[0])?;
        let b = self.attachment_state(ends[1])?;
        if span(a.position_m, b.position_m).ok()?.0 > max_length_m {
            return None;
        }
        let shape = SlingShape::new([a, b], max_length_m, &self.planes).ok()?;
        let id = SlingId(self.slings.len());
        self.slings.push(StaticSling {
            ends,
            max_length_m,
            load: SlingLoad::ZERO,
            trial_load: SlingLoad::ZERO,
            trial_shape: shape.clone(),
            shape,
        });
        Some(id)
    }

    /// Read the limit, endpoints and load of a registered sling.
    pub fn sling(&self, id: SlingId) -> Option<&StaticSling> {
        self.slings.get(id.0)
    }
}
