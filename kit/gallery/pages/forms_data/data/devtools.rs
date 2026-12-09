//! The viewers of developer data, JSON, logs and diffs, and the parts every chart is built from.

use weft::{Align, Cx, El, col, row, wrap_row};
use weft_kit::{
    Button, ButtonSize, ButtonVariant, ChartHeader, ChartLegend, ChartStatus, ChartSwatch, Comment,
    DataTheme, DataVariant, Diff, DiffLabels, DiffMode, JsonValue, JsonViewer, LegendEntry,
    LogEntry, LogLevel, LogViewer, Segmented, SwatchSize, Text, TextInk, TypeSize,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, note, say};

/// The file before the change the diff page shows.
pub const OLD: &str = "\
use std::collections::HashMap;

/// A cache of the lines of a file.
pub struct Cache {
    lines: HashMap<usize, String>,
    hits: u32,
}

impl Cache {
    pub fn new() -> Cache {
        Cache {
            lines: HashMap::new(),
            hits: 0,
        }
    }

    pub fn get(&mut self, n: usize) -> Option<&String> {
        let found = self.lines.get(&n);
        if found.is_some() {
            self.hits += 1;
        }
        found
    }

    pub fn put(&mut self, n: usize, line: String) {
        self.lines.insert(n, line);
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.hits = 0;
    }

    pub fn ratio(&self, asked: u32) -> f32 {
        self.hits as f32 / asked as f32
    }
}
";

/// The file after the change.
pub const NEW: &str = "\
use std::collections::HashMap;

/// A cache of the lines of a file, with a limit.
pub struct Cache {
    lines: HashMap<usize, String>,
    hits: u32,
    limit: usize,
}

impl Cache {
    pub fn new(limit: usize) -> Cache {
        Cache {
            lines: HashMap::new(),
            hits: 0,
            limit,
        }
    }

    pub fn get(&mut self, n: usize) -> Option<&String> {
        let found = self.lines.get(&n);
        if found.is_some() {
            self.hits += 1;
        }
        found
    }

    pub fn put(&mut self, n: usize, line: String) {
        if self.lines.len() >= self.limit {
            self.lines.clear();
        }
        self.lines.insert(n, line);
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.hits = 0;
    }

    pub fn ratio(&self, asked: u32) -> f32 {
        if asked == 0 {
            return 0.0;
        }
        self.hits as f32 / asked as f32
    }
}
";

pub fn json_viewer(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let payload = JsonValue::object([
        ("event", JsonValue::str("frame.committed")),
        ("fps", JsonValue::Number(120.0)),
        ("zero_unsafe", JsonValue::Bool(true)),
        ("trace", JsonValue::Null),
        (
            "metrics",
            JsonValue::object([
                ("p99_ms", JsonValue::Number(2.39)),
                ("crates", JsonValue::Number(151.0)),
                ("backend", JsonValue::str("Metal")),
            ]),
        ),
        (
            "themes",
            JsonValue::array([
                JsonValue::str("Zinc"),
                JsonValue::str("Penta"),
                JsonValue::str("Classic"),
            ]),
        ),
    ]);
    let viewer = JsonViewer::new("json-viewer-demo", payload, &d.json_open)
        .max_height(280.0)
        .on_toggle(|s: &mut App, _, path| {
            let open = &mut st(s).json_open;
            let words = if open.remove(&path) {
                format!("Folded {path}")
            } else {
                open.insert(path.clone());
                format!("Opened {path}")
            };
            say(s, "json-viewer", words);
        })
        .on_copy_path(|s: &mut App, _, path| say(s, "json-viewer", format!("Copied {path}")))
        .build(cx);
    DocPage::of("json-viewer")
        .example(
            Example::new(
                "json-viewer-basic",
                "A payload",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(viewer)
                    .child(note(s, cx, "json-viewer", "Open a branch, or copy a path.")),
            )
            .description("Objects and arrays fold; strings, numbers, booleans and null each have their colour.")
            .code(
                r#"let payload = JsonValue::object([
    ("event", JsonValue::str("frame.committed")),
    ("fps", JsonValue::Number(120.0)),
    ("metrics", JsonValue::object([("p99_ms", JsonValue::Number(2.39))])),
]);
JsonViewer::new("payload", payload, &s.open) // the paths that are open: "$", "$.metrics"
    .max_height(280.0)
    .on_toggle(|s: &mut App, _, path| toggle(&mut s.open, path))
    .on_copy_path(|s: &mut App, a, path| a.copy_text(path))
    .build(cx)"#,
            )
            .note("The app keeps which paths are open, so a reload can keep them."),
        )
        .build(s, cx)
}

pub fn log_viewer(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let logs = [
        (
            "15:04:10.012",
            LogLevel::Info,
            "metal",
            "Command queue ready",
        ),
        (
            "15:04:10.020",
            LogLevel::Debug,
            "metal",
            "Pipeline cache: 42 states",
        ),
        (
            "15:04:10.044",
            LogLevel::Info,
            "text",
            "Glyph atlas primed (2x)",
        ),
        (
            "15:04:10.128",
            LogLevel::Warn,
            "layout",
            "Flex item clamped to min_w",
        ),
        (
            "15:04:10.219",
            LogLevel::Error,
            "net",
            "Telemetry endpoint unreachable",
        ),
        (
            "15:04:10.305",
            LogLevel::Info,
            "a11y",
            "Accessibility tree published",
        ),
        ("15:04:10.311", LogLevel::Warn, "net", "Retrying in 2 s"),
    ];
    let viewer = LogViewer::new(
        "log-viewer-demo",
        logs.iter()
            .map(|(time, level, target, words)| LogEntry::new(*time, *level, *target, *words)),
    )
    .level(d.log_level)
    .query(&d.log_query)
    .height(240.0)
    .on_level(|s: &mut App, _, level| {
        st(s).log_level = level;
        let words = level.map_or("All levels".into(), |l| format!("Level: {l:?}"));
        say(s, "log-viewer", words);
    })
    .on_query(|s: &mut App, _, q| st(s).log_query = q)
    .copy_label("Copy line")
    .copied(d.log_copied)
    .on_copy(|s: &mut App, _, i| {
        st(s).log_copied = Some(i);
        say(s, "log-viewer", format!("Copied line {}", i + 1));
    })
    .build(cx);
    DocPage::of("log-viewer")
        .example(
            Example::new(
                "log-viewer-basic",
                "A filtered stream",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(viewer)
                    .child(note(s, cx, "log-viewer", "Pick a level or search.")),
            )
            .description("Lines coloured by level; the chips filter by level and the field keeps the lines that match. Drag across lines to select them, or copy one line from its button.")
            .code(
                r#"LogViewer::new("logs", [
    LogEntry::new("15:04:10.012", LogLevel::Info, "metal", "Command queue ready"),
    LogEntry::new("15:04:10.219", LogLevel::Error, "net", "Telemetry endpoint unreachable"),
])
.level(s.level)
.query(&s.query)
.height(240.0)
.on_level(|s: &mut App, _, level| s.level = level)
.on_query(|s: &mut App, _, q| s.query = q)
.copy_label("Copy line")
.copied(s.copied)
.on_copy(|s: &mut App, _, i| s.copied = Some(i))
.build(cx)"#,
            )
            .note("The text is selectable: a drag selects across lines and Cmd/Ctrl+C copies them, a line to a line.")
            .note("The copy button of a line shows while the pointer is on it, and a check once it has copied."),
        )
        .build(s, cx)
}

pub fn diff(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let mode = Segmented::new("diff-mode", "Layout", ["One column", "Two columns"])
        .selected(Some(d.diff.mode() as usize))
        .on_select(|s: &mut App, _, i| {
            st(s).diff.set_mode(if i == 0 {
                DiffMode::Unified
            } else {
                DiffMode::Split
            });
        })
        .build(cx);
    let view = Diff::new(
        "diff-demo",
        "Changes to cache.rs",
        &d.diff,
        |s: &mut App| &mut s.forms_data.data.diff,
    )
    .title("src/cache.rs")
    .actions(mode)
    .height(420.0)
    .labels(DiffLabels {
        added: "Added".into(),
        removed: "Removed".into(),
        unchanged: String::new(),
        comment: std::rc::Rc::new(|n| format!("Comment on line {n}")),
        folded: std::rc::Rc::new(|n| format!("{n} unchanged lines")),
    })
    .on_comment(|s: &mut App, _, (side, line)| {
        let d = st(s);
        let id = d.next_comment;
        d.next_comment += 1;
        d.diff.add_comment(Comment {
            id,
            side,
            line,
            author: "You".into(),
            body: "Looks right to me.".into(),
        });
        say(
            s,
            "diff",
            format!("Comment {id} on {side:?} line {}", line + 1),
        );
    })
    .build(cx);
    DocPage::of("diff")
        .example(
            Example::new(
                "diff-basic",
                "Two versions of a file",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(view)
                    .child(note(s, cx, "diff", "Click a line number to comment.")),
            )
            .description("Added and removed lines with the words that changed, each run headed by where it is, unchanged runs folded, in one column or two.")
            .code(
                r#"// state: let diff = DiffModel::new(OLD, NEW).language("rs");
Diff::new("diff", "Changes to cache.rs", &s.diff, |s: &mut App| &mut s.diff)
    .title("src/cache.rs") // a header with the lines added and taken out
    .actions(layout_switch)
    .height(420.0)
    .labels(labels)
    .on_comment(|s: &mut App, _, (side, line)| {
        s.diff.add_comment(Comment { id, side, line, author: "You".into(), body: "…".into() });
    })
    .build(cx)
// s.diff.set_mode(DiffMode::Split) shows it in two columns"#,
            )
            .note("The model owns the folds and the comments, so the view keeps them as it rebuilds.")
            .note("A fold unfolds its lines from its place on a press; the keyboard walks the lines as a list.")
            .note("The text is selectable across lines; the numbers and marks stay out of a copy."),
        )
        .build(s, cx)
}

pub fn chart_parts(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let palette = DataTheme::current().palette(t, 4);
    let names = ["Requests", "Errors", "Cache hits", "Retries"];
    let entries = || {
        names
            .iter()
            .zip(&palette)
            .map(|(n, c)| LegendEntry::new(*n, *c))
            .collect::<Vec<_>>()
    };
    let header = ChartHeader::new("chart-parts-header")
        .title("Traffic")
        .description("Requests per minute, last 24 hours")
        .action(
            Button::new("chart-parts-export", "Export")
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Small)
                .on_press(|s: &mut App, _| say(s, "chart-parts", "Exported"))
                .build(cx),
        )
        .build(cx);
    let legend = ChartLegend::new("chart-parts-legend", entries())
        .hidden(d.legend_hidden.iter().copied())
        .active(d.legend_active)
        .on_toggle(|s: &mut App, _, i| {
            let hidden = &mut st(s).legend_hidden;
            let words = if let Some(p) = hidden.iter().position(|h| *h == i) {
                hidden.remove(p);
                format!("Showing series {i}")
            } else {
                hidden.push(i);
                format!("Hid series {i}")
            };
            say(s, "chart-parts", words);
        })
        .on_hover(|s: &mut App, _, i| st(s).legend_active = i)
        .build(cx);
    let values = ChartLegend::new(
        "chart-parts-values",
        names
            .iter()
            .zip(&palette)
            .zip(["1 204", "18", "932", "41"])
            .map(|((n, c), v)| LegendEntry::new(*n, *c).value(v)),
    )
    .column(true)
    .build(cx);
    let states = ["Empty", "Error", "Loading"];
    let status_pick = Segmented::new("chart-parts-state", "State", states)
        .selected(Some(d.status))
        .on_select(|s: &mut App, _, i| {
            st(s).status = i;
            say(
                s,
                "chart-parts",
                format!("State: {}", ["Empty", "Error", "Loading"][i]),
            );
        })
        .build(cx);
    let status = ChartStatus::new("chart-parts-status")
        .empty(d.status == 0)
        .error(d.status == 1)
        .loading(d.status == 2)
        .empty_state("No requests in this range")
        .error_state("The metrics service did not answer. Try again in a minute.")
        .loading_label("Loading traffic")
        .height(140.0)
        .build(cx);
    let swatches = wrap_row()
        .w_full()
        .gap(t.spacing.s4)
        .align(Align::Center)
        .children(
            [
                ("Gradient", DataVariant::Gradient, SwatchSize::Small, false),
                ("Flat", DataVariant::Flat, SwatchSize::Medium, false),
                ("Outline", DataVariant::Outline, SwatchSize::Medium, false),
                ("dimmed", DataVariant::Flat, SwatchSize::Medium, true),
            ]
            .into_iter()
            .zip(&palette)
            .map(|((name, variant, size, dim), c)| {
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(
                        ChartSwatch::new(*c)
                            .variant(variant)
                            .size(size)
                            .dimmed(dim)
                            .build(cx),
                    )
                    .child(
                        Text::new(name)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    )
            }),
        );
    DocPage::of("chart-parts")
        .once_ui("data/parts")
        .example(
            Example::new(
                "chart-parts-header-example",
                "ChartHeader",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(header)
                    .child(note(s, cx, "chart-parts", "Press Export, toggle a series or pick a state.")),
            )
            .description("A title, a line under it and an action on the right, as every chart in the kit has.")
            .code(
                r#"ChartHeader::new("traffic-head")
    .title("Traffic")
    .description("Requests per minute, last 24 hours")
    .action(Button::new("export", "Export").variant(ButtonVariant::Outline).build(cx))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "chart-parts-legend-example",
                "ChartLegend",
                col().w_full().gap(t.spacing.s4).child(legend).child(values),
            )
            .description("With on_toggle each entry hides and shows its series; column with values reads as a key.")
            .code(
                r#"let colors = DataTheme::current().palette(t, 4);
ChartLegend::new("legend", [LegendEntry::new("Requests", colors[0]), LegendEntry::new("Errors", colors[1])])
    .hidden(s.hidden.iter().copied())
    .on_toggle(|s: &mut App, _, i| toggle(&mut s.hidden, i))
    .on_hover(|s: &mut App, _, i| s.lit = i)
    .build(cx)
ChartLegend::new("key", [LegendEntry::new("Requests", colors[0]).value("1 204")]).column(true).build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "chart-parts-status-example",
                "ChartStatus",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(status_pick)
                    .child(status),
            )
            .description("Loading, error and empty, centred at the height the plot will take.")
            .code(
                r#"ChartStatus::new("traffic-status")
    .loading(s.loading)
    .error(s.failed)
    .empty(s.rows.is_empty())
    .error_state("The metrics service did not answer. Try again in a minute.")
    .empty_state("No requests in this range")
    .height(140.0)
    .build(cx)"#,
            )
            .note("Loading wins over an error, and an error over empty."),
        )
        .example(
            Example::new("chart-parts-swatch-example", "ChartSwatch", swatches)
                .description("The colour sample of a legend or a tooltip, in the data theme's variant.")
                .code(r#"ChartSwatch::new(color).variant(DataVariant::Outline).size(SwatchSize::Medium).dimmed(false).build(cx)"#),
        )
        .build(s, cx)
}
