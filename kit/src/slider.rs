//! A slider: a number in a range, set by dragging, by the keys, or by an assistive tool.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Role, el, row,
};

use crate::look::{Handler, pressable, slip_spring, snap};

/// The thumb's width: the track's ends are half of it in from the slider's own.
const THUMB: f32 = 20.0;

/// What a slider tells the app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SliderEvent {
    /// The pointer took hold; what the value is now is what Escape goes back to.
    Begin,
    /// The pointer moved with the button down: the value it asks for.
    Drag(f64),
    /// The button went up: the value stays.
    End,
    /// A key or an assistive tool asked for this value.
    Step(f64),
    /// Escape while the pointer held it: the value goes back to what it was at `Begin`.
    Cancel,
}

/// What a slider needs the app to keep: its value, and where a drag began, so that Escape can
/// put it back. Keep one in the state and bind the slider to it ([`Slider::bind`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SliderModel {
    value: f64,
    origin: Option<f64>,
}

impl SliderModel {
    /// Creates a slider model initialised at `value`.
    pub fn new(value: f64) -> SliderModel {
        SliderModel {
            value,
            origin: None,
        }
    }

    /// Current slider value.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// Sets the value, as the app does when it loads one.
    pub fn set(&mut self, value: f64) {
        self.value = value;
    }

    /// Whether the pointer holds the slider.
    pub fn is_dragging(&self) -> bool {
        self.origin.is_some()
    }

    /// Does what the slider says. A `Drag` that comes after `Cancel` (the button is still down)
    /// changes nothing.
    pub fn apply(&mut self, ev: SliderEvent) {
        match ev {
            SliderEvent::Begin => self.origin = Some(self.value),
            SliderEvent::Drag(v) => {
                if self.origin.is_some() {
                    self.value = v;
                }
            }
            SliderEvent::End => self.origin = None,
            SliderEvent::Step(v) => self.value = v,
            SliderEvent::Cancel => {
                if let Some(origin) = self.origin.take() {
                    self.value = origin;
                }
            }
        }
    }
}

/// A slider: a track, a thumb that has the focus, and a value between `min` and `max` in
/// steps. Arrow keys move it a step (Page keys ten), Home and End to the ends, a press or a drag
/// on the track sets it, Escape during a drag puts it back, and an assistive tool can
/// increment, decrement or set it. The name is `label` and the words for the value
/// `value_text`, both the app's.
pub struct Slider<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    dragging: bool,
    value_text: Option<String>,
    disabled: bool,
    on_event: Option<Handler<S, SliderEvent>>,
}

impl<S: 'static> Slider<S> {
    /// Creates a slider with the given key and accessible label.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Slider<S> {
        Slider {
            key: key.into(),
            label: label.into(),
            min: 0.0,
            max: 1.0,
            step: 0.01,
            value: 0.0,
            dragging: false,
            value_text: None,
            disabled: false,
            on_event: None,
        }
    }

    /// Sets the minimum and maximum values of the slider.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max.max(min);
        self
    }

    /// Sets the step increment used for snapping and keyboard movement.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// Sets the current slider value.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// Whether the pointer holds the slider: Escape is its own while it does.
    pub fn dragging(mut self, dragging: bool) -> Self {
        self.dragging = dragging;
        self
    }

    /// The value in words ("40%", "Medium"), which tools say after the name.
    pub fn value_text(mut self, words: impl Into<String>) -> Self {
        self.value_text = Some(words.into());
        self
    }

    /// Disables the slider when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the handler called for slider events.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, SliderEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// The slider shows and changes the model `get` finds in the state.
    pub fn bind(self, model: &SliderModel, get: fn(&mut S) -> &mut SliderModel) -> Self {
        self.value(model.value)
            .dragging(model.is_dragging())
            .on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// Builds the slider element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (min, max, step) = (self.min, self.max, self.step);
        let raw = if self.value.is_finite() {
            self.value
        } else {
            min
        };
        let value = snap(raw, min, max, step);
        let span = (max - min).max(f64::EPSILON);
        let frac = ((value - min) / span).clamp(0.0, 1.0) as f32;
        let key = self.key.clone();
        let emit = self.on_event;

        let mut thumb = el()
            .key(key.clone())
            .role(Role::Slider)
            .label(self.label.clone())
            .range(value, min, max, step)
            .size(THUMB, THUMB)
            .shrink(0.0)
            .radius(THUMB / 2.0)
            .fill(c.raised)
            .border(1.5, c.accent);
        if let Some(words) = self.value_text {
            thumb = thumb.value_text(words);
        }
        if let Some(h) = &emit {
            let (key_h, adjust_h) = (Rc::clone(h), Rc::clone(h));
            let dragging = self.dragging;
            thumb = thumb
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let to = match ev.key.as_str() {
                        "Escape" if dragging => {
                            key_h(s, a, SliderEvent::Cancel);
                            return true;
                        }
                        // The value grows to the left in a slider laid out right to left.
                        "ArrowRight" if a.rtl() => value - step,
                        "ArrowLeft" if a.rtl() => value + step,
                        "ArrowRight" | "ArrowUp" => value + step,
                        "ArrowLeft" | "ArrowDown" => value - step,
                        "PageUp" => value + 10.0 * step,
                        "PageDown" => value - 10.0 * step,
                        "Home" => min,
                        "End" => max,
                        _ => return false,
                    };
                    key_h(s, a, SliderEvent::Step(snap(to, min, max, step)));
                    true
                })
                .on_adjust_with(move |s, a, adjust| {
                    let to = match adjust {
                        Adjust::Increment => value + step,
                        Adjust::Decrement => value - step,
                        Adjust::Set(v) => {
                            if !v.is_finite() {
                                return;
                            }
                            v
                        }
                    };
                    adjust_h(s, a, SliderEvent::Step(snap(to, min, max, step)));
                });
        }
        // Smooth spring slide on click / keyboard steps; instant 1:1 tracking while dragging.
        // Disabled, the slider dims as one, or its track would show through the thumb.
        thumb = pressable(t, thumb, self.disabled)
            .cursor(Cursor::Grab)
            .opacity(1.0);
        let mut fill = el()
            .key(format!("{key}:fill"))
            .grow(frac)
            .h(4.0)
            .radius(t.radii.pill)
            .fill(c.accent);
        if !self.dragging {
            thumb = thumb.animate(slip_spring());
            fill = fill.animate(slip_spring());
        }

        let mut root = row()
            .min_w(96.0)
            .h(28.0)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .align(Align::Center)
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            })
            .child(
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(12.0)
                    .h(4.0)
                    .radius(t.radii.pill)
                    .fill(c.line_strong),
            )
            .child(fill)
            .child(thumb)
            .child(el().grow(1.0 - frac));
        if let (Some(h), false) = (emit, self.disabled) {
            let key = key.clone();
            root = root.on_drag_with(move |s, a, ev: DragEvent| {
                let room = (ev.size.w - THUMB).max(1.0);
                let x = if ev.rtl { ev.size.w - ev.at.x } else { ev.at.x };
                let at = f64::from(((x - THUMB / 2.0) / room).clamp(0.0, 1.0));
                let to = snap(min + at * (max - min), min, max, step);
                match ev.phase {
                    DragPhase::Start => {
                        // The thumb has the focus from now on, so Escape reaches it.
                        a.focus(key.clone());
                        h(s, a, SliderEvent::Begin);
                        h(s, a, SliderEvent::Drag(to));
                    }
                    DragPhase::Move => h(s, a, SliderEvent::Drag(to)),
                    DragPhase::End => h(s, a, SliderEvent::End),
                }
            });
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_puts_the_value_back_and_the_rest_of_the_drag_is_ignored() {
        let mut m = SliderModel::new(30.0);
        m.apply(SliderEvent::Begin);
        m.apply(SliderEvent::Drag(55.0));
        assert_eq!(m.value(), 55.0);
        m.apply(SliderEvent::Cancel);
        assert_eq!(m.value(), 30.0);
        assert!(!m.is_dragging());
        m.apply(SliderEvent::Drag(80.0));
        m.apply(SliderEvent::End);
        assert_eq!(m.value(), 30.0);
    }

    #[test]
    fn a_step_changes_the_value_with_no_drag() {
        let mut m = SliderModel::new(1.0);
        m.apply(SliderEvent::Step(2.0));
        assert_eq!(m.value(), 2.0);
        m.apply(SliderEvent::Cancel);
        assert_eq!(m.value(), 2.0);
    }
}
