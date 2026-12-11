//! Multi-slot one-time passcode input [`InputOtp`] / [`InputOtpModel`].

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Family, Key, KeyEvent, Role, col, el, row, text};

use crate::divider::Divider;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{Handler, Press, Pressing, mask_dots, pressable, quick};

/// The width of one cell of the code; its height is the frame's, a large field's.
const CELL_W: f32 = 38.0;
/// The accent line along the foot of the active cell.
const MARK_H: f32 = 2.0;

/// State for an [`InputOtp`] verification code field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputOtpModel {
    length: usize,
    digits: Vec<char>,
    active: usize,
    digits_only: bool,
}

impl InputOtpModel {
    /// Creates an empty OTP model with `length` slots (clamped to `1..=12`, numeric by default).
    pub fn new(length: usize) -> InputOtpModel {
        InputOtpModel {
            length: length.clamp(1, 12),
            digits: Vec::new(),
            active: 0,
            digits_only: true,
        }
    }

    /// Allows alphanumeric characters instead of ASCII digits only.
    pub fn alphanumeric(mut self) -> Self {
        self.digits_only = false;
        self
    }

    /// Pre-populates the code from `initial`.
    pub fn with_value(mut self, initial: &str) -> Self {
        self.set_value(initial);
        self
    }

    /// Returns the entered code as a string.
    pub fn value(&self) -> String {
        self.digits.iter().collect()
    }

    /// Returns `true` when all slots are filled.
    pub fn is_complete(&self) -> bool {
        self.digits.len() == self.length
    }

    /// Replaces the entered characters (filtered to allowed characters and truncated to `length`).
    pub fn set_value(&mut self, value: &str) {
        self.digits = value
            .chars()
            .filter(|c| self.accepts(*c))
            .take(self.length)
            .collect();
        self.active = self.digits.len().min(self.length - 1);
    }

    /// Selects slot `index`.
    pub fn select(&mut self, index: usize) {
        self.active = index.min(self.length - 1);
    }

    fn accepts(&self, ch: char) -> bool {
        if self.digits_only {
            ch.is_ascii_digit()
        } else {
            ch.is_ascii_alphanumeric()
        }
    }

    /// Handles a key event and returns `true` if the value or active slot changed.
    pub fn handle_key(&mut self, ev: &KeyEvent) -> bool {
        if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
            return false;
        }
        match ev.key.as_str() {
            "Backspace" => {
                if !self.digits.is_empty() {
                    if self.active < self.digits.len() {
                        self.digits.remove(self.active);
                    } else {
                        self.digits.pop();
                    }
                    self.active = self.digits.len().min(self.length - 1);
                    return true;
                }
                false
            }
            "ArrowLeft" => {
                if self.active > 0 {
                    self.active -= 1;
                    return true;
                }
                false
            }
            "ArrowRight" => {
                if self.active + 1 < self.length {
                    self.active += 1;
                    return true;
                }
                false
            }
            other => {
                let mut chars = other.chars();
                if let (Some(ch), None) = (chars.next(), chars.next())
                    && self.accepts(ch)
                {
                    let ch = if self.digits_only {
                        ch
                    } else {
                        ch.to_ascii_uppercase()
                    };
                    if self.active < self.digits.len() {
                        self.digits[self.active] = ch;
                    } else if self.digits.len() < self.length {
                        self.digits.push(ch);
                    }
                    self.active = (self.active + 1).min(self.length - 1);
                    return true;
                }
                false
            }
        }
    }
}

/// Multi-slot one-time passcode input with optional group separator (e.g. `1 2 3 — 4 5 6`).
pub struct InputOtp<S> {
    key: Key,
    label: String,
    group_size: Option<usize>,
    masked: bool,
    model: InputOtpModel,
    get: fn(&mut S) -> &mut InputOtpModel,
    on_complete: Option<Handler<S, String>>,
}

impl<S: 'static> InputOtp<S> {
    /// Creates an OTP input bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &InputOtpModel,
        get: fn(&mut S) -> &mut InputOtpModel,
    ) -> InputOtp<S> {
        InputOtp {
            key: key.into(),
            label: label.into(),
            group_size: (model.length == 6).then_some(3),
            masked: false,
            model: model.clone(),
            get,
            on_complete: None,
        }
    }

    /// Splits slots into groups of `n` separated by a dash (pass `None` for one continuous strip).
    pub fn group_size(mut self, n: Option<usize>) -> Self {
        self.group_size = n.filter(|&v| v > 0);
        self
    }

    /// Masks entered characters with dots.
    pub fn masked(mut self, on: bool) -> Self {
        self.masked = on;
        self
    }

    /// Called with the completed code string once all slots are filled.
    pub fn on_complete(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_complete = Some(Rc::new(f));
        self
    }

    /// Builds the OTP input element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let get = self.get;
        let on_complete = self.on_complete;
        let len = self.model.length;
        let group = self.group_size.unwrap_or(len);

        let mut root = row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .shrink(0.0);

        let mut start = 0;
        while start < len {
            let end = (start + group).min(len);
            if start > 0 {
                root = root.child(
                    el().w(8.0)
                        .h(1.5)
                        .radius(1.0)
                        .fill(c.line_strong)
                        .shrink(0.0),
                );
            }
            // A group of cells is one field: one frame, a rule between its cells. The frame
            // deepens under the pointer and while a cell of it has the focus, and draws no ring:
            // the active cell shows where the focus is.
            let group_focused = (start..end).any(|i| cx.is_focused(&format!("{}:s{i}", self.key)));
            let mut strip = InputShell::new()
                .size(InputSize::Large)
                .focused(group_focused)
                .inner_focus(true)
                .gap(0.0)
                .pad_x(0.0, 0.0);

            for i in start..end {
                if i > start {
                    strip = strip.child(Divider::vertical().build(cx));
                }
                let slot_key = format!("{}:s{i}", self.key);
                let focused = cx.is_focused(&slot_key);
                let ch = self.model.digits.get(i).copied();
                let key_prefix = self.key.clone();
                let complete = on_complete.clone();
                let mut cell = col()
                    .key(slot_key.clone())
                    .role(Role::Button)
                    .press(t, Press::Standard)
                    .label(format!("Digit {}", i + 1))
                    .w(CELL_W)
                    .h_full()
                    .center()
                    .on_press_with(move |s, a| {
                        get(s).select(i);
                        a.focus(slot_key.clone());
                    })
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        let m = get(s);
                        let was_complete = m.is_complete();
                        if !m.handle_key(ev) {
                            return false;
                        }
                        let next_slot = m.active;
                        let now_complete = m.is_complete();
                        let val = m.value();
                        a.focus(format!("{key_prefix}:s{next_slot}"));
                        if !was_complete
                            && now_complete
                            && let Some(cb) = &complete
                        {
                            cb(s, a, val);
                        }
                        true
                    });

                // A hidden digit is a drawn dot, on the middle of the cell like a digit.
                cell = match (ch, self.masked) {
                    (Some(_), true) => cell.child(mask_dots(t, 1, 8.0, c.text_strong)),
                    (Some(ch), false) => cell.child(
                        text(ch.to_string())
                            .family(Family::Mono)
                            .font_size(t.text.lg.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    ),
                    (None, _) if focused => {
                        cell.child(el().w(1.5).h(16.0).radius(1.0).fill(c.accent))
                    }
                    (None, _) => cell,
                };
                strip = strip.child(pressable(t, cell, false).focus_ring(Color::TRANSPARENT));
            }
            // The active cell's foot turns the accent, a line thicker than the frame's: drawn
            // after the frame, it covers the frame's bottom line under that cell, and the clip
            // to the frame's corners bends it round them at an end of the strip. The cell's other
            // edges keep the frame's line.
            let mut field = row()
                .shrink(0.0)
                .clip()
                .radius(t.radii.medium)
                .child(strip.build(cx).clip());
            for i in start..end {
                let at = (i - start) as f32;
                let first = i == start;
                let last = i + 1 == end;
                let x = if first {
                    0.0
                } else {
                    1.0 + at * (CELL_W + 1.0)
                };
                let w = CELL_W + if first { 1.0 } else { 0.0 } + if last { 1.0 } else { 0.0 };
                let focused = cx.is_focused(&format!("{}:s{i}", self.key));
                field = field.child(
                    el().key(format!("{}:s{i}:line", self.key))
                        .absolute()
                        .start(x)
                        .bottom(0.0)
                        .w(w)
                        .h(MARK_H)
                        .fill(if focused {
                            c.accent
                        } else {
                            Color::TRANSPARENT
                        })
                        .animate(quick(t)),
                );
            }
            root = root.child(field);
            start = end;
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft::Mods;

    #[test]
    fn otp_model_types_backspaces_and_completes() {
        let mut m = InputOtpModel::new(4);
        for d in ["4", "2", "0", "9"] {
            assert!(m.handle_key(&KeyEvent {
                key: d.into(),
                mods: Mods::default(),
            }));
        }
        assert!(m.is_complete());
        assert_eq!(m.value(), "4209");
        assert!(m.handle_key(&KeyEvent {
            key: "Backspace".into(),
            mods: Mods::default(),
        }));
        assert_eq!(m.value(), "420");
    }
}
