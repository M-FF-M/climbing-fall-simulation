//! Ordinary coarsening of a smooth patch on a threaded rope. These are
//! spatial approximation tolerances, independent of the material law. A
//! declined edit leaves the accepted fall available for the next force kick.
use super::{GuideMesh, MaterialSection, RopeId, RopePathId, World};
use crate::vec3::Vec3;

struct Pair {
    first: usize,
    // For redistribution, split the long piece before merging the short
    // piece with just the adjoining fragment. The far fragment keeps its history.
    cut: Option<(usize, f64)>,
    merge: usize,
    error: f64,
}

/// Absolute allowance in newtons near zero, relative allowance under load.
fn force_allowance(magnitude_n: f64) -> f64 {
    1.0 + 0.02 * magnitude_n
}

fn magnitude(v: Vec3) -> f64 {
    v.length_and_direction().0
}

impl World {
    pub(super) fn mesh_contact(&self, body: &super::Body, spacing: f64) -> bool {
        let x = body.centre.position_m;
        let tolerance = 32.0 * f64::EPSILON * spacing.max(x.max_abs_component());
        let on_plane = self
            .planes
            .iter()
            .any(|p| p.gap_m(x).is_none_or(|d| d <= tolerance));
        body.mass_kg.is_some() && (on_plane || body.constraint_impulse_n_s != Vec3::ZERO)
    }

    fn ordinary_pair(&self, id: RopeId, i: usize) -> Option<Pair> {
        let rope = self.rope(id)?;
        let cells = rope.cells.get(i..)?.get(..2)?;
        let [left, right] = [cells[0].rest_m, cells[1].rest_m];
        let spacing = rope.piece_rest_m;
        if left.min(right) <= 0.0 || left.min(right) >= 0.5 * spacing {
            return None;
        }
        let nodes = &rope.nodes[i..i + 3];
        let mid = nodes[1];
        if self.pinned_to_material(mid) || self.named.values().any(|at| *at == mid) {
            return None;
        }
        let [a, m, b] = [0, 1, 2].map(|j| self.body(nodes[j].body).unwrap());
        // Keep a moving contact, including a resting point with zero impulse.
        // Moving an outer velocity by mass transfer also affects a constraint.
        for body in [a, m, b] {
            if self.mesh_contact(body, spacing) {
                return None;
            }
        }
        let x = m.centre.position_m - a.centre.position_m;
        let y = b.centre.position_m - m.centre.position_m;
        let (lx, u) = x.length_and_direction();
        let (ly, v) = y.length_and_direction();
        let chord = magnitude(b.centre.position_m - a.centre.position_m);
        let rest = left + right;
        // Leave headroom below the split limits of 1.5a and 2a. For a
        // larger pair move the boundary to half its material length. Each
        // child must clear the short trigger by at least 0.15a.
        let balance = rest > 1.30 * spacing || chord > 1.70 * spacing;
        if balance && (!(0.65..=1.30).contains(&(0.5 * rest / spacing)) || chord > 3.40 * spacing) {
            return None;
        }
        let speed_jump = magnitude(m.centre.velocity_m_s - a.centre.velocity_m_s)
            .max(magnitude(b.centre.velocity_m_s - m.centre.velocity_m_s));
        // Compare both angle and contour. A very short edge can hide a sharp
        // turn in the contour difference alone. Velocities are relative (m/s).
        let mut error = ((1.0 - u?.dot(v?)) / 0.015)
            .max((lx + ly - chord) / (0.002 * spacing))
            .max((lx / left - ly / right).abs() / 0.02)
            .max(speed_jump / 0.25);
        if error > 1.0 {
            return None;
        }
        let parts = || rope.sections[i..i + 2].iter().flatten();
        let first = parts().next()?.history();
        let mut low = first.retarded_strain();
        let mut high = low;
        for s in parts() {
            let h = s.history();
            if h.is_softened() != first.is_softened() {
                return None;
            }
            low = low.min(h.retarded_strain());
            high = high.max(h.retarded_strain());
        }
        error = error.max((high - low) / super::sections::MAX_STRAIN_DIFFERENCE);
        if error > 1.0 {
            return None;
        }
        let representative = MaterialSection::representative(parts()).ok()?;
        let predicted = representative.force_n(chord / rest - 1.0);
        for k in [i, i + 1] {
            let f = self.segment_sample(id, k)?.axial_force_n;
            error = error.max((predicted - f).abs() / force_allowance(f.abs()));
        }
        if error > 1.0 {
            return None;
        }
        let (cut, merge) = if !balance {
            (None, i)
        } else if left > right {
            (Some((i, 0.5 * rest / left)), i + 1)
        } else {
            (Some((i + 1, (0.5 * rest - left) / right)), i)
        };
        Some(Pair {
            first: i,
            cut,
            merge,
            error,
        })
    }

    /// Include the bending joints just outside the changed pieces. Their
    /// integration lengths also change even though the outer nodes survive.
    pub(super) fn patch_energy(&self, id: RopeId, i: usize, count: usize) -> Option<f64> {
        let mut energy = self.guide_patch_energy(id, i, count, false)?;
        for k in i..i + count {
            energy += self.segment_sample(id, k)?.stored_energy_j;
        }
        for j in i..=i + count {
            energy += self
                .rope(id)?
                .bend_sample(j)
                .map_or(0.0, |b| b.stored_energy_j);
        }
        energy.is_finite().then_some(energy)
    }

    /// Compare complete guide loads, including bending, damping and any
    /// other strand sharing the now differently weighted moving carabiner.
    fn guides_preserved(&self, edited: &Self) -> Option<()> {
        for (p, path) in self.rope_paths.iter().enumerate() {
            for i in 0..path.passage.len() {
                let old = self.guide_sample(RopePathId(p), i)?;
                let new = edited.guide_sample(RopePathId(p), i)?;
                let f = old.rope_force_n();
                if magnitude(new.rope_force_n() - f) > force_allowance(magnitude(f)) {
                    return None;
                }
                for (a, b) in old.strands.iter().zip(new.strands) {
                    if magnitude(b.force_on_guide_n - a.force_on_guide_n)
                        > force_allowance(magnitude(a.force_on_guide_n))
                        || (b.tension_n - a.tension_n).abs() > force_allowance(a.tension_n)
                    {
                        return None;
                    }
                }
            }
        }
        Some(())
    }

    /// Stage only a pair that passes the inexpensive local checks. A failed
    /// cut, merge or load check discards both operations and their reactions.
    fn try_ordinary_pair(&self, id: RopeId, pair: Pair) -> Option<Self> {
        let mut trial = self.clone();
        let mut impulses = Vec::new();
        if let Some((i, f)) = pair.cut {
            let nodes = &trial.ropes[id.0].nodes;
            let ends = [nodes[i], nodes[i + 1]];
            let split = trial.split_rope_piece(id, i, f).ok()?;
            impulses.extend(ends.into_iter().zip(split.support_impulses_n_s));
        }
        let i = pair.merge;
        let nodes = &trial.ropes[id.0].nodes;
        let ends = [nodes[i], nodes[i + 2]];
        let merge = trial.merge_rope_pieces(id, i).ok()?;
        impulses.extend(ends.into_iter().zip(merge.support_impulses_n_s));
        impulses.retain(|(_, j)| *j != Vec3::ZERO);
        trial.add_mesh_impulses(impulses).ok()?;
        let old_energy = self.patch_energy(id, pair.first, 2)?;
        let count = if pair.cut.is_some() { 2 } else { 1 };
        let new_energy = trial.patch_energy(id, pair.first, count)?;
        if (new_energy - old_energy).abs() > 0.001 + 0.02 * old_energy {
            return None;
        }
        self.guides_preserved(&trial)?;
        Some(trial)
    }

    /// Inspect after contacts and end events on the first step and every 1 ms.
    /// Accept at most one pair per span so a single withdrawal does not
    /// repeatedly coarsen the same patch.
    pub(super) fn coarsen_short_pieces(&mut self, dt: f64) {
        const INTERVAL_S: f64 = 0.001;
        self.merge_wait_s -= dt;
        if self.merge_wait_s > 32.0 * f64::EPSILON * INTERVAL_S {
            return;
        }
        // Carry overshoot to the next time boundary. A coarse solver step
        // crossing several boundaries still inspects its final geometry once.
        self.merge_wait_s = INTERVAL_S + self.merge_wait_s % INTERVAL_S;
        for p in 0..self.rope_paths.len() {
            if matches!(
                self.rope_paths[p].mesh,
                GuideMesh::Fixed | GuideMesh::SplitOnly
            ) || !self.rope_paths[p].uniform_law
            {
                continue;
            }
            for span in 0..self.rope_paths[p].spans.len() {
                let id = self.rope_paths[p].spans[span];
                let n = self.ropes[id.0].cells.len();
                'pieces: for i in 0..n {
                    let rope = &self.ropes[id.0];
                    if rope.cells[i].rest_m >= 0.5 * rope.piece_rest_m {
                        continue;
                    }
                    let mut choices = [i.checked_sub(1), Some(i)]
                        .map(|j| j.and_then(|k| self.ordinary_pair(id, k)));
                    let score = |p: &Option<Pair>| p.as_ref().map_or(f64::INFINITY, |p| p.error);
                    if score(&choices[1]) < score(&choices[0]) {
                        choices.swap(0, 1);
                    }
                    for pair in choices.into_iter().flatten() {
                        if let Some(edited) = self.try_ordinary_pair(id, pair) {
                            *self = edited;
                            break 'pieces;
                        }
                    }
                }
            }
        }
    }
}
