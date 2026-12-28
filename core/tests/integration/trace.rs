//! The frame-time trace: a line of JSON for each frame with the milliseconds of each phase, once
//! it is turned on, and nothing before.

use std::io::Write;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use weft_core::{Cx, El, Runtime, col, text};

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

// ---- Why a frame was drawn, and what keeps the loop awake ----

use weft_core::motion::Motion;
use weft_core::{Color, el};

struct Toggle(bool);

fn toggle_view(s: &Toggle, _: &Cx) -> El<Toggle> {
    col()
        .pad(8.0)
        .child(
            el().key("box")
                .size(40.0, if s.0 { 60.0 } else { 20.0 })
                .fill(Color::WHITE)
                .animate(Motion::ease(0.2))
                .on_press(|s: &mut Toggle| s.0 = !s.0),
        )
        .child(text("label").key("label"))
}

fn names(line: &Value, key: &str) -> Vec<String> {
    line[key]
        .as_array()
        .unwrap_or_else(|| panic!("{key} in {line}"))
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

fn traced(rt: &mut Runtime<Toggle>) -> Sink {
    rt.frame();
    let sink = Sink::default();
    rt.trace_frames(Some(Box::new(sink.clone())));
    sink
}

#[test]
fn each_line_says_why_the_frame_was_drawn() {
    let mut rt = Runtime::new(Toggle(false), toggle_view, (200.0, 100.0), 1.0, false);
    let sink = traced(&mut rt);

    // The first frame of the record, and a change of state.
    rt.update(|s, _| s.0 = !s.0);
    rt.frame();
    // Nothing happened.
    rt.frame();
    // A pointer that moved.
    rt.pointer_move(10.0, 10.0);
    rt.frame();
    rt.resize((220.0, 100.0), 1.0);
    rt.frame();
    rt.set_dark(true);
    rt.frame();
    rt.set_theme(weft_core::Theme::dark().with_accent(Color::rgba8(200, 0, 0, 255)));
    rt.frame();
    let lines = sink.lines();
    assert_eq!(names(&lines[0], "why"), ["start", "state"]);
    assert_eq!(names(&lines[1], "why"), Vec::<String>::new());
    assert_eq!(names(&lines[2], "why"), ["input"]);
    assert_eq!(names(&lines[3], "why"), ["resize"]);
    assert_eq!(names(&lines[4], "why"), ["settings"]);
    assert_eq!(names(&lines[5], "why"), ["tokens"]);
}

#[test]
fn a_press_is_input_and_state_and_the_motion_it_starts_keeps_the_loop_awake_until_it_ends() {
    let mut rt = Runtime::new(Toggle(false), toggle_view, (200.0, 100.0), 1.0, false);
    let sink = traced(&mut rt);
    assert!(rt.press_key("box"));
    rt.frame();
    let mut frames = 1;
    while rt.is_animating() {
        rt.advance(1.0 / 60.0);
        rt.frame();
        frames += 1;
        assert!(frames < 100, "the motion ends");
    }
    let lines = sink.lines();
    assert_eq!(lines.len(), frames);
    let first = &lines[0];
    assert_eq!(names(first, "why"), ["start", "state", "input"]);
    assert!(
        names(first, "awake").contains(&"motion".to_string()),
        "the box is on its way: {first}"
    );
    assert_eq!(names(&lines[1], "why"), ["motion"], "{}", lines[1]);
    let last = lines.last().unwrap();
    assert_eq!(names(last, "awake"), Vec::<String>::new(), "asleep: {last}");
    assert_eq!(last["moving"], false);
}

#[test]
fn a_blinking_caret_is_named_as_what_keeps_the_loop_awake() {
    use weft_core::text_field;
    struct Form(String);
    fn view(s: &Form, _: &Cx) -> El<Form> {
        col().child(
            text_field("name")
                .w(120.0)
                .value(&s.0)
                .on_change(|s: &mut Form, _, v| s.0 = v.to_string()),
        )
    }
    let mut rt = Runtime::new(Form(String::new()), view, (200.0, 100.0), 1.0, false);
    rt.frame();
    let sink = Sink::default();
    rt.trace_frames(Some(Box::new(sink.clone())));
    assert!(rt.focus("name"));
    rt.frame();
    rt.advance(1.0 / 60.0);
    rt.frame();
    let lines = sink.lines();
    assert!(
        names(lines.last().unwrap(), "awake").contains(&"blink".to_string()),
        "{lines:?}"
    );
    // Nothing moves but the caret: the loop sleeps between blinks, and the line says why it
    // does not sleep for ever.
    assert_eq!(lines.last().unwrap()["moving"], false);
}

// ---- What drawing took ----

use weft_gfx::GpuUse;
use weft_platform::{DrawReport, Scene};

#[test]
fn a_frame_of_a_window_is_written_with_what_the_draw_took() {
    let mut rt = Runtime::new(Toggle(false), toggle_view, (200.0, 100.0), 1.0, false);
    let sink = traced(&mut rt);
    // Headless: no window will say, the line is written at once and has no draw time.
    rt.frame();
    assert_eq!(sink.lines().len(), 1);
    assert!(sink.lines()[0]["draw_ms"].is_null());
    assert_eq!(sink.lines()[0].get("gpu_ms"), Some(&Value::Null));

    // A window asks for the frame, draws it, and tells.
    rt.update(|s, _| s.0 = true);
    Scene::frame(&mut rt);
    assert_eq!(sink.lines().len(), 1, "the line waits for the draw");
    Scene::drawn(
        &mut rt,
        DrawReport {
            ms: 2.5,
            wait_ms: 1.5,
            gpu: GpuUse::default(),
            gpu_timing: None,
            input_ms: Some(7.5),
        },
    );
    let lines = sink.lines();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1]["draw_ms"], 2.5);
    assert_eq!(lines[1]["wait_ms"], 1.5);
    assert_eq!(lines[1]["input_ms"], 7.5);
    assert_eq!(lines[1].get("gpu_ms"), Some(&Value::Null));
    assert_eq!(lines[1]["frame"], 2);

    // A frame the system took no draw of is written, without a time, with the next.
    rt.update(|s, _| s.0 = false);
    Scene::frame(&mut rt);
    rt.update(|s, _| s.0 = true);
    Scene::frame(&mut rt);
    let lines = sink.lines();
    assert_eq!(lines.len(), 3);
    assert!(lines[2]["draw_ms"].is_null() && lines[2]["input_ms"].is_null());
    // Turning the trace off writes what waits.
    rt.trace_frames(None);
    assert_eq!(sink.lines().len(), 4);
}

#[test]
fn a_delayed_gpu_timing_is_written_on_the_frame_that_was_measured() {
    let mut rt = Runtime::new(Toggle(false), toggle_view, (200.0, 100.0), 1.0, false);
    let sink = traced(&mut rt);
    let timing = weft_gfx::GpuTiming::default();
    Scene::frame(&mut rt);
    Scene::drawn(
        &mut rt,
        DrawReport {
            ms: 2.5,
            gpu_timing: Some(timing.clone()),
            ..DrawReport::default()
        },
    );
    Scene::frame(&mut rt);
    Scene::drawn(&mut rt, DrawReport::default());
    assert!(sink.lines().is_empty(), "the trace keeps frames in order");
    timing.set(Some(1.25)).unwrap();
    Scene::frame(&mut rt);
    Scene::drawn(&mut rt, DrawReport::default());
    let lines = sink.lines();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["frame"], 1);
    assert_eq!(lines[0]["draw_ms"], 2.5);
    assert_eq!(lines[0]["gpu_ms"], 1.25);
    assert_eq!(lines[1]["frame"], 2);
    assert_eq!(lines[1].get("gpu_ms"), Some(&Value::Null));
    assert_eq!(lines[2]["frame"], 3);
    assert_eq!(lines[2].get("gpu_ms"), Some(&Value::Null));

    // Closing a trace never waits for a timing that is still in flight.
    Scene::frame(&mut rt);
    Scene::drawn(
        &mut rt,
        DrawReport {
            gpu_timing: Some(weft_gfx::GpuTiming::default()),
            ..DrawReport::default()
        },
    );
    rt.trace_frames(None);
    assert_eq!(sink.lines()[3].get("gpu_ms"), Some(&Value::Null));
}

// ---- A budget ----

#[test]
fn a_frame_over_the_budget_is_kept_with_the_phase_that_took_the_time() {
    let mut rt = Runtime::new(Toggle(false), toggle_view, (200.0, 100.0), 1.0, false);
    // No budget: nothing is measured, nothing kept.
    rt.frame();
    assert_eq!(rt.take_over_budget(), None);

    rt.set_frame_budget(Some(10_000.0));
    rt.update(|s, _| s.0 = true);
    rt.frame();
    assert_eq!(
        rt.take_over_budget(),
        None,
        "a frame is well inside ten seconds"
    );

    // A millionth of a second is not enough for a view, a layout and a display list.
    rt.set_frame_budget(Some(0.000_001));
    rt.update(|s, _| s.0 = false);
    rt.frame();
    let over = rt.take_over_budget().expect("over the budget");
    assert_eq!(over.frame, 2);
    assert!(over.ms > over.budget_ms);
    assert!(
        [
            "view", "place", "solve", "collect", "paint", "settle", "targets"
        ]
        .contains(&over.phase),
        "{over:?}"
    );
    let said = over.to_string();
    assert!(
        said.contains("frame 2") && said.contains(over.phase),
        "{said}"
    );
    assert_eq!(rt.take_over_budget(), None, "asked once");

    // Taking the budget away stops it.
    rt.set_frame_budget(None);
    rt.update(|s, _| s.0 = true);
    rt.frame();
    assert_eq!(rt.take_over_budget(), None);
}

#[test]
fn a_budget_leaves_a_trace_that_is_on_and_a_trace_that_is_turned_off_leaves_the_budget() {
    let mut rt = Runtime::new(Toggle(false), toggle_view, (200.0, 100.0), 1.0, false);
    let sink = Sink::default();
    rt.trace_frames(Some(Box::new(sink.clone())));
    rt.set_frame_budget(Some(0.000_001));
    rt.frame();
    assert_eq!(sink.lines().len(), 1, "the budget does not stop the lines");
    assert!(rt.take_over_budget().is_some());
    rt.trace_frames(None);
    rt.update(|s, _| s.0 = true);
    rt.frame();
    assert_eq!(sink.lines().len(), 1, "no more lines");
    assert!(
        rt.take_over_budget().is_some(),
        "the budget watches with nothing written"
    );
}
