//! Composed [`InputGroup`], bordered [`Textarea`] with character counter, and one-click
//! [`CopyButton`] modeled on shadcn/ui v4.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, El, Key, Role, col, el, icon, row, text, text_area, text_field,
};

use crate::look::{Action, Handler, held, hover, pressable, quick};

/// A unified `36px` (`h-9`) shadcn [`InputGroup`] combining a text input with leading/trailing
/// icons, text addons (`https://`, `.com`), or trailing action buttons inside one crisp border.
pub struct InputGroup<S> {
    key: Key,
    label: String,
    value: String,
    placeholder: Option<String>,
    leading_icon: Option<Builtin>,
    prefix: Option<String>,
    suffix: Option<String>,
    trailing: Option<El<S>>,
    invalid: bool,
    disabled: bool,
    on_change: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> InputGroup<S> {
    /// Creates an input group with `key`, accessible `label`, and current `value`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> InputGroup<S> {
        InputGroup {
            key: key.into(),
            label: label.into(),
            value: value.into(),
            placeholder: None,
            leading_icon: None,
            prefix: None,
            suffix: None,
            trailing: None,
            invalid: false,
            disabled: false,
            on_change: None,
            on_submit: None,
        }
    }

    /// Sets placeholder text shown when empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = Some(words.into());
        self
    }

    /// Sets a leading Solar icon inside the field.
    pub fn leading_icon(mut self, glyph: Builtin) -> Self {
        self.leading_icon = Some(glyph);
        self
    }

    /// Adds a leading muted text addon (e.g. `"https://"` or `"@"`).
    pub fn prefix(mut self, words: impl Into<String>) -> Self {
        self.prefix = Some(words.into());
        self
    }

    /// Adds a trailing muted text addon (e.g. `".dev"` or `"USD"`).
    pub fn suffix(mut self, words: impl Into<String>) -> Self {
        self.suffix = Some(words.into());
        self
    }

    /// Adds a trailing inline element (such as a [`CopyButton`] or action button).
    pub fn trailing(mut self, el: El<S>) -> Self {
        self.trailing = Some(el);
        self
    }

    /// Highlights the border in danger color when `true`.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Disables editing when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Called whenever the text changes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Called when the user presses Enter.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Builds the input group element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let field_key = format!("{}:input", self.key);
        let focused = cx.focus_within(self.key.as_str());
        let mut field = text_field(field_key)
            .label(self.label.clone())
            .value(&self.value)
            .invalid(self.invalid)
            .disabled(self.disabled)
            .focus_ring(weft::Color::TRANSPARENT)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .pad_xy(t.spacing.s3, 0.0)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong);
        if let Some(p) = &self.placeholder {
            field = field.placeholder(p);
        }
        if let Some(cb) = self.on_change {
            field = field.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }
        if let Some(sub) = self.on_submit {
            field = field.on_submit(move |s, a| sub(s, a));
        }

        let border_col = if self.invalid {
            c.danger
        } else if focused {
            c.accent
        } else {
            c.line
        };
        let border_w = if self.invalid && focused { 2.0 } else { 1.0 };
        let mut bar = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .h(36.0)
            .align(Align::Center)
            .fill(c.raised)
            .border(border_w, border_col)
            .hover_border(if self.invalid {
                c.danger
            } else if focused {
                c.accent
            } else {
                c.line_strong
            })
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t));

        if let Some(pref) = self.prefix {
            bar = bar
                .child(
                    row()
                        .h_full()
                        .pad_xy(t.spacing.s3, 0.0)
                        .fill(c.sunken)
                        .center()
                        .child(
                            text(pref)
                                .font_size(crate::look::input_font_size(t))
                                .color(c.text_muted),
                        ),
                )
                .child(el().w(1.0).h_full().fill(c.line));
        }
        if let Some(g) = self.leading_icon {
            bar = bar.child(
                row()
                    .pad_start(t.spacing.s3)
                    .center()
                    .child(icon(g).size(15.0).color(c.text_muted).el()),
            );
        }
        bar = bar.child(field);
        let has_suffix = self.suffix.is_some();
        if let Some(suf) = self.suffix {
            bar = bar.child(el().w(1.0).h_full().fill(c.line)).child(
                row()
                    .h_full()
                    .pad_xy(t.spacing.s3, 0.0)
                    .fill(c.sunken)
                    .center()
                    .child(
                        text(suf)
                            .font_size(crate::look::input_font_size(t))
                            .color(c.text_muted),
                    ),
            );
        }
        if let Some(tr) = self.trailing {
            if has_suffix {
                bar = bar.child(el().w(1.0).h_full().fill(c.line));
            }
            bar = bar.child(row().pad_xy(3.0, 0.0).center().child(tr));
        }
        if self.disabled {
            bar = bar.opacity(0.5);
        }
        bar
    }
}

/// A shadcn-styled multi-line [`Textarea`] with crisp border, hover border, and
/// optional live character count readout.
pub struct Textarea<S> {
    key: Key,
    label: String,
    value: String,
    placeholder: Option<String>,
    min_height: f32,
    max_chars: Option<usize>,
    invalid: bool,
    disabled: bool,
    on_change: Option<Handler<S, String>>,
}

impl<S: 'static> Textarea<S> {
    /// Creates a styled textarea with `key`, accessible `label`, and `value`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Textarea<S> {
        Textarea {
            key: key.into(),
            label: label.into(),
            value: value.into(),
            placeholder: None,
            min_height: 84.0,
            max_chars: None,
            invalid: false,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets placeholder copy shown when empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = Some(words.into());
        self
    }

    /// Sets minimum editor height in logical px (default `84.0`).
    pub fn min_height(mut self, px: f32) -> Self {
        self.min_height = px.max(48.0);
        self
    }

    /// Displays a subtle `used / max` character counter beneath the field.
    pub fn max_chars(mut self, max: usize) -> Self {
        self.max_chars = Some(max);
        self
    }

    /// Marks the field invalid with a danger border.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Disables editing when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Called with the updated text whenever edited.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the textarea element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let used = self.value.chars().count();
        let over = self.max_chars.is_some_and(|m| used > m);
        let invalid = self.invalid || over;

        let area_key = format!("{}:area", self.key);
        let focused = !self.disabled && cx.is_focused(&area_key);
        let border = if invalid {
            c.danger
        } else if focused {
            c.accent
        } else {
            c.line
        };

        let border_w = if invalid && focused { 2.0 } else { 1.0 };
        let mut area = text_area(area_key)
            .label(self.label)
            .value(&self.value)
            .invalid(invalid)
            .disabled(self.disabled)
            .w_full()
            .min_h(self.min_height)
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .fill(c.raised)
            .border(border_w, border)
            .hover_border(if invalid {
                c.danger
            } else if focused {
                c.accent
            } else {
                c.line_strong
            })
            .focus_ring(weft::Color::TRANSPARENT)
            .radius(t.radii.medium)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .animate(quick(t));
        if let Some(p) = &self.placeholder {
            area = area.placeholder(p);
        }
        if let Some(cb) = self.on_change {
            area = area.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }

        let Some(limit) = self.max_chars else {
            return area;
        };
        col().key(self.key).w_full().gap(4.0).child(area).child(
            row().w_full().child(el().grow(1.0)).child(
                text(format!("{used} / {limit}"))
                    .font_size(t.text.xs.size)
                    .color(if over { c.danger } else { c.text_muted }),
            ),
        )
    }
}

/// One-click clipboard copy button that copies `text` via [`Act::copy`] and shows a checkmark
/// confirmation while `copied` is `true`.
pub struct CopyButton<S> {
    key: Key,
    label: String,
    payload: String,
    copied: bool,
    on_copy: Option<Action<S>>,
}

impl<S: 'static> CopyButton<S> {
    /// Creates a copy button that copies `payload` to the system clipboard when pressed.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        payload: impl Into<String>,
        copied: bool,
    ) -> CopyButton<S> {
        CopyButton {
            key: key.into(),
            label: label.into(),
            payload: payload.into(),
            copied,
            on_copy: None,
        }
    }

    /// Optional callback invoked after copying (e.g. to flip `copied = true`).
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the copy button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let payload = self.payload;
        let cb = self.on_copy;
        let (glyph, ink) = if self.copied {
            (Builtin::Check, c.success)
        } else {
            (Builtin::Copy, c.text_muted)
        };
        let btn = row()
            .key(self.key)
            .role(Role::Button)
            .label(self.label)
            .size(28.0, 28.0)
            .shrink(0.0)
            .radius(t.radii.small)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .pressed_scale(0.94)
            .animate(quick(t))
            .center()
            .child(icon(glyph).size(14.0).color(ink).el())
            .on_press_with(move |s, a| {
                a.copy(payload.clone());
                if let Some(f) = &cb {
                    f(s, a);
                }
            });
        pressable(t, btn, false)
    }
}
