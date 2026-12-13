#![no_main]

use libfuzzer_sys::fuzz_target;
use weft_genui::{
    GenUiStream, ParserLimits, Pattern, StateStore, WireSession, evaluate, format_document,
    standard_library,
};

fuzz_target!(|data: &[u8]| {
    if data.is_empty() {
        return;
    }

    // 1. Streaming DSL fuzzing with chunk size derived from first input byte.
    let chunk_size = ((data[0] as usize) % 17) + 1;
    let payload = &data[1..];
    let mut stream = GenUiStream::new();
    for chunk in payload.chunks(chunk_size) {
        stream.push_bytes(chunk);
    }
    let doc = stream.finish().clone();
    let lib = standard_library();
    let mut store = StateStore::new();
    let _tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    let _formatted = format_document(&doc);

    // 2. Bounded Thompson NFA pattern fuzzing.
    if let Ok(text) = std::str::from_utf8(payload) {
        let split = text.floor_char_boundary(text.len().min(64));
        if let Ok(pat) = Pattern::compile(&text[..split]) {
            let _ = pat.try_is_match(&text[split..]);
        }

        // 3. Neutral JSON surface wire session fuzzing.
        let mut wire = WireSession::new();
        for line in text.lines().take(32) {
            let _ = wire.push_line(line);
        }
        for sid in wire.surface_ids() {
            let _ = wire.materialize(sid);
        }
    }
});
