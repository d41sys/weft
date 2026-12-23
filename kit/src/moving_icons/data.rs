//! What each icon is made of: its strokes on a 24 grid and, for each, the one way it moves.

use super::MovingGlyph as Glyph;
use Curve::{Beat, Hump, Spin, Swing, Through, Wave};

/// How far along a move is over its play.
#[derive(Clone, Copy)]
pub(super) enum Curve {
    Hump,
    Swing,
    Beat,
    Spin,
    Through,
    Wave,
}

/// A movement a part makes and comes back from. Lengths are on the 24 grid.
#[derive(Clone, Copy)]
pub(super) struct Key {
    pub turn: f32,
    pub dx: f32,
    pub dy: f32,
    pub sx: f32,
    pub sy: f32,
    pub fade: f32,
    pub pivot: (f32, f32),
    pub curve: Curve,
    pub from: f32,
    pub to: f32,
}

const STILL: Key = Key {
    turn: 0.0,
    dx: 0.0,
    dy: 0.0,
    sx: 0.0,
    sy: 0.0,
    fade: 0.0,
    pivot: (12.0, 12.0),
    curve: Hump,
    from: 0.0,
    to: 1.0,
};

/// A turn by `deg` about `(x, y)`.
const fn turn(deg: f32, x: f32, y: f32) -> Key {
    Key {
        turn: deg,
        pivot: (x, y),
        ..STILL
    }
}

/// A move by `(dx, dy)`.
const fn slide(dx: f32, dy: f32) -> Key {
    Key { dx, dy, ..STILL }
}

/// Growth by `(sx, sy)` about `(x, y)`: -2 is mirrored, -1 is gone.
const fn grow(sx: f32, sy: f32, x: f32, y: f32) -> Key {
    Key {
        sx,
        sy,
        pivot: (x, y),
        ..STILL
    }
}

/// Fading by `fade` of itself.
const fn dim(fade: f32) -> Key {
    Key { fade, ..STILL }
}

impl Key {
    const fn on(mut self, curve: Curve) -> Key {
        self.curve = curve;
        self
    }
    const fn during(mut self, from: f32, to: f32) -> Key {
        self.from = from;
        self.to = to;
        self
    }
    const fn and_slide(mut self, dx: f32, dy: f32) -> Key {
        self.dx = dx;
        self.dy = dy;
        self
    }
    const fn and_fade(mut self, fade: f32) -> Key {
        self.fade = fade;
        self
    }
}

/// How a part is held in one of the two states of an icon.
#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub turn: f32,
    pub dx: f32,
    pub dy: f32,
    pub sx: f32,
    pub sy: f32,
    pub opacity: f32,
    /// How much of the line is drawn.
    pub drawn: f32,
    pub pivot: (f32, f32),
}

pub(super) const REST: Pose = Pose {
    turn: 0.0,
    dx: 0.0,
    dy: 0.0,
    sx: 1.0,
    sy: 1.0,
    opacity: 1.0,
    drawn: 1.0,
    pivot: (12.0, 12.0),
};

const UNDRAWN: Pose = Pose { drawn: 0.0, ..REST };
const HIDDEN: Pose = Pose {
    opacity: 0.0,
    ..REST
};

/// One stroke or filled shape of an icon.
#[derive(Clone, Copy)]
pub(super) struct Part {
    pub d: &'static str,
    pub key: Option<Key>,
    /// The line draws itself over this span of the play.
    pub draw: Option<(f32, f32)>,
    pub fill: bool,
    /// How it is drawn at rest, and in the state `Spec::alt_is` names.
    pub rest: Pose,
    pub alt: Pose,
    /// The shape it takes in that state.
    pub morph: Option<&'static str>,
}

const fn p(d: &'static str) -> Part {
    Part {
        d,
        key: None,
        draw: None,
        fill: false,
        rest: REST,
        alt: REST,
        morph: None,
    }
}

impl Part {
    const fn k(mut self, key: Key) -> Part {
        self.key = Some(key);
        self
    }
    const fn draws(mut self, from: f32, to: f32) -> Part {
        self.draw = Some((from, to));
        self
    }
    const fn filled(mut self) -> Part {
        self.fill = true;
        self
    }
    const fn alt(mut self, pose: Pose) -> Part {
        self.alt = pose;
        self
    }
    const fn morph(mut self, d: &'static str) -> Part {
        self.morph = Some(d);
        self
    }
    /// Only in the other state, drawing itself in.
    const fn slash(mut self) -> Part {
        self.rest = UNDRAWN;
        self.alt = REST;
        self
    }
    /// Only in the other state.
    const fn only_alt(mut self) -> Part {
        self.rest = HIDDEN;
        self.alt = REST;
        self
    }
}

/// A whole icon.
pub(super) struct Spec {
    pub parts: &'static [Part],
    /// Seconds one play takes.
    pub seconds: f32,
    /// The state `alt` poses show, for an icon that has two.
    pub alt_is: Option<bool>,
}

const fn once(seconds: f32, parts: &'static [Part]) -> Spec {
    Spec {
        parts,
        seconds,
        alt_is: None,
    }
}

const fn two(seconds: f32, alt_is: bool, parts: &'static [Part]) -> Spec {
    Spec {
        parts,
        seconds,
        alt_is: Some(alt_is),
    }
}

const SLASH: &str = "M4 4l16 16";
const HEART_SHAPE: &str = "M12 20C7 16.6 3.5 13.5 3.5 9.4A4.4 4.4 0 0 1 12 7.7a4.4 4.4 0 0 1 8.5 1.7C20.5 13.500 17 16.600 12 20z";
const STAR_SHAPE: &str =
    "M12 3.5L14.6 8.9L20.5 9.7L16.2 13.8L17.3 19.7L12 16.9L6.7 19.7L7.8 13.8L3.5 9.7L9.4 8.9z";
const BOOKMARK_SHAPE: &str = "M6.5 4.5a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1v16L12 16.5l-5.5 4z";
const CIRCLE: &str = "O12 12 8.5";
const TRAY: &str = "M4 15v3.5A1.5 1.5 0 0 0 5.5 20h13a1.5 1.5 0 0 0 1.5-1.5V15";
const BELL: Spec = once(
    0.9,
    &[
        p("M5 17.5c1.2-1.4 1.5-3 1.5-6.5a5.5 5.5 0 0 1 11 0c0 3.5 .3 5.1 1.5 6.5z")
            .k(turn(15.0, 12.0, 4.0).on(Swing)),
        p("M12 5.5V3.5").k(turn(15.0, 12.0, 4.0).on(Swing)),
        p("M10 20.2a2.1 2.1 0 0 0 4 0").k(turn(26.0, 12.0, 4.0).on(Swing).during(0.08, 1.0)),
    ],
);

const TRASH: Spec = once(
    0.8,
    &[
        p("M4 7h16M9.5 7V5a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v2")
            .k(turn(22.0, 20.0, 7.0).and_slide(0.0, -1.5)),
        p("M6 7l1 12a1.5 1.5 0 0 0 1.5 1.4h7a1.5 1.5 0 0 0 1.5-1.4l1-12"),
        p("M10 11v5.5M14 11v5.5"),
    ],
);

const GEAR: Spec = once(0.9, &[
    p("M18.82 10.43L21.21 10.71V13.29L18.82 13.57L17.94 15.71L19.43 17.6L17.6 19.43L15.71 17.94L13.57 18.82L13.29 21.21H10.71L10.43 18.82L8.29 17.94L6.4 19.43L4.57 17.6L6.06 15.71L5.18 13.57L2.79 13.29V10.71L5.18 10.43L6.06 8.29L4.57 6.4L6.4 4.57L8.29 6.06L10.43 5.18L10.71 2.79H13.29L13.57 5.18L15.71 6.06L17.6 4.57L19.43 6.4L17.94 8.29z").k(turn(90.0, 12.0, 12.0).on(Spin)),
    p("O12 12 3"),
]);

const HEART: Spec = two(
    0.8,
    true,
    &[
        p(HEART_SHAPE).k(grow(0.18, 0.18, 12.0, 12.0).on(Beat)),
        p(HEART_SHAPE)
            .filled()
            .only_alt()
            .k(grow(0.18, 0.18, 12.0, 12.0).on(Beat)),
    ],
);

const DOWNLOAD: Spec = once(
    0.9,
    &[
        p(TRAY),
        p("M12 4v11M7.5 10.5L12 15l4.5-4.5").k(slide(0.0, 8.0).on(Through).and_fade(1.0)),
    ],
);

const UPLOAD: Spec = once(
    0.9,
    &[
        p(TRAY),
        p("M12 15V4M7.5 8.5L12 4l4.5 4.5").k(slide(0.0, -8.0).on(Through).and_fade(1.0)),
    ],
);

const EYE: Spec = two(0.45, false, &[
    p("M2.5 12C5 7.8 8.2 5.7 12 5.7S19 7.800 21.500 12C19 16.200 15.800 18.300 12 18.300S5 16.200 2.500 12z").k(grow(0.0, -0.92, 12.0, 12.0)),
    p("O12 12 3").k(grow(0.0, -0.92, 12.0, 12.0)),
    p(SLASH).slash(),
]);

const LOCK: Spec = two(
    0.8,
    false,
    &[
        p("R4.5 10.5 15 10 2"),
        p("M12 14.5v2"),
        p("M8 10.5V7.5a4 4 0 0 1 8 0v3")
            .k(turn(32.0, 16.0, 10.5).and_slide(0.0, -1.0))
            .alt(Pose {
                turn: 32.0,
                pivot: (16.0, 10.5),
                dy: -1.0,
                ..REST
            }),
    ],
);

const SEARCH: Spec = once(
    0.9,
    &[
        p("O10.5 10.5 6").k(turn(-25.0, 17.0, 17.0).on(Wave)),
        p("M15 15l5 5").k(turn(-25.0, 17.0, 17.0).on(Wave)),
    ],
);

const SUN: Spec = once(0.9, &[
    p("O12 12 4").k(grow(0.2, 0.2, 12.0, 12.0)),
    p("M12 2.5v2.5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3L7.1 7.1M16.9 16.9l1.8 1.8M18.7 5.3l-1.8 1.8M7.1 16.9l-1.8 1.8").k(turn(45.0, 12.0, 12.0).on(Spin)),
]);

const MOON: Spec = once(
    1.1,
    &[p("M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z")
        .k(turn(-22.0, 12.0, 12.0).on(Swing))],
);

const CLOUD: Spec = once(
    1.6,
    &[
        p("M7 18.5h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 6.9 9.6A4.5 4.5 0 0 0 7 18.5z")
            .k(slide(1.8, 0.0).on(Wave)),
    ],
);

const BATTERY: Spec = once(
    1.4,
    &[
        p("R3 7.5 15 9 2"),
        p("M21 10.5v3"),
        p("M6.5 10.5v3").draws(0.15, 0.3),
        p("M10.5 10.5v3").draws(0.4, 0.55),
        p("M14.5 10.5v3").draws(0.65, 0.8),
    ],
);

const WIFI: Spec = two(
    1.2,
    false,
    &[
        p("O12 19 1").filled(),
        p("M8.8 15.6a4.6 4.6 0 0 1 6.4 0").k(dim(0.85).during(0.0, 0.5)),
        p("M5.7 12.3a9.2 9.2 0 0 1 12.6 0").k(dim(0.85).during(0.22, 0.72)),
        p("M2.6 9a13.8 13.8 0 0 1 18.8 0").k(dim(0.85).during(0.44, 0.94)),
        p(SLASH).slash(),
    ],
);

const MAIL: Spec = once(
    0.9,
    &[
        p("R3 5.5 18 13 2"),
        p("M3.5 7L12 13l8.5-6").k(grow(0.0, -1.75, 12.0, 6.5)),
    ],
);

const CALENDAR: Spec = once(
    0.9,
    &[
        p("R3.5 5 17 15.5 2"),
        p("M3.5 10h17M8 3v4M16 3v4"),
        p("M8 13.8h.01M12 13.8h.01M16 13.8h.01M8 17h.01M12 17h.01")
            .k(grow(0.0, -2.0, 12.0, 15.4).on(Spin)),
    ],
);

const CART: Spec = once(
    0.9,
    &[
        p("M2.5 4h2.2L7 15.2a1.5 1.5 0 0 0 1.5 1.3h8.3a1.5 1.5 0 0 0 1.5-1.2L20 8H5.5")
            .k(slide(2.5, 0.0).on(Wave)),
        p("O9.5 20 1.2").k(slide(2.5, 0.0).on(Wave)),
        p("O16.500 20 1.2").k(slide(2.5, 0.0).on(Wave)),
    ],
);

const TRUCK: Spec = once(
    1.0,
    &[
        p("M5 16.5H3.5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1v9.5H9")
            .k(slide(9.0, 0.0).on(Through).and_fade(1.0)),
        p("M13.5 9.5h4l3.5 3.8v2.2a1 1 0 0 1-1 1h-1M13.5 16.500H15")
            .k(slide(9.0, 0.0).on(Through).and_fade(1.0)),
        p("O7 17 2").k(slide(9.0, 0.0).on(Through).and_fade(1.0)),
        p("O17 17 2").k(slide(9.0, 0.0).on(Through).and_fade(1.0)),
    ],
);

const CHART: Spec = once(
    1.0,
    &[
        p("M4 4v14.5A1.5 1.5 0 0 0 5.5 20H20"),
        p("M7.5 15l3.5-4.5 3 3 5-6.5").draws(0.0, 1.0),
    ],
);

const REFRESH: Spec = once(
    0.8,
    &[
        p("M19.5 9.5A8 8 0 0 0 5 8.5M5 4v4.5h4.5").k(turn(180.0, 12.0, 12.0).on(Spin)),
        p("M4.5 14.5A8 8 0 0 0 19 15.5M19 20v-4.5h-4.500").k(turn(180.0, 12.0, 12.0).on(Spin)),
    ],
);

const PLAY_PAUSE: Spec = two(
    0.5,
    true,
    &[
        p("M8 5.5L13 8.75V15.25L8 18.5z")
            .filled()
            .morph("M7 5.5L10 5.500V18.500L7 18.500z")
            .k(grow(0.14, 0.14, 12.0, 12.0)),
        p("M13 8.75L18 12V12L13 15.25z")
            .filled()
            .morph("M14 5.500L17 5.500V18.500L14 18.500z")
            .k(grow(0.14, 0.14, 12.0, 12.0)),
    ],
);

const MIC: Spec = two(
    0.8,
    true,
    &[
        p("R9 3.5 6 11 3").k(grow(0.14, 0.14, 12.0, 9.0).on(Beat)),
        p("M5.5 11.5a6.5 6.500 0 0 0 13 0M12 18v3M8.500 21h7"),
        p(SLASH).slash(),
    ],
);

const VOLUME: Spec = two(
    0.9,
    true,
    &[
        p("M3.5 9.500H7l5-4.500v14l-5-4.500H3.500z"),
        p("M15.5 9a4.5 4.5 0 0 1 0 6")
            .k(dim(0.9).during(0.0, 0.65))
            .alt(HIDDEN),
        p("M18 6.5a8.5 8.5 0 0 1 0 11")
            .k(dim(0.9).during(0.3, 0.95))
            .alt(HIDDEN),
        p("M15.5 9.500l5 5M20.500 9.500l-5 5").slash(),
    ],
);

const SEND: Spec = once(
    1.0,
    &[p("M21 3.5L3 10.5l7.5 3 3 7.5z M10.5 13.500L21 3.500")
        .k(slide(10.0, -10.0).on(Through).and_fade(1.0))],
);

const STAR: Spec = two(
    0.8,
    true,
    &[
        p(STAR_SHAPE).k(grow(0.16, 0.16, 12.0, 12.2).on(Beat)),
        p(STAR_SHAPE)
            .filled()
            .only_alt()
            .k(grow(0.16, 0.16, 12.0, 12.2).on(Beat)),
    ],
);

const PIN: Spec = once(0.9, &[
    p("M12 18.5c-4.3-4.2-6.5-7.400-6.500-10.500a6.500 6.500 0 0 1 13 0c0 3.100-2.200 6.300-6.500 10.500z").k(slide(0.0, -4.0).on(Beat)),
    p("O12 8 2.3").k(slide(0.0, -4.0).on(Beat)),
    p("M8.500 21.500h7").k(grow(-0.45, 0.0, 12.0, 21.500).on(Beat)),
]);

const CHECK: Spec = once(
    0.9,
    &[
        p(CIRCLE).draws(0.0, 0.55),
        p("M8 12.3l2.8 2.8L16.2 9.5").draws(0.45, 0.85),
    ],
);

const CLOSE: Spec = once(
    0.6,
    &[
        p("M6.5 6.5l11 11").draws(0.0, 0.5),
        p("M17.5 6.5l-11 11").draws(0.4, 0.9),
    ],
);

const MENU_CLOSE: Spec = two(
    0.6,
    true,
    &[
        p("M4 7h16").k(slide(2.5, 0.0).during(0.0, 0.7)).alt(Pose {
            turn: 45.0,
            dy: 5.0,
            sx: 0.85,
            pivot: (12.0, 7.0),
            ..REST
        }),
        p("M4 12h16")
            .k(slide(-2.5, 0.0).during(0.15, 0.85))
            .alt(Pose {
                opacity: 0.0,
                sx: 0.2,
                ..REST
            }),
        p("M4 17h16").k(slide(2.5, 0.0).during(0.3, 1.0)).alt(Pose {
            turn: -45.0,
            dy: -5.0,
            sx: 0.85,
            pivot: (12.0, 17.0),
            ..REST
        }),
    ],
);

const PLUS_MINUS: Spec = two(
    0.7,
    true,
    &[
        p("M12 5v14")
            .k(turn(180.0, 12.0, 12.0).on(Spin))
            .alt(Pose { turn: 90.0, ..REST }),
        p("M5 12h14").k(turn(180.0, 12.0, 12.0).on(Spin)).alt(Pose {
            turn: 180.0,
            ..REST
        }),
    ],
);

const SORT: Spec = once(
    0.8,
    &[
        p("M8 19V5M4.5 8.5L8 5l3.5 3.5").k(slide(0.0, -2.8)),
        p("M16 5v14M12.5 15.5L16 19l3.5-3.500").k(slide(0.0, 2.8)),
    ],
);

const FILTER: Spec = once(
    0.9,
    &[
        p("M4 8h3M12.200 8H20M4 16h7.800M17 16h3").k(dim(0.7)),
        p("O9.600 8 2.600").k(slide(6.0, 0.0)),
        p("O14.400 16 2.600").k(slide(-6.0, 0.0)),
    ],
);

const LINK: Spec = once(
    0.8,
    &[
        p("M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1 1").k(slide(2.0, -2.0)),
        p("M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1-1").k(slide(-2.0, 2.0)),
    ],
);

const COPY: Spec = once(
    0.8,
    &[
        p(
            "M15.5 6V5A1.5 1.5 0 0 0 14 3.500H5A1.500 1.500 0 0 0 3.500 5v9A1.500 1.500 0 0 0 5 15.500h1",
        ),
        p("R8.500 8.500 12 12 1.500").k(slide(-3.5, -3.5)),
    ],
);

const PENCIL: Spec = once(1.0, &[
    p("M4 18l1-4.5L15 3.500a2.100 2.100 0 0 1 3 0l1 1a2.100 2.100 0 0 1 0 3L9 17.500z M13 5.500l4 4").k(slide(3.0, 0.0).on(Swing)),
    p("M9 21h11").draws(0.0, 0.8),
]);

const CAMERA: Spec = once(
    0.6,
    &[
        p(
            "M4.5 8H7.500l1.500-2.500h6L16.500 8h3A1.500 1.500 0 0 1 21 9.500V18a1.500 1.500 0 0 1-1.500 1.500h-15A1.500 1.500 0 0 1 3 18V9.500A1.500 1.500 0 0 1 4.500 8z",
        ),
        p("O12 13.500 3.600").k(grow(-0.45, -0.45, 12.0, 13.5)),
        p("M18 11h.01").k(grow(1.6, 1.6, 18.0, 11.0).on(Beat)),
    ],
);

const CLOCK: Spec = once(
    1.2,
    &[
        p(CIRCLE),
        p("M12 12V7").k(turn(360.0, 12.0, 12.0).on(Spin)),
        p("M12 12l3.500 2"),
    ],
);

const HOURGLASS: Spec = once(0.9, &[
    p("M6.5 3.500h11M6.500 20.500h11M8 3.500v3c0 2 4 3.500 4 5.500s-4 3.500-4 5.500v3M16 3.500v3c0 2-4 3.500-4 5.500s4 3.500 4 5.500v3").k(turn(180.0, 12.0, 12.0).on(Spin)),
]);

const KEY: Spec = once(
    0.9,
    &[
        p("O8 15 4.500").k(turn(-28.0, 8.0, 15.0).on(Swing)),
        p("M11.200 11.800L20 3M16.500 6.500L19 9M14 9l2 2").k(turn(-28.0, 8.0, 15.0).on(Swing)),
    ],
);

const FLAG: Spec = once(1.1, &[
    p("M5 21V3.500"),
    p("M5 5c2.500-1.500 4.800-.700 7 0s4.500 1.200 7 0v9c-2.500 1.200-4.800.700-7 0s-4.500-1.500-7 0").k(grow(-0.14, 0.1, 5.0, 9.5).on(Swing)),
]);

const GIFT: Spec = once(0.9, &[
    p("M5 11.500V19a1.500 1.500 0 0 0 1.500 1.500h11A1.500 1.500 0 0 0 19 19v-7.500"),
    p("M12 11.500v9"),
    p("R3.500 7.500 17 4 1").k(turn(-9.0, 12.0, 8.0).and_slide(0.0, -3.0)),
    p("M12 7.500C10.800 4.800 9.500 3.500 8.200 3.800S6.800 6.500 12 7.500c5.200-1 5.100-3.400 3.800-3.700S13.200 4.800 12 7.500z").k(turn(-9.0, 12.0, 8.0).and_slide(0.0, -3.0)),
]);

const ROCKET: Spec = once(0.9, &[
    p("M12 2.500c3.200 2.500 4.500 5.800 4.200 9.800L15.500 16h-7l-.700-3.700C7.500 8.300 8.800 5 12 2.500z").k(slide(1.2, 0.0).on(Swing)),
    p("M8 11.500l-3 3v4l3.700-2.800M16 11.500l3 3v4l-3.700-2.800").k(slide(1.2, 0.0).on(Swing)),
    p("O12 9.500 1.800").k(slide(1.2, 0.0).on(Swing)),
    p("M10 18.500c0 1.500 2 3.500 2 3.500s2-2 2-3.500").k(grow(0.0, 0.7, 12.0, 18.0).on(Beat)),
]);

const COFFEE: Spec = once(
    1.4,
    &[
        p("M4.500 10h12v5.500a4.500 4.500 0 0 1-4.500 4.500H9a4.500 4.500 0 0 1-4.500-4.500z"),
        p("M16.500 11.500h.800a2.700 2.700 0 0 1 0 5.400h-1.100"),
        p("M7.500 3c-1 1.300 1 2.700 0 4")
            .k(slide(0.0, -2.5).on(Through).and_fade(1.0).during(0.0, 0.7)),
        p("M10.500 3c-1 1.300 1 2.700 0 4").k(slide(0.0, -2.5)
            .on(Through)
            .and_fade(1.0)
            .during(0.15, 0.85)),
        p("M13.500 3c-1 1.300 1 2.700 0 4")
            .k(slide(0.0, -2.5).on(Through).and_fade(1.0).during(0.3, 1.0)),
    ],
);

const PLUG: Spec = once(
    0.8,
    &[
        p("M9.500 8H8a4 4 0 0 0 0 8h1.500z M9.500 10h3M9.500 14h3M4 12H1.500").k(slide(2.0, 0.0)),
        p("M15.500 8H17a4 4 0 0 1 0 8h-1.500z M21 12h1.500").k(slide(-1.0, 0.0)),
    ],
);

const DATABASE: Spec = once(
    1.1,
    &[
        p("E12 5.500 7.500 2.500").k(slide(0.0, -1.5).during(0.3, 1.0)),
        p("M4.500 5.500v13c0 1.400 3.400 2.500 7.500 2.500s7.500-1.100 7.500-2.500v-13"),
        p("M4.500 14.500c0 1.400 3.400 2.500 7.500 2.500s7.500-1.100 7.500-2.500").draws(0.0, 0.4),
        p("M4.500 10c0 1.400 3.400 2.500 7.500 2.500s7.500-1.100 7.500-2.500").draws(0.3, 0.7),
    ],
);

const TERMINAL: Spec = once(
    1.0,
    &[
        p("R3 4.500 18 15 2"),
        p("M7 9l3 3-3 3"),
        p("M12.500 15H17").k(dim(1.0).on(Beat)),
    ],
);

const BRANCH: Spec = once(
    1.0,
    &[
        p("M7 8v8"),
        p("O7 5.500 2.400"),
        p("O7 18.500 2.400"),
        p("M17 10.400c0 4.200-4.200 4.200-7.800 6.200").draws(0.0, 0.6),
        p("O17 8 2.400").k(grow(0.35, 0.35, 17.0, 8.0).during(0.5, 1.0)),
    ],
);

const THUMB_UP: Spec = once(0.8, &[
    p("M7.500 10.500L11 3.500a2 2 0 0 1 2.500 2v4h5a1.800 1.800 0 0 1 1.800 2.100l-1.200 7a1.800 1.800 0 0 1-1.800 1.500H7.500z").k(turn(-18.0, 5.0, 17.0).and_slide(0.0, -1.0)),
    p("M7.500 10.500H4v9.600h3.500").k(turn(-18.0, 5.0, 17.0).and_slide(0.0, -1.0)),
]);

const THUMB_DOWN: Spec = once(0.8, &[
    p("M7.500 13.500L11 20.500a2 2 0 0 0 2.500-2v-4h5a1.800 1.800 0 0 0 1.800-2.100l-1.200-7a1.800 1.800 0 0 0-1.800-1.500H7.500z").k(turn(18.0, 5.0, 7.0).and_slide(0.0, 1.0)),
    p("M7.500 13.500H4V3.900h3.500").k(turn(18.0, 5.0, 7.0).and_slide(0.0, 1.0)),
]);

const WAND: Spec = once(
    1.0,
    &[
        p("M4 20L14.500 9.500M12.500 11.500l2 2").k(turn(14.0, 4.0, 20.0).on(Wave)),
        p("M18 3v5M15.500 5.500h5").k(grow(-0.8, -0.8, 18.0, 5.5).during(0.2, 0.8)),
        p("M9 3.500v3M7.500 5h3").k(grow(-0.8, -0.8, 9.0, 5.0).during(0.0, 0.6)),
        p("M19.500 12.500v3M18 14h3").k(grow(-0.8, -0.8, 19.5, 14.0).during(0.4, 1.0)),
    ],
);

const GLOBE: Spec = once(
    1.2,
    &[
        p(CIRCLE),
        p("M3.500 12h17"),
        p("E12 12 4 8.500").k(grow(-2.0, 0.0, 12.0, 12.0).on(Spin)),
    ],
);

const HEADPHONES: Spec = once(
    0.9,
    &[
        p("M4 15v-3a8 8 0 0 1 16 0v3"),
        p("M4 14h2a1.500 1.500 0 0 1 1.500 1.500v3A1.500 1.500 0 0 1 6 20a2 2 0 0 1-2-2z")
            .k(grow(0.22, 0.22, 5.5, 17.0).on(Beat)),
        p("M20 14h-2a1.500 1.500 0 0 0-1.500 1.500v3A1.500 1.500 0 0 0 18 20a2 2 0 0 0 2-2z")
            .k(grow(0.22, 0.22, 18.5, 17.0).on(Beat)),
    ],
);

const TAG: Spec = once(1.0, &[
    p("M3.500 11V4.500a1 1 0 0 1 1-1H11l9.200 9.200a1.500 1.500 0 0 1 0 2.100l-5.400 5.400a1.500 1.500 0 0 1-2.100 0z").k(turn(22.0, 8.0, 8.0).on(Swing)),
    p("O8 8 1.400").k(turn(22.0, 8.0, 8.0).on(Swing)),
]);

const BOOKMARK: Spec = two(
    0.7,
    true,
    &[
        p(BOOKMARK_SHAPE).k(slide(0.0, -2.5).on(Beat)),
        p(BOOKMARK_SHAPE)
            .filled()
            .only_alt()
            .k(slide(0.0, -2.5).on(Beat)),
    ],
);

const HOME: Spec = once(
    0.8,
    &[
        p("M3 11.500L12 4l9 7.500").k(slide(0.0, -2.2).on(Beat)),
        p("M5.500 9.500V19a1 1 0 0 0 1 1h11a1 1 0 0 0 1-1V9.500"),
        p("M10 20v-5.500h4V20"),
    ],
);

const USER: Spec = once(
    0.8,
    &[
        p("O12 8 4").k(slide(0.0, 1.8).on(Beat)),
        p("M4.500 20.500c.800-4 3.800-6 7.500-6s6.700 2 7.500 6"),
    ],
);

const MESSAGE: Spec = once(
    0.9,
    &[
        p(
            "M4 5.500A1.500 1.500 0 0 1 5.500 4h13A1.500 1.500 0 0 1 20 5.500v9a1.500 1.500 0 0 1-1.500 1.500H9l-5 4z",
        ),
        p("M8 10h.01").k(slide(0.0, -2.2).during(0.0, 0.5)),
        p("M12 10h.01").k(slide(0.0, -2.2).during(0.2, 0.7)),
        p("M16 10h.01").k(slide(0.0, -2.2).during(0.4, 0.9)),
    ],
);

const FOLDER: Spec = once(0.8, &[
    p("M3.500 18.500V6A1.500 1.500 0 0 1 5 4.500h4l2.500 2.500h7A1.500 1.500 0 0 1 20 8.500v2"),
    p("M3.500 19L6 11.500a1.500 1.500 0 0 1 1.400-1h13.100a1 1 0 0 1 1 1.300L19.200 18.500a1.500 1.500 0 0 1-1.400 1H4a.500.500 0 0 1-.500-.500z").k(grow(0.0, -0.3, 12.0, 19.5)),
]);

const BOLT: Spec = once(
    0.6,
    &[p("M13 3L5 13.500h5.500L10 21l8-10.500h-5.500z")
        .k(grow(0.14, 0.14, 12.0, 12.0).on(Beat).and_fade(0.6))],
);

const LIGHTBULB: Spec = once(
    0.8,
    &[
        p("M9.500 16.500c0-2-3-3.200-3-7a5.500 5.500 0 0 1 11 0c0 3.800-3 5-3 7z"),
        p("M9.500 19h5M10.500 21.500h3"),
        p("M2.500 9.500H4M20 9.500h1.500M4.500 3.500l1.200 1.200M19.500 3.500l-1.200 1.200")
            .k(dim(1.0).on(Beat)),
    ],
);

const COMPASS: Spec = once(
    1.0,
    &[
        p(CIRCLE),
        p("M15.800 8.200l-2.300 5.300-5.300 2.300 2.300-5.300z")
            .k(turn(75.0, 12.0, 12.0).on(Swing)),
    ],
);

const PHONE: Spec = once(1.0, &[
    p("M5.500 4H9l1.800 4.500-2.300 1.700a11 11 0 0 0 5.300 5.300l1.700-2.300L20 15v3.500a1.500 1.500 0 0 1-1.600 1.500C10.600 19.500 4.500 13.400 4 5.600A1.500 1.500 0 0 1 5.500 4z").k(turn(14.0, 11.0, 13.0).on(Swing)),
    p("M14.500 6a3.500 3.500 0 0 1 3.500 3.500").k(dim(1.0).on(Beat)),
    p("M14.500 2.500a7 7 0 0 1 7 7").k(dim(1.0).on(Beat).during(0.2, 1.0)),
]);

const THERMOMETER: Spec = once(
    1.0,
    &[
        p("M10 13.800V5.500a2 2 0 0 1 4 0v8.300a4 4 0 1 1-4 0z"),
        p("O12 17 1.500").filled(),
        p("M12 16V8").draws(0.0, 0.8),
    ],
);

const UMBRELLA: Spec = once(
    0.8,
    &[
        p("M3.500 12a8.500 8.500 0 0 1 17 0z").k(grow(-0.55, 0.12, 12.0, 8.0)),
        p("M12 12v6.500a2 2 0 0 1-4 0M12 3.500V2"),
    ],
);

const TROPHY: Spec = once(
    0.8,
    &[
        p("M7 4h10v5a5 5 0 0 1-10 0z").k(slide(0.0, -2.5).on(Beat)),
        p("M7 6H4v1.500A3.500 3.500 0 0 0 7.500 11M17 6h3v1.500a3.500 3.500 0 0 1-3.500 3.500")
            .k(slide(0.0, -2.5).on(Beat)),
        p("M12 14v3.500").k(slide(0.0, -2.5).on(Beat)),
        p("M9.500 17.500h5M8.500 20.500h7M9.500 17.500v3M14.500 17.500v3"),
    ],
);

const TARGET: Spec = once(
    0.9,
    &[
        p(CIRCLE).k(grow(0.12, 0.12, 12.0, 12.0).during(0.4, 1.0)),
        p("O12 12 4.500").k(grow(0.22, 0.22, 12.0, 12.0).during(0.2, 0.8)),
        p("O12 12 1.200")
            .filled()
            .k(grow(0.8, 0.8, 12.0, 12.0).during(0.0, 0.6)),
    ],
);

pub(super) fn spec(glyph: Glyph) -> &'static Spec {
    match glyph {
        Glyph::Bell => &BELL,
        Glyph::Trash => &TRASH,
        Glyph::Gear => &GEAR,
        Glyph::Heart => &HEART,
        Glyph::Download => &DOWNLOAD,
        Glyph::Upload => &UPLOAD,
        Glyph::Eye => &EYE,
        Glyph::Lock => &LOCK,
        Glyph::Search => &SEARCH,
        Glyph::Sun => &SUN,
        Glyph::Moon => &MOON,
        Glyph::Cloud => &CLOUD,
        Glyph::Battery => &BATTERY,
        Glyph::Wifi => &WIFI,
        Glyph::Mail => &MAIL,
        Glyph::Calendar => &CALENDAR,
        Glyph::Cart => &CART,
        Glyph::Truck => &TRUCK,
        Glyph::Chart => &CHART,
        Glyph::Refresh => &REFRESH,
        Glyph::PlayPause => &PLAY_PAUSE,
        Glyph::Mic => &MIC,
        Glyph::Volume => &VOLUME,
        Glyph::Send => &SEND,
        Glyph::Star => &STAR,
        Glyph::Pin => &PIN,
        Glyph::Check => &CHECK,
        Glyph::Close => &CLOSE,
        Glyph::MenuClose => &MENU_CLOSE,
        Glyph::PlusMinus => &PLUS_MINUS,
        Glyph::Sort => &SORT,
        Glyph::Filter => &FILTER,
        Glyph::Link => &LINK,
        Glyph::Copy => &COPY,
        Glyph::Pencil => &PENCIL,
        Glyph::Camera => &CAMERA,
        Glyph::Clock => &CLOCK,
        Glyph::Hourglass => &HOURGLASS,
        Glyph::Key => &KEY,
        Glyph::Flag => &FLAG,
        Glyph::Gift => &GIFT,
        Glyph::Rocket => &ROCKET,
        Glyph::Coffee => &COFFEE,
        Glyph::Plug => &PLUG,
        Glyph::Database => &DATABASE,
        Glyph::Terminal => &TERMINAL,
        Glyph::Branch => &BRANCH,
        Glyph::ThumbUp => &THUMB_UP,
        Glyph::ThumbDown => &THUMB_DOWN,
        Glyph::Wand => &WAND,
        Glyph::Globe => &GLOBE,
        Glyph::Headphones => &HEADPHONES,
        Glyph::Tag => &TAG,
        Glyph::Bookmark => &BOOKMARK,
        Glyph::Home => &HOME,
        Glyph::User => &USER,
        Glyph::Message => &MESSAGE,
        Glyph::Folder => &FOLDER,
        Glyph::Bolt => &BOLT,
        Glyph::Lightbulb => &LIGHTBULB,
        Glyph::Compass => &COMPASS,
        Glyph::Phone => &PHONE,
        Glyph::Thermometer => &THERMOMETER,
        Glyph::Umbrella => &UMBRELLA,
        Glyph::Trophy => &TROPHY,
        Glyph::Target => &TARGET,
    }
}
