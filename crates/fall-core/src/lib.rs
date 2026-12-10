//! Climbing fall physics shared by native and WebAssembly hosts.
//!
//! Length is in metres, mass in kilograms, time in seconds and force in newtons.
//! The host supplies the initial conditions and chooses when to advance time.

pub mod drop_rig;
pub mod motion;
pub mod power_law;
pub mod ratings;
pub mod sls;
pub mod spring;
pub mod vec3;
pub mod world;
