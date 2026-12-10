//! Klavko for Windows: the native shell over `klavko-core`.
//!
//! The modules at the top level are plain logic and are tested on every OS.
//! Everything that calls Windows lives in [`win`] and builds only on Windows.
//! Plan and stages: `docs/windows-plan.md`.

pub mod clips;
pub mod config;
pub mod controller;
pub mod feedback;
pub mod hotkeys;
pub mod output;
pub mod resources;
pub mod scancodes;
pub mod settings_model;
pub mod tools;
pub mod ui;
pub mod updates;
pub mod vk;

#[cfg(windows)]
pub mod win;

/// Version of the app (from Cargo.toml).
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
