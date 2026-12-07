//! Styled single-line [`TextInput`] (with leading/trailing icons, prefix/suffix text addons,
//! custom trailing slots, clear button, password reveal toggle, and inline copy action) and
//! multi-line [`Textarea`] with optional live character counter.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, Role, col, el, icon, row, text, text_area, text_field,
};

use crate::look::{Action, Handler, PRESS_SCALE_COMPACT, held, hover, pressable, quick};

/// Height scale of a [`TextInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputSize {
    /// Compact 32 px input.
    Small,
    /// Standard 36 px input.
    #[default]
    Medium,
    /// Generous 40 px input.
    Large,
}

impl InputSize {
    fn height(self) -> f32 {
        match self {
            InputSize::Small => 32.0,
            InputSize::Medium => 36.0,
            InputSize::Large => 40.0,
        }
    }

    fn pad_x(self) -> f32 {
        match self {
            InputSize::Small => 9.0,
            InputSize::Medium => 11.0,
            InputSize::Large => 13.0,
        }
    }

    fn icon_size(self) -> f32 {
        match self {
            InputSize::Small => 14.0,
            InputSize::Medium => 15.0,
            InputSize::Large => 16.0,
        }
    }
}

/// A full kit-styled single-line text input with optional leading/trailing icons, clear button,
/// password reveal toggle, copy button, read-only and invalid states.
pub struct TextInput<S> {
    key: Key,
    label: String,
    value: String,
    placeholder: String,
    size: InputSize,
    leading: Option<Builtin>,
    trailing: Option<Builtin>,
    prefix: Option<String>,
    suffix: Option<String>,
    trailing_el: Option<El<S>>,
    clearable: bool,
    password: bool,
    revealed: bool,
    copyable: bool,
    copied: bool,
    read_only: bool,
    invalid: bool,
    disabled: bool,
    on_change: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
    on_toggle_reveal: Option<Action<S>>,
    on_copy: Option<Action<S>>,
}

impl<S: 'static> TextInput<S> {
    /// Creates a styled single-line text input bound to `value`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> TextInput<S> {
        TextInput {
            key: key.into(),
            label: label.into(),
            value: value.into(),
            placeholder: String::new(),
            size: InputSize::Medium,
            leading: None,
            trailing: None,
            prefix: None,
            suffix: None,
            trailing_el: None,
            clearable: false,
            password: false,
            revealed: false,
            copyable: false,
            copied: false,
            read_only: false,
            invalid: false,
            disabled: false,
            on_change: None,
            on_submit: None,
            on_toggle_reveal: None,
            on_copy: None,
        }
    }

    /// Sets placeholder text displayed when empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Sets the vertical size (`Small`, `Medium`, or `Large`).
    pub fn size(mut self, size: InputSize) -> Self {
        self.size = size;
        self
    }

    /// Adds a leading vector icon inside the input shell.
    pub fn leading_icon(mut self, glyph: Builtin) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// Adds a decorative trailing vector icon inside the input shell.
    pub fn trailing_icon(mut self, glyph: Builtin) -> Self {
        self.trailing = Some(glyph);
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

    /// Adds a trailing inline element (such as a [`CopyButton`](crate::CopyButton) or action button).
    pub fn trailing(mut self, el: El<S>) -> Self {
        self.trailing_el = Some(el);
        self
    }

    /// Shows an inline clear (`×`) button whenever the input is non-empty and editable.
    pub fn clearable(mut self, on: bool) -> Self {
        self.clearable = on;
        self
    }

    /// Masks input characters unless [`Self::revealed`] is `true`, and renders an eye toggle when
    /// [`Self::on_toggle_reveal`] is provided.
    pub fn password(mut self, on: bool) -> Self {
        self.password = on;
        self
    }

    /// Controls whether a password input currently shows plaintext.
    pub fn revealed(mut self, on: bool) -> Self {
        self.revealed = on;
        self
    }

    /// Shows an inline copy-to-clipboard button on the trailing edge.
    pub fn copyable(mut self, on: bool) -> Self {
        self.copyable = on;
        self
    }

    /// Shows a green check confirmation icon on the inline copy button when `true`.
    pub fn copied(mut self, on: bool) -> Self {
        self.copied = on;
        self
    }

    /// Makes the field read-only (value stays selectable/copyable, edits ignored).
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    /// Highlights the border with the danger token and marks the field invalid for assistive tools.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Called whenever the text value changes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Called when the user presses `Enter` inside the input.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Called when the user toggles password visibility.
    pub fn on_toggle_reveal(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_reveal = Some(Rc::new(f));
        self
    }

    /// Called when the user presses the inline copy button (automatically writes to clipboard too).
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the styled text input element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let focused = !self.disabled && cx.focus_within(self.key.as_str());
        let border_color = if self.invalid {
            c.danger
        } else if focused {
            c.accent
        } else {
            crate::look::control_border(t)
        };
        let fill = if self.disabled || self.read_only {
            c.sunken
        } else {
            c.raised
        };

        let has_addons =
            self.prefix.is_some() || self.suffix.is_some() || self.trailing_el.is_some();
        let has_trailing =
            (self.clearable && !self.value.is_empty() && !self.disabled && !self.read_only)
                || (self.password && !self.disabled && self.on_toggle_reveal.is_some())
                || (self.copyable && !self.disabled)
                || self.trailing.is_some();
        let h = self.size.height();
        // Square trailing action slot sized so ((h - 2) - btn_size) / 2 == 3.0 px on top, bottom,
        // and right across Small (24 px), Medium (28 px), and Large (32 px).
        let btn_size = h - 8.0;
        let trail_glyph = match self.size {
            InputSize::Small | InputSize::Medium => 14.0,
            InputSize::Large => 15.0,
        };
        let pad_left = self.size.pad_x();
        let pad_right = if has_trailing { 3.0 } else { pad_left };
        let text_size = match self.size {
            InputSize::Small => (crate::look::input_font_size(t) - 0.5).max(11.0),
            InputSize::Medium => crate::look::input_font_size(t),
            InputSize::Large => crate::look::input_font_size(t) + 1.0,
        };

        let border_w = if self.invalid && focused { 2.0 } else { 1.0 };
        let mut field_row = if has_addons {
            row()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .align(Align::Center)
                .gap(6.0)
                .pad_edges(weft::Edges {
                    top: 0.0,
                    right: pad_right,
                    bottom: 0.0,
                    left: pad_left,
                })
        } else {
            let mut s = row()
                .key(self.key.clone())
                .w_full()
                .h(h)
                .align(Align::Center)
                .gap(6.0)
                .pad_edges(weft::Edges {
                    top: 0.0,
                    right: pad_right,
                    bottom: 0.0,
                    left: pad_left,
                })
                .fill(fill)
                .border(border_w, border_color)
                .radius(t.radii.medium)
                .animate(quick(t));
            if self.disabled {
                s = s.disabled(true).opacity(0.55);
            }
            s
        };

        if let Some(glyph) = self.leading {
            field_row = field_row.child(
                icon(glyph)
                    .size(self.size.icon_size())
                    .color(c.text_muted)
                    .el()
                    .shrink(0.0),
            );
        }

        let input_key = format!("{}:input", self.key);

        if self.read_only {
            let shown = if self.password && !self.revealed {
                "•".repeat(self.value.chars().count())
            } else if self.value.is_empty() {
                self.placeholder.clone()
            } else {
                self.value.clone()
            };
            field_row = field_row.child(
                text(shown)
                    .grow(1.0)
                    .font_size(text_size)
                    .color(if self.value.is_empty() {
                        c.text_muted
                    } else {
                        c.text_strong
                    })
                    .max_lines(1),
            );
        } else {
            let mut field = text_field(input_key.clone())
                .label(self.label.clone())
                .value(&self.value)
                .placeholder(&self.placeholder)
                .masked(self.password && !self.revealed)
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .align(Align::Center)
                .font_size(text_size)
                .color(c.text_strong)
                .focus_ring(Color::TRANSPARENT)
                .invalid(self.invalid)
                .disabled(self.disabled);
            if let Some(f) = self.on_change.clone() {
                field = field.on_change(move |s, a, next| f(s, a, next.to_string()));
            }
            if let Some(f) = self.on_submit {
                field = field.on_submit(move |s, a| f(s, a));
            }
            field_row = field_row.child(field);
        }

        if self.clearable && !self.value.is_empty() && !self.disabled && !self.read_only {
            let on_change = self.on_change.clone();
            let focus_back = input_key.clone();
            let clear_btn = pressable(
                t,
                el().key(format!("{}:clear", self.key))
                    .role(Role::Button)
                    .label("Clear")
                    .size(btn_size, btn_size)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(PRESS_SCALE_COMPACT)
                    .animate(quick(t))
                    .child(
                        icon(Builtin::Close)
                            .size(trail_glyph)
                            .color(c.text_muted)
                            .el(),
                    )
                    .on_press_with(move |s, a| {
                        if let Some(ref f) = on_change {
                            f(s, a, String::new());
                        }
                        a.focus(focus_back.clone());
                    }),
                false,
            );
            field_row = field_row.child(clear_btn);
        }

        if self.password
            && !self.disabled
            && let Some(toggle) = self.on_toggle_reveal
        {
            let glyph = if self.revealed {
                Builtin::EyeOff
            } else {
                Builtin::Eye
            };
            let eye_btn = pressable(
                t,
                el().key(format!("{}:reveal", self.key))
                    .role(Role::Button)
                    .label(if self.revealed {
                        "Hide password"
                    } else {
                        "Show password"
                    })
                    .size(btn_size, btn_size)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(PRESS_SCALE_COMPACT)
                    .animate(quick(t))
                    .child(icon(glyph).size(trail_glyph).color(c.text_muted).el())
                    .on_press_with(move |s, a| toggle(s, a)),
                false,
            );
            field_row = field_row.child(eye_btn);
        }

        if self.copyable && !self.disabled {
            let val = self.value.clone();
            let on_copy = self.on_copy;
            let glyph = if self.copied {
                Builtin::Check
            } else {
                Builtin::Copy
            };
            let tint = if self.copied { c.success } else { c.text_muted };
            let copy_btn = pressable(
                t,
                el().key(format!("{}:copy", self.key))
                    .role(Role::Button)
                    .label(if self.copied { "Copied" } else { "Copy" })
                    .size(btn_size, btn_size)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(PRESS_SCALE_COMPACT)
                    .animate(quick(t))
                    .child(icon(glyph).size(trail_glyph).color(tint).el())
                    .on_press_with(move |s, a| {
                        a.copy(&val);
                        if let Some(ref f) = on_copy {
                            f(s, a);
                        }
                    }),
                false,
            );
            field_row = field_row.child(copy_btn);
        }

        if let Some(glyph) = self.trailing {
            let tint = if self.invalid { c.danger } else { c.text_muted };
            field_row = field_row.child(
                el().size(btn_size, btn_size)
                    .shrink(0.0)
                    .center()
                    .child(icon(glyph).size(trail_glyph).color(tint).el()),
            );
        }

        if !has_addons {
            return field_row;
        }

        let mut shell = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .h(h)
            .align(Align::Center)
            .fill(fill)
            .border(border_w, border_color)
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
            shell = shell
                .child(
                    row()
                        .h_full()
                        .pad_xy(t.spacing.s3, 0.0)
                        .fill(c.sunken)
                        .center()
                        .child(text(pref).font_size(text_size).color(c.text_muted)),
                )
                .child(el().w(1.0).h_full().fill(c.line));
        }
        shell = shell.child(field_row);
        let has_suffix = self.suffix.is_some();
        if let Some(suf) = self.suffix {
            shell = shell.child(el().w(1.0).h_full().fill(c.line)).child(
                row()
                    .h_full()
                    .pad_xy(t.spacing.s3, 0.0)
                    .fill(c.sunken)
                    .center()
                    .child(text(suf).font_size(text_size).color(c.text_muted)),
            );
        }
        if let Some(tr) = self.trailing_el {
            if has_suffix {
                shell = shell.child(el().w(1.0).h_full().fill(c.line));
            }
            shell = shell.child(row().pad_xy(3.0, 0.0).center().child(tr));
        }
        if self.disabled {
            shell = shell.disabled(true).opacity(0.55);
        }
        shell
    }
}

/// A multi-line [`Textarea`] with crisp border, hover border, and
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
            .focus_ring(Color::TRANSPARENT)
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
