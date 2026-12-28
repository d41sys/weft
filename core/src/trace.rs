//! The record of frames: for each frame a line of JSON with how long each phase of the frame
//! took in milliseconds, what the runtime did in it (views run, layouts made, texts shaped, rows
//! built), why it was drawn, what still asks for the next one, and, in a window, how long the
//! draw took. It is off until a sink is given (`Runtime::trace_frames`, `Runtime::trace_document`
//! or the environment variable `WEFT_FRAME_TRACE`, which debug builds read); while it is off a
//! phase costs one test of an `Option`.
//!
//! A frame is what ends at a call of `Runtime::frame`; the time that input and `advance` spent
//! since the last one counts in it.
//!
//! A frame budget (`Runtime::set_frame_budget`) turns the timing on with no sink and remembers
//! the first frame that took longer, for a script to fail on.

use std::collections::VecDeque;
use std::fmt;
use std::io::Write;
use std::time::{Duration, Instant};

use serde_json::Value;
use weft_platform::DrawReport;

use crate::shaping::Stats;

/// The environment variable that turns the trace on: `1`, `stderr` or `-` write it to stderr,
/// anything else is the path of a file the lines are appended to.
pub(crate) const ENV: &str = "WEFT_FRAME_TRACE";

/// The parts of a frame that are timed.
#[derive(Clone, Copy)]
pub(crate) enum Phase {
    /// `advance`: the clock moves, motions step, bars fade.
    Advance,
    /// The app's view runs, and its elements are matched to the kept nodes.
    View,
    /// The rows of long lists are built and matched.
    Rows,
    /// The flex tree is brought in line with the nodes.
    Place,
    /// Taffy places the boxes, and the text that is measured is shaped.
    Solve,
    /// What taffy placed is read back to the nodes, and the text is shaped to its width.
    Collect,
    /// Scroll views, lists and requests are settled against the layout.
    Settle,
    /// Motions are pointed at what the nodes now ask for.
    Targets,
    /// The display list is made.
    Paint,
}

const PHASES: [(&str, Phase); 9] = [
    ("advance", Phase::Advance),
    ("view", Phase::View),
    ("rows", Phase::Rows),
    ("place", Phase::Place),
    ("solve", Phase::Solve),
    ("collect", Phase::Collect),
    ("settle", Phase::Settle),
    ("targets", Phase::Targets),
    ("paint", Phase::Paint),
];

/// Why a frame was drawn: what happened since the one before.
#[derive(Clone, Copy)]
pub(crate) enum Why {
    /// The first frame of the record.
    Start = 1,
    /// A handler, an update or something sent through a `Proxy` changed the state.
    State = 1 << 1,
    /// Pointer, keys, text, wheel, files or the input method.
    Input = 1 << 2,
    /// The clock moved something: a motion, a blink, a picture that plays.
    Motion = 1 << 3,
    /// The window's size or scale changed.
    Resize = 1 << 4,
    /// The system's settings, appearance or reduced motion changed.
    Settings = 1 << 5,
    /// The theme or the values being tuned changed.
    Tokens = 1 << 6,
    /// A picture was decoded.
    Pictures = 1 << 7,
    /// A file panel answered, the system sent the app an event.
    Events = 1 << 8,
}

const WHY: [(&str, Why); 9] = [
    ("start", Why::Start),
    ("state", Why::State),
    ("input", Why::Input),
    ("motion", Why::Motion),
    ("resize", Why::Resize),
    ("settings", Why::Settings),
    ("tokens", Why::Tokens),
    ("pictures", Why::Pictures),
    ("events", Why::Events),
];

/// What is still asking for a frame when this one ends: why the loop does not go to sleep.
#[derive(Clone, Copy)]
pub(crate) enum Awake {
    /// A motion is on its way to its target.
    Motion = 1,
    /// Something is to be placed, laid out or settled again.
    Placing = 1 << 1,
    /// The caret of a field blinks.
    Blink = 1 << 2,
    /// A drag selects while the pointer is held outside a scroll view.
    Autoscroll = 1 << 3,
    /// A scroll glides.
    Glide = 1 << 4,
    /// A picture plays.
    Pictures = 1 << 5,
    /// Something sent from another thread waits to be taken.
    Pending = 1 << 6,
    /// A video plays or is being opened, or the microphone is read.
    Media = 1 << 7,
}

const AWAKE: [(&str, Awake); 8] = [
    ("motion", Awake::Motion),
    ("placing", Awake::Placing),
    ("blink", Awake::Blink),
    ("autoscroll", Awake::Autoscroll),
    ("glide", Awake::Glide),
    ("pictures", Awake::Pictures),
    ("pending", Awake::Pending),
    ("media", Awake::Media),
];

/// What one frame cost and did.
struct Record {
    frame: u64,
    spent: [Duration; PHASES.len()],
    views: u64,
    layouts: u64,
    texts_shaped: u64,
    rows_built: u64,
    lists_built: u64,
    paint_reused: u64,
    moving: bool,
    why: u16,
    awake: u16,
    /// When the window had drawn it, from the start of the record.
    at_ms: Option<f32>,
    draw_ms: Option<f32>,
    wait_ms: Option<f32>,
    input_ms: Option<f32>,
    gpu_timing: Option<weft_gfx::GpuTiming>,
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e6).round() / 1e3
}

impl Record {
    fn waits_for_gpu(&self) -> bool {
        self.gpu_timing
            .as_ref()
            .is_some_and(|timing| timing.get().is_none())
    }

    fn total(&self) -> Duration {
        self.spent.iter().sum()
    }

    fn json(&self) -> String {
        let mut line = format!(
            "{{\"frame\":{},\"total_ms\":{}",
            self.frame,
            ms(self.total())
        );
        for ((name, _), d) in PHASES.iter().zip(&self.spent) {
            line.push_str(&format!(",\"{name}\":{}", ms(*d)));
        }
        line.push_str(&format!(
            ",\"views\":{},\"layouts\":{},\"texts_shaped\":{},\"rows_built\":{},\"lists_built\":{},\"paint_reused\":{},\"moving\":{}",
            self.views,
            self.layouts,
            self.texts_shaped,
            self.rows_built,
            self.lists_built,
            self.paint_reused,
            self.moving,
        ));
        line.push_str(",\"why\":");
        names(
            &mut line,
            self.why,
            WHY.iter().map(|(n, w)| (*n, *w as u16)),
        );
        line.push_str(",\"awake\":");
        names(
            &mut line,
            self.awake,
            AWAKE.iter().map(|(n, a)| (*n, *a as u16)),
        );
        let gpu_ms = self
            .gpu_timing
            .as_ref()
            .and_then(|timing| timing.get().copied().flatten());
        for (name, value) in [
            ("at_ms", self.at_ms),
            ("draw_ms", self.draw_ms),
            ("wait_ms", self.wait_ms),
            ("gpu_ms", gpu_ms),
            ("input_ms", self.input_ms),
        ] {
            match value {
                Some(ms) => line.push_str(&format!(",\"{name}\":{}", (ms * 1e3).round() / 1e3)),
                None => line.push_str(&format!(",\"{name}\":null")),
            }
        }
        line.push('}');
        line
    }
}

/// `["a","b"]`: the names whose bit is in `bits`.
fn names<'a>(out: &mut String, bits: u16, all: impl Iterator<Item = (&'a str, u16)>) {
    out.push('[');
    let mut first = true;
    for (name, bit) in all {
        if bits & bit != 0 {
            if !first {
                out.push(',');
            }
            first = false;
            out.push('"');
            out.push_str(name);
            out.push('"');
        }
    }
    out.push(']');
}

/// The first frame that took longer than the budget.
#[derive(Clone, Debug, PartialEq)]
pub struct OverBudget {
    /// The number of the frame in the record, from 1.
    pub frame: u64,
    /// Total duration of the frame, in milliseconds.
    pub ms: f64,
    /// Allowed frame budget, in milliseconds.
    pub budget_ms: f64,
    /// Name of the phase that took the longest in this frame.
    pub phase: &'static str,
    /// Duration of the slowest phase, in milliseconds.
    pub phase_ms: f64,
}

impl fmt::Display for OverBudget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "frame {} took {:.3} ms, over the budget of {} ms ({} took {:.3} ms of it)",
            self.frame, self.ms, self.budget_ms, self.phase, self.phase_ms
        )
    }
}

enum Out {
    /// Nothing is written: only the budget watches.
    Discard,
    /// A line for each frame.
    Lines(Box<dyn Write>),
    /// One JSON document: the frames in an array, and when the record ends, the memory.
    Document(Box<dyn Write>, u64),
}

pub(crate) struct Trace {
    out: Out,
    /// When the record began.
    started: Instant,
    frame: u64,
    spent: [Duration; PHASES.len()],
    /// The counters at the end of the last frame.
    seen: Stats,
    why: u16,
    /// The line of the last frame, held until the window says what the draw took.
    pending: Option<Record>,
    /// Frames that ended but are still waiting for a GPU timestamp, in trace order.
    delayed: VecDeque<Record>,
    budget: Option<f64>,
    over: Option<OverBudget>,
    /// The document is closed: nothing more is written.
    closed: bool,
}

impl Trace {
    fn with(out: Out, stats: Stats) -> Trace {
        Trace {
            out,
            started: Instant::now(),
            frame: 0,
            spent: [Duration::ZERO; PHASES.len()],
            seen: stats,
            why: Why::Start as u16,
            pending: None,
            delayed: VecDeque::new(),
            budget: None,
            over: None,
            closed: false,
        }
    }

    /// A line for each frame, written to `sink`.
    pub(crate) fn new(sink: Box<dyn Write>, stats: Stats) -> Trace {
        Trace::with(Out::Lines(sink), stats)
    }

    /// A document, opened now: `{"frames":[`, closed by `finish`.
    pub(crate) fn document(mut sink: Box<dyn Write>, stats: Stats) -> Trace {
        let _ = sink.write_all(b"{\"frames\":[");
        Trace::with(Out::Document(sink, 0), stats)
    }

    /// The timing alone, for a budget.
    pub(crate) fn watching(stats: Stats) -> Trace {
        Trace::with(Out::Discard, stats)
    }

    /// The sink the environment names, if it names one that can be opened.
    pub(crate) fn from_env(stats: Stats) -> Option<Trace> {
        let v = weft_base::dev::var(ENV).filter(|v| !v.is_empty())?;
        let sink: Box<dyn Write> = match v.as_str() {
            "1" | "-" | "stderr" => Box::new(std::io::stderr()),
            path => Box::new(
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .ok()?,
            ),
        };
        Some(Trace::new(sink, stats))
    }

    /// Whether anything is written (not only watched).
    pub(crate) fn writes(&self) -> bool {
        !self.closed && !matches!(self.out, Out::Discard)
    }

    /// Keeps what a budget has seen and the budget, and writes elsewhere.
    pub(crate) fn rebase(self, mut next: Trace) -> Trace {
        next.budget = self.budget;
        next.over = self.over;
        next
    }

    pub(crate) fn set_budget(&mut self, ms: Option<f64>) {
        self.budget = ms;
        self.over = None;
    }

    pub(crate) fn has_budget(&self) -> bool {
        self.budget.is_some()
    }

    pub(crate) fn take_over(&mut self) -> Option<OverBudget> {
        self.over.take()
    }

    pub(crate) fn add(&mut self, phase: Phase, d: Duration) {
        self.spent[phase as usize] += d;
    }

    pub(crate) fn note(&mut self, why: Why) {
        self.why |= why as u16;
    }

    /// Ends the frame that was running: its line is written now, or, when `hold` is set (a
    /// window will tell what drawing it took), with the next call that comes.
    pub(crate) fn end_frame(&mut self, stats: Stats, moving: bool, awake: u16, hold: bool) {
        self.frame += 1;
        let d = |now: u64, then: u64| now.saturating_sub(then);
        let record = Record {
            frame: self.frame,
            spent: self.spent,
            views: d(stats.views_run, self.seen.views_run),
            layouts: d(stats.layouts_run, self.seen.layouts_run),
            texts_shaped: d(stats.texts_shaped, self.seen.texts_shaped),
            rows_built: d(stats.rows_built, self.seen.rows_built),
            lists_built: d(stats.lists_built, self.seen.lists_built),
            paint_reused: d(stats.paint_reused, self.seen.paint_reused),
            moving,
            why: self.why,
            awake,
            at_ms: None,
            draw_ms: None,
            wait_ms: None,
            input_ms: None,
            gpu_timing: None,
        };
        self.spent = [Duration::ZERO; PHASES.len()];
        self.seen = stats;
        self.why = 0;
        if let Some(budget) = self.budget {
            let total = ms(record.total());
            if total > budget && self.over.is_none() {
                let (i, worst) = record
                    .spent
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, d)| **d)
                    .expect("phases");
                self.over = Some(OverBudget {
                    frame: record.frame,
                    ms: total,
                    budget_ms: budget,
                    phase: PHASES[i].0,
                    phase_ms: ms(*worst),
                });
            }
        }
        if let Some(previous) = self.pending.take() {
            self.queue(previous);
        }
        if hold && self.writes() {
            self.pending = Some(record);
        } else {
            self.queue(record);
        }
    }

    /// A window drew the last frame. Its GPU timing can arrive on a later frame.
    pub(crate) fn drawn(&mut self, report: DrawReport) {
        if let Some(mut record) = self.pending.take() {
            record.at_ms = Some(self.started.elapsed().as_secs_f32() * 1e3);
            record.draw_ms = Some(report.ms);
            record.wait_ms = Some(report.wait_ms);
            record.input_ms = report.input_ms;
            record.gpu_timing = report.gpu_timing;
            self.queue(record);
        }
    }

    fn queue(&mut self, record: Record) {
        if self.delayed.is_empty() && !record.waits_for_gpu() {
            self.write(&record);
            return;
        }
        self.delayed.push_back(record);
        // Bound the wait and keep the records in order even if the device stops answering.
        const MAX_DELAYED_FRAMES: usize = 8;
        while let Some(record) = self.delayed.front() {
            if self.delayed.len() <= MAX_DELAYED_FRAMES && record.waits_for_gpu() {
                break;
            }
            let record = self.delayed.pop_front().expect("front frame");
            self.write(&record);
        }
    }

    /// Ends a document: the memory is written after the frames, and nothing after it. A trace of
    /// lines is only flushed.
    pub(crate) fn finish(&mut self, memory: Option<Value>) {
        while let Some(record) = self.delayed.pop_front() {
            self.write(&record);
        }
        if let Some(record) = self.pending.take() {
            self.write(&record);
        }
        if self.closed {
            return;
        }
        self.closed = true;
        if let Out::Document(w, frames) = &mut self.out {
            let memory = memory.map_or("null".to_string(), |m| m.to_string());
            let _ = write!(w, "\n],\"frames_total\":{frames},\"memory\":{memory}}}\n");
            let _ = w.flush();
        } else if let Out::Lines(w) = &mut self.out {
            let _ = w.flush();
        }
    }

    fn write(&mut self, record: &Record) {
        if self.closed {
            return;
        }
        // A trace that cannot be written is not worth stopping a frame for.
        match &mut self.out {
            Out::Discard => {}
            Out::Lines(w) => {
                let mut line = record.json();
                line.push('\n');
                let _ = w.write_all(line.as_bytes());
            }
            Out::Document(w, n) => {
                let sep = if *n == 0 { "\n" } else { ",\n" };
                *n += 1;
                let _ = write!(w, "{sep}{}", record.json());
            }
        }
    }
}

impl crate::runtime::RuntimeCore {
    /// The time now, when the trace is on: what `lap` measures from.
    pub(crate) fn lap_start(&self) -> Option<Instant> {
        self.trace.is_some().then(Instant::now)
    }

    /// Counts the time since `since` as spent in `phase` of this frame.
    pub(crate) fn lap(&mut self, phase: Phase, since: Option<Instant>) {
        if let (Some(t), Some(s)) = (self.trace.as_mut(), since) {
            t.add(phase, s.elapsed());
        }
    }

    /// Notes why the frame that is coming is drawn.
    pub(crate) fn note(&mut self, why: Why) {
        if let Some(t) = self.trace.as_mut() {
            t.note(why);
        }
    }
}
