//! A ruler that slides under a fixed needle: it follows the finger, carries on when thrown,
//! and comes to rest on a mark.

use std::rc::Rc;

use weft::{Act, Align, Cursor, Cx, DragEvent, DragPhase, El, Key, TextAlign, col, el, text};

use super::{Node, Scale, Words, slider_node};
use crate::effects::FRAME;
use crate::look::{Handler, gentle, scaled};
use crate::slider::SliderEvent;

/// Px between two marks.
const PITCH: f32 = 9.0;
/// Seconds' worth of its speed a thrown ruler carries on.
const THROW: f64 = 0.18;
/// Seconds over which a drag's speed fades once the pointer stops before it is let go.
const FADE: f32 = 0.08;
/// The most marks a throw carries, and so the most drawn past the box on either side.
const CARRY: i64 = 60;

/// What happens to a [`RulerModel`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RulerEvent {
    /// The pointer took hold.
    Begin,
    /// The ruler was pulled to this value, between marks too.
    Drag(f64),
    /// This much time passed while it was held.
    Tick(f32),
    /// It was let go: it is thrown on by its speed and comes to rest on a mark of
    /// `(min, max, step)`.
    End(f64, f64, f64),
    /// A key or a tool asked for this value.
    Step(f64),
    /// Escape while held: back to where it was.
    Cancel,
}

/// What a [`RulerSlider`] needs the app to keep: its value and how it is being moved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RulerModel {
    value: f64,
    origin: Option<f64>,
    clock: f32,
    last: (f64, f32),
    speed: f64,
}

impl RulerModel {
    /// A ruler at `value`.
    pub fn new(value: f64) -> RulerModel {
        RulerModel {
            value,
            ..RulerModel::default()
        }
    }

    /// The value. While it is held it can be between two marks.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// Sets the value.
    pub fn set(&mut self, value: f64) {
        self.value = value;
    }

    /// Where the drag under way began.
    pub(crate) fn start(&self) -> Option<f64> {
        self.origin
    }

    /// Whether the pointer holds the ruler.
    pub fn is_dragging(&self) -> bool {
        self.origin.is_some()
    }

    /// Does what the ruler says.
    pub fn apply(&mut self, ev: RulerEvent) {
        match ev {
            RulerEvent::Begin => {
                self.origin = Some(self.value);
                self.clock = 0.0;
                self.last = (self.value, 0.0);
                self.speed = 0.0;
            }
            RulerEvent::Drag(v) if self.origin.is_some() => {
                let dt = self.clock - self.last.1;
                if dt > 0.0 {
                    self.speed = (v - self.last.0) / f64::from(dt);
                    self.last = (v, self.clock);
                }
                self.value = v;
            }
            RulerEvent::Drag(_) => {}
            RulerEvent::Tick(dt) => self.clock += dt,
            RulerEvent::End(min, max, step) => {
                if self.origin.take().is_some() {
                    let scale = Scale::new(min, max, step);
                    let rest = (self.clock - self.last.1 - FADE).max(0.0);
                    let left = (1.0 - f64::from(rest / FADE)).max(0.0);
                    let reach = scale.nudge() * CARRY as f64;
                    let throw = (self.speed * THROW * left).clamp(-reach, reach);
                    self.value = scale.snap(self.value + throw);
                }
            }
            RulerEvent::Step(v) => self.value = v,
            RulerEvent::Cancel => {
                if let Some(origin) = self.origin.take() {
                    self.value = origin;
                }
            }
        }
    }
}

type Bind<S> = (RulerModel, fn(&mut S) -> &mut RulerModel);

/// A ruler that slides under a needle. Drag it, throw it, or step it with the keys.
pub struct RulerSlider<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    major: usize,
    width: f32,
    disabled: bool,
    format: Option<Words>,
    model: RulerModel,
    bind: Option<Bind<S>>,
}

impl<S: 'static> RulerSlider<S> {
    /// A ruler named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> RulerSlider<S> {
        RulerSlider {
            key: key.into(),
            label: label.into(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            major: 10,
            width: 320.0,
            disabled: false,
            format: None,
            model: RulerModel::default(),
            bind: None,
        }
    }

    /// The range.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    /// The value of one mark.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// A tall mark with its number every `marks` marks (10).
    pub fn major_every(mut self, marks: usize) -> Self {
        self.major = marks.max(1);
        self
    }

    /// The width in px (320).
    pub fn width(mut self, px: f32) -> Self {
        self.width = px;
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// The words for a value, on the readout and under the tall marks.
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Shows and moves the model `get` finds in the state.
    pub fn bind(mut self, model: &RulerModel, get: fn(&mut S) -> &mut RulerModel) -> Self {
        self.model = *model;
        self.bind = Some((*model, get));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let scale = Scale::new(self.min, self.max, self.step);
        let step = scale.nudge();
        let value = scale.snap(self.model.value);
        let held = if self.model.value.is_finite() {
            self.model.value.clamp(scale.min, scale.max)
        } else {
            scale.min
        };
        let dragging = self.model.is_dragging();
        let words = scale.say(&self.format, value);
        let width = scaled(t, self.width.clamp(160.0, 2000.0));
        let tall = scaled(t, 56.0);

        // Marks count from the low end; only those near the needle are drawn.
        let count = (scale.span() / step).round().clamp(1.0, 1e12) as i64;
        let at = (held - scale.min) / step;
        let reach = (width / PITCH / 2.0).ceil() as i64 + CARRY;
        let near = at.round() as i64;
        let mut strip = el()
            .key(format!("{}:strip", self.key))
            .absolute()
            .start_frac(0.5)
            .margin_start(-(at as f32) * PITCH)
            .top(0.0)
            .size(1.0, tall);
        if !dragging {
            strip = strip.animate(gentle(t));
        }
        for i in (near - reach).max(0)..=(near + reach).min(count) {
            let major = (i as usize).is_multiple_of(self.major);
            let h = if major { 16.0 } else { 8.0 };
            let x = i as f32 * PITCH;
            strip = strip.child(
                el().key(format!("{}:mark{i}", self.key))
                    .absolute()
                    .start(x)
                    .margin_start(-0.5)
                    .top(8.0)
                    .size(1.0, h)
                    .fill(if major { c.text_muted } else { c.line_strong }),
            );
            if major {
                let v = (scale.min + i as f64 * step).min(scale.max);
                strip = strip.child(
                    text(scale.say(&self.format, scale.snap(v)))
                        .key(format!("{}:number{i}", self.key))
                        .absolute()
                        .start(x)
                        .margin_start(-30.0)
                        .w(60.0)
                        .top(28.0)
                        .text_align(TextAlign::Center)
                        .tabular_nums()
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            }
        }

        // The marks fade out toward the ends.
        let paper = c.sunken;
        let fade = |angle: f32| {
            el().absolute()
                .top(1.0)
                .size(48.0, tall - 2.0)
                .linear_gradient(angle, [(0.0, paper.with_alpha(0.0)), (1.0, paper)])
        };
        let (to_left, to_right) = (270.0, 90.0);
        let mut ruler = el()
            .key(self.key.clone())
            .size(width, tall)
            .shrink(0.0)
            .radius(t.radii.medium)
            .fill(paper)
            .clip()
            .child(strip.a11y_hidden(true))
            .child(fade(to_left).left(0.0))
            .child(fade(to_right).right(0.0))
            .child(
                el().absolute()
                    .start_frac(0.5)
                    .margin_start(-1.5)
                    .top(4.0)
                    .size(3.0, 24.0)
                    .radius(1.5)
                    .fill(c.accent),
            );
        let bind = self.bind;
        let emit: Option<Handler<S, SliderEvent>> = bind.map(|(_, get)| {
            let h: Handler<S, SliderEvent> = Rc::new(move |s: &mut S, _: &mut Act, ev| {
                get(s).apply(match ev {
                    SliderEvent::Step(v) => RulerEvent::Step(v),
                    SliderEvent::Cancel => RulerEvent::Cancel,
                    _ => return,
                });
            });
            h
        });
        ruler = slider_node(
            t,
            ruler,
            self.label.clone(),
            Node {
                scale,
                value,
                words: words.clone(),
                disabled: self.disabled,
                dragging,
                emit,
            },
        );
        if self.disabled {
            ruler = ruler.cursor(Cursor::NotAllowed);
        } else if let Some((model, get)) = bind {
            let key = self.key.clone();
            // Where the drag began; the model holds it, as the value under the finger moves.
            let from = model.start().unwrap_or(held);
            ruler = ruler
                .cursor(Cursor::Grab)
                .on_drag_with(move |s, a, ev: DragEvent| {
                    // Pulling the ruler toward its start brings later values under the needle.
                    let dx = if ev.rtl { -ev.dx } else { ev.dx };
                    let to = (from - f64::from(dx / PITCH) * step).clamp(scale.min, scale.max);
                    match ev.phase {
                        DragPhase::Start => {
                            a.focus(key.clone());
                            get(s).apply(RulerEvent::Begin);
                        }
                        DragPhase::Move => get(s).apply(RulerEvent::Drag(to)),
                        DragPhase::End => {
                            get(s).apply(RulerEvent::End(scale.min, scale.max, scale.step));
                        }
                    }
                });
            if dragging {
                ruler = ruler.on_interval_with(FRAME, move |s, a| {
                    get(s).apply(RulerEvent::Tick(a.elapsed()))
                });
            }
        }
        col()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(
                text(words)
                    .tabular_nums()
                    .a11y_hidden(true)
                    .font_size(t.text.lg.size * 1.4)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(ruler)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thrown_ruler_rests_on_a_mark_further_on() {
        let mut m = RulerModel::new(50.0);
        m.apply(RulerEvent::Begin);
        m.apply(RulerEvent::Tick(0.05));
        m.apply(RulerEvent::Drag(54.3));
        m.apply(RulerEvent::End(0.0, 100.0, 1.0));
        assert!(
            m.value() > 55.0 && m.value().fract() == 0.0,
            "{}",
            m.value()
        );
    }

    #[test]
    fn a_ruler_let_go_at_rest_stays() {
        let mut m = RulerModel::new(50.0);
        m.apply(RulerEvent::Begin);
        m.apply(RulerEvent::Tick(0.05));
        m.apply(RulerEvent::Drag(54.3));
        m.apply(RulerEvent::Tick(1.0));
        m.apply(RulerEvent::End(0.0, 100.0, 1.0));
        assert_eq!(m.value(), 54.0);
    }
}
