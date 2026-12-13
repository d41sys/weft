//! Mutated-corpus fuzz smoke tests covering streaming DSL chunks, NFA patterns, and wire JSON.

use weft_genui::{
    GenUiStream, ParserLimits, Pattern, StateStore, WireSession, evaluate, format_document,
    standard_library,
};

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }
}

fn mutate(seed: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut out = seed.to_vec();
    let ops = 1 + rng.next_usize(6);
    for _ in 0..ops {
        let op = rng.next_usize(4);
        match op {
            0 if !out.is_empty() => {
                let idx = rng.next_usize(out.len());
                out[idx] = (rng.next_u64() & 0xFF) as u8;
            }
            1 if !out.is_empty() => {
                let idx = rng.next_usize(out.len());
                out.remove(idx);
            }
            2 => {
                let idx = rng.next_usize(out.len() + 1);
                let special = b"\"'\\uD83D{}[](),:?$@#\n\r\0\xFF";
                let byte = special[rng.next_usize(special.len())];
                out.insert(idx, byte);
            }
            _ if out.len() > 2 => {
                let a = rng.next_usize(out.len());
                let b = rng.next_usize(out.len());
                out.swap(a, b);
            }
            _ => {}
        }
    }
    out
}

#[test]
fn mutated_dsl_stream_never_panics() {
    let seeds: &[&[u8]] = &[
        include_bytes!("fixtures/01_basic_card.genui"),
        include_bytes!("fixtures/03_streaming_prefix_monotonicity.genui"),
        include_bytes!("fixtures/04_partial_string_escapes.genui"),
        include_bytes!("fixtures/09_collection_pipeline.genui"),
        include_bytes!("fixtures/11_action_pipeline_and_safe_url.genui"),
        include_bytes!("fixtures/12_multiline_ternary.genui"),
        include_bytes!("fixtures/14_adversarial_diamond_dag.genui"),
    ];

    let lib = standard_library();
    let mut rng = Rng(0x5EED_CAFE_1234_5678);

    for _ in 0..250 {
        let seed = seeds[rng.next_usize(seeds.len())];
        let payload = mutate(seed, &mut rng);

        let mut stream = GenUiStream::new();
        let mut cursor = 0usize;
        while cursor < payload.len() {
            let step = 1 + rng.next_usize(13);
            let end = (cursor + step).min(payload.len());
            stream.push_bytes(&payload[cursor..end]);
            cursor = end;
        }
        let doc = stream.finish().clone();
        let mut store = StateStore::new();
        let _tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());
        let _formatted = format_document(&doc);
    }
}

#[test]
fn mutated_wire_json_and_nfa_never_panic() {
    let wire_seeds: &[&[u8]] = &[
        br#"{"createSurface":{"surfaceId":"s1","catalogId":"std"}}"#,
        br#"{"updateComponents":{"surfaceId":"s1","components":[{"id":"r","kind":"Card","children":["t"]},{"id":"t","kind":"Text","props":{"content":{"path":"/a/b"}}}]}}"#,
        br#"{"updateDataModel":{"surfaceId":"s1","path":"/a/b","value":"hello"}}"#,
        br#"{"beginRendering":{"surfaceId":"s1","root":"r"}}"#,
        br#"{"deleteSurface":{"surfaceId":"s1"}}"#,
    ];

    let pattern_seeds: &[&[u8]] = &[
        b"^[A-Z]{2}-[0-9]+$",
        b"(a+)+b",
        b"(a*)*b",
        b"(|)*$",
        b"[^a-z\\d_]+(?:foo|bar){1,3}",
    ];

    let mut rng = Rng(0xDEAD_BEEF_9001_CAFE);

    for _ in 0..250 {
        let mut session = WireSession::new();
        for _ in 0..4 {
            let seed = wire_seeds[rng.next_usize(wire_seeds.len())];
            let mutated = mutate(seed, &mut rng);
            let line = String::from_utf8_lossy(&mutated);
            let _ = session.push_line(&line);
        }
        let _ = session.materialize("s1");

        let pseed = pattern_seeds[rng.next_usize(pattern_seeds.len())];
        let pmut = mutate(pseed, &mut rng);
        let pstr = String::from_utf8_lossy(&pmut);
        if let Ok(pat) = Pattern::compile(&pstr) {
            let _ = pat.try_is_match("aaaaaab123-AB");
        }
    }
}
