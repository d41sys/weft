//! Standalone syntax-highlighted [`CodeView`], reusable [`LineNumberGutter`], and clickable
//! [`LineSelection`] (click line `L4`, or select ranges `L4..=L8`).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, rich, row, span, text,
};
use weft_md::highlight::{self, Lang};

use crate::button::CopyButton;
use crate::card::{CardStyle, card_frame};
use crate::divider::Divider;
use crate::look::{Handler, held, hover, pressable, quick};

/// Inclusive 1-based line range selection (`start..=end`) for [`CodeView`] / [`LineNumberGutter`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineSelection {
    anchor: Option<usize>,
    head: Option<usize>,
}

impl LineSelection {
    /// Creates an empty line selection.
    pub fn new() -> LineSelection {
        LineSelection::default()
    }

    /// Creates a pre-selected inclusive 1-based range (`start..=end`).
    pub fn range(start: usize, end: usize) -> LineSelection {
        LineSelection {
            anchor: Some(start.max(1)),
            head: Some(end.max(1)),
        }
    }

    /// Selects a single 1-based line, or extends the range from the existing anchor when
    /// `extend` is `true`.
    pub fn select(&mut self, line: usize, extend: bool) {
        let line = line.max(1);
        if extend && self.anchor.is_some() {
            self.head = Some(line);
        } else if self.anchor == Some(line) && self.head == Some(line) {
            self.clear();
        } else {
            self.anchor = Some(line);
            self.head = Some(line);
        }
    }

    /// Clears the selection.
    pub fn clear(&mut self) {
        self.anchor = None;
        self.head = None;
    }

    /// Returns the normalized `(low, high)` 1-based inclusive line range, if any.
    pub fn bounds(&self) -> Option<(usize, usize)> {
        let (a, b) = (self.anchor?, self.head?);
        Some((a.min(b), a.max(b)))
    }

    /// Returns `true` when 1-based `line` lies inside the selected range.
    pub fn contains(&self, line: usize) -> bool {
        self.bounds()
            .is_some_and(|(lo, hi)| line >= lo && line <= hi)
    }

    /// Formats the selection as `"L4"` or `"L4–L8"`.
    pub fn label(&self) -> Option<String> {
        let (lo, hi) = self.bounds()?;
        Some(if lo == hi {
            format!("L{lo}")
        } else {
            format!("L{lo}–L{hi}")
        })
    }
}

/// Optional per-line semantic highlight kind inside a [`CodeView`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineMark {
    /// Soft accent highlight (e.g. active breakpoint or referenced line).
    Highlight,
    /// Diff-added green tint (`+`).
    Added,
    /// Diff-removed red tint (`-`).
    Removed,
}

/// Reusable monospace line-number gutter supporting click-to-select line numbers.
pub struct LineNumberGutter<S> {
    key: Key,
    lines: usize,
    start_at: usize,
    selection: LineSelection,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> LineNumberGutter<S> {
    /// Creates a line-number gutter with `lines` rows starting at `1`.
    pub fn new(key: impl Into<Key>, lines: usize) -> LineNumberGutter<S> {
        LineNumberGutter {
            key: key.into(),
            lines: lines.max(1),
            start_at: 1,
            selection: LineSelection::new(),
            on_select: None,
        }
    }

    /// Sets the starting 1-based line number.
    pub fn start_at(mut self, line: usize) -> Self {
        self.start_at = line.max(1);
        self
    }

    /// Highlights line numbers contained in `selection`.
    pub fn selection(mut self, selection: LineSelection) -> Self {
        self.selection = selection;
        self
    }

    /// Called with the clicked 1-based line number.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the line-number gutter column.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let max_n = self.start_at + self.lines.saturating_sub(1);
        let width = ((max_n.to_string().len() as f32) * 8.0 + 18.0).max(36.0);

        let mut gutter = col()
            .key(self.key.clone())
            .w(width)
            .shrink(0.0)
            .pad_xy(0.0, 8.0)
            .fill(c.sunken);

        for offset in 0..self.lines {
            let num = self.start_at + offset;
            let selected = self.selection.contains(num);
            let mut cell = row()
                .key(format!("{}:l:{num}", self.key))
                .w_full()
                .h(20.0)
                .align(Align::Center)
                .pad_xy(8.0, 0.0)
                .fill(if selected {
                    c.accent
                        .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.10 })
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(hover(t))
                .child(el().grow(1.0))
                .child(
                    text(num.to_string())
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .color(if selected {
                            c.text_strong
                        } else {
                            c.text_muted
                        }),
                );
            if let Some(ref on_select) = self.on_select {
                let f = Rc::clone(on_select);
                cell = pressable(
                    t,
                    cell.role(Role::Button)
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .label(format!("Select line {num}"))
                        .on_press_with(move |s, a| f(s, a, num)),
                    false,
                );
            }
            gutter = gutter.child(cell);
        }

        gutter
    }
}

/// Read-only syntax-styled code block with filename header, language badge, copy button,
/// clickable [`LineNumberGutter`], line selection, and optional line diff marks.
pub struct CodeView<S> {
    key: Key,
    filename: Option<String>,
    language: Option<String>,
    source: String,
    selection: LineSelection,
    marks: Vec<(usize, LineMark)>,
    copied: bool,
    line_numbers: bool,
    embedded: bool,
    highlight: bool,
    on_select_line: Option<Handler<S, usize>>,
    on_copy: Option<crate::look::Action<S>>,
}

impl<S: 'static> CodeView<S> {
    /// Creates a code view displaying `source`.
    pub fn new(key: impl Into<Key>, source: impl Into<String>) -> CodeView<S> {
        CodeView {
            key: key.into(),
            filename: None,
            language: None,
            source: source.into(),
            selection: LineSelection::new(),
            marks: Vec::new(),
            copied: false,
            line_numbers: true,
            embedded: false,
            highlight: false,
            on_select_line: None,
            on_copy: None,
        }
    }

    /// Sets the header filename (e.g. `"kit/src/knob.rs"`).
    pub fn filename(mut self, name: impl Into<String>) -> Self {
        self.filename = Some(name.into());
        self
    }

    /// Sets a language label pill in the header (e.g. `"Rust"`).
    pub fn language(mut self, lang: impl Into<String>) -> Self {
        self.language = Some(lang.into());
        self
    }

    /// Sets the active 1-based line selection.
    pub fn selection(mut self, sel: LineSelection) -> Self {
        self.selection = sel;
        self
    }

    /// Highlights a specific 1-based line with [`LineMark`].
    pub fn mark_line(mut self, line: usize, mark: LineMark) -> Self {
        self.marks.push((line, mark));
        self
    }

    /// Shows the copied checkmark state on the header copy button.
    pub fn copied(mut self, on: bool) -> Self {
        self.copied = on;
        self
    }

    /// Toggles the [`LineNumberGutter`] column (enabled by default).
    pub fn line_numbers(mut self, show: bool) -> Self {
        self.line_numbers = show;
        self
    }

    /// Omits the outer border, rounded shell, and built-in header bar when `true` so the code
    /// pane embeds cleanly inside composite containers such as [`crate::CodeTabs`].
    pub fn embedded(mut self, embedded: bool) -> Self {
        self.embedded = embedded;
        self
    }

    /// Enables syntax highlighting using [`Self::language`] when recognized by `weft_md::highlight`.
    pub fn highlight(mut self, on: bool) -> Self {
        self.highlight = on;
        self
    }

    /// Called with the clicked 1-based line number.
    pub fn on_select_line(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select_line = Some(Rc::new(f));
        self
    }

    /// Called when the header copy button is pressed.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the code view element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();

        let mut line_slices: Vec<(usize, usize, &str)> = Vec::new();
        let mut offset = 0usize;
        for raw in self.source.split('\n') {
            let trimmed = raw.strip_suffix('\r').unwrap_or(raw);
            let end = offset + trimmed.len();
            line_slices.push((offset, end, trimmed));
            offset += raw.len() + 1;
        }
        if self.source.ends_with('\n') && line_slices.len() > 1 {
            line_slices.pop();
        }
        if self.source.is_empty() {
            line_slices.clear();
        }
        let line_count = line_slices.len().max(1);

        let highlight_runs = if self.highlight {
            self.language
                .as_deref()
                .and_then(Lang::from_name)
                .map(|lang| highlight::highlight(lang, &self.source))
        } else {
            None
        };

        let show_prefix = !self.embedded || !self.marks.is_empty();
        let mut code_col = col().grow(1.0).min_w(0.0).pad_xy(0.0, 8.0);
        for (i, &(line_start, line_end, line_text)) in line_slices.iter().enumerate() {
            let num = i + 1;
            let selected = self.selection.contains(num);
            let mark = self.marks.iter().find(|(n, _)| *n == num).map(|(_, m)| *m);
            let row_bg = if selected {
                c.accent.with_alpha(if dark { 0.14 } else { 0.08 })
            } else {
                match mark {
                    Some(LineMark::Highlight) => {
                        c.accent.with_alpha(if dark { 0.10 } else { 0.06 })
                    }
                    Some(LineMark::Added) => c.success.with_alpha(if dark { 0.14 } else { 0.10 }),
                    Some(LineMark::Removed) => c.danger.with_alpha(if dark { 0.14 } else { 0.10 }),
                    None => Color::TRANSPARENT,
                }
            };
            let prefix = match mark {
                Some(LineMark::Added) => ("+", c.success),
                Some(LineMark::Removed) => ("-", c.danger),
                _ => (" ", c.text_faint),
            };
            let content: El<S> = if let Some(ref runs) = highlight_runs {
                let mut spans = Vec::new();
                let mut pos = line_start;
                for (kind, r) in runs {
                    if r.end <= line_start {
                        continue;
                    }
                    if r.start >= line_end {
                        break;
                    }
                    let seg_start = r.start.max(line_start);
                    let seg_end = r.end.min(line_end);
                    if seg_start > pos {
                        spans.push(span(&self.source[pos..seg_start]).color(c.text_strong));
                    }
                    if seg_end > seg_start {
                        spans.push(span(&self.source[seg_start..seg_end]).color(kind.color(t)));
                        pos = seg_end;
                    }
                }
                if pos < line_end {
                    spans.push(span(&self.source[pos..line_end]).color(c.text_strong));
                }
                if spans.is_empty() {
                    spans.push(span("").color(c.text_strong));
                }
                rich(spans)
                    .font_size(t.text.sm.size)
                    .family(Family::Mono)
                    .wrap(false)
            } else {
                text(line_text)
                    .font_size(t.text.sm.size)
                    .family(Family::Mono)
                    .color(c.text_strong)
                    .wrap(false)
            };

            let mut line_row = row()
                .w_full()
                .h(20.0)
                .align(Align::Center)
                .pad_xy(if show_prefix { 8.0 } else { 12.0 }, 0.0)
                .gap(6.0)
                .fill(row_bg)
                .hover_fill(if selected { row_bg } else { hover(t) })
                .animate(quick(t));
            if show_prefix {
                line_row = line_row.child(
                    text(prefix.0)
                        .w(10.0)
                        .shrink(0.0)
                        .font_size(t.text.sm.size)
                        .family(Family::Mono)
                        .color(prefix.1),
                );
            }
            line_row = line_row.child(content);
            if let Some(ref cb) = self.on_select_line {
                let f = Rc::clone(cb);
                line_row = line_row
                    .cursor(weft::Cursor::Pointer)
                    .pressed_fill(held(t))
                    .on_press_with(move |s, a| f(s, a, num));
            }
            code_col = code_col.child(line_row);
        }

        let mut body = row().w_full();
        if self.line_numbers {
            let mut gutter = LineNumberGutter::new(format!("{}:gutter", self.key), line_count)
                .selection(self.selection);
            if let Some(cb) = self.on_select_line {
                gutter = gutter.on_select(move |s, a, line| cb(s, a, line));
            }
            body = body
                .child(gutter.build(cx))
                .child(Divider::vertical().build(cx));
        }
        body = body.child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .scroll_x()
                .hide_bar_x()
                .child(code_col),
        );

        if self.embedded {
            return body.key(self.key).fill(c.raised);
        }

        let mut header = row()
            .w_full()
            .h(36.0)
            .align(Align::Center)
            .gap(8.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 4.0,
                bottom: 0.0,
                left: 10.0,
            })
            .fill(c.sunken)
            .child(icon(Builtin::CodeXml).size(14.0).color(c.text_muted).el());

        if let Some(name) = self.filename {
            header = header.child(
                text(name)
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
        }
        if let Some(sel_lbl) = self.selection.label() {
            header = header.child(
                row()
                    .pad_xy(6.0, 2.0)
                    .radius(t.radii.small)
                    .fill(c.accent.with_alpha(if dark { 0.16 } else { 0.10 }))
                    .child(
                        text(sel_lbl)
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .color(c.text_strong),
                    ),
            );
        }
        header = header.child(el().grow(1.0));
        if let Some(lang) = self.language {
            header = header.child(
                text(lang)
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .color(c.text_muted),
            );
        }

        let mut copy_btn = CopyButton::new(
            format!("{}:copy", self.key),
            "Copy code",
            self.source.clone(),
            self.copied,
        );
        if let Some(cb) = self.on_copy {
            copy_btn = copy_btn.on_copy(move |s, a| cb(s, a));
        }
        header = header.child(copy_btn.build(cx));

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Group)
            .w_full()
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::LineSelection;

    #[test]
    fn line_selection_clicks_extends_and_toggles_off() {
        let mut sel = LineSelection::new();
        sel.select(4, false);
        assert_eq!(sel.label().as_deref(), Some("L4"));
        sel.select(8, true);
        assert_eq!(sel.label().as_deref(), Some("L4–L8"));
        assert!(sel.contains(6));
        assert!(!sel.contains(9));
        sel.select(4, false);
        sel.select(4, false);
        assert_eq!(sel.bounds(), None);
    }
}
