//! Sliders along a line: over a histogram, as a pill, from the middle, and between named stops.

use std::rc::Rc;

use weft::{Act, Align, ColorExt, Cursor, Cx, El, Justify, Key, TextAlign, col, el, row, text};

use super::{
    Node, Scale, THUMB, Words, along, drag_pair, drag_value, fluid, groove, handle_of, slider_node,
    thumb,
};
use crate::look::{Handler, Travel, quick, scaled, slip_spring, switch_in};
use crate::range_slider::{RangeHandle, RangeSliderEvent, RangeSliderModel};
use crate::slider::{SliderEvent, SliderModel};

/// The most bars a histogram draws.
const MAX_BARS: usize = 96;

/// A label on the start side and a value on the end side, over a slider.
pub(crate) fn header<S>(cx: &Cx, label: &str, value: &str) -> El<S> {
    let t = cx.theme();
    row()
        .w_full()
        .justify(Justify::SpaceBetween)
        .align(Align::Center)
        .gap(t.spacing.s3)
        .a11y_hidden(true)
        .child(
            text(label)
                .font_size(t.text.sm.size)
                .color(t.colors.text_muted),
        )
        .child(
            text(value)
                .tabular_nums()
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        )
}

/// A range picked over bars that say how many there are at each place.
pub struct HistogramSlider<S> {
    key: Key,
    labels: [String; 2],
    counts: Vec<f64>,
    min: f64,
    max: f64,
    step: f64,
    values: (f64, f64),
    dragging: bool,
    disabled: bool,
    format: Option<Words>,
    on_event: Option<Handler<S, RangeSliderEvent>>,
}

impl<S: 'static> HistogramSlider<S> {
    /// A slider over `counts`, one bar each (the first 96), whose two handles are named
    /// `low` and `high`.
    pub fn new(
        key: impl Into<Key>,
        low: impl Into<String>,
        high: impl Into<String>,
        counts: impl IntoIterator<Item = f64>,
    ) -> HistogramSlider<S> {
        HistogramSlider {
            key: key.into(),
            labels: [low.into(), high.into()],
            counts: counts.into_iter().take(MAX_BARS).collect(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            values: (25.0, 75.0),
            dragging: false,
            disabled: false,
            format: None,
            on_event: None,
        }
    }

    /// The range under the bars.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    /// The step the handles move by.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// The chosen range.
    pub fn values(mut self, low: f64, high: f64) -> Self {
        self.values = (low, high);
        self
    }

    /// The words for a value.
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened to a handle.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, RangeSliderEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(
        mut self,
        model: &RangeSliderModel,
        get: fn(&mut S) -> &mut RangeSliderModel,
    ) -> Self {
        self.values = (model.start(), model.end());
        self.dragging = model.dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let scale = Scale::new(self.min, self.max, self.step);
        let lo = scale.snap(self.values.0);
        let hi = scale.snap(self.values.1).max(lo);
        let (f_lo, f_hi) = (scale.frac(lo), scale.frac(hi));
        let words = [scale.say(&self.format, lo), scale.say(&self.format, hi)];
        let count = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
        let top = self.counts.iter().map(|&v| count(v)).fold(0.0, f64::max);
        let tall = scaled(t, 56.0);
        let n = self.counts.len();
        let bars = row()
            .h(tall)
            .margin_xy(THUMB / 2.0, 0.0)
            .gap(2.0)
            .align(Align::End)
            .a11y_hidden(true)
            .children(self.counts.iter().enumerate().map(|(i, &v)| {
                let mid = (i as f32 + 0.5) / n as f32;
                let inside = mid >= f_lo && mid <= f_hi;
                let share = if top > 0.0 {
                    (count(v) / top) as f32
                } else {
                    0.0
                };
                el().key(format!("{}:bar{i}", self.key))
                    .grow(1.0)
                    .w(0.0)
                    .h((tall * share).max(2.0))
                    .radius_corners([2.0, 2.0, 0.0, 0.0])
                    .fill(if inside { c.accent } else { groove(t) })
                    .animate(quick(t))
            }));

        let keys = [
            Key::from(format!("{}:low", self.key)),
            Key::from(format!("{}:high", self.key)),
        ];
        let mut track = el()
            .margin_xy(THUMB / 2.0, 0.0)
            .h(THUMB)
            .child(
                el().absolute()
                    .start(0.0)
                    .w_full()
                    .top(THUMB / 2.0 - 2.0)
                    .h(4.0)
                    .radius(t.radii.pill)
                    .fill(groove(t)),
            )
            .child(
                el().absolute()
                    .start_frac(f_lo)
                    .w_frac(f_hi - f_lo)
                    .top(THUMB / 2.0 - 2.0)
                    .h(4.0)
                    .fill(c.accent),
            );
        let handles = [
            (RangeHandle::Start, lo, f_lo, scale.min, hi),
            (RangeHandle::End, hi, f_hi, lo, scale.max),
        ];
        for (i, (handle, value, frac, min, max)) in handles.into_iter().enumerate() {
            let mut knob = thumb(t)
                .key(keys[i].clone())
                .absolute()
                .top(0.0)
                .start_frac(frac)
                .margin_start(-THUMB / 2.0);
            if !self.dragging {
                knob = knob.animate(slip_spring());
            }
            track = track.child(slider_node(
                t,
                knob,
                self.labels[i].clone(),
                Node {
                    scale: Scale { min, max, ..scale },
                    value,
                    words: words[i].clone(),
                    disabled: self.disabled,
                    dragging: self.dragging,
                    emit: handle_of(&self.on_event, handle),
                },
            ));
        }

        let surface = col().child(bars).child(track.margin_edges(weft::Edges {
            left: THUMB / 2.0,
            right: THUMB / 2.0,
            top: -THUMB / 4.0,
            bottom: 0.0,
        }));
        let surface = if self.disabled {
            surface.cursor(Cursor::NotAllowed)
        } else {
            drag_pair(surface, keys, (lo, hi), self.on_event, move |ev| {
                scale.at(along(ev, THUMB / 2.0))
            })
        };
        col()
            .key(self.key)
            .min_w(200.0)
            .gap(t.spacing.s2)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(
                row()
                    .justify(Justify::SpaceBetween)
                    .margin_xy(THUMB / 2.0, 0.0)
                    .a11y_hidden(true)
                    .children(words.iter().map(|w| {
                        text(w.clone())
                            .tabular_nums()
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                    })),
            )
            .child(surface)
    }
}

/// A wide pill that fills as the value grows, with the label and the value inside it.
pub struct ScrubSlider<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    width: f32,
    ticks: usize,
    dragging: bool,
    disabled: bool,
    format: Option<Words>,
    on_event: Option<Handler<S, SliderEvent>>,
}

impl<S: 'static> ScrubSlider<S> {
    /// A pill named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ScrubSlider<S> {
        ScrubSlider {
            key: key.into(),
            label: label.into(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            value: 0.0,
            width: 280.0,
            ticks: 0,
            dragging: false,
            disabled: false,
            format: None,
            on_event: None,
        }
    }

    /// The range.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    /// The step.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// The value.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// The pill's width in px (280).
    pub fn width(mut self, px: f32) -> Self {
        self.width = px;
        self
    }

    /// Marks that cut the pill into `parts` equal parts.
    pub fn ticks(mut self, parts: usize) -> Self {
        self.ticks = parts.min(40);
        self
    }

    /// The words for a value.
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, SliderEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &SliderModel, get: fn(&mut S) -> &mut SliderModel) -> Self {
        self.value = model.value();
        self.dragging = model.is_dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let scale = Scale::new(self.min, self.max, self.step);
        let value = scale.snap(self.value);
        let frac = scale.frac(value);
        let words = scale.say(&self.format, value);
        let width = scaled(t, self.width.max(120.0));
        let tall = scaled(t, 44.0);
        let radius = t.radii.medium;
        // The words are drawn twice, once in each ink: the second copy is cut by the fill.
        let face = |ink| {
            row()
                .absolute()
                .start(0.0)
                .top(0.0)
                .h(tall)
                .pad_xy(t.spacing.s4, 0.0)
                .justify(Justify::SpaceBetween)
                .align(Align::Center)
                .a11y_hidden(true)
                .child(
                    text(self.label.clone())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(ink),
                )
                .child(
                    text(words.clone())
                        .tabular_nums()
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(ink),
                )
        };
        let marks = (1..self.ticks).map(|i| {
            el().absolute()
                .start_frac(i as f32 / self.ticks as f32)
                .top(tall - 9.0)
                .size(1.0, 5.0)
                .fill(c.text_faint)
        });
        let mut fill = el()
            .key(format!("{}:fill", self.key))
            .absolute()
            .start(0.0)
            .top(0.0)
            .w_frac(frac)
            .h(tall)
            .clip()
            .fill(c.accent);
        if frac > 0.0 {
            // As wide as the pill, whatever share of it the fill is.
            fill = fill.child(face(c.on_accent).w_frac(1.0 / frac));
        }
        if !self.dragging {
            fill = fill.animate(slip_spring());
        }
        let pill = el()
            .key(self.key.clone())
            .h(tall)
            .radius(radius)
            .clip()
            .fill(c.sunken.mix(c.text_muted, 0.06))
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(face(c.text_strong).w_full())
            .children(marks)
            .child(fill);
        let pill = slider_node(
            t,
            pill,
            self.label.clone(),
            Node {
                scale,
                value,
                words,
                disabled: self.disabled,
                dragging: self.dragging,
                emit: self.on_event.clone(),
            },
        );
        let pill = if self.disabled {
            pill.cursor(Cursor::NotAllowed)
        } else {
            drag_value(pill, self.key, self.on_event, move |ev| {
                scale.at(along(ev, 0.0))
            })
            .cursor(Cursor::ResizeX)
        };
        fluid(pill, width)
    }
}

/// A slider filled from the middle, for more or less than a mean; it holds at the middle.
pub struct BalanceSlider<S> {
    key: Key,
    label: String,
    ends: Option<[String; 2]>,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    origin: Option<f64>,
    dragging: bool,
    disabled: bool,
    format: Option<Words>,
    on_event: Option<Handler<S, SliderEvent>>,
}

impl<S: 'static> BalanceSlider<S> {
    /// A balance named `label`, from -100 to 100.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> BalanceSlider<S> {
        BalanceSlider {
            key: key.into(),
            label: label.into(),
            ends: None,
            min: -100.0,
            max: 100.0,
            step: 1.0,
            value: 0.0,
            origin: None,
            dragging: false,
            disabled: false,
            format: None,
            on_event: None,
        }
    }

    /// The range.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    /// The step.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// The value.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// Where the fill starts and the drag holds: the middle of the range unless said.
    pub fn origin(mut self, at: f64) -> Self {
        self.origin = Some(at);
        self
    }

    /// Words under the start and the end of the track.
    pub fn ends(mut self, start: impl Into<String>, end: impl Into<String>) -> Self {
        self.ends = Some([start.into(), end.into()]);
        self
    }

    /// The words for a value.
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, SliderEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &SliderModel, get: fn(&mut S) -> &mut SliderModel) -> Self {
        self.value = model.value();
        self.dragging = model.is_dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let scale = Scale::new(self.min, self.max, self.step);
        let origin = scale.snap(self.origin.unwrap_or(scale.min + scale.span() / 2.0));
        let value = scale.snap(self.value);
        let (at, from) = (scale.frac(value), scale.frac(origin));
        let words = scale.say(&self.format, value);
        let knob_key = Key::from(format!("{}:thumb", self.key));
        let mut fill = el()
            .key(format!("{}:fill", self.key))
            .absolute()
            .start_frac(at.min(from))
            .w_frac((at - from).abs())
            .top(THUMB / 2.0 + 2.0)
            .h(4.0)
            .fill(c.accent);
        let mut knob = thumb(t)
            .key(knob_key.clone())
            .absolute()
            .top(4.0)
            .start_frac(at)
            .margin_start(-THUMB / 2.0);
        if !self.dragging {
            fill = fill.animate(slip_spring());
            knob = knob.animate(slip_spring());
        }
        let knob = slider_node(
            t,
            knob,
            self.label.clone(),
            Node {
                scale,
                value,
                words: words.clone(),
                disabled: self.disabled,
                dragging: self.dragging,
                emit: self.on_event.clone(),
            },
        );
        let track = el()
            .h(THUMB + 8.0)
            .margin_xy(THUMB / 2.0, 0.0)
            .child(
                el().absolute()
                    .start(0.0)
                    .w_full()
                    .top(THUMB / 2.0 + 2.0)
                    .h(4.0)
                    .radius(t.radii.pill)
                    .fill(groove(t)),
            )
            // The mark of the middle, which the handle snaps to.
            .child(
                el().absolute()
                    .start_frac(from)
                    .margin_start(-1.0)
                    .top(6.0)
                    .size(2.0, 16.0)
                    .radius(1.0)
                    .fill(c.text_muted),
            )
            .child(fill)
            .child(knob);
        let surface = col().child(track);
        let reach = 0.03;
        let surface = if self.disabled {
            surface.cursor(Cursor::NotAllowed)
        } else {
            drag_value(surface, knob_key, self.on_event, move |ev| {
                let share = along(ev, THUMB / 2.0);
                if (share - from).abs() <= reach {
                    origin
                } else {
                    scale.at(share)
                }
            })
        };
        let mut out = col()
            .key(self.key)
            .min_w(200.0)
            .gap(t.spacing.s1)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(header(cx, &self.label, &words).margin_xy(THUMB / 2.0, 0.0))
            .child(surface);
        if let Some(ends) = self.ends {
            out = out.child(
                row()
                    .justify(Justify::SpaceBetween)
                    .margin_xy(THUMB / 2.0, 0.0)
                    .children(
                        ends.into_iter()
                            .map(|w| text(w).font_size(t.text.xs.size).color(c.text_muted)),
                    ),
            );
        }
        out
    }
}

/// One named stop of a [`StepSlider`].
#[derive(Clone, Debug, PartialEq)]
pub struct StepStop {
    label: String,
    caption: Option<String>,
}

impl StepStop {
    /// A stop named `label`.
    pub fn new(label: impl Into<String>) -> StepStop {
        StepStop {
            label: label.into(),
            caption: None,
        }
    }

    /// Words that say what the stop means, shown while it is chosen.
    pub fn caption(mut self, words: impl Into<String>) -> StepStop {
        self.caption = Some(words.into());
        self
    }
}

/// A slider between named stops. Its value is the number of the stop.
pub struct StepSlider<S> {
    key: Key,
    label: String,
    stops: Vec<StepStop>,
    value: f64,
    dragging: bool,
    disabled: bool,
    on_event: Option<Handler<S, SliderEvent>>,
}

impl<S: 'static> StepSlider<S> {
    /// A slider named `label` over `stops`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        stops: impl IntoIterator<Item = StepStop>,
    ) -> StepSlider<S> {
        StepSlider {
            key: key.into(),
            label: label.into(),
            stops: stops.into_iter().take(12).collect(),
            value: 0.0,
            dragging: false,
            disabled: false,
            on_event: None,
        }
    }

    /// The number of the chosen stop, from 0.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, SliderEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &SliderModel, get: fn(&mut S) -> &mut SliderModel) -> Self {
        self.value = model.value();
        self.dragging = model.is_dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element. With no stops it is empty.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let n = self.stops.len();
        if n == 0 {
            return el().key(self.key);
        }
        let scale = Scale {
            min: 0.0,
            max: (n - 1).max(1) as f64,
            step: 1.0,
        };
        let value = if n == 1 { 0.0 } else { scale.snap(self.value) };
        let chosen = value as usize;
        let place = |i: usize| (i as f32 + 0.5) / n as f32;
        let knob_key = Key::from(format!("{}:thumb", self.key));
        let knob = thumb(t)
            .key(knob_key.clone())
            .absolute()
            .top(4.0)
            .start_frac(place(chosen))
            .margin_start(-THUMB / 2.0)
            .animate(slip_spring());
        let knob = slider_node(
            t,
            knob,
            self.label.clone(),
            Node {
                scale,
                value,
                words: self.stops[chosen].label.clone(),
                disabled: self.disabled,
                dragging: self.dragging,
                emit: self.on_event.clone(),
            },
        );
        let line = |from: f32, share: f32, ink| {
            el().absolute()
                .start_frac(from)
                .w_frac(share)
                .top(THUMB / 2.0 + 2.0)
                .h(4.0)
                .radius(t.radii.pill)
                .fill(ink)
        };
        let dots = (0..n).map(|i| {
            el().absolute()
                .start_frac(place(i))
                .margin_start(-4.0)
                .top(THUMB / 2.0)
                .size(8.0, 8.0)
                .radius(4.0)
                .fill(if i <= chosen { c.accent } else { groove(t) })
        });
        let track = el()
            .h(THUMB + 8.0)
            .child(line(place(0), place(n - 1) - place(0), groove(t)))
            .child(
                line(place(0), place(chosen) - place(0), c.accent)
                    .key(format!("{}:fill", self.key))
                    .animate(slip_spring()),
            )
            .children(dots)
            .child(knob);
        let names = row().children(self.stops.iter().enumerate().map(|(i, stop)| {
            text(stop.label.clone())
                .grow(1.0)
                .w(0.0)
                .text_align(TextAlign::Center)
                .font_size(t.text.xs.size)
                .weight(if i == chosen {
                    t.text.weight.semibold
                } else {
                    t.text.weight.regular
                })
                .color(if i == chosen {
                    c.text_strong
                } else {
                    c.text_muted
                })
        }));
        let surface = col().gap(t.spacing.s1).child(track).child(names);
        let surface = if self.disabled {
            surface.cursor(Cursor::NotAllowed)
        } else {
            drag_value(surface, knob_key, self.on_event, move |ev| {
                let i = (along(ev, 0.0) * n as f32).floor() as usize;
                i.min(n - 1) as f64
            })
        };
        let mut out = col()
            .key(self.key.clone())
            .min_w(240.0)
            .gap(t.spacing.s2)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(surface);
        if self.stops.iter().any(|s| s.caption.is_some()) {
            let words = self.stops[chosen].caption.clone().unwrap_or_default();
            out = out.child(
                el().h(t.text.sm.line).child(switch_in(
                    format!("{}:caption:{chosen}", self.key),
                    Travel::Swap,
                    t,
                    text(words)
                        .absolute()
                        .start(0.0)
                        .w_full()
                        .text_align(TextAlign::Center)
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                )),
            );
        }
        out
    }
}
