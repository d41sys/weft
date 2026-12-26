//! Deterministic mutated-corpus smoke tests for all untrusted decoders in `weft-tsp`:
//! APC framing + chunk reassembly, TSP JSON/document ops, VT500/ANSI screen,
//! ShellViz JSON parsing, and JSONL replay tapes.

use serde_json::Value;
use weft_tsp::{
    AnsiScreen, ApcEvent, ApcParser, PlaybackState, ReplayTape, ShellVizPresentation, TspDocument,
    base64,
};

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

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

    fn mutate(&mut self, seed: &[u8]) -> Vec<u8> {
        let mut buf = seed.to_vec();
        let edits = 1 + self.next_usize(12);
        for _ in 0..edits {
            match self.next_usize(5) {
                0 if !buf.is_empty() => {
                    let i = self.next_usize(buf.len());
                    buf[i] = (self.next_u64() & 0xff) as u8;
                }
                1 => {
                    let i = self.next_usize(buf.len() + 1);
                    let specials: &[u8] = &[
                        0x00, 0x07, 0x18, 0x1a, 0x1b, 0x5b, 0x5c, 0x5d, 0x5f, 0x80, 0x9c, 0xc0,
                        0xe2, 0xf0, b';', b':', b'/', b'=', b'{', b'}', b'"',
                    ];
                    let b = specials[self.next_usize(specials.len())];
                    buf.insert(i, b);
                }
                2 if !buf.is_empty() => {
                    let i = self.next_usize(buf.len());
                    buf.remove(i);
                }
                3 if buf.len() > 2 => {
                    let a = self.next_usize(buf.len());
                    let b = self.next_usize(buf.len());
                    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
                    let slice = buf[lo..hi].to_vec();
                    let pos = self.next_usize(buf.len() + 1);
                    if buf.len() + slice.len() <= 16_384 {
                        buf.splice(pos..pos, slice);
                    }
                }
                _ if !buf.is_empty() => {
                    let new_len = self.next_usize(buf.len());
                    buf.truncate(new_len);
                }
                _ => {}
            }
        }
        buf
    }
}

#[test]
fn mutated_apc_and_document_corpus_never_panics() {
    let seeds: &[&[u8]] = &[
        b"\x1b_tsp;query;;{}\x1b\\",
        b"\x1b_tsp;open;s=main;{\"mode\":\"screen\"}\x1b\\",
        b"\x1b_tsp;frame;s=main;{\"seq\":1,\"ops\":[{\"op\":\"add\",\"id\":\"a\",\"kind\":\"text\",\"text\":\"hi\"},{\"op\":\"move\",\"id\":\"a\",\"parent\":\"a\"},{\"op\":\"settle\",\"seq\":1}]}\x1b\\",
        b"\x1b_tsp;frame;c=k/0/2,s=main;{\"ops\":[\x1b\\\x1b_tsp;frame;c=k/1/2;{\"op\":\"suspend\"}]}\x1b\\",
        b"\x1b_tsp;blob;sha256=e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855,mime=text/plain;SGVsbG8=\x07",
        b"\x1b_tsp;style;id=s1;.a{color:red}\x9c",
        b"\x1b_tsp;close;s=main;\x1b\\",
    ];

    let mut rng = Rng::new(0x5eed_cafe_1234_5678);
    for iter in 0..400 {
        let base = seeds[iter % seeds.len()];
        let mutated = rng.mutate(base);
        let step = 1 + rng.next_usize(17);

        // Whole slice
        let mut p1 = ApcParser::new();
        let mut d1 = TspDocument::new(80, 24);
        for ev in p1.feed(&mutated).into_iter().chain(p1.flush()) {
            if let ApcEvent::Message(m) = ev {
                let _ = d1.apply_message(&m);
            }
        }

        // Chunked slice
        let mut p2 = ApcParser::new();
        let mut d2 = TspDocument::new(80, 24);
        for chunk in mutated.chunks(step) {
            for ev in p2.feed(chunk) {
                if let ApcEvent::Message(m) = ev {
                    let _ = d2.apply_message(&m);
                }
            }
        }
        for ev in p2.flush() {
            if let ApcEvent::Message(m) = ev {
                let _ = d2.apply_message(&m);
            }
        }
    }
}

#[test]
fn mutated_ansi_screen_corpus_never_panics() {
    let seeds: &[&[u8]] = &[
        b"plain text\r\n\t\x08next",
        b"\x1b[1;31;48;2;10;20;30mcolor\x1b[38:2::255:0:128;4:3mcolon\x1b[0m",
        b"\x1b[99999999999999A\x1b[99999999999999;99999999999999H\x1b[999999X\x1b[999999P\x1b[999999@",
        b"\x1b[?1049halt\x1b[2J\x1b[?1049lmain",
        b"\x1b]8;;https://example.org\x1b\\link\x1b]8;;\x07\x1b]133;D;127\x07",
        "utf8 café ✓ 🚀 漢字".as_bytes(),
    ];

    let mut rng = Rng::new(0xdead_beef_9876_5432);
    for iter in 0..400 {
        let base = seeds[iter % seeds.len()];
        let mutated = rng.mutate(base);
        let cols = rng.next_usize(128);
        let rows = rng.next_usize(64);
        let step = 1 + rng.next_usize(11);

        let mut s1 = AnsiScreen::new(cols, rows);
        s1.feed_bytes(&mutated);
        let _ = s1.styled_lines();

        let mut s2 = AnsiScreen::new(cols, rows);
        for chunk in mutated.chunks(step) {
            s2.feed_bytes(chunk);
        }
        s2.resize(rows, cols);
        let _ = s2.all_styled_lines();
    }
}

#[test]
fn mutated_base64_shell_viz_and_replay_corpus_never_panics() {
    let mut rng = Rng::new(0x1337_c0de_abcd_ef01);

    // Base64 decoder smoke
    let b64_seeds: &[&[u8]] = &[b"SGVsbG8=", b"Zg==", b"Zm8=", b"====", b"Zg=a"];
    for i in 0..200 {
        let m = rng.mutate(b64_seeds[i % b64_seeds.len()]);
        let _ = base64::decode_bounded(&m, 1024);
    }

    // ShellViz & Playback smoke
    let sv_seed = br#"{"title":"t","mode":"pseudo","layers":{"color":true},"rows":[{"id":"r0","raw":"ls","state":"ok","started_ms":10,"completed_ms":50}]}"#;
    for _ in 0..200 {
        let m = rng.mutate(sv_seed);
        if let Ok(val) = serde_json::from_slice::<Value>(&m)
            && let Ok(pres) = ShellVizPresentation::from_json(&val)
        {
            let mut pb = PlaybackState::new(pres.total_duration_ms);
            pb.play();
            pb.advance(rng.next_u64() % 2_000);
            pb.step(&pres.rows, 1);
            pb.step(&pres.rows, -1);
            let _ = PlaybackState::trail_alpha(50, pb.position_ms);
        }
    }

    // ReplayTape JSONL smoke
    let tape_seed = b"{\"ts_ms\":1,\"dir\":\"in\",\"bytes_b64\":\"SGVsbG8=\"}\n{\"ts_ms\":2,\"dir\":\"out\",\"bytes_b64\":\"\"}\n";
    for _ in 0..200 {
        let m = rng.mutate(tape_seed);
        let _ = ReplayTape::from_jsonl_reader(m.as_slice());
    }
}
