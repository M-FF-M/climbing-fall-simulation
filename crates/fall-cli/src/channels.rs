//! Observables shared with the historical native replay exporter.
use fall_core::world::{RopeId, World};
use std::collections::VecDeque;

/// The UI graphs the trailing mean of the smooth body-force magnitude.
/// During startup the first observation fills the part before release.
#[derive(Default)]
pub(crate) struct BodyHistory {
    window: VecDeque<f64>,
    sum: f64,
    pub(crate) average: f64,
    pub(crate) peak_average: f64,
    pub(crate) peak_speed: f64,
}

impl BodyHistory {
    pub(crate) fn at_release(speed: f64) -> Self {
        Self {
            peak_speed: speed,
            ..Self::default()
        }
    }

    pub(crate) fn observe(&mut self, force: f64, speed: f64, width: usize) {
        self.observe_force(force, width, true);
        self.peak_speed = self.peak_speed.max(speed);
    }

    /// A catch in the first step contributes its impulse only once. The
    /// interval before release carries zero bolt load, unlike the historical
    /// smooth body channels which extend their first sample backwards.
    pub(crate) fn observe_force(&mut self, force: f64, width: usize, extend_first: bool) {
        if self.window.len() == width {
            self.sum -= self.window.pop_front().unwrap();
        }
        self.window.push_back(force);
        self.sum += force;
        let initial = if extend_first { self.window[0] } else { 0.0 };
        self.average = (self.sum + (width - self.window.len()) as f64 * initial) / width as f64;
        if !extend_first {
            self.average = self.average.max(0.0);
        }
        self.peak_average = self.peak_average.max(self.average);
    }
}

/// Legacy rope graphs use the rest-length-weighted signed material force,
/// the force in each terminal piece and the change in total contour length.
/// Keep these view-specific averages and conventions out of the core recorder.
pub(crate) fn rope_values(world: &World, spans: &[RopeId], rest: f64) -> [f64; 5] {
    let mut extension = 0.0;
    let mut signed_mean = 0.0;
    let mut first = None;
    let mut last = 0.0;
    let mut elastic = 0.0;
    for &span in spans {
        let rope = world.rope(span).unwrap();
        for i in 0..rope.nodes().len() - 1 {
            if let Some(piece) = world.segment_sample(span, i) {
                let force = piece.axial_force_n;
                first.get_or_insert(force);
                last = force;
                extension += piece.strain * piece.rest_length_m;
                signed_mean += force * piece.rest_length_m;
                elastic += piece.stored_energy_j;
            }
        }
    }
    [
        extension,
        signed_mean / rest,
        first.unwrap_or(0.0),
        last,
        elastic,
    ]
}
