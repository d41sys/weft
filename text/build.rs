//! Names the systems whose own text engine (CoreText) the crate uses: `coretext` is macOS and iOS.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(coretext)");
    println!("cargo:rerun-if-changed=build.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "macos" || os == "ios" {
        println!("cargo:rustc-cfg=coretext");
    }
}
