//! What each page of the gallery costs: the time to build, lay out and paint it, and the frames
//! it asks for once it is at rest. A page at rest that asks for frames keeps the machine awake
//! for nothing that changes; the guard below holds every page to none but the ones that show
//! something that moves for ever.
//!
//! ```text
//! cargo test --release -p weft-kit --bin kit-gallery -- --ignored --nocapture perf_report
//! ```

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use weft::Runtime;

use crate::catalog::{ENTRIES, Entry};
use crate::{App, setup, view};

const STEP: f32 = 1.0 / 60.0;

/// The lines of the frame trace, kept to be read back.
#[derive(Clone, Default)]
struct Lines(Rc<RefCell<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Lines {
    fn take(&self) -> Vec<serde_json::Value> {
        let bytes = std::mem::take(&mut *self.0.borrow_mut());
        String::from_utf8_lossy(&bytes)
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }
}

fn page(entry: &'static Entry) -> Runtime<App> {
    let mut rt = Runtime::new(App::new(entry), view, (1100.0, 900.0), 1.0, false);
    setup(&mut rt, false);
    rt
}

/// Steps the page at 60 Hz until nothing but what moves for ever is moving, for at most three
/// seconds of its clock.
fn settle(rt: &mut Runtime<App>) {
    rt.frame();
    for _ in 0..180 {
        if !rt.is_settling() {
            break;
        }
        rt.advance(STEP);
        rt.frame();
    }
}

/// What the page does at rest in `seconds` of its clock, run as a window would: a frame at the
/// display's rate while something moves, else at the next timer or step, else none.
struct Idle {
    frames: u32,
    views: u64,
    layouts: u64,
    busy: Duration,
    /// Of the frames' own trace: view, layout and paint, in milliseconds.
    view_ms: f64,
    layout_ms: f64,
    paint_ms: f64,
    awake: Vec<String>,
}

fn idle(rt: &mut Runtime<App>, seconds: f32) -> Idle {
    let lines = Lines::default();
    rt.trace_frames(Some(Box::new(lines.clone())));
    let views = rt.stats().views_run;
    let (mut t, mut frames, mut busy) = (0.0, 0, Duration::ZERO);
    loop {
        let dt = if rt.is_animating() {
            rt.frame_delay().unwrap_or(STEP)
        } else {
            match rt.timer_delay() {
                Some(d) => d.max(0.001),
                None => break,
            }
        };
        if t + dt > seconds {
            break;
        }
        let at = Instant::now();
        rt.advance(dt);
        rt.frame();
        busy += at.elapsed();
        frames += 1;
        t += dt;
    }
    rt.trace_frames(None);
    let lines = lines.take();
    let sum = |f: &dyn Fn(&serde_json::Value) -> f64| lines.iter().map(f).sum::<f64>();
    let (view_ms, layout_ms, paint_ms) = (
        sum(&|l| ms(l, "view")),
        sum(&|l| layout_ms(l)),
        sum(&|l| ms(l, "paint")),
    );
    let layouts = sum(&|l| l["layouts"].as_f64().unwrap_or(0.0)) as u64;
    let mut awake: Vec<String> = lines
        .iter()
        .flat_map(|l| l["awake"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    awake.sort();
    awake.dedup();
    if rt.timer_delay().is_some() && frames > 0 {
        awake.push("timer".into());
    }
    Idle {
        frames,
        views: rt.stats().views_run - views,
        layouts,
        busy,
        view_ms,
        layout_ms,
        paint_ms,
        awake,
    }
}

fn ms(line: &serde_json::Value, phase: &str) -> f64 {
    line[phase].as_f64().unwrap_or(0.0)
}

/// The phases of a frame that place the nodes: the rows, the flex tree, the solve, reading it
/// back and settling scroll views.
fn layout_ms(line: &serde_json::Value) -> f64 {
    ["rows", "place", "solve", "collect", "settle"]
        .iter()
        .map(|p| ms(line, p))
        .sum()
}

/// The layers (`PushLayer`) the page's display list opens: each is an offscreen texture.
fn layers(rt: &mut Runtime<App>) -> usize {
    rt.frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, weft_gfx::Cmd::PushLayer(_)))
        .count()
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// The report: for each page, the median of five cold frames (view, layout and paint of the
/// whole page in a new runtime) and its phases, then what it does in ten seconds at rest.
#[test]
#[ignore = "a report, run in release by hand"]
fn perf_report() {
    // The fonts and the icons are loaded once for the process: not counted in any page.
    settle(&mut page(&ENTRIES[0]));
    let mut rows = Vec::new();
    for entry in ENTRIES.iter() {
        let mut cold = Vec::new();
        let mut phases = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..5 {
            let mut rt = page(entry);
            let lines = Lines::default();
            rt.trace_frames(Some(Box::new(lines.clone())));
            let at = Instant::now();
            rt.frame();
            cold.push(at.elapsed().as_secs_f64() * 1e3);
            rt.trace_frames(None);
            let l = &lines.take()[0];
            phases.0.push(ms(l, "view"));
            phases.1.push(layout_ms(l));
            phases.2.push(ms(l, "paint"));
        }
        let mut rt = page(entry);
        settle(&mut rt);
        let layers = layers(&mut rt);
        let rest = idle(&mut rt, 10.0);
        rows.push((
            entry.id,
            layers,
            median(cold),
            median(phases.0),
            median(phases.1),
            median(phases.2),
            rest,
        ));
    }
    rows.sort_by(|a, b| b.2.total_cmp(&a.2));
    println!("| page | frame ms | view | layout | paint | layers |");
    println!("|---|---:|---:|---:|---:|---:|");
    for r in rows.iter().take(25) {
        println!(
            "| {} | {:.2} | {:.2} | {:.2} | {:.2} | {} |",
            r.0, r.2, r.3, r.4, r.5, r.1
        );
    }
    let total: f64 = rows.iter().map(|r| r.2).sum();
    let layers: usize = rows.iter().map(|r| r.1).sum();
    println!(
        "all {} pages: {total:.1} ms of cold frames, {layers} layers",
        rows.len()
    );
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    println!(
        "most layers: {:?}",
        rows.iter().take(8).map(|r| (r.0, r.1)).collect::<Vec<_>>()
    );
    rows.sort_by(|a, b| b.6.frames.cmp(&a.6.frames));
    println!(
        "\n| page | idle frames /10 s | views | layouts | busy ms | view | layout | paint | awake |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---|");
    for r in rows.iter().filter(|r| r.6.frames > 0) {
        let i = &r.6;
        println!(
            "| {} | {} | {} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {} |",
            r.0,
            i.frames,
            i.views,
            i.layouts,
            i.busy.as_secs_f64() * 1e3,
            i.view_ms,
            i.layout_ms,
            i.paint_ms,
            i.awake.join(",")
        );
    }
    let frames: u32 = rows.iter().map(|r| r.6.frames).sum();
    let busy: f64 = rows.iter().map(|r| r.6.busy.as_secs_f64() * 1e3).sum();
    println!(
        "{} of {} pages ask for frames at rest: {frames} frames, {busy:.0} ms in 10 s each",
        rows.iter().filter(|r| r.6.frames > 0).count(),
        rows.len()
    );
}

/// The pages whose first screen shows something that moves for as long as it is shown: a
/// spinner, a loop of an effect, a pulse. Every other page goes to sleep once it is at rest.
const MOVING: &[&str] = &[
    "animated-beam",
    "animation",
    "contextual-save-bar",
    "flip-fx",
    "glitch-fx",
    "icon-button",
    "infinite-scroll",
    "logo-loader",
    "mascot-panel",
    "progress-bar",
    "progress-circle",
    "scene",
    "shader-backdrop",
    "shine-fx",
    "skeleton",
    "spinner",
    "status-indicator",
    "submit-button",
    "type-fx",
    "typing-indicator",
    "voice-visualizer",
    "working-indicator",
];

/// The gallery at rest asks for no frame: no page keeps the window drawing for what nobody can
/// see (a loop below the fold, a closed group's links), and no page but those of `MOVING`
/// for anything at all once its effects have played.
#[test]
fn every_page_at_rest_sleeps() {
    for id in MOVING {
        assert!(
            ENTRIES.iter().any(|e| e.id == *id),
            "{id} is not a page of the gallery"
        );
    }
    let mut awake = Vec::new();
    for entry in ENTRIES.iter().filter(|e| !MOVING.contains(&e.id)) {
        let mut rt = page(entry);
        settle(&mut rt);
        idle(&mut rt, 10.0);
        if rt.is_animating() || rt.timer_delay().is_some() {
            awake.push(entry.id);
        }
    }
    assert!(
        awake.is_empty(),
        "pages that still ask for frames after ten seconds at rest: {awake:?}"
    );
}
