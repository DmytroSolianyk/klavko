//! UniFFI bindings over `klavko-core` for the Swift (and later C#) shells.

uniffi::setup_scaffolding!();

/// Version of the Rust core, exposed to the shells.
#[uniffi::export]
pub fn core_version() -> String {
    klavko_core::version().to_string()
}
