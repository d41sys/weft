//! An easing curve with two handles, and a dot that moves as the curve says.

use std::rc::Rc;
use std::sync::LazyLock;

use weft::{
    Act, Adjust, Align, Cap, Color, Cursor, Cx, DragEvent, DragPhase, El, Join, Justify, Key,
    KeyEvent, Path, Point, Rect, Role, Shader, col, el, path, shader, text, wrap_row,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::look::{Handler, slip_spring};

static PREVIEW: LazyLock<Shader> = LazyLock::new(|| {
    Shader::picture(include_str!("curve.wgsl")).expect("the easing shader compiles")
});

/// The side of the plot and the room round it, px.
const SIDE: f32 = 232.0;
const PAD: f32 = 16.0;
/// The lowest and highest a handle goes.
const LOW: f32 = -0.35;
const HIGH: f32 = 1.35;

/// Cubic-Bézier easing parameters `(x1, y1, x2, y2)` from `(0, 0)` to `(1, 1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    /// First control point X (`0.0..=1.0`).
    pub x1: f32,
    /// First control point Y (may overshoot outside `0.0..=1.0`).
    pub y1: f32,
    /// Second control point X (`0.0..=1.0`).
    pub x2: f32,
    /// Second control point Y (may overshoot outside `0.0..=1.0`).
    pub y2: f32,
}

impl CubicBezier {
    /// Creates a cubic-Bézier curve with clamped X handles.
    pub fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> CubicBezier {
        CubicBezier {
            x1: x1.clamp(0.0, 1.0),
            y1: y1.clamp(-0.35, 1.35),
            x2: x2.clamp(0.0, 1.0),
            y2: y2.clamp(-0.35, 1.35),
        }
    }

    /// Standard CSS `ease` (`0.25, 0.1, 0.25, 1.0`).
    pub const EASE: CubicBezier = CubicBezier {
        x1: 0.25,
        y1: 0.10,
        x2: 0.25,
        y2: 1.00,
    };

    /// Snappy `ease-out` (`0.16, 1.0, 0.3, 1.0`).
    pub const EASE_OUT: CubicBezier = CubicBezier {
        x1: 0.16,
        y1: 1.00,
        x2: 0.30,
        y2: 1.00,
    };

    /// Lively spring overshoot (`0.34, 1.30, 0.64, 1.0`).
    pub const SPRING: CubicBezier = CubicBezier {
        x1: 0.34,
        y1: 1.30,
        x2: 0.64,
        y2: 1.00,
    };

    /// Linear (`0.0, 0.0, 1.0, 1.0`).
    pub const LINEAR: CubicBezier = CubicBezier {
        x1: 0.0,
        y1: 0.0,
        x2: 1.0,
        y2: 1.0,
    };

    /// Evaluates the parametric point `(x(t), y(t))` at `t` in `0.0..=1.0`.
    pub fn sample(self, t: f32) -> (f32, f32) {
        let t = t.clamp(0.0, 1.0);
        let u = 1.0 - t;
        let tt = t * t;
        let uu = u * u;
        let x = 3.0 * uu * t * self.x1 + 3.0 * u * tt * self.x2 + tt * t;
        let y = 3.0 * uu * t * self.y1 + 3.0 * u * tt * self.y2 + tt * t;
        (x, y)
    }

    /// Formats as CSS `cubic-bezier(x1, y1, x2, y2)`.
    pub fn to_css(self) -> String {
        format!(
            "cubic-bezier({:.2}, {:.2}, {:.2}, {:.2})",
            self.x1, self.y1, self.x2, self.y2
        )
    }
}

/// The words of a [`CurveEditor`].
#[derive(Clone, Debug)]
pub struct CurveLabels {
    /// The name of the whole editor.
    pub name: String,
    /// The handle near the start.
    pub first: String,
    /// The handle near the end.
    pub second: String,
    /// The moving preview.
    pub preview: String,
}

/// What happens to a [`CurveModel`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurveEvent {
    /// The pointer took hold of handle 0 or 1.
    Begin(usize),
    /// The curve is now this, under the finger.
    Drag(CubicBezier),
    /// The button went up.
    End,
    /// A key, a tool or a preset set the curve.
    Set(CubicBezier),
    /// Escape while held: back to where it was.
    Cancel,
}

/// What a [`CurveEditor`] needs the app to keep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveModel {
    curve: CubicBezier,
    origin: Option<(usize, CubicBezier)>,
}

impl CurveModel {
    /// An editor of `curve`.
    pub fn new(curve: CubicBezier) -> CurveModel {
        CurveModel {
            curve,
            origin: None,
        }
    }

    /// The curve.
    pub fn curve(&self) -> CubicBezier {
        self.curve
    }

    /// Does what the editor says.
    pub fn apply(&mut self, ev: CurveEvent) {
        match ev {
            CurveEvent::Begin(i) => self.origin = Some((i, self.curve)),
            CurveEvent::Drag(v) => {
                if self.origin.is_some() {
                    self.curve = v;
                }
            }
            CurveEvent::End => self.origin = None,
            CurveEvent::Set(v) => self.curve = v,
            CurveEvent::Cancel => {
                if let Some((_, was)) = self.origin.take() {
                    self.curve = was;
                }
            }
        }
    }
}

/// An easing curve set by two handles, over a preview that moves by it.
pub struct CurveEditor<S> {
    key: Key,
    labels: CurveLabels,
    curve: CubicBezier,
    held: Option<usize>,
    presets: Vec<(String, CubicBezier)>,
    disabled: bool,
    on_event: Option<Handler<S, CurveEvent>>,
}

fn finite(v: f32, or: f32) -> f32 {
    if v.is_finite() { v } else { or }
}

/// The curve with handle `i` moved to `(x, y)`.
fn moved(curve: CubicBezier, i: usize, x: f32, y: f32) -> CubicBezier {
    if i == 0 {
        CubicBezier::new(x, y, curve.x2, curve.y2)
    } else {
        CubicBezier::new(curve.x1, curve.y1, x, y)
    }
}

fn px(x: f32, y: f32) -> Point {
    Point::new(
        PAD + x * (SIDE - 2.0 * PAD),
        PAD + (HIGH - y) / (HIGH - LOW) * (SIDE - 2.0 * PAD),
    )
}

impl<S: 'static> CurveEditor<S> {
    /// An editor of `curve`.
    pub fn new(key: impl Into<Key>, labels: CurveLabels, curve: CubicBezier) -> CurveEditor<S> {
        CurveEditor {
            key: key.into(),
            labels,
            curve,
            held: None,
            presets: Vec::new(),
            disabled: false,
            on_event: None,
        }
    }

    /// Curves offered by name under the plot.
    pub fn presets(
        mut self,
        presets: impl IntoIterator<Item = (impl Into<String>, CubicBezier)>,
    ) -> Self {
        self.presets = presets
            .into_iter()
            .map(|(name, curve)| (name.into(), curve))
            .collect();
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, CurveEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &CurveModel, get: fn(&mut S) -> &mut CurveModel) -> Self {
        self.curve = model.curve;
        self.held = model.origin.map(|o| o.0);
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let cur = CubicBezier::new(
            finite(self.curve.x1, 0.0),
            finite(self.curve.y1, 0.0),
            finite(self.curve.x2, 1.0),
            finite(self.curve.y2, 1.0),
        );
        let view = Rect::new(0.0, 0.0, SIDE, SIDE);
        let (p0, p3) = (px(0.0, 0.0), px(1.0, 1.0));
        let (p1, p2) = (px(cur.x1, cur.y1), px(cur.x2, cur.y2));
        let layer = |line: Path, ink: Color, width: f32| {
            path(line)
                .view_box(view)
                .path_stroke(ink, width)
                .stroke_cap(Cap::Round)
                .stroke_join(Join::Round)
                .size(SIDE, SIDE)
                .absolute()
                .left(0.0)
                .top(0.0)
                .a11y_hidden(true)
        };
        // The frame of the unit square, where the curve starts and ends.
        let mut frame = Path::new();
        for y in [0.0, 1.0] {
            frame.move_to(px(0.0, y)).line_to(px(1.0, y));
        }
        let mut straight = Path::new();
        straight.move_to(p0).line_to(p3);
        let mut stems = Path::new();
        stems.move_to(p0).line_to(p1).move_to(p3).line_to(p2);
        let mut curve = Path::new();
        curve.move_to(p0).cubic_to(p1, p2, p3);

        let mut plot = el()
            .size(SIDE, SIDE)
            .shrink(0.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            // Time runs left to right on a plot in every language.
            .dir(weft::Direction::Ltr)
            .child(layer(frame, c.line, 1.0))
            .child(layer(straight, c.line_strong, 1.0).stroke_dash([3.0, 4.0]))
            .child(layer(stems, c.text_muted, 1.5))
            .child(layer(curve, c.accent, 2.5));
        for p in [p0, p3] {
            plot = plot.child(
                el().absolute()
                    .left(p.x - 3.0)
                    .top(p.y - 3.0)
                    .size(6.0, 6.0)
                    .radius(3.0)
                    .fill(c.text_muted),
            );
        }
        let names = [&self.labels.first, &self.labels.second];
        let keys = [
            Key::from(format!("{}:first", self.key)),
            Key::from(format!("{}:second", self.key)),
        ];
        let handles = [(p1, cur.x1, cur.y1), (p2, cur.x2, cur.y2)];
        for (i, (p, x, y)) in handles.into_iter().enumerate() {
            let mut dot = el()
                .key(keys[i].clone())
                .role(Role::Slider)
                .label(names[i].clone())
                .range(f64::from(x), 0.0, 1.0, 0.05)
                .value_text(format!("{x:.2}, {y:.2}"))
                .absolute()
                .left(p.x - 12.0)
                .top(p.y - 12.0)
                .size(24.0, 24.0)
                .radius(12.0)
                .center()
                .child(
                    el().size(14.0, 14.0)
                        .radius(7.0)
                        .fill(c.raised)
                        .border(2.5, c.accent),
                );
            if self.held.is_none() {
                dot = dot.animate(slip_spring());
            }
            if self.disabled {
                dot = dot.disabled(true);
            } else {
                dot = dot
                    .focusable()
                    .focus_ring(c.focus_ring)
                    .cursor(Cursor::Grab);
                if let Some(h) = &self.on_event {
                    let (keys_h, tool_h) = (Rc::clone(h), Rc::clone(h));
                    let held = self.held.is_some();
                    dot = dot
                        .on_key_with(move |s, a, ev: &KeyEvent| {
                            let m = ev.mods;
                            if m.cmd || m.ctrl || m.alt {
                                return false;
                            }
                            let step = if m.shift { 0.01 } else { 0.05 };
                            let (x, y) = match ev.key.as_str() {
                                "Escape" if held => {
                                    keys_h(s, a, CurveEvent::Cancel);
                                    return true;
                                }
                                "ArrowLeft" => (x - step, y),
                                "ArrowRight" => (x + step, y),
                                "ArrowUp" => (x, y + step),
                                "ArrowDown" => (x, y - step),
                                "Home" => (0.0, 0.0),
                                "End" => (1.0, 1.0),
                                _ => return false,
                            };
                            keys_h(s, a, CurveEvent::Set(moved(cur, i, x, y)));
                            true
                        })
                        .on_adjust_with(move |s, a, adj| {
                            let to = match adj {
                                Adjust::Increment => x + 0.05,
                                Adjust::Decrement => x - 0.05,
                                Adjust::Set(v) if v.is_finite() => v as f32,
                                Adjust::Set(_) => return,
                            };
                            tool_h(s, a, CurveEvent::Set(moved(cur, i, to, y)));
                        });
                }
            }
            plot = plot.child(dot);
        }
        if self.disabled {
            plot = plot.cursor(Cursor::NotAllowed);
        } else if let Some(h) = self.on_event.clone() {
            let held = self.held;
            let keys = keys.clone();
            plot = plot.on_drag_with(move |s, a, ev: DragEvent| {
                let room = SIDE - 2.0 * PAD;
                let x = (ev.at.x - PAD) / room;
                let y = HIGH - (ev.at.y - PAD) / room * (HIGH - LOW);
                // The press takes the nearer handle and keeps it.
                let i = held.unwrap_or_else(|| {
                    let far = |p: Point| (ev.at.x - p.x).hypot(ev.at.y - p.y);
                    usize::from(far(p2) < far(p1))
                });
                match ev.phase {
                    DragPhase::Start => {
                        a.focus(keys[i].clone());
                        h(s, a, CurveEvent::Begin(i));
                        h(s, a, CurveEvent::Drag(moved(cur, i, x, y)));
                    }
                    DragPhase::Move => h(s, a, CurveEvent::Drag(moved(cur, i, x, y))),
                    DragPhase::End => h(s, a, CurveEvent::End),
                }
            });
        }

        let ink = c.accent;
        let trail = c.text_faint;
        let preview = shader(&PREVIEW)
            .key(format!("{}:preview", self.key))
            .label(self.labels.preview.clone())
            .shader_values([
                cur.x1, cur.y1, cur.x2, cur.y2, ink.r, ink.g, ink.b, ink.a, trail.r, trail.g,
                trail.b, trail.a,
            ])
            .shader_plays(true)
            .size(SIDE, 28.0)
            .shrink(0.0);
        let numbers = text(format!(
            "{:.2}, {:.2}, {:.2}, {:.2}",
            cur.x1, cur.y1, cur.x2, cur.y2
        ))
        .key(format!("{}:numbers", self.key))
        .tabular_nums()
        .font_size(t.text.sm.size)
        .color(c.text_muted);

        let mut out = col()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.labels.name)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(plot)
            .child(preview)
            .child(numbers);
        if !self.presets.is_empty() {
            let chips = self.presets.into_iter().enumerate().map(|(i, (name, to))| {
                let mut chip = Button::new(format!("{}:preset{i}", self.key), name)
                    .size(ButtonSize::Compact)
                    .variant(if to == cur {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .disabled(self.disabled);
                if let Some(h) = self.on_event.clone() {
                    chip = chip.on_press(move |s, a| h(s, a, CurveEvent::Set(to)));
                }
                chip.build(cx)
            });
            out = out.child(
                wrap_row()
                    .max_w(SIDE + 80.0)
                    .justify(Justify::Center)
                    .gap(t.spacing.s1)
                    .children(chips),
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_bezier_samples_endpoints_and_midpoint() {
        let lin = CubicBezier::LINEAR;
        assert_eq!(lin.sample(0.0), (0.0, 0.0));
        assert_eq!(lin.sample(1.0), (1.0, 1.0));
        let (mx, my) = lin.sample(0.5);
        assert!((mx - 0.5).abs() < 1e-5 && (my - 0.5).abs() < 1e-5);
        assert!(CubicBezier::SPRING.sample(0.5).1 > 0.5);
    }
}
