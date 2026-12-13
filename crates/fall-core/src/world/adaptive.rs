//! Resolve long straight pieces of a threaded rope before the next force kick.
//! Unloaded length tracks accumulating material. A separate chord bound keeps
//! spatial resolution when a shorter piece is stretched.

use super::{Attachment, RopeId, StepError, World};
use crate::vec3::Vec3;

const REST_LIMIT: f64 = 1.5;
const CHORD_LIMIT: f64 = 2.0;

pub(super) enum MeshState {
    Trial,
    Accepted,
}

/// Compare in units of initial unloaded spacing. Square the scaled chord
/// to avoid a square root on every piece and an overflow in spacing squared.
fn oversized(rest: f64, chord: Vec3, spacing: f64) -> bool {
    let scaled = chord / spacing;
    rest > 0.0 && (rest / spacing > REST_LIMIT || scaled.dot(scaled) > CHORD_LIMIT.powi(2))
}

impl World {
    /// In an ordinary step inspect the final constrained trial geometry before
    /// committing. At an end event the outer transaction already owns a copy.
    /// Inspect its live route after the tip has been seated or released.
    pub(super) fn split_candidates(&self, state: MeshState) -> Vec<(RopeId, usize)> {
        let mut pieces = Vec::new();
        let position = |at: Attachment| match state {
            MeshState::Trial => self.trial[at.body.slot].next.unwrap().position_m,
            MeshState::Accepted => self.attachment_state(at).unwrap().position_m,
        };
        for path in self
            .rope_paths
            .iter()
            .filter(|p| p.mesh != super::GuideMesh::Fixed)
        {
            for &id in &path.spans {
                let rope = &self.ropes[id.0];
                let cells = match state {
                    MeshState::Trial => &rope.trial_cells,
                    MeshState::Accepted => &rope.cells,
                };
                for (i, pair) in rope.nodes.windows(2).enumerate() {
                    if oversized(
                        cells[i].rest_m,
                        position(pair[1]) - position(pair[0]),
                        rope.piece_rest_m,
                    ) {
                        pieces.push((id, i));
                    }
                }
            }
        }
        pieces
    }

    /// Consume candidates from the largest index down within each span so
    /// insertion never invalidates a pending index. Bisect oversized children
    /// again when a single interval transports several nominal pieces.
    pub(super) fn split_oversized_pieces(
        &mut self,
        mut pieces: Vec<(RopeId, usize)>,
        h: f64,
        support_impulses: &mut Vec<(Attachment, Vec3)>,
    ) -> Result<(), StepError> {
        while let Some((id, i)) = pieces.pop() {
            let rope = &self.ropes[id.0];
            let ends = [rope.nodes[i], rope.nodes[i + 1]];
            let [a, b] = ends.map(|at| self.attachment_state(at).unwrap().position_m);
            let spacing = rope.piece_rest_m;
            let rest = rope.cells[i].rest_m;
            if !oversized(rest, b - a, spacing) {
                continue;
            }
            // A stretched but depleted source must survive until the next
            // pre-kick repair. Cutting it now would create two lighter nodes.
            if rest < 0.5 * spacing && self.defer_short_cut(id, i, rest, h) {
                continue;
            }
            // A corrupted or grossly under-resolved step should be retried
            // before allocating thousands of nodes for a single source piece.
            if oversized(rest / 1024.0, (b - a) / 1024.0, spacing) {
                return Err(StepError::ExcessiveRopeSubdivision { rope: id, piece: i });
            }
            let split = self.split_rope_piece(id, i, 0.5)?;
            // Only a terminal cut can change the mass touching an eye.
            // A single-piece span can touch two different carabiners.
            if i == 0 {
                self.note_split(id, true);
            }
            if i + 2 == self.ropes[id.0].cells.len() {
                self.note_split(id, false);
            }
            for (end, impulse) in ends.into_iter().zip(split.support_impulses_n_s) {
                if impulse != Vec3::ZERO {
                    support_impulses.push((end, impulse));
                }
            }
            pieces.extend([(id, i), (id, i + 1)]);
        }
        Ok(())
    }

    /// Add each zero-time mesh reaction exactly once to the enclosing step's
    /// impulse (N·s). The original external-step duration still sets its mean.
    pub(super) fn add_mesh_impulses(
        &mut self,
        impulses: Vec<(Attachment, Vec3)>,
    ) -> Result<(), StepError> {
        for (end, impulse) in impulses.into_iter().filter(|(_, j)| *j != Vec3::ZERO) {
            let slot = &mut self.slots[end.body.slot];
            let body = slot
                .body
                .as_mut()
                .filter(|_| slot.generation == end.body.generation)
                .ok_or(StepError::MissingAttachment(end))?;
            body.constraint_impulse_n_s = body.constraint_impulse_n_s + impulse;
            if !body.constraint_impulse_n_s.is_finite() {
                return Err(StepError::NonFiniteLoad);
            }
        }
        Ok(())
    }
}
