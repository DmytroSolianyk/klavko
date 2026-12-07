//! `klavko.exe`. Stage 9.1: only the command-line checks; the app itself comes in 9.2.

use std::process::ExitCode;

fn main() -> ExitCode {
    let arg = std::env::args().nth(1).unwrap_or_default();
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
        "--diagnose" => klavko_windows::win::self_test::diagnose(),
        _ => {
            eprintln!("Usage: klavko --version | --self-test | --diagnose");
            if cfg!(not(windows)) {
                eprintln!("This program runs on Windows only; on this OS only --version works.");
            }
            ExitCode::FAILURE
        }
    }
}
