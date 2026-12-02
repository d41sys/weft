//! Names the kinds of target the sources branch on, so that a module says `mobile` or
//! `desktop_unix` and not a list of systems.
//!
//! - `mobile`: Android and iOS, which have no menu bar, tray, hot keys, second windows or
//!   file drag-out, and whose answers (`Unsupported`) the `mobile` module gives.
//! - `desktop_unix`: the Unix systems with a desktop session bus (Linux and the BSDs).

fn main() {
    println!("cargo::rustc-check-cfg=cfg(mobile)");
    println!("cargo::rustc-check-cfg=cfg(desktop_unix)");
    println!("cargo:rerun-if-changed=build.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let family = std::env::var("CARGO_CFG_TARGET_FAMILY").unwrap_or_default();
    let mobile = os == "android" || os == "ios";
    if mobile {
        println!("cargo:rustc-cfg=mobile");
    }
    if !mobile && os != "macos" && os != "windows" && !family.contains("wasm") {
        println!("cargo:rustc-cfg=desktop_unix");
    }
}
