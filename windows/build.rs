//! MSVC linker only: embeds `klavko.manifest`, and links a `.res` file with the
//! app icon (`klavko.ico`) and version info built by `src/resources.rs`.

#[path = "src/resources.rs"]
#[allow(dead_code)]
mod resources;

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=klavko.manifest");
    println!("cargo:rerun-if-changed=klavko.ico");
    println!("cargo:rerun-if-changed=src/resources.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os != "windows" || env != "msvc" {
        return;
    }
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo");
    let manifest = Path::new(&dir).join("klavko.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}",
        manifest.display()
    );

    let ico = std::fs::read(Path::new(&dir).join("klavko.ico")).expect("read klavko.ico");
    let version = std::env::var("CARGO_PKG_VERSION").expect("set by cargo");
    let res = resources::res(
        &ico,
        &resources::Version {
            version: &version,
            description: "Klavko",
            product: "Klavko",
            file_name: "klavko.exe",
        },
    )
    .expect("build klavko.res");
    let out = Path::new(&std::env::var("OUT_DIR").expect("set by cargo")).join("klavko.res");
    std::fs::write(&out, res).expect("write klavko.res");
    // link.exe takes .res files as inputs and runs cvtres on them itself.
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
