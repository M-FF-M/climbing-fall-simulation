//! Both native entry points record the same release, solver batches and final
//! scene. Only the destination and the source of a stop request differ.
use crate::capture::Capture;
use fall_runner::{FallRun, MAX_STEPS, Scenario};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Recording {
    run: FallRun,
    capture: Capture,
}

impl Recording {
    pub fn start(bytes: &[u8], stop_at: Option<f64>) -> Result<Self, String> {
        let input: Value =
            serde_json::from_slice(bytes).map_err(|e| format!("invalid JSON: {e}"))?;
        let scenario: Scenario =
            serde_json::from_value(input.clone()).map_err(|e| format!("invalid scenario: {e}"))?;
        let feature = format!("fall-scenario-v{}", scenario.version);
        let (run, release) = FallRun::start(scenario, stop_at)?;
        let mut capture = Capture::new(&release.bodies, run.scene.clone(), input, &feature)?;
        capture.push(release.time, &release.bodies)?;
        Ok(Self { run, capture })
    }

    pub fn status(&self) -> Value {
        self.run.status()
    }

    pub fn finish(
        mut self,
        cancel: &AtomicBool,
        mut progress: impl FnMut(&FallRun, u32),
    ) -> Result<Capture, String> {
        let mut events = Vec::new();
        while self.run.running() {
            let batch = self
                .run
                .advance(MAX_STEPS, || cancel.load(Ordering::Relaxed))?;
            for frame in batch.frames {
                self.capture.push(frame.time, &frame.bodies)?;
            }
            events.extend(batch.events);
            progress(&self.run, self.capture.frame_count());
        }
        self.capture.manifest["run"] = self.run.status();
        self.run.scene["events"] = Value::Array(events);
        self.capture.manifest["scene"] = self.run.scene;
        Ok(self.capture)
    }
}
