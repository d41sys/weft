#![no_main]

use libfuzzer_sys::fuzz_target;
use weft_core::Icon;

fuzz_target!(|data: &[u8]| {
    if let Ok(svg) = std::str::from_utf8(data)
        && let Ok(icon) = Icon::from_svg("fuzz", svg)
    {
        let _ = icon.rasterize(32, 32);
    }
});
