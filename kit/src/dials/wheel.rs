//! A colour chosen on a ring of hues with a triangle or a disc of its tints and shades.

use std::rc::Rc;
use std::sync::LazyLock;

use weft::{
    Act, Adjust, Align, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Role, Shader, col, el,
    shader, text,
};

use super::fit;
use super::swatches::hex_of;
use crate::color_picker::Hsv;
use crate::look::{Handler, scaled};

static WHEEL: LazyLock<Shader> = LazyLock::new(|| {
    Shader::picture(include_str!("wheel.wgsl")).expect("the wheel shader compiles")
});

/// What the inside of the ring is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadeShape {
    /// A triangle with the hue, white and black at its corners; it turns with the hue.
    #[default]
    Triangle,
    /// A disc: more colour toward the end side, more light toward the top.
    Disc,
}

/// The corner of the triangle at `deg` degrees clockwise from the top.
fn corner(deg: f32) -> (f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (s, -c)
}

fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Where saturation `s` and value `v` of `hue` sit in the shape, in units of its radius from
/// the middle, y down.
pub fn shade_point(shape: ShadeShape, hue: f32, s: f32, v: f32) -> (f32, f32) {
    let (s, v) = (unit(s), unit(v));
    let hue = if hue.is_finite() { hue } else { 0.0 };
    match shape {
        ShadeShape::Triangle => {
            let (a, b, c) = (corner(hue), corner(hue + 240.0), corner(hue + 120.0));
            let (wa, wb, wc) = (s * v, v * (1.0 - s), 1.0 - v);
            (
                wa * a.0 + wb * b.0 + wc * c.0,
                wa * a.1 + wb * b.1 + wc * c.1,
            )
        }
        ShadeShape::Disc => {
            let (u, w) = (2.0 * s - 1.0, 2.0 * v - 1.0);
            (
                u * (1.0 - w * w / 2.0).sqrt(),
                -w * (1.0 - u * u / 2.0).sqrt(),
            )
        }
    }
}

/// The point of the segment `a`–`b` nearest `p`, and how far it is.
fn nearest(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> ((f32, f32), f32) {
    let d = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0.0, 1.0);
    let q = (a.0 + d.0 * t, a.1 + d.1 * t);
    (q, (p.0 - q.0).hypot(p.1 - q.1))
}

/// The saturation and value at `(x, y)` of the shape ([`shade_point`] undone). A point outside
/// it is taken as the nearest one in it.
pub fn shade_at(shape: ShadeShape, hue: f32, x: f32, y: f32) -> (f32, f32) {
    let (mut x, mut y) = if x.is_finite() && y.is_finite() {
        (x, y)
    } else {
        (0.0, 0.0)
    };
    match shape {
        ShadeShape::Triangle => {
            let hue = if hue.is_finite() { hue } else { 0.0 };
            let (a, b, c) = (corner(hue), corner(hue + 240.0), corner(hue + 120.0));
            let cross = |p: (f32, f32), q: (f32, f32)| p.0 * q.1 - p.1 * q.0;
            let sub = |p: (f32, f32), q: (f32, f32)| (p.0 - q.0, p.1 - q.1);
            let whole = cross(sub(b, a), sub(c, a));
            let weights = |p: (f32, f32)| {
                let wa = cross(sub(b, p), sub(c, p)) / whole;
                let wb = cross(sub(c, p), sub(a, p)) / whole;
                (wa, wb, 1.0 - wa - wb)
            };
            let (mut wa, mut wb, wc) = weights((x, y));
            if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                let (q, _) = [(a, b), (b, c), (c, a)]
                    .into_iter()
                    .map(|(from, to)| nearest((x, y), from, to))
                    .min_by(|l, r| l.1.total_cmp(&r.1))
                    .unwrap_or(((x, y), 0.0));
                (wa, wb, _) = weights(q);
            }
            let v = unit(wa + wb);
            let s = if v > 1e-4 { unit(wa / v) } else { 0.0 };
            (s, v)
        }
        ShadeShape::Disc => {
            let far = x.hypot(y);
            if far > 1.0 {
                (x, y) = (x / far, y / far);
            }
            let y = -y;
            let k = 2.0 * std::f32::consts::SQRT_2;
            let root = |v: f32| v.max(0.0).sqrt();
            let (p, q) = (2.0 + x * x - y * y, 2.0 - x * x + y * y);
            let u = 0.5 * (root(p + k * x) - root(p - k * x));
            let w = 0.5 * (root(q + k * y) - root(q - k * y));
            (unit((u + 1.0) / 2.0), unit((w + 1.0) / 2.0))
        }
    }
}

/// What a [`ShadeWheel`] needs the app to keep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadeModel {
    value: Hsv,
    /// Whether the drag holds the ring, and the colour when it began.
    held: Option<(bool, Hsv)>,
}

impl ShadeModel {
    /// A wheel at `value`.
    pub fn new(value: Hsv) -> ShadeModel {
        ShadeModel { value, held: None }
    }

    /// The colour.
    pub fn value(&self) -> Hsv {
        self.value
    }

    /// Sets the colour.
    pub fn set(&mut self, value: Hsv) {
        self.value = value;
    }
}

type Bind<S> = (ShadeModel, fn(&mut S) -> &mut ShadeModel);

/// A ring of hues round a triangle or a disc of the hue's tints and shades.
pub struct ShadeWheel<S> {
    key: Key,
    names: [String; 2],
    shape: ShadeShape,
    size: f32,
    value: Hsv,
    disabled: bool,
    bind: Option<Bind<S>>,
    on_change: Option<Handler<S, Hsv>>,
}

/// Escape while the pointer holds the wheel: the colour goes back to what it was.
fn cancel<S>(
    s: &mut S,
    a: &mut Act,
    key: &str,
    emit: &Handler<S, Hsv>,
    get: Option<fn(&mut S) -> &mut ShadeModel>,
    held: Option<(bool, Hsv)>,
) -> bool {
    let (Some(get), Some((_, was)), "Escape") = (get, held, key) else {
        return false;
    };
    get(s).held = None;
    emit(s, a, was);
    true
}

/// The width of the ring, px.
const RING: f32 = 18.0;

impl<S: 'static> ShadeWheel<S> {
    /// A wheel whose two handles are named `hue` and `tone`.
    pub fn new(
        key: impl Into<Key>,
        hue: impl Into<String>,
        tone: impl Into<String>,
    ) -> ShadeWheel<S> {
        ShadeWheel {
            key: key.into(),
            names: [hue.into(), tone.into()],
            shape: ShadeShape::Triangle,
            size: 216.0,
            value: Hsv::new(0.0, 1.0, 1.0, 1.0),
            disabled: false,
            bind: None,
            on_change: None,
        }
    }

    /// A triangle or a disc.
    pub fn shape(mut self, shape: ShadeShape) -> Self {
        self.shape = shape;
        self
    }

    /// The width in px (216).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Told each new colour.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Hsv) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &ShadeModel, get: fn(&mut S) -> &mut ShadeModel) -> Self {
        self.value = model.value;
        self.bind = Some((*model, get));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = fit(cx, scaled(t, self.size.clamp(140.0, 480.0)));
        let mid = size / 2.0;
        let outer = mid - 1.0;
        let inner = outer - RING - 6.0;
        let v = self.value;
        let hue = if v.h.is_finite() {
            v.h.rem_euclid(360.0)
        } else {
            0.0
        };
        let now = Hsv::new(hue, unit(v.s), unit(v.v), 1.0);
        let color = now.to_color();
        let shape = self.shape;
        let (tx, ty) = shade_point(shape, hue, now.s, now.v);
        let (hx, hy) = corner(hue);
        let along = outer - RING / 2.0;
        let keys = [
            Key::from(format!("{}:hue", self.key)),
            Key::from(format!("{}:tone", self.key)),
        ];
        let model = self.bind.map(|b| b.0);
        let held = model.and_then(|m| m.held);

        // Every change goes to the model and to the app.
        let get = self.bind.map(|b| b.1);
        let change = self.on_change;
        let emit: Option<Handler<S, Hsv>> = (get.is_some() || change.is_some()).then(|| {
            let h: Handler<S, Hsv> = Rc::new(move |s: &mut S, a: &mut Act, to: Hsv| {
                if let Some(get) = get {
                    get(s).value = to;
                }
                if let Some(f) = &change {
                    f(s, a, to);
                }
            });
            h
        });

        let marker = |i: usize, x: f32, y: f32, fill| {
            el().key(keys[i].clone())
                .absolute()
                .left(mid + x - 12.0)
                .top(mid + y - 12.0)
                .size(24.0, 24.0)
                .radius(12.0)
                .center()
                .child(
                    el().size(18.0, 18.0)
                        .radius(9.0)
                        .center()
                        .fill(weft::Color::BLACK.with_alpha(0.35))
                        .child(
                            el().size(16.0, 16.0)
                                .radius(8.0)
                                .fill(fill)
                                .border(2.5, weft::Color::WHITE),
                        ),
                )
        };
        let node = |el: El<S>, i: usize, value: f64, max: f64, words: String| {
            let out = el
                .role(Role::Slider)
                .label(self.names[i].clone())
                .range(value, 0.0, max, 1.0)
                .value_text(words);
            if self.disabled {
                out.disabled(true)
            } else {
                out.focusable()
                    .focus_ring(c.focus_ring)
                    .cursor(Cursor::Grab)
            }
        };
        let pure = Hsv::new(hue, 1.0, 1.0, 1.0).to_color();
        let mut hue_mark = node(
            marker(0, hx * along, hy * along, pure),
            0,
            f64::from(hue.round()),
            360.0,
            format!("{:.0}°", hue.round().rem_euclid(360.0)),
        );
        let mut tone_mark = node(
            marker(1, tx * inner, ty * inner, color),
            1,
            f64::from((now.s * 100.0).round()),
            100.0,
            format!("{:.0}%, {:.0}%", now.s * 100.0, now.v * 100.0),
        );
        if let (Some(h), false) = (&emit, self.disabled) {
            let turn = move |by: f32| Hsv::new(hue.round() + by, now.s, now.v, 1.0);
            let (keys_h, tool_h) = (Rc::clone(h), Rc::clone(h));
            hue_mark = hue_mark
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    if cancel(s, a, ev.key.as_str(), &keys_h, get, held) {
                        return true;
                    }
                    let to = match ev.key.as_str() {
                        "ArrowRight" | "ArrowUp" => turn(1.0),
                        "ArrowLeft" | "ArrowDown" => turn(-1.0),
                        "PageUp" => turn(30.0),
                        "PageDown" => turn(-30.0),
                        "Home" => turn(-hue.round()),
                        _ => return false,
                    };
                    keys_h(s, a, to);
                    true
                })
                .on_adjust_with(move |s, a, adj| {
                    let to = match adj {
                        Adjust::Increment => turn(1.0),
                        Adjust::Decrement => turn(-1.0),
                        Adjust::Set(v) if v.is_finite() => Hsv::new(v as f32, now.s, now.v, 1.0),
                        Adjust::Set(_) => return,
                    };
                    tool_h(s, a, to);
                });
            let tone = move |ds: f32, dv: f32| Hsv::new(hue, now.s + ds, now.v + dv, 1.0);
            let (keys_h, tool_h) = (Rc::clone(h), Rc::clone(h));
            tone_mark = tone_mark
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    if cancel(s, a, ev.key.as_str(), &keys_h, get, held) {
                        return true;
                    }
                    let to = match ev.key.as_str() {
                        "ArrowRight" => tone(0.02, 0.0),
                        "ArrowLeft" => tone(-0.02, 0.0),
                        "ArrowUp" => tone(0.0, 0.02),
                        "ArrowDown" => tone(0.0, -0.02),
                        "Home" => tone(-1.0, 1.0),
                        "End" => tone(1.0, 1.0),
                        _ => return false,
                    };
                    keys_h(s, a, to);
                    true
                })
                .on_adjust_with(move |s, a, adj| {
                    let to = match adj {
                        Adjust::Increment => tone(0.02, 0.0),
                        Adjust::Decrement => tone(-0.02, 0.0),
                        Adjust::Set(v) if v.is_finite() => {
                            Hsv::new(hue, v as f32 / 100.0, now.v, 1.0)
                        }
                        Adjust::Set(_) => return,
                    };
                    tool_h(s, a, to);
                });
        }

        let mut face = el()
            .size(size, size)
            .shrink(0.0)
            // Hue and tone have the same places in every language.
            .dir(weft::Direction::Ltr)
            .child(
                shader(&WHEEL)
                    .shader_values([
                        hue,
                        f32::from(u8::from(shape == ShadeShape::Disc)),
                        outer,
                        RING,
                        inner,
                    ])
                    .size(size, size)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .a11y_hidden(true),
            )
            .child(hue_mark)
            .child(tone_mark);
        if self.disabled {
            face = face.cursor(Cursor::NotAllowed);
        } else if let Some(h) = emit {
            let keys = keys.clone();
            face = face.on_drag_with(move |s, a, ev: DragEvent| {
                let (x, y) = (ev.at.x - mid, ev.at.y - mid);
                // The press says which part it holds, for as long as it lasts.
                let ring = held.map_or_else(
                    || (ev.at.x - ev.dx - mid).hypot(ev.at.y - ev.dy - mid) > inner + 3.0,
                    |held| held.0,
                );
                let to = if ring {
                    let turn = x.atan2(-y).to_degrees().rem_euclid(360.0);
                    Hsv::new(turn, now.s, now.v, 1.0)
                } else {
                    let (s2, v2) = shade_at(shape, hue, x / inner, y / inner);
                    Hsv::new(hue, s2, v2, 1.0)
                };
                match ev.phase {
                    DragPhase::Start => {
                        a.focus(keys[usize::from(!ring)].clone());
                        if let Some(get) = get {
                            get(s).held = Some((ring, now));
                        }
                        h(s, a, to);
                    }
                    DragPhase::Move => h(s, a, to),
                    DragPhase::End => {
                        if let Some(get) = get {
                            get(s).held = None;
                        }
                    }
                }
            });
        }
        col()
            .key(self.key.clone())
            .align(Align::Center)
            .gap(t.spacing.s2)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(face)
            .child(
                text(hex_of(color))
                    .key(format!("{}:hex", self.key))
                    .tabular_nums()
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_of_the_shape_reads_back_as_the_colour_put_there() {
        for shape in [ShadeShape::Triangle, ShadeShape::Disc] {
            for (s, v) in [(0.0, 1.0), (1.0, 1.0), (0.3, 0.6), (0.8, 0.2)] {
                let (x, y) = shade_point(shape, 77.0, s, v);
                let (s2, v2) = shade_at(shape, 77.0, x, y);
                assert!(
                    (s - s2).abs() < 0.01 && (v - v2).abs() < 0.01,
                    "{shape:?} {s} {v} {s2} {v2}"
                );
            }
        }
    }

    #[test]
    fn a_point_outside_is_taken_to_the_edge() {
        for shape in [ShadeShape::Triangle, ShadeShape::Disc] {
            let (s, v) = shade_at(shape, 0.0, 50.0, -50.0);
            assert!((0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&v));
        }
        let (s, v) = shade_at(ShadeShape::Triangle, f32::NAN, f32::NAN, 0.0);
        assert!(s.is_finite() && v.is_finite());
    }
}
