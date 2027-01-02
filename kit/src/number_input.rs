//! [`NumberInput`]: a number field on an [`InputShell`]: type a number, step it with the keys or
//! its buttons, or drag its handle to scrub it, and it is kept inside a range.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Builtin, Color, Cursor, Cx, DragEvent, DragPhase, El, FIELD_TEXT_INSET,
    Key, KeyEvent, Role, row, text, text_field,
};

use crate::button::IconButton;
use crate::choice::Tone;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{Handler, Inset, hover_surface, quick};

/// What a [`NumberInput`] tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum NumberEvent {
    /// The person typed: the text now in the field, which is not yet the value.
    Edit(String),
    /// The text was accepted (Enter, or the focus left): the value, limited to the range and
    /// rounded to the decimals.
    Commit(f64),
    /// The text was not a number (Enter, or the focus left): the field shows the value again.
    Revert,
    /// A key, a button, a scrub or an assistive tool asked for this value.
    Step(f64),
    /// A drag on the handle began from the value (the value before it).
    ScrubStart(f64),
    /// The drag on the handle ended.
    ScrubEnd,
}

/// What a [`NumberInput`] needs the app to keep: the value, the text being typed until it is
/// committed, and where a scrub began. Keep one in the state and bind the field to it
/// ([`NumberInput::bind`]).
#[derive(Clone, Debug, PartialEq)]
pub struct NumberModel {
    value: f64,
    draft: Option<String>,
    scrub_origin: Option<f64>,
}

impl NumberModel {
    /// Creates a number model initialised with `value`.
    pub fn new(value: f64) -> NumberModel {
        NumberModel {
            value,
            draft: None,
            scrub_origin: None,
        }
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

    /// `true` while the handle is being dragged.
    pub fn is_scrubbing(&self) -> bool {
        self.scrub_origin.is_some()
    }

    /// The value a drag of `dx` px on the handle comes to from where the drag began: a step per
    /// 4 px, times `multiplier` (`0.1` fine, `1.0`, `10.0` coarse), kept in the range at the
    /// decimals. The value itself when no drag is on.
    #[allow(clippy::too_many_arguments)]
    pub fn scrub_value(
        &self,
        dx: f32,
        step: f64,
        min: f64,
        max: f64,
        decimals: usize,
        multiplier: f64,
    ) -> f64 {
        let origin = self.scrub_origin.unwrap_or(self.value);
        let delta = (f64::from(dx) / 4.0) * step * multiplier;
        step_value(origin, delta, min, max, decimals)
    }

    /// Updates the model from an event of its field.
    pub fn apply(&mut self, ev: NumberEvent) {
        match ev {
            NumberEvent::Edit(text) => self.draft = Some(text),
            NumberEvent::Commit(v) | NumberEvent::Step(v) => {
                self.value = v;
                self.draft = None;
            }
            NumberEvent::Revert => self.draft = None,
            NumberEvent::ScrubStart(origin) => {
                self.draft = None;
                self.scrub_origin = Some(origin);
            }
            NumberEvent::ScrubEnd => self.scrub_origin = None,
        }
    }
}

/// The marks the window writes numbers with, so that a field reads back what it wrote.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Marks {
    group: Option<char>,
    decimal: char,
    /// How many digits a group before the last one has: two in Indian numbers, else three.
    middle: usize,
    /// Whether the number of the field is written with the group mark.
    grouped: bool,
}

impl Marks {
    /// The marks of `probe`, which is 1234567.5 as the window writes it with one place, for a
    /// field whose value it writes as `written`.
    pub(crate) fn of(probe: &str, written: &str) -> Marks {
        let probe: Vec<char> = western_digits(probe)
            .trim_matches(|c: char| !c.is_ascii_digit())
            .chars()
            .collect();
        let decimal = probe
            .len()
            .checked_sub(2)
            .map(|i| probe[i])
            .filter(|c| !c.is_ascii_digit())
            .unwrap_or('.');
        let group = probe
            .iter()
            .copied()
            .find(|&c| !c.is_ascii_digit() && c != decimal);
        let whole: String = probe.iter().take_while(|&&c| c != decimal).collect();
        let sizes: Vec<usize> = group.map_or_else(Vec::new, |g| {
            whole.split(g).map(|part| part.chars().count()).collect()
        });
        let middle = match sizes[..] {
            [.., middle, _] if sizes.len() > 2 => middle,
            _ => 3,
        };
        Marks {
            group,
            decimal,
            middle,
            grouped: group.is_some_and(|g| western_digits(written).contains(g)),
        }
    }
}

/// `text` with the digits of other scripts (Arabic-Indic, Persian), their separators and the
/// minus sign as a number format writes them, in the form Rust reads.
fn western_digits(text: &str) -> String {
    text.trim()
        .chars()
        .filter(|&c| c != '\u{200f}' && c != '\u{200e}' && c != '\u{61c}')
        .map(|c| match c {
            '\u{660}'..='\u{669}' => char::from(b'0' + (c as u32 - 0x660) as u8),
            '\u{6f0}'..='\u{6f9}' => char::from(b'0' + (c as u32 - 0x6f0) as u8),
            '\u{66b}' => '.',
            '\u{2212}' => '-',
            c => c,
        })
        .collect()
}

/// Parses numeric text into a finite `f64`. The window's group mark is taken where it parts
/// whole groups before the decimal mark; in a field that writes groups, one may also be longer
/// than its size, as digits typed into it make it. Anything else with the mark is no number and
/// the value stays. The one exception is a decimal mark typed by hand: a lone `,` or `.` that
/// is the group mark, before one or two digits, in a field that writes no group. A comma stands
/// for `.` when there is none.
pub(crate) fn parse_number(text: &str, marks: Marks) -> Option<f64> {
    let mut t = western_digits(text);
    if let Some(g) = marks.group {
        if g.is_whitespace() {
            t = t
                .chars()
                .map(|c| if c.is_whitespace() { g } else { c })
                .collect();
        } else if g == '\u{2019}' {
            t = t.replace('\'', "\u{2019}");
        }
        if t.contains(g) {
            t = ungroup(&t, g, marks)?;
        }
    }
    let t = if t.contains('.') {
        t
    } else {
        t.replace(',', ".")
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// `t`, which has the group mark `g`, without it and with `.` for its decimal mark; `None`
/// when the marks part no number.
fn ungroup(t: &str, g: char, marks: Marks) -> Option<String> {
    let body = t.strip_prefix(['-', '+']).unwrap_or(t);
    let sign = &t[..t.len() - body.len()];
    let (whole, fraction) = match body.split_once(marks.decimal) {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (body, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let groups: Vec<&str> = whole.split(g).collect();
    let last = groups.len() - 1;
    let grouped = last > 0
        && fraction.is_none_or(digits)
        && groups.iter().enumerate().all(|(i, group)| {
            let full = if i == last { 3 } else { marks.middle };
            digits(group)
                && if i == 0 {
                    !group.is_empty()
                        && !group.starts_with('0')
                        && (marks.grouped || group.len() <= full)
                } else {
                    group.len() == full || (marks.grouped && group.len() > full)
                }
        });
    if grouped {
        let point = fraction.map_or_else(String::new, |f| format!(".{f}"));
        return Some(format!("{sign}{}{point}", groups.concat()));
    }
    let (whole, fraction) = t.split_once(g)?;
    let typed = !marks.grouped
        && matches!(g, ',' | '.')
        && !t.contains(marks.decimal)
        && (1..=2).contains(&fraction.len())
        && digits(fraction);
    typed.then(|| format!("{whole}.{fraction}"))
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
pub(crate) fn commit(text: &str, marks: Marks, min: f64, max: f64, decimals: usize) -> NumberEvent {
    match parse_number(text, marks) {
        Some(v) => NumberEvent::Commit(snap_and_clamp(v, min, max, decimals)),
        None => NumberEvent::Revert,
    }
}

/// A number field on an [`InputShell`]. The text is committed by Enter or by the focus leaving
/// (and reverts when it is not a number); Up and Down step it (ten steps with Shift, and with
/// Page Up and Page Down); a tool can increment, decrement or set it; and `min`, `max`, `step`
/// and `decimals` shape it. It can have buttons that step it ([`NumberInput::steppers`]), a
/// handle before it that scrubs it when dragged sideways ([`NumberInput::scrub`]; Escape
/// mid-drag goes back), and a unit after it. Its parts are keyed `{key}:field`, `{key}:dec`,
/// `{key}:inc` and `{key}:scrub`.
pub struct NumberInput<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    decimals: usize,
    value: f64,
    draft: Option<String>,
    scrub_origin: Option<f64>,
    steppers: Option<(String, String)>,
    scrub: Option<String>,
    unit: Option<String>,
    value_text: Option<String>,
    size: InputSize,
    disabled: bool,
    invalid: bool,
    on_event: Option<Handler<S, NumberEvent>>,
    trailing: Option<El<S>>,
}

impl<S: 'static> NumberInput<S> {
    /// A number field keyed `key`, named `label` for tools, with the value `0`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> NumberInput<S> {
        NumberInput {
            key: key.into(),
            label: label.into(),
            min: f64::MIN / 2.0,
            max: f64::MAX / 2.0,
            step: 1.0,
            decimals: 0,
            value: 0.0,
            draft: None,
            scrub_origin: None,
            steppers: None,
            scrub: None,
            unit: None,
            value_text: None,
            size: InputSize::Medium,
            disabled: false,
            invalid: false,
            on_event: None,
            trailing: None,
        }
    }

    /// Sets the minimum and maximum allowed values.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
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

    /// Sets the current value.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// The text being typed, when it is not the value.
    pub fn draft(mut self, draft: Option<&str>) -> Self {
        self.draft = draft.map(String::from);
        self
    }

    /// Buttons after the field that step it down and up, with these names (the app's: "Fewer",
    /// "More"). Each is off at its end of the range.
    pub fn steppers(mut self, decrease: impl Into<String>, increase: impl Into<String>) -> Self {
        self.steppers = Some((decrease.into(), increase.into()));
        self
    }

    /// A handle before the field with these short words (`"W"`, `"Opacity"`): dragging it
    /// sideways scrubs the value, a step per 4 px. It needs [`NumberInput::bind`] to remember
    /// where the drag began.
    pub fn scrub(mut self, words: impl Into<String>) -> Self {
        self.scrub = Some(words.into());
        self
    }

    /// Quiet words after the number (`"px"`, `"%"`); tools hear them after it too.
    pub fn unit(mut self, words: impl Into<String>) -> Self {
        self.unit = Some(words.into());
        self
    }

    /// The value in words for tools ("12 px"); the number and its unit when none is given.
    pub fn value_text(mut self, words: impl Into<String>) -> Self {
        self.value_text = Some(words.into());
        self
    }

    /// Sets the height ([`InputSize::Medium`] unless told otherwise).
    pub fn size(mut self, size: InputSize) -> Self {
        self.size = size;
        self
    }

    /// A control at the end of the frame (a unit switch).
    pub(crate) fn trailing(mut self, el: El<S>) -> Self {
        self.trailing = Some(el);
        self
    }

    /// Disables the field when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the value as not valid when `true`.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Sets the handler of the field's events.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, NumberEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// The field shows and changes the model `get` finds in the state; `on_change`, when given,
    /// hears each new value as well.
    pub fn bind(mut self, model: &NumberModel, get: fn(&mut S) -> &mut NumberModel) -> Self {
        self.value = model.value;
        self.draft = model.draft.clone();
        self.scrub_origin = model.scrub_origin;
        let then = self.on_event.take();
        self.on_event = Some(Rc::new(move |s, a, ev: NumberEvent| {
            get(s).apply(ev.clone());
            if let Some(h) = &then {
                h(s, a, ev);
            }
        }));
        self
    }

    /// Runs with each new value (a commit, a step, a scrub). Call it before
    /// [`NumberInput::bind`] for the model to change first.
    pub fn on_change(self, f: impl Fn(&mut S, &mut Act, f64) + 'static) -> Self {
        self.on_event(move |s, a, ev| {
            if let NumberEvent::Commit(v) | NumberEvent::Step(v) = ev {
                f(s, a, v);
            }
        })
    }

    /// Builds the number field element.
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
        let marks = Marks::of(&cx.number(1_234_567.5, 1), &written);
        let key = self.key.as_str().to_string();
        let emit = self.on_event;
        let live = !self.disabled;
        // A step goes from the text when it is a number, else from the value.
        let base = self
            .draft
            .as_deref()
            .and_then(|d| parse_number(d, marks))
            .map_or(value, |v| v.clamp(min, max));
        let stepped = move |to: f64| snap_and_clamp(to, min, max, decimals);
        let scrubbing = self.scrub_origin.is_some();
        let origin = self.scrub_origin.unwrap_or(value);
        let focused = live && (cx.focus_within(&key) || scrubbing);
        let field_key = format!("{key}:field");
        let text_size = self.size.text_size(t);

        let mut shell = InputShell::new()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label.clone())
            .size(self.size)
            .focused(focused)
            .inner_focus(cx.focus_within(&key) && !cx.is_focused(&field_key))
            .invalid(self.invalid)
            .disabled(self.disabled)
            .gap(t.spacing.s1)
            .pad_x(
                self.size.pad_x() - FIELD_TEXT_INSET,
                if self.steppers.is_some() {
                    Inset::of(t).pad(1.0)
                } else {
                    self.size.pad_x() - FIELD_TEXT_INSET
                },
            );

        if let Some(words) = self.scrub {
            let wash = if scrubbing {
                c.accent
                    .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.10 })
            } else {
                c.sunken
            };
            let mut handle = row()
                .key(format!("{key}:scrub"))
                .h_full()
                .align(Align::Center)
                .pad_xy(10.0, 0.0)
                .shrink(0.0)
                .fill(wash)
                .cursor(if live {
                    Cursor::ResizeX
                } else {
                    Cursor::Default
                })
                .animate(quick(t))
                .child(
                    text(words)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if scrubbing { c.accent } else { c.text_muted }),
                );
            if live {
                handle = handle.hover_fill(hover_surface(t, wash));
                if let Some(h) = &emit {
                    let h = Rc::clone(h);
                    let focus = field_key.clone();
                    handle = handle.on_drag_with(move |s, a, ev: DragEvent| match ev.phase {
                        DragPhase::Start => {
                            a.focus(focus.clone());
                            h(s, a, NumberEvent::ScrubStart(value));
                        }
                        DragPhase::Move => {
                            let dx = if ev.rtl { -ev.dx } else { ev.dx };
                            let to = step_value(
                                origin,
                                (f64::from(dx) / 4.0) * step,
                                min,
                                max,
                                decimals,
                            );
                            h(s, a, NumberEvent::Step(to));
                        }
                        DragPhase::End => h(s, a, NumberEvent::ScrubEnd),
                    });
                }
            }
            shell = shell.lead(handle);
        }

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
            .focus_ring(Color::TRANSPARENT)
            .h_full()
            .min_w(est_w)
            .grow(1.0)
            .align(Align::Center)
            .font_size(text_size)
            .color(c.text_strong)
            .disabled(self.disabled);
        if let (Some(h), true) = (&emit, live) {
            let (edit, submit, keys) = (Rc::clone(h), Rc::clone(h), Rc::clone(h));
            let typed = shown.clone();
            field = field
                .on_change(move |s: &mut S, a: &mut Act, new: &str| {
                    edit(s, a, NumberEvent::Edit(new.to_string()))
                })
                .on_submit(move |s, a| submit(s, a, commit(&typed, marks, min, max, decimals)))
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let delta = match ev.key.as_str() {
                        "ArrowUp" if m.shift => 10.0 * step,
                        "ArrowDown" if m.shift => -10.0 * step,
                        "ArrowUp" => step,
                        "ArrowDown" => -step,
                        "PageUp" => 10.0 * step,
                        "PageDown" => -10.0 * step,
                        "Escape" if scrubbing => {
                            keys(s, a, NumberEvent::ScrubEnd);
                            keys(s, a, NumberEvent::Step(origin));
                            return true;
                        }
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
        shell = shell.child(field);

        let unit_words = self.unit.filter(|u| !u.is_empty());
        if let Some(unit) = &unit_words {
            shell = shell.child(
                text(unit.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .shrink(0.0),
            );
        }

        if let Some(el) = self.trailing {
            shell = shell.trailing(el);
        }

        if let Some((decrease, increase)) = self.steppers {
            let action = self.size.action();
            let button = |name: &str, label: String, glyph: Builtin, to: f64, enabled: bool| {
                let mut b = IconButton::new(format!("{key}:{name}"), label, glyph)
                    .size(action)
                    .tone(Tone::Neutral)
                    .disabled(self.disabled || !enabled);
                if let Some(h) = &emit {
                    let h = Rc::clone(h);
                    b = b.on_press(move |s, a| h(s, a, NumberEvent::Step(stepped(to))));
                }
                b.build(cx)
            };
            shell = shell
                .trailing(button(
                    "dec",
                    decrease,
                    Builtin::ChevronDown,
                    base - step,
                    base > min,
                ))
                .trailing(button(
                    "inc",
                    increase,
                    Builtin::ChevronUp,
                    base + step,
                    base < max,
                ));
        }

        let spoken = self.value_text.unwrap_or_else(|| match &unit_words {
            Some(u) => format!("{written} {u}"),
            None => written.clone(),
        });
        let mut group = shell
            .build(cx)
            .range(value, min, max, step)
            .value_text(spoken);
        if let (Some(h), true) = (emit, live) {
            let (blur, adjust) = (Rc::clone(&h), h);
            let typed = shown;
            group = group
                .on_focus_change_with(move |s, a, within| {
                    // Leaving the field commits what was typed, once.
                    if !within && typed != written {
                        blur(s, a, commit(&typed, marks, min, max, decimals));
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

    const PLAIN: Marks = Marks {
        group: None,
        decimal: '.',
        middle: 3,
        grouped: false,
    };

    #[test]
    fn a_number_is_read_back_as_each_language_writes_it() {
        for tag in [
            "en-US", "de-DE", "fr-FR", "vi-VN", "sv-SE", "hi-IN", "de-CH", "ar-EG",
        ] {
            let f = weft::Formats::for_locale(tag);
            for v in [1234.0, -1234567.5, 0.5, 12.0] {
                let written = f.number(v, 1);
                let marks = Marks::of(&f.number(1_234_567.5, 1), &written);
                assert_eq!(parse_number(&written, marks), Some(v), "{tag} {written}");
            }
        }
    }

    #[test]
    fn a_text_whose_marks_part_no_number_is_none() {
        // The tag, what the field writes, what was typed, and what that is.
        let cases: &[(&str, &str, &str, Option<f64>)] = &[
            ("en-US", "12", "1.234,50", None),
            ("en-US", "12", "1,2,3", None),
            ("en-US", "12", "12,34.5", None),
            ("en-US", "12", "1,23,456", None),
            ("en-US", "12", "0,125", None),
            ("en-US", "12", "1,234.5", Some(1234.5)),
            ("en-US", "12", "-1,234,567", Some(-1_234_567.0)),
            ("en-US", "12", "1,5", Some(1.5)),
            ("en-US", "1,234", "1,23", None),
            ("en-US", "1,234", "1,2345", Some(12345.0)),
            ("en-US", "1,234", "1,2345.5", Some(12345.5)),
            ("en-US", "12,345", "121,345", Some(121_345.0)),
            ("en-US", "1,234,567", "1,2934,567", Some(12_934_567.0)),
            ("en-US", "1,234", "1,5", None),
            ("de-DE", "1.234", "1.2345", Some(12345.0)),
            ("de-DE", "12", "0.125", None),
            ("de-DE", "12", "1,234.5", None),
            ("de-DE", "12", "1.5", Some(1.5)),
            ("de-DE", "12", "1.234,5", Some(1234.5)),
            ("de-DE", "1.234", "1.5", None),
            ("fr-FR", "12", "1 2 3", None),
            ("fr-FR", "12", "1 234,5", Some(1234.5)),
            ("fr-FR", "12", "12 34", None),
            ("fr-FR", "12", "1 50", None),
            ("de-CH", "12", "1\u{2019}5", None),
            ("de-CH", "12", "1'234.5", Some(1234.5)),
            ("hi-IN", "12", "12,34,567", Some(1_234_567.0)),
            ("hi-IN", "12", "123,456", None),
        ];
        for &(tag, written, typed, want) in cases {
            let f = weft::Formats::for_locale(tag);
            let marks = Marks::of(&f.number(1_234_567.5, 1), written);
            assert_eq!(parse_number(typed, marks), want, "{tag} {written} {typed}");
        }
    }

    #[test]
    fn text_becomes_a_number_in_range_at_the_decimals() {
        assert_eq!(
            commit("12.345", PLAIN, 0.0, 100.0, 1),
            NumberEvent::Commit(12.3)
        );
        assert_eq!(
            commit("250", PLAIN, 0.0, 100.0, 0),
            NumberEvent::Commit(100.0)
        );
        assert_eq!(commit("-5", PLAIN, 0.0, 100.0, 0), NumberEvent::Commit(0.0));
        assert_eq!(
            commit(" 3,5 ", PLAIN, 0.0, 10.0, 1),
            NumberEvent::Commit(3.5)
        );
    }

    #[test]
    fn text_that_is_not_a_number_reverts() {
        assert_eq!(commit("abc", PLAIN, 0.0, 10.0, 0), NumberEvent::Revert);
        assert_eq!(commit("", PLAIN, 0.0, 10.0, 0), NumberEvent::Revert);
        assert_eq!(commit("inf", PLAIN, 0.0, 10.0, 0), NumberEvent::Revert);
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
    fn a_scrub_steps_from_where_it_began_and_ends() {
        let mut m = NumberModel::new(50.0);
        m.apply(NumberEvent::ScrubStart(50.0));
        assert!(m.is_scrubbing());
        assert_eq!(m.scrub_value(40.0, 1.0, 0.0, 100.0, 0, 1.0), 60.0);
        assert_eq!(m.scrub_value(40.0, 1.0, 0.0, 100.0, 1, 0.1), 51.0);
        assert_eq!(m.scrub_value(40.0, 1.0, 0.0, 100.0, 0, 10.0), 100.0);
        m.apply(NumberEvent::Step(60.0));
        assert_eq!(m.scrub_value(4.0, 1.0, 0.0, 100.0, 0, 1.0), 51.0);
        m.apply(NumberEvent::ScrubEnd);
        assert!(!m.is_scrubbing());
    }

    #[test]
    fn shared_numeric_core_handles_snapping_stepping_and_scripts() {
        assert_eq!(snap_and_clamp(-0.0001, -10.0, 10.0, 2), 0.0);
        assert_eq!(snap_and_clamp(f64::NAN, 2.0, 10.0, 1), 2.0);
        assert_eq!(snap_and_clamp(5.0, 10.0, 0.0, 0), 5.0);
        assert_eq!(step_value(9.5, 1.0, 0.0, 10.0, 1), 10.0);
        assert_eq!(step_value(0.25, -0.5, 0.0, 10.0, 2), 0.0);
        assert_eq!(parse_number("١٢٫٥", PLAIN), Some(12.5));
        assert_eq!(parse_number("NaN", PLAIN), None);
    }
}
