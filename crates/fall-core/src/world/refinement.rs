//! Temporary time resolution after splitting a loaded strand at a carabiner.
//! The mesh may be well resolved in space while its new sliding motion is
//! too fast for the nominal step. See `docs/physics/split-refinement.tex`.

use super::{GuideMesh, RopeId, StepError, World};

const BLOCK_S: f64 = 0.001;
const MAX_INTERVAL_S: f64 = 5e-6;

/// Identify a side by the span and its end. Guide indices can change when
/// a free tip clears an earlier eye, and piece indices change on a merge.
#[derive(Clone)]
pub(super) struct SplitWindow {
    pub(super) span: RopeId,
    at_start: bool,
    remaining_s: f64,
    new_child: bool,
}

impl SplitWindow {
    /// An outgoing strand starts at the eye. An incoming strand ends there.
    /// After clearance neither end of the former pair belongs to that eye.
    fn at_guide(&self, world: &World) -> bool {
        world.rope_paths.iter().any(|path| {
            path.mesh == GuideMesh::Adaptive
                && path
                    .spans
                    .windows(2)
                    .any(|pair| pair[usize::from(self.at_start)] == self.span)
        })
    }

    /// A small transverse displacement y gives a restoring force of order
    /// -T y/L. With piece mass m (kg), the local time scale is sqrt(m L/T).
    /// Bisection halves both m and the stretched chord L (m). At the same
    /// material pull T (N) that doubles the fraction resolved in one step.
    /// The 0.08 threshold is empirical. This estimate omits the other leg,
    /// the friction law and the extra axial damper at the eye.
    fn needs_refinement(&self, world: &World, h: f64) -> bool {
        let i = if self.at_start {
            0
        } else {
            world.ropes[self.span.0].cells.len() - 1
        };
        let Some(s) = world.segment_sample(self.span, i) else {
            // A seated tip can temporarily leave an empty tail.
            return false;
        };
        let length_m = s.rest_length_m * (1.0 + s.strain);
        s.tension_n > 0.0 && h * (s.tension_n / (s.mass_kg * length_m)).sqrt() >= 0.08
    }
}

impl World {
    /// Defer the load check until the nominal step has succeeded. Repeated
    /// bisections then inspect only the final child on each affected side.
    pub(super) fn note_split(&mut self, span: RopeId, at_start: bool) {
        if let Some(window) = self
            .split_windows
            .iter_mut()
            .find(|w| w.span == span && w.at_start == at_start)
        {
            window.new_child = true;
        } else {
            self.split_windows.push(SplitWindow {
                span,
                at_start,
                remaining_s: 0.0,
                new_child: true,
            });
        }
    }

    /// Charge only elapsed physical time, once per accepted positive step.
    /// Start or renew a block for the *next* step. A weaker split during a
    /// block does not shorten it. An inactive side needs another split to
    /// start again, even if its load subsequently rises.
    pub(super) fn finish_split_windows(&mut self, h: f64) {
        if self.split_windows.is_empty() {
            return;
        }
        let mut windows = std::mem::take(&mut self.split_windows);
        windows.retain_mut(|w| {
            w.remaining_s -= h;
            // Allow for rounding when exactly 1 ms comprises many small steps.
            let expired = w.remaining_s <= 32.0 * f64::EPSILON * BLOCK_S;
            if (w.new_child || !self.end_events.is_empty()) && !w.at_guide(self) {
                return false;
            }
            let renew = (w.new_child || expired) && w.needs_refinement(self, h);
            if renew {
                w.remaining_s = BLOCK_S;
            }
            w.new_child = false;
            !expired || renew
        });
        self.split_windows = windows;
    }

    /// All active eyes share one clock. Halve even a fine nominal step,
    /// but a coarse one may need more parts to get down to 5 microseconds.
    pub(super) fn split_subdivisions(&self, h: f64) -> Result<usize, StepError> {
        if self.split_windows.is_empty() {
            return Ok(1);
        }
        let parts = (h / MAX_INTERVAL_S).ceil().max(2.0);
        // Keep the same work bound as the short-piece stability checks.
        if parts > 4096.0 {
            return Err(StepError::UnresolvedRopeStability);
        }
        Ok(parts as usize)
    }
}
