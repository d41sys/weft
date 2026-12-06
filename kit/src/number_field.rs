//! Scrubbable numeric field ([`NumberField`]) with horizontal pointer-drag scrubbing,
//! `Shift` fine / `Alt` coarse precision modifiers, unit suffixes, and keyboard stepping.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Color, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Role, row,
    text, text_field,
};

use crate::look::{Handler, hover_surface, quick};

/// Interaction state for a [`NumberField`] stored in application state `S`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NumberFieldModel {
    draft: Option<String>,
    scrubbing: bool,
    scrub_origin: f64,
}

impl NumberFieldModel {
    /// Creates an idle number field model.
    pub fn new() -> NumberFieldModel {
        NumberFieldModel::default()
    }

    /// Returns `true` while the user is actively dragging the scrub handle.
    pub fn is_scrubbing(&self) -> bool {
        self.scrubbing
    }

    /// Starts a horizontal scrub gesture from `origin`.
    pub fn begin_scrub(&mut self, origin: f64) {
        self.draft = None;
        self.scrubbing = true;
        self.scrub_origin = origin;
    }

    /// Computes the scrubbed value for horizontal drag delta `dx` given `step`, `min`, `max`,
    /// `decimals`, and precision multiplier (`0.1` fine, `1.0` normal, `10.0` coarse).
    pub fn update_scrub(
        &self,
        dx: f32,
        step: f64,
        min: f64,
        max: f64,
        decimals: usize,
        multiplier: f64,
    ) -> f64 {
        let raw = self.scrub_origin + (f64::from(dx) / 4.0) * step * multiplier;
        snap_and_clamp(raw, min, max, decimals)
    }

    /// Ends an active scrub gesture.
    pub fn end_scrub(&mut self) {
        self.scrubbing = false;
    }

    /// Cancels an active scrub gesture and returns the original starting value.
    pub fn cancel_scrub(&mut self) -> Option<f64> {
        if self.scrubbing {
            self.scrubbing = false;
            Some(self.scrub_origin)
        } else {
            None
        }
    }

    /// Updates the free-typed draft string.
    pub fn edit(&mut self, text: &str) {
        self.draft = Some(text.to_string());
    }

    /// Commits the current draft if valid, returning the parsed clamped number.
    pub fn commit(&mut self, min: f64, max: f64, decimals: usize) -> Option<f64> {
        let draft = self.draft.take()?;
        let parsed: f64 = draft.trim().parse().ok()?;
        if !parsed.is_finite() {
            return None;
        }
        Some(snap_and_clamp(parsed, min, max, decimals))
    }

    /// Discards any uncommitted draft text.
    pub fn revert(&mut self) {
        self.draft = None;
    }
}

/// Rounds `value` to `decimals` fractional digits and clamps into `[min, max]`.
pub fn snap_and_clamp(value: f64, min: f64, max: f64, decimals: usize) -> f64 {
    let clamped = value.clamp(min, max);
    let factor = 10f64.powi(decimals as i32);
    let rounded = (clamped * factor).round() / factor;
    if rounded == -0.0 { 0.0 } else { rounded }
}

type NumberFieldGetter<S> = fn(&mut S) -> &mut NumberFieldModel;

/// A scrubbable numeric input (inspired by studio parameter fields and Rune `NumberField`).
///
/// Drag horizontally across the leading label or grip handle to scrub smoothly; hold `Shift` for
/// 0.1× precision or `Alt` for 10× coarse stepping, or press `Escape` mid-drag to revert.
pub struct NumberField<S> {
    key: Key,
    label: String,
    prefix: String,
    unit: Option<String>,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    decimals: usize,
    disabled: bool,
    model: Option<(NumberFieldModel, NumberFieldGetter<S>)>,
    on_change: Option<Handler<S, f64>>,
}

impl<S: 'static> NumberField<S> {
    /// Creates a scrubbable number field with `key`, accessible `label`, and `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: f64) -> NumberField<S> {
        let label = label.into();
        let prefix = label
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_default();
        NumberField {
            key: key.into(),
            label,
            prefix,
            unit: None,
            value,
            min: f64::MIN / 2.0,
            max: f64::MAX / 2.0,
            step: 1.0,
            decimals: 0,
            disabled: false,
            model: None,
            on_change: None,
        }
    }

    /// Sets the short leading scrub handle label (e.g. `"W"`, `"X"`, `"Opacity"`).
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = prefix.into();
        self
    }

    /// Sets an optional trailing unit suffix (e.g. `"px"`, `"%"`, `"ms"`, `"°"`).
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Sets the inclusive `[min, max]` bounds.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = max.max(min);
        self
    }

    /// Sets the step increment for keyboard arrows and scrubbing.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step.abs().max(1e-6);
        self
    }

    /// Sets the number of decimal places shown and snapped to.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(6);
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Binds drag-scrub and draft editing state to a [`NumberFieldModel`] in `S`.
    pub fn bind(
        mut self,
        model: &NumberFieldModel,
        get: fn(&mut S) -> &mut NumberFieldModel,
    ) -> Self {
        self.model = Some((model.clone(), get));
        self
    }

    /// Called whenever the numeric value changes via scrub, arrows, or committed edit.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f64) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the scrubbable number field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let focused = !self.disabled && cx.focus_within(self.key.as_str());
        let scrubbing = self.model.as_ref().is_some_and(|(m, _)| m.is_scrubbing());
        let written = format_num(self.value, self.decimals);
        let value_text = match &self.unit {
            Some(u) if !u.is_empty() => format!("{written} {u}"),
            _ => written.clone(),
        };
        let shown = self
            .model
            .as_ref()
            .and_then(|(m, _)| m.draft.clone())
            .unwrap_or(written);

        let border_color = if scrubbing || focused {
            c.accent
        } else {
            c.line
        };

        let mut shell = row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label.clone())
            .range(self.value, self.min, self.max, self.step)
            .value_text(value_text)
            .w_full()
            .h(36.0)
            .align(Align::Center)
            .fill(if self.disabled { c.sunken } else { c.raised })
            .border(1.0, border_color)
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t));
        if self.disabled {
            shell = shell.disabled(true).opacity(0.55);
        } else if let Some(ref on_adjust) = self.on_change {
            let on_adjust = Rc::clone(on_adjust);
            let value = self.value;
            let step = self.step;
            let min = self.min;
            let max = self.max;
            let decimals = self.decimals;
            let get_opt = self.model.as_ref().map(|(_, get)| *get);
            shell = shell.on_adjust_with(move |s, a, adjust| {
                let raw = match adjust {
                    Adjust::Increment => value + step,
                    Adjust::Decrement => value - step,
                    Adjust::Set(v) if v.is_finite() => v,
                    Adjust::Set(_) => return,
                };
                let next = snap_and_clamp(raw, min, max, decimals);
                if let Some(get) = get_opt {
                    get(s).revert();
                }
                on_adjust(s, a, next);
            });
        }

        // Leading scrub handle
        let handle_bg = if scrubbing {
            c.accent
                .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.10 })
        } else {
            c.sunken
        };
        let handle_ink = if scrubbing { c.accent } else { c.text_muted };
        let mut handle = row()
            .key(format!("{}:scrub", self.key))
            .h_full()
            .align(Align::Center)
            .gap(4.0)
            .pad_xy(10.0, 0.0)
            .shrink(0.0)
            .fill(handle_bg)
            .hover_fill(if self.disabled {
                handle_bg
            } else {
                hover_surface(t, handle_bg)
            })
            .cursor(if self.disabled {
                Cursor::Default
            } else {
                Cursor::ResizeX
            })
            .animate(quick(t))
            .child(
                text(self.prefix.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(handle_ink),
            );

        let input_key = format!("{}:input", self.key);
        if !self.disabled
            && let Some((_, get)) = self.model
        {
            let value = self.value;
            let step = self.step;
            let min = self.min;
            let max = self.max;
            let decimals = self.decimals;
            let on_change = self.on_change.clone();
            let focus_input = input_key.clone();
            handle = handle.on_drag_with(move |s, a, ev: DragEvent| match ev.phase {
                DragPhase::Start => {
                    a.focus(focus_input.clone());
                    get(s).begin_scrub(value);
                }
                DragPhase::Move => {
                    let m = get(s);
                    if !m.is_scrubbing() {
                        return;
                    }
                    let dx = if ev.rtl { -ev.dx } else { ev.dx };
                    let next = m.update_scrub(dx, step, min, max, decimals, 1.0);
                    if let Some(ref f) = on_change {
                        f(s, a, next);
                    }
                }
                DragPhase::End => {
                    get(s).end_scrub();
                }
            });
        }

        // Numeric text input
        let min = self.min;
        let max = self.max;
        let step = self.step;
        let decimals = self.decimals;
        let value = self.value;
        let on_change = self.on_change.clone();
        let get_opt = self.model.map(|(_, get)| get);

        let mut input = text_field(input_key)
            .label(self.label.clone())
            .value(&shown)
            .grow(1.0)
            .h_full()
            .align(Align::Center)
            .pad_xy(10.0, 0.0)
            .font_size(crate::look::input_font_size(t))
            .family(weft::Family::Mono)
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .disabled(self.disabled);

        if !self.disabled {
            if let Some(get) = get_opt {
                input = input.on_change(move |s, _, next| {
                    get(s).edit(next);
                });
                let on_submit_cb = on_change.clone();
                input = input.on_submit(move |s, a| {
                    if let Some(next) = get(s).commit(min, max, decimals)
                        && let Some(ref f) = on_submit_cb
                    {
                        f(s, a, next);
                    }
                });
                let on_blur_cb = on_change.clone();
                input = input.on_focus_change_with(move |s, a, is_focused| {
                    if !is_focused
                        && let Some(next) = get(s).commit(min, max, decimals)
                        && let Some(ref f) = on_blur_cb
                    {
                        f(s, a, next);
                    }
                });
            }
            let on_key_cb = on_change;
            input = input.on_key_with(move |s, a, ev: &KeyEvent| match ev.key.as_str() {
                "ArrowUp" => {
                    let mult = if ev.mods.shift { 10.0 } else { 1.0 };
                    let next = snap_and_clamp(value + step * mult, min, max, decimals);
                    if let Some(get) = get_opt {
                        get(s).revert();
                    }
                    if let Some(ref f) = on_key_cb {
                        f(s, a, next);
                    }
                    true
                }
                "ArrowDown" => {
                    let mult = if ev.mods.shift { 10.0 } else { 1.0 };
                    let next = snap_and_clamp(value - step * mult, min, max, decimals);
                    if let Some(get) = get_opt {
                        get(s).revert();
                    }
                    if let Some(ref f) = on_key_cb {
                        f(s, a, next);
                    }
                    true
                }
                "Escape" => {
                    if let Some(get) = get_opt {
                        let orig = {
                            let m = get(s);
                            let orig = m.cancel_scrub();
                            m.revert();
                            orig
                        };
                        if let Some(orig) = orig
                            && let Some(ref f) = on_key_cb
                        {
                            f(s, a, orig);
                        }
                    }
                    true
                }
                _ => false,
            });
        }

        shell = shell
            .child(handle)
            .child(weft::el().w(1.0).h_full().fill(c.line))
            .child(input);

        if let Some(unit) = self.unit {
            shell = shell.child(
                row()
                    .h_full()
                    .align(Align::Center)
                    .pad_xy(8.0, 0.0)
                    .shrink(0.0)
                    .child(
                        text(unit)
                            .font_size(t.text.xs.size)
                            .family(weft::Family::Mono)
                            .color(c.text_muted),
                    ),
            );
        }

        shell
    }
}

fn format_num(value: f64, decimals: usize) -> String {
    if decimals == 0 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.decimals$}")
    }
}

#[cfg(test)]
mod tests {
    use super::{NumberFieldModel, snap_and_clamp};

    #[test]
    fn scrub_drag_steps_with_modifiers_and_reverts_on_cancel() {
        let mut m = NumberFieldModel::new();
        m.begin_scrub(50.0);
        assert!(m.is_scrubbing());
        assert_eq!(m.update_scrub(40.0, 1.0, 0.0, 100.0, 0, 1.0), 60.0);
        assert_eq!(m.update_scrub(40.0, 1.0, 0.0, 100.0, 1, 0.1), 51.0);
        assert_eq!(m.update_scrub(40.0, 1.0, 0.0, 100.0, 0, 10.0), 100.0);
        assert_eq!(m.cancel_scrub(), Some(50.0));
        assert!(!m.is_scrubbing());
    }

    #[test]
    fn draft_commit_clamps_and_rejects_non_numeric() {
        let mut m = NumberFieldModel::new();
        m.edit("125.44");
        assert_eq!(m.commit(0.0, 100.0, 1), Some(100.0));
        m.edit("not-a-number");
        assert_eq!(m.commit(0.0, 100.0, 1), None);
        assert_eq!(snap_and_clamp(-0.0001, -10.0, 10.0, 2), 0.0);
    }
}
