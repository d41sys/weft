//! Round controls: an angle, a heading, a thermostat and an arc.
//!
//! Angles here are in degrees clockwise from the top.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Cap, Color, ColorExt, Cursor, Cx, DragEvent, DragPhase, El, Join, Justify,
    Key, KeyEvent, Path, Point, Rect, Role, TextAlign, col, el, path, text,
};

use super::ruler::{RulerEvent, RulerModel};
use super::{
    Node, Scale, THUMB, Words, drag_pair, drag_value, end_fades, fit, fluid, groove, handle_of,
    slider_node, thumb,
};
use crate::look::{Handler, gentle, scaled, slip_spring};
use crate::range_slider::{RangeHandle, RangeSliderEvent, RangeSliderModel};
use crate::slider::{SliderEvent, SliderModel};

/// Where an arc starts and how far it goes: three quarters of a ring, open at the bottom.
const START: f32 = -135.0;
const SWEEP: f32 = 270.0;

/// The point `r` px from `(c, c)` at `deg`.
fn around(c: f32, r: f32, deg: f32) -> Point {
    let (sin, cos) = deg.to_radians().sin_cos();
    Point::new(c + r * sin, c - r * cos)
}

/// The angle of `(x, y)` seen from `(c, c)`, -180 to 180.
fn angle_of(c: f32, x: f32, y: f32) -> f32 {
    (x - c).atan2(c - y).to_degrees()
}

/// The arc from `from` to `to` degrees as short straight pieces.
fn arc(c: f32, r: f32, from: f32, to: f32) -> Path {
    let mut p = Path::new();
    let steps = ((to - from).abs() / 3.0).ceil().max(1.0) as usize;
    p.move_to(around(c, r, from));
    for i in 1..=steps {
        p.line_to(around(c, r, from + (to - from) * i as f32 / steps as f32));
    }
    p
}

/// A drawing over the whole of a `size` px square.
fn drawing<S>(size: f32, line: Path, ink: Color, width: f32) -> El<S> {
    path(line)
        .view_box(Rect::new(0.0, 0.0, size, size))
        .path_stroke(ink, width)
        .stroke_cap(Cap::Round)
        .stroke_join(Join::Round)
        .size(size, size)
        .absolute()
        .left(0.0)
        .top(0.0)
        .ignore_pointer()
        .a11y_hidden(true)
}

/// Where along an arc the pointer is, 0 to 1. In the opening at the bottom it stays at the
/// end the value `now` is nearer.
fn arc_share(size: f32, ev: &DragEvent, now: f32) -> f32 {
    let mut deg = angle_of(size / 2.0, ev.at.x, ev.at.y);
    if ev.rtl {
        deg = -deg;
    }
    if !(START..=START + SWEEP).contains(&deg) {
        return if now > 0.5 { 1.0 } else { 0.0 };
    }
    (deg - START) / SWEEP
}

/// The pointer's place on a ring of `size`, or `None` at its very middle.
fn ring_angle(size: f32, ev: &DragEvent) -> Option<f32> {
    let c = size / 2.0;
    ((ev.at.x - c).hypot(ev.at.y - c) > 2.0).then(|| angle_of(c, ev.at.x, ev.at.y))
}

/// Within this many degrees of a detent a drag holds to it.
const PULL: f32 = 4.0;

/// A direction from 0 to 359 degrees on a round face, clockwise from the top. A drag holds at
/// every eighth of the turn; arrows move a degree (Page keys an eighth), Home is 0.
pub struct AngleSlider<S> {
    key: Key,
    label: String,
    degrees: f64,
    size: f32,
    detent: f64,
    dragging: bool,
    disabled: bool,
    on_event: Option<Handler<S, SliderEvent>>,
}

impl<S: 'static> AngleSlider<S> {
    /// A slider named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> AngleSlider<S> {
        AngleSlider {
            key: key.into(),
            label: label.into(),
            degrees: 0.0,
            size: 144.0,
            detent: 45.0,
            dragging: false,
            disabled: false,
            on_event: None,
        }
    }

    /// The angle.
    pub fn value(mut self, degrees: f64) -> Self {
        self.degrees = degrees;
        self
    }

    /// The width in px (144).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// The angles a drag holds to, every this many degrees (45); 0 for none.
    pub fn detent(mut self, every: f64) -> Self {
        self.detent = every;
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
        self.degrees = model.value();
        self.dragging = model.is_dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = fit(cx, scaled(t, self.size.clamp(96.0, 400.0)));
        let mid = size / 2.0;
        let value = if self.degrees.is_finite() {
            self.degrees.round().rem_euclid(360.0)
        } else {
            0.0
        };
        let deg = value as f32;
        let words = format!("{value:.0}°");
        let knob_r = mid - THUMB / 2.0 - 2.0;
        let mut minor = Path::new();
        let mut major = Path::new();
        for i in 0..24 {
            let a = i as f32 * 15.0;
            let (into, inner) = if i % 3 == 0 {
                (&mut major, knob_r - 18.0)
            } else {
                (&mut minor, knob_r - 16.0)
            };
            into.move_to(around(mid, inner, a))
                .line_to(around(mid, knob_r - 12.0, a));
        }
        let tip = around(mid, knob_r, deg);
        let mut needle = Path::new();
        needle.move_to(around(mid, size * 0.2, deg)).line_to(tip);
        let knob_key = Key::from(format!("{}:thumb", self.key));
        let knob = thumb(t)
            .key(knob_key.clone())
            .absolute()
            .left(tip.x - THUMB / 2.0)
            .top(tip.y - THUMB / 2.0);
        let mut knob = slider_node(
            t,
            knob,
            self.label.clone(),
            Node {
                scale: Scale {
                    min: 0.0,
                    max: 359.0,
                    step: 1.0,
                },
                value,
                words: words.clone(),
                disabled: self.disabled,
                dragging: self.dragging,
                emit: None,
            },
        );
        let dragging = self.dragging;
        if let (Some(h), false) = (self.on_event.clone(), self.disabled) {
            let tool = Rc::clone(&h);
            let turn = move |by: f64| (value + by).rem_euclid(360.0);
            knob = knob
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    // Turning is clockwise in every language: Right and Up.
                    let to = match ev.key.as_str() {
                        "Escape" if dragging => {
                            h(s, a, SliderEvent::Cancel);
                            return true;
                        }
                        "ArrowRight" | "ArrowUp" => turn(1.0),
                        "ArrowLeft" | "ArrowDown" => turn(-1.0),
                        "PageUp" => turn(45.0),
                        "PageDown" => turn(-45.0),
                        "Home" => 0.0,
                        "End" => 180.0,
                        _ => return false,
                    };
                    h(s, a, SliderEvent::Step(to));
                    true
                })
                .on_adjust_with(move |s, a, adj| {
                    let to = match adj {
                        Adjust::Increment => turn(1.0),
                        Adjust::Decrement => turn(-1.0),
                        Adjust::Set(v) if v.is_finite() => v.round().rem_euclid(360.0),
                        Adjust::Set(_) => return,
                    };
                    tool(s, a, SliderEvent::Step(to));
                });
        }
        let face = el()
            .size(size, size)
            .shrink(0.0)
            .radius(mid)
            .fill(c.sunken)
            .child(drawing(size, minor, c.line_strong, 1.0))
            .child(drawing(size, major, c.text_muted, 1.5))
            .child(drawing(size, needle, c.accent, 2.0))
            .child(
                text(words)
                    .absolute()
                    .left(0.0)
                    .top(mid - t.text.lg.line / 2.0)
                    .w(size)
                    .text_align(TextAlign::Center)
                    .tabular_nums()
                    .font_size(t.text.lg.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .a11y_hidden(true),
            )
            .child(knob);
        let detent = if self.detent.is_finite() {
            self.detent.clamp(0.0, 180.0)
        } else {
            0.0
        };
        let face = if self.disabled {
            face.cursor(Cursor::NotAllowed)
        } else {
            drag_value(face, knob_key, self.on_event, move |ev| {
                let Some(a) = ring_angle(size, ev) else {
                    return value;
                };
                let a = f64::from(a).rem_euclid(360.0).round();
                if detent > 0.0 {
                    let near = (a / detent).round() * detent;
                    if (near - a).abs() <= f64::from(PULL) {
                        return near.rem_euclid(360.0);
                    }
                }
                a.rem_euclid(360.0)
            })
        };
        face.key(self.key)
            .dir(weft::Direction::Ltr)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
    }
}

/// `next` degrees as the angle nearest `prev`, past 0 or 360 if that is shorter: what keeps a
/// compass that eases to a new heading turning the short way.
pub fn unwrap_heading(prev: f64, next: f64) -> f64 {
    if !prev.is_finite() {
        return if next.is_finite() { next } else { 0.0 };
    }
    if !next.is_finite() {
        return prev;
    }
    prev + (next - prev + 180.0).rem_euclid(360.0) - 180.0
}

type CompassBind<S> = (RulerModel, fn(&mut S) -> &mut RulerModel);

/// Px a degree takes on the tape.
const TAPE_PITCH: f32 = 2.4;

/// A heading, as a turning card under a fixed pointer or as a tape. Unbound it only shows;
/// bound it can be turned. The heading can pass 360 or go under 0: it eases the way the
/// number went (see [`unwrap_heading`]).
pub struct Compass<S> {
    key: Key,
    label: String,
    points: [String; 4],
    heading: f64,
    tape: bool,
    size: f32,
    disabled: bool,
    bind: Option<CompassBind<S>>,
}

impl<S: 'static> Compass<S> {
    /// A compass named `label` whose points are named `points`: north, east, south, west.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        points: [impl Into<String>; 4],
    ) -> Compass<S> {
        Compass {
            key: key.into(),
            label: label.into(),
            points: points.map(Into::into),
            heading: 0.0,
            tape: false,
            size: 0.0,
            disabled: false,
            bind: None,
        }
    }

    /// The heading in degrees.
    pub fn heading(mut self, degrees: f64) -> Self {
        self.heading = degrees;
        self
    }

    /// A flat tape in place of the round card.
    pub fn tape(mut self, on: bool) -> Self {
        self.tape = on;
        self
    }

    /// The width in px (176 round, 320 as a tape).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Lets the person turn the model `get` finds in the state.
    pub fn bind(mut self, model: &RulerModel, get: fn(&mut S) -> &mut RulerModel) -> Self {
        self.heading = model.value();
        self.bind = Some((*model, get));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let heading = if self.heading.is_finite() {
            self.heading.clamp(-1e9, 1e9)
        } else {
            0.0
        };
        let shown = heading.round().rem_euclid(360.0);
        let words = format!("{shown:.0}°");
        let model = self.bind.map(|b| b.0).unwrap_or_default();
        let dragging = model.is_dragging();
        let (body, size) = if self.tape {
            let width = scaled(
                t,
                if self.size > 0.0 { self.size } else { 320.0 }.clamp(160.0, 900.0),
            );
            let tall = scaled(t, 48.0);
            let near = (heading / 5.0).round() as i64;
            let reach = (width / TAPE_PITCH / 10.0).ceil() as i64 + 36;
            let mut strip = el()
                .key(format!("{}:strip", self.key))
                .absolute()
                .start_frac(0.5)
                .margin_start(-(heading as f32) * TAPE_PITCH)
                .top(0.0)
                .size(1.0, tall);
            if !dragging {
                strip = strip.animate(gentle(t));
            }
            for i in near - reach..=near + reach {
                let deg = i * 5;
                let x = deg as f32 * TAPE_PITCH;
                let turn = deg.rem_euclid(360);
                let big = turn % 15 == 0;
                strip = strip.child(
                    el().key(format!("{}:mark{i}", self.key))
                        .absolute()
                        .left(x - 0.5)
                        .top(tall - if big { 14.0 } else { 9.0 })
                        .size(1.0, if big { 14.0 } else { 9.0 })
                        .fill(if big { c.text_muted } else { c.line_strong }),
                );
                if turn % 45 == 0 {
                    let name = match turn {
                        0 => self.points[0].clone(),
                        90 => self.points[1].clone(),
                        180 => self.points[2].clone(),
                        270 => self.points[3].clone(),
                        _ => turn.to_string(),
                    };
                    strip = strip.child(
                        text(name)
                            .key(format!("{}:name{i}", self.key))
                            .absolute()
                            .left(x - 24.0)
                            .top(8.0)
                            .w(48.0)
                            .text_align(TextAlign::Center)
                            .font_size(t.text.sm.size)
                            .weight(if turn % 90 == 0 {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.regular
                            })
                            .color(if turn % 90 == 0 {
                                c.text_strong
                            } else {
                                c.text_muted
                            }),
                    );
                }
            }
            let tape = el()
                .h(tall)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .clip()
                .child(strip.a11y_hidden(true))
                .children(end_fades(c.sunken, tall))
                .child(
                    el().absolute()
                        .start_frac(0.5)
                        .margin_start(-1.5)
                        .top(tall - 22.0)
                        .size(3.0, 22.0)
                        .radius(1.5)
                        .fill(c.accent),
                );
            (tape, width)
        } else {
            let size = fit(
                cx,
                scaled(
                    t,
                    if self.size > 0.0 { self.size } else { 176.0 }.clamp(112.0, 480.0),
                ),
            );
            let mid = size / 2.0;
            let mut minor = Path::new();
            let mut major = Path::new();
            for i in 0..72 {
                let a = i as f32 * 5.0;
                let (into, inner) = if i % 9 == 0 {
                    (&mut major, mid - 16.0)
                } else {
                    (&mut minor, mid - 12.0)
                };
                into.move_to(around(mid, inner, a))
                    .line_to(around(mid, mid - 7.0, a));
            }
            let mut card = el()
                .key(format!("{}:card", self.key))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(size, size)
                .rotate(-heading as f32)
                .a11y_hidden(true)
                .child(drawing(size, minor, c.line_strong, 1.0))
                .child(drawing(size, major, c.text_muted, 1.5));
            if !dragging {
                card = card.animate(gentle(t));
            }
            for (i, name) in self.points.iter().enumerate() {
                let at = around(mid, mid - 30.0, i as f32 * 90.0);
                card = card.child(
                    text(name.clone())
                        .absolute()
                        .left(at.x - 16.0)
                        .top(at.y - t.text.sm.line / 2.0)
                        .w(32.0)
                        .text_align(TextAlign::Center)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(if i == 0 { c.danger } else { c.text_strong })
                        .rotate(i as f32 * 90.0),
                );
            }
            let mut pointer = Path::new();
            pointer
                .move_to(Point::new(mid, 15.0))
                .line_to(Point::new(mid - 6.0, 2.0))
                .line_to(Point::new(mid + 6.0, 2.0))
                .close();
            let face = el()
                .size(size, size)
                .shrink(0.0)
                .radius(mid)
                .fill(c.sunken)
                .child(card)
                .child(drawing(size, pointer, c.accent, 1.0).path_fill(c.accent))
                .child(
                    text(words.clone())
                        .absolute()
                        .left(0.0)
                        .top(mid - t.text.lg.line / 2.0)
                        .w(size)
                        .text_align(TextAlign::Center)
                        .tabular_nums()
                        .font_size(t.text.lg.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .a11y_hidden(true),
                );
            (face, size)
        };
        let mut body = body.key(self.key.clone()).dir(weft::Direction::Ltr);
        match self.bind {
            None => {
                body = body
                    .role(Role::Image)
                    .label(self.label.clone())
                    .value_text(words.clone());
            }
            Some((_, get)) => {
                let emit: Handler<S, SliderEvent> = Rc::new(move |s: &mut S, _: &mut Act, ev| {
                    get(s).apply(match ev {
                        SliderEvent::Step(v) => RulerEvent::Step(v),
                        SliderEvent::Cancel => RulerEvent::Cancel,
                        _ => return,
                    });
                });
                let node = Scale {
                    min: 0.0,
                    max: 360.0,
                    step: 1.0,
                };
                body = slider_node(
                    t,
                    body,
                    self.label.clone(),
                    Node {
                        scale: node,
                        value: shown,
                        words: words.clone(),
                        disabled: self.disabled,
                        dragging,
                        emit: None,
                    },
                );
                if !self.disabled {
                    let tool = Rc::clone(&emit);
                    body = body
                        .on_key_with(move |s, a, ev: &KeyEvent| {
                            let m = ev.mods;
                            if m.cmd || m.ctrl || m.alt {
                                return false;
                            }
                            let to = match ev.key.as_str() {
                                "Escape" if dragging => {
                                    emit(s, a, SliderEvent::Cancel);
                                    return true;
                                }
                                "ArrowRight" | "ArrowUp" => heading + 1.0,
                                "ArrowLeft" | "ArrowDown" => heading - 1.0,
                                "PageUp" => heading + 15.0,
                                "PageDown" => heading - 15.0,
                                "Home" => unwrap_heading(heading, 0.0),
                                "End" => unwrap_heading(heading, 180.0),
                                _ => return false,
                            };
                            emit(s, a, SliderEvent::Step(to));
                            true
                        })
                        .on_adjust_with(move |s, a, adj| {
                            let to = match adj {
                                Adjust::Increment => heading + 1.0,
                                Adjust::Decrement => heading - 1.0,
                                Adjust::Set(v) if v.is_finite() => unwrap_heading(heading, v),
                                Adjust::Set(_) => return,
                            };
                            tool(s, a, SliderEvent::Step(to));
                        });
                    let from = model.start().unwrap_or(heading);
                    let tape = self.tape;
                    let key = self.key.clone();
                    body = body
                        .cursor(Cursor::Grab)
                        .on_drag_with(move |s, a, ev: DragEvent| {
                            // The card goes with the finger: the tape slides, the ring turns.
                            let turned = if tape {
                                f64::from(-ev.dx / TAPE_PITCH)
                            } else {
                                let mid = size / 2.0;
                                let now = angle_of(mid, ev.at.x, ev.at.y);
                                let was = angle_of(mid, ev.at.x - ev.dx, ev.at.y - ev.dy);
                                -unwrap_heading(0.0, f64::from(now - was))
                            };
                            match ev.phase {
                                DragPhase::Start => {
                                    a.focus(key.clone());
                                    get(s).apply(RulerEvent::Begin);
                                }
                                DragPhase::Move => {
                                    let to = unwrap_heading(get(s).value(), from + turned);
                                    get(s).apply(RulerEvent::Drag(to));
                                }
                                DragPhase::End => get(s).apply(RulerEvent::End(-1e9, 1e9, 1.0)),
                            }
                        });
                    if dragging {
                        body = body.on_interval_with(crate::effects::FRAME, move |s, a| {
                            get(s).apply(RulerEvent::Tick(a.elapsed()));
                        });
                    }
                } else {
                    body = body.cursor(Cursor::NotAllowed);
                }
            }
        }
        let body = body.opacity(if self.disabled { 0.5 } else { 1.0 });
        if self.tape {
            fluid(body, size).justify(Justify::Center)
        } else {
            body
        }
    }
}

/// The colour of a temperature, 0 the coldest of the dial and 1 the warmest.
fn warmth(cx: &Cx, share: f32) -> Color {
    let c = &cx.theme().colors;
    if share < 0.5 {
        c.accent.mix(c.warning, share * 2.0)
    } else {
        c.warning.mix(c.danger, share * 2.0 - 1.0)
    }
}

/// A dial of temperature: an arc from cold to warm, the set point to drag and the temperature
/// that is now.
pub struct Thermostat<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    set: f64,
    current: Option<f64>,
    caption: String,
    size: f32,
    dragging: bool,
    disabled: bool,
    format: Option<Words>,
    on_event: Option<Handler<S, SliderEvent>>,
}

/// Marks round a thermostat.
const MARKS: usize = 46;

impl<S: 'static> Thermostat<S> {
    /// A thermostat named `label`, 10 to 30 by halves.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Thermostat<S> {
        Thermostat {
            key: key.into(),
            label: label.into(),
            min: 10.0,
            max: 30.0,
            step: 0.5,
            set: 20.0,
            current: None,
            caption: String::new(),
            size: 224.0,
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

    /// The temperature that is asked for.
    pub fn value(mut self, value: f64) -> Self {
        self.set = value;
        self
    }

    /// The temperature that is now, and the words said under the set point ("Now 19°").
    pub fn current(mut self, value: f64, words: impl Into<String>) -> Self {
        self.current = Some(value);
        self.caption = words.into();
        self
    }

    /// The width in px (224).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// The words for a temperature.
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
        self.set = model.value();
        self.dragging = model.is_dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = fit(cx, scaled(t, self.size.clamp(144.0, 480.0)));
        let mid = size / 2.0;
        let r = mid - 16.0;
        let scale = Scale::new(self.min, self.max, self.step);
        let value = scale.snap(self.set);
        let words = scale.say(&self.format, value);
        let at = scale.frac(value);
        let now = self
            .current
            .filter(|v| v.is_finite())
            .map(|v| scale.frac(v));
        let angle = |share: f32| START + SWEEP * share;
        let mut dial = el().size(size, size).shrink(0.0);
        for i in 0..MARKS {
            let share = i as f32 / (MARKS - 1) as f32;
            // Lit between what is and what is asked for.
            let lit = now.is_some_and(|n| share >= n.min(at) - 0.005 && share <= n.max(at) + 0.005);
            let mut mark = Path::new();
            mark.move_to(around(mid, r - 9.0, angle(share)))
                .line_to(around(mid, r + 7.0, angle(share)));
            let ink = warmth(cx, share);
            dial = dial.child(
                drawing(
                    size,
                    mark,
                    if lit { ink } else { ink.with_alpha(0.28) },
                    3.0,
                )
                .mirror_rtl()
                .key(format!("{}:mark{i}", self.key)),
            );
        }
        if let Some(n) = now {
            let p = around(mid, r - 17.0, angle(n));
            dial = dial.child(
                el().absolute()
                    .start(p.x - 3.0)
                    .top(p.y - 3.0)
                    .size(6.0, 6.0)
                    .radius(3.0)
                    .fill(c.text_strong),
            );
        }
        let tip = around(mid, r - 1.0, angle(at));
        let knob_key = Key::from(format!("{}:thumb", self.key));
        let mut knob = thumb(t)
            .key(knob_key.clone())
            .size(24.0, 24.0)
            .radius(12.0)
            .border(3.0, warmth(cx, at))
            .absolute()
            .start(tip.x - 12.0)
            .top(tip.y - 12.0);
        if !self.dragging {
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
        let line = |top: f32, words: String| {
            text(words)
                .absolute()
                .start(0.0)
                .top(top)
                .w(size)
                .text_align(TextAlign::Center)
                .a11y_hidden(true)
        };
        dial = dial
            .child(
                line(mid - scaled(t, 26.0), words)
                    .tabular_nums()
                    .font_size(t.text.lg.size * 2.0)
                    .line_height(1.2)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                line(mid + scaled(t, 18.0), self.caption)
                    .tabular_nums()
                    .font_size(t.text.sm.size)
                    .color(c.text_muted),
            )
            .child(knob);
        let dial = if self.disabled {
            dial.cursor(Cursor::NotAllowed)
        } else {
            drag_value(dial, knob_key, self.on_event, move |ev| {
                scale.at(arc_share(size, ev, at))
            })
        };
        dial.key(self.key)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
    }
}

/// An arc with one handle, or two for a range, and the value in the middle.
pub struct ArcSlider<S> {
    key: Key,
    labels: [String; 2],
    two: bool,
    min: f64,
    max: f64,
    step: f64,
    values: (f64, f64),
    caption: String,
    size: f32,
    dragging: bool,
    disabled: bool,
    format: Option<Words>,
    one_event: Option<Handler<S, SliderEvent>>,
    two_event: Option<Handler<S, RangeSliderEvent>>,
}

impl<S: 'static> ArcSlider<S> {
    fn blank(key: impl Into<Key>, labels: [String; 2], two: bool) -> ArcSlider<S> {
        ArcSlider {
            key: key.into(),
            labels,
            two,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            values: (0.0, 0.0),
            caption: String::new(),
            size: 176.0,
            dragging: false,
            disabled: false,
            format: None,
            one_event: None,
            two_event: None,
        }
    }

    /// One handle, named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ArcSlider<S> {
        ArcSlider::blank(key, [label.into(), String::new()], false)
    }

    /// Two handles, named `low` and `high`.
    pub fn between(
        key: impl Into<Key>,
        low: impl Into<String>,
        high: impl Into<String>,
    ) -> ArcSlider<S> {
        ArcSlider::blank(key, [low.into(), high.into()], true)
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

    /// The value of one handle.
    pub fn value(mut self, value: f64) -> Self {
        self.values.0 = value;
        self
    }

    /// The values of two handles.
    pub fn values(mut self, low: f64, high: f64) -> Self {
        self.values = (low, high);
        self
    }

    /// Words under the value.
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = words.into();
        self
    }

    /// The width in px (176).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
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

    /// Shows and changes a model of one value ([`ArcSlider::new`]).
    pub fn bind(mut self, model: &SliderModel, get: fn(&mut S) -> &mut SliderModel) -> Self {
        self.values.0 = model.value();
        self.dragging = model.is_dragging();
        self.one_event = Some(Rc::new(move |s, _, ev| get(s).apply(ev)));
        self
    }

    /// Shows and changes a model of two values ([`ArcSlider::between`]).
    pub fn bind_range(
        mut self,
        model: &RangeSliderModel,
        get: fn(&mut S) -> &mut RangeSliderModel,
    ) -> Self {
        self.values = (model.start(), model.end());
        self.dragging = model.dragging();
        self.two_event = Some(Rc::new(move |s, _, ev| get(s).apply(ev)));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = fit(cx, scaled(t, self.size.clamp(112.0, 480.0)));
        let mid = size / 2.0;
        let r = mid - 14.0;
        let scale = Scale::new(self.min, self.max, self.step);
        let lo = scale.snap(self.values.0);
        let hi = scale.snap(self.values.1).max(lo);
        let (from, to) = if self.two {
            (scale.frac(lo), scale.frac(hi))
        } else {
            (0.0, scale.frac(lo))
        };
        let angle = |share: f32| START + SWEEP * share;
        let mut dial = el().size(size, size).shrink(0.0).child(drawing(
            size,
            arc(mid, r, START, -START),
            groove(t),
            10.0,
        ));
        if to > from {
            dial = dial.child(
                drawing(size, arc(mid, r, angle(from), angle(to)), c.accent, 10.0)
                    .key(format!("{}:fill", self.key))
                    .mirror_rtl(),
            );
        }
        let keys = [
            Key::from(format!("{}:low", self.key)),
            Key::from(format!("{}:high", self.key)),
        ];
        let handles = if self.two {
            vec![
                (lo, from, scale.min, hi, Some(RangeHandle::Start)),
                (hi, to, lo, scale.max, Some(RangeHandle::End)),
            ]
        } else {
            vec![(lo, to, scale.min, scale.max, None)]
        };
        for (i, (value, share, min, max, handle)) in handles.into_iter().enumerate() {
            let p = around(mid, r, angle(share));
            let mut knob = thumb(t)
                .key(keys[i].clone())
                .absolute()
                .start(p.x - THUMB / 2.0)
                .top(p.y - THUMB / 2.0);
            if !self.dragging {
                knob = knob.animate(slip_spring());
            }
            dial = dial.child(slider_node(
                t,
                knob,
                self.labels[i].clone(),
                Node {
                    scale: Scale { min, max, ..scale },
                    value,
                    words: scale.say(&self.format, value),
                    disabled: self.disabled,
                    dragging: self.dragging,
                    emit: match handle {
                        Some(h) => handle_of(&self.two_event, h),
                        None => self.one_event.clone(),
                    },
                },
            ));
        }
        let value = if self.two {
            format!(
                "{} – {}",
                scale.say(&self.format, lo),
                scale.say(&self.format, hi)
            )
        } else {
            scale.say(&self.format, lo)
        };
        dial = dial.child(
            col()
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(size, size)
                .center()
                .align(Align::Center)
                .ignore_pointer()
                .a11y_hidden(true)
                .child(
                    text(value)
                        .tabular_nums()
                        .font_size(if self.two {
                            t.text.lg.size
                        } else {
                            t.text.lg.size * 1.6
                        })
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(self.caption)
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
        );
        let dial = if self.disabled {
            dial.cursor(Cursor::NotAllowed)
        } else if self.two {
            drag_pair(dial, keys, (lo, hi), self.two_event, move |ev| {
                scale.at(arc_share(size, ev, (from + to) / 2.0))
            })
        } else {
            drag_value(dial, keys[0].clone(), self.one_event, move |ev| {
                scale.at(arc_share(size, ev, to))
            })
        };
        dial.key(self.key)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_turns_the_short_way() {
        assert_eq!(unwrap_heading(359.0, 1.0), 361.0);
        assert_eq!(unwrap_heading(10.0, 350.0), -10.0);
        assert_eq!(unwrap_heading(f64::NAN, 5.0), 5.0);
        assert_eq!(unwrap_heading(5.0, f64::INFINITY), 5.0);
    }
}
