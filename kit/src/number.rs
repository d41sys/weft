//! A number field with buttons: type a number or step it, and it is kept inside a range.

use std::rc::Rc;

use weft::{Act, Adjust, Align, Builtin, Cx, El, Key, KeyEvent, Role, el, icon, row, text_field};

use crate::look::{Handler, held, hover, quick};

/// What a stepper tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum NumberEvent {
    /// The person typed: the text now in the field, which is not yet the value.
    Edit(String),
    /// The text was accepted (Enter, or the focus left): the value, limited to the range and
    /// rounded to the decimals.
    Commit(f64),
    /// The text was not a number (Enter, or the focus left): the field shows the value again.
    Revert,
    /// A key, a button or an assistive tool asked for this value.
    Step(f64),
}

/// What a stepper needs the app to keep: the value, and the text being typed until it is
/// committed. Keep one in the state and bind the stepper to it ([`Stepper::bind`]).
#[derive(Clone, Debug, PartialEq)]
pub struct NumberModel {
    value: f64,
    draft: Option<String>,
}

impl NumberModel {
    /// Creates a number model initialised with `value`.
    pub fn new(value: f64) -> NumberModel {
        NumberModel { value, draft: None }
    }

    /// Current committed numeric value.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// The text the person is typing, when it is not the value yet.
    pub fn draft(&self) -> Option<&str> {
        self.draft.as_deref()
    }

    /// Sets the committed value and clears any uncommitted draft text.
    pub fn set(&mut self, value: f64) {
        self.value = value;
        self.draft = None;
    }

    /// Updates the model state from a stepper event.
    pub fn apply(&mut self, ev: NumberEvent) {
        match ev {
            NumberEvent::Edit(text) => self.draft = Some(text),
            NumberEvent::Commit(v) | NumberEvent::Step(v) => {
                self.value = v;
                self.draft = None;
            }
            NumberEvent::Revert => self.draft = None,
        }
    }
}

/// Parses numeric text into a finite `f64`, supporting Arabic-Indic and Persian digits and
/// treating a comma as the decimal separator when no `.` is present.
pub(crate) fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim();
    // Digits of other scripts (Arabic-Indic, Persian) and their separators, as the number
    // format of a window that writes them would have written them.
    let t: String = t
        .chars()
        .filter(|&c| c != '\u{66c}' && c != '\u{200f}' && c != '\u{200e}')
        .map(|c| match c {
            '\u{660}'..='\u{669}' => char::from(b'0' + (c as u32 - 0x660) as u8),
            '\u{6f0}'..='\u{6f9}' => char::from(b'0' + (c as u32 - 0x6f0) as u8),
            '\u{66b}' => '.',
            c => c,
        })
        .collect();
    let t = if t.contains('.') {
        t
    } else {
        t.replace(',', ".")
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Rounds `value` to `decimals` fractional digits and clamps into `[min, max]`, normalizing
/// `-0.0` to `0.0` and guarding against non-finite inputs or scaling overflow.
pub fn snap_and_clamp(value: f64, min: f64, max: f64, decimals: usize) -> f64 {
    let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
    let clamped = if value.is_nan() {
        lo
    } else {
        value.clamp(lo, hi)
    };
    let factor = 10f64.powi(decimals.min(12) as i32);
    let scaled = clamped * factor;
    let rounded = if scaled.is_finite() {
        (scaled.round() / factor).clamp(lo, hi)
    } else {
        clamped
    };
    if rounded == -0.0 { 0.0 } else { rounded }
}

/// Adds `delta` to `value` and snaps/clamps the result into `[min, max]` at `decimals`.
pub(crate) fn step_value(value: f64, delta: f64, min: f64, max: f64, decimals: usize) -> f64 {
    snap_and_clamp(value + delta, min, max, decimals)
}

/// What committing `text` does: the number in the range at `decimals`, or a revert.
fn commit(text: &str, min: f64, max: f64, decimals: usize) -> NumberEvent {
    match parse_number(text) {
        Some(v) => NumberEvent::Commit(snap_and_clamp(v, min, max, decimals)),
        None => NumberEvent::Revert,
    }
}

/// A number field with a button on each side: the text is committed by Enter or by the focus
/// leaving, the arrow keys (and Page keys, ten steps) step it, the buttons step it, and a tool
/// can increment, decrement or set it. `min`, `max`, `step` and `decimals` shape it. The names
/// of the buttons are the app's.
pub struct Stepper<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    decimals: usize,
    value: f64,
    draft: Option<String>,
    decrease: String,
    increase: String,
    value_text: Option<String>,
    disabled: bool,
    invalid: bool,
    on_event: Option<Handler<S, NumberEvent>>,
}

impl<S: 'static> Stepper<S> {
    /// Creates a numeric stepper with accessible labels for the field and step buttons.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        decrease_label: impl Into<String>,
        increase_label: impl Into<String>,
    ) -> Stepper<S> {
        Stepper {
            key: key.into(),
            label: label.into(),
            min: f64::MIN,
            max: f64::MAX,
            step: 1.0,
            decimals: 0,
            value: 0.0,
            draft: None,
            decrease: decrease_label.into(),
            increase: increase_label.into(),
            value_text: None,
            disabled: false,
            invalid: false,
            on_event: None,
        }
    }

    /// Sets the minimum and maximum allowed values.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max.max(min);
        self
    }

    /// Sets the amount added or subtracted per step.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// How many places the value is written with and rounded to.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// Sets the current numeric value.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// The text being typed, when it is not the value.
    pub fn draft(mut self, draft: Option<&str>) -> Self {
        self.draft = draft.map(String::from);
        self
    }

    /// The value in words for tools ("12 px"); the number alone when none is given.
    pub fn value_text(mut self, words: impl Into<String>) -> Self {
        self.value_text = Some(words.into());
        self
    }

    /// Disables the stepper when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the stepper value as invalid when `true`.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Sets the handler called for stepper events.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, NumberEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// The stepper shows and changes the model `get` finds in the state.
    pub fn bind(self, model: &NumberModel, get: fn(&mut S) -> &mut NumberModel) -> Self {
        self.value(model.value)
            .draft(model.draft())
            .on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// Builds the stepper element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (min, max, step, decimals) = (self.min, self.max, self.step, self.decimals);
        let raw = if self.value.is_finite() {
            self.value
        } else {
            0.0_f64.clamp(min, max)
        };
        let value = raw.clamp(min, max);
        let written = cx.number(value, decimals);
        let shown = self.draft.clone().unwrap_or_else(|| written.clone());
        let key = self.key.as_str().to_string();
        let emit = self.on_event;
        // A step goes from the text when it is a number, else from the value.
        let base = self
            .draft
            .as_deref()
            .and_then(parse_number)
            .map_or(value, |v| v.clamp(min, max));
        let stepped = move |to: f64| snap_and_clamp(to, min, max, decimals);

        let button = |name: &str, label: &str, glyph: El<S>, to: f64, enabled: bool| {
            let mut b = row()
                .key(format!("{key}:{name}"))
                .role(Role::Button)
                .label(label.to_string())
                .size(28.0, 28.0)
                .shrink(0.0)
                .radius(t.radii.small)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                .animate(quick(t))
                .center()
                .child(glyph);
            if let (Some(h), true) = (&emit, enabled) {
                let h = Rc::clone(h);
                b = b.on_press_with(move |s, a| h(s, a, NumberEvent::Step(stepped(to))));
            }
            crate::look::pressable(t, b, self.disabled || !enabled)
        };
        let ink = c.text_strong;
        let minus = button(
            "dec",
            &self.decrease,
            el().size(10.0, 1.5).radius(0.75).fill(ink),
            base - step,
            base > min,
        );
        let plus = button(
            "inc",
            &self.increase,
            icon(Builtin::Plus).size(13.0).color(ink).el(),
            base + step,
            base < max,
        );

        let focused = cx.focus_within(&key);
        let field_key = format!("{key}:field");
        let est_w = (shown
            .chars()
            .map(|ch| if ch == '.' || ch == ',' { 4.0 } else { 7.6 })
            .sum::<f32>()
            + 8.0)
            .clamp(24.0, 140.0);
        let mut field = text_field(field_key.clone())
            .label(self.label.clone())
            .value(&shown)
            .invalid(self.invalid)
            .focus_ring(weft::Color::TRANSPARENT)
            .h_full()
            .font_size(crate::look::input_font_size(t))
            .text_align(weft::TextAlign::Center)
            .color(c.text_strong)
            .disabled(self.disabled);
        field = if focused {
            field.grow(1.0).min_w(48.0).pad_xy(t.spacing.s2, 0.0)
        } else {
            field.w(est_w).shrink(0.0)
        };
        if let Some(h) = &emit {
            let (edit, submit, keys) = (Rc::clone(h), Rc::clone(h), Rc::clone(h));
            let typed = shown.clone();
            field = field
                .on_change(move |s, a, new: &str| edit(s, a, NumberEvent::Edit(new.to_string())))
                .on_submit(move |s, a| submit(s, a, commit(&typed, min, max, decimals)))
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let delta = match ev.key.as_str() {
                        "ArrowUp" => step,
                        "ArrowDown" => -step,
                        "PageUp" => 10.0 * step,
                        "PageDown" => -10.0 * step,
                        _ => return false,
                    };
                    keys(
                        s,
                        a,
                        NumberEvent::Step(step_value(base, delta, min, max, decimals)),
                    );
                    true
                });
        }

        let border_col = if self.invalid {
            c.danger
        } else if focused {
            c.accent
        } else {
            crate::look::control_border(t)
        };
        let mut field_wrap = row().w(0.0).grow(1.0).h_full().center().child(field);
        if !self.disabled {
            field_wrap = field_wrap
                .cursor(weft::Cursor::Text)
                .on_press_with(move |_, a| a.focus(field_key.clone()));
        }
        let mut group = row()
            .key(key.clone())
            .role(Role::Group)
            .label(self.label.clone())
            .range(value, min, max, step)
            .value_text(self.value_text.unwrap_or_else(|| written.clone()))
            .h(36.0)
            .align(Align::Center)
            .gap(t.spacing.s1)
            .pad_xy(3.0, 0.0)
            .fill(c.raised)
            .border(1.0, border_col)
            .hover_border(if self.invalid {
                c.danger
            } else if focused {
                c.accent
            } else {
                c.line_strong
            })
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t))
            .child(minus)
            .child(field_wrap)
            .child(plus);
        if let (Some(h), false) = (emit, self.disabled) {
            let (blur, adjust) = (Rc::clone(&h), h);
            let typed = shown;
            group = group
                .on_focus_change_with(move |s, a, within| {
                    // Leaving the field commits what was typed, once.
                    if !within && typed != written {
                        blur(s, a, commit(&typed, min, max, decimals));
                    }
                })
                .on_adjust_with(move |s, a, adjust_to| {
                    let to = match adjust_to {
                        Adjust::Increment => base + step,
                        Adjust::Decrement => base - step,
                        Adjust::Set(v) => {
                            if !v.is_finite() {
                                return;
                            }
                            v
                        }
                    };
                    adjust(s, a, NumberEvent::Step(stepped(to)));
                });
        }
        group
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_becomes_a_number_in_range_at_the_decimals() {
        assert_eq!(commit("12.345", 0.0, 100.0, 1), NumberEvent::Commit(12.3));
        assert_eq!(commit("250", 0.0, 100.0, 0), NumberEvent::Commit(100.0));
        assert_eq!(commit("-5", 0.0, 100.0, 0), NumberEvent::Commit(0.0));
        assert_eq!(commit(" 3,5 ", 0.0, 10.0, 1), NumberEvent::Commit(3.5));
    }

    #[test]
    fn text_that_is_not_a_number_reverts() {
        assert_eq!(commit("abc", 0.0, 10.0, 0), NumberEvent::Revert);
        assert_eq!(commit("", 0.0, 10.0, 0), NumberEvent::Revert);
        assert_eq!(commit("inf", 0.0, 10.0, 0), NumberEvent::Revert);
    }

    #[test]
    fn a_commit_or_a_revert_ends_the_draft() {
        let mut m = NumberModel::new(5.0);
        m.apply(NumberEvent::Edit("7x".into()));
        assert_eq!(m.draft(), Some("7x"));
        m.apply(NumberEvent::Revert);
        assert_eq!((m.value(), m.draft()), (5.0, None));
        m.apply(NumberEvent::Edit("9".into()));
        m.apply(NumberEvent::Commit(9.0));
        assert_eq!((m.value(), m.draft()), (9.0, None));
    }

    #[test]
    fn shared_numeric_core_handles_snapping_stepping_and_scripts() {
        assert_eq!(snap_and_clamp(-0.0001, -10.0, 10.0, 2), 0.0);
        assert_eq!(snap_and_clamp(f64::NAN, 2.0, 10.0, 1), 2.0);
        assert_eq!(snap_and_clamp(5.0, 10.0, 0.0, 0), 5.0);
        assert_eq!(step_value(9.5, 1.0, 0.0, 10.0, 1), 10.0);
        assert_eq!(step_value(0.25, -0.5, 0.0, 10.0, 2), 0.0);
        assert_eq!(parse_number("١٢٫٥"), Some(12.5));
        assert_eq!(parse_number("NaN"), None);
    }
}
