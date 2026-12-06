//! Structured streaming [`LogViewer`] (inspired by Red Hat PatternFly `LogViewer`, Datadog,
//! and Kubernetes consoles): severity filter chips (`ALL`, `INFO`, `WARN`, `ERROR`), live text
//! search, timestamps, line numbers, and color-coded log lines.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text, text_field,
};

use crate::choice::Tone;
use crate::look::{Handler, held_surface, hover_surface, pressable, quick, tone_color, tone_tint};

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

/// Severity level of a [`LogEntry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    /// Debug / verbose trace.
    Debug,
    /// Informational event.
    Info,
    /// Recoverable warning.
    Warn,
    /// Error / failure.
    Error,
}

impl LogLevel {
    /// Compact 4–5 char severity tag.
    pub fn tag(self) -> &'static str {
        match self {
            LogLevel::Debug => "Debug",
            LogLevel::Info => "Info",
            LogLevel::Warn => "Warn",
            LogLevel::Error => "Error",
        }
    }

    /// Maps severity to semantic [`Tone`].
    pub fn tone(self) -> Tone {
        match self {
            LogLevel::Debug => Tone::Neutral,
            LogLevel::Info => Tone::Accent,
            LogLevel::Warn => Tone::Warning,
            LogLevel::Error => Tone::Danger,
        }
    }
}

/// One structured entry in a [`LogViewer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// Monospace timestamp string (e.g. `"15:04:12.084"`).
    pub timestamp: String,
    /// Log severity.
    pub level: LogLevel,
    /// Source target / module (e.g. `"weft::metal"`).
    pub target: String,
    /// Log message body.
    pub message: String,
}

impl LogEntry {
    /// Creates a log entry.
    pub fn new(
        timestamp: impl Into<String>,
        level: LogLevel,
        target: impl Into<String>,
        message: impl Into<String>,
    ) -> LogEntry {
        LogEntry {
            timestamp: timestamp.into(),
            level,
            target: target.into(),
            message: message.into(),
        }
    }
}

/// Filters `entries` by optional minimum/exact `level` and case-insensitive `query`.
pub fn filter_logs<'a>(
    entries: &'a [LogEntry],
    level: Option<LogLevel>,
    query: &str,
) -> Vec<(usize, &'a LogEntry)> {
    let q = query.trim().to_ascii_lowercase();
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            if let Some(lvl) = level
                && e.level != lvl
            {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            e.message.to_ascii_lowercase().contains(&q)
                || e.target.to_ascii_lowercase().contains(&q)
                || e.level.tag().to_ascii_lowercase().contains(&q)
        })
        .collect()
}

/// Filterable structured log stream viewer.
pub struct LogViewer<S> {
    key: Key,
    entries: Vec<LogEntry>,
    level: Option<LogLevel>,
    query: String,
    height: f32,
    on_level: Option<Handler<S, Option<LogLevel>>>,
    on_query: Option<Handler<S, String>>,
}

impl<S: 'static> LogViewer<S> {
    /// Creates a log viewer over `entries`.
    pub fn new(key: impl Into<Key>, entries: impl IntoIterator<Item = LogEntry>) -> LogViewer<S> {
        LogViewer {
            key: key.into(),
            entries: entries.into_iter().collect(),
            level: None,
            query: String::new(),
            height: 200.0,
            on_level: None,
            on_query: None,
        }
    }

    /// Sets the active severity filter (`None` shows all levels).
    pub fn level(mut self, level: Option<LogLevel>) -> Self {
        self.level = level;
        self
    }

    /// Sets the active search query string.
    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.query = query.into();
        self
    }

    /// Sets the scrollable log viewport height in logical px (default `200.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(100.0);
        self
    }

    /// Called when the user clicks a severity filter chip.
    pub fn on_level(mut self, f: impl Fn(&mut S, &mut Act, Option<LogLevel>) + 'static) -> Self {
        self.on_level = Some(Rc::new(f));
        self
    }

    /// Called when the search query changes.
    pub fn on_query(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_query = Some(Rc::new(f));
        self
    }

    /// Builds the log viewer element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let matched = filter_logs(&self.entries, self.level, &self.query);

        let mut chips = row().align(Align::Center).gap(4.0);
        let levels = [
            ("all", "All", None),
            ("info", "Info", Some(LogLevel::Info)),
            ("warn", "Warn", Some(LogLevel::Warn)),
            ("err", "Error", Some(LogLevel::Error)),
        ];
        for (slug, lbl, opt) in levels {
            let active = self.level == opt;
            let mut chip = row()
                .key(format!("{key_str}:lvl:{slug}"))
                .role(Role::Button)
                .label(format!("Filter {lbl}"))
                .h(24.0)
                .pad_xy(7.0, 0.0)
                .align(Align::Center)
                .radius(4.0)
                .fill(if active { c.accent } else { c.raised })
                .border(1.0, if active { c.accent } else { c.line })
                .hover_fill(if active {
                    c.accent_hover
                } else {
                    hover_surface(t, c.raised)
                })
                .pressed_fill(if active {
                    c.accent_hover
                } else {
                    held_surface(t, c.raised)
                })
                .animate(quick(t))
                .child(
                    text(lbl)
                        .family(Family::Mono)
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.semibold)
                        .color(if active { c.on_accent } else { c.text_muted }),
                );
            if let Some(cb) = &self.on_level {
                let cb = Rc::clone(cb);
                chip = chip.on_press_with(move |s, a| cb(s, a, opt));
            }
            chips = chips.child(pressable(t, chip, false));
        }

        let search_key = format!("{key_str}:search");
        let focused = cx.is_focused(&search_key);
        let mut input = text_field(search_key)
            .label("Filter logs")
            .value(&self.query)
            .placeholder("Search logs…")
            .font_size(t.text.xs.size)
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .grow(1.0)
            .min_w(0.0);
        if let Some(cb) = self.on_query {
            input = input.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }

        let toolbar = row()
            .w_full()
            .h(36.0)
            .pad_xy(6.0, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .child(chips)
            .child(
                row()
                    .grow(1.0)
                    .min_w(100.0)
                    .h(24.0)
                    .pad_xy(8.0, 0.0)
                    .gap(6.0)
                    .align(Align::Center)
                    .fill(c.page)
                    .border(1.0, if focused { c.accent } else { c.line })
                    .radius(4.0)
                    .child(icon(Builtin::Search).size(11.0).color(c.text_muted).el())
                    .child(input),
            )
            .child(
                text(format!("{}/{}", matched.len(), self.entries.len()))
                    .family(Family::Mono)
                    .font_size(scaled(t, 11.0))
                    .color(c.text_muted)
                    .shrink(0.0),
            );

        let mut list_body = col()
            .w_full()
            .h(self.height)
            .scroll_y()
            .pad_xy(t.spacing.s2, t.spacing.s2)
            .gap(3.0);

        if matched.is_empty() {
            list_body = list_body.child(
                row().w_full().h(self.height - 20.0).center().child(
                    text("No matching log entries")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            for (idx, e) in matched {
                let tone = e.level.tone();
                let lvl_col = tone_color(t, tone);
                list_body = list_body.child(
                    row()
                        .w_full()
                        .pad_xy(6.0, 3.0)
                        .gap(8.0)
                        .align(Align::Center)
                        .radius(4.0)
                        .fill(if e.level == LogLevel::Error {
                            tone_tint(t, Tone::Danger)
                        } else {
                            Color::TRANSPARENT
                        })
                        .child(
                            text(format!("{:>3}", idx + 1))
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_faint)
                                .w(22.0)
                                .shrink(0.0),
                        )
                        .child(
                            text(e.timestamp.clone())
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_muted)
                                .shrink(0.0),
                        )
                        .child(
                            row()
                                .w(44.0)
                                .h(18.0)
                                .shrink(0.0)
                                .radius(3.0)
                                .fill(tone_tint(t, tone))
                                .center()
                                .child(
                                    text(e.level.tag())
                                        .family(Family::Mono)
                                        .font_size(scaled(t, 11.0))
                                        .weight(t.text.weight.semibold)
                                        .color(lvl_col),
                                ),
                        )
                        .child(
                            text(e.target.clone())
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_muted)
                                .shrink(0.0),
                        )
                        .child(
                            text(e.message.clone())
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_strong)
                                .grow(1.0),
                        ),
                );
            }
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Log viewer")
            .w_full()
            .fill(c.page)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(toolbar)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(list_body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_logs_filters_by_level_and_substring() {
        let logs = vec![
            LogEntry::new("10:00:01", LogLevel::Info, "metal", "Pipeline ready"),
            LogEntry::new("10:00:02", LogLevel::Warn, "text", "Fallback font"),
            LogEntry::new("10:00:03", LogLevel::Error, "metal", "Shader timeout"),
        ];
        assert_eq!(filter_logs(&logs, None, "").len(), 3);
        assert_eq!(filter_logs(&logs, Some(LogLevel::Error), "").len(), 1);
        assert_eq!(filter_logs(&logs, None, "metal").len(), 2);
        assert_eq!(filter_logs(&logs, Some(LogLevel::Info), "shader").len(), 0);
    }
}
