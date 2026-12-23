//! Two values at once: a pad with a crosshair, and a stick that springs back.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, col, el, row, text,
};

use super::{Node, Scale, Words, groove, slider_node};
use crate::look::{Handler, pop_spring, slip_spring};
use crate::slider::SliderEvent;

/// What happens to a [`PadModel`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadEvent {
    /// The pointer took hold.
    Begin,
    /// The finger asks for this point.
    Drag(f64, f64),
    /// The button went up.
    End,
    /// A key or a tool asked for this point.
    Set(f64, f64),
    /// Escape while held: back to where it was.
    Cancel,
}

/// The two values of an [`XyPad`] or a [`JoyPad`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadModel {
    x: f64,
    y: f64,
    origin: Option<(f64, f64)>,
}

impl PadModel {
    /// A pad at `(x, y)`.
    pub fn new(x: f64, y: f64) -> PadModel {
        PadModel { x, y, origin: None }
    }

    /// The value across.
    pub fn x(&self) -> f64 {
        self.x
    }

    /// The value up.
    pub fn y(&self) -> f64 {
        self.y
    }

    /// Whether the pointer holds it.
    pub fn is_dragging(&self) -> bool {
        self.origin.is_some()
    }

    /// Does what the pad says.
    pub fn apply(&mut self, ev: PadEvent) {
        match ev {
            PadEvent::Begin => self.origin = Some((self.x, self.y)),
            PadEvent::Drag(x, y) => {
                if self.origin.is_some() {
                    (self.x, self.y) = (x, y);
                }
            }
            PadEvent::End => self.origin = None,
            PadEvent::Set(x, y) => (self.x, self.y) = (x, y),
            PadEvent::Cancel => {
                if let Some(was) = self.origin.take() {
                    (self.x, self.y) = was;
                }
            }
        }
    }
}

/// A square that sets two values, with a crosshair on the point and the axes named.
pub struct XyPad<S> {
    key: Key,
    names: [String; 2],
    x: (f64, f64),
    y: (f64, f64),
    step: f64,
    values: (f64, f64),
    size: f32,
    dragging: bool,
    disabled: bool,
    format: Option<Words>,
    on_event: Option<Handler<S, PadEvent>>,
}

impl<S: 'static> XyPad<S> {
    /// A pad whose value across is named `x` and whose value up is named `y`, both 0 to 100.
    pub fn new(key: impl Into<Key>, x: impl Into<String>, y: impl Into<String>) -> XyPad<S> {
        XyPad {
            key: key.into(),
            names: [x.into(), y.into()],
            x: (0.0, 100.0),
            y: (0.0, 100.0),
            step: 1.0,
            values: (50.0, 50.0),
            size: 220.0,
            dragging: false,
            disabled: false,
            format: None,
            on_event: None,
        }
    }

    /// The range across.
    pub fn x_range(mut self, min: f64, max: f64) -> Self {
        self.x = (min, max);
        self
    }

    /// The range up.
    pub fn y_range(mut self, min: f64, max: f64) -> Self {
        self.y = (min, max);
        self
    }

    /// The step of both.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// The side of the square in px (220).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// The words for a value of either axis.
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
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, PadEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &PadModel, get: fn(&mut S) -> &mut PadModel) -> Self {
        self.values = (model.x, model.y);
        self.dragging = model.is_dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let xs = Scale::new(self.x.0, self.x.1, self.step);
        let ys = Scale::new(self.y.0, self.y.1, self.step);
        let (x, y) = (xs.snap(self.values.0), ys.snap(self.values.1));
        let size = self.size.clamp(96.0, 640.0);
        let inner = size - 24.0;
        let (fx, fy) = (xs.frac(x), 1.0 - ys.frac(y));
        let words = [xs.say(&self.format, x), ys.say(&self.format, y)];
        let moves = !self.dragging;
        let soft = |e: El<S>| {
            if moves { e.animate(slip_spring()) } else { e }
        };
        let mut field = el().absolute().start(12.0).top(12.0).size(inner, inner);
        for i in 1..4 {
            let f = i as f32 / 4.0;
            field = field
                .child(
                    el().absolute()
                        .start_frac(f)
                        .top(0.0)
                        .size(1.0, inner)
                        .fill(c.line),
                )
                .child(
                    el().absolute()
                        .start(0.0)
                        .top(f * inner)
                        .size(inner, 1.0)
                        .fill(c.line),
                );
        }
        field = field
            .child(soft(
                el().key(format!("{}:across", self.key))
                    .absolute()
                    .start(0.0)
                    .top(fy * inner - 0.5)
                    .size(inner, 1.0)
                    .fill(c.accent.with_alpha(0.55)),
            ))
            .child(soft(
                el().key(format!("{}:up", self.key))
                    .absolute()
                    .start_frac(fx)
                    .margin_start(-0.5)
                    .top(0.0)
                    .size(1.0, inner)
                    .fill(c.accent.with_alpha(0.55)),
            ));
        let knob_key = Key::from(format!("{}:thumb", self.key));
        let y_key = Key::from(format!("{}:y", self.key));
        let knob = soft(
            el().key(knob_key.clone())
                .absolute()
                .start_frac(fx)
                .margin_start(-12.0)
                .top(fy * inner - 12.0)
                .size(24.0, 24.0)
                .radius(12.0)
                .center()
                .cursor(Cursor::Grab)
                .child(
                    el().size(14.0, 14.0)
                        .radius(7.0)
                        .fill(c.accent)
                        .border(2.0, c.raised),
                ),
        );
        let mut knob = slider_node(
            t,
            knob,
            self.names[0].clone(),
            Node {
                scale: xs,
                value: x,
                words: format!("{}, {}", words[0], words[1]),
                disabled: self.disabled,
                dragging: self.dragging,
                emit: None,
            },
        );
        let dragging = self.dragging;
        if let (Some(h), false) = (self.on_event.clone(), self.disabled) {
            let tool = Rc::clone(&h);
            knob = knob
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let name = ev.key.as_str();
                    if name == "Escape" && dragging {
                        h(s, a, PadEvent::Cancel);
                        return true;
                    }
                    let (nx, ny) = match name {
                        "ArrowLeft" | "ArrowRight" | "Home" | "End" => {
                            let Some(to) = xs.key(name, a.rtl(), x) else {
                                return false;
                            };
                            (to, y)
                        }
                        _ => {
                            let Some(to) = ys.key(name, false, y) else {
                                return false;
                            };
                            (x, to)
                        }
                    };
                    h(s, a, PadEvent::Set(nx, ny));
                    true
                })
                .on_adjust_with(move |s, a, adj| {
                    let to = match adj {
                        Adjust::Increment => x + xs.nudge(),
                        Adjust::Decrement => x - xs.nudge(),
                        Adjust::Set(v) if v.is_finite() => v,
                        Adjust::Set(_) => return,
                    };
                    tool(s, a, PadEvent::Set(xs.snap(to), y));
                });
        }
        field = field.child(knob);
        let mut pad = el()
            .size(size, size)
            .shrink(0.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .child(field);
        if self.disabled {
            pad = pad.cursor(Cursor::NotAllowed);
        } else if let Some(h) = self.on_event.clone() {
            let focus = knob_key.clone();
            pad = pad
                .cursor(Cursor::Crosshair)
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let px = if ev.rtl { ev.size.w - ev.at.x } else { ev.at.x };
                    let to = PadEvent::Drag(
                        xs.at((px - 12.0) / inner),
                        ys.at(1.0 - (ev.at.y - 12.0) / inner),
                    );
                    match ev.phase {
                        DragPhase::Start => {
                            a.focus(focus.clone());
                            h(s, a, PadEvent::Begin);
                            h(s, a, to);
                        }
                        DragPhase::Move => h(s, a, to),
                        DragPhase::End => h(s, a, PadEvent::End),
                    }
                });
        }
        // The value up is its own slider, under the pad, for tools and for Tab.
        let y_emit: Option<Handler<S, SliderEvent>> = self.on_event.clone().map(|h| {
            let one: Handler<S, SliderEvent> = Rc::new(move |s, a, ev| match ev {
                SliderEvent::Step(v) => h(s, a, PadEvent::Set(x, v)),
                SliderEvent::Cancel => h(s, a, PadEvent::Cancel),
                _ => {}
            });
            one
        });
        let readout = |name: &str, value: &str| {
            row()
                .gap(t.spacing.s2)
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .radius(t.radii.small)
                .align(Align::Center)
                .child(text(name).font_size(t.text.sm.size).color(c.text_muted))
                .child(
                    text(value)
                        .tabular_nums()
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
        };
        let y_chip = slider_node(
            t,
            readout(&self.names[1], &words[1]).key(y_key),
            self.names[1].clone(),
            Node {
                scale: ys,
                value: y,
                words: words[1].clone(),
                disabled: self.disabled,
                dragging: self.dragging,
                emit: y_emit,
            },
        );
        col()
            .key(self.key.clone())
            .align(Align::Center)
            .gap(t.spacing.s2)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(pad)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(readout(&self.names[0], &words[0]).a11y_hidden(true))
                    .child(y_chip),
            )
    }
}

/// How far an arrow key pushes a stick.
const PUSH: f64 = 0.25;

/// A stick in a ring. Each value runs from -1 to 1, up and right being positive, and both go
/// back to 0 when it is let go. From the keys the arrows push it a step at a time, and
/// Escape, Home, Space or leaving it lets it go.
pub struct JoyPad<S> {
    key: Key,
    label: String,
    values: (f64, f64),
    size: f32,
    dragging: bool,
    disabled: bool,
    format: Option<Rc<dyn Fn(f64, f64) -> String>>,
    on_event: Option<Handler<S, PadEvent>>,
}

/// `(x, y)` kept within the ring of radius 1; not a number is the middle.
fn in_ring(x: f64, y: f64) -> (f64, f64) {
    if !x.is_finite() || !y.is_finite() {
        return (0.0, 0.0);
    }
    let far = x.hypot(y);
    if far > 1.0 {
        (x / far, y / far)
    } else {
        (x, y)
    }
}

impl<S: 'static> JoyPad<S> {
    /// A stick named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> JoyPad<S> {
        JoyPad {
            key: key.into(),
            label: label.into(),
            values: (0.0, 0.0),
            size: 144.0,
            dragging: false,
            disabled: false,
            format: None,
            on_event: None,
        }
    }

    /// The width of the ring in px (144).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// The words for where it points.
    pub fn format(mut self, f: impl Fn(f64, f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened. It ends with `Set(0.0, 0.0)`.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, PadEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and moves the model `get` finds in the state.
    pub fn bind(mut self, model: &PadModel, get: fn(&mut S) -> &mut PadModel) -> Self {
        self.values = (model.x, model.y);
        self.dragging = model.is_dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = self.size.clamp(72.0, 400.0);
        let knob = size * 0.38;
        let reach = (size - knob) / 2.0 - 4.0;
        let (x, y) = in_ring(self.values.0, self.values.1);
        let words = match &self.format {
            Some(f) => f(x, y),
            None => format!("{x:.2}, {y:.2}"),
        };
        let scale = Scale::new(-1.0, 1.0, PUSH);
        let mut stick = el()
            .key(format!("{}:stick", self.key))
            .absolute()
            .left((size - knob) / 2.0)
            .top((size - knob) / 2.0)
            .size(knob, knob)
            .radius(knob / 2.0)
            .fill(if self.dragging { c.accent } else { c.raised })
            .border(1.5, c.accent)
            .translate(x as f32 * reach, -y as f32 * reach)
            .cursor(Cursor::Grab);
        // It follows the finger at once and springs back when let go.
        stick = if self.dragging {
            stick.animate(slip_spring())
        } else {
            stick.animate(pop_spring())
        };
        let dragging = self.dragging;
        let mut ring = el()
            .size(size, size)
            .shrink(0.0)
            .radius(size / 2.0)
            .fill(c.sunken)
            .border(1.0, c.line_strong);
        // A mark toward each of the four ways.
        for (dx, dy) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
            let r = size / 2.0 - 9.0;
            ring = ring.child(
                el().absolute()
                    .left(size / 2.0 + dx * r - 3.0)
                    .top(size / 2.0 + dy * r - 3.0)
                    .size(4.0, 4.0)
                    .radius(2.0)
                    .fill(groove(t)),
            );
        }
        let stick_key = Key::from(format!("{}:stick", self.key));
        let mut stick = slider_node(
            t,
            stick,
            self.label.clone(),
            Node {
                scale,
                value: x,
                words,
                disabled: self.disabled,
                dragging,
                emit: None,
            },
        );
        if let (Some(h), false) = (self.on_event.clone(), self.disabled) {
            let (tool, left) = (Rc::clone(&h), Rc::clone(&h));
            stick = stick
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let (nx, ny) = match ev.key.as_str() {
                        "ArrowRight" => (x + PUSH, y),
                        "ArrowLeft" => (x - PUSH, y),
                        "ArrowUp" => (x, y + PUSH),
                        "ArrowDown" => (x, y - PUSH),
                        "Home" | " " | "Space" => (0.0, 0.0),
                        "Escape" if x != 0.0 || y != 0.0 || dragging => (0.0, 0.0),
                        _ => return false,
                    };
                    let (nx, ny) = in_ring(nx, ny);
                    if dragging {
                        h(s, a, PadEvent::End);
                    }
                    h(s, a, PadEvent::Set(nx, ny));
                    true
                })
                .on_adjust_with(move |s, a, adj| {
                    let to = match adj {
                        Adjust::Increment => x + PUSH,
                        Adjust::Decrement => x - PUSH,
                        Adjust::Set(v) if v.is_finite() => v,
                        Adjust::Set(_) => return,
                    };
                    let (nx, ny) = in_ring(to, y);
                    tool(s, a, PadEvent::Set(nx, ny));
                })
                .on_focus_change_with(move |s, a, has| {
                    if !has && !dragging && (x != 0.0 || y != 0.0) {
                        left(s, a, PadEvent::Set(0.0, 0.0));
                    }
                });
        }
        ring = ring.child(stick);
        if self.disabled {
            ring = ring.cursor(Cursor::NotAllowed);
        } else if let Some(h) = self.on_event.clone() {
            ring = ring.on_drag_with(move |s, a, ev: DragEvent| {
                let (dx, dy) = in_ring(
                    f64::from((ev.at.x - size / 2.0) / reach),
                    f64::from((size / 2.0 - ev.at.y) / reach),
                );
                match ev.phase {
                    DragPhase::Start => {
                        a.focus(stick_key.clone());
                        h(s, a, PadEvent::Begin);
                        h(s, a, PadEvent::Drag(dx, dy));
                    }
                    DragPhase::Move => h(s, a, PadEvent::Drag(dx, dy)),
                    DragPhase::End => {
                        h(s, a, PadEvent::End);
                        h(s, a, PadEvent::Set(0.0, 0.0));
                    }
                }
            });
        }
        ring.key(self.key.clone())
            .dir(weft::Direction::Ltr)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
    }
}
