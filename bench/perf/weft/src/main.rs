//! ui-bench on Weft: the six pages of `bench/perf/SPEC.md` built as ordinary Weft views over one
//! state, with every string and every frame's state from `shared/data.rs`.
//!
//! ```text
//! ui-bench-weft --case <startup|list|list-idiomatic|text|grid|anim> [--frames N]
//!               [--idle-ms MS] [--shot PATH]
//! ```
//!
//! Protocol events go to standard output as JSON lines (SPEC "Protocol"). The frame callback is
//! `Runtime::on_frame`: it is called before each frame's view is built, so the state it applies
//! is the state of that frame, once per drawn frame.

#![forbid(unsafe_code)]

use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::json;
use weft::prelude::*;
use weft::{Anchor, FrameStage, FrameTick, Pacing, TextAlign, Vsync, WindowOptions, WindowPlace};

#[allow(
    dead_code,
    reason = "the data contract serves every app; this one reads part of it"
)]
#[allow(
    clippy::decimal_bitwise_operands,
    reason = "mulberry32's constants are written as in data.js, which the port mirrors"
)]
#[path = "../../shared/data.rs"]
mod data;

/// Geist, upright (variable weight).
const GEIST: &[u8] = include_bytes!("../fonts/GeistVariable.ttf");
/// Geist, italic (variable weight).
const GEIST_ITALIC: &[u8] = include_bytes!("../fonts/GeistItalicVariable.ttf");

// The colours of `shared/bench.css`.
const BG: u32 = 0x0f1115;
const TEXT: u32 = 0xe6e8eb;
const MUTED: u32 = 0x8b929c;
const NAV_TEXT: u32 = 0xb4bac3;
const NAV_ACTIVE: u32 = 0x1f232a;
const LINE: u32 = 0x262a31;
const ROW_LINE: u32 = 0x1c2027;
const SETTING_BG: u32 = 0x161a20;
const TOGGLE_OFF: u32 = 0x2d333b;
const ACCENT: u32 = 0x3b82f6;
const BADGE_BG: u32 = 0x23304a;
const BADGE_TEXT: u32 = 0x9ab8ff;
const CODE_BG: u32 = 0x1f232a;
const CODE_TEXT: u32 = 0xf0b47a;
const UP_BG: u32 = 0x12261a;
const UP_TEXT: u32 = 0x3fb950;
const DOWN_BG: u32 = 0x2a1517;
const DOWN_TEXT: u32 = 0xf85149;
const WHITE: u32 = 0xffffff;
/// `data::PALETTE` as numbers (`.c0` to `.c7`).
const PALETTE_RGB: [u32; 8] = [
    0x3b82f6, 0x22c55e, 0xeab308, 0xef4444, 0xa855f7, 0x06b6d4, 0xf97316, 0xec4899,
];

/// A benchmark page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Case {
    Startup,
    List,
    ListIdiomatic,
    Text,
    Grid,
    Anim,
}

impl Case {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "startup" => Self::Startup,
            "list" => Self::List,
            "list-idiomatic" => Self::ListIdiomatic,
            "text" => Self::Text,
            "grid" => Self::Grid,
            "anim" => Self::Anim,
            _ => return None,
        })
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::List => "list",
            Self::ListIdiomatic => "list-idiomatic",
            Self::Text => "text",
            Self::Grid => "grid",
            Self::Anim => "anim",
        }
    }
}

/// Where the run is.
enum Phase {
    /// Waiting for the first frame to be drawn.
    Launching,
    /// Applying frames: the next one, when frame 0's callback ran, when the previous callback
    /// ran, and the gaps between callbacks (ms).
    Running {
        next: u32,
        t0: Instant,
        last: Instant,
        intervals: Vec<f64>,
    },
    /// `done` is printed or scheduled: nothing more is asked of the window.
    Done,
}

/// The app's state: the page's data, what the current frame changed in it, and the run.
struct Bench {
    case: Case,
    frames: u32,
    idle_ms: u64,
    rows: Rc<Vec<data::Row>>,
    doc: Rc<Vec<data::DocSection>>,
    startup: data::Startup,
    grid: data::Grid,
    /// Each grid cell's text, kept in step with `grid`, and how often it was written.
    cell_text: Vec<String>,
    cell_version: Vec<u64>,
    changed: Vec<usize>,
    /// `.doc`'s width (text case).
    text_width: f32,
    /// The frame whose poses the cards show (anim case).
    pose_frame: u32,
    phase: Phase,
    /// The `drawn` of the last callback that was run; a call with no more is a retry of a
    /// frame the window could not draw, which must not apply the next frame's state.
    last_before: u64,
}

impl Bench {
    fn new(case: Case, frames: u32, idle_ms: u64) -> Self {
        let grid = data::grid();
        let cell_text: Vec<String> = grid.cents.iter().map(|&c| data::cents(c)).collect();
        let cells = cell_text.len();
        Bench {
            case,
            frames,
            idle_ms,
            rows: Rc::new(if matches!(case, Case::List | Case::ListIdiomatic) {
                data::list()
            } else {
                Vec::new()
            }),
            doc: Rc::new(if case == Case::Text {
                data::text()
            } else {
                Vec::new()
            }),
            startup: data::startup(),
            grid,
            cell_text,
            cell_version: vec![0; cells],
            changed: Vec::with_capacity(data::GRID_UPDATES as usize),
            text_width: data::text_width(0) as f32,
            pose_frame: 0,
            phase: Phase::Launching,
            last_before: 0,
        }
    }

    /// Applies frame `k`'s state. True when the view has to run again for it.
    fn apply(&mut self, act: &mut Act, k: u32) -> bool {
        match self.case {
            Case::Startup => false,
            Case::List | Case::ListIdiomatic => {
                act.scroll_to("list", 0.0, data::list_scroll(k) as f32);
                false
            }
            Case::Text => {
                self.text_width = data::text_width(k) as f32;
                true
            }
            Case::Grid => {
                self.grid.step(k, &mut self.changed);
                for &i in &self.changed {
                    self.cell_text[i] = data::cents(self.grid.cents[i]);
                    self.cell_version[i] += 1;
                }
                true
            }
            Case::Anim => {
                self.pose_frame = k;
                true
            }
        }
    }

    /// The frame callback: called around every frame the window draws. True while the run
    /// wants another frame.
    fn tick(&mut self, act: &mut Act, tick: FrameTick) -> bool {
        let mut changed = false;
        match (tick.stage, &mut self.phase) {
            (FrameStage::Drawn, Phase::Launching) => {
                emit(&json!({
                    "ev": "first_frame",
                    "scale": tick.scale,
                    "width": tick.size.0,
                    "height": tick.size.1,
                }));
                let now = Instant::now();
                if self.case == Case::Startup {
                    idle_then_done(Duration::from_millis(self.idle_ms), now);
                    self.phase = Phase::Done;
                } else {
                    self.phase = Phase::Running {
                        next: 0,
                        t0: now,
                        last: now,
                        intervals: Vec::with_capacity(self.frames as usize),
                    };
                }
            }
            (FrameStage::Before, Phase::Running { .. }) if tick.drawn > self.last_before => {
                self.last_before = tick.drawn;
                let at = Instant::now();
                let Phase::Running {
                    next,
                    t0,
                    last,
                    intervals,
                } = &mut self.phase
                else {
                    unreachable!("matched above")
                };
                if *next == 0 {
                    *t0 = at;
                    emit(&json!({ "ev": "start" }));
                } else {
                    intervals.push(ms(at - *last));
                }
                *last = at;
                if *next == self.frames {
                    let mut done = json!({
                        "ev": "done",
                        "frames": self.frames,
                        "wall_ms": ms(at - *t0),
                        "intervals_ms": intervals,
                    });
                    if self.case == Case::Grid {
                        done["final"] = json!(data::fnv1a(&self.cell_text));
                    }
                    emit(&done);
                    self.phase = Phase::Done;
                } else {
                    let k = *next;
                    *next += 1;
                    changed = self.apply(act, k);
                }
            }
            _ => {}
        }
        if !changed {
            act.view_unchanged();
        }
        !matches!(self.phase, Phase::Done)
    }
}

/// Milliseconds in `d`, to the microsecond.
fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e6).round() / 1e3
}

/// Prints one protocol event (stdout is line-buffered: flushed per line).
fn emit(event: &serde_json::Value) {
    // A harness that stopped reading has nothing to be told.
    let _ = writeln!(std::io::stdout().lock(), "{event}");
}

/// `startup`'s `done`: after `idle`, from `t0`. Nothing is asked of the window meanwhile, so
/// it draws nothing; a thread only keeps the time.
fn idle_then_done(idle: Duration, t0: Instant) {
    std::thread::spawn(move || {
        std::thread::sleep(idle);
        emit(&json!({
            "ev": "done",
            "frames": 0,
            "wall_ms": ms(t0.elapsed()),
            "intervals_ms": [],
        }));
    });
}

// ── views ────────────────────────────────────────────────────────────────────

fn hex(rgb: u32) -> Color {
    Color::hex(rgb)
}

/// One line of text at `size` px on a `line` px line.
fn label(s: impl Into<String>, size: f32, line: f32, weight: u16, color: u32) -> El<Bench> {
    text(s)
        .font_size(size)
        .line_height(line)
        .weight(weight)
        .color(hex(color))
}

/// A 1 px rule across a column.
fn hline(color: u32) -> El<Bench> {
    el().h(1.0).shrink(0.0).fill(hex(color))
}

fn view(s: &Bench, _: &Cx) -> El<Bench> {
    let page = match s.case {
        Case::Startup => startup_page(s),
        Case::List => list_page(s),
        Case::ListIdiomatic => virtual_list_page(),
        Case::Text => text_page(s),
        Case::Grid => grid_page(s),
        Case::Anim => anim_page(s),
    };
    col().fill(hex(BG)).child(page)
}

fn startup_page(s: &Bench) -> El<Bench> {
    let page = &s.startup;
    let titlebar = col()
        .h(40.0)
        .shrink(0.0)
        .child(
            row()
                .grow(1.0)
                .align(Align::Center)
                .pad_xy(16.0, 0.0)
                .child(label(page.title, 14.0, 20.0, 600, TEXT)),
        )
        .child(hline(LINE));
    let nav = page.nav.iter().enumerate().map(|(i, name)| {
        let item = row()
            .h(32.0)
            .shrink(0.0)
            .align(Align::Center)
            .pad_xy(12.0, 0.0)
            .radius(8.0);
        if i == 0 {
            item.fill(hex(NAV_ACTIVE))
                .child(label(*name, 14.0, 20.0, 400, TEXT))
        } else {
            item.child(label(*name, 14.0, 20.0, 400, NAV_TEXT))
        }
    });
    let sidebar = row()
        .w(220.0)
        .shrink(0.0)
        .child(col().grow(1.0).gap(2.0).pad(8.0).children(nav))
        .child(el().w(1.0).shrink(0.0).fill(hex(LINE)));
    let mut content = col().grow(1.0).min_w(0.0).gap(12.0).pad(24.0).clip();
    for section in &page.sections {
        content = content.child(label(section.title, 16.0, 24.0, 600, TEXT).shrink(0.0));
        for setting in &section.settings {
            content = content.child(setting_row(setting));
        }
    }
    col()
        .grow(1.0)
        .child(titlebar)
        .child(row().grow(1.0).min_h(0.0).child(sidebar).child(content))
}

fn setting_row(setting: &data::Setting) -> El<Bench> {
    let knob = el()
        .w(16.0)
        .h(16.0)
        .shrink(0.0)
        .radius(8.0)
        .fill(hex(WHITE));
    let toggle = row()
        .w(36.0)
        .h(20.0)
        .shrink(0.0)
        .pad(2.0)
        .radius(10.0)
        .child(knob);
    let toggle = if setting.on {
        toggle.justify(Justify::End).fill(hex(ACCENT))
    } else {
        toggle.fill(hex(TOGGLE_OFF))
    };
    row()
        .shrink(0.0)
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(16.0)
        .pad_xy(16.0, 12.0)
        .radius(10.0)
        .fill(hex(SETTING_BG))
        .child(
            col()
                .min_w(0.0)
                .child(label(setting.label.as_str(), 14.0, 20.0, 400, TEXT))
                .child(label(setting.desc.as_str(), 12.0, 16.0, 400, MUTED)),
        )
        .child(toggle)
}

/// A `.row`: avatar, title and subtitle, badge, time; 56 px with a 1 px rule at its foot.
fn list_row(row_data: &data::Row) -> El<Bench> {
    let avatar = col()
        .w(32.0)
        .h(32.0)
        .shrink(0.0)
        .radius(16.0)
        .fill(hex(PALETTE_RGB[row_data.color]))
        .align(Align::Center)
        .justify(Justify::Center)
        .child(label(row_data.initials.as_str(), 12.0, 16.0, 600, WHITE));
    let main = col()
        .grow(1.0)
        .min_w(0.0)
        .child(
            label(row_data.title.as_str(), 14.0, 20.0, 600, TEXT)
                .wrap(false)
                .max_lines(1),
        )
        .child(
            label(row_data.sub.as_str(), 12.0, 16.0, 400, MUTED)
                .wrap(false)
                .max_lines(1),
        );
    let mut line = row()
        .h(55.0)
        .align(Align::Center)
        .gap(12.0)
        .pad_xy(16.0, 0.0)
        .child(avatar)
        .child(main);
    if let Some(badge) = row_data.badge {
        line = line.child(
            col()
                .shrink(0.0)
                .pad_xy(8.0, 1.0)
                .radius(9.0)
                .fill(hex(BADGE_BG))
                .child(label(badge, 12.0, 16.0, 400, BADGE_TEXT)),
        );
    }
    line = line.child(
        label(row_data.time.as_str(), 12.0, 16.0, 400, MUTED)
            .w(48.0)
            .shrink(0.0)
            .text_align(TextAlign::End),
    );
    col().h(56.0).shrink(0.0).child(line).child(hline(ROW_LINE))
}

/// The page's scroller: `.list`, with no bar.
fn scroller() -> El<Bench> {
    col()
        .key("list")
        .grow(1.0)
        .min_h(0.0)
        .scroll_y()
        .hide_bar_y()
}

/// Every one of the 10,000 rows is an element of the tree.
fn list_page(s: &Bench) -> El<Bench> {
    scroller().children(s.rows.iter().map(list_row))
}

/// The same rows and scroll extent, with only the rows near the view built (`weft::list`).
fn virtual_list_page() -> El<Bench> {
    scroller().child(
        list(
            "rows",
            data::LIST_ROWS as usize,
            |i| i,
            |s: &Bench, _, i| list_row(&s.rows[i]),
        )
        .estimate(|_| data::ROW_HEIGHT as f32),
    )
}

/// `.doc` at the frame's width: its sections are built once (`memo`) and laid out again.
fn text_page(s: &Bench) -> El<Bench> {
    let doc = Rc::clone(&s.doc);
    let sections = memo("sections", 0, move || {
        let mut sections = col();
        for (n, section) in doc.iter().enumerate() {
            sections = sections.child(
                label(section.heading.as_str(), 20.0, 28.0, 600, TEXT).margin_edges(Edges {
                    top: if n == 0 { 16.0 } else { 4.0 },
                    right: 0.0,
                    bottom: 8.0,
                    left: 0.0,
                }),
            );
            for paragraph in &section.paragraphs {
                let runs = paragraph.iter().map(|run| {
                    let s = span(run.text.as_str());
                    match run.style {
                        data::Style::Plain => s,
                        data::Style::Bold => s.weight(700),
                        data::Style::Italic => s.italic(),
                        data::Style::Code => s.background(hex(CODE_BG)).color(hex(CODE_TEXT)),
                    }
                });
                sections = sections.child(
                    rich(runs)
                        .font_size(14.0)
                        .line_height(20.0)
                        .color(hex(TEXT))
                        .margin_edges(Edges {
                            top: 0.0,
                            right: 0.0,
                            bottom: 12.0,
                            left: 0.0,
                        }),
                );
            }
        }
        sections
    });
    col().grow(1.0).min_h(0.0).clip().child(
        col()
            .w(s.text_width)
            .shrink(0.0)
            .pad_xy(32.0, 24.0)
            .child(sections),
    )
}

fn grid_page(s: &Bench) -> El<Bench> {
    let head = row()
        .h(18.0)
        .shrink(0.0)
        .children(data::GRID_HEAD.iter().map(|h| cell(h, MUTED, 600, None)));
    let mut grid = col()
        .grow(1.0)
        .min_h(0.0)
        .pad_xy(16.0, 8.0)
        .clip()
        .child(head);
    for r in 0..data::GRID_ROWS as usize {
        let cols = data::GRID_COLS as usize;
        grid = grid.child(
            row()
                .h(18.0)
                .shrink(0.0)
                .children((r * cols..(r + 1) * cols).map(|i| {
                    let (text, dir) = (s.cell_text[i].clone(), s.grid.dirs[i]);
                    let version = s.cell_version[i];
                    memo(i as u64, version, move || {
                        let (color, bg) = match dir {
                            1 => (UP_TEXT, Some(UP_BG)),
                            -1 => (DOWN_TEXT, Some(DOWN_BG)),
                            _ => (TEXT, None),
                        };
                        cell(&text, color, 400, bg)
                    })
                })),
        );
    }
    grid
}

/// A `.cell`: 78 px wide, right-aligned tabular figures.
fn cell(text: &str, color: u32, weight: u16, bg: Option<u32>) -> El<Bench> {
    let cell = label(text, 12.0, 18.0, weight, color)
        .w(78.0)
        .h(18.0)
        .shrink(0.0)
        .pad_xy(8.0, 0.0)
        .text_align(TextAlign::End)
        .tabular_nums();
    match bg {
        Some(bg) => cell.fill(hex(bg)),
        None => cell,
    }
}

fn anim_page(s: &Bench) -> El<Bench> {
    let k = s.pose_frame;
    let shadow = Shadow::new(0.0, 2.0, 8.0, 0.0, Color::rgba8(0, 0, 0, 89));
    col()
        .grow(1.0)
        .min_h(0.0)
        .clip()
        .children((0..data::CARDS).map(|i| {
            let pose = data::anim_pose(i, k);
            col()
                .absolute()
                .left(0.0)
                .top(0.0)
                .w(data::CARD_W as f32)
                .h(data::CARD_H as f32)
                .radius(10.0)
                .shadow(shadow)
                .fill(hex(PALETTE_RGB[(i % 8) as usize]))
                .align(Align::Center)
                .justify(Justify::Center)
                .translate(pose.x as f32, pose.y as f32)
                .opacity(pose.opacity as f32)
                .child(label(data::card_label(i), 12.0, 16.0, 600, WHITE))
        }))
}

// ── command line ─────────────────────────────────────────────────────────────

struct Cli {
    case: Case,
    frames: u32,
    idle_ms: u64,
    shot: Option<std::path::PathBuf>,
}

const USAGE: &str = "usage: ui-bench-weft --case <startup|list|list-idiomatic|text|grid|anim> \
                     [--frames N] [--idle-ms MS] [--unthrottled] [--shot PATH]";

fn parse_args() -> Result<Cli, String> {
    let (mut case, mut frames, mut idle_ms, mut shot) = (None, None, 3000, None);
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--case" => {
                let name = value()?;
                case = Some(Case::parse(&name).ok_or_else(|| format!("unknown case {name:?}"))?);
            }
            "--frames" => frames = Some(value()?.parse().map_err(|e| format!("--frames: {e}"))?),
            "--idle-ms" => idle_ms = value()?.parse().map_err(|e| format!("--idle-ms: {e}"))?,
            "--shot" => shot = Some(value()?.into()),
            "--unthrottled" => {
                return Err(
                    "--unthrottled is not supported: Weft's window loop paces every \
                            frame to the display's refresh (platform/src/frames.rs), whatever \
                            `Vsync` says, so it cannot start a frame right after the last \
                            one's submit. Run without it."
                        .to_owned(),
                );
            }
            other => return Err(format!("unexpected argument {other:?}\n{USAGE}")),
        }
    }
    let case = case.ok_or(USAGE)?;
    let frames = frames.unwrap_or_else(|| data::frames(case.name()).unwrap_or_default());
    Ok(Cli {
        case,
        frames,
        idle_ms,
        shot,
    })
}

fn main() -> Result<(), String> {
    let cli = parse_args()?;
    let case = cli.case;
    let title = format!("ui-bench weft {}", case.name());
    // A picture is the page as it boots, which is frame 0's state.
    let state = Bench::new(case, cli.frames, cli.idle_ms);
    let windowed = cli.shot.is_none();
    let size = (data::WINDOW.0 as f32, data::WINDOW.1 as f32);
    let args = Args {
        snap: cli.shot,
        size: Some(size),
        scale: 1.0,
        ..Args::default()
    };
    args.launch_with(&title, size, state, view, move |rt: &mut Runtime<Bench>| {
        for font in [GEIST, GEIST_ITALIC] {
            if let Err(e) = rt.register_font(font.to_vec()) {
                eprintln!("ui-bench-weft: Geist: {e}");
            }
        }
        let mut theme = Theme::light();
        theme.text.family_text = "Geist";
        rt.set_theme(theme);
        // The display's own pace for every frame: motion nobody steers is not held to 60 a second.
        rt.set_pacing(Pacing {
            vsync: Vsync::On,
            unsteered_fps: None,
            max_fps: None,
        });
        rt.set_window_options(WindowOptions {
            resizable: false,
            // The top left of the screen the pointer is on, below its menu bar: SPEC's (0, 0).
            place: WindowPlace::PointerScreenAnchored {
                anchor: Anchor::TOP_LEFT,
                x: 0.0,
                y: 0.0,
            },
            ..WindowOptions::default()
        });
        rt.on_frame(|bench, act, tick| bench.tick(act, tick));
        if windowed {
            emit(&json!({
                "ev": "ready",
                "case": case.name(),
                "checksum": data::checksum(case.name()).unwrap_or_default(),
                "nodes": null,
            }));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_is_the_data_palette() {
        for (rgb, css) in PALETTE_RGB.iter().zip(data::PALETTE) {
            assert_eq!(format!("#{rgb:06x}"), css);
        }
    }
}
