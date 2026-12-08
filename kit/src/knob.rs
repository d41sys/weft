//! Rotary studio [`Knob`] control with vector arc track, vertical
//! pointer-drag scrubbing, `Shift` fine precision, keyboard arrow stepping, and value readout.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Cap, Cursor, Cx, DragEvent, DragPhase, El, Family, Key, KeyEvent, Path,
    Point, Rect, Role, col, el, path, text,
};

use crate::look::{Handler, gentle, pressable};

/// Interaction state for a [`Knob`] stored in application state `S`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KnobModel {
    dragging: bool,
    origin: f64,
}

impl KnobModel {
    /// Creates an idle knob model.
    pub fn new() -> KnobModel {
        KnobModel::default()
    }

    /// Returns `true` while the knob is being dragged.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Starts a vertical drag gesture from `origin`.
    pub fn begin(&mut self, origin: f64) {
        self.dragging = true;
        self.origin = origin;
    }

    /// Computes the next value from vertical drag delta `dy` (dragging upward increases value).
    pub fn drag(&self, dy: f32, min: f64, max: f64, step: f64) -> f64 {
        let span = (max - min).max(f64::EPSILON);
        // 160 px of vertical travel sweeps the full range.
        let raw = self.origin + (-f64::from(dy) / 160.0) * span;
        snap_knob(raw, min, max, step)
    }

    /// Ends the active drag gesture.
    pub fn end(&mut self) {
        self.dragging = false;
    }

    /// Cancels an active drag gesture and returns the starting value.
    pub fn cancel(&mut self) -> Option<f64> {
        if self.dragging {
            self.dragging = false;
            Some(self.origin)
        } else {
            None
        }
    }
}

fn snap_knob(v: f64, min: f64, max: f64, step: f64) -> f64 {
    let clamped = v.clamp(min, max);
    if step <= 0.0 {
        return clamped;
    }
    let steps = ((clamped - min) / step).round();
    (min + steps * step).clamp(min, max)
}

type KnobGetter<S> = fn(&mut S) -> &mut KnobModel;

/// A vector rotary parameter dial (`270°` sweep) with vertical drag scrubbing, keyboard arrow
/// stepping (`Up`/`Down`/`Left`/`Right`, `Home`/`End`), and formatted unit readout.
pub struct Knob<S> {
    key: Key,
    label: String,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    decimals: usize,
    size: f32,
    unit: Option<String>,
    disabled: bool,
    model: Option<(KnobModel, KnobGetter<S>)>,
    on_change: Option<Handler<S, f64>>,
}

impl<S: 'static> Knob<S> {
    /// Creates a rotary knob with `key`, visible `label`, and current `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: f64) -> Knob<S> {
        Knob {
            key: key.into(),
            label: label.into(),
            value,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            decimals: 0,
            size: 54.0,
            unit: None,
            disabled: false,
            model: None,
            on_change: None,
        }
    }

    /// Sets the inclusive `[min, max]` range.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = max.max(min);
        self
    }

    /// Sets the snapping step increment.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step.abs();
        self
    }

    /// Sets decimal places shown in the readout.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(4);
        self
    }

    /// Sets the dial diameter in pixels (default `54.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(36.0, 96.0);
        self
    }

    /// Sets an optional unit suffix shown in the readout (e.g. `"%"`, `"dB"`, `"Hz"`, `"°"`).
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Disables pointer and keyboard interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Binds drag state to a [`KnobModel`] stored in state `S`.
    pub fn bind(mut self, model: &KnobModel, get: KnobGetter<S>) -> Self {
        self.model = Some((*model, get));
        self
    }

    /// Called whenever the value changes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f64) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the rotary knob element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let span = (self.max - self.min).max(f64::EPSILON);
        let frac = ((self.value - self.min) / span).clamp(0.0, 1.0) as f32;
        let dragging = self.model.is_some_and(|(m, _)| m.is_dragging());

        let d = self.size;
        let cx_p = d * 0.5;
        let cy_p = d * 0.5;
        let r = d * 0.5 - 5.0;
        let view = Rect::new(0.0, 0.0, d, d);

        // 270-degree open arc from 135° (bottom-left) clockwise by 270°.
        let start_rad = 135.0_f32.to_radians();
        let sweep_rad = 270.0_f32.to_radians();
        let mut arc_path = Path::new();
        arc_path.arc(Point::new(cx_p, cy_p), r, r, start_rad, sweep_rad);

        // Indicator notch position on the inner dial cap.
        let angle_rad = start_rad + sweep_rad * frac;
        let inner_r = r - 7.5;
        let dot_x = cx_p + inner_r * angle_rad.cos() - 2.5;
        let dot_y = cy_p + inner_r * angle_rad.sin() - 2.5;

        let cap_d = (d - 14.0).max(20.0);
        let min = self.min;
        let max = self.max;
        let step = if self.step > 0.0 {
            self.step
        } else {
            span / 100.0
        };
        let value = self.value;
        let formatted = if self.decimals == 0 {
            format!("{}", self.value.round() as i64)
        } else {
            format!("{:.*}", self.decimals, self.value)
        };
        let readout = match self.unit {
            Some(u) => format!("{formatted}{u}"),
            None => formatted,
        };

        let mut dial = el()
            .key(self.key.clone())
            .role(Role::Slider)
            .label(self.label.clone())
            .range(value, min, max, step)
            .value_text(readout.clone())
            .size(d, d)
            .shrink(0.0)
            .radius(d * 0.5)
            .center()
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::ResizeY
            })
            .child(
                path(arc_path.clone())
                    .view_box(view)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(d, d)
                    .path_stroke(c.line_strong, 3.5)
                    .stroke_cap(Cap::Round),
            );

        if frac > 0.005 {
            dial = dial.child(
                path(arc_path)
                    .key(format!("{}:arc", self.key))
                    .view_box(view)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(d, d)
                    .path_stroke(c.accent, 3.5)
                    .stroke_cap(Cap::Round)
                    .trim(0.0, frac)
                    .animate(gentle(t)),
            );
        }

        dial = dial
            .child(
                el().size(cap_d, cap_d)
                    .radius(cap_d * 0.5)
                    .fill(if dragging { c.overlay } else { c.sunken })
                    .border(1.0, if dragging { c.accent } else { c.line }),
            )
            .child(
                el().absolute()
                    .left(dot_x)
                    .top(dot_y)
                    .size(5.0, 5.0)
                    .radius(2.5)
                    .fill(if self.disabled {
                        c.text_muted
                    } else {
                        c.accent
                    }),
            );

        let key_str = self.key.as_str().to_string();

        if !self.disabled {
            if let Some((_, get)) = self.model {
                let on_change = self.on_change.clone();
                let focus_key = key_str.clone();
                dial = dial.on_drag_with(move |s, a, ev: DragEvent| match ev.phase {
                    DragPhase::Start => {
                        a.focus(focus_key.clone());
                        get(s).begin(value);
                    }
                    DragPhase::Move => {
                        let next = {
                            let m = get(s);
                            if !m.is_dragging() {
                                return;
                            }
                            m.drag(ev.dy, min, max, step)
                        };
                        if let Some(ref f) = on_change {
                            f(s, a, next);
                        }
                    }
                    DragPhase::End => {
                        get(s).end();
                    }
                });
            }

            if let Some(cb) = self.on_change.clone() {
                dial = dial.on_adjust_with(move |s, a, adjust| {
                    let raw = match adjust {
                        Adjust::Increment => value + step,
                        Adjust::Decrement => value - step,
                        Adjust::Set(v) if v.is_finite() => v,
                        Adjust::Set(_) => return,
                    };
                    cb(s, a, snap_knob(raw, min, max, step));
                });
            }

            let on_change = self.on_change;
            let get_opt = self.model.map(|(_, get)| get);
            dial = dial.on_key_with(move |s, a, ev: &KeyEvent| {
                let mult = if ev.mods.shift { 10.0 } else { 1.0 };
                let next = match ev.key.as_str() {
                    "ArrowUp" | "ArrowRight" => {
                        Some(snap_knob(value + step * mult, min, max, step))
                    }
                    "ArrowDown" | "ArrowLeft" => {
                        Some(snap_knob(value - step * mult, min, max, step))
                    }
                    "Home" => Some(min),
                    "End" => Some(max),
                    "Escape" => {
                        if let Some(get) = get_opt {
                            get(s).cancel()
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(v) = next {
                    if let Some(ref f) = on_change {
                        f(s, a, v);
                    }
                    true
                } else {
                    false
                }
            });
        }

        let dial = pressable(t, dial, self.disabled);

        col()
            .align(Align::Center)
            .gap(4.0)
            .shrink(0.0)
            .child(dial)
            .child(
                text(readout)
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            )
            .child(
                text(self.label)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::KnobModel;

    #[test]
    fn knob_drag_increases_upward_clamps_and_reverts_on_cancel() {
        let mut m = KnobModel::new();
        m.begin(50.0);
        assert!(m.is_dragging());
        assert_eq!(m.drag(-80.0, 0.0, 100.0, 1.0), 100.0);
        assert_eq!(m.drag(40.0, 0.0, 100.0, 1.0), 25.0);
        assert_eq!(m.cancel(), Some(50.0));
        assert!(!m.is_dragging());
    }
}
