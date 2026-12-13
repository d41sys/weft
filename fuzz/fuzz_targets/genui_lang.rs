#![no_main]

use libfuzzer_sys::fuzz_target;
use weft_genui::{
    FieldRules, GenUiStream, ParserLimits, Pattern, StateStore, ValidationRule, Value, WireSession,
    evaluate, format_document, is_valid_email, is_valid_http_url, safe_open_url, standard_library,
    validate_field,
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

    // 2. Bounded Thompson NFA pattern, form validators, URL sanitizer, and wire session fuzzing.
    if let Ok(text) = std::str::from_utf8(payload) {
        let _ = is_valid_http_url(text);
        let _ = is_valid_email(text);
        let _ = safe_open_url(text);

        let split = text.floor_char_boundary(text.len().min(64));
        let pat_str = &text[..split];
        let sample = &text[split..];
        if let Ok(pat) = Pattern::compile(pat_str) {
            let _ = pat.try_is_match(sample);
        }

        let mut rules = FieldRules::new();
        rules.push(ValidationRule::Required);
        rules.push(ValidationRule::Email);
        rules.push(ValidationRule::Url);
        rules.push(ValidationRule::Pattern(pat_str.to_string()));
        let _ = validate_field("f", &Value::String(sample.to_string()), &rules);

        let mut wire = WireSession::new();
        for line in text.lines().take(32) {
            let _ = wire.push_line(line);
        }
        for sid in wire.surface_ids() {
            let _ = wire.materialize(sid);
        }
    }
});
