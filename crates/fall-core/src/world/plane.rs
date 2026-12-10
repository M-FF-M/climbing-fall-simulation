//! Frictionless contact with a stationary half-space. The outward normal
//! points into the space a moving point may occupy. See `docs/physics/plane-contact.tex`.

use super::{BodyId, World};
use crate::vec3::Vec3;

/// Geometry at a query position, independent of mass, velocity and step size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceQuery {
    /// Perpendicular distance in metres, positive on the allowed side.
    pub signed_gap_m: f64,
    /// Dimensionless outward unit normal at the nearest point.
    pub normal: Vec3,
    /// Orthogonal projection of the query position onto the surface (m).
    pub closest_point_m: Vec3,
}

/// An infinite plane through a specified point, with one blocked side.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub(super) point_m: Vec3,
    pub(super) normal: Vec3,
}

impl Plane {
    /// Normalize the supplied outward direction once. A floor has normal
    /// (0,1,0). A JS wall at overhang angle α has normal (cos α,−sin α,0).
    /// Returns None for nonfinite input or a zero direction.
    pub fn new(point_m: Vec3, outward: Vec3) -> Option<Self> {
        if !point_m.is_finite() || !outward.is_finite() {
            return None;
        }
        let (_, normal) = outward.length_and_direction();
        Some(Self {
            point_m,
            normal: normal?,
        })
    }

    /// For a point x, compute g = (x−p)·n and its projection x−g n.
    /// Returns None if the geometry cannot be represented in metres.
    pub fn query(&self, position_m: Vec3) -> Option<SurfaceQuery> {
        let signed_gap_m = self.gap_m(position_m)?;
        Some(SurfaceQuery {
            signed_gap_m,
            normal: self.normal,
            closest_point_m: self.closest_point(position_m, signed_gap_m)?,
        })
    }

    pub(super) fn gap_m(&self, position_m: Vec3) -> Option<f64> {
        let gap = (position_m - self.point_m).dot(self.normal);
        gap.is_finite().then_some(gap)
    }

    pub(super) fn closest_point(&self, position_m: Vec3, gap_m: f64) -> Option<Vec3> {
        let projected = position_m - self.normal * gap_m;
        // A large normal displacement can round away a small floor height.
        // Remove the residual measured from the plane at the projected point.
        let corrected = projected - self.normal * self.gap_m(projected)?;
        corrected.is_finite().then_some(corrected)
    }
}

/// Stable handle for a plane registered in this world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneId(pub(super) usize);

/// One nonzero impulse in the last accepted positive-duration step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneContact {
    /// Moving point which received the impulse, including its rope mass share.
    pub body: BodyId,
    /// Plane receiving the opposite impulse.
    pub plane: PlaneId,
    /// Outward normal impulse on the body (N·s). Divide by the step in
    /// seconds for its mean force. A rigid impact has no finite peak force.
    pub impulse_on_body_n_s: Vec3,
}

impl World {
    /// Make a frictionless plane act on every moving point, including rope
    /// nodes added later. Fixed attachments retain their prescribed positions.
    pub fn add_plane(&mut self, plane: Plane) -> PlaneId {
        let id = PlaneId(self.planes.len());
        self.planes.push(plane);
        id
    }

    /// Read the geometry which supplied a contact impulse.
    pub fn plane(&self, id: PlaneId) -> Option<&Plane> {
        self.planes.get(id.0)
    }

    /// Nonzero body/plane impulses from the last accepted step of positive
    /// duration. An absent pair exerted zero impulse during that step.
    pub fn plane_contacts(&self) -> &[PlaneContact] {
        &self.contacts
    }
}
