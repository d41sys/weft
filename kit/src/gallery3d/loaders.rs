//! [`BounceLoader`], [`Cradle`] and [`Orbits`]: things that move for as long as they are there,
//! on the renderer's clock. Under reduced motion they stand still.

use std::sync::OnceLock;

use weft::motion::Motion;
use weft::{Cx, El, Key, Repeat, Role, Shader, Transition, el, shader};

fn toys() -> &'static Shader {
    static SHADER: OnceLock<Shader> = OnceLock::new();
    SHADER.get_or_init(|| Shader::picture(include_str!("toys.wgsl")).expect("the kit's own shader"))
}

fn toy<S>(cx: &Cx, key: Key, label: String, which: f32, count: usize, w: f32, h: f32) -> El<S> {
    let c = &cx.theme().colors;
    let (color, line) = (c.accent, c.line_strong);
    shader(toys())
        .key(key)
        .role(Role::ProgressBar)
        .label(label)
        .busy(true)
        .shader_values([
            which,
            count as f32,
            color.r,
            color.g,
            color.b,
            line.r,
            line.g,
            line.b,
        ])
        .shader_plays(!cx.reduced_motion())
        .size(w, h)
        .shrink(0.0)
}

fn sized(width: f32, height: f32, or: (f32, f32)) -> (f32, f32) {
    let one = |v: f32, or: f32| {
        if v.is_finite() {
            v.clamp(16.0, 2000.0)
        } else {
            or
        }
    };
    (one(width, or.0), one(height, or.1))
}

/// Balls that bounce and squash, each a beat after the one before: a busy state with some
/// weight to it.
pub struct BounceLoader {
    key: Key,
    label: String,
    balls: usize,
    size: (f32, f32),
}

impl BounceLoader {
    /// A loader named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> BounceLoader {
        BounceLoader {
            key: key.into(),
            label: label.into(),
            balls: 3,
            size: (96.0, 56.0),
        }
    }

    /// How many balls, 1 to 8 (3 unless set).
    pub fn balls(mut self, balls: usize) -> Self {
        self.balls = balls.clamp(1, 8);
        self
    }

    /// Its size in px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = sized(width, height, self.size);
        self
    }

    /// Builds the loader.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let (w, h) = self.size;
        toy(cx, self.key, self.label, 0.0, self.balls, w, h)
    }
}

/// Balls on strings in a row: the one at an end swings out, knocks, and the one at the other end
/// goes.
pub struct Cradle {
    key: Key,
    label: String,
    balls: usize,
    size: (f32, f32),
}

impl Cradle {
    /// A cradle named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Cradle {
        Cradle {
            key: key.into(),
            label: label.into(),
            balls: 5,
            size: (180.0, 112.0),
        }
    }

    /// How many balls, 2 to 9 (5 unless set).
    pub fn balls(mut self, balls: usize) -> Self {
        self.balls = balls.clamp(2, 9);
        self
    }

    /// Its size in px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = sized(width, height, self.size);
        self
    }

    /// Builds the cradle.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let (w, h) = self.size;
        toy(cx, self.key, self.label, 1.0, self.balls, w, h)
    }
}

/// Icons on circles that turn round a middle, staying upright: what something connects to, what
/// surrounds it.
pub struct Orbits<S> {
    key: Key,
    label: String,
    middle: El<S>,
    rings: Vec<Vec<(String, El<S>)>>,
    size: f32,
    item: f32,
    seconds: f32,
    still: bool,
}

impl<S: 'static> Orbits<S> {
    /// Orbits named `label` round `middle`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, middle: El<S>) -> Orbits<S> {
        Orbits {
            key: key.into(),
            label: label.into(),
            middle,
            rings: Vec::new(),
            size: 320.0,
            item: 40.0,
            seconds: 36.0,
            still: false,
        }
    }

    /// The next circle out, with `items` (each a name and what is drawn) spread over it.
    pub fn ring(mut self, items: Vec<(String, El<S>)>) -> Self {
        self.rings.push(items);
        self
    }

    /// The width and height of the whole in px.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.clamp(96.0, 2000.0);
        }
        self
    }

    /// The width and height of each item's disc.
    pub fn item_size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.item = px.clamp(24.0, 200.0);
        }
        self
    }

    /// Seconds the inner circle takes to go round; the outer ones take longer.
    pub fn period(mut self, seconds: f32) -> Self {
        if seconds.is_finite() {
            self.seconds = seconds.max(1.0);
        }
        self
    }

    /// Holds them still.
    pub fn still(mut self, on: bool) -> Self {
        self.still = on;
        self
    }

    /// Builds the orbits.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let (size, item) = (self.size, self.item);
        let moving = !self.still && !cx.reduced_motion();
        let rings = self.rings.len().max(1) as f32;
        let mid = size * 0.5;
        let outer = (size - item) * 0.5;
        let mut view = el()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .size(size, size)
            .shrink(0.0);
        for (r, items) in self.rings.into_iter().enumerate() {
            // The innermost leaves room for the middle.
            let radius = outer * (0.55 + 0.45 * (r as f32 + 1.0) / rings.max(1.0))
                - if rings > 1.0 { 0.0 } else { outer * 0.15 };
            view = view.child(
                el().absolute()
                    .left(mid - radius)
                    .top(mid - radius)
                    .size(radius * 2.0, radius * 2.0)
                    .radius(radius)
                    .border(1.0, c.line),
            );
            let way = if r % 2 == 0 { 1.0 } else { -1.0 };
            let turn = |degrees: f32| {
                let seconds = self.seconds * (1.0 + r as f32 * 0.5);
                Transition::new(Motion::linear(seconds).repeat(Repeat::Forever, false))
                    .turn(degrees)
            };
            let n = items.len();
            let mut layer = el()
                .key(format!("{k}:ring:{r}:{}", u8::from(moving)))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(size, size);
            for (i, (name, content)) in items.into_iter().enumerate() {
                let a = (i as f32 / n as f32 + r as f32 * 0.13) * std::f32::consts::TAU;
                let mut disc = el()
                    .size(item, item)
                    .center()
                    .radius(item * 0.5)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .child(content);
                if moving {
                    // Turned back by as much as its circle turns, it stays upright.
                    disc = disc.enter(turn(360.0 * way));
                }
                layer = layer.child(
                    el().key(format!("{k}:item:{r}:{i}"))
                        .role(Role::Image)
                        .label(name)
                        .absolute()
                        .left(mid + radius * a.sin() - item * 0.5)
                        .top(mid - radius * a.cos() - item * 0.5)
                        .child(disc.a11y_hidden(true)),
                );
            }
            if moving {
                layer = layer.enter(turn(-360.0 * way));
            }
            view = view.child(layer);
        }
        view.child(
            el().absolute()
                .left(0.0)
                .top(0.0)
                .size(size, size)
                .center()
                .ignore_pointer()
                .child(self.middle),
        )
    }
}
