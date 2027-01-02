//! [`CodeBlock`]: the one way to show code. One source or several in tabs, a header with the
//! file's name, the language and a [`CopyButton`], line numbers that select lines, highlighted
//! lines and diff marks, a height it is held to with a button that shows the rest, and a
//! `command` look for a line to type in a terminal.
//!
//! The words (the copy button's name, the tab list's name, "show more" and "show less") are the
//! app's; the language label is the name the highlighter knows the language by.

use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cursor, Cx, El, Family, Key, KeyEvent, Role, col, el, icon, rich,
    row, span, text,
};
use weft_md::highlight::{self, Lang};

use crate::button::{Button, ButtonSize, ButtonVariant, CopyButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::divider::Divider;
use crate::look::{
    Action, Handler, Press, Pressing, disclosure_chevron, held, hover, pressable, quick, scaled,
    tone_color, tone_tint,
};
use crate::segment_track::{Segment, SegmentTrack};

/// The height of one line of code at the default text size, px.
const LINE_H: f32 = 20.0;

/// Inclusive 1-based line range selection (`start..=end`) for [`CodeBlock`] /
/// [`LineNumberGutter`].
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
    /// `extend` is `true`. Selecting the one line that is selected clears it.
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
        let (a, h) = (self.anchor?, self.head?);
        Some((a.min(h), a.max(h)))
    }

    /// Returns `true` when 1-based `line` lies inside the selected range.
    pub fn contains(&self, line: usize) -> bool {
        self.bounds()
            .is_some_and(|(lo, hi)| (lo..=hi).contains(&line))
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

/// What a line of a [`CodeBlock`] is marked as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineMark {
    /// A soft accent highlight (a line the text refers to).
    Highlight,
    /// A line a diff adds (`+`).
    Added,
    /// A line a diff removes (`-`).
    Removed,
}

/// The byte ranges of the lines of `source`, without their line ends. A last line end opens no
/// line; an empty source has none.
pub fn code_lines(source: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if source.is_empty() {
        return out;
    }
    let mut start = 0;
    for raw in source.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        out.push(start..start + line.len());
        start += raw.len() + 1;
    }
    if source.ends_with('\n') {
        out.pop();
    }
    out
}

/// The diff marks a source written as a diff has: a line that starts with `+` is added, one
/// that starts with `-` removed (the `+++` and `---` of a file header are not marks). 1-based.
pub fn diff_marks(source: &str) -> Vec<(usize, LineMark)> {
    code_lines(source)
        .into_iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let line = &source[r];
            if line.starts_with("+++") || line.starts_with("---") {
                None
            } else if line.starts_with('+') {
                Some((i + 1, LineMark::Added))
            } else if line.starts_with('-') {
                Some((i + 1, LineMark::Removed))
            } else {
                None
            }
        })
        .collect()
}

/// A column of line numbers, each of which selects its line when pressed.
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

    /// Called with the pressed 1-based line number; each number is then a button named by it.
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
                .h(scaled(t, LINE_H))
                .align(Align::Center)
                .pad_xy(8.0, 0.0)
                .fill(if selected {
                    c.accent
                        .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.10 })
                } else {
                    Color::TRANSPARENT
                })
                .animate(crate::look::quick(t))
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
            if let Some(f) = &self.on_select {
                let f = Rc::clone(f);
                cell = pressable(
                    t,
                    cell.role(Role::Button)
                        .press(t, Press::Standard)
                        .label(num.to_string())
                        .selected(selected)
                        .on_press_with(move |s, a| f(s, a, num)),
                    false,
                );
            }
            gutter = gutter.child(cell);
        }
        gutter
    }
}

/// One source of a [`CodeBlock`]: a tab when there are several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeTab {
    /// The tab's words (`"Cargo"`, `"main.rs"`).
    pub label: String,
    /// The language, as a code fence names it (`"rust"`, `"sh"`); empty for plain text.
    pub lang: String,
    /// The code.
    pub source: String,
    /// The file's name shown in the header, when it has one.
    pub filename: Option<String>,
}

impl CodeTab {
    /// A tab named `label` with `source` in `lang`.
    pub fn new(
        label: impl Into<String>,
        lang: impl Into<String>,
        source: impl Into<String>,
    ) -> CodeTab {
        CodeTab {
            label: label.into(),
            lang: lang.into(),
            source: source.into(),
            filename: None,
        }
    }

    /// The file's name shown in the header while this tab is shown.
    pub fn filename(mut self, name: impl Into<String>) -> Self {
        self.filename = Some(name.into());
        self
    }
}

/// How the rest of a block held to `max_height` is shown: whether it is, the words of the
/// button, and what pressing it does.
struct Expand<S> {
    expanded: bool,
    more: String,
    less: String,
    on_toggle: Handler<S, bool>,
}

/// Code: one source, or several in tabs. See the module's description.
///
/// Keys: `{key}:tab:{i}` (tabs), `{key}:copy`, `{key}:gutter` and `{key}:gutter:l:{n}`,
/// `{key}:line:{n}`, `{key}:body`, `{key}:expand`.
pub struct CodeBlock<S> {
    key: Key,
    tabs: Vec<CodeTab>,
    active: usize,
    tabs_label: String,
    on_tab: Option<Handler<S, usize>>,
    copy: Option<(String, bool)>,
    copy_from: Option<crate::button::ReadText<S>>,
    on_copy: Option<Action<S>>,
    line_numbers: bool,
    first_line: usize,
    marks: Vec<(RangeInclusive<usize>, LineMark)>,
    diff: bool,
    selection: LineSelection,
    on_select_line: Option<Handler<S, usize>>,
    max_height: Option<f32>,
    expand: Option<Expand<S>>,
    command: Option<String>,
    tone: Tone,
    label: Option<String>,
}

impl<S: 'static> CodeBlock<S> {
    /// One source in `lang` (a code fence's name for it; empty for plain text).
    pub fn new(key: impl Into<Key>, lang: impl Into<String>, source: impl Into<String>) -> Self {
        let key = key.into();
        CodeBlock::with_tabs(key, [CodeTab::new("", lang, source)], 0, "")
    }

    /// Several sources, one shown at a time: `active` is the one shown, `label` names the tab
    /// list for assistive tools. Arrow keys move between the tabs; `on_tab` hears the choice.
    pub fn tabs(
        key: impl Into<Key>,
        label: impl Into<String>,
        tabs: impl IntoIterator<Item = CodeTab>,
        active: usize,
    ) -> Self {
        CodeBlock::with_tabs(key.into(), tabs, active, label)
    }

    fn with_tabs(
        key: Key,
        tabs: impl IntoIterator<Item = CodeTab>,
        active: usize,
        label: impl Into<String>,
    ) -> Self {
        CodeBlock {
            key,
            tabs: tabs.into_iter().collect(),
            active,
            tabs_label: label.into(),
            on_tab: None,
            copy: None,
            copy_from: None,
            on_copy: None,
            line_numbers: false,
            first_line: 1,
            marks: Vec::new(),
            diff: false,
            selection: LineSelection::new(),
            on_select_line: None,
            max_height: None,
            expand: None,
            command: None,
            tone: Tone::Neutral,
            label: None,
        }
    }

    /// The file's name in the header (of the one source, or of every tab that has none).
    pub fn filename(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        for tab in &mut self.tabs {
            tab.filename.get_or_insert_with(|| name.clone());
        }
        self
    }

    /// What the block is called for assistive tools (by default the file's name, or nothing).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Called with the tab that was chosen.
    pub fn on_tab(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_tab = Some(Rc::new(f));
        self
    }

    /// A [`CopyButton`] named `label` in the header, which copies the source shown; `copied`
    /// shows its check.
    pub fn copy(mut self, label: impl Into<String>, copied: bool) -> Self {
        self.copy = Some((label.into(), copied));
        self
    }

    /// The copy button copies what `f` reads from the state when it is pressed, not the source
    /// shown: the whole of a text the block shows only the end of.
    pub fn copy_from(mut self, f: impl Fn(&S) -> String + 'static) -> Self {
        self.copy_from = Some(Rc::new(f));
        self
    }

    /// Called after the copy button copied (to set `copied`, or to announce it).
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Shows the line numbers (off by default).
    pub fn line_numbers(mut self, on: bool) -> Self {
        self.line_numbers = on;
        self
    }

    /// The number the gutter gives the first line, for an excerpt of a longer file (`1` by
    /// default).
    pub fn first_line(mut self, line: usize) -> Self {
        self.first_line = line.max(1);
        self
    }

    /// Highlights 1-based lines `lines` ([`LineMark::Highlight`]).
    pub fn highlight(mut self, lines: RangeInclusive<usize>) -> Self {
        self.marks.push((lines, LineMark::Highlight));
        self
    }

    /// Marks 1-based `line`.
    pub fn mark(mut self, line: usize, mark: LineMark) -> Self {
        self.marks.push((line..=line, mark));
        self
    }

    /// Reads the source as a diff: lines that start with `+` and `-` are marked
    /// ([`diff_marks`]).
    pub fn diff(mut self, on: bool) -> Self {
        self.diff = on;
        self
    }

    /// The selected lines, shown in the gutter, on the lines and as `L4–L8` in the header.
    pub fn selection(mut self, selection: LineSelection) -> Self {
        self.selection = selection;
        self
    }

    /// Called with the 1-based line pressed (on its number, or on the line).
    pub fn on_select_line(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select_line = Some(Rc::new(f));
        self
    }

    /// Holds the code to `px` high; what is below is cut off until the block is expanded.
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = px.is_finite().then_some(px.max(LINE_H));
        self
    }

    /// The button under a block held to `max_height`: `more` while the rest is hidden, `less`
    /// while it is shown (`expanded`), and `f` with the state pressing it asks for.
    pub fn expandable(
        mut self,
        expanded: bool,
        more: impl Into<String>,
        less: impl Into<String>,
        f: impl Fn(&mut S, &mut Act, bool) + 'static,
    ) -> Self {
        self.expand = Some(Expand {
            expanded,
            more: more.into(),
            less: less.into(),
            on_toggle: Rc::new(f),
        });
        self
    }

    /// A command to type: each line after `prompt` (`"$"`; empty for none, which assistive
    /// tools do not hear and a copy leaves out), in one tinted row with the copy button.
    pub fn command(mut self, prompt: impl Into<String>) -> Self {
        self.command = Some(prompt.into());
        self
    }

    /// The tone of a `command` row.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Builds the block.
    pub fn build(mut self, cx: &Cx) -> El<S> {
        let idx = self.active.min(self.tabs.len().saturating_sub(1));
        let tab = self
            .tabs
            .get(idx)
            .cloned()
            .unwrap_or_else(|| CodeTab::new("", "", ""));
        if let Some(prompt) = self.command.take() {
            return self.command_row(cx, &tab, &prompt);
        }
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let lines = code_lines(&tab.source);
        // The mark of each line, of those that are there: a range may name more.
        let mut marks: Vec<Option<LineMark>> = vec![None; lines.len()];
        for (range, mark) in &self.marks {
            let end = (*range.end()).min(lines.len());
            let start = (*range.start()).clamp(1, end + 1);
            marks[start - 1..end].fill(Some(*mark));
        }
        if self.diff {
            for (line, mark) in diff_marks(&tab.source) {
                marks[line - 1] = Some(mark);
            }
        }
        let lang = Lang::from_name(&tab.lang);
        let runs = lang.map(|l| highlight::highlight(l, &tab.source));
        let show_prefix = marks
            .iter()
            .any(|m| matches!(m, Some(LineMark::Added | LineMark::Removed)));

        let mut code_col = col().grow(1.0).min_w(0.0).pad_xy(0.0, 8.0);
        let mut runs_at = 0usize;
        for (i, r) in lines.iter().enumerate() {
            let num = i + 1;
            let selected = self.selection.contains(num);
            let mark = marks[i];
            let dark = t.scheme.is_dark();
            let bg = if selected {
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
            let content = match &runs {
                Some(runs) => {
                    let mut spans = Vec::new();
                    let mut pos = r.start;
                    while runs_at < runs.len() && runs[runs_at].1.end <= r.start {
                        runs_at += 1;
                    }
                    for (kind, run) in &runs[runs_at..] {
                        if run.start >= r.end {
                            break;
                        }
                        let (a, b) = (run.start.max(r.start), run.end.min(r.end));
                        if a > pos {
                            spans.push(span(&tab.source[pos..a]).color(c.text_strong));
                        }
                        if b > a {
                            spans.push(span(&tab.source[a..b]).color(kind.color(t)));
                            pos = b;
                        }
                    }
                    if pos < r.end || spans.is_empty() {
                        spans.push(span(&tab.source[pos..r.end]).color(c.text_strong));
                    }
                    rich(spans)
                }
                None => rich([span(&tab.source[r.clone()]).color(c.text_strong)]),
            }
            .font_size(t.text.sm.size)
            .family(Family::Mono)
            .wrap(false);
            let mut line = row()
                .key(format!("{k}:line:{num}"))
                .w_full()
                .h(scaled(t, LINE_H))
                .align(Align::Center)
                .pad_xy(if show_prefix { 8.0 } else { 12.0 }, 0.0)
                .gap(6.0)
                .fill(bg)
                .animate(quick(t));
            if show_prefix {
                let (sign, ink) = match mark {
                    Some(LineMark::Added) => ("+", c.success),
                    Some(LineMark::Removed) => ("-", c.danger),
                    _ => (" ", c.text_faint),
                };
                line = line.child(
                    text(sign)
                        .w(10.0)
                        .shrink(0.0)
                        .font_size(t.text.sm.size)
                        .family(Family::Mono)
                        .color(ink)
                        .a11y_hidden(true),
                );
            }
            line = line.child(content);
            if let Some(f) = &self.on_select_line {
                let f = Rc::clone(f);
                line = line
                    .animate(crate::look::quick(t))
                    .hover_fill(if selected {
                        bg.with_alpha((bg.a + 0.05).min(1.0))
                    } else {
                        hover(t)
                    })
                    .cursor(Cursor::Pointer)
                    .pressed_fill(held(t))
                    .on_press_with(move |s, a| f(s, a, num));
            }
            code_col = code_col.child(line);
        }

        let mut body = row().w_full().fill(c.raised);
        if self.line_numbers {
            let mut gutter = LineNumberGutter::new(format!("{k}:gutter"), lines.len())
                .start_at(self.first_line)
                .selection(self.selection);
            if let Some(f) = self.on_select_line.clone() {
                gutter = gutter.on_select(move |s, a, line| f(s, a, line));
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
        let expanded = self.expand.as_ref().is_some_and(|e| e.expanded);
        // The height is held on the code and eased on a column around it: an element eases
        // the height its content asks for, which its own `max_h` would hide.
        let body = match self.max_height {
            Some(h) => {
                let body = if expanded { body } else { body.max_h(h).clip() };
                crate::look::eased_height(col().w_full()).child(body)
            }
            None => body,
        }
        .key(format!("{k}:body"));

        let header = self.header(cx, &tab, idx, lang);
        let mut frame = card_frame(t, CardStyle::Panel, col())
            .key(self.key.clone())
            .role(Role::Group)
            .w_full()
            .clip();
        if let Some(name) = self.label.clone().or(tab.filename.clone()) {
            frame = frame.label(name);
        }
        if let Some(h) = header {
            frame = frame.child(h).child(Divider::horizontal().build(cx));
        }
        let panel_label = (self.tabs.len() > 1).then(|| tab.label.clone());
        let body = match panel_label {
            Some(l) => body.role(Role::TabPanel).label(l),
            None => body,
        };
        frame = frame.child(body);
        if let (Some(_), Some(e)) = (self.max_height, self.expand) {
            let next = !e.expanded;
            let f = e.on_toggle;
            let button = Button::new(
                format!("{k}:expand"),
                if e.expanded { e.less } else { e.more },
            )
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::XSmall)
            .on_press(move |s, a| f(s, a, next))
            .expanded(e.expanded)
            .build(cx)
            .controls(format!("{k}:body"))
            .child(disclosure_chevron(e.expanded, 12.0, c.text_muted));
            frame = frame.child(Divider::horizontal().build(cx)).child(
                row()
                    .w_full()
                    .justify(weft::Justify::Center)
                    .pad(4.0)
                    .child(button),
            );
        }
        frame
    }

    /// The header: tabs or the file's name, the selection, the language and the copy button;
    /// `None` when it would hold nothing.
    fn header(&self, cx: &Cx, tab: &CodeTab, idx: usize, lang: Option<Lang>) -> Option<El<S>> {
        let t = cx.theme();
        let c = &t.colors;
        let lang_label = match lang {
            Some(l) => l.label().to_string(),
            None => tab.lang.clone(),
        };
        let tabbed = self.tabs.len() > 1;
        if !tabbed
            && tab.filename.is_none()
            && self.copy.is_none()
            && lang_label.is_empty()
            && self.selection.label().is_none()
        {
            return None;
        }
        let mut header = row()
            .w_full()
            .h(36.0)
            .align(Align::Center)
            .gap(8.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                // A copy button sits one inset in; words keep as far from the edge as the icon.
                right: if self.copy.is_some() { 4.0 } else { 10.0 },
                bottom: 0.0,
                left: 10.0,
            })
            .fill(c.sunken)
            .child(icon(Builtin::CodeXml).size(14.0).color(c.text_muted).el());
        if tabbed {
            header = header.child(self.tab_strip(cx, idx));
        }
        if let Some(name) = &tab.filename {
            header = header.child(
                text(name.clone())
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .max_lines(1)
                    .tooltip_when_cut(),
            );
        }
        if let Some(sel) = self.selection.label() {
            header = header.child(
                row()
                    .pad_xy(6.0, 2.0)
                    .radius(t.radii.small)
                    .fill(
                        c.accent
                            .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.10 }),
                    )
                    .child(
                        text(sel)
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .color(c.text_strong),
                    ),
            );
        }
        header = header.child(el().grow(1.0));
        if !lang_label.is_empty() {
            header = header.child(
                text(lang_label)
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .color(c.text_muted),
            );
        }
        if let Some(b) = self.copy_button(cx, &tab.source) {
            header = header.child(b);
        }
        Some(header)
    }

    fn copy_button(&self, cx: &Cx, payload: &str) -> Option<El<S>> {
        let (label, copied) = self.copy.clone()?;
        let key = format!("{}:copy", self.key.as_str());
        let mut b = match self.copy_from.clone() {
            Some(f) => {
                CopyButton::new(key, label, String::new(), copied).payload_from(move |s| f(s))
            }
            None => CopyButton::new(key, label, payload, copied),
        };
        if let Some(f) = self.on_copy.clone() {
            b = b.on_copy(move |s, a| f(s, a));
        }
        Some(b.build(cx))
    }

    fn tab_strip(&self, cx: &Cx, idx: usize) -> El<S> {
        let k = self.key.as_str().to_string();
        let mut track = SegmentTrack::new(format!("{k}:tabs"), self.tabs_label.clone())
            .role(Role::TabList)
            .size(ButtonSize::Compact)
            .equal(false)
            .selected(Some(idx));
        for tab in &self.tabs {
            track = track.segment(Segment::new(tab.label.clone()));
        }
        let mut strip = track.build_with(cx, |i, cell| {
            let mut cell = cell
                .key(format!("{k}:tab:{i}"))
                .role(Role::Tab)
                .label(self.tabs[i].label.clone())
                .selected(i == idx)
                .controls(format!("{k}:body"))
                .focusable();
            if let Some(f) = self.on_tab.clone() {
                cell = cell.on_press_with(move |s, a| f(s, a, i));
            }
            cell
        });
        let choices: Vec<Choice> = self
            .tabs
            .iter()
            .map(|t| Choice::new(t.label.clone()))
            .collect();
        let from = (0..self.tabs.len())
            .find(|i| cx.is_focused(&format!("{k}:tab:{i}")))
            .unwrap_or(idx);
        let on_tab = self.on_tab.clone();
        strip = strip.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
            let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                return false;
            };
            let Some(to) = reach(&choices, Some(from), mv) else {
                return false;
            };
            if let Some(f) = &on_tab {
                f(s, a, to);
            }
            a.focus(format!("{k}:tab:{to}"));
            true
        });
        strip
    }

    /// The `command` look: a tinted row of the lines after their prompt, and the copy button.
    fn command_row(&self, cx: &Cx, tab: &CodeTab, prompt: &str) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (bg, line, prompt_ink) = match self.tone {
            Tone::Neutral => (c.sunken, c.line, c.text_muted),
            tone => (
                tone_tint(t, tone),
                tone_color(t, tone).with_alpha(0.45),
                tone_color(t, tone),
            ),
        };
        let lines = code_lines(&tab.source);
        let mut body = col().grow(1.0).min_w(0.0).gap(4.0);
        for r in &lines {
            let mut l = row().align(Align::Center).gap(8.0);
            if !prompt.is_empty() {
                l = l.child(
                    text(prompt.to_string())
                        .family(Family::Mono)
                        .font_size(t.text.sm.size)
                        .color(prompt_ink)
                        .shrink(0.0)
                        .unselectable()
                        .a11y_hidden(true),
                );
            }
            body = body.child(
                l.child(
                    text(tab.source[r.clone()].to_string())
                        .family(Family::Mono)
                        .font_size(t.text.sm.size)
                        .color(c.text_strong)
                        .wrap(false),
                ),
            );
        }
        let multi = lines.len() > 1;
        let pad_v = if multi { 8.0 } else { 5.0 };
        let mut out = row()
            .key(self.key.clone())
            .role(Role::Group)
            .w_full()
            .min_h(40.0)
            .pad_edges(weft::Edges {
                top: pad_v,
                right: pad_v,
                bottom: pad_v,
                left: 12.0,
            })
            .gap(t.spacing.s2)
            .align(if multi { Align::Start } else { Align::Center })
            .fill(bg)
            .border(1.0, line)
            .radius(t.radii.medium)
            .child(body.scroll_x().hide_bar_x());
        if let Some(l) = &self.label {
            out = out.label(l.clone());
        }
        let payload = lines
            .iter()
            .map(|r| &tab.source[r.clone()])
            .collect::<Vec<_>>()
            .join("\n");
        if let Some(b) = self.copy_button(cx, &payload) {
            out = out.child(b);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_drop_their_ends_and_a_last_newline_opens_none() {
        let src = "a\r\nbc\n\nd\n";
        let lines: Vec<_> = code_lines(src).into_iter().map(|r| &src[r]).collect();
        assert_eq!(lines, ["a", "bc", "", "d"]);
        assert!(code_lines("").is_empty());
        assert_eq!(code_lines("x").len(), 1);
    }

    #[test]
    fn a_diff_marks_its_lines_but_not_its_file_header() {
        let src = "--- a.rs\n+++ b.rs\n keep\n-old\n+new\n";
        assert_eq!(
            diff_marks(src),
            [(4, LineMark::Removed), (5, LineMark::Added)]
        );
    }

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
