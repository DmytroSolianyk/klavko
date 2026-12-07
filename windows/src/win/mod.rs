//! Everything that calls Windows. Built only on Windows.

pub mod layouts;
pub mod self_test;

/// A NUL-terminated UTF-16 string for Windows APIs.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
