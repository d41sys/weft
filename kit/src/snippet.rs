//! Terminal / CLI command [`Snippet`]: renders one or more monospace
//! command lines with a configurable prompt symbol (`$`) and a one-click copy button.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, icon, row, text};

use crate::choice::Tone;
use crate::look::{Action, held, hover, pressable, quick, tone_color, tone_tint};

/// A compact monospace command snippet box (`$ cargo add weft-kit`) with one-click clipboard copy.
pub struct Snippet<S> {
    key: Key,
    lines: Vec<String>,
    prompt: Option<String>,
    tone: Tone,
    copied: bool,
    on_copy: Option<Action<S>>,
}

impl<S: 'static> Snippet<S> {
    /// Creates a single-line command snippet with default `"$"` prompt.
    pub fn new(key: impl Into<Key>, command: impl Into<String>) -> Snippet<S> {
        Snippet {
            key: key.into(),
            lines: vec![command.into()],
            prompt: Some("$".to_string()),
            tone: Tone::Neutral,
            copied: false,
            on_copy: None,
        }
    }

    /// Creates a multi-line command snippet.
    pub fn multi(
        key: impl Into<Key>,
        lines: impl IntoIterator<Item = impl Into<String>>,
    ) -> Snippet<S> {
        Snippet {
            key: key.into(),
            lines: lines.into_iter().map(Into::into).collect(),
            prompt: Some("$".to_string()),
            tone: Tone::Neutral,
            copied: false,
            on_copy: None,
        }
    }

    /// Sets or removes the leading prompt token (pass `None` for plain copyable strings).
    pub fn prompt(mut self, sym: Option<impl Into<String>>) -> Self {
        self.prompt = sym.map(Into::into);
        self
    }

    /// Sets the semantic tone (`Neutral`, `Accent`, `Success`, `Warning`, `Danger`).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Shows the copied (`✓`) confirmation state on the copy button when `true`.
    pub fn copied(mut self, copied: bool) -> Self {
        self.copied = copied;
        self
    }

    /// Optional callback invoked after the text is copied to the system clipboard.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the snippet element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let payload = self.lines.join("\n");

        let (bg, border_col, prompt_col) = match self.tone {
            Tone::Neutral => (c.sunken, c.line, c.text_muted),
            tone => (
                tone_tint(t, tone),
                tone_color(t, tone).with_alpha(0.45),
                tone_color(t, tone),
            ),
        };

        let mut body = col().grow(1.0).min_w(0.0).gap(4.0);
        for line in &self.lines {
            let mut r = row().align(Align::Center).gap(8.0);
            if let Some(p) = &self.prompt {
                r = r.child(
                    text(p.clone())
                        .family(Family::Mono)
                        .font_size(t.text.sm.size)
                        .color(prompt_col)
                        .shrink(0.0)
                        .unselectable()
                        .a11y_hidden(true),
                );
            }
            r = r.child(
                text(line.clone())
                    .family(Family::Mono)
                    .font_size(t.text.sm.size)
                    .color(c.text_strong)
                    .wrap(false),
            );
            body = body.child(r);
        }

        let copy_cb = self.on_copy;
        let copy_glyph = if self.copied {
            Builtin::Check
        } else {
            Builtin::Copy
        };
        let copy_ink = if self.copied { c.success } else { c.text_muted };
        let copy_btn = row()
            .key(format!("{key_str}:copy"))
            .role(Role::Button)
            .label(if self.copied {
                "Copied"
            } else {
                "Copy command"
            })
            .size(28.0, 28.0)
            .shrink(0.0)
            .radius(t.radii.small)
            .fill(Color::TRANSPARENT)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
            .animate(quick(t))
            .center()
            .child(icon(copy_glyph).size(13.0).color(copy_ink).el())
            .on_press_with(move |s, a| {
                a.copy(payload.clone());
                a.announce("Copied to clipboard", weft::Live::Polite);
                if let Some(cb) = &copy_cb {
                    cb(s, a);
                }
            });

        let multi = self.lines.len() > 1;
        let pad_v = if multi { 8.0 } else { 5.0 };
        row()
            .key(self.key)
            .role(Role::Group)
            .label("Command snippet")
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
            .border(1.0, border_col)
            .radius(t.radii.medium)
            .child(body.scroll_x().hide_bar_x())
            .child(pressable(t, copy_btn, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_joins_multiline_commands() {
        let s = Snippet::<()>::multi("sn", ["cargo fmt", "cargo test"])
            .prompt(Some(">"))
            .copied(true);
        assert_eq!(s.lines, vec!["cargo fmt", "cargo test"]);
        assert_eq!(s.prompt.as_deref(), Some(">"));
        assert!(s.copied);
    }
}
