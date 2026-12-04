#![no_main]

use libfuzzer_sys::fuzz_target;
use weft_md::Markdown;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let mut md: Markdown<()> = Markdown::new();
        let mid = text.floor_char_boundary(text.len() / 2);
        md.push_str(&text[..mid]);
        md.push_str(&text[mid..]);
        let _ = weft_md::to_html(text);
    }
});
