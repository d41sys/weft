//! Monospace [`CodeEditor`] with line-number gutter, syntax highlighting (via `weft_md::highlight`),
//! bracket matching helper, indent style, and copy button.

use std::rc::Rc;

use weft::{
    Align, Builtin, Cx, El, Family, Key, Role, col, el, icon, rich, row, span, text, text_area,
};
use weft_md::highlight::{self, Lang};

use crate::look::{Handler, pressable, quick};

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

/// A clean monospace code editor with line-number gutter, language header, syntax highlighting
/// (in read-only preview mode), and editable `text_area` binding.
pub struct CodeEditor<S> {
    key: Key,
    label: String,
    source: String,
    language: Option<String>,
    indent: IndentStyle,
    read_only: bool,
    line_numbers: bool,
    min_height: f32,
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

    /// Called when the source text changes in editable mode.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the code editor element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let line_count = self.source.lines().count().max(1);
        let lang_opt = self.language.as_deref().and_then(Lang::from_name);
        let lang_label = lang_opt
            .map(Lang::label)
            .or(self.language.as_deref())
            .unwrap_or("Plain text")
            .to_string();
        let indent_label = match self.indent {
            IndentStyle::Spaces(n) => format!("{n} spaces"),
            IndentStyle::Tabs => "Tabs".to_string(),
        };
        let copy_src = self.source.clone();

        let copy_hover = if t.scheme.is_dark() {
            c.overlay
        } else {
            c.line.with_alpha(0.65)
        };
        let copy_btn = pressable(
            t,
            row()
                .key(format!("{}:copy", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label("Copy code")
                .h(24.0)
                .pad_xy(t.spacing.s2, 0.0)
                .gap(5.0)
                .align(Align::Center)
                .radius(4.0)
                .fill(weft::Color::TRANSPARENT)
                .hover_fill(copy_hover)
                .animate(quick(t))
                .child(icon(Builtin::Copy).size(12.0).color(c.text_muted).el())
                .child(text("Copy").font_size(t.text.xs.size).color(c.text_body))
                .on_press_with(move |_, a| {
                    a.copy(copy_src.clone());
                }),
            false,
        );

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
                    .child(copy_btn),
            )
            .child(el().w_full().h(1.0).fill(c.line));

        let mut gutter = col()
            .pad_xy(t.spacing.s2 + 2.0, t.spacing.s2 + 2.0)
            .align(Align::End)
            .fill(c.sunken.with_alpha(0.5))
            .shrink(0.0);
        for n in 1..=line_count {
            gutter = gutter.child(
                text(n.to_string())
                    .family(Family::Mono)
                    .font_size(t.text.sm.size)
                    .line_height(t.text.sm.line)
                    .color(c.text_muted.with_alpha(0.75)),
            );
        }

        let editor_body: El<S> = if self.read_only || self.on_change.is_none() {
            let mut spans = Vec::new();
            if let Some(lang) = lang_opt {
                let runs = highlight::highlight(lang, &self.source);
                let mut pos = 0usize;
                for (kind, r) in runs {
                    if r.start > pos {
                        spans.push(span(&self.source[pos..r.start]).color(c.text_strong));
                    }
                    spans.push(span(&self.source[r.clone()]).color(kind.color(t)));
                    pos = r.end;
                }
                if pos < self.source.len() {
                    spans.push(span(&self.source[pos..]).color(c.text_strong));
                }
            } else {
                spans.push(span(self.source.clone()).color(c.text_strong));
            }
            col()
                .grow(1.0)
                .min_w(0.0)
                .min_h(self.min_height)
                .scroll_x()
                .hide_bar_x()
                .pad_xy(t.spacing.s3, t.spacing.s2 + 2.0)
                .child(
                    rich(spans)
                        .family(Family::Mono)
                        .font_size(t.text.sm.size)
                        .line_height(t.text.sm.line)
                        .wrap(false),
                )
        } else {
            let cb = self.on_change.unwrap();
            text_area(format!("{}:input", self.key))
                .label(self.label.clone())
                .value(&self.source)
                .family(Family::Mono)
                .font_size(t.text.sm.size)
                .color(c.text_strong)
                .focus_ring(weft::Color::TRANSPARENT)
                .min_h(self.min_height)
                .grow(1.0)
                .pad(t.spacing.s2 + 2.0)
                .on_change(move |s, a, v| cb(s, a, v.to_string()))
        };

        let mut content = row().w_full().min_h(self.min_height);
        if self.line_numbers {
            content = content
                .child(gutter)
                .child(el().w(1.0).h_full().fill(c.line));
        }
        content = content.child(editor_body);

        let focused = cx.focus_within(self.key.as_str());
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
            .child(content)
    }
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
