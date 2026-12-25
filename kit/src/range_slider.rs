//! Dual-thumb range slider: selects an inclusive `[start, end]` interval within `[min, max]`.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Role, el, row,
};

use crate::look::{Handler, pressable, slip_spring, snap};

const THUMB: f32 = 20.0;

/// Which handle of a [`RangeSlider`] is being interacted with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeHandle {
    /// Lower-bound thumb.
    Start,
    /// Upper-bound thumb.
    End,
}

/// Event emitted by a [`RangeSlider`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RangeSliderEvent {
    /// Drag started on `handle`.
    Begin(RangeHandle),
    /// Active drag moved to `value`.
    Drag(f64),
    /// Drag finished.
    End,
    /// Keyboard or assistive step changed `handle` to `value`.
    Step(RangeHandle, f64),
    /// Escape cancelled the active drag.
    Cancel,
}

/// Persistent state for a [`RangeSlider`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RangeSliderModel {
    start: f64,
    end: f64,
    active: Option<(RangeHandle, f64, f64)>,
}

impl RangeSliderModel {
    /// Creates a model with initial `[start, end]` bounds (`start` is clamped `<= end`).
    pub fn new(start: f64, end: f64) -> RangeSliderModel {
        let (s, e) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        RangeSliderModel {
            start: s,
            end: e,
            active: None,
        }
    }

    /// Lower-bound value.
    pub fn start(&self) -> f64 {
        self.start
    }

    /// Upper-bound value.
    pub fn end(&self) -> f64 {
        self.end
    }

    /// Whether the pointer holds a thumb.
    pub(crate) fn dragging(&self) -> bool {
        self.active.is_some()
    }

    /// Sets both bounds (normalized so `start <= end`).
    pub fn set(&mut self, start: f64, end: f64) {
        if start <= end {
            self.start = start;
            self.end = end;
        } else {
            self.start = end;
            self.end = start;
        }
    }

    /// Applies one [`RangeSliderEvent`].
    pub fn apply(&mut self, ev: RangeSliderEvent) {
        match ev {
            RangeSliderEvent::Begin(handle) => {
                self.active = Some((handle, self.start, self.end));
            }
            RangeSliderEvent::Drag(v) => {
                if let Some((handle, _, _)) = self.active {
                    match handle {
                        RangeHandle::Start => self.start = v.min(self.end),
                        RangeHandle::End => self.end = v.max(self.start),
                    }
                }
            }
            RangeSliderEvent::End => self.active = None,
            RangeSliderEvent::Step(handle, v) => match handle {
                RangeHandle::Start => self.start = v.min(self.end),
                RangeHandle::End => self.end = v.max(self.start),
            },
            RangeSliderEvent::Cancel => {
                if let Some((_, s, e)) = self.active.take() {
                    self.start = s;
                    self.end = e;
                }
            }
        }
    }
}

/// A dual-thumb range slider selecting `[start, end]` inside `[min, max]`.
pub struct RangeSlider<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    start: f64,
    end: f64,
    dragging: bool,
    disabled: bool,
    on_event: Option<Handler<S, RangeSliderEvent>>,
}

impl<S: 'static> RangeSlider<S> {
    /// Creates a range slider with `key` and accessible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> RangeSlider<S> {
        RangeSlider {
            key: key.into(),
            label: label.into(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            start: 20.0,
            end: 80.0,
            dragging: false,
            disabled: false,
            on_event: None,
        }
    }

    /// Sets the minimum and maximum bounds.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max.max(min);
        self
    }

    /// Sets the step increment.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step.max(0.0);
        self
    }

    /// Sets the current `[start, end]` values.
    pub fn values(mut self, start: f64, end: f64) -> Self {
        self.start = start;
        self.end = end;
        self
    }

    /// Disables user interaction.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Subscribes to [`RangeSliderEvent`] updates.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, RangeSliderEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Binds this range slider to a [`RangeSliderModel`] stored in state `S`.
    pub fn bind(
        mut self,
        model: &RangeSliderModel,
        get: fn(&mut S) -> &mut RangeSliderModel,
    ) -> Self {
        self.start = model.start;
        self.end = model.end;
        self.dragging = model.active.is_some();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// Builds the dual-thumb range slider element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (min, max, step) = (self.min, self.max, self.step);
        let raw_start = if self.start.is_finite() {
            self.start
        } else {
            min
        };
        let lo = snap(raw_start, min, max, step);
        let raw_end = if self.end.is_finite() { self.end } else { max };
        let hi = snap(raw_end, lo, max, step);
        let span = (max - min).max(f64::EPSILON);
        let f_lo = ((lo - min) / span).clamp(0.0, 1.0) as f32;
        let f_hi = ((hi - min) / span).clamp(f64::from(f_lo), 1.0) as f32;
        let emit = self.on_event;
        let dragging = self.dragging;

        let make_thumb = |handle: RangeHandle, val: f64, min_v: f64, max_v: f64| -> El<S> {
            let suffix = match handle {
                RangeHandle::Start => "start",
                RangeHandle::End => "end",
            };
            let mut thumb = el()
                .key(format!("{}:{suffix}", self.key))
                .role(Role::Slider)
                .label(format!("{} ({suffix})", self.label))
                .range(val, min_v, max_v, step)
                .size(THUMB, THUMB)
                .shrink(0.0)
                .radius(THUMB * 0.5)
                .fill(c.raised)
                .border(1.5, c.accent);
            if let Some(h) = &emit {
                let kh = Rc::clone(h);
                let ah = Rc::clone(h);
                thumb = thumb
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                            return false;
                        }
                        let to = match ev.key.as_str() {
                            "Escape" if dragging => {
                                kh(s, a, RangeSliderEvent::Cancel);
                                return true;
                            }
                            "ArrowRight" | "ArrowUp" => val + step,
                            "ArrowLeft" | "ArrowDown" => val - step,
                            "PageUp" => val + 10.0 * step,
                            "PageDown" => val - 10.0 * step,
                            "Home" => min_v,
                            "End" => max_v,
                            _ => return false,
                        };
                        kh(
                            s,
                            a,
                            RangeSliderEvent::Step(handle, snap(to, min_v, max_v, step)),
                        );
                        true
                    })
                    .on_adjust_with(move |s, a, adj| {
                        let to = match adj {
                            Adjust::Increment => val + step,
                            Adjust::Decrement => val - step,
                            Adjust::Set(v) => {
                                if !v.is_finite() {
                                    return;
                                }
                                v
                            }
                        };
                        ah(
                            s,
                            a,
                            RangeSliderEvent::Step(handle, snap(to, min_v, max_v, step)),
                        );
                    });
            }
            // Disabled, the slider dims as one, or its track would show through the thumbs.
            let built = pressable(t, thumb, self.disabled)
                .cursor(Cursor::Grab)
                .opacity(1.0);
            if !dragging {
                built.animate(slip_spring())
            } else {
                built
            }
        };

        let lo_thumb = make_thumb(RangeHandle::Start, lo, min, hi);
        let hi_thumb = make_thumb(RangeHandle::End, hi, lo, max);
        let mut span_fill = el()
            .key(format!("{}:span", self.key))
            .grow((f_hi - f_lo).max(0.0))
            .h(4.0)
            .radius(t.radii.pill)
            .fill(c.accent);
        if !dragging {
            span_fill = span_fill.animate(slip_spring());
        }

        let mut root = row()
            .key(self.key.clone())
            .min_w(120.0)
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
            .child(el().key(format!("{}:pre", self.key)).grow(f_lo))
            .child(lo_thumb)
            .child(span_fill)
            .child(hi_thumb)
            .child(
                el().key(format!("{}:post", self.key))
                    .grow((1.0 - f_hi).max(0.0)),
            );

        if let (Some(h), false) = (emit, self.disabled) {
            let start_key = format!("{}:start", self.key);
            let end_key = format!("{}:end", self.key);
            root = root.on_drag_with(move |s, a, ev: DragEvent| {
                let room = (ev.size.w - THUMB).max(1.0);
                let x = if ev.rtl { ev.size.w - ev.at.x } else { ev.at.x };
                let at = f64::from(((x - THUMB * 0.5) / room).clamp(0.0, 1.0));
                let to = snap(min + at * (max - min), min, max, step);
                match ev.phase {
                    DragPhase::Start => {
                        let pick = if (to - lo).abs() <= (to - hi).abs() {
                            RangeHandle::Start
                        } else {
                            RangeHandle::End
                        };
                        a.focus(match pick {
                            RangeHandle::Start => start_key.clone(),
                            RangeHandle::End => end_key.clone(),
                        });
                        h(s, a, RangeSliderEvent::Begin(pick));
                        h(s, a, RangeSliderEvent::Drag(to));
                    }
                    DragPhase::Move => h(s, a, RangeSliderEvent::Drag(to)),
                    DragPhase::End => h(s, a, RangeSliderEvent::End),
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
    fn range_slider_clamps_handles_and_cancels_cleanly() {
        let mut m = RangeSliderModel::new(20.0, 80.0);
        m.apply(RangeSliderEvent::Begin(RangeHandle::Start));
        m.apply(RangeSliderEvent::Drag(95.0));
        assert_eq!((m.start(), m.end()), (80.0, 80.0));
        m.apply(RangeSliderEvent::Cancel);
        assert_eq!((m.start(), m.end()), (20.0, 80.0));
        m.apply(RangeSliderEvent::Step(RangeHandle::End, 60.0));
        assert_eq!((m.start(), m.end()), (20.0, 60.0));
    }
}
