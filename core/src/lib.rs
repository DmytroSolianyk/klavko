//! Klavko core: platform-independent keyboard-layout logic.
//!
//! The OS shells (macOS, later Windows) feed key events in and execute the
//! commands this crate returns. Nothing in here talks to the OS.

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
