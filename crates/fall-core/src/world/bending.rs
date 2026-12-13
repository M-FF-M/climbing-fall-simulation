//! Centreline bending of a naturally straight, isotropic Kirchhoff rod.
//! The discrete curvature is from Bergou et al., *Discrete Elastic Rods*
//! (2008), §4. See `docs/physics/rope-bending.tex` for the derivation.

use super::{Attachment, StepError, StepForces};
use crate::vec3::Vec3;

/// Elastic contribution of one interior rope joint or threaded eye at the accepted geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BendSample {
    /// Energy in J stored in this turn of the rope.
    pub stored_energy_j: f64,
    /// Negative energy gradients in N, ordered as preceding, middle and following node.
    pub forces_n: [Vec3; 3],
}

impl BendSample {
    pub(super) const ZERO: Self = Self {
        stored_energy_j: 0.0,
        forces_n: [Vec3::ZERO; 3],
    };
}

/// Current length (m) and unit tangent oriented from the first end to the last.
#[derive(Clone, Copy)]
struct Edge {
    length_m: f64,
    tangent: Vec3,
}

impl Edge {
    fn between(a: Vec3, b: Vec3) -> Result<Self, StepError> {
        let span = b - a;
        if !span.is_finite() {
            return Err(StepError::NonFiniteMotion);
        }
        let (length_m, direction) = span.length_and_direction();
        if !length_m.is_finite() {
            return Err(StepError::NonFiniteMotion);
        }
        Ok(Self {
            length_m,
            tangent: direction.ok_or(StepError::UndefinedRopeAxis)?,
        })
    }
}

/// For adjacent tangents u,v turning through θ, the curvature binormal q
/// points out of their plane and has length 2 tan(θ/2). Each interior joint
/// represents half of each neighbouring unloaded edge, with combined length d.
/// Its energy is B |q|²/(2d), where B is flexural rigidity in N·m².
fn joint(left: Edge, right: Edge, b_over_d: f64) -> Result<BendSample, StepError> {
    let (u, v) = (left.tangent, right.tangent);
    let cosine = u.dot(v);
    // (u+v) × (v-u) = 2 u × v. Taking the small sum or difference first
    // retains the turning plane for nearly parallel or antiparallel edges.
    let twice_cross = (u + v).cross(v - u);
    let q = if cosine >= 0.0 {
        twice_cross / (1.0 + cosine)
    } else {
        // Near a hairpin, 1+cos θ can round to zero. Use the equivalent
        // tan(θ/2) = (1−cos θ)/sin θ. An exact reversal has no finite bend.
        let (twice_sine, axis) = twice_cross.length_and_direction();
        axis.ok_or(StepError::FoldedRopeJoint)? * (4.0 * (1.0 - cosine) / twice_sine)
    };
    if q == Vec3::ZERO {
        return Ok(BendSample::ZERO);
    }
    let q_squared = q.dot(q);
    let stored_energy_j = 0.5 * b_over_d * q_squared;
    // dU/dθ = (B/d) |q| sec²(θ/2). Turning the tangents by moving the
    // outer nodes gives the two transverse forces. Translation invariance
    // fixes the middle force. Each joint also has zero net torque.
    let moment_n_m = q * b_over_d * (1.0 + 0.25 * q_squared);
    let first = u.cross(moment_n_m) / left.length_m;
    let last = v.cross(moment_n_m) / right.length_m;
    let forces_n = [first, -(first + last), last];
    if !stored_energy_j.is_finite() || !forces_n.iter().all(|f| f.is_finite()) {
        return Err(StepError::NonFiniteLoad);
    }
    Ok(BendSample {
        stored_energy_j,
        forces_n,
    })
}

/// Forces depend only on geometry. Compute them once per configuration.
/// The two buffers let the world discard a rejected motion and retry.
#[derive(Clone)]
pub(super) struct RopeBends {
    pub(super) rigidity_n_m2: f64,
    accepted: Vec<BendSample>,
    trial: Vec<BendSample>,
}

impl RopeBends {
    pub(super) fn new(rigidity_n_m2: f64) -> Self {
        Self {
            rigidity_n_m2,
            accepted: Vec::new(),
            trial: Vec::new(),
        }
    }

    pub(super) fn prepare(
        &mut self,
        joint_rest_m: impl Fn(usize) -> f64,
        mut positions: impl Iterator<Item = Vec3>,
    ) -> Result<(), StepError> {
        self.trial.clear();
        if self.rigidity_n_m2 == 0.0 {
            return Ok(());
        }
        let (Some(a), Some(mut b), Some(c)) =
            (positions.next(), positions.next(), positions.next())
        else {
            return Ok(()); // A single piece has no interior joint.
        };
        let mut left = Edge::between(a, b)?;
        for (i, c) in std::iter::once(c).chain(positions).enumerate() {
            let right = Edge::between(b, c)?;
            self.trial
                .push(joint(left, right, self.rigidity_n_m2 / joint_rest_m(i))?);
            left = right;
            b = c;
        }
        Ok(())
    }

    pub(super) fn accept(&mut self) {
        std::mem::swap(&mut self.accepted, &mut self.trial);
    }

    /// Only the two joints bounding a merged chord acquire new tangents and
    /// integration lengths. Validate them before retiring the middle node.
    pub(super) fn merged_joint(&self, x: [Vec3; 3], rest_m: f64) -> Result<BendSample, StepError> {
        if self.rigidity_n_m2 == 0.0 {
            return Ok(BendSample::ZERO);
        }
        joint(
            Edge::between(x[0], x[1])?,
            Edge::between(x[1], x[2])?,
            self.rigidity_n_m2 / rest_m,
        )
    }

    pub(super) fn accept_merge(&mut self, i: usize, ends: [Option<BendSample>; 2]) {
        if self.rigidity_n_m2 > 0.0 {
            self.accepted.remove(i);
            if let Some(left) = ends[0] {
                self.accepted[i - 1] = left;
            }
            if let Some(right) = ends[1] {
                self.accepted[i] = right;
            }
        }
    }

    pub(super) fn sample(&self, interior_index: usize) -> BendSample {
        if self.rigidity_n_m2 == 0.0 {
            BendSample::ZERO
        } else {
            self.accepted[interior_index]
        }
    }

    pub(super) fn add_forces(
        &self,
        nodes: &[Attachment],
        forces: &mut StepForces<'_>,
    ) -> Result<(), StepError> {
        for (bend, triple) in self.accepted.iter().zip(nodes.windows(3)) {
            for (&node, force) in triple.iter().zip(bend.forces_n) {
                forces.add_force(node, force)?;
            }
        }
        Ok(())
    }
}
