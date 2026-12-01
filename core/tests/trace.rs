//! The frame-time trace: a line of JSON for each frame with the milliseconds of each phase, once
//! it is turned on, and nothing before.

use std::io::Write;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use weft::{Cx, El, Runtime, col, text};

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sink {
    fn lines(&self) -> Vec<Value> {
        let bytes = self.0.lock().unwrap().clone();
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).expect("a line of JSON"))
            .collect()
    }
}

fn view(s: &u32, _: &Cx) -> El<u32> {
    col().pad(8.0).child(text(format!("{s} presses")).key("t"))
}

#[test]
fn a_line_a_frame_with_the_phases_once_it_is_on_and_none_before_or_after() {
    let mut rt = Runtime::new(0u32, view, (200.0, 100.0), 1.0, false);
    rt.frame();
    let sink = Sink::default();
    rt.trace_frames(Some(Box::new(sink.clone())));
    rt.update(|s, _| *s += 1);
    rt.frame();
    rt.frame();
    rt.advance(1.0 / 60.0);
    rt.frame();
    let lines = sink.lines();
    assert_eq!(lines.len(), 3, "a line for each frame: {lines:?}");
    let first = &lines[0];
    assert_eq!(first["frame"], 1);
    assert_eq!(first["views"], 1);
    assert_eq!(first["layouts"], 1);
    assert_eq!(first["texts_shaped"], 1);
    let ms = |l: &Value, k: &str| l[k].as_f64().unwrap_or_else(|| panic!("{k} in {l}"));
    let phases = [
        "advance", "view", "rows", "place", "solve", "collect", "settle", "targets", "paint",
    ];
    let sum: f64 = phases.iter().map(|k| ms(first, k)).sum();
    assert!(ms(first, "view") > 0.0 && ms(first, "solve") > 0.0 && ms(first, "paint") > 0.0);
    assert!(
        (ms(first, "total_ms") - sum).abs() < 0.01,
        "the total is the phases: {first}"
    );
    // A frame with nothing new does no work and says so.
    assert_eq!(lines[1]["views"], 0);
    assert_eq!(lines[1]["layouts"], 0);
    assert_eq!(lines[1]["texts_shaped"], 0);
    assert_eq!(lines[1]["moving"], false);
    rt.trace_frames(None);
    rt.update(|s, _| *s += 1);
    rt.frame();
    assert_eq!(sink.lines().len(), 3, "off again");
}
