//! [`RichTextEditor`]: a Markdown source editor with a formatting toolbar
//! ([`RichTextToolbar`]) and a live preview, side by side or behind a Write / Preview switch.
//!
//! The text is Markdown. A toolbar action wraps or unwraps the selection (`**bold**`, `_italic_`,
//! `~~struck~~`, `` `code` ``, `[link]()`) or adds or removes a line prefix (`#` headings, `>`
//! quotes, `-` lists) on every line the selection touches; the toolbar lights the formats that
//! hold around the caret. Cmd+B, Cmd+I and Cmd+K run through the app's
//! [`Shortcuts`](weft::Shortcuts) table ([`RichTextEditor::shortcuts`]).
//!
//! The editor is not WYSIWYG: core's editable text is plain text with atomic marks and has no
//! styled runs, so bold cannot be drawn bold while it is typed. A WYSIWYG editor needs an
//! attributed-span text model in `weft-edit` and core's fields first; the source and the
//! preview here are what can be built without it.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, El, FieldSelection, Icon, Key, Nav, Role, Shortcuts, col, row,
    text_area,
};
use weft_md::Markdown;

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::divider::Divider;
use crate::glyphs::Glyph;
use crate::look::{Handler, input_font_size};
use crate::segmented::Segmented;

/// A formatting action of the toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RichAction {
    /// `**bold**`.
    Bold,
    /// `_italic_`.
    Italic,
    /// `~~struck~~`.
    Strike,
    /// `` `code` ``.
    Code,
    /// `[words](address)`.
    Link,
    /// `#`, `##`, `###`, then none: each press is the next level.
    Heading,
    /// `> ` before each line.
    Quote,
    /// `- ` before each line.
    List,
}

impl RichAction {
    /// The part of the toolbar button's key that names the action.
    fn slug(self) -> &'static str {
        match self {
            RichAction::Bold => "bold",
            RichAction::Italic => "italic",
            RichAction::Strike => "strike",
            RichAction::Code => "code",
            RichAction::Link => "link",
            RichAction::Heading => "heading",
            RichAction::Quote => "quote",
            RichAction::List => "list",
        }
    }

    /// The marker an inline action wraps the selection in.
    fn marker(self) -> Option<&'static str> {
        match self {
            RichAction::Bold => Some("**"),
            RichAction::Italic => Some("_"),
            RichAction::Strike => Some("~~"),
            RichAction::Code => Some("`"),
            _ => None,
        }
    }

    /// Whether it changes the start of lines rather than the selection.
    fn is_block(self) -> bool {
        matches!(
            self,
            RichAction::Heading | RichAction::Quote | RichAction::List
        )
    }

    fn icon(self) -> Icon {
        match self {
            RichAction::Bold => Glyph::Bold.into(),
            RichAction::Italic => Glyph::Italic.into(),
            RichAction::Strike => Glyph::Strike.into(),
            RichAction::Code => Builtin::CodeXml.into(),
            RichAction::Link => Glyph::Link.into(),
            RichAction::Heading => Glyph::Heading.into(),
            RichAction::Quote => Glyph::Quote.into(),
            RichAction::List => Glyph::List.into(),
        }
    }
}

/// The formats that hold around the caret (or across the selection).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RichFormat {
    /// Inside `**…**`.
    pub bold: bool,
    /// Inside `_…_`.
    pub italic: bool,
    /// Inside `~~…~~`.
    pub strike: bool,
    /// Inside `` `…` ``.
    pub code: bool,
    /// Inside `[…](…)`.
    pub link: bool,
    /// The line's heading level (0 for none).
    pub heading: u8,
    /// The line is quoted.
    pub quote: bool,
    /// The line is a list item.
    pub list: bool,
}

impl RichFormat {
    /// Whether `action`'s format holds.
    pub fn has(&self, action: RichAction) -> bool {
        match action {
            RichAction::Bold => self.bold,
            RichAction::Italic => self.italic,
            RichAction::Strike => self.strike,
            RichAction::Code => self.code,
            RichAction::Link => self.link,
            RichAction::Heading => self.heading > 0,
            RichAction::Quote => self.quote,
            RichAction::List => self.list,
        }
    }
}

/// `at` moved back to the nearest char boundary of `text` at or before it, within the text.
fn floor(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The start of the line `at` is on.
fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// The end of the line `at` is on (before its newline).
fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// The places `marker` begins on the line `[start, end)`, left to right, not overlapping, and
/// skipping what is inside code spans (unless the marker is the code span's own).
fn markers(text: &str, start: usize, end: usize, marker: &str) -> Vec<usize> {
    let line = &text[start..end];
    let mut out = Vec::new();
    let mut in_code = false;
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        if marker != "`" && rest.starts_with('`') {
            in_code = !in_code;
            i += 1;
            continue;
        }
        if !in_code && rest.starts_with(marker) {
            // `**` is not two italics and `_` inside a word is not a marker.
            out.push(start + i);
            i += marker.len();
            continue;
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    out
}

/// The markers around `[from, to)` that make the run it is in: the last one that ends at or
/// before `from` with an odd count up to it, and the first that begins at or after `to`.
fn enclosing(text: &str, from: usize, to: usize, marker: &str) -> Option<(usize, usize)> {
    let (start, end) = (line_start(text, from), line_end(text, from));
    if to > end {
        return None;
    }
    let all = markers(text, start, end, marker);
    let before: Vec<usize> = all
        .iter()
        .copied()
        .filter(|&m| m + marker.len() <= from)
        .collect();
    if before.len().is_multiple_of(2) {
        return None;
    }
    let open = *before.last()?;
    let close = all.iter().copied().find(|&m| m >= to)?;
    Some((open, close))
}

/// The link `[label](address)` around `[from, to)`: where its `[` and its `)` are, and where
/// its `](` is.
fn enclosing_link(text: &str, from: usize, to: usize) -> Option<(usize, usize, usize)> {
    let (start, end) = (line_start(text, from), line_end(text, from));
    if to > end {
        return None;
    }
    let open = start + text[start..from].rfind('[')?;
    if text[open + 1..from].contains(']') {
        return None;
    }
    let mid = to + text[to..end].find("](")?;
    if text[to..mid].contains('[') {
        return None;
    }
    let close = mid + 2 + text[mid + 2..end].find(')')?;
    Some((open, mid, close))
}

/// The heading level of a line (`#` to `######` and a space), and the length of the prefix.
fn heading_of(line: &str) -> (u8, usize) {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        (hashes as u8, hashes + 1)
    } else {
        (0, 0)
    }
}

/// The length of a list item's prefix (`- `, `* ` or `+ `) on a line, 0 when it is none.
fn list_of(line: &str) -> usize {
    if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ") {
        2
    } else {
        0
    }
}

/// The length of a quote's prefix (`> ` or `>`) on a line, 0 when it is none.
fn quote_of(line: &str) -> usize {
    if line.starts_with("> ") {
        2
    } else if line.starts_with('>') {
        1
    } else {
        0
    }
}

/// The formats that hold for the selection `[from, to)` of `text` (byte offsets, in either
/// order).
pub fn rich_format(text: &str, from: usize, to: usize) -> RichFormat {
    let (from, to) = (floor(text, from.min(to)), floor(text, from.max(to)));
    let line = &text[line_start(text, from)..line_end(text, from)];
    let inline = |m: &str| enclosing(text, from, to, m).is_some();
    RichFormat {
        bold: inline("**"),
        italic: inline("_"),
        strike: inline("~~"),
        code: inline("`"),
        link: enclosing_link(text, from, to).is_some(),
        heading: heading_of(line).0,
        quote: quote_of(line) > 0,
        list: list_of(line) > 0,
    }
}

/// One change of a text: at `at`, `cut` bytes go and `put` comes.
struct Edit {
    at: usize,
    cut: usize,
    put: String,
}

/// `text` with `edits` (in order, not overlapping) made, and `points` moved with them.
fn apply_edits(text: &str, edits: &[Edit], points: [usize; 2]) -> (String, [usize; 2]) {
    let mut out = String::with_capacity(text.len() + 16);
    let mut last = 0;
    for e in edits {
        out.push_str(&text[last..e.at]);
        out.push_str(&e.put);
        last = e.at + e.cut;
    }
    out.push_str(&text[last..]);
    let moved = points.map(|p| {
        let mut shift: isize = 0;
        for e in edits {
            if e.at + e.cut <= p {
                shift += e.put.len() as isize - e.cut as isize;
            } else if e.at < p {
                // Inside what was cut: to the end of what came in its place.
                return (e.at as isize + shift + e.put.len() as isize) as usize;
            }
        }
        (p as isize + shift) as usize
    });
    (out, moved)
}

/// `text` with `action` done to the selection `[from, to)`, and the selection after it (byte
/// offsets, `from <= to`).
pub fn apply_rich_action(
    text: &str,
    from: usize,
    to: usize,
    action: RichAction,
) -> (String, usize, usize) {
    let (from, to) = (floor(text, from.min(to)), floor(text, from.max(to)));
    let edits = if let Some(m) = action.marker() {
        inline_edits(text, from, to, m)
    } else if action == RichAction::Link {
        link_edits(text, from, to)
    } else {
        block_edits(text, from, to, action)
    };
    let (out, [a, b]) = apply_edits(text, &edits.0, [from, to]);
    match edits.1 {
        Some((a, b)) => (out, a, b),
        None => (out, a, b),
    }
}

type Edits = (Vec<Edit>, Option<(usize, usize)>);

/// Wraps or unwraps `[from, to)` in `m`; a caret outside a run gets an empty pair with the
/// caret between.
fn inline_edits(text: &str, from: usize, to: usize, m: &str) -> Edits {
    let cut = |at: usize| Edit {
        at,
        cut: m.len(),
        put: String::new(),
    };
    let put = |at: usize| Edit {
        at,
        cut: 0,
        put: m.to_string(),
    };
    if let Some((open, close)) = enclosing(text, from, to, m) {
        return (vec![cut(open), cut(close)], None);
    }
    let sel = &text[from..to];
    if sel.len() >= 2 * m.len() && sel.starts_with(m) && sel.ends_with(m) {
        return (
            vec![cut(from), cut(to - m.len())],
            Some((from, to - 2 * m.len())),
        );
    }
    if from == to {
        let at = from + m.len();
        return (
            vec![Edit {
                at: from,
                cut: 0,
                put: m.repeat(2),
            }],
            Some((at, at)),
        );
    }
    (
        vec![put(from), put(to)],
        Some((from + m.len(), to + m.len())),
    )
}

/// Turns `[from, to)` into `[words]()` with the caret in the parentheses, or a link around it
/// back into its words.
fn link_edits(text: &str, from: usize, to: usize) -> Edits {
    if let Some((open, mid, close)) = enclosing_link(text, from, to) {
        let edits = vec![
            Edit {
                at: open,
                cut: 1,
                put: String::new(),
            },
            Edit {
                at: mid,
                cut: close + 1 - mid,
                put: String::new(),
            },
        ];
        return (edits, Some((open, mid - 1)));
    }
    let caret = to + 3;
    (
        vec![
            Edit {
                at: from,
                cut: 0,
                put: "[".into(),
            },
            Edit {
                at: to,
                cut: 0,
                put: "]()".into(),
            },
        ],
        Some((caret, caret)),
    )
}

/// Adds or removes `action`'s prefix on every line `[from, to]` touches.
fn block_edits(text: &str, from: usize, to: usize, action: RichAction) -> Edits {
    let mut starts = vec![line_start(text, from)];
    let mut at = starts[0];
    while let Some(nl) = text[at..].find('\n').map(|i| at + i) {
        if nl >= to {
            break;
        }
        at = nl + 1;
        starts.push(at);
    }
    let line = |s: usize| &text[s..line_end(text, s)];
    let edits = match action {
        RichAction::Heading => {
            let level = (heading_of(line(starts[0])).0 + 1) % 4;
            let put = if level == 0 {
                String::new()
            } else {
                format!("{} ", "#".repeat(level as usize))
            };
            starts
                .iter()
                .map(|&s| Edit {
                    at: s,
                    cut: heading_of(line(s)).1,
                    put: put.clone(),
                })
                .collect()
        }
        _ => {
            let (prefix, of): (&str, fn(&str) -> usize) = if action == RichAction::Quote {
                ("> ", quote_of)
            } else {
                ("- ", list_of)
            };
            let all = starts.iter().all(|&s| of(line(s)) > 0);
            starts
                .iter()
                .filter_map(|&s| {
                    let have = of(line(s));
                    match (all, have) {
                        (true, n) => Some(Edit {
                            at: s,
                            cut: n,
                            put: String::new(),
                        }),
                        (false, 0) => Some(Edit {
                            at: s,
                            cut: 0,
                            put: prefix.into(),
                        }),
                        (false, _) => None,
                    }
                })
                .collect()
        }
    };
    (edits, None)
}

/// The text of a [`RichTextEditor`] and what the editor remembers of it: the selection, whether
/// the source has the focus, and whether the preview is showing. The app keeps it in its state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RichTextModel {
    text: String,
    anchor: usize,
    head: usize,
    focused: bool,
    preview: bool,
}

impl RichTextModel {
    /// A model holding `text` (Markdown), with the caret at its end.
    pub fn new(text: impl Into<String>) -> RichTextModel {
        let text = text.into();
        let end = text.len();
        RichTextModel {
            text,
            anchor: end,
            head: end,
            ..RichTextModel::default()
        }
    }

    /// The Markdown text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the text (the selection is kept inside it).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.anchor = floor(&self.text, self.anchor);
        self.head = floor(&self.text, self.head);
    }

    /// The selection, start first (byte offsets).
    pub fn selection(&self) -> (usize, usize) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    /// Takes the selection the source reports.
    pub fn select(&mut self, sel: FieldSelection) {
        self.anchor = floor(&self.text, sel.anchor);
        self.head = floor(&self.text, sel.head);
    }

    /// The formats that hold around the selection.
    pub fn format(&self) -> RichFormat {
        let (a, b) = self.selection();
        rich_format(&self.text, a, b)
    }

    /// Does `action` to the text at the selection; the new selection, start first.
    pub fn apply(&mut self, action: RichAction) -> (usize, usize) {
        let (a, b) = self.selection();
        let (text, a, b) = apply_rich_action(&self.text, a, b, action);
        self.text = text;
        self.anchor = a;
        self.head = b;
        (a, b)
    }

    /// Whether the source has the focus.
    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Whether the preview shows (in place of the source, in the switched layout).
    pub fn showing_preview(&self) -> bool {
        self.preview
    }

    /// Shows the preview (`true`) or the source.
    pub fn set_preview(&mut self, on: bool) {
        self.preview = on;
    }
}

/// A row of formatting buttons for a Markdown source. The app chooses the actions and names
/// each one; the button of a format that holds is lit.
pub struct RichTextToolbar<S> {
    key: Key,
    label: String,
    items: Vec<(RichAction, String)>,
    format: RichFormat,
    size: ButtonSize,
    on_action: Option<Handler<S, RichAction>>,
}

impl<S: 'static> RichTextToolbar<S> {
    /// A toolbar named `label` (the app's words). Each button is keyed `{key}:{action}`
    /// (`bold`, `italic`, `strike`, `code`, `link`, `heading`, `quote`, `list`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> RichTextToolbar<S> {
        RichTextToolbar {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
            format: RichFormat::default(),
            size: ButtonSize::Compact,
            on_action: None,
        }
    }

    /// Adds a button for `action`, named `label`. Inline and line actions are kept in their
    /// own groups, with a line between.
    pub fn item(mut self, action: RichAction, label: impl Into<String>) -> Self {
        self.items.push((action, label.into()));
        self
    }

    /// The formats that hold, which light their buttons.
    pub fn format(mut self, format: RichFormat) -> Self {
        self.format = format;
        self
    }

    /// The buttons' size (`Compact` by default).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs with the pressed button's action.
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut Act, RichAction) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Builds the toolbar.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let mut bar = card_frame(t, CardStyle::Sunken, row())
            .key(self.key.clone())
            .role(Role::Toolbar)
            .label(self.label)
            .arrow_nav(Nav::Horizontal)
            .align(Align::Center)
            .gap(2.0)
            .pad(2.0);
        let (inline, block): (Vec<_>, Vec<_>) =
            self.items.into_iter().partition(|(a, _)| !a.is_block());
        for (n, group) in [inline, block].into_iter().enumerate() {
            if n == 1 && !group.is_empty() {
                // The line (16 px) and its room are as high as a button, so the bar is no
                // higher than its buttons ask for.
                let inset = (self.size.height() - 16.0) * 0.5;
                bar = bar.child(Divider::vertical().inset(inset).build(cx));
            }
            for (action, label) in group {
                let mut b = IconButton::new(
                    format!("{}:{}", self.key, action.slug()),
                    label,
                    action.icon(),
                )
                .size(self.size)
                .selected(self.format.has(action));
                if let Some(f) = &self.on_action {
                    let f = Rc::clone(f);
                    b = b.on_press(move |s, a| f(s, a, action));
                }
                bar = bar.child(b.build(cx));
            }
        }
        bar
    }
}

/// How a [`RichTextEditor`] shows its preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RichLayout {
    /// The source and the preview side by side.
    Split,
    /// One at a time, switched by a two-way control named `label` with the app's words for
    /// each side.
    Switch {
        /// The control's name.
        label: String,
        /// The source side's words (`"Write"`).
        source: String,
        /// The preview side's words (`"Preview"`).
        preview: String,
    },
}

type Get<S> = fn(&mut S) -> &mut RichTextModel;

/// Does `action` to the model `get` reaches and selects the result in the source `area`.
fn act<S>(s: &mut S, a: &mut Act, get: Get<S>, area: &str, action: RichAction) {
    let (from, to) = get(s).apply(action);
    a.focus(area.to_string());
    a.set_selection(area.to_string(), from, to);
}

/// A Markdown editor: a [`RichTextToolbar`], the source in a text area, and its live
/// preview. The source is keyed `{key}:source`, the preview `{key}:preview`.
pub struct RichTextEditor<S> {
    key: Key,
    label: String,
    model: RichTextModel,
    get: Get<S>,
    toolbar: Option<RichTextToolbar<S>>,
    layout: RichLayout,
    placeholder: Option<String>,
    min_rows: u32,
    on_change: Option<Handler<S, String>>,
}

impl<S: 'static> RichTextEditor<S> {
    /// An editor whose source is named `label` (the app's words), bound to the model `get`
    /// reaches.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &RichTextModel,
        get: fn(&mut S) -> &mut RichTextModel,
    ) -> RichTextEditor<S> {
        RichTextEditor {
            key: key.into(),
            label: label.into(),
            model: model.clone(),
            get,
            toolbar: None,
            layout: RichLayout::Split,
            placeholder: None,
            min_rows: 8,
            on_change: None,
        }
    }

    /// The toolbar, with the app's actions and words; the editor lights it and runs it.
    pub fn toolbar(mut self, toolbar: RichTextToolbar<S>) -> Self {
        self.toolbar = Some(toolbar);
        self
    }

    /// Side by side (the default) or switched.
    pub fn layout(mut self, layout: RichLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Words shown in an empty source.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = Some(words.into());
        self
    }

    /// The source's least height, in lines (8 by default).
    pub fn min_rows(mut self, rows: u32) -> Self {
        self.min_rows = rows.max(1);
        self
    }

    /// Runs after each change of the text (typing or an action), with the text.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// `table` with Cmd+B (bold), Cmd+I (italic) and Cmd+K (link) bound for the editor keyed
    /// `key`, named `{key}:bold`, `{key}:italic` and `{key}:link`. They act only while its
    /// source has the focus. A chord is bound once in a table, so with two editors the app
    /// routes the chord itself.
    pub fn shortcuts(
        table: Shortcuts<S>,
        key: &str,
        get: fn(&mut S) -> &mut RichTextModel,
    ) -> Shortcuts<S> {
        let bind = |table: Shortcuts<S>, chord: &str, action: RichAction| {
            let area = format!("{key}:source");
            table.bind(chord, &format!("{key}:{}", action.slug()), move |s, a| {
                if get(s).is_focused() {
                    act(s, a, get, &area, action);
                }
            })
        };
        let table = bind(table, "mod+b", RichAction::Bold);
        let table = bind(table, "mod+i", RichAction::Italic);
        bind(table, "mod+k", RichAction::Link)
    }

    /// Builds the editor.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let area = format!("{k}:source");
        let get = self.get;
        let format = match cx.selection(&area) {
            Some(sel) => rich_format(self.model.text(), sel.anchor, sel.head),
            None => self.model.format(),
        };

        let mut root = col().key(self.key.clone()).w_full().gap(t.spacing.s2);
        let mut head = row().w_full().align(Align::Center).gap(t.spacing.s2);
        if let Some(tb) = self.toolbar {
            let area = area.clone();
            let changed = self.on_change.clone();
            let tb = tb.format(format).on_action(move |s, a, action| {
                act(s, a, get, &area, action);
                if let Some(f) = &changed {
                    let text = get(s).text().to_string();
                    f(s, a, text);
                }
            });
            head = head.child(tb.build(cx));
        }
        let showing = match &self.layout {
            RichLayout::Split => (true, true),
            RichLayout::Switch {
                label,
                source,
                preview,
            } => {
                let on = self.model.showing_preview();
                head = head.child(el_spacer()).child(
                    Segmented::new(
                        format!("{k}:mode"),
                        label.clone(),
                        [source.clone(), preview.clone()],
                    )
                    .size(ButtonSize::Compact)
                    .selected(Some(usize::from(on)))
                    .on_select(move |s, _, i| get(s).set_preview(i == 1))
                    .build(cx),
                );
                (!on, on)
            }
        };
        root = root.child(head);

        let mut body = row().w_full().gap(t.spacing.s3).align(Align::Stretch);
        if showing.0 {
            let changed = self.on_change.clone();
            let mut field = text_area(area.as_str())
                .label(self.label)
                .value(self.model.text())
                .font_size(input_font_size(t))
                .family(weft::Family::Mono)
                .color(c.text_strong)
                .min_rows(self.min_rows)
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .pad(t.spacing.s3)
                .on_change(move |s, a, new: &str| {
                    get(s).set_text(new);
                    if let Some(f) = &changed {
                        f(s, a, new.to_string());
                    }
                })
                .on_select(move |s, _, sel| get(s).select(sel))
                .on_focus_change(move |s, on| get(s).focused = on);
            if let Some(p) = &self.placeholder {
                field = field.placeholder(p);
            }
            body = body.child(field);
        }
        if showing.1 {
            let mut md: Markdown<S> = Markdown::new().key(format!("{k}:preview"));
            md.set(self.model.text());
            md.finish();
            body = body.child(
                card_frame(t, CardStyle::Panel, col())
                    .key(format!("{k}:preview-frame"))
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .pad(t.spacing.s3)
                    .child(md.view(cx)),
            );
        }
        root.child(body)
    }
}

/// A gap that pushes what follows to the end of a row.
fn el_spacer<S>() -> El<S> {
    weft::el().grow(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, from: usize, to: usize, action: RichAction) -> (String, usize, usize) {
        apply_rich_action(text, from, to, action)
    }

    #[test]
    fn inline_actions_wrap_and_unwrap() {
        assert_eq!(
            run("a word b", 2, 6, RichAction::Bold),
            ("a **word** b".into(), 4, 8)
        );
        assert_eq!(
            run("a **word** b", 4, 8, RichAction::Bold),
            ("a word b".into(), 2, 6)
        );
        // The caret inside a run unwraps the run.
        assert_eq!(
            run("a **word** b", 6, 6, RichAction::Bold),
            ("a word b".into(), 4, 4)
        );
        // Selecting the markers too unwraps.
        assert_eq!(
            run("a **word** b", 2, 10, RichAction::Bold),
            ("a word b".into(), 2, 6)
        );
        // A caret outside any run gets an empty pair.
        assert_eq!(run("ab", 1, 1, RichAction::Italic), ("a__b".into(), 2, 2));
        assert_eq!(run("x", 0, 1, RichAction::Code), ("`x`".into(), 1, 2));
        assert_eq!(run("x", 0, 1, RichAction::Strike), ("~~x~~".into(), 2, 3));
    }

    #[test]
    fn links_wrap_with_the_caret_in_the_address_and_unwrap() {
        assert_eq!(
            run("see docs", 4, 8, RichAction::Link),
            ("see [docs]()".into(), 11, 11)
        );
        assert_eq!(
            run("see [docs](https://w.dev) now", 6, 6, RichAction::Link),
            ("see docs now".into(), 4, 8)
        );
    }

    #[test]
    fn line_actions_toggle_prefixes_on_every_touched_line() {
        assert_eq!(run("a\nb\nc", 0, 3, RichAction::List).0, "- a\n- b\nc");
        assert_eq!(run("- a\n- b\nc", 2, 7, RichAction::List).0, "a\nb\nc");
        assert_eq!(run("- a\nb", 0, 5, RichAction::List).0, "- a\n- b");
        assert_eq!(run("q", 1, 1, RichAction::Quote), ("> q".into(), 3, 3));
        let h1 = run("Title", 2, 2, RichAction::Heading);
        assert_eq!(h1, ("# Title".into(), 4, 4));
        assert_eq!(run("### Title", 5, 5, RichAction::Heading).0, "Title");
        assert_eq!(run("## Title", 5, 5, RichAction::Heading).0, "### Title");
    }

    #[test]
    fn formats_are_read_around_the_caret() {
        let text = "> ## **bold _both_** and `co**de`";
        let f = rich_format(text, 14, 14);
        assert!(f.bold && f.italic && f.quote && !f.code && !f.list);
        assert_eq!(rich_format("## **bold**", 5, 5).heading, 2);
        // Markers inside code are not formats.
        let code = rich_format(text, text.len() - 2, text.len() - 2);
        assert!(code.code && !code.bold);
        assert!(!rich_format("**a** b", 6, 6).bold);
        assert!(rich_format("[a](b)", 1, 1).link);
        assert!(rich_format("- item", 3, 3).list);
    }

    #[test]
    fn offsets_past_the_end_or_inside_a_char_are_clamped() {
        assert_eq!(run("é", 1, 99, RichAction::Bold).0, "**é**");
    }
}
