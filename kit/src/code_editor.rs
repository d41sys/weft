//! Monospace [`CodeEditor`]: a line-number gutter that marks the caret's line, the line itself
//! on a tint, syntax highlighting (via `weft_md::highlight`) while editing too, the bracket that
//! matches the one beside the caret, indent guides, a caret that glides, an optional minimap,
//! the indent style and a copy button.

use std::ops::Range;
use std::rc::Rc;

use weft::{
    Align, Builtin, Cx, El, Family, Key, Path, Point, Rect, Role, col, el, icon, path, rich, row,
    span, text, text_area,
};
use weft_md::highlight::{self, Lang};

use crate::button::{ButtonSize, CopyButton};
use crate::divider::Divider;
use crate::look::{Handler, quick, selection_mark};

/// Indentation unit inserted on Tab in a [`CodeEditor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentStyle {
    /// Insert `n` space characters (default `4`).
    Spaces(usize),
    /// Insert a literal tab character (`\t`).
    Tabs,
}

impl Default for IndentStyle {
    fn default() -> Self {
        IndentStyle::Spaces(4)
    }
}

impl IndentStyle {
    /// Returns the indentation string for one level.
    pub fn as_str(self) -> String {
        match self {
            IndentStyle::Spaces(n) => " ".repeat(n.max(1)),
            IndentStyle::Tabs => "\t".to_string(),
        }
    }
}

/// Finds the byte index of the matching bracket (`()`, `[]`, `{}`) for the character at `offset`,
/// if any.
pub fn matching_bracket(source: &str, offset: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let &ch = bytes.get(offset)?;
    let (target, dir): (u8, isize) = match ch {
        b'(' => (b')', 1),
        b'[' => (b']', 1),
        b'{' => (b'}', 1),
        b')' => (b'(', -1),
        b']' => (b'[', -1),
        b'}' => (b'{', -1),
        _ => return None,
    };
    let mut depth = 0i32;
    let mut i = offset as isize;
    while i >= 0 && (i as usize) < bytes.len() {
        let b = bytes[i as usize];
        if b == ch {
            depth += 1;
        } else if b == target {
            depth -= 1;
            if depth == 0 {
                return Some(i as usize);
            }
        }
        i += dir;
    }
    None
}

/// A monospace code editor: a language header, a line-number gutter, highlighted code, the
/// caret's line on a tint with its number in strong ink, the pair of brackets beside the caret
/// marked, a guide at each indent, a caret that glides from place to place, and the theme's
/// selection colour.
///
/// The code is drawn a row per line; the text area that takes the keys, the pointer and the
/// selection lies over it, its own text and caret clear. Lines are drawn whole: a line longer
/// than the editor is wide runs under its end rather than wrapping.
pub struct CodeEditor<S> {
    key: Key,
    label: String,
    source: String,
    language: Option<String>,
    indent: IndentStyle,
    read_only: bool,
    line_numbers: bool,
    min_height: f32,
    minimap: bool,
    on_change: Option<Handler<S, String>>,
}

impl<S: 'static> CodeEditor<S> {
    /// Creates a code editor showing `source`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        source: impl Into<String>,
    ) -> CodeEditor<S> {
        CodeEditor {
            key: key.into(),
            label: label.into(),
            source: source.into(),
            language: None,
            indent: IndentStyle::default(),
            read_only: false,
            line_numbers: true,
            min_height: 160.0,
            minimap: false,
            on_change: None,
        }
    }

    /// Sets the language name (e.g. `"rust"`, `"typescript"`, `"json"`).
    pub fn language(mut self, lang: impl Into<String>) -> Self {
        self.language = Some(lang.into());
        self
    }

    /// Sets the indentation style.
    pub fn indent(mut self, style: IndentStyle) -> Self {
        self.indent = style;
        self
    }

    /// Switches between editable `text_area` mode and syntax-highlighted read-only view.
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    /// Shows or hides the line-number gutter (shown by default).
    pub fn line_numbers(mut self, on: bool) -> Self {
        self.line_numbers = on;
        self
    }

    /// Sets the minimum editor height in logical px.
    pub fn min_height(mut self, px: f32) -> Self {
        self.min_height = px.max(72.0);
        self
    }

    /// Shows the lines in small down the end side: a bar per line, the caret's in the accent.
    pub fn minimap(mut self, on: bool) -> Self {
        self.minimap = on;
        self
    }

    /// Called when the source text changes in editable mode.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the code editor element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let input = format!("{k}:input");
        let (fs, lh) = (t.text.sm.size, t.text.sm.line);
        let pad_x = t.spacing.s3;
        let pad_y = t.spacing.s2 + 2.0;
        let src = self.source.as_str();
        let editable = !self.read_only && self.on_change.is_some();
        let mut lines = line_ranges(src);
        // Only a field has a line after the last `\n`, where the caret can go.
        if !editable && lines.len() > 1 && lines.last().is_some_and(|r| r.is_empty()) {
            lines.pop();
        }
        let line_count = lines.len();
        let lang = self.language.as_deref().and_then(Lang::from_name);
        let lang_label = lang
            .map(Lang::label)
            .or(self.language.as_deref())
            .unwrap_or("Plain text")
            .to_string();
        let indent_label = match self.indent {
            IndentStyle::Spaces(n) => format!("{n} spaces"),
            IndentStyle::Tabs => "Tabs".to_string(),
        };

        let header = col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .h(36.0)
                    .align(Align::Center)
                    .pad_edges(weft::Edges {
                        top: 0.0,
                        right: 6.0,
                        bottom: 0.0,
                        left: t.spacing.s3,
                    })
                    .gap(t.spacing.s2)
                    .fill(c.sunken)
                    .child(icon(Builtin::CodeXml).size(13.0).color(c.text_muted).el())
                    .child(
                        text(lang_label)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(format!("{line_count} lines"))
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(
                        text(indent_label)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(el().grow(1.0))
                    .child(
                        CopyButton::new(format!("{k}:copy"), "Copy code", src.to_string(), false)
                            .size(ButtonSize::XSmall)
                            .build(cx),
                    ),
            )
            .child(Divider::horizontal().build(cx));

        // Where the caret is, while the editor has the focus and nothing is selected; the line
        // it is on; the brackets it is next to.
        let focused = editable && cx.focus_within(&k);
        let sel = cx.selection(&input).filter(|_| focused);
        let caret = sel
            .filter(|s| s.is_empty())
            .map(|s| s.caret().min(src.len()));
        let active = sel.map(|s| lines.partition_point(|r| r.end < s.caret()));
        let brackets: Vec<usize> = caret
            .and_then(|at| {
                [at, at.wrapping_sub(1)]
                    .into_iter()
                    .find_map(|i| matching_bracket(src, i).map(|j| [i, j]))
            })
            .map_or_else(Vec::new, |pair| pair.to_vec());
        let runs = lang.map_or_else(Vec::new, |l| highlight::highlight(l, src));
        let unit = match self.indent {
            IndentStyle::Spaces(n) => " ".repeat(n.max(1)),
            IndentStyle::Tabs => "\t".to_string(),
        };

        let digits = line_count.to_string().len() as f32;
        let gutter_w = if self.line_numbers {
            (digits * fs * 0.62).ceil() + t.spacing.s2 * 2.0 + 4.0
        } else {
            0.0
        };
        let map_w = if self.minimap { 56.0 } else { 0.0 };
        let piece = |range: Range<usize>| -> El<S> {
            rich(spans(src, range, &runs, &brackets, t))
                .family(Family::Mono)
                .font_size(fs)
                .line_height(lh)
                .wrap(false)
        };

        // One row per line: its number, then the line in pieces: each whole indent a piece
        // with its guide, the rest split where the caret is, which glides between places.
        let mut body = col().w_full().pad_xy(0.0, pad_y);
        for (n, r) in lines.iter().enumerate() {
            let here = active == Some(n);
            let mut line = row()
                .key(format!("{k}:line:{n}"))
                .w_full()
                .min_h(lh)
                .align(Align::Start)
                .fill(if here {
                    c.accent.with_alpha(0.06)
                } else {
                    weft::Color::TRANSPARENT
                })
                .animate(quick(t));
            if self.line_numbers {
                line = line.child(
                    row()
                        .w(gutter_w)
                        .h(lh)
                        .shrink(0.0)
                        .pad_xy(t.spacing.s2, 0.0)
                        .align(Align::Center)
                        .justify(weft::Justify::End)
                        .child(
                            text((n + 1).to_string())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .tabular_nums()
                                .color(if here { c.text_strong } else { c.text_faint })
                                .animate(quick(t)),
                        ),
                );
            }
            let mut code = row().grow(1.0).min_w(0.0).pad_edges(weft::Edges {
                top: 0.0,
                right: pad_x + map_w,
                bottom: 0.0,
                left: pad_x,
            });
            let mut at = r.start;
            let caret_in =
                |from: usize| caret.is_some_and(|p| here && p >= from && p < from + unit.len());
            while src[at..r.end].starts_with(unit.as_str()) && !caret_in(at) {
                code = code.child(
                    el().child(piece(at..at + unit.len())).child(
                        el().absolute()
                            .start(0.0)
                            .top(0.0)
                            .bottom(0.0)
                            .w(1.0)
                            .fill(c.line.with_alpha(0.7))
                            .a11y_hidden(true),
                    ),
                );
                at += unit.len();
            }
            match caret.filter(|&p| here && p >= at && p <= r.end) {
                Some(p) => {
                    code = code.child(piece(at..p)).child(selection_mark(
                        format!("{k}:caret"),
                        el().key(format!("{k}:caret"))
                            .w(0.0)
                            .h(lh)
                            .shrink(0.0)
                            .a11y_hidden(true)
                            .child(
                                el().absolute()
                                    .start(-1.0)
                                    .top(2.0)
                                    .size(2.0, (lh - 4.0).max(1.0))
                                    .radius(1.0)
                                    .fill(c.accent),
                            ),
                    ));
                    code = code.child(piece(p..r.end));
                }
                None => code = code.child(piece(at..r.end)),
            }
            body = body.child(line.child(code));
        }

        let mut stage = el().w_full().min_h(self.min_height).child(body);
        if self.line_numbers {
            stage = stage.child(
                el().absolute()
                    .start(gutter_w)
                    .top(0.0)
                    .bottom(0.0)
                    .w(1.0)
                    .fill(c.line)
                    .a11y_hidden(true),
            );
        }
        if self.minimap {
            stage = stage.child(minimap(src, &lines, &runs, active, map_w, t));
        }
        if editable {
            let cb = self.on_change.expect("editable has a handler");
            // The field itself, over the rows: its text and caret are clear, so what shows is
            // the rows, and it is what takes the keys, the pointer and the selection.
            stage = stage.child(
                text_area(input)
                    .plain()
                    .label(self.label.clone())
                    .value(src)
                    .spellcheck(false)
                    .family(Family::Mono)
                    .font_size(fs)
                    .line_height(lh)
                    .color(weft::Color::TRANSPARENT)
                    .caret_color(weft::Color::TRANSPARENT)
                    .absolute()
                    .start(gutter_w + pad_x)
                    .end(pad_x + map_w)
                    .top(pad_y)
                    .bottom(pad_y)
                    .on_change(move |s, a, v| cb(s, a, v.to_string())),
            );
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .fill(c.raised)
            .border(1.0, if focused { c.accent } else { c.line })
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t))
            .child(header)
            .child(stage)
    }
}

/// The byte range of each line of `src`, without its `\n`; a text that ends with one has an
/// empty last line, as the field shows.
fn line_ranges(src: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, b) in src.bytes().enumerate() {
        if b == b'\n' {
            out.push(start..i);
            start = i + 1;
        }
    }
    out.push(start..src.len());
    out
}

/// The spans of `range` of `src`: coloured by the highlighter's `runs`, and the characters at
/// `marked` (a pair of brackets) on a tint.
fn spans(
    src: &str,
    range: Range<usize>,
    runs: &[highlight::Run],
    marked: &[usize],
    t: &weft::Theme,
) -> Vec<weft::Span> {
    let plain = t.code.plain;
    let trail = range.start + src[range.clone()].trim_end_matches(' ').len();
    let mut cuts: Vec<usize> = vec![range.start, trail, range.end];
    for (_, r) in runs {
        cuts.extend([r.start, r.end]);
    }
    for &m in marked {
        cuts.extend([m, m + 1]);
    }
    cuts.retain(|&p| p >= range.start && p <= range.end && src.is_char_boundary(p));
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|w| {
            let color = runs
                .iter()
                .find(|(_, r)| r.start <= w[0] && w[1] <= r.end)
                .map_or(plain, |(kind, _)| kind.color(t));
            if w[0] >= trail {
                // Spaces at the end of a piece are left out of its width; dots as wide, drawn
                // clear, keep the room they take in the field.
                return span(".".repeat(w[1] - w[0])).color(weft::Color::TRANSPARENT);
            }
            let s = span(&src[w[0]..w[1]]).color(color);
            if marked.contains(&w[0]) {
                s.background(t.colors.accent.with_alpha(0.22))
            } else {
                s
            }
        })
        .collect()
}

/// The lines in small: a bar per line as long as the line, set in by its indent, in the colour
/// of the most of it; the caret's line in the accent.
fn minimap<S>(
    src: &str,
    lines: &[Range<usize>],
    runs: &[highlight::Run],
    active: Option<usize>,
    w: f32,
    t: &weft::Theme,
) -> El<S> {
    let mut p = Path::new();
    let mut lit = Path::new();
    let (bar, step, room) = (2.0f32, 4.0f32, w - 16.0);
    let scale = room / 80.0;
    for (n, r) in lines.iter().enumerate() {
        let line = &src[r.clone()];
        let indent = line.len() - line.trim_start().len();
        let len = line.trim_end().len().saturating_sub(indent);
        if len == 0 {
            continue;
        }
        let x = 8.0 + (indent as f32 * scale).min(room - 2.0);
        let width = (len as f32 * scale).min(room - (x - 8.0)).max(2.0);
        let y = 10.0 + n as f32 * step;
        let target = if active == Some(n) { &mut lit } else { &mut p };
        target
            .move_to(Point::new(x, y))
            .line_to(Point::new(x + width, y))
            .line_to(Point::new(x + width, y + bar))
            .line_to(Point::new(x, y + bar))
            .close();
    }
    let h = 20.0 + lines.len() as f32 * step;
    let tint = runs
        .iter()
        .max_by_key(|(_, r)| r.len())
        .map_or(t.code.plain, |(kind, _)| kind.color(t));
    el().absolute()
        .end(0.0)
        .top(0.0)
        .bottom(0.0)
        .w(w)
        .fill(t.colors.sunken.with_alpha(0.5))
        .a11y_hidden(true)
        .child(
            path(p)
                .view_box(Rect::new(0.0, 0.0, w, h))
                .absolute()
                .start(0.0)
                .top(0.0)
                .size(w, h)
                .path_fill(tint.with_alpha(0.45)),
        )
        .child(
            path(lit)
                .view_box(Rect::new(0.0, 0.0, w, h))
                .absolute()
                .start(0.0)
                .top(0.0)
                .size(w, h)
                .path_fill(t.colors.accent),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_bracket_finds_nested_pairs() {
        let src = "fn f(a: Vec<(u8, u8)>) { println!(); }";
        assert_eq!(matching_bracket(src, 4), Some(21));
        assert_eq!(matching_bracket(src, 21), Some(4));
        assert_eq!(matching_bracket(src, 23), Some(37));
        assert_eq!(matching_bracket(src, 0), None);
    }
}
