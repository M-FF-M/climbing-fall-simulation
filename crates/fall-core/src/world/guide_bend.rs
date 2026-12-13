//! A point eye turns a continuous rope over a short bearing surface.
//! Represent that turn by one elastic energy; the eye has no spin or extra nodes.

use super::{
    Attachment, BendSample, RopeId, RopePath, RopePathId, SegmentedRope, Slot, StepError, World,
};
use crate::vec3::Vec3;

/// Geometry on each side of the eye, in material traversal order.
pub(super) struct GuideBend {
    pub(super) nodes: [Attachment; 3],
    rest_m: [f64; 2],
    contact_m: f64,
    fade_m: [f64; 2],
    rigidity_n_m2: [f64; 2],
}

impl RopePath {
    pub(super) fn bend(&self, ropes: &[SegmentedRope], i: usize) -> GuideBend {
        let a = &ropes[self.spans[i].0];
        let b = &ropes[self.spans[i + 1].0];
        let n = a.cells.len();
        let contact_m = self.contact_m.unwrap_or(0.0);
        GuideBend {
            nodes: [a.nodes[n - 1], a.nodes[n], b.nodes[1]],
            rest_m: [a.cells[n - 1].rest_m, b.cells[0].rest_m],
            contact_m,
            fade_m: [a, b].map(|s| contact_m.min(0.25 * s.piece_rest_m)),
            rigidity_n_m2: [a, b].map(|s| s.material.bends.rigidity_n_m2),
        }
    }
}

/// The tangent of a collapsing chord eventually becomes undefined. Fade its
/// contribution over the smaller of the bearing length and a quarter of the
/// original mesh spacing. Ordinary refinement thus preserves a resolved turn.
/// Return w, w/l and dw/dl without dividing by the disappearing length l.
fn weight(l: f64, fade: f64) -> (f64, f64, f64) {
    if l >= fade {
        return (1.0, l.recip(), 0.0);
    }
    let s = l / fade;
    let slope = s * (3.0 - 2.0 * s);
    (s * slope, slope / fade, 6.0 * s * (1.0 - s) / fade)
}

impl GuideBend {
    // K in N m: the turn occupies the bearing plus the two adjacent half-cells.
    fn stiffness(&self) -> f64 {
        // A seated end has no exterior tangent. A freely hinged eye or a
        // perfectly flexible strand transmits no moment either.
        if self.contact_m == 0.0 || self.rest_m.contains(&0.0) || self.rigidity_n_m2.contains(&0.0)
        {
            return 0.0;
        }
        let [left, right] = self.rigidity_n_m2;
        if left == right {
            return left / (self.contact_m + self.rest_m[0].midpoint(self.rest_m[1]));
        }
        // Equal moment through both halves means their angular compliances
        // add. Assign half the bearing length to each side of a splice.
        let compliance = |i: usize| self.rest_m[i].midpoint(self.contact_m) / self.rigidity_n_m2[i];
        (compliance(0) + compliance(1)).recip()
    }

    fn chords(&self, slots: &[Slot]) -> Result<[(f64, Vec3); 2], StepError> {
        let [a, eye, b] = self
            .nodes
            .map(|at| at.body.lookup(slots).unwrap().centre.position_m);
        let chord = |v: Vec3| {
            if !v.is_finite() {
                return Err(StepError::NonFiniteMotion);
            }
            let (l, direction) = v.length_and_direction();
            l.is_finite()
                .then_some((l, direction.unwrap_or(Vec3::ZERO)))
                .ok_or(StepError::NonFiniteMotion)
        };
        Ok([chord(eye - a)?, chord(b - eye)?])
    }

    /// U = K w(l) w(r) |u-v|²/2. For resolved chords this gives moment
    /// K sin(theta), finite through a U-turn and linear in a small angle.
    /// The two outer forces are the negative position gradients of U.
    /// Translation invariance gives the equal and opposite load on the eye.
    pub(super) fn sample(&self, slots: &[Slot]) -> Result<BendSample, StepError> {
        let k = self.stiffness();
        if k == 0.0 {
            return Ok(BendSample::ZERO);
        }
        let [(l, u), (r, v)] = self.chords(slots)?;
        let (wl, wl_over_l, dwl) = weight(l, self.fade_m[0]);
        let (wr, wr_over_r, dwr) = weight(r, self.fade_m[1]);
        let diff = u - v;
        let turn = 0.5 * diff.dot(diff);
        let normal = u.cross(v);
        // The cross products turn the tangents. The longitudinal terms are
        // the derivatives of the taper and vanish for fully resolved chords.
        let a = (u * (dwl * turn) + u.cross(normal) * wl_over_l) * (k * wr);
        let b = (v.cross(normal) * wr_over_r - v * (dwr * turn)) * (k * wl);
        let forces_n = [a, -(a + b), b];
        let stored_energy_j = k * wl * wr * turn;
        if !stored_energy_j.is_finite() || !forces_n.iter().all(|f| f.is_finite()) {
            return Err(StepError::NonFiniteLoad);
        }
        Ok(BendSample {
            stored_energy_j,
            forces_n,
        })
    }

    /// Explicit angular stiffness scales as K/l². Below the fade length the
    /// cubic taper bounds its derivatives. Include both neighbours and the
    /// moving eye, with margin for the taper and the shared middle force.
    pub(super) fn needs_substep(&self, slots: &[Slot], h: f64) -> Result<bool, StepError> {
        let k = self.stiffness();
        if k == 0.0 {
            return Ok(false);
        }
        let edges = self.chords(slots)?;
        let inv = self.nodes.map(|at| {
            at.body
                .lookup(slots)
                .unwrap()
                .mass_kg
                .map_or(0.0, f64::recip)
        });
        let estimate: f64 = (0..2)
            .map(|j| {
                let l = edges[j].0.max(self.fade_m[j]);
                (inv[j] + inv[j + 1]) * (h / l).powi(2)
            })
            .sum();
        Ok(16.0 * k * estimate >= 1.0)
    }
}

impl World {
    /// Energy of eye turns touched by a mesh edit. For a merge preview use
    /// the replacement chord and combined rest length without changing the world.
    pub(super) fn guide_patch_energy(
        &self,
        id: RopeId,
        i: usize,
        n: usize,
        merged: bool,
    ) -> Option<f64> {
        let rope = self.rope(id)?;
        if i != 0 && i + n != rope.cells.len() {
            return Some(0.0);
        }
        let mut energy = 0.0;
        for path in self.rope_paths.iter().filter(|p| p.contact_m.is_some()) {
            for (g, spans) in path.spans.windows(2).enumerate() {
                let (side, outer) = if spans[0] == id && i + n == rope.cells.len() {
                    (0, i)
                } else if spans[1] == id && i == 0 {
                    (1, n)
                } else {
                    continue;
                };
                let mut bend = path.bend(&self.ropes, g);
                if merged {
                    bend.nodes[2 * side] = rope.nodes[outer];
                    bend.rest_m[side] = rope.cells[i..i + n].iter().map(|c| c.rest_m).sum();
                }
                energy += bend.sample(&self.slots).ok()?.stored_energy_j;
            }
        }
        Some(energy)
    }

    /// Set the effective length (m) over which this route bears on each eye.
    /// New paths use 0.02 m. Use None to reproduce the Phase D freely turning eye.
    pub fn set_guide_contact_length(
        &mut self,
        path: RopePathId,
        metres: Option<f64>,
    ) -> Option<()> {
        if metres.is_some_and(|l| !l.is_finite() || l <= 0.0) {
            return None;
        }
        self.rope_paths.get_mut(path.0)?.contact_m = metres;
        Some(())
    }

    /// Energy (J) and forces (N) for this visit alone at the current geometry.
    pub fn guide_bend_sample(&self, path: RopePathId, i: usize) -> Option<BendSample> {
        let route = self.rope_path(path)?;
        route.passage.get(i)?;
        route.bend(&self.ropes, i).sample(&self.slots).ok()
    }
}
