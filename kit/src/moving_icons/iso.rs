//! [`IsoScene`]: things seen from above one corner, built from boxes, cylinders and flat
//! pieces of one colour in three shades.

use std::sync::{Arc, LazyLock};

use weft::motion::{Motion, Transition};
use weft::{Cap, Color, ColorExt, Cx, El, Join, Key, Path, Point, Rect, Role, el};

/// What an [`IsoScene`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsoKind {
    /// A cabinet of servers.
    ServerRack,
    /// An open laptop.
    Laptop,
    /// Cubes piled up.
    CubeStack,
    /// A store house with crates.
    Warehouse,
    /// A block of buildings.
    CityBlock,
    /// Columns that rise.
    ChartBars,
    /// Discs of a database.
    Database,
    /// Sheets one over another.
    Layers,
    /// A phone lying flat with its screen up.
    Phone,
    /// Machines joined by lines.
    Network,
}

impl IsoKind {
    /// Every scene, in the order above.
    pub const ALL: &'static [IsoKind] = &[
        IsoKind::ServerRack,
        IsoKind::Laptop,
        IsoKind::CubeStack,
        IsoKind::Warehouse,
        IsoKind::CityBlock,
        IsoKind::ChartBars,
        IsoKind::Database,
        IsoKind::Layers,
        IsoKind::Phone,
        IsoKind::Network,
    ];
}

/// Which strength of the scene's colour a piece is made of.
#[derive(Clone, Copy)]
enum Stuff {
    /// The colour itself: what matters in the scene.
    Full,
    /// Half way to the surface.
    Mid,
    /// Nearly the surface: bodies and floors.
    Pale,
    /// A light on a dark face, or a screen.
    Glow,
}

/// Which way a face looks, which says how light it is.
#[derive(Clone, Copy)]
enum Face {
    Top,
    Left,
    Right,
    /// The round side of a cylinder: from the left shade to the right one.
    Round,
}

struct Shape {
    path: Arc<Path>,
    stuff: Stuff,
    face: Face,
    /// Which floor of the float-in it belongs to.
    layer: u8,
    /// The width of a line on the grid; zero for a filled face.
    line: f32,
}

/// A drawing in the making.
#[derive(Default)]
struct Build {
    shapes: Vec<Shape>,
    bounds: Option<Rect>,
    layer: u8,
}

/// Where a point of the floor plan is on the page: `x` runs down to the right, `y` down to the
/// left, `z` up.
fn iso(x: f32, y: f32, z: f32) -> Point {
    Point::new((x - y) * 0.866, (x + y) * 0.5 - z)
}

impl Build {
    fn floor(&mut self, layer: u8) {
        self.layer = layer;
    }

    fn push(&mut self, path: Path, stuff: Stuff, face: Face, line: f32) {
        let b = path.bounds().outset(line / 2.0);
        self.bounds = Some(self.bounds.map_or(b, |a| a.union(&b)));
        self.shapes.push(Shape {
            path: Arc::new(path),
            stuff,
            face,
            layer: self.layer,
            line,
        });
    }

    fn poly(&mut self, points: &[(f32, f32, f32)], stuff: Stuff, face: Face) {
        let mut p = Path::new();
        for (i, &(x, y, z)) in points.iter().enumerate() {
            if i == 0 {
                p.move_to(iso(x, y, z));
            } else {
                p.line_to(iso(x, y, z));
            }
        }
        p.close();
        self.push(p, stuff, face, 0.0);
    }

    /// A line through points in space.
    fn line(&mut self, points: &[(f32, f32, f32)], stuff: Stuff, width: f32) {
        let mut p = Path::new();
        for (i, &(x, y, z)) in points.iter().enumerate() {
            if i == 0 {
                p.move_to(iso(x, y, z));
            } else {
                p.line_to(iso(x, y, z));
            }
        }
        self.push(p, stuff, Face::Left, width);
    }

    /// A box from its far bottom corner `(x, y, z)`, `w` along x, `d` along y, `h` up.
    fn block(&mut self, (x, y, z): (f32, f32, f32), (w, d, h): (f32, f32, f32), stuff: Stuff) {
        let (a, b, c) = (x + w, y + d, z + h);
        self.poly(
            &[(x, b, c), (a, b, c), (a, b, z), (x, b, z)],
            stuff,
            Face::Left,
        );
        self.poly(
            &[(a, y, c), (a, b, c), (a, b, z), (a, y, z)],
            stuff,
            Face::Right,
        );
        self.poly(
            &[(x, y, c), (a, y, c), (a, b, c), (x, b, c)],
            stuff,
            Face::Top,
        );
    }

    /// A box with round corners in the floor plan: its side is the same outline laid on
    /// itself from the bottom up, under the top.
    fn slab(
        &mut self,
        (x, y, z): (f32, f32, f32),
        (w, d, h): (f32, f32, f32),
        r: f32,
        stuff: Stuff,
    ) {
        const PARTS: u8 = 6;
        let outline = |z: f32| {
            let mut p = Path::new();
            let corners = [
                (x + w - r, y + r, -1.0),
                (x + w - r, y + d - r, 0.0),
                (x + r, y + d - r, 1.0),
                (x + r, y + r, 2.0),
            ];
            for (i, (cx, cy, quarter)) in corners.into_iter().enumerate() {
                for k in 0..=PARTS {
                    let a =
                        (quarter + f32::from(k) / f32::from(PARTS)) * std::f32::consts::FRAC_PI_2;
                    let at = iso(cx + r * a.cos(), cy + r * a.sin(), z);
                    if i == 0 && k == 0 {
                        p.move_to(at);
                    } else {
                        p.line_to(at);
                    }
                }
            }
            p.close();
            p
        };
        let mut up = 0.0;
        while up < h {
            self.push(outline(z + up), stuff, Face::Right, 0.0);
            up += 1.0;
        }
        self.push(outline(z + h), stuff, Face::Top, 0.0);
    }

    /// A flat piece on top of something at height `z`.
    fn top(&mut self, (x, y, z): (f32, f32, f32), (w, d): (f32, f32), stuff: Stuff) {
        self.poly(
            &[(x, y, z), (x + w, y, z), (x + w, y + d, z), (x, y + d, z)],
            stuff,
            Face::Top,
        );
    }

    /// A flat piece on a face that looks left (the plane of one `y`).
    fn left(&mut self, (x, y, z): (f32, f32, f32), (w, h): (f32, f32), stuff: Stuff) {
        self.poly(
            &[(x, y, z), (x + w, y, z), (x + w, y, z + h), (x, y, z + h)],
            stuff,
            Face::Left,
        );
    }

    /// A flat piece on a face that looks right (the plane of one `x`).
    fn right(&mut self, (x, y, z): (f32, f32, f32), (d, h): (f32, f32), stuff: Stuff) {
        self.poly(
            &[(x, y, z), (x, y + d, z), (x, y + d, z + h), (x, y, z + h)],
            stuff,
            Face::Right,
        );
    }

    /// An upright cylinder about `(x, y)` from `z` up `h`.
    fn cylinder(&mut self, (x, y, z): (f32, f32, f32), r: f32, h: f32, stuff: Stuff) {
        let (low, high) = (iso(x, y, z), iso(x, y, z + h));
        let (rx, ry) = (r * 1.2247, r * std::f32::consts::FRAC_1_SQRT_2);
        let mut side = Path::new();
        side.move_to(Point::new(high.x - rx, high.y));
        side.line_to(Point::new(low.x - rx, low.y));
        side.arc_to(rx, ry, 0.0, false, false, Point::new(low.x + rx, low.y));
        side.line_to(Point::new(high.x + rx, high.y));
        side.arc_to(rx, ry, 0.0, false, true, Point::new(high.x - rx, high.y));
        side.close();
        self.push(side, stuff, Face::Round, 0.0);
        let top = Path::ellipse(Rect::new(high.x - rx, high.y - ry, rx * 2.0, ry * 2.0));
        self.push(top, stuff, Face::Top, 0.0);
    }
}

fn draw(kind: IsoKind, b: &mut Build) {
    use Stuff::{Full, Glow, Mid, Pale};
    match kind {
        IsoKind::ServerRack => {
            b.block((-6.0, -6.0, -6.0), (52.0, 48.0, 6.0), Pale);
            for i in 0..5u8 {
                b.floor(i + 1);
                let z = f32::from(i) * 17.0 + 2.0;
                b.block((0.0, 0.0, z), (40.0, 36.0, 14.0), Mid);
                b.left((4.0, 36.0, z + 5.0), (18.0, 4.0), Full);
                b.left((28.0, 36.0, z + 5.0), (4.0, 4.0), Glow);
                b.left((34.0, 36.0, z + 5.0), (3.0, 4.0), Full);
                for k in 0..3u8 {
                    b.right((40.0, 7.0 + f32::from(k) * 9.0, z + 3.0), (4.0, 8.0), Full);
                }
            }
        }
        IsoKind::Laptop => {
            b.block((0.0, 0.0, 0.0), (58.0, 76.0, 4.0), Pale);
            for row in 0..4u8 {
                for col in 0..8u8 {
                    b.top(
                        (10.0 + f32::from(row) * 7.0, 8.0 + f32::from(col) * 7.6, 4.0),
                        (5.0, 5.6),
                        Mid,
                    );
                }
            }
            b.top((41.0, 24.0, 4.0), (13.0, 28.0), Mid);
            b.floor(2);
            b.block((-4.0, 0.0, 4.0), (4.0, 76.0, 50.0), Mid);
            b.right((0.0, 4.0, 8.0), (68.0, 42.0), Glow);
            b.floor(3);
            b.right((0.0, 10.0, 38.0), (28.0, 5.0), Full);
            b.right((0.0, 10.0, 30.0), (44.0, 3.0), Mid);
            for (i, h) in [8.0, 13.0, 10.0, 16.0].into_iter().enumerate() {
                b.right((0.0, 40.0 + i as f32 * 7.0, 12.0), (5.0, h), Full);
            }
            b.right((0.0, 10.0, 14.0), (22.0, 10.0), Pale);
        }
        IsoKind::CubeStack => {
            let s = 24.0;
            let at = |i: f32| i * (s + 2.0);
            let cubes: [(f32, f32, u8, Stuff); 7] = [
                (0.0, 0.0, 0, Mid),
                (1.0, 0.0, 0, Pale),
                (0.0, 1.0, 0, Pale),
                (1.0, 1.0, 0, Mid),
                (0.0, 0.0, 1, Pale),
                (1.0, 0.0, 1, Mid),
                (0.0, 1.0, 1, Mid),
            ];
            b.block((-8.0, -8.0, -6.0), (66.0, 66.0, 4.0), Pale);
            for (x, y, z, stuff) in cubes {
                b.floor(z + 1);
                b.block((at(x), at(y), at(f32::from(z))), (s, s, s), stuff);
            }
            b.floor(3);
            b.block((at(0.0), at(0.0), at(2.0) + 6.0), (s, s, s), Full);
        }
        IsoKind::Warehouse => {
            b.block((-8.0, -8.0, -4.0), (96.0, 76.0, 4.0), Pale);
            b.floor(1);
            b.block((0.0, 0.0, 0.0), (56.0, 48.0, 32.0), Pale);
            for i in 0..2u8 {
                let x = 8.0 + f32::from(i) * 23.0;
                b.left((x, 48.0, 0.0), (17.0, 22.0), Mid);
                for k in 1..4u8 {
                    b.line(
                        &[
                            (x, 48.0, f32::from(k) * 5.5),
                            (x + 17.0, 48.0, f32::from(k) * 5.5),
                        ],
                        Pale,
                        0.8,
                    );
                }
            }
            b.right((56.0, 8.0, 14.0), (12.0, 9.0), Glow);
            b.right((56.0, 28.0, 14.0), (12.0, 9.0), Glow);
            b.floor(2);
            // A pitched roof, the ridge along x.
            b.poly(
                &[(56.0, 0.0, 32.0), (56.0, 48.0, 32.0), (56.0, 24.0, 46.0)],
                Pale,
                Face::Right,
            );
            b.poly(
                &[
                    (-2.0, -2.0, 31.0),
                    (58.0, -2.0, 31.0),
                    (58.0, 24.0, 46.0),
                    (-2.0, 24.0, 46.0),
                ],
                Mid,
                Face::Right,
            );
            b.poly(
                &[
                    (-2.0, 24.0, 46.0),
                    (58.0, 24.0, 46.0),
                    (58.0, 50.0, 31.0),
                    (-2.0, 50.0, 31.0),
                ],
                Full,
                Face::Top,
            );
            b.floor(3);
            for (x, y, z, s) in [
                (66.0, 30.0, 0.0, 14.0),
                (66.0, 46.0, 0.0, 14.0),
                (68.0, 39.0, 14.0, 12.0),
            ] {
                b.block((x, y, z), (s, s, s), Mid);
                b.top((x + s * 0.38, y, z + s), (s * 0.24, s), Full);
            }
        }
        IsoKind::CityBlock => {
            b.block((-8.0, -8.0, -6.0), (96.0, 96.0, 6.0), Pale);
            b.top((-8.0, 36.0, 0.0), (96.0, 12.0), Mid);
            b.top((36.0, -8.0, 0.0), (12.0, 96.0), Mid);
            // Far to near.
            let towers: [(f32, f32, f32, f32, f32, u8, Stuff); 4] = [
                (2.0, 2.0, 28.0, 28.0, 56.0, 3, Mid),
                (54.0, 4.0, 28.0, 26.0, 30.0, 2, Pale),
                (2.0, 54.0, 24.0, 26.0, 22.0, 2, Pale),
                (54.0, 54.0, 14.0, 26.0, 16.0, 1, Pale),
            ];
            for (x, y, w, d, h, layer, stuff) in towers {
                b.floor(layer);
                b.block((x, y, 0.0), (w, d, h), stuff);
                let mut z = 6.0;
                while z + 4.0 < h {
                    b.left((x + 3.0, y + d, z), (w - 6.0, 3.0), Full);
                    b.right((x + w, y + 3.0, z), (d - 6.0, 3.0), Full);
                    z += 9.0;
                }
            }
            // Trees on the square in front.
            b.floor(1);
            for (x, y) in [(60.0, 66.0), (76.0, 56.0), (76.0, 74.0)] {
                b.cylinder((x, y, 0.0), 1.5, 6.0, Mid);
                b.cylinder((x, y, 6.0), 6.0, 4.0, Full);
                b.cylinder((x, y, 10.0), 4.0, 4.0, Full);
            }
        }
        IsoKind::ChartBars => {
            b.block((-8.0, -8.0, -5.0), (94.0, 40.0, 5.0), Pale);
            for i in 1..4u8 {
                let z = f32::from(i) * 18.0;
                b.line(&[(-8.0, -8.0, z), (86.0, -8.0, z)], Mid, 0.7);
            }
            b.line(&[(-8.0, -8.0, 0.0), (-8.0, -8.0, 62.0)], Mid, 0.9);
            for (i, h) in [20.0, 32.0, 26.0, 46.0, 62.0].into_iter().enumerate() {
                b.floor(i as u8 + 1);
                let stuff = if i == 4 { Full } else { Mid };
                b.block((i as f32 * 17.0, 4.0, 0.0), (11.0, 16.0, h), stuff);
            }
        }
        IsoKind::Database => {
            b.cylinder((0.0, 0.0, -7.0), 34.0, 5.0, Pale);
            for i in 0..3u8 {
                b.floor(i + 1);
                let z = f32::from(i) * 22.0;
                b.cylinder((0.0, 0.0, z), 26.0, 17.0, if i == 2 { Full } else { Mid });
                let p = iso(0.0, 0.0, z + 8.0);
                for k in 0..2u8 {
                    let mut dot = Path::new();
                    dot.move_to(Point::new(
                        p.x - 20.0 + f32::from(k) * 7.0,
                        p.y + 13.0 + f32::from(k) * 2.2,
                    ));
                    dot.line_to(Point::new(
                        p.x - 19.9 + f32::from(k) * 7.0,
                        p.y + 13.0 + f32::from(k) * 2.2,
                    ));
                    b.push(dot, Glow, Face::Left, 3.2);
                }
            }
        }
        IsoKind::Layers => {
            for i in 0..3u8 {
                b.floor(i + 1);
                let z = f32::from(i) * 24.0;
                let stuff = [Pale, Mid, Full][i as usize];
                b.block((0.0, 0.0, z), (60.0, 60.0, 5.0), stuff);
            }
            let z = 2.0 * 24.0 + 5.0;
            b.top((10.0, 10.0, z), (18.0, 40.0), Glow);
            b.top((34.0, 10.0, z), (16.0, 18.0), Mid);
            b.top((34.0, 32.0, z), (16.0, 18.0), Mid);
        }
        IsoKind::Phone => {
            b.block((-14.0, -10.0, -8.0), (68.0, 100.0, 3.0), Pale);
            b.floor(1);
            b.slab((0.0, 0.0, 0.0), (42.0, 82.0, 5.0), 8.0, Full);
            b.slab((2.5, 2.5, 5.0), (37.0, 77.0, 0.5), 6.0, Glow);
            // The camera cut at the far end.
            b.slab((14.0, 5.0, 5.5), (14.0, 4.0, 0.3), 2.0, Full);
            b.floor(2);
            b.slab((7.0, 16.0, 16.0), (28.0, 22.0, 2.0), 3.0, Full);
            b.slab((7.0, 43.0, 16.0), (28.0, 10.0, 2.0), 3.0, Mid);
            b.slab((7.0, 58.0, 16.0), (28.0, 10.0, 2.0), 3.0, Mid);
            b.floor(3);
            b.slab((32.0, 8.0, 30.0), (16.0, 16.0, 4.0), 5.0, Full);
        }
        IsoKind::Network => {
            b.block((-12.0, -12.0, -5.0), (104.0, 104.0, 3.0), Pale);
            let nodes = [(0.0, 0.0), (62.0, 0.0), (0.0, 62.0), (62.0, 62.0)];
            for (x, y) in nodes {
                b.line(&[(x + 9.0, y + 9.0, -1.0), (40.0, 40.0, -1.0)], Mid, 2.0);
            }
            b.floor(1);
            for (x, y) in &nodes[..3] {
                b.block((*x, *y, 0.0), (18.0, 18.0, 16.0), Mid);
                b.left((x + 4.0, y + 18.0, 6.0), (6.0, 4.0), Glow);
                if *y > 0.0 {
                    continue;
                }
            }
            b.floor(2);
            b.cylinder((40.0, 40.0, 0.0), 14.0, 12.0, Full);
            b.floor(3);
            b.cylinder((40.0, 40.0, 16.0), 9.0, 4.0, Mid);
            b.floor(1);
            let (x, y) = nodes[3];
            b.block((x, y, 0.0), (18.0, 18.0, 16.0), Mid);
            b.left((x + 4.0, y + 18.0, 6.0), (6.0, 4.0), Glow);
        }
    }
}

struct Drawing {
    shapes: Vec<Shape>,
    view: Rect,
}

static DRAWINGS: LazyLock<Vec<Drawing>> = LazyLock::new(|| {
    IsoKind::ALL
        .iter()
        .map(|&kind| {
            let mut b = Build::default();
            draw(kind, &mut b);
            Drawing {
                view: b
                    .bounds
                    .unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0))
                    .outset(2.0),
                shapes: b.shapes,
            }
        })
        .collect()
});

/// The seconds between one floor of a float-in and the next.
const STEP: f32 = 0.07;

/// A small picture of a thing seen from above one corner, in three shades of one colour. It is
/// decoration unless it is given a [`label`](IsoScene::label).
pub struct IsoScene {
    key: Key,
    kind: IsoKind,
    size: f32,
    color: Option<Color>,
    float_in: Option<u64>,
    label: Option<String>,
}

impl IsoScene {
    /// The picture of `kind` in a square of 200 px, in the accent.
    pub fn new(key: impl Into<Key>, kind: IsoKind) -> Self {
        IsoScene {
            key: key.into(),
            kind,
            size: 200.0,
            color: None,
            float_in: None,
            label: None,
        }
    }

    /// The side of its square box, in px.
    pub fn size(mut self, px: f32) -> Self {
        self.size = if px.is_finite() { px.max(1.0) } else { 200.0 };
        self
    }

    /// The colour its shades are made from.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Its floors float down into place, one after another, when it appears and again each time
    /// `run` is another number. Not under reduced motion.
    pub fn float_in(mut self, run: u64) -> Self {
        self.float_in = Some(run);
        self
    }

    /// What it says to assistive tools.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Builds the picture.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let dark = t.scheme.is_dark();
        let colour = self.color.unwrap_or(t.colors.accent);
        let surface = t.colors.raised;
        let white = Color::WHITE;
        let black = Color::BLACK;
        let stuff = |s: Stuff| match s {
            Stuff::Full => colour,
            Stuff::Mid => surface.mix(colour, 0.5),
            Stuff::Pale => surface.mix(colour, if dark { 0.22 } else { 0.14 }),
            Stuff::Glow => surface
                .mix(colour, 0.04)
                .mix(white, if dark { 0.5 } else { 0.6 }),
        };
        // Light from above and the left.
        let shade = |base: Color, face: Face| match face {
            Face::Top => base.mix(white, if dark { 0.14 } else { 0.24 }),
            Face::Left => base,
            Face::Right | Face::Round => base.mix(black, if dark { 0.26 } else { 0.14 }),
        };
        let view = DRAWINGS[self.kind as usize].view;
        let side = self.size;
        let float = self.float_in.filter(|_| !cx.reduced_motion());
        let mut body = el()
            .key(format!("{}:run-{}", self.key, float.unwrap_or(0)))
            .size(side, side);
        for shape in &DRAWINGS[self.kind as usize].shapes {
            let base = stuff(shape.stuff);
            let mut e = weft::path(Arc::clone(&shape.path))
                .view_box(view)
                .size(side, side)
                .absolute()
                .left(0.0)
                .top(0.0)
                .a11y_hidden(true);
            if shape.line > 0.0 {
                e = e
                    .path_stroke(shade(base, shape.face), shape.line)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round);
            } else if matches!(shape.face, Face::Round) {
                e = e.path_fill_gradient(weft::Gradient::Linear {
                    angle: 90.0,
                    stops: [
                        weft::GradientStop {
                            offset: 0.0,
                            color: base,
                        },
                        weft::GradientStop {
                            offset: 1.0,
                            color: shade(base, Face::Right),
                        },
                    ]
                    .into(),
                });
            } else {
                let fill = shade(base, shape.face);
                // A hair of the same colour closes the seam between two faces.
                e = e
                    .path_fill(fill)
                    .path_stroke(fill, 0.35)
                    .stroke_join(Join::Round);
            }
            if float.is_some() {
                let motion = Motion::ease(0.45).delay(f32::from(shape.layer) * STEP);
                e = e.enter(Transition::fade(motion).offset(0.0, -side * 0.08));
            }
            body = body.child(e);
        }
        let out = el().key(self.key).size(side, side).shrink(0.0).child(body);
        match self.label {
            Some(label) => out.role(Role::Image).label(label),
            None => out.a11y_hidden(true),
        }
    }
}
