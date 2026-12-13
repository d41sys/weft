#![no_main]

use libfuzzer_sys::fuzz_target;
use weft_tsp::{ApcEvent, ApcParser, TspDocument};

fn drive(data: &[u8], chunk_size: Option<usize>) {
    let mut parser = ApcParser::new();
    let mut doc = TspDocument::new(80, 24);

    match chunk_size {
        None => {
            for ev in parser.feed(data) {
                if let ApcEvent::Message(msg) = ev {
                    let _ = doc.apply_message(&msg);
                }
            }
        }
        Some(step) => {
            for chunk in data.chunks(step.max(1)) {
                for ev in parser.feed(chunk) {
                    if let ApcEvent::Message(msg) = ev {
                        let _ = doc.apply_message(&msg);
                    }
                }
            }
        }
    }

    for ev in parser.flush() {
        if let ApcEvent::Message(msg) = ev {
            let _ = doc.apply_message(&msg);
        }
    }
}

fuzz_target!(|data: &[u8]| {
    drive(data, None);
    if data.len() >= 2 {
        let step = (data[0] as usize % 64) + 1;
        drive(&data[1..], Some(step));
    }
});
