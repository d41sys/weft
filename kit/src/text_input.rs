//! Styled single-line [`TextInput`] with leading/trailing icons, clear button, password reveal
//! toggle, inline copy action, and clean outer focus styling.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, el, icon, row, text, text_field};

use crate::look::{Action, Handler, held, hover, pressable, quick, snappy};

/// Height scale of a [`TextInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputSize {
    /// Compact 32 px input.
    Small,
    /// Standard 36 px input (matches shadcn/ui `h-9`).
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

    /// Adds a leading Solar icon inside the input shell.
    pub fn leading_icon(mut self, glyph: Builtin) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// Adds a decorative trailing Solar icon inside the input shell.
    pub fn trailing_icon(mut self, glyph: Builtin) -> Self {
        self.trailing = Some(glyph);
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

        let has_trailing =
            (self.clearable && !self.value.is_empty() && !self.disabled && !self.read_only)
                || (self.password && !self.disabled && self.on_toggle_reveal.is_some())
                || (self.copyable && !self.disabled)
                || self.trailing.is_some();
        let h = self.size.height();
        let pad_left = self.size.pad_x();
        let pad_right = if has_trailing {
            (((h - 2.0) - 24.0) * 0.5).max(3.0)
        } else {
            pad_left
        };

        let border_w = if self.invalid && focused { 2.0 } else { 1.0 };
        let mut shell = row()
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
            shell = shell.disabled(true).opacity(0.55);
        }

        if let Some(glyph) = self.leading {
            shell = shell.child(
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
            let text_size = match self.size {
                InputSize::Small => (crate::look::input_font_size(t) - 0.5).max(11.0),
                InputSize::Medium => crate::look::input_font_size(t),
                InputSize::Large => crate::look::input_font_size(t) + 1.0,
            };
            shell = shell.child(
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
            let text_size = match self.size {
                InputSize::Small => (crate::look::input_font_size(t) - 0.5).max(11.0),
                InputSize::Medium => crate::look::input_font_size(t),
                InputSize::Large => crate::look::input_font_size(t) + 1.0,
            };
            let mut field = text_field(input_key.clone())
                .label(self.label.clone())
                .value(&self.value)
                .placeholder(&self.placeholder)
                .masked(self.password && !self.revealed)
                .grow(1.0)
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
            shell = shell.child(field);
        }

        if self.clearable && !self.value.is_empty() && !self.disabled && !self.read_only {
            let on_change = self.on_change.clone();
            let focus_back = input_key.clone();
            let clear_btn = pressable(
                t,
                el().key(format!("{}:clear", self.key))
                    .role(Role::Button)
                    .label("Clear")
                    .size(24.0, 24.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(0.92)
                    .animate(snappy(t))
                    .child(icon(Builtin::Close).size(13.0).color(c.text_muted).el())
                    .on_press_with(move |s, a| {
                        if let Some(ref f) = on_change {
                            f(s, a, String::new());
                        }
                        a.focus(focus_back.clone());
                    }),
                false,
            );
            shell = shell.child(clear_btn);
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
                    .size(24.0, 24.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(0.92)
                    .animate(quick(t))
                    .child(icon(glyph).size(14.0).color(c.text_muted).el())
                    .on_press_with(move |s, a| toggle(s, a)),
                false,
            );
            shell = shell.child(eye_btn);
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
                    .size(24.0, 24.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(0.92)
                    .animate(quick(t))
                    .child(icon(glyph).size(14.0).color(tint).el())
                    .on_press_with(move |s, a| {
                        a.copy(&val);
                        if let Some(ref f) = on_copy {
                            f(s, a);
                        }
                    }),
                false,
            );
            shell = shell.child(copy_btn);
        }

        if let Some(glyph) = self.trailing {
            let tint = if self.invalid { c.danger } else { c.text_muted };
            shell = shell.child(
                el().size(24.0, 24.0)
                    .shrink(0.0)
                    .center()
                    .child(icon(glyph).size(self.size.icon_size()).color(tint).el()),
            );
        }

        shell
    }
}
