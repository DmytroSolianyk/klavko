//! `klavko.exe`: the tray app, or a command-line check with an argument.

// Release builds are GUI apps (no console window); see `attach_console`.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    // Installer hooks (install, update, uninstall) exit here; otherwise a
    // downloaded update waiting to be applied is applied first.
    #[cfg(all(windows, feature = "updater"))]
    klavko_windows::win::updates::installer_hooks();
    let arg = std::env::args().nth(1).unwrap_or_default();
    #[cfg(windows)]
    if arg.is_empty() {
        return klavko_windows::win::app::run();
    }
    #[cfg(windows)]
    klavko_windows::win::attach_console();
    match arg.as_str() {
        "--version" => {
            println!(
                "Klavko for Windows {}, core {}",
                klavko_windows::version(),
                klavko_core::version()
            );
            ExitCode::SUCCESS
        }
        #[cfg(windows)]
        "--self-test" => klavko_windows::win::self_test::run(),
        #[cfg(windows)]
        "--e2e" => klavko_windows::win::e2e::run(),
        #[cfg(windows)]
        "--diagnose" => klavko_windows::win::self_test::diagnose(),
        _ => {
            eprintln!(
                "Usage: klavko (no arguments: run) | --version | --self-test | --e2e | --diagnose"
            );
            if cfg!(not(windows)) {
                eprintln!("This program runs on Windows only; on this OS only --version works.");
            }
            ExitCode::FAILURE
        }
    }
}
