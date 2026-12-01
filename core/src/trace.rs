//! The frame-time trace: one line of JSON for each frame, with how long each phase of the frame
//! took in milliseconds, and what the runtime did in it (views run, layouts made, texts shaped,
//! rows built). It is off until a sink is given (`Runtime::trace_frames`) or the environment
//! names one (`WEFT_FRAME_TRACE`); while it is off a phase costs one test of an `Option`.
//!
//! A frame is what ends at a call of `Runtime::frame`; the time that input and `advance` spent
//! since the last one counts in it.

use std::io::Write;
use std::time::{Duration, Instant};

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

pub(crate) struct Trace {
    sink: Box<dyn Write>,
    frame: u64,
    spent: [Duration; PHASES.len()],
    /// The counters at the end of the last frame.
    seen: Stats,
}

impl Trace {
    pub(crate) fn new(sink: Box<dyn Write>, stats: Stats) -> Trace {
        Trace {
            sink,
            frame: 0,
            spent: [Duration::ZERO; PHASES.len()],
            seen: stats,
        }
    }

    /// The sink the environment names, if it names one that can be opened.
    pub(crate) fn from_env(stats: Stats) -> Option<Trace> {
        let v = std::env::var(ENV).ok().filter(|v| !v.is_empty())?;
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

    pub(crate) fn add(&mut self, phase: Phase, d: Duration) {
        self.spent[phase as usize] += d;
    }

    /// Writes the line of the frame that just ended, and starts the next.
    pub(crate) fn end_frame(&mut self, stats: Stats, moving: bool) {
        self.frame += 1;
        let ms = |d: Duration| (d.as_secs_f64() * 1e6).round() / 1e3;
        let total: Duration = self.spent.iter().sum();
        let mut line = format!("{{\"frame\":{},\"total_ms\":{}", self.frame, ms(total));
        for ((name, _), d) in PHASES.iter().zip(&self.spent) {
            line.push_str(&format!(",\"{name}\":{}", ms(*d)));
        }
        let d = |now: u64, then: u64| now.saturating_sub(then);
        line.push_str(&format!(
            ",\"views\":{},\"layouts\":{},\"texts_shaped\":{},\"rows_built\":{},\"lists_built\":{},\"moving\":{moving}}}",
            d(stats.views_run, self.seen.views_run),
            d(stats.layouts_run, self.seen.layouts_run),
            d(stats.texts_shaped, self.seen.texts_shaped),
            d(stats.rows_built, self.seen.rows_built),
            d(stats.lists_built, self.seen.lists_built),
        ));
        line.push('\n');
        // A trace that cannot be written is not worth stopping a frame for.
        let _ = self.sink.write_all(line.as_bytes());
        self.spent = [Duration::ZERO; PHASES.len()];
        self.seen = stats;
    }
}

impl<S: 'static> crate::runtime::Runtime<S> {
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
}
