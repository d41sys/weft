//! [`Coin3d`] and [`Dice3d`]: the app decides the result, the coin or the dice tumble and land
//! on it. They are meshes that the GPU turns, so the view does not run while they do.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use weft::MeshView;

use weft::{
    Color, ColorExt, Cursor, Cx, El, GpuMesh, Key, Live, Role, Shader, Size, Vertex, col, el, mesh,
    row, text,
};

use crate::look::{Action, Press, Pressing, held, hover};

/// Seconds a die takes to come to rest, and a coin.
const DICE_SECONDS: f32 = 1.2;
const COIN_SECONDS: f32 = 1.1;

/// Whether a coin or dice are in the air. Keep one in the state: [`TossModel::toss`] throws.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TossModel {
    count: u64,
    tossing: bool,
}

impl TossModel {
    /// Throws: set the result first, then call this.
    pub fn toss(&mut self) {
        self.count = self.count.wrapping_add(1);
        self.tossing = true;
    }

    /// Whether it has not come to rest yet.
    pub fn is_tossing(&self) -> bool {
        self.tossing
    }

    /// How many times it has been thrown.
    pub fn count(&self) -> u64 {
        self.count
    }

    fn land(&mut self) {
        self.tossing = false;
    }
}

/// A turn as `[x, y, z, w]`.
type Turn = [f32; 4];

fn about(axis: [f32; 3], angle: f32) -> Turn {
    let (s, c) = (angle * 0.5).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

/// The turn that does `first` and then `then`.
fn chain(first: Turn, then: Turn) -> Turn {
    let [ax, ay, az, aw] = then;
    let [bx, by, bz, bw] = first;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The turn that brings the face with `value` pips toward the viewer. Opposite faces add to
/// seven: 1 is in front, 2 to the right and 3 on top of a die that has not been turned.
fn die_face(value: u8) -> Turn {
    let quarter = PI * 0.5;
    match value {
        2 => about([0.0, 1.0, 0.0], -quarter),
        3 => about([1.0, 0.0, 0.0], quarter),
        4 => about([1.0, 0.0, 0.0], -quarter),
        5 => about([0.0, 1.0, 0.0], quarter),
        6 => about([0.0, 1.0, 0.0], PI),
        _ => [0.0, 0.0, 0.0, 1.0],
    }
}

/// Where the pips of `value` sit on a face, across and up.
fn pips(value: u8) -> &'static [(i8, i8)] {
    match value {
        1 => &[(0, 0)],
        2 => &[(-1, 1), (1, -1)],
        3 => &[(-1, 1), (0, 0), (1, -1)],
        4 => &[(-1, 1), (1, 1), (-1, -1), (1, -1)],
        5 => &[(-1, 1), (1, 1), (0, 0), (-1, -1), (1, -1)],
        _ => &[(-1, 1), (1, 1), (-1, 0), (1, 0), (-1, -1), (1, -1)],
    }
}

const BODY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const MARK: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

#[derive(Default)]
struct Shape {
    vertices: Vec<Vertex>,
    triangles: Vec<[u32; 3]>,
}

impl Shape {
    fn vertex(&mut self, position: [f32; 3], normal: [f32; 3], color: [f32; 4]) -> u32 {
        self.vertices.push(Vertex {
            position,
            normal,
            color,
        });
        (self.vertices.len() - 1) as u32
    }

    /// A flat ring between radii `inner` and `outer` (a disc when `inner` is 0) on the plane
    /// spanned by `u` and `v` through `middle`, facing `u × v`; `points` radii alternate with
    /// `dip` times `outer`, which makes a star of it.
    #[allow(clippy::too_many_arguments)]
    fn ring(
        &mut self,
        middle: [f32; 3],
        u: [f32; 3],
        v: [f32; 3],
        inner: f32,
        outer: f32,
        points: u16,
        dip: f32,
        color: [f32; 4],
    ) {
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let steps = u32::from(points);
        let first = self.vertices.len() as u32;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * TAU + PI * 0.5;
            let reach = if i % 2 == 1 { dip } else { 1.0 };
            for r in [inner, outer * reach] {
                let (s, c) = a.sin_cos();
                let at = std::array::from_fn(|k| middle[k] + (u[k] * c + v[k] * s) * r);
                self.vertex(at, n, color);
            }
        }
        for i in 0..steps {
            let (a, b) = (first + i * 2, first + (i + 1) % steps * 2);
            self.triangles.push([a, a + 1, b + 1]);
            if inner > 0.0 {
                self.triangles.push([a, b + 1, b]);
            }
        }
    }

    fn mesh(self) -> Arc<GpuMesh> {
        Arc::new(GpuMesh::new(self.vertices, self.triangles))
    }
}

/// The six faces of a die: the way it faces, across it and up it, and its pips.
const FACES: [([f32; 3], [f32; 3], u8); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1),
    ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 2),
    ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], 3),
    ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4),
    ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 5),
    ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 6),
];

/// A cube of half side 1 with round edges and its pips.
fn die() -> Arc<GpuMesh> {
    static DIE: OnceLock<Arc<GpuMesh>> = OnceLock::new();
    Arc::clone(DIE.get_or_init(|| {
        const CUTS: u32 = 16;
        const ROUND: f32 = 0.24;
        let mut s = Shape::default();
        for (across, up, value) in FACES {
            let out: [f32; 3] = [
                across[1] * up[2] - across[2] * up[1],
                across[2] * up[0] - across[0] * up[2],
                across[0] * up[1] - across[1] * up[0],
            ];
            let first = s.vertices.len() as u32;
            for j in 0..=CUTS {
                for i in 0..=CUTS {
                    let (x, y) = (
                        i as f32 / CUTS as f32 * 2.0 - 1.0,
                        j as f32 / CUTS as f32 * 2.0 - 1.0,
                    );
                    let p: [f32; 3] = std::array::from_fn(|k| out[k] + across[k] * x + up[k] * y);
                    let core = p.map(|v| v.clamp(ROUND - 1.0, 1.0 - ROUND));
                    let d: [f32; 3] = std::array::from_fn(|k| p[k] - core[k]);
                    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
                    let normal = d.map(|v| v / len);
                    let at = std::array::from_fn(|k| core[k] + normal[k] * ROUND);
                    s.vertex(at, normal, BODY);
                }
            }
            for j in 0..CUTS {
                for i in 0..CUTS {
                    let a = first + j * (CUTS + 1) + i;
                    let (b, c) = (a + 1, a + CUTS + 1);
                    s.triangles.push([a, b, c + 1]);
                    s.triangles.push([a, c + 1, c]);
                }
            }
            for &(x, y) in pips(value) {
                let middle = std::array::from_fn(|k| {
                    out[k] * 1.004 + across[k] * f32::from(x) * 0.46 + up[k] * f32::from(y) * 0.46
                });
                s.ring(middle, across, up, 0.0, 0.17, 24, 1.0, MARK);
            }
        }
        s.mesh()
    }))
}

/// A coin of radius 1 facing the viewer: a star on the front, two rings on the back.
fn coin() -> Arc<GpuMesh> {
    static COIN: OnceLock<Arc<GpuMesh>> = OnceLock::new();
    Arc::clone(COIN.get_or_init(|| {
        const SIDES: u16 = 64;
        const HALF: f32 = 0.11;
        let mut s = Shape::default();
        let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let back = [-1.0, 0.0, 0.0];
        s.ring([0.0, 0.0, HALF], x, y, 0.0, 1.0, SIDES, 1.0, BODY);
        s.ring([0.0, 0.0, -HALF], back, y, 0.0, 1.0, SIDES, 1.0, BODY);
        let first = s.vertices.len() as u32;
        for i in 0..u32::from(SIDES) {
            let (sin, cos) = (i as f32 / f32::from(SIDES) * TAU).sin_cos();
            s.vertex([cos, sin, HALF], [cos, sin, 0.0], BODY);
            s.vertex([cos, sin, -HALF], [cos, sin, 0.0], BODY);
        }
        for i in 0..u32::from(SIDES) {
            let (a, b) = (first + i * 2, first + (i + 1) % u32::from(SIDES) * 2);
            s.triangles.push([a, a + 1, b + 1]);
            s.triangles.push([a, b + 1, b]);
        }
        let front = [0.0, 0.0, HALF + 0.004];
        let rear = [0.0, 0.0, -HALF - 0.004];
        s.ring(front, x, y, 0.78, 0.86, SIDES, 1.0, MARK);
        s.ring(rear, back, y, 0.78, 0.86, SIDES, 1.0, MARK);
        s.ring(front, x, y, 0.0, 0.52, 10, 0.45, MARK);
        s.ring(rear, back, y, 0.34, 0.48, SIDES, 1.0, MARK);
        s.ring(rear, back, y, 0.0, 0.14, SIDES, 1.0, MARK);
        s.mesh()
    }))
}

fn tumbler() -> &'static Shader {
    static SHADER: OnceLock<Shader> = OnceLock::new();
    SHADER.get_or_init(|| Shader::surface(include_str!("die.wgsl")).expect("the kit's own shader"))
}

/// How a mesh is thrown.
struct Flight {
    rest: Turn,
    axis: [f32; 3],
    spin: f32,
    seconds: f32,
    lift: f32,
    aside: f32,
    lands: f32,
    tilt: Turn,
}

/// The view straight on from 8 before the mesh, looking a little over it, in a box of `size`.
fn seen(size: Size) -> MeshView {
    const AWAY: f32 = 8.0;
    const OVER: f32 = 0.8;
    const NEAR: f32 = 0.1;
    let tall = 1.0 / (std::f32::consts::FRAC_PI_8).tan();
    let wide = tall * size.h / size.w.max(1.0);
    let light: [f32; 3] = [-0.45, 0.6, 0.65];
    let long = light.iter().map(|v| v * v).sum::<f32>().sqrt();
    MeshView {
        camera: [
            [wide, 0.0, 0.0, 0.0],
            [0.0, tall, 0.0, 0.0],
            [0.0, 0.0, -1.0, -1.0],
            [0.0, -tall * OVER, AWAY - NEAR, AWAY],
        ],
        eye: [0.0, OVER, AWAY],
        light: light.map(|v| v / long),
        ambient: 0.55,
    }
}

/// The mesh in its box, tumbling while `flying`. The box is half as tall again as it is wide,
/// which leaves room over it.
fn tumbling<S>(
    key: String,
    of: &Arc<GpuMesh>,
    flight: &Flight,
    flying: bool,
    width: f32,
    body: Color,
    mark: Color,
) -> El<S> {
    let size = Size::new(width, width * 1.5);
    let [a, b, c, d] = flight.rest;
    let [x, y, z] = flight.axis;
    let [e, f, g, h] = flight.tilt;
    mesh(of, seen(size))
        .key(key)
        .surface(tumbler())
        .shader_values([
            a,
            b,
            c,
            d,
            x,
            y,
            z,
            flight.spin,
            if flying { flight.seconds } else { 0.0 },
            flight.lift,
            flight.aside,
            flight.lands,
            e,
            f,
            g,
            h,
            body.r,
            body.g,
            body.b,
            mark.r,
            mark.g,
            mark.b,
        ])
        .shader_plays(flying)
        .size(size.w, size.h)
        .shrink(0.0)
        .a11y_hidden(true)
}

/// The words under a coin or dice, told when they change.
fn result_line<S>(cx: &Cx, key: String, words: String) -> El<S> {
    let t = cx.theme();
    text(words)
        .key(key)
        .role(Role::Status)
        .live(Live::Polite)
        .font_size(t.text.sm.size)
        .weight(t.text.weight.medium)
        .color(t.colors.text_strong)
}

/// The box a thrown thing sits in: a button while `on` is given.
#[allow(clippy::too_many_arguments)]
fn thrown<S: 'static>(
    cx: &Cx,
    key: Key,
    label: String,
    words: String,
    model: &TossModel,
    get: fn(&mut S) -> &mut TossModel,
    seconds: f32,
    on: Option<Action<S>>,
    drawn: El<S>,
) -> El<S> {
    let t = cx.theme();
    let k = key.as_str().to_owned();
    let mut view = col()
        .key(key)
        .role(Role::Group)
        .label(label)
        .value_text(words.clone())
        .align(weft::Align::Center)
        .gap(t.spacing.s1)
        .pad(t.spacing.s2)
        .shrink(0.0)
        .radius(t.radii.large)
        .child(drawn)
        .child(result_line(cx, format!("{k}:result"), words));
    if let Some(on) = on {
        view = view
            .role(Role::Button)
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .press(t, Press::Standard)
            .cursor(Cursor::Pointer)
            .on_press_with(move |s, a| on(s, a));
    }
    if model.tossing {
        let wait = if cx.reduced_motion() { 0.02 } else { seconds };
        view = view.child(
            el().key(format!("{k}:landing:{}", model.count))
                .absolute()
                .size(0.0, 0.0)
                .on_interval(wait, move |s| get(s).land()),
        );
    }
    view
}

/// A coin that is tossed and lands on the side the app decided.
pub struct Coin3d<S> {
    key: Key,
    label: String,
    heads: bool,
    sides: [String; 2],
    tossing: String,
    model: TossModel,
    get: fn(&mut S) -> &mut TossModel,
    size: f32,
    on_toss: Option<Action<S>>,
}

impl<S: 'static> Coin3d<S> {
    /// A coin named `label` showing `heads` or not, the two sides named `sides` (heads, tails)
    /// and `tossing` the words while it is in the air.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        heads: bool,
        sides: [String; 2],
        tossing: impl Into<String>,
        model: &TossModel,
        get: fn(&mut S) -> &mut TossModel,
    ) -> Coin3d<S> {
        Coin3d {
            key: key.into(),
            label: label.into(),
            heads,
            sides,
            tossing: tossing.into(),
            model: *model,
            get,
            size: 112.0,
            on_toss: None,
        }
    }

    /// The width of the coin's box in px.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.clamp(32.0, 600.0);
        }
        self
    }

    /// A press tosses it: `f` decides the result, sets it and calls [`TossModel::toss`].
    pub fn on_toss(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_toss = Some(Rc::new(f));
        self
    }

    /// Builds the coin.
    pub fn build(self, cx: &Cx) -> El<S> {
        let c = &cx.theme().colors;
        let flying = self.model.tossing && !cx.reduced_motion();
        let [heads, tails] = self.sides;
        let words = if self.model.tossing {
            self.tossing
        } else if self.heads {
            heads
        } else {
            tails
        };
        // It flips over its level axis, so the back is met upright.
        let flight = Flight {
            rest: if self.heads {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                about([1.0, 0.0, 0.0], PI)
            },
            axis: [1.0, 0.0, 0.0],
            spin: 5.0 * TAU
                + if self.model.count.is_multiple_of(2) {
                    0.0
                } else {
                    PI
                },
            seconds: COIN_SECONDS,
            lift: 1.5,
            aside: 0.0,
            lands: 1.0,
            tilt: chain(about([0.0, 1.0, 0.0], -0.28), about([1.0, 0.0, 0.0], 0.18)),
        };
        let drawn = tumbling(
            format!("{}:coin:{}", self.key.as_str(), self.model.count),
            &coin(),
            &flight,
            flying,
            self.size,
            c.warning.mix(Color::WHITE, 0.3),
            c.warning.mix(Color::BLACK, 0.35),
        );
        thrown(
            cx,
            self.key,
            self.label,
            words,
            &self.model,
            self.get,
            COIN_SECONDS,
            self.on_toss,
            drawn,
        )
    }
}

/// Dice that are rolled and land on the values the app decided.
pub struct Dice3d<S> {
    key: Key,
    label: String,
    values: Vec<u8>,
    rolling: String,
    model: TossModel,
    get: fn(&mut S) -> &mut TossModel,
    size: f32,
    on_roll: Option<Action<S>>,
}

impl<S: 'static> Dice3d<S> {
    /// Dice named `label` showing `values` (each 1 to 6; up to twelve dice), `rolling` the words
    /// while they are in the air.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        values: impl IntoIterator<Item = u8>,
        rolling: impl Into<String>,
        model: &TossModel,
        get: fn(&mut S) -> &mut TossModel,
    ) -> Dice3d<S> {
        Dice3d {
            key: key.into(),
            label: label.into(),
            values: values.into_iter().take(12).map(|v| v.clamp(1, 6)).collect(),
            rolling: rolling.into(),
            model: *model,
            get,
            size: 88.0,
            on_roll: None,
        }
    }

    /// The width of each die's box in px.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.clamp(32.0, 600.0);
        }
        self
    }

    /// A press rolls them: `f` decides the values, sets them and calls [`TossModel::toss`].
    pub fn on_roll(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_roll = Some(Rc::new(f));
        self
    }

    /// Builds the dice.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let flying = self.model.tossing && !cx.reduced_motion();
        let k = self.key.as_str().to_owned();
        let count = self.model.count;
        let words = if self.model.tossing {
            self.rolling
        } else {
            self.values
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(" · ")
        };
        // Pale dice with dark pips in either scheme.
        let (body, pip) = if t.scheme.is_dark() {
            (c.text_strong, c.page)
        } else {
            (c.raised, c.text_strong)
        };
        let tilt = chain(about([0.0, 1.0, 0.0], -0.42), about([1.0, 0.0, 0.0], 0.42));
        let dice = self.values.iter().enumerate().map(|(i, &value)| {
            // Each throw and each die tumbles its own way.
            let n = (count as f32) * 2.4 + (i as f32) * 1.7;
            let axis = [n.sin(), (n * 1.3).cos(), 0.6];
            let len = axis.iter().map(|v| v * v).sum::<f32>().sqrt();
            let flight = Flight {
                rest: die_face(value),
                axis: axis.map(|v| v / len),
                spin: 3.0 * TAU + 1.9 + (i % 3) as f32,
                seconds: DICE_SECONDS - (i % 3) as f32 * 0.08,
                lift: 1.3,
                aside: if i % 2 == 0 { -0.5 } else { 0.5 },
                lands: 3.0,
                tilt,
            };
            tumbling::<S>(
                format!("{k}:die:{i}:{count}"),
                &die(),
                &flight,
                flying,
                self.size,
                body,
                pip,
            )
        });
        let drawn = row().gap(t.spacing.s2).children(dice);
        thrown(
            cx,
            self.key,
            self.label,
            words,
            &self.model,
            self.get,
            DICE_SECONDS,
            self.on_roll,
            drawn,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned(q: Turn, v: [f32; 3]) -> [f32; 3] {
        let conj = [-q[0], -q[1], -q[2], q[3]];
        let out = chain(chain(conj, [v[0], v[1], v[2], 0.0]), q);
        [out[0], out[1], out[2]]
    }

    #[test]
    fn every_value_comes_to_the_front_with_its_own_pips() {
        for (across, up, value) in FACES {
            let out = [
                across[1] * up[2] - across[2] * up[1],
                across[2] * up[0] - across[0] * up[2],
                across[0] * up[1] - across[1] * up[0],
            ];
            let front = turned(die_face(value), out);
            assert!(front[2] > 0.99, "{value} faces {front:?}");
            assert_eq!(pips(value).len(), usize::from(value));
        }
    }

    #[test]
    fn every_triangle_of_the_meshes_is_kept() {
        assert!(die().triangle_count() > 6 * 16 * 16 * 2);
        assert!(coin().triangle_count() > 200);
    }
}
