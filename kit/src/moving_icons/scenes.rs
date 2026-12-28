//! [`Illustration`]: a small picture with depth for a place with nothing in it.

use std::sync::{Arc, LazyLock};

use weft::motion::{Motion, Repeat, Transition};
use weft::{Cap, Color, ColorExt, Cx, El, Gradient, GradientStop, Join, Key, Path, Rect, Role, el};

use super::path::parse;
use crate::choice::Tone;
use crate::look::{ink_on_fill, tone_color};

/// What an [`Illustration`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// An open, empty box.
    NothingHere,
    /// A glass over a page with no match.
    NoResults,
    /// Two empty speech bubbles.
    NoMessages,
    /// A cloud cut off.
    Offline,
    /// A window that broke.
    Error,
    /// A shield with a padlock.
    NoAccess,
    /// A large tick.
    Done,
    /// An empty tray under a rising sun.
    CaughtUp,
    /// A folder with no file yet.
    NoFiles,
    /// An arrow going up into a cloud.
    Upload,
    /// A parcel and its empty slip.
    NoOrders,
    /// A cart with nothing in it.
    EmptyCart,
    /// A bell asleep.
    NoNotifications,
    /// A cone and a wrench.
    Maintenance,
    /// A glass over a map.
    Search,
    /// Three people, one still to come.
    Team,
    /// A calendar with a free day.
    Calendar,
    /// A card and a coin.
    Payment,
}

impl Scene {
    /// Every scene, in the order above.
    pub const ALL: &'static [Scene] = &[
        Scene::NothingHere,
        Scene::NoResults,
        Scene::NoMessages,
        Scene::Offline,
        Scene::Error,
        Scene::NoAccess,
        Scene::Done,
        Scene::CaughtUp,
        Scene::NoFiles,
        Scene::Upload,
        Scene::NoOrders,
        Scene::EmptyCart,
        Scene::NoNotifications,
        Scene::Maintenance,
        Scene::Search,
        Scene::Team,
        Scene::Calendar,
        Scene::Payment,
    ];
}

/// The colour of the pictures where the theme's accent has none of its own (black on white).
const VIOLET: u32 = 0x7C5CF0;

impl Scene {
    /// The colour it is drawn in: that of what it says where it says how something went, and
    /// the theme's accent otherwise.
    fn hue(self, cx: &Cx) -> Color {
        let t = cx.theme();
        match self {
            Scene::Done | Scene::CaughtUp => tone_color(t, Tone::Success),
            Scene::Error => tone_color(t, Tone::Danger),
            Scene::Maintenance => tone_color(t, Tone::Warning),
            _ => {
                let c = t.colors.accent;
                let colourful = c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b) > 0.12;
                if colourful { c } else { Color::hex(VIOLET) }
            }
        }
    }
}

/// How a shape is painted: one colour in a few strengths over the theme's surfaces, each lit
/// from above.
#[derive(Clone, Copy)]
enum Ink {
    /// The disc of light behind it all.
    Wash,
    /// The shade on the floor under it.
    Shade,
    /// A pale fill.
    Soft,
    /// A stronger fill: the side parts.
    Tint,
    /// The full colour, with a shade under it.
    Solid,
    /// A lit surface with a shade under it: the main object.
    Paper,
    /// A line of the full colour.
    Line,
    /// A pale line.
    Faint,
    /// A pale dashed line.
    Dash,
    /// A line on a `Solid` shape.
    OnSolid,
}

/// A slow movement a shape makes for as long as it is shown.
#[derive(Clone, Copy)]
enum Idle {
    /// Up and down by this much of the grid.
    Float(f32),
    /// Rocking by these degrees about `(x, y)`.
    Sway(f32, f32, f32),
    /// Fading down to this and back.
    Pulse(f32),
}

type Art = (&'static str, Ink, Option<Idle>);

const WIDE: f32 = 160.0;
const HIGH: f32 = 120.0;
/// The width of a line on the grid.
const LINE: f32 = 2.4;

use Idle::{Float, Pulse, Sway};
use Ink::{Dash, Faint, Line, OnSolid, Paper, Shade, Soft, Solid, Tint, Wash};

const fn s(d: &'static str, ink: Ink) -> Art {
    (d, ink, None)
}
const fn m(d: &'static str, ink: Ink, idle: Idle) -> Art {
    (d, ink, Some(idle))
}

/// The disc behind a scene and the shade it stands on.
const BACK: Art = s("O80 60 54", Wash);
const GROUND: Art = s("E80 105 48 4.500", Shade);

fn art(scene: Scene) -> &'static [Art] {
    match scene {
        Scene::NothingHere => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("M50 60L62 46H98L110 60Z", Soft),
                    s("M50 60H110V100Q110 104 106 104H54Q50 104 50 100Z", Paper),
                    s("M50 60L38 48L68 44L80 56Z", Tint),
                    s("M110 60L122 48L92 44L80 56Z", Tint),
                    s("M70 82H90", Line),
                    m("M72 34C76 26 86 36 92 22", Dash, Float(3.0)),
                    m("O95 18 3", Solid, Float(3.0)),
                ]
            }
        }
        Scene::NoResults => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("R44 22 56 76 7", Paper),
                    s("M55 38H88M55 50H80M55 62H70", Faint),
                    m("O95 68 21", Tint, Float(2.5)),
                    m("M110 84L124 98", Line, Float(2.5)),
                    m("M88 61L102 75M102 61L88 75", Line, Float(2.5)),
                    m("M32 40v8M28 44h8", Line, Pulse(0.2)),
                    m("O126 36 3", Soft, Pulse(0.2)),
                ]
            }
        }
        Scene::NoMessages => {
            const {
                &[
                    BACK,
                    GROUND,
                    m(
                        "M70 48Q70 40 78 40H122Q130 40 130 48V72Q130 80 122 80H120L122 92L106 80H78Q70 80 70 72Z",
                        Tint,
                        Float(-2.5),
                    ),
                    m(
                        "M30 30Q30 22 38 22H88Q96 22 96 30V56Q96 64 88 64H54L40 76L42 64H38Q30 64 30 56Z",
                        Paper,
                        Float(2.5),
                    ),
                    m("O49 43 3.5", Soft, Float(2.5)),
                    m("O63 43 3.5", Soft, Float(2.5)),
                    m("O77 43 3.5", Soft, Float(2.5)),
                ]
            }
        }
        Scene::Offline => {
            const {
                &[
                    BACK,
                    GROUND,
                    m(
                        "M54 80C42 80 36 72 36 63C36 54 43 48 52 48C53 35 65 27 77 27C89 27 98 34 101 44C113 43 124 51 124 62C124 73 116 80 106 80Z",
                        Paper,
                        Float(2.5),
                    ),
                    m("O68 57 2.5", Solid, Float(2.5)),
                    m("O92 57 2.5", Solid, Float(2.5)),
                    m("M72 70Q80 63 88 70", Line, Float(2.5)),
                    s("M80 80V86", Line),
                    s("M74 90L86 100M86 90L74 100", Line),
                    m("M28 30h12M24 38h8", Faint, Pulse(0.2)),
                    m("M126 32h10M124 90h12", Faint, Pulse(0.2)),
                ]
            }
        }
        Scene::Error => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("R34 24 92 72 8", Paper),
                    s("M34 40H126", Line),
                    s("O43 32 2", Solid),
                    s("O51 32 2", Soft),
                    s("O59 32 2", Soft),
                    m(
                        "M77 51Q80 46 83 51L99 79Q102 84 96 84H64Q58 84 61 79Z",
                        Solid,
                        Float(2.0),
                    ),
                    m("M80 61V70M80 77v.2", OnSolid, Float(2.0)),
                    m("M18 62l8 4M20 78l7-2", Faint, Pulse(0.15)),
                    m("M142 56l-8 5M141 76l-8-2", Faint, Pulse(0.15)),
                ]
            }
        }
        Scene::NoAccess => {
            const {
                &[
                    BACK,
                    GROUND,
                    s(
                        "M80 16L116 29V56C116 78 101 92 80 100C59 92 44 78 44 56V29Z",
                        Paper,
                    ),
                    s(
                        "M80 25L108 35V56C108 73 97 84 80 91C63 84 52 73 52 56V35Z",
                        Soft,
                    ),
                    m("M71 56V49C71 37 89 37 89 49V56", Line, Float(-1.5)),
                    s("R65 55 30 23 5", Solid),
                    s("M80 63V70", OnSolid),
                    m("M26 44v8M22 48h8", Line, Pulse(0.2)),
                    m("O132 68 3", Soft, Pulse(0.2)),
                ]
            }
        }
        Scene::Done => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("O80 60 34", Soft),
                    m("O80 60 25", Solid, Float(2.0)),
                    m("M68 60L77 69L93 52", OnSolid, Float(2.0)),
                    m("M38 30v12M32 36h12", Line, Pulse(0.2)),
                    m("M124 24v8M120 28h8", Line, Pulse(0.35)),
                    m("M128 80v10M123 85h10", Line, Pulse(0.2)),
                    m("O33 76 3", Solid, Float(4.0)),
                    m("O113 14 2.5", Soft, Float(-4.0)),
                ]
            }
        }
        Scene::CaughtUp => {
            const {
                &[
                    BACK,
                    GROUND,
                    m("M62 52A18 18 0 0 1 98 52Z", Solid, Float(-3.0)),
                    m(
                        "M80 24V16M58 32L52 26M102 32L108 26M50 48H42M110 48H118",
                        Line,
                        Float(-3.0),
                    ),
                    s("M34 72L46 52H114L126 72Z", Tint),
                    s(
                        "M34 72H60Q62 84 80 84Q98 84 100 72H126V97Q126 104 119 104H41Q34 104 34 97Z",
                        Paper,
                    ),
                ]
            }
        }
        Scene::NoFiles => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("M36 36Q36 30 42 30H64L72 39H112Q118 39 118 45V96H36Z", Tint),
                    m("R56 26 48 60 5", Paper, Float(-4.0)),
                    m("M66 40H94M66 50H86", Faint, Float(-4.0)),
                    s(
                        "M30 62Q29 56 35 56H125Q131 56 130 62L124 99Q123 104 118 104H42Q37 104 36 99Z",
                        Paper,
                    ),
                    s("M68 80H92", Line),
                    m("M134 38v8M130 42h8", Line, Pulse(0.2)),
                ]
            }
        }
        Scene::Upload => {
            const {
                &[
                    BACK,
                    s("R30 20 100 84 12", Dash),
                    s(
                        "M57 78C47 78 42 72 42 65C42 57 48 52 55 52C56 41 66 34 77 34C87 34 95 40 98 49C109 48 118 55 118 64C118 72 111 78 102 78Z",
                        Paper,
                    ),
                    m("O80 76 17", Solid, Float(-4.0)),
                    m("M80 84V68M73 74L80 67L87 74", OnSolid, Float(-4.0)),
                ]
            }
        }
        Scene::NoOrders => {
            const {
                &[
                    BACK,
                    GROUND,
                    m(
                        "M92 18H122V70L117 66L112 70L107 66L102 70L97 66L92 70Z",
                        Paper,
                        Float(-3.0),
                    ),
                    m("M99 30H115M99 40H115M99 50H108", Faint, Float(-3.0)),
                    s("M34 58L64 46L94 58L64 70Z", Tint),
                    s("M34 58L64 70V104L34 91Z", Paper),
                    s("M94 58L64 70V104L94 91Z", Soft),
                    s("M49 52L79 64V76L74 72L69 75V68L39 56Z", Solid),
                ]
            }
        }
        Scene::EmptyCart => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("M46 44H122L112 76H55Z", Tint),
                    s("M28 30H41L57 84H112", Line),
                    s("M60 44L65 76M78 44L80 76M97 44L95 76M51 60H117", Faint),
                    s("O62 96 6", Paper),
                    s("O106 96 6", Paper),
                    m("R66 16 16 16 3", Dash, Float(-4.0)),
                    m("O102 24 8", Dash, Float(4.0)),
                ]
            }
        }
        Scene::NoNotifications => {
            const {
                &[
                    BACK,
                    GROUND,
                    m("M73 88A7 7 0 0 0 87 88Z", Solid, Sway(5.0, 80.0, 24.0)),
                    m(
                        "M50 88C58 81 57 68 58 57C59 42 68 33 80 33C92 33 101 42 102 57C103 68 102 81 110 88Z",
                        Paper,
                        Sway(5.0, 80.0, 24.0),
                    ),
                    m("O80 28 5", Tint, Sway(5.0, 80.0, 24.0)),
                    m("M112 34h10l-10 11h10", Line, Float(-4.0)),
                    m("M128 18h7l-7 8h7", Faint, Float(-6.0)),
                ]
            }
        }
        Scene::Maintenance => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("M58 34Q62 28 66 34L84 96H40Z", Paper),
                    s("M55.3 47H68.700L72.800 61H51.200Z", Solid),
                    s("M47.100 75H76.900L80.300 87H43.700Z", Solid),
                    s("R32 96 60 8 3", Tint),
                    m(
                        "M110 36A15 15 0 0 0 104 61L103 96Q103 102 110 102Q117 102 117 96L116 61A15 15 0 0 0 110 36L115 38V50L110 53L105 50V38Z",
                        Tint,
                        Sway(9.0, 110.0, 82.0),
                    ),
                    m("O110 94 2.5", Solid, Sway(9.0, 110.0, 82.0)),
                ]
            }
        }
        Scene::Search => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("M26 38L58 28L94 40L130 28V88L94 100L58 88L26 98Z", Paper),
                    s("M58 28V88M94 40V100", Faint),
                    s("M38 82C46 62 66 80 76 64S102 62 116 46", Dash),
                    m("O76 56 19", Tint, Sway(8.0, 108.0, 90.0)),
                    m("M90 70L106 86", Line, Sway(8.0, 108.0, 90.0)),
                    m(
                        "M118 34C110 34 110 46 118 54C126 46 126 34 118 34Z",
                        Solid,
                        Float(-3.0),
                    ),
                ]
            }
        }
        Scene::Team => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("O44 56 11", Tint),
                    s("M24 96C24 82 33 74 44 74S64 82 64 96Z", Tint),
                    s("O116 56 11", Dash),
                    s("M96 96C96 82 105 74 116 74S136 82 136 96Z", Dash),
                    s("O80 46 15", Paper),
                    s("M54 100C54 80 66 68 80 68S106 80 106 100Z", Paper),
                    m("O124 30 10", Solid, Float(3.0)),
                    m("M124 25V35M119 30H129", OnSolid, Float(3.0)),
                ]
            }
        }
        Scene::Calendar => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("R38 28 84 70 8", Paper),
                    s("M38 36Q38 28 46 28H114Q122 28 122 36V46H38Z", Solid),
                    s("M58 20V34M102 20V34", Line),
                    s("R47 54 12 10 3", Soft),
                    s("R65 54 12 10 3", Soft),
                    s("R83 54 12 10 3", Soft),
                    s("R101 54 12 10 3", Soft),
                    s("R47 70 12 10 3", Soft),
                    s("R65 70 12 10 3", Soft),
                    s("R101 70 12 10 3", Soft),
                    m("R83 70 12 10 3", Dash, Pulse(0.25)),
                    s("R47 85 12 6 3", Soft),
                    s("R65 85 12 6 3", Soft),
                    m("O128 82 10", Tint, Float(3.0)),
                    m("M128 77V82H132", Line, Float(3.0)),
                ]
            }
        }
        Scene::Payment => {
            const {
                &[
                    BACK,
                    GROUND,
                    s("R30 36 90 58 8", Paper),
                    s("M30 48H120V60H30Z", Solid),
                    s("M41 74H67M41 83H55", Faint),
                    s("R94 72 16 12 3", Tint),
                    m("M104 34v7c0 3 6 5 14 5s14-2 14-5v-7", Paper, Float(3.5)),
                    m("E118 34 14 5", Paper, Float(3.5)),
                    m("M104 24v7c0 3 6 5 14 5s14-2 14-5v-7", Paper, Float(3.5)),
                    m("E118 24 14 5", Tint, Float(3.5)),
                    m("M30 20v8M26 24h8", Line, Pulse(0.2)),
                ]
            }
        }
    }
}

static SHAPES: LazyLock<Vec<Vec<Arc<Path>>>> = LazyLock::new(|| {
    Scene::ALL
        .iter()
        .map(|&scene| art(scene).iter().map(|a| parse(a.0)).collect())
        .collect()
});

/// A picture for an empty place: objects lit from above, with a shade under them, before a disc
/// of light. It is drawn in the theme's accent, or in the colour of success, danger or warning
/// where the scene says one of them. It is decoration unless it is given a
/// [`label`](Illustration::label): say what is missing in words beside it.
pub struct Illustration {
    key: Key,
    scene: Scene,
    width: f32,
    idle: bool,
    label: Option<String>,
}

impl Illustration {
    /// The picture of `scene`, 200 px wide and three quarters as high.
    pub fn new(key: impl Into<Key>, scene: Scene) -> Self {
        Illustration {
            key: key.into(),
            scene,
            width: 200.0,
            idle: false,
            label: None,
        }
    }

    /// Its width in px; its height is three quarters of it.
    pub fn width(mut self, px: f32) -> Self {
        self.width = if px.is_finite() { px.max(1.0) } else { 200.0 };
        self
    }

    /// Lets the parts that can float or sway do so, slowly. Still under reduced motion.
    pub fn idle(mut self, idle: bool) -> Self {
        self.idle = idle;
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
        let hue = self.scene.hue(cx);
        // The objects are lit in the dark too, so they stand out from the disc in either scheme.
        let paper = if dark {
            hue.mix(Color::WHITE, 0.84)
        } else {
            t.colors.raised
        };
        let tone = |share: f32| paper.mix(hue, share);
        let (w, h) = (self.width, self.width * HIGH / WIDE);
        let moves = self.idle && !cx.reduced_motion();
        // The picture's still state and its moving one are not the same element, so that a
        // loop starts the moment it is asked for.
        let pose = if moves { "idle" } else { "still" };
        let mut body = el().key(format!("{}:{pose}", self.key)).size(w, h);
        let shapes = &SHAPES[self.scene as usize];
        // A shape set `down` px of the grid under its place, before it is painted.
        let place = |shape: &Arc<Path>, down: f32| {
            weft::path(Arc::clone(shape))
                .view_box(Rect::new(0.0, 0.0, WIDE, HIGH))
                .size(w, h)
                .absolute()
                .left(0.0)
                .top(down * w / WIDE)
                .a11y_hidden(true)
        };
        // What moves a shape for as long as it is shown.
        let stir = |e: El<S>, idle: Option<Idle>| match idle {
            Some(idle) if moves => {
                let loops = |secs: f32| Motion::ease_in_out(secs).repeat(Repeat::Forever, true);
                match idle {
                    Idle::Float(by) => {
                        e.enter(Transition::new(loops(2.2)).offset(0.0, by * w / WIDE))
                    }
                    Idle::Sway(deg, x, y) => e
                        .transform_origin(x / WIDE, y / HIGH)
                        .rotate(-deg * 0.5)
                        .enter(Transition::new(loops(2.6)).turn(deg)),
                    Idle::Pulse(low) => e.enter(Transition::new(loops(1.8)).opacity(low)),
                }
            }
            _ => e,
        };
        for (&(_, ink, idle), shape) in art(self.scene).iter().zip(shapes) {
            // From one colour at the shape's own top to another at its foot.
            let lit = |top: Color, foot: Color| {
                let b = shape.bounds();
                let stop = |y: f32, color| GradientStop {
                    offset: (y / HIGH).clamp(0.0, 1.0),
                    color,
                };
                Gradient::Linear {
                    angle: 180.0,
                    stops: Arc::new([stop(b.y, top), stop(b.y + b.h, foot)]),
                }
            };
            // The shade under it, in two steps, of its own colour so it does not grey the disc.
            let shade = match ink {
                Ink::Paper if dark => Some((hue.mix(Color::BLACK, 0.85), 2.4)),
                Ink::Paper => Some((hue.mix(Color::BLACK, 0.35), 1.0)),
                Ink::Solid => Some((hue.mix(Color::BLACK, 0.25), 1.0)),
                _ => None,
            };
            if let Some((c, strength)) = shade {
                for (down, alpha) in [(5.0, 0.07), (2.0, 0.10)] {
                    let e = place(shape, down).path_fill(c.with_alpha(alpha * strength));
                    body = body.child(stir(e, idle));
                }
            }
            let e = place(shape, 0.0);
            let line = |e: El<S>, c: Color, width: f32| {
                e.path_stroke(c, width)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round)
            };
            let e = match ink {
                Ink::Wash => {
                    let (top, foot) = if dark { (0.36, 0.10) } else { (0.28, 0.08) };
                    e.path_fill_gradient(lit(hue.with_alpha(top), hue.with_alpha(foot)))
                }
                Ink::Shade => e.path_fill(if dark {
                    Color::BLACK.with_alpha(0.35)
                } else {
                    hue.mix(Color::BLACK, 0.35).with_alpha(0.13)
                }),
                Ink::Soft => e.path_fill_gradient(lit(tone(0.20), tone(0.32))),
                Ink::Tint => e.path_fill_gradient(lit(tone(0.42), tone(0.62))),
                Ink::Solid => e.path_fill_gradient(lit(
                    hue.mix(Color::WHITE, 0.24),
                    hue.mix(Color::BLACK, 0.08),
                )),
                Ink::Paper => line(
                    e.path_fill_gradient(lit(paper, tone(if dark { 0.30 } else { 0.14 }))),
                    hue.with_alpha(if dark { 0.0 } else { 0.22 }),
                    1.0,
                ),
                Ink::Line => line(e, hue, LINE),
                Ink::Faint => line(e, tone(0.34), 3.0),
                Ink::Dash => line(e, hue.with_alpha(0.7), 1.8).stroke_dash([3.0, 5.0]),
                // White in light, unless the accent is too pale for it.
                Ink::OnSolid => {
                    let white = !dark && hue.contrast(Color::WHITE) >= 3.0;
                    line(
                        e,
                        if white {
                            Color::WHITE
                        } else {
                            ink_on_fill(hue)
                        },
                        3.0,
                    )
                }
            };
            body = body.child(stir(e, idle));
        }
        let out = el().key(self.key).size(w, h).shrink(0.0).child(body);
        match self.label {
            Some(label) => out.role(Role::Image).label(label),
            None => out.a11y_hidden(true),
        }
    }
}
