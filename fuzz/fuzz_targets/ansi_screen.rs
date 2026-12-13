#![no_main]

use libfuzzer_sys::fuzz_target;
use weft_tsp::AnsiScreen;

fuzz_target!(|data: &[u8]| {
    let mut whole = AnsiScreen::new(80, 24);
    whole.feed_bytes(data);
    let _ = whole.styled_lines();

    if data.len() >= 3 {
        let cols = data[0] as usize;
        let rows = data[1] as usize;
        let step = (data[2] as usize % 32) + 1;
        let mut chunked = AnsiScreen::new(cols, rows);
        for chunk in data[3..].chunks(step) {
            chunked.feed_bytes(chunk);
        }
        chunked.resize(rows, cols);
        let _ = chunked.all_styled_lines();
    }
});
