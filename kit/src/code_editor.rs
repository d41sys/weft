//! Monospace [`CodeEditor`]: a line-number gutter that marks the caret's line, the line itself
//! on a tint that slides, syntax highlighting (via `weft_md::highlight`) while editing too, the
//! bracket that matches the one beside the caret, indent guides, an optional minimap, the
//! indent style and a copy button.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use weft::{
    Align, Builtin, Cx, Direction, El, FIELD_TEXT_INSET, Family, Key, Path, Point, Rect, Role, col,
    el, icon, memo, path, rich, row, span, text, text_area,
};
use weft_md::highlight::{self, Lang};

use crate::button::{ButtonSize, CopyButton};
use crate::divider::Divider;
use crate::look::{Handler, quick, selection_mark};
use crate::visually_hidden::VisuallyHidden;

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
/// caret's line on a tint that slides from line to line with its number in strong ink, the pair
/// of brackets beside the caret marked, a guide at each indent, the theme's selection colour
/// and an optional minimap.
///
/// The code is drawn a paragraph per line, under the text area that takes the keys, the
/// pointer, the selection and input methods; the area's own text is clear, its caret is in the
/// accent. Each line wraps at the area's width, as the area's own lines do, so the two stay
/// line for line; what an input method composes is shown by the area and given its room in the
/// line under it. The code always runs left to right. A read-only editor has no area: its lines
/// do not wrap and scroll sideways, and tools read the source as one text.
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

/// How a line of code is set: the same for every line of an editor.
#[derive(Clone, Copy)]
struct Setting {
    fs: f32,
    lh: f32,
    /// Room before the text and after it (the minimap's included), px.
    before: f32,
    after: f32,
    wrap: bool,
    guide: weft::Color,
    mark: weft::Color,
}

impl Setting {
    /// Folds what changes how a line looks into `h`.
    fn fold(&self, h: &mut DefaultHasher) {
        for x in [self.fs, self.lh, self.before, self.after] {
            x.to_bits().hash(h);
        }
        self.wrap.hash(h);
        for c in [self.guide, self.mark] {
            color_bits(c).hash(h);
        }
    }
}

fn color_bits(c: weft::Color) -> [u32; 4] {
    [c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()]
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

    /// Shows the lines in small down the right side: a bar per line, the caret's in the accent.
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

        // The text as the area shows it: what an input method composes in the place of what
        // it stands for.
        let composing = editable
            .then(|| cx.composing(&input))
            .flatten()
            .filter(|comp| src.get(comp.over.clone()).is_some());
        let shown: std::borrow::Cow<str> = match &composing {
            Some(comp) => {
                let mut s = String::with_capacity(src.len() + comp.text.len());
                s.push_str(&src[..comp.over.start]);
                s.push_str(&comp.text);
                s.push_str(&src[comp.over.end..]);
                s.into()
            }
            _ => src.into(),
        };
        let shown = shown.as_ref();
        let mut lines = line_ranges(shown);
        // Only a field has a line after the last `\n`, where the caret can go.
        if !editable && lines.len() > 1 && lines.last().is_some_and(|r| r.is_empty()) {
            lines.pop();
        }
        let line_count = lines.len();

        let header = col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .h(36.0)
                    .align(Align::Center)
                    .pad_start(t.spacing.s3)
                    .pad_end(6.0)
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
                        text(if line_count == 1 {
                            "1 line".to_string()
                        } else {
                            format!("{line_count} lines")
                        })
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

        // The line the caret is on, while the editor has the focus; the brackets it is next to
        // when nothing is selected or composed.
        let focused = editable && cx.focus_within(&k);
        let sel = cx.selection(&input).filter(|_| focused);
        let caret = match &composing {
            Some(comp) => Some(comp.over.start),
            None => sel.map(|s| s.caret().min(src.len())),
        };
        let active = caret.map(|at| lines.partition_point(|r| r.end < at));
        let brackets: Vec<usize> = sel
            .filter(|s| s.is_empty() && composing.is_none())
            .and_then(|s| {
                let at = s.caret().min(src.len());
                [at, at.wrapping_sub(1)]
                    .into_iter()
                    .find_map(|i| matching_bracket(src, i).map(|j| [i, j]))
            })
            .map_or_else(Vec::new, |pair| pair.to_vec());
        // The colour of each run of the shown text, in order; the composition is clear: the
        // area draws it.
        let mut paint: Vec<(weft::Color, Range<usize>)> = Vec::new();
        let highlighted = lang.map_or_else(Vec::new, |l| highlight::highlight(l, src));
        match &composing {
            Some(comp) if comp.over.end <= src.len() => {
                let grow = comp.text.len() as isize - comp.over.len() as isize;
                for (kind, r) in &highlighted {
                    if r.end <= comp.over.start {
                        paint.push((kind.color(t), r.clone()));
                    } else if r.start >= comp.over.end {
                        let at = |i: usize| i.saturating_add_signed(grow);
                        paint.push((kind.color(t), at(r.start)..at(r.end)));
                    }
                }
                let at = comp.over.start;
                let i = paint.partition_point(|(_, r)| r.start < at);
                paint.insert(i, (weft::Color::TRANSPARENT, at..at + comp.text.len()));
            }
            _ => paint.extend(
                highlighted
                    .iter()
                    .map(|(kind, r)| (kind.color(t), r.clone())),
            ),
        }

        let digits = line_count.to_string().len() as f32;
        let gutter_w = if self.line_numbers {
            (digits * fs * 0.62).ceil() + t.spacing.s2 * 2.0 + 4.0
        } else {
            0.0
        };
        let map_w = if self.minimap { 56.0 } else { 0.0 };
        let unit = self.indent.as_str();
        let set = Setting {
            fs,
            lh,
            // The area sets its text in by `FIELD_TEXT_INSET` on each side; so are the lines.
            before: pad_x + FIELD_TEXT_INSET,
            after: pad_x + map_w + FIELD_TEXT_INSET,
            wrap: editable,
            guide: c.line.with_alpha(0.7),
            mark: c.accent.with_alpha(0.22),
        };
        let number = |n: usize, here: bool| -> El<S> {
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
                )
        };
        let tint = c.accent.with_alpha(0.06);
        let plain = t.code.plain;
        let line_el = |n: usize, r: &Range<usize>| -> El<S> {
            let here = active == Some(n);
            let text = shown[r.clone()].to_string();
            let from = paint.partition_point(|(_, p)| p.end <= r.start);
            let to = paint.partition_point(|(_, p)| p.start < r.end);
            let runs: Vec<(weft::Color, Range<usize>)> = paint[from..to]
                .iter()
                .map(|(col, p)| {
                    (
                        *col,
                        p.start.max(r.start) - r.start..p.end.min(r.end) - r.start,
                    )
                })
                .collect();
            let marked: Vec<usize> = brackets
                .iter()
                .filter(|&&b| r.contains(&b))
                .map(|&b| b - r.start)
                .collect();
            let mut levels = 0;
            while text[levels * unit.len()..].starts_with(unit.as_str()) {
                levels += 1;
            }
            let mut h = DefaultHasher::new();
            (&text, levels, &marked, &unit).hash(&mut h);
            for (col, p) in &runs {
                (color_bits(*col), p).hash(&mut h);
            }
            set.fold(&mut h);
            color_bits(plain).hash(&mut h);
            let unit = unit.clone();
            let line = memo(format!("{k}:line:{n}:code"), h.finish(), move || {
                code_line(&text, &runs, &marked, levels, &unit, plain, set)
            });
            let mut row = row()
                .key(format!("{k}:line:{n}"))
                .min_h(lh)
                .align(Align::Start);
            if here {
                // One tint, sliding from the line it was on.
                row = row.child(selection_mark(
                    format!("{k}:active"),
                    el().key(format!("{k}:active"))
                        .absolute()
                        .start(0.0)
                        .end(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .fill(tint),
                ));
            }
            if self.line_numbers && editable {
                row = row.child(number(n, here));
            }
            if editable {
                row = row.w_full();
            }
            row.child(line)
        };

        let mut stage = if editable {
            // A row per line, its number beside it: a line that wraps is as tall as the area
            // makes it.
            let mut body = col().w_full().pad_xy(0.0, pad_y).a11y_hidden(true);
            for (n, r) in lines.iter().enumerate() {
                body = body.child(line_el(n, r));
            }
            el().w_full().min_h(self.min_height).child(body)
        } else {
            // Lines that do not wrap, scrolling sideways past the numbers, which stay.
            let mut numbers = col().shrink(0.0).pad_xy(0.0, pad_y);
            let mut code = col().pad_xy(0.0, pad_y);
            for (n, r) in lines.iter().enumerate() {
                if self.line_numbers {
                    numbers = numbers.child(number(n, false));
                }
                code = code.child(line_el(n, r));
            }
            let mut body = row().w_full().min_h(self.min_height).a11y_hidden(true);
            if self.line_numbers {
                body = body.child(numbers);
            }
            body = body.child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .scroll_x()
                    .hide_bar_x()
                    .child(code),
            );
            el().w_full()
                .child(body)
                .child(VisuallyHidden::new(format!("{k}:source"), text(src)).build(cx))
        };
        stage = stage.dir(Direction::Ltr);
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
            // As tall as the stage: the rows, which wrap no shorter than a line each.
            let tall = self.min_height.max(lines.len() as f32 * lh + pad_y * 2.0);
            stage = stage.child(minimap(shown, &lines, &highlighted, active, map_w, tall, t));
        }
        if editable {
            let cb = self.on_change.expect("editable has a handler");
            // The area itself, over the rows: its text is clear, so what shows is the rows,
            // and it is what takes the keys, the pointer, the selection and input methods.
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
                    .caret_color(c.accent)
                    .absolute()
                    .start(gutter_w + pad_x)
                    .end(pad_x + map_w)
                    .top(pad_y)
                    .bottom(pad_y)
                    .on_change(move |s, a, v| cb(s, a, v.to_string())),
            );
        }

        // The border turns to the accent at once when the focus comes in: it is the focus mark.
        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .fill(c.raised)
            .border(1.0, if focused { c.accent } else { c.line })
            .radius(t.radii.medium)
            .clip()
            .child(header)
            .child(stage)
    }
}

/// A line of code: a paragraph coloured by `runs` (offsets in `text`), the characters at
/// `marked` on a tint, and a guide at the start of each of its first `levels` indents of `unit`.
fn code_line<S>(
    text: &str,
    runs: &[(weft::Color, Range<usize>)],
    marked: &[usize],
    levels: usize,
    unit: &str,
    plain: weft::Color,
    set: Setting,
) -> El<S> {
    let para = rich(spans(text, runs, marked, plain, set.mark))
        .family(Family::Mono)
        .font_size(set.fs)
        .line_height(set.lh)
        .wrap(set.wrap)
        .pad_start(FIELD_TEXT_INSET)
        .pad_end(FIELD_TEXT_INSET);
    let mut out = el()
        .min_h(set.lh)
        .pad_start(set.before - FIELD_TEXT_INSET)
        .pad_end(set.after - FIELD_TEXT_INSET);
    if set.wrap {
        out = out.w(0.0).grow(1.0);
    }
    out = out.child(para);
    for l in 0..levels {
        // The guide is at the start of a clear copy of the indents before it and a glyph
        // after them: as far in as they are set, tabs included. The glyph keeps the copy's
        // white space from being left out of its width as trailing white space is.
        let mark = el().w(1.0).h(set.lh).fill(set.guide);
        let at = el().absolute().start(set.before).top(0.0).bottom(0.0);
        let clear = |s: String| {
            weft::text(s)
                .family(Family::Mono)
                .font_size(set.fs)
                .line_height(set.lh)
                .wrap(false)
                .color(weft::Color::TRANSPARENT)
        };
        out = out.child(if l == 0 {
            at.child(mark)
        } else {
            at.child(clear(format!("{}.", unit.repeat(l)))).child(
                el().absolute()
                    .end(0.0)
                    .top(0.0)
                    .child(clear(".".into()))
                    .child(mark.absolute().start(0.0).top(0.0)),
            )
        });
    }
    out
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

/// The spans of `text`: coloured by `runs` (in order, not overlapping), `plain` between them,
/// and the characters at `marked` (a pair of brackets) on `mark`.
fn spans(
    text: &str,
    runs: &[(weft::Color, Range<usize>)],
    marked: &[usize],
    plain: weft::Color,
    mark: weft::Color,
) -> Vec<weft::Span> {
    let mut cuts: Vec<usize> = vec![0, text.len()];
    for (_, r) in runs {
        cuts.extend([r.start, r.end]);
    }
    for &m in marked {
        cuts.extend([m, m + 1]);
    }
    cuts.retain(|&p| p <= text.len() && text.is_char_boundary(p));
    cuts.sort_unstable();
    cuts.dedup();
    let mut run = 0;
    cuts.windows(2)
        .map(|w| {
            while runs.get(run).is_some_and(|(_, r)| r.end <= w[0]) {
                run += 1;
            }
            let color = runs
                .get(run)
                .filter(|(_, r)| r.start <= w[0] && w[1] <= r.end)
                .map_or(plain, |(c, _)| *c);
            let s = span(&text[w[0]..w[1]]).color(color);
            if marked.contains(&w[0]) {
                s.background(mark)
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
    tall: f32,
    t: &weft::Theme,
) -> El<S> {
    let mut p = Path::new();
    let mut lit = Path::new();
    let step = 4.0f32.min((tall - 20.0) / lines.len() as f32);
    let bar = step * 0.5;
    let room = w - 16.0;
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
