//! Structured streaming [`LogViewer`]: severity filter chips, live text search, timestamps, line
//! numbers and colour-coded lines whose text can be selected across lines and copied, with a
//! button on each line that copies it.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, CopySep, Cx, El, Family, Key, Role, col, row, text,
    text_field,
};

use crate::button::{Button, ButtonSize, ButtonVariant, CopyButton};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{Handler, Inset, hover, quick, tone_tint};
use crate::tag::Tag;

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
    copy_label: Option<String>,
    copied: Option<usize>,
    on_copy: Option<Handler<S, usize>>,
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
            copy_label: None,
            copied: None,
            on_copy: None,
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

    /// Gives each line a button, shown while the pointer is on the line, named `words`, that
    /// copies the line as text.
    pub fn copy_label(mut self, words: impl Into<String>) -> Self {
        self.copy_label = Some(words.into());
        self
    }

    /// The entry (its place in the entries, from 0) whose line was just copied: its button
    /// shows a check.
    pub fn copied(mut self, entry: Option<usize>) -> Self {
        self.copied = entry;
        self
    }

    /// Runs with the entry's place after its line was copied.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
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
            let mut chip = Button::new(format!("{key_str}:lvl:{slug}"), lbl)
                .variant(ButtonVariant::Secondary)
                // As high as the search beside it, so both sit at the bar's one inset.
                .size(ButtonSize::Compact)
                .selected(active);
            if let Some(cb) = &self.on_level {
                let cb = Rc::clone(cb);
                chip = chip.on_press(move |s, a| cb(s, a, opt));
            }
            chips = chips.child(chip.build(cx).label(format!("Filter {lbl}")));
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
            .h_full()
            .min_w(0.0);
        if let Some(cb) = self.on_query {
            input = input.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }

        let toolbar = row()
            .w_full()
            .h(36.0)
            .pad_xy(t.spacing.s1, 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .fill(c.sunken)
            .child(chips)
            .child(
                InputShell::new()
                    .size(InputSize::Small)
                    .focused(focused)
                    .leading_icon(Builtin::Search)
                    .child(input)
                    .build(cx)
                    .grow(1.0)
                    .min_w(100.0),
            )
            .child(
                text(format!("{}/{}", matched.len(), self.entries.len()))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .shrink(0.0),
            );

        // The text of the lines can be selected across lines with the pointer and copied
        // (Cmd/Ctrl+C), a line to a line.
        let mut list_body = col()
            .w_full()
            .h(self.height)
            .scroll_y()
            .selectable()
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
            // The copy button sits as far from the end of its line as from its top and bottom,
            // and the line's corners go round it.
            let nest = Inset {
                gap: 2.0,
                radius: t.radii.small,
            };
            for (idx, e) in matched {
                let tone = e.level.tone();
                let rest = if e.level == LogLevel::Error {
                    tone_tint(t, Tone::Danger)
                } else {
                    Color::TRANSPARENT
                };
                let mut line = row()
                    .key(format!("{key_str}:line:{idx}"))
                    .w_full()
                    .min_h(28.0)
                    .pad_xy(6.0, nest.gap)
                    .pad_end(if self.copy_label.is_some() {
                        nest.gap
                    } else {
                        6.0
                    })
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .radius(nest.outer())
                    .fill(rest)
                    .animate(crate::look::quick(t))
                    .hover_fill(if e.level == LogLevel::Error {
                        tone_tint(t, Tone::Danger).mix(c.danger, 0.06)
                    } else {
                        hover(t)
                    })
                    .copy_after(CopySep::Line)
                    .child(
                        text(format!("{:>3}", idx + 1))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .w(22.0)
                            .shrink(0.0)
                            .unselectable(),
                    )
                    .child(
                        text(e.timestamp.clone())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .shrink(0.0),
                    )
                    .child(
                        Tag::new(e.level.tag())
                            .tone(tone)
                            .build(cx)
                            .w(44.0)
                            .justify(weft::Justify::Center),
                    )
                    .child(
                        text(e.target.clone())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .shrink(0.0),
                    )
                    .child(
                        text(e.message.clone())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_strong)
                            .grow(1.0),
                    );
                if let Some(words) = &self.copy_label {
                    let payload = format!(
                        "{} {} {} {}",
                        e.timestamp,
                        e.level.tag(),
                        e.target,
                        e.message
                    );
                    let mut copy = CopyButton::new(
                        format!("{key_str}:copy:{idx}"),
                        words.clone(),
                        payload,
                        self.copied == Some(idx),
                    )
                    .size(ButtonSize::XSmall);
                    if let Some(f) = &self.on_copy {
                        let f = Rc::clone(f);
                        copy = copy.on_copy(move |s, a| f(s, a, idx));
                    }
                    let copy = copy.build(cx).unselectable();
                    line = line.child(if self.copied == Some(idx) {
                        copy
                    } else {
                        copy.show_on_hover().animate(quick(t))
                    });
                }
                list_body = list_body.child(line);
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
            .child(Divider::horizontal().build(cx))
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
