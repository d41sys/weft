//! Things earned and vouched for: the mark of a verified name ([`VerifiedMark`]), a level
//! ([`LevelBadge`]), a medal ([`AchievementMedal`]), a seal ([`Seal`]) and a rubber stamp
//! ([`StampMark`]).

use std::f32::consts::{PI, TAU};

use weft::motion::Motion;
use weft::{
    Align, Builtin, Cap, Color, ColorExt, Cx, El, Join, Key, Path, Point, Rect, Role, Transition,
    col, el, icon, path, row, text,
};

use crate::choice::Tone;
use crate::color_picker::Hsv;
use crate::look::{drawn_check, gentle, mark_enter, scaled, solid_fill, tone_color, tone_ink};

fn at(c: f32, r: f32, angle: f32) -> Point {
    Point::new(c + r * angle.cos(), c + r * angle.sin())
}

/// A round edge of `bumps` swellings about `(c, c)`, from radius `r` out to about `r + out`.
fn scallop(c: f32, r: f32, bumps: u32, out: f32) -> Path {
    let step = TAU / bumps as f32;
    let mut p = Path::new();
    p.move_to(at(c, r, -PI / 2.0));
    for i in 0..bumps {
        let a = -PI / 2.0 + step * i as f32;
        p.quad_to(at(c, r + 2.0 * out, a + step / 2.0), at(c, r, a + step));
    }
    p.close();
    p
}

/// A star of five points about `(c, c)`.
fn star(c: f32, r: f32) -> Path {
    let mut p = Path::new();
    for i in 0..10 {
        let q = at(
            c,
            if i % 2 == 0 { r } else { r * 0.46 },
            -PI / 2.0 + PI / 5.0 * i as f32,
        );
        if i == 0 {
            p.move_to(q);
        } else {
            p.line_to(q);
        }
    }
    p.close();
    p
}

/// A drawing over a square of `view` units, `size` px on screen.
fn layer<S>(shape: Path, view: f32, size: f32) -> El<S> {
    path(shape)
        .view_box(Rect::new(0.0, 0.0, view, view))
        .absolute()
        .left(0.0)
        .top(0.0)
        .size(size, size)
        .a11y_hidden(true)
}

fn side(px: f32, lo: f32, hi: f32, or: f32) -> f32 {
    if px.is_finite() { px.clamp(lo, hi) } else { or }
}

// ---- Verified ----

/// The small scalloped mark that says a name was checked.
pub struct VerifiedMark {
    key: Key,
    label: String,
    size: Option<f32>,
    tone: Tone,
}

impl VerifiedMark {
    /// The mark, which tools hear and a pointer reads as `label` ("Verified").
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> VerifiedMark {
        VerifiedMark {
            key: key.into(),
            label: label.into(),
            size: None,
            tone: Tone::Accent,
        }
    }

    /// Its side in px, `10..=128`; by default 16 at the theme's text size.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = Some(px.clamp(10.0, 128.0));
        }
        self
    }

    /// Its colour.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Builds the mark. Where it comes after the first frame, its check is drawn.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let s = self.size.unwrap_or_else(|| scaled(t, 16.0));
        let fill = solid_fill(t, self.tone);
        let k = self.key.clone();
        el().key(self.key)
            .role(Role::Image)
            .label(self.label.clone())
            .tooltip(self.label)
            .size(s, s)
            .shrink(0.0)
            .enter(mark_enter())
            .child(layer(scallop(12.0, 10.0, 10, 1.6), 24.0, s).path_fill(fill))
            .child(
                el().absolute()
                    .left(s * 0.18)
                    .top(s * 0.18)
                    .child(drawn_check(
                        t,
                        format!("{k}:check"),
                        s * 0.64,
                        crate::look::ink_on_fill(fill),
                    )),
            )
    }
}

// ---- A level ----

/// A level in a six-sided shield, with the way to the next one drawn round its edge.
pub struct LevelBadge {
    key: Key,
    label: String,
    level: u32,
    progress: Option<f32>,
    size: f32,
    tone: Tone,
}

impl LevelBadge {
    /// Level `level`, which tools hear as `label` ("Level 7").
    pub fn new(key: impl Into<Key>, label: impl Into<String>, level: u32) -> LevelBadge {
        LevelBadge {
            key: key.into(),
            label: label.into(),
            level,
            progress: None,
            size: 48.0,
            tone: Tone::Accent,
        }
    }

    /// How far to the next level, `0..=1`.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = Some(side(progress, 0.0, 1.0, 0.0));
        self
    }

    /// Its side in px, `24..=256`.
    pub fn size(mut self, px: f32) -> Self {
        self.size = side(px, 24.0, 256.0, self.size);
        self
    }

    /// Its colour.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Builds the badge.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let s = self.size;
        let k = self.key.clone();
        let ink = solid_fill(t, self.tone);
        let hexagon = |r: f32| {
            let mut p = Path::new();
            for i in 0..6 {
                let q = at(24.0, r, -PI / 2.0 + PI / 3.0 * i as f32);
                if i == 0 {
                    p.move_to(q);
                } else {
                    p.line_to(q);
                }
            }
            p.close();
            p
        };
        let digits = cx.number(f64::from(self.level), 0);
        // The figures narrow with their count, so four stand as clear of the edges as two.
        let font = s * 0.34 * (2.6 / (digits.chars().count() as f32).max(2.6));
        let mut root = el()
            .key(self.key)
            .role(Role::Image)
            .label(self.label)
            .size(s, s)
            .shrink(0.0)
            .child(
                layer(hexagon(18.0), 48.0, s)
                    .path_fill(ink)
                    .path_round_corners(s / 14.0),
            );
        if let Some(p) = self.progress {
            root = root
                .value_text(cx.percent(f64::from(p), 0))
                .child(
                    layer(hexagon(22.5), 48.0, s)
                        .path_stroke(c.line, 2.5)
                        .stroke_join(Join::Round),
                )
                .child(
                    layer(hexagon(22.5), 48.0, s)
                        .key(format!("{k}:progress"))
                        .path_stroke(ink, 2.5)
                        .stroke_cap(Cap::Round)
                        .stroke_join(Join::Round)
                        .trim(0.0, p)
                        .animate(gentle(t)),
                );
        }
        root.child(
            el().absolute()
                .left(0.0)
                .top(0.0)
                .size(s, s)
                .center()
                .child(
                    text(digits)
                        .font_size(font)
                        .weight(t.text.weight.bold)
                        .color(crate::look::ink_on_fill(ink))
                        .tabular_nums()
                        .wrap(false)
                        .a11y_hidden(true),
                ),
        )
    }
}

// ---- Medals ----

/// What a medal is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metal {
    /// Warm brown.
    Bronze,
    /// Cool grey.
    Silver,
    /// Yellow.
    Gold,
    /// Pale blue white.
    Platinum,
}

impl Metal {
    /// Every metal, the least first.
    pub const ALL: [Metal; 4] = [Metal::Bronze, Metal::Silver, Metal::Gold, Metal::Platinum];

    /// Its light, its body and its shade: the same in light and dark.
    fn tints(self) -> (Color, Color, Color) {
        let (h, s, v): (f32, f32, f32) = match self {
            Metal::Bronze => (26.0, 0.62, 0.80),
            Metal::Silver => (215.0, 0.10, 0.80),
            Metal::Gold => (44.0, 0.78, 0.96),
            Metal::Platinum => (195.0, 0.22, 0.92),
        };
        let hsv = |s: f32, v: f32| Hsv::new(h, s, v, 1.0).to_color();
        (
            hsv(s * 0.45, (v * 1.18).min(1.0)),
            hsv(s, v),
            hsv((s * 1.25).min(1.0), v * 0.66),
        )
    }
}

/// The words of an [`AchievementMedal`].
#[derive(Clone, Debug)]
pub struct MedalLabels {
    /// Said of a medal that was earned ("Earned").
    pub earned: String,
    /// Said of one that was not ("Locked").
    pub locked: String,
}

/// A medal on its ribbon, with its name under it: locked until earned, and thrown about with
/// sparks when it is.
pub struct AchievementMedal {
    key: Key,
    title: String,
    caption: String,
    metal: Metal,
    earned: bool,
    celebrate: bool,
    size: f32,
    labels: MedalLabels,
}

impl AchievementMedal {
    /// A locked medal called `title`.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        metal: Metal,
        labels: MedalLabels,
    ) -> AchievementMedal {
        AchievementMedal {
            key: key.into(),
            title: title.into(),
            caption: String::new(),
            metal,
            earned: false,
            celebrate: false,
            size: 72.0,
            labels,
        }
    }

    /// A line under the name: how to earn it, or when it was.
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = words.into();
        self
    }

    /// Whether it was earned.
    pub fn earned(mut self, on: bool) -> Self {
        self.earned = on;
        self
    }

    /// Sparks round an earned medal: they fly out when this turns on and fade when it turns
    /// off, which the app does a moment later.
    pub fn celebrate(mut self, on: bool) -> Self {
        self.celebrate = on;
        self
    }

    /// The width of the medal's disc in px, `32..=256`.
    pub fn size(mut self, px: f32) -> Self {
        self.size = side(px, 32.0, 256.0, self.size);
        self
    }

    /// Builds the medal.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let s = self.size;
        let k = self.key.clone();
        let (light, body, shade) = if self.earned {
            self.metal.tints()
        } else {
            (c.sunken, c.line, c.line_strong)
        };
        let ribbon = if self.earned {
            (c.accent, c.accent.mix(Color::BLACK, 0.25))
        } else {
            (c.line_strong, c.line)
        };
        // Two tails behind the top of the disc, in a 64 x 76 space with the disc low.
        let h = s * 1.2;
        let tail = |points: [(f32, f32); 4], ink: Color| {
            let mut p = Path::new();
            p.move_to(Point::new(points[0].0, points[0].1));
            for &(x, y) in &points[1..] {
                p.line_to(Point::new(x, y));
            }
            p.close();
            path(p)
                .view_box(Rect::new(0.0, 0.0, 60.0, 72.0))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(s, h)
                .path_fill(ink)
                .a11y_hidden(true)
        };
        let d = s;
        let disc = el()
            .key(format!("{k}:disc:{}", self.earned))
            .absolute()
            .left(0.0)
            .top(h - d)
            .size(d, d)
            .enter(mark_enter())
            .child(layer(scallop(32.0, 28.0, 24, 1.4), 64.0, d).path_fill(shade))
            .child(layer(Path::circle(Point::new(32.0, 32.0), 26.0), 64.0, d).path_fill(body))
            .child(
                layer(Path::circle(Point::new(32.0, 32.0), 20.0), 64.0, d)
                    .path_fill(light)
                    .path_stroke(shade, 1.2),
            );
        let disc = if self.earned {
            disc.child(layer(star(32.0, 12.5), 64.0, d).path_fill(shade))
        } else {
            disc.child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(d, d)
                    .center()
                    .child(
                        icon(Builtin::KeyRound)
                            .size(d * 0.28)
                            .color(c.text_muted)
                            .el(),
                    ),
            )
        };
        let mut art = el()
            .size(s, h)
            .shrink(0.0)
            .dir(weft::Direction::Ltr)
            .child(tail(
                [(12.0, 0.0), (26.0, 0.0), (36.0, 30.0), (22.0, 34.0)],
                ribbon.0,
            ))
            .child(tail(
                [(48.0, 0.0), (34.0, 0.0), (24.0, 30.0), (38.0, 34.0)],
                ribbon.1,
            ))
            .child(disc);
        if self.earned && self.celebrate && !cx.reduced_motion() {
            let (mx, my) = (s / 2.0, h - d / 2.0);
            for i in 0..12 {
                let angle = TAU * i as f32 / 12.0;
                let reach = d * if i % 2 == 0 { 0.74 } else { 0.62 };
                let (dx, dy) = (angle.cos() * reach, angle.sin() * reach);
                let dot = if i % 2 == 0 { 5.0 } else { 4.0 };
                art = art.child(
                    el().key(format!("{k}:spark:{i}"))
                        .absolute()
                        .left(mx + dx - dot / 2.0)
                        .top(my + dy - dot / 2.0)
                        .size(dot, dot)
                        .radius(dot / 2.0)
                        .fill(if i % 2 == 0 { body } else { c.accent })
                        .a11y_hidden(true)
                        .enter(
                            Transition::fade(Motion::spring_bouncy(0.45, 0.2))
                                .offset(-dx * 0.75, -dy * 0.75)
                                .scale(0.4),
                        )
                        .exit(
                            Transition::fade(gentle(t))
                                .offset(dx * 0.25, dy * 0.25)
                                .scale(0.4),
                        ),
                );
            }
        }
        let state = if self.earned {
            &self.labels.earned
        } else {
            &self.labels.locked
        };
        let name = cx.format(
            weft::strings::key::LABEL_STATUS,
            &[("label", &self.title), ("status", state)],
        );
        col()
            .key(self.key)
            .role(Role::Image)
            .label(name)
            .value_text(self.caption.clone())
            .shrink(0.0)
            .w(scaled(t, 112.0).max(s))
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(art)
            .child(
                col()
                    .w_full()
                    .align(Align::Center)
                    .gap(1.0)
                    .child(
                        text(self.title)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(if self.earned {
                                c.text_strong
                            } else {
                                c.text_muted
                            })
                            .text_align(weft::TextAlign::Center)
                            .max_lines(2),
                    )
                    .child(
                        text(self.caption)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .text_align(weft::TextAlign::Center)
                            .max_lines(2),
                    ),
            )
    }
}

// ---- A seal ----

/// A round seal with a toothed edge, for something certified: a name, and a line under it.
pub struct Seal {
    key: Key,
    title: String,
    caption: String,
    size: f32,
    tone: Tone,
}

impl Seal {
    /// A seal saying `title` ("Certified").
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> Seal {
        Seal {
            key: key.into(),
            title: title.into(),
            caption: String::new(),
            size: 112.0,
            tone: Tone::Accent,
        }
    }

    /// A shorter line under the name: a year, a number.
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = words.into();
        self
    }

    /// Its side in px, `64..=512`.
    pub fn size(mut self, px: f32) -> Self {
        self.size = side(px, 64.0, 512.0, self.size);
        self
    }

    /// Its colour.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Builds the seal.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let s = self.size;
        let ink = tone_color(t, self.tone);
        let words = tone_ink(t, self.tone);
        let ring = |r: f32| Path::circle(Point::new(50.0, 50.0), r);
        let mut middle = col()
            .absolute()
            .left(s * 0.2)
            .top(0.0)
            .size(s * 0.6, s)
            .center()
            .gap(s * 0.02)
            .child(
                path(star(8.0, 8.0))
                    .view_box(Rect::new(0.0, 0.0, 16.0, 16.0))
                    .size(s * 0.11, s * 0.11)
                    .path_fill(ink)
                    .a11y_hidden(true),
            )
            .child(
                text(self.title.to_uppercase())
                    .font_size(s * 0.105)
                    .weight(t.text.weight.bold)
                    .color(words)
                    .text_align(weft::TextAlign::Center)
                    .max_lines(2)
                    .a11y_hidden(true),
            );
        if !self.caption.is_empty() {
            middle = middle.child(
                text(self.caption.clone())
                    .font_size(s * 0.085)
                    .color(words)
                    .wrap(false)
                    .max_lines(1)
                    .a11y_hidden(true),
            );
        }
        el().key(self.key)
            .role(Role::Image)
            .label(self.title)
            .value_text(self.caption)
            .size(s, s)
            .shrink(0.0)
            .child(layer(scallop(50.0, 46.5, 36, 1.6), 100.0, s).path_fill(ink.with_alpha(0.14)))
            .child(layer(scallop(50.0, 46.5, 36, 1.6), 100.0, s).path_stroke(ink, 1.4))
            .child(layer(ring(41.0), 100.0, s).path_stroke(ink, 0.9))
            .child(
                layer(ring(37.0), 100.0, s)
                    .path_stroke(ink, 1.1)
                    .stroke_cap(Cap::Round)
                    .stroke_dash([0.01, 4.3]),
            )
            .child(middle)
    }
}

// ---- A stamp ----

/// A rubber stamp pressed askew over a page: a word or two, and a line under it.
pub struct StampMark {
    key: Key,
    words: String,
    caption: String,
    tone: Tone,
    angle: f32,
    struck: u64,
}

impl StampMark {
    /// The stamp of `words` ("Paid").
    pub fn new(key: impl Into<Key>, words: impl Into<String>) -> StampMark {
        StampMark {
            key: key.into(),
            words: words.into(),
            caption: String::new(),
            tone: Tone::Danger,
            angle: -8.0,
            struck: 0,
        }
    }

    /// A smaller line under the words: a date, a name.
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = words.into();
        self
    }

    /// Its ink.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// How askew it sits, in degrees, `-45..=45`.
    pub fn angle(mut self, degrees: f32) -> Self {
        self.angle = side(degrees, -45.0, 45.0, self.angle);
        self
    }

    /// A new number brings it down again with a knock.
    pub fn struck(mut self, run: u64) -> Self {
        self.struck = run;
        self
    }

    /// Builds the stamp.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let ink = tone_color(t, self.tone);
        let k = self.key.clone();
        let mut inside = col()
            .align(Align::Center)
            .pad_xy(12.0, 4.0)
            .radius(3.0)
            .border(1.0, ink)
            .child(
                text(self.words.to_uppercase())
                    .font_size(t.text.lg.size)
                    .weight(t.text.weight.bold)
                    .color(ink)
                    .wrap(false),
            );
        if !self.caption.is_empty() {
            inside = inside.child(
                text(self.caption.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(ink)
                    .wrap(false),
            );
        }
        let face = col()
            .key(format!("{k}:face:{}", self.struck))
            .pad(3.0)
            .radius(6.0)
            .border(2.5, ink)
            .opacity(0.9)
            .rotate(self.angle)
            .enter(
                Transition::fade(Motion::spring_bouncy(0.28, 0.45))
                    .scale(1.9)
                    .turn(-10.0),
            )
            .child(inside);
        row()
            .key(self.key)
            .role(Role::Image)
            .label(self.words)
            .value_text(self.caption)
            .shrink(0.0)
            // Room for the corners a turned box reaches into.
            .pad_xy(6.0, 12.0)
            .child(face)
    }
}
