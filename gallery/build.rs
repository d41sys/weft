//! On Windows (MSVC) the program carries its icon and its manifest as resources, so the
//! Explorer, the task bar and the title bar show the icon and the system draws the window with
//! per-monitor DPI and without the old compatibility scaling. The resource file is written
//! here, by hand, and handed to the linker: no tool of the Windows SDK and no crate is needed.
//! On every other system this does nothing of that. It also checks the catalogs of the words of
//! the pages (`locales/*.json`), and embeds them.

use std::path::PathBuf;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="dev.weft.gallery" version="1.0.0.0"/>
  <description>Weft Gallery</description>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_MANIFEST: u16 = 24;
const ENGLISH_US: u16 = 0x0409;
const MOVEABLE_PURE_DISCARDABLE: u16 = 0x1030;

/// One entry of a `.res` file: the header (32 bytes, type and name given by numbers) and the
/// data, each padded to a multiple of four bytes.
fn resource(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for number in [kind, id] {
        out.extend(0xFFFFu16.to_le_bytes());
        out.extend(number.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes()); // data version
    out.extend(MOVEABLE_PURE_DISCARDABLE.to_le_bytes());
    out.extend(ENGLISH_US.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // version
    out.extend(0u32.to_le_bytes()); // characteristics
    out.extend(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// The resources of an `.ico` file: each picture in it as an icon, and the group that lists
/// them (a group is what the system looks up by number).
fn icons(out: &mut Vec<u8>, ico: &[u8]) {
    let word = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let long = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]);
    let count = word(4);
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend(count.to_le_bytes());
    for n in 0..count as usize {
        let entry = 6 + 16 * n;
        let size = long(entry + 8) as usize;
        let offset = long(entry + 12) as usize;
        let id = n as u16 + 1;
        resource(out, RT_ICON, id, &ico[offset..offset + size]);
        // The directory entry of a group is the file's, with the offset of the data replaced
        // by the number of the icon resource.
        group.extend(&ico[entry..entry + 12]);
        group.extend(id.to_le_bytes());
    }
    resource(out, RT_GROUP_ICON, 1, &group);
}

fn main() {
    // The words of the gallery, one JSON file for each language: a key a language lacks, a name in
    // a `{..}` that is not the same, or a key nothing says stops the build.
    weft_catalog::build::check("locales", &["src"]);
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon/weft.ico");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if !(windows && msvc) {
        return;
    }
    let ico = std::fs::read("assets/icon/weft.ico").expect("the icon is in the repository");
    let mut res = Vec::new();
    // Every `.res` file begins with an empty resource, which says the file is of the new kind.
    res.extend(0u32.to_le_bytes());
    res.extend(32u32.to_le_bytes());
    res.extend([0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);
    res.extend([0u8; 16]);
    icons(&mut res, &ico);
    resource(&mut res, RT_MANIFEST, 1, MANIFEST.as_bytes());
    let path =
        PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("weft.res");
    std::fs::write(&path, res).expect("the resource file is written");
    println!("cargo:rustc-link-arg-bins={}", path.display());
}
