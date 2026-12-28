//! Styled single-line [`TextInput`] (with leading/trailing icons, prefix/suffix text addons,
//! custom trailing slots, clear button, password reveal toggle, and inline copy action) and
//! multi-line [`Textarea`] with optional live character counter.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, Role, col, el, row, text, text_area, text_field,
};

use crate::button::{CopyButton, IconButton};
use crate::choice::Tone;
use crate::input_shell::{InputShell, InputSize, MULTILINE_PAD_Y};
use crate::look::{Action, Handler, mask_dots};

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
    attempt: u64,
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
            attempt: 0,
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

    /// How many times the value has been refused: the field shakes once each time the number
    /// changes. Say why in words as well ([`Field::error`](crate::Field::error)).
    pub fn attempt(mut self, n: u64) -> Self {
        self.attempt = n;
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
        let has_addons =
            self.prefix.is_some() || self.suffix.is_some() || self.trailing_el.is_some();
        let text_size = self.size.text_size(t);
        let action = self.size.action();
        let input_key = format!("{}:input", self.key);
        let mut shell = InputShell::new()
            .key(self.key.clone())
            .size(self.size)
            .focused(focused)
            .invalid(self.invalid)
            .disabled(self.disabled)
            .read_only(self.read_only);
        if has_addons {
            shell = shell.role(Role::Group).label(self.label.clone());
        }
        if let Some(glyph) = self.leading {
            shell = shell.leading_icon(glyph);
        }
        if let Some(p) = self.prefix {
            shell = shell.prefix(p);
        }
        if let Some(sfx) = self.suffix {
            shell = shell.suffix(sfx);
        }
        if let Some(tr) = self.trailing_el {
            shell = shell.addon(tr);
        }

        if self.read_only {
            // Drawn as text, at the edge of its box.
            shell = shell.text_inset(0.0);
        }
        if self.read_only && self.password && !self.revealed {
            // Drawn dots, on the middle of the line where a font's bullet would sit low.
            let dots = mask_dots(t, self.value.chars().count(), 5.0, c.text_strong);
            shell = shell.child(row().grow(1.0).min_w(0.0).clip().child(dots));
        } else if self.read_only {
            let shown = if self.value.is_empty() {
                self.placeholder.clone()
            } else {
                self.value.clone()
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
            shell = shell.child(field);
        }

        if self.clearable && !self.value.is_empty() && !self.disabled && !self.read_only {
            let on_change = self.on_change.clone();
            let focus_back = input_key.clone();
            shell = shell.trailing(
                IconButton::new(format!("{}:clear", self.key), "Clear", Builtin::Close)
                    .size(action)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| {
                        if let Some(ref f) = on_change {
                            f(s, a, String::new());
                        }
                        a.focus(focus_back.clone());
                    })
                    .build(cx),
            );
        }

        if self.password
            && !self.disabled
            && let Some(toggle) = self.on_toggle_reveal
        {
            let (glyph, name) = if self.revealed {
                (Builtin::EyeOff, "Hide password")
            } else {
                (Builtin::Eye, "Show password")
            };
            shell = shell.trailing(
                IconButton::new(format!("{}:reveal", self.key), name, glyph)
                    .size(action)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| toggle(s, a))
                    .build(cx),
            );
        }

        if self.copyable && !self.disabled {
            let mut copy = CopyButton::new(
                format!("{}:copy", self.key),
                if self.copied { "Copied" } else { "Copy" },
                self.value.clone(),
                self.copied,
            )
            .size(action);
            if let Some(f) = self.on_copy {
                copy = copy.on_copy(move |s, a| f(s, a));
            }
            shell = shell.trailing(copy.build(cx));
        }

        if let Some(glyph) = self.trailing {
            let color = if self.invalid { c.danger } else { c.text_muted };
            let picture = self.size.adornment(t, glyph, color);
            shell = shell.trailing(picture.key(format!("{}:trailing", self.key)));
        }
        shell.build(cx).w_full().shake(self.attempt)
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
        let mut area = text_area(area_key)
            .label(self.label)
            .value(&self.value)
            .invalid(invalid)
            .disabled(self.disabled)
            .w_full()
            .min_h(self.min_height - 2.0 * MULTILINE_PAD_Y - 2.0)
            .focus_ring(Color::TRANSPARENT)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong);
        if let Some(p) = &self.placeholder {
            area = area.placeholder(p);
        }
        if let Some(cb) = self.on_change {
            area = area.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }
        let area = InputShell::new()
            .multiline(true)
            .focused(focused)
            .invalid(invalid)
            .disabled(self.disabled)
            .child(area)
            .build(cx)
            .w_full();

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
