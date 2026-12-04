#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = weft_platform::html_to_text(text);
        let _ = weft_platform::rtf_to_text(text);
    }
});
