//! Shared host for resolved 3D scenarios. The native file writer and browser
//! worker consume the same release frame, accepted solver steps and events.
mod channels;
mod record;
mod run;
mod scenario;

pub use run::{Batch, FallRun, Frame, MAX_STEPS};
pub use scenario::Scenario;

#[cfg(target_arch = "wasm32")]
mod worker;
