//! Klavko core: platform-independent keyboard-layout logic.
//!
//! The OS shells (macOS, later Windows) feed key events in and execute the
//! commands this crate returns. Nothing in here talks to the OS.

pub mod case;
pub mod convert;
pub mod detect;
pub mod engine;
pub mod keys;
pub mod layout;
pub mod translit;
pub mod updates;

pub use case::{
    change_case, cycle_case, fix_inverted_caps, fix_two_initial_caps, next_case, CaseMode,
};
pub use convert::{convert, detect_source, toggle};
pub use detect::{LangModel, Sensitivity, Suggestion};
pub use engine::{Action, ActionKind, Engine, Input, Settings};
pub use keys::{Key, Stroke};
pub use layout::{Lang, Layout};
pub use translit::{auto_transliterate, latin_to_uk, ru_to_latin, uk_to_latin};

/// Version of the core library (from Cargo.toml).
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::version().is_empty());
    }
}
