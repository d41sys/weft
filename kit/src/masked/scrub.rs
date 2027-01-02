//! [`ScrubNumber`]: a number that is dragged by its name.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Color, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Role, row,
    text, text_field,
};

use crate::look::{Handler, held, hover, input_font_size, quick, scaled};
use crate::number_input::{
    Marks, NumberEvent, NumberModel, commit, parse_number, snap_and_clamp, step_value,
};

/// Shift takes ten steps at a time, Alt a tenth of one.
fn pace(shift: bool, alt: bool) -> f64 {
    if shift {
        10.0
    } else if alt {
        0.1
    } else {
        1.0
    }
}

/// A number of an inspector: drag its name sideways to change it (a step per 4 px; Shift held
/// as the drag begins is coarse, Alt fine, Escape goes back), or click it and type. The arrow
/// keys step it the same way. Keyed `{key}`; the name is `{key}:scrub` and the field
/// `{key}:field`. It keeps a [`NumberModel`].
pub struct ScrubNumber<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    decimals: usize,
    unit: Option<String>,
    disabled: bool,
    on_change: Option<Handler<S, f64>>,
    model: NumberModel,
    get: Option<fn(&mut S) -> &mut NumberModel>,
}

impl<S: 'static> ScrubNumber<S> {
    /// A number named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ScrubNumber<S> {
        ScrubNumber {
            key: key.into(),
            label: label.into(),
            min: -1e12,
            max: 1e12,
            step: 1.0,
            decimals: 0,
            unit: None,
            disabled: false,
            on_change: None,
            model: NumberModel::new(0.0),
            get: None,
        }
    }

    /// The least and the most it takes.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = max.max(min);
        self
    }

    /// What one step adds.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// How many places it is written with.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// Quiet words after the number.
    pub fn unit(mut self, words: impl Into<String>) -> Self {
        self.unit = Some(words.into());
        self
    }

    /// Takes no input when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs with each new value.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f64) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// The number shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &NumberModel, get: fn(&mut S) -> &mut NumberModel) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Builds the scrubbed number element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let field_key = format!("{key}:field");
        let (min, max, step, decimals) = (self.min, self.max, self.step, self.decimals);
        let value = snap_and_clamp(self.model.value(), min, max, decimals);
        let written = cx.number(value, decimals);
        let shown = self
            .model
            .draft()
            .map_or_else(|| written.clone(), String::from);
        let marks = Marks::of(&cx.number(1_234_567.5, 1), &written);
        let base = self
            .model
            .draft()
            .and_then(|d| parse_number(d, marks))
            .map_or(value, |v| v.clamp(min, max));
        let scrubbing = self.model.is_scrubbing();
        // Where the drag began; the value itself between drags.
        let origin = self.model.scrub_value(0.0, step, min, max, decimals, 1.0);
        let live = !self.disabled;
        let emit: Option<Handler<S, NumberEvent>> = self.get.filter(|_| live).map(|get| {
            let changed = self.on_change;
            Rc::new(move |s: &mut S, a: &mut Act, ev: NumberEvent| {
                get(s).apply(ev.clone());
                if let (Some(f), NumberEvent::Commit(v) | NumberEvent::Step(v)) = (&changed, ev) {
                    f(s, a, v);
                }
            }) as Handler<S, NumberEvent>
        });

        let high = scaled(t, 28.0);
        let mut name = row()
            .key(format!("{key}:scrub"))
            .h(high)
            .align(Align::Center)
            .pad_xy(t.spacing.s2, 0.0)
            .radius(t.radii.small)
            .shrink(0.0)
            .cursor(if live {
                Cursor::ResizeX
            } else {
                Cursor::Default
            })
            .animate(quick(t))
            .child(
                text(self.label.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(if scrubbing { c.accent } else { c.text_muted }),
            );
        if let Some(h) = &emit {
            let (h, focus) = (Rc::clone(h), field_key.clone());
            name = name
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .on_drag_with(move |s, a, ev: DragEvent| match ev.phase {
                    DragPhase::Start => {
                        a.focus(focus.clone());
                        h(s, a, NumberEvent::ScrubStart(value));
                    }
                    DragPhase::Move => {
                        let dx = if ev.rtl { -ev.dx } else { ev.dx };
                        let mods = a.mods();
                        let delta = f64::from(dx) / 4.0 * step * pace(mods.shift, mods.alt);
                        h(
                            s,
                            a,
                            NumberEvent::Step(step_value(origin, delta, min, max, decimals)),
                        );
                    }
                    DragPhase::End => h(s, a, NumberEvent::ScrubEnd),
                });
        }

        let size = input_font_size(t);
        let mut field = text_field(field_key)
            .label(self.label.clone())
            .value(&shown)
            .select_all_on_focus(true)
            .absolute()
            .left(0.0)
            .right(0.0)
            .top(0.0)
            .bottom(0.0)
            .pad_xy(6.0, 0.0)
            .align(Align::Center)
            .radius(t.radii.small)
            .hover_fill(hover(t))
            .animate(quick(t))
            .font_size(size)
            .tabular_nums()
            .color(if scrubbing { c.accent } else { c.text_strong })
            .focus_ring(c.focus_ring)
            .disabled(self.disabled);
        if let Some(h) = &emit {
            let (edit, submit, keys) = (Rc::clone(h), Rc::clone(h), Rc::clone(h));
            let typed = shown.clone();
            field = field
                .on_change(move |s, a, new: &str| edit(s, a, NumberEvent::Edit(new.to_string())))
                .on_submit(move |s, a| submit(s, a, commit(&typed, marks, min, max, decimals)))
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl {
                        return false;
                    }
                    let steps = match ev.key.as_str() {
                        "ArrowUp" => 1.0,
                        "ArrowDown" => -1.0,
                        "PageUp" => 10.0,
                        "PageDown" => -10.0,
                        "Escape" if scrubbing => {
                            keys(s, a, NumberEvent::Step(origin));
                            keys(s, a, NumberEvent::ScrubEnd);
                            return true;
                        }
                        _ => return false,
                    };
                    // A fine step is at least the last place shown.
                    let by = (step * pace(m.shift, m.alt)).max(10f64.powi(-(decimals as i32)));
                    keys(
                        s,
                        a,
                        NumberEvent::Step(step_value(base, steps * by, min, max, decimals)),
                    );
                    true
                });
        }

        // The number once more, unseen, gives its box the width, so the unit follows it at
        // the same step whatever the digits.
        let number = row()
            .h(high)
            .shrink(0.0)
            .align(Align::Center)
            // The field's padding and room for the caret.
            .pad_xy(7.0, 0.0)
            .child(
                text(shown.clone())
                    .font_size(size)
                    .tabular_nums()
                    .color(Color::TRANSPARENT)
                    .max_lines(1)
                    .min_w(scaled(t, 12.0))
                    .max_w(scaled(t, 140.0))
                    .a11y_hidden(true),
            )
            .child(field.fill(Color::TRANSPARENT));

        let spoken = match &self.unit {
            Some(u) => format!("{written} {u}"),
            None => written.clone(),
        };
        let mut group = row()
            .key(key)
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            // Keeps the field's ring off the name and the unit.
            .gap(t.spacing.s1 + 2.0)
            .range(value, min, max, step)
            .value_text(spoken)
            .opacity(if live { 1.0 } else { 0.55 })
            .child(name)
            .child(number);
        if let Some(unit) = self.unit {
            group = group.child(
                text(unit)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .shrink(0.0),
            );
        }
        if let Some(h) = emit {
            let (blur, adjust) = (Rc::clone(&h), h);
            let typed = shown;
            group = group
                .on_focus_change_with(move |s, a, within| {
                    if !within && typed != written {
                        blur(s, a, commit(&typed, marks, min, max, decimals));
                    }
                })
                .on_adjust_with(move |s, a, to| {
                    let to = match to {
                        Adjust::Increment => base + step,
                        Adjust::Decrement => base - step,
                        Adjust::Set(v) if v.is_finite() => v,
                        Adjust::Set(_) => return,
                    };
                    adjust(
                        s,
                        a,
                        NumberEvent::Step(snap_and_clamp(to, min, max, decimals)),
                    );
                });
        }
        group
    }
}
