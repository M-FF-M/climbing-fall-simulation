//! A background run owns its world. HTTP threads only read published progress,
//! request cancellation, or share immutable bytes after the capture is closed.
use crate::recording::Recording;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

pub struct Job {
    pub id: u64,
    cancel: AtomicBool,
    state: Mutex<State>,
}

struct State {
    run: Value,
    frames: u32,
    result: Option<Arc<[u8]>>,
    error: Option<String>,
}

impl State {
    fn phase(&self) -> &'static str {
        if self.error.is_some() {
            "error"
        } else if self.result.is_some() {
            "finished"
        } else {
            "running"
        }
    }
}

impl Job {
    pub fn status(&self) -> Value {
        let s = self.state.lock().unwrap();
        let mut reply = json!({"id":self.id,"state":s.phase(),"frameCount":s.frames,"run":s.run});
        if let Some(e) = &s.error {
            reply["error"] = json!(e);
        }
        reply
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn result(&self) -> Result<Arc<[u8]>, (u16, String)> {
        let s = self.state.lock().unwrap();
        if let Some(e) = &s.error {
            return Err((500, e.clone()));
        }
        s.result
            .clone()
            .ok_or_else(|| (409, "capture is still being recorded".into()))
    }

    fn execute(&self, recording: Recording) -> Result<(), String> {
        let capture = recording.finish(&self.cancel, |run, count| {
            // Publish terminal status together with the bytes below. A poll
            // which sees a finished job can immediately download its result.
            if run.running() {
                let mut s = self.state.lock().unwrap();
                s.run = run.status();
                s.frames = count;
            }
        })?;
        let status = capture.manifest["run"].clone();
        let frames = capture.frame_count();
        let mut bytes = Vec::new();
        capture.write(&mut bytes).map_err(|e| e.to_string())?;
        let result = Arc::from(bytes);
        let mut s = self.state.lock().unwrap();
        s.run = status;
        s.frames = frames;
        s.result = Some(result);
        Ok(())
    }
}

#[derive(Default)]
pub struct Jobs(Mutex<VecDeque<Arc<Job>>>);

impl Jobs {
    /// Run one solver at a time. Keep the four latest jobs by stable ID so a
    /// subsequent run can start while another tab downloads a previous result.
    pub fn start(&self, bytes: &[u8], stop_at: Option<f64>) -> Result<Arc<Job>, (u16, String)> {
        let mut jobs = self.0.lock().unwrap();
        if jobs
            .back()
            .is_some_and(|j| j.state.lock().unwrap().phase() == "running")
        {
            return Err((409, "a native run is already in progress".into()));
        }
        // Check admission before building the mesh and evaluating its release
        // forces. Two simultaneous starts must not initialize two worlds.
        let recording = catch_unwind(|| Recording::start(bytes, stop_at))
            .map_err(|_| (500, "could not initialize the native recording".to_owned()))?
            .map_err(|e| (400, e))?;
        let id = jobs.back().map_or(1, |j| j.id + 1);
        let job = Arc::new(Job {
            id,
            cancel: AtomicBool::new(false),
            state: Mutex::new(State {
                run: recording.status(),
                frames: 1,
                result: None,
                error: None,
            }),
        });
        let background = Arc::clone(&job);
        thread::Builder::new()
            .name("native fall".into())
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| background.execute(recording)));
                let result = result
                    .unwrap_or_else(|_| Err("native recording thread stopped unexpectedly".into()));
                if let Err(e) = result {
                    background.state.lock().unwrap().error = Some(e);
                }
            })
            .map_err(|e| (500, e.to_string()))?;
        if jobs.len() == 4 {
            jobs.pop_front();
        }
        jobs.push_back(Arc::clone(&job));
        Ok(job)
    }

    pub fn get(&self, id: u64) -> Option<Arc<Job>> {
        self.0.lock().unwrap().iter().find(|j| j.id == id).cloned()
    }
}
