//! What a runtime holds, by owner, and the record of it in the trace document. This test program
//! has the counting allocator installed, as an app that wants the heap in its trace does.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use weft_core::{Cx, El, Picture, RgbaImage, Runtime, col, heap_use, image, text};
use weft_gfx::{GpuUse, encode_png};
use weft_platform::{DrawReport, Scene};

#[global_allocator]
static ALLOC: weft_core::CountingAlloc = weft_core::CountingAlloc;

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

struct App {
    lines: usize,
    picture: Option<Picture>,
    /// The side of the square the picture is drawn in.
    side: f32,
}

fn view(s: &App, _: &Cx) -> El<App> {
    let mut c = col().gap(4.0);
    for i in 0..s.lines {
        c = c.child(text(format!("a line of text, number {i}")).key(format!("l{i}")));
    }
    if let Some(p) = &s.picture {
        c = c.child(image::<App>(p).size(s.side, s.side));
    }
    c
}

fn runtime(lines: usize) -> Runtime<App> {
    Runtime::new(
        App {
            lines,
            picture: None,
            side: 64.0,
        },
        view,
        (400.0, 600.0),
        1.0,
        false,
    )
}

fn png(w: u32, h: u32) -> Vec<u8> {
    encode_png(&RgbaImage {
        width: w,
        height: h,
        data: vec![200; (w * h * 4) as usize],
        space: Default::default(),
    })
}

#[test]
fn text_is_counted_by_the_layouts_the_elements_keep() {
    let mut rt = runtime(2);
    rt.frame();
    let few = rt.memory();
    assert_eq!(few.text_layouts, 2);
    assert!(few.text_bytes > 0);
    rt.update(|s, _| s.lines = 20);
    rt.frame();
    let many = rt.memory();
    assert_eq!(many.text_layouts, 20);
    assert!(
        many.text_bytes > few.text_bytes * 5,
        "{few:?} then {many:?}"
    );
    assert_eq!(many.elements, rt.stats().elements_alive);
}

#[test]
fn pictures_are_counted_by_the_pixels_kept_at_the_size_they_are_drawn() {
    let mut rt = runtime(0);
    rt.frame();
    assert_eq!((rt.memory().pictures, rt.memory().picture_bytes), (0, 0));
    rt.update(|s, _| {
        s.picture = Some(Picture::from_bytes(png(128, 64)));
        s.side = 24.0;
    });
    rt.frame();
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    rt.frame();
    let small = rt.memory();
    assert_eq!(small.pictures, 1);
    assert!(small.picture_bytes > 0, "{small:?}");
    // Drawn larger, the picture is decoded larger, up to the pixels it has.
    rt.update(|s, _| s.side = 128.0);
    rt.frame();
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    rt.frame();
    let big = rt.memory();
    assert_eq!(big.pictures, 1);
    assert!(
        big.picture_bytes > small.picture_bytes && big.picture_bytes <= 128 * 64 * 4 * 2,
        "{small:?} then {big:?}"
    );
}

#[test]
fn the_gpu_is_known_after_a_window_drew_and_not_before() {
    let mut rt = runtime(1);
    rt.frame();
    let m = rt.memory();
    assert_eq!(m.gpu, None);
    let json = m.to_json();
    assert!(json["atlas"].is_null() && json["layers"].is_null() && json["buffers"].is_null());

    let gpu = GpuUse {
        pool_textures: 2,
        pool_bytes: 4096,
        atlas_pages: 1,
        atlas_bytes: 1 << 20,
        image_textures: 1,
        image_bytes: 512,
        buffer_bytes: 8192,
    };
    Scene::frame(&mut rt);
    Scene::drawn(
        &mut rt,
        DrawReport {
            ms: 1.0,
            gpu,
            ..DrawReport::default()
        },
    );
    let json = rt.memory().to_json();
    assert_eq!(
        json["atlas"],
        serde_json::json!({ "pages": 1, "bytes": 1 << 20 })
    );
    assert_eq!(
        json["layers"],
        serde_json::json!({ "textures": 2, "bytes": 4096 })
    );
    assert_eq!(json["buffers"], serde_json::json!({ "bytes": 8192 }));
    assert_eq!(json["pictures"]["gpu_bytes"], 512);
}

#[test]
fn the_counting_allocator_reports_the_heap_by_the_process() {
    let before = heap_use().expect("installed in this program");
    let held = vec![7u8; 32 << 20];
    let rt = runtime(1);
    let m = rt.memory();
    let heap = m.heap.expect("the heap is in the report");
    assert!(heap.live >= before.live.min(32 << 20), "{heap:?}");
    assert!(heap.peak >= 32 << 20);
    assert_eq!(m.to_json()["heap"]["peak"], heap.peak);
    drop(held);
}

#[test]
fn a_trace_document_has_the_frames_and_then_the_memory_by_owner() {
    let mut rt = runtime(3);
    let sink = Sink::default();
    rt.trace_document(Box::new(sink.clone()));
    rt.frame();
    rt.update(|s, _| s.lines = 5);
    rt.frame();
    let alive = rt.stats().elements_alive;
    rt.finish_trace();
    // The end is written once, and nothing after it.
    rt.finish_trace();
    rt.update(|s, _| s.lines = 6);
    rt.frame();

    let text = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
    let doc: Value = serde_json::from_str(&text).expect("one JSON document");
    let frames = doc["frames"].as_array().unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(doc["frames_total"], 2);
    assert_eq!(frames[0]["frame"], 1);
    assert_eq!(frames[1]["texts_shaped"], 2);
    let mem = &doc["memory"];
    assert_eq!(mem["text"]["layouts"], 5);
    assert!(mem["text"]["bytes"].as_u64().unwrap() > 0);
    assert_eq!(mem["elements"], alive);
    assert!(
        mem["heap"]["live"].as_u64().unwrap() > 0,
        "the heap is in the same file: {mem}"
    );
    assert!(mem["atlas"].is_null(), "no window drew");
}

#[test]
fn a_document_that_was_never_closed_is_closed_when_the_trace_is_replaced() {
    let mut rt = runtime(1);
    let sink = Sink::default();
    rt.trace_document(Box::new(sink.clone()));
    rt.frame();
    rt.trace_frames(None);
    let text = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
    let doc: Value = serde_json::from_str(&text).expect("closed, so JSON");
    assert_eq!(doc["frames"].as_array().unwrap().len(), 1);
    assert!(doc["memory"].is_null(), "no memory was asked for");
}
