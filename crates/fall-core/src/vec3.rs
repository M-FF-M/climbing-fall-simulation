//! Cartesian vectors in the world axes used by the JavaScript captures.
//! Positive x points horizontally away from a vertical wall, positive y up,
//! and positive z sideways in the direction of increasing route offset. These
//! axes stay fixed if a wall overhangs. Gravity therefore has a negative y
//! component. The origin belongs to the physical setup.

use std::ops::{Add, Div, Mul, Neg, Sub};

/// Three components of one physical quantity, all in the same units.
/// A position is in metres, a velocity in m/s and a force in newtons.
/// Subtract positions in endpoint order: `b - a` points from A towards B.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// Horizontal component in the wall-distance direction.
    pub x: f64,
    /// Vertical component, positive upwards.
    pub y: f64,
    /// Horizontal component in the sideways direction.
    pub z: f64,
}

impl Vec3 {
    /// Zero displacement, velocity or net force, according to context.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    /// Supply the components in world (x, y, z) order.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// True when all three components can describe finite physical quantities.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// Scale of the largest component, also finite near the floating-point limit.
    pub(crate) fn max_abs_component(self) -> f64 {
        self.x.abs().max(self.y.abs()).max(self.z.abs())
    }

    /// Scalar product. With a dimensionless unit direction n, `force.dot(n)`
    /// is the signed force in N along n. Multiplying n by this scalar gives
    /// the parallel force vector. Reversing n reverses the signed component.
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Right-handed cross product. For adjacent unit tangents its direction
    /// is the bending axis and its magnitude is the sine of the turning angle.
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Euclidean length in the vector's own units and its dimensionless unit
    /// direction. Computing both together lets a rope span use the same
    /// displacement for its extension and for the direction of tension.
    ///
    /// Coincident endpoints return `(0.0, None)`: their positions alone
    /// supply no axial direction. Every finite nonzero vector has a direction,
    /// including one whose length exceeds the largest representable value.
    /// In that case the returned length is positive infinity.
    ///
    /// # Panics
    ///
    /// The components must be finite.
    pub fn length_and_direction(self) -> (f64, Option<Self>) {
        assert!(self.is_finite());
        let scale = self.max_abs_component();
        if scale == 0.0 {
            return (0.0, None);
        }
        // Divide each component by the largest magnitude before squaring.
        // The scaled length lies between 1 and sqrt(3), even when squaring
        // the original components would overflow or round to zero.
        let scaled = self / scale;
        let scaled_length = scaled.dot(scaled).sqrt();
        (scale * scaled_length, Some(scaled / scaled_length))
    }
}

/// Add like quantities, for example gravity and rope force on one body.
impl Add for Vec3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

/// Difference of like quantities, for example two attachment positions.
impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

/// Reverse the direction, as for the opposite force on the other endpoint.
impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// Scale every component, for example velocity times a duration in seconds.
impl Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }
}

/// Divide each component directly. This also handles a tiny nonzero divisor
/// whose reciprocal alone would overflow, as can occur during normalization.
impl Div<f64> for Vec3 {
    type Output = Self;
    fn div(self, divisor: f64) -> Self {
        Self::new(self.x / divisor, self.y / divisor, self.z / divisor)
    }
}
