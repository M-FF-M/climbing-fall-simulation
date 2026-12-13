//! Advance the resolved world on its own step clock. Yielding to a host only
//! changes when it sees frames. It never advances or shortens a solver step.
use crate::{
    record,
    scenario::{Rig, Scenario},
};
use serde::Serialize;
use serde_json::{Value, json};

/// Bound both integration work and output when every step is a saved frame.
pub const MAX_STEPS: u32 = 256;
const MAX_FRAMES: usize = 8;

#[derive(Serialize)]
pub struct Frame {
    pub time: f64,
    pub bodies: Vec<Value>,
}

#[derive(Default, Serialize)]
pub struct Batch {
    pub frames: Vec<Frame>,
    pub events: Vec<Value>,
}

fn stride(seconds: f64, dt: f64, label: &str) -> Result<usize, String> {
    let n = seconds / dt;
    if seconds <= 0.0 || !n.is_finite() || n >= usize::MAX as f64 {
        return Err(format!("invalid {label}"));
    }
    // Both hosts sample after the nearest whole number of steps.
    Ok((n.round() as usize).max(1))
}

pub struct FallRun {
    scenario: Scenario,
    rig: Rig,
    recorder: record::Recorder,
    cadence: u64,
    width: usize,
    target: f64,
    whole_steps: u64,
    last_step: u64,
    step: u64,
    time: f64,
    outcome: &'static str,
    failure: Option<String>,
    /// Contains static geometry and the current attachment intervals. Events
    /// are delivered once in batches, so the worker need not buffer the run.
    pub scene: Value,
}

impl FallRun {
    pub fn start(scenario: Scenario, stop: Option<f64>) -> Result<(Self, Frame), String> {
        let run = &scenario.run;
        let dt = run.step_s;
        let duration = run.duration_s;
        if dt <= 0.0 || duration <= 0.0 || !duration.is_finite() || !dt.is_finite() {
            return Err("step and requested duration must be finite and positive".into());
        }
        let cadence = stride(run.capture_interval_s, dt, "capture interval")? as u64;
        let width = stride(run.force_average_s, dt, "force averaging window")?;
        let target = stop.unwrap_or(duration);
        if !target.is_finite() || !(0.0..=duration).contains(&target) {
            return Err("stop time must be between zero and the requested duration".into());
        }
        // Snap a ratio within roundoff of an integer to avoid an extra kick.
        let ratio = target / dt;
        if !ratio.is_finite() || ratio >= (1u64 << 53) as f64 {
            return Err("too many solver steps".into());
        }
        let aligned = (ratio - ratio.round()).abs() <= 4.0 * f64::EPSILON * ratio.max(1.0);
        let whole_steps = if aligned {
            ratio.round()
        } else {
            ratio.floor()
        } as u64;
        let last_step = whole_steps + u64::from(!aligned);
        let mut rig = scenario.build()?;
        if run.settle_s == 0.0 {
            rig.world
                .step(0.0, rig.gravity, |_| Ok(()))
                .map_err(|e| format!("release: {e:?}"))?;
        } else {
            let count = stride(run.settle_s, dt, "settling duration")?;
            // Release formation is synchronous. Bound it separately from
            // the interruptible fall, including for direct JSON requests.
            if count > 10_000_000 {
                return Err("settling exceeds ten million preparation steps".into());
            }
            let held: Vec<_> = rig.route.iter().map(|(_, at)| *at).collect();
            rig.world
                .settle_for_release(&held, count, dt, rig.gravity)
                .map_err(|e| format!("preparing the release: {e:?}"))?;
        }
        // No frame, peak, event or averaging window predates this point.
        let recorder = record::Recorder::new(&rig, scenario.rope.rest_length_m);
        let first = Frame {
            time: 0.0,
            bodies: recorder.frame(&rig, width as f64 * dt),
        };
        let scene = record::scene(&rig, &scenario, &first.bodies);
        let mut session = Self {
            scenario,
            rig,
            recorder,
            cadence,
            width,
            target,
            whole_steps,
            last_step,
            step: 0,
            time: 0.0,
            outcome: "running",
            failure: None,
            scene,
        };
        if last_step == 0 {
            session.finish();
        }
        Ok((session, first))
    }

    pub fn running(&self) -> bool {
        self.outcome == "running"
    }

    pub fn cancel(&mut self) {
        if self.running() {
            self.outcome = "stopped";
        }
    }

    fn finish(&mut self) {
        self.outcome = if self.target < self.scenario.run.duration_s {
            "stopped"
        } else {
            "completed"
        };
    }

    /// Return each newly captured frame and event exactly once. Native code
    /// can observe a console interrupt before each step. A worker yields to
    /// its message loop before the next batch can be requested.
    pub fn advance(&mut self, steps: u32, should_stop: impl Fn() -> bool) -> Result<Batch, String> {
        if !(1..=MAX_STEPS).contains(&steps) {
            return Err(format!("batch size must be 1 through {MAX_STEPS} steps"));
        }
        let mut batch = Batch::default();
        let dt = self.scenario.run.step_s;
        for _ in 0..steps {
            if !self.running() || batch.frames.len() == MAX_FRAMES {
                break;
            }
            if should_stop() {
                self.cancel();
                break;
            }
            let step = self.step + 1;
            let regular = step <= self.whole_steps;
            let end = if regular {
                step as f64 * dt
            } else {
                self.target
            };
            let interval = if regular { dt } else { end - self.time };
            if let Err(e) = self.rig.world.step(interval, self.rig.gravity, |_| Ok(())) {
                self.outcome = "failed";
                self.failure = Some(format!("solver step {step}: {e:?}"));
                break;
            }
            record::events(
                &self.rig,
                &self.scenario,
                self.time,
                end,
                &mut batch.events,
                self.scene["attachments"].as_array_mut().unwrap(),
            );
            self.step = step;
            self.time = end;
            if regular {
                self.recorder
                    .observe(&self.rig, self.scenario.rope.rest_length_m, self.width);
                if step % self.cadence == 0 {
                    batch.frames.push(Frame {
                        time: end,
                        bodies: self.recorder.frame(&self.rig, self.width as f64 * dt),
                    });
                }
            }
            if step == self.last_step {
                self.finish();
            }
        }
        // The core reports rope and constraint events separately. Offsets
        // lie within their accepted step, so ordered batches also concatenate
        // in time order. Stable sorting preserves ties.
        batch.events.sort_by(|a, b| {
            a["time"]
                .as_f64()
                .unwrap()
                .total_cmp(&b["time"].as_f64().unwrap())
        });
        Ok(batch)
    }

    pub fn status(&self) -> Value {
        let mut status = json!({"nominalFps":1.0/(self.cadence as f64*self.scenario.run.step_s),
            "requestedDuration_s":self.scenario.run.duration_s,"sourceTimeOrigin_s":0.0,
            "lastSolverTime_s":self.time,"outcome":self.outcome});
        if let Some(reason) = &self.failure {
            status["reason"] = json!(reason);
        }
        let run = &self.scenario.run;
        if run.settle_s > 0.0 {
            let count = (run.settle_s / run.step_s).round().max(1.0);
            status["settledBeforeRelease_s"] = json!(count * run.step_s);
        }
        status
    }
}
