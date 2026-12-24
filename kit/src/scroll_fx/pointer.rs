//! Things that answer the pointer. A move runs the view only when what is drawn changes, and
//! the decorations ([`Magnetic`], [`CursorSpotlight`], [`CursorSparks`], [`CursorFollower`],
//! [`ImageTrail`]) are not there under reduced motion: what they wrap is all of the content.

use std::rc::Rc;
use std::sync::LazyLock;

use weft::motion::Motion;
use weft::{
    Act, Align, BlendMode, Color, ColorExt, Cursor, Cx, DragPhase, El, ImageFit, Key, KeyEvent,
    Live, Picture, Role, Shader, TextAlign, Theme, Transition, col, el, image, row, shader, text,
};

use crate::dissolves::{DissolveWay, dissolver};
use crate::look::{Action, popover_enter, popover_exit, pressable, quick, scaled, snappy};
use crate::scroll_fx::{finite, length};

/// Where the pointer is over a part, in px from its top left corner. Keep one per part.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerSpot {
    at: Option<(f32, f32)>,
    size: (f32, f32),
}

impl PointerSpot {
    /// The point, while the pointer (or the keyboard's lens) is there.
    pub fn at(&self) -> Option<(f32, f32)> {
        self.at
    }
}

/// Keeps in `get` where the pointer is over `area`, to the nearest `grain` px.
fn follow<S: 'static>(area: El<S>, get: fn(&mut S) -> &mut PointerSpot, grain: f32) -> El<S> {
    area.on_pointer_move_with(move |s, a, p| {
        let near = |v: f32| (finite(v) / grain).round() * grain;
        let next = Some((near(p.x), near(p.y)));
        let size = a.box_size().map(|z| (z.w, z.h));
        let spot = get(s);
        let size = size.unwrap_or(spot.size);
        if spot.at == next && spot.size == size {
            a.view_unchanged();
        } else {
            (spot.at, spot.size) = (next, size);
        }
    })
    .on_hover_with(move |s, a, on| {
        if on || get(s).at.take().is_none() {
            a.view_unchanged();
        }
    })
}

/// A layer over the whole of a box that takes no press and that tools do not hear.
fn layer<S>() -> El<S> {
    el().absolute()
        .left(0.0)
        .top(0.0)
        .right(0.0)
        .bottom(0.0)
        .ignore_pointer()
        .a11y_hidden(true)
}

// ---------------------------------------------------------------------------
// Magnetic
// ---------------------------------------------------------------------------

/// Content that leans towards the pointer while it is near, and springs back when it leaves.
pub struct Magnetic<S> {
    key: Key,
    content: El<S>,
    spot: PointerSpot,
    get: fn(&mut S) -> &mut PointerSpot,
    reach: f32,
    strength: f32,
}

impl<S: 'static> Magnetic<S> {
    /// `content`, drawn to the pointer kept in `spot`.
    pub fn new(
        key: impl Into<Key>,
        content: El<S>,
        spot: &PointerSpot,
        get: fn(&mut S) -> &mut PointerSpot,
    ) -> Self {
        Magnetic {
            key: key.into(),
            content,
            spot: *spot,
            get,
            reach: 24.0,
            strength: 0.3,
        }
    }

    /// How far around the content the pointer is felt, px (24).
    pub fn reach(mut self, px: f32) -> Self {
        self.reach = length(px);
        self
    }

    /// The share of the way to the pointer it goes (0.3).
    pub fn strength(mut self, share: f32) -> Self {
        self.strength = finite(share).clamp(0.0, 1.0);
        self
    }

    /// Builds it. The room it feels the pointer in takes no room in the layout.
    pub fn build(self, cx: &Cx) -> El<S> {
        let still = cx.reduced_motion();
        let (mut x, mut y) = (0.0, 0.0);
        if let Some((px, py)) = self.spot.at
            && !still
        {
            let (w, h) = self.spot.size;
            x = ((px - w * 0.5) * self.strength).round();
            y = ((py - h * 0.5) * self.strength).round();
        }
        let area = row()
            .key(self.key)
            .pad(self.reach)
            .margin(-self.reach)
            .child(
                row()
                    .translate(x, y)
                    .animate(Motion::spring(260.0, 18.0))
                    .child(self.content),
            );
        // In a row of its own, so that a box that stretches its children does not move the
        // middle the lean is measured from.
        row().align(Align::Start).child(if still {
            area
        } else {
            follow(area, self.get, 2.0)
        })
    }
}

// ---------------------------------------------------------------------------
// CursorSpotlight and CursorFollower
// ---------------------------------------------------------------------------

/// A soft light that follows the pointer over a panel.
pub struct CursorSpotlight<S> {
    key: Key,
    content: El<S>,
    spot: PointerSpot,
    get: fn(&mut S) -> &mut PointerSpot,
    radius: f32,
}

impl<S: 'static> CursorSpotlight<S> {
    /// `content` lit where the pointer kept in `spot` is.
    pub fn new(
        key: impl Into<Key>,
        content: El<S>,
        spot: &PointerSpot,
        get: fn(&mut S) -> &mut PointerSpot,
    ) -> Self {
        CursorSpotlight {
            key: key.into(),
            content,
            spot: *spot,
            get,
            radius: 160.0,
        }
    }

    /// The radius of the light, px (160).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = length(px).max(1.0);
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let r = self.radius;
        let area = col().key(self.key).clip().radius(t.radii.large);
        if cx.reduced_motion() {
            return area.child(self.content);
        }
        let on = self.spot.at.is_some();
        // Away, it waits where it last was and only fades.
        let (x, y) = self.spot.at.unwrap_or((-r * 2.0, -r * 2.0));
        // A light, not a tint of the accent, which may be dark. On a dark ground it is white. On
        // a pale one nothing is brighter than white, so a warm glow goes with it, and both leave
        // the ink of the words as it is.
        let lights: &[(Color, f32, BlendMode)] = if t.scheme.is_dark() {
            &[(Color::WHITE, 0.1, BlendMode::Normal)]
        } else {
            &[
                (Color::WHITE, 0.4, BlendMode::Overlay),
                (Color::hex(0xff_ec_b8), 0.6, BlendMode::Multiply),
            ]
        };
        follow(area, self.get, 4.0).child(self.content).child(
            layer()
                .clip()
                .radius(t.radii.large)
                .children(lights.iter().map(|&(tint, strength, blend)| {
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(r * 2.0, r * 2.0)
                        .radius(r)
                        .translate(x - r, y - r)
                        .opacity(if on { 1.0 } else { 0.0 })
                        .animate(Motion::ease(0.1))
                        .blend(blend)
                        .radial_circle_gradient([
                            (0.0, tint.with_alpha(strength)),
                            (0.7, tint.with_alpha(0.0)),
                        ])
                })),
        )
    }
}

/// A ring, or a ring with a word, that trails the pointer over an area on a spring.
pub struct CursorFollower<S> {
    key: Key,
    content: El<S>,
    spot: PointerSpot,
    get: fn(&mut S) -> &mut PointerSpot,
    word: Option<String>,
    size: f32,
}

impl<S: 'static> CursorFollower<S> {
    /// `content` with a follower of the pointer kept in `spot`.
    pub fn new(
        key: impl Into<Key>,
        content: El<S>,
        spot: &PointerSpot,
        get: fn(&mut S) -> &mut PointerSpot,
    ) -> Self {
        CursorFollower {
            key: key.into(),
            content,
            spot: *spot,
            get,
            word: None,
            size: 32.0,
        }
    }

    /// A word in the follower ("View"): it grows to hold it.
    pub fn word(mut self, word: impl Into<String>) -> Self {
        self.word = Some(word.into());
        self
    }

    /// The size of the ring, px (32).
    pub fn size(mut self, px: f32) -> Self {
        self.size = length(px);
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let area = col().key(self.key);
        if cx.reduced_motion() {
            return area.child(self.content);
        }
        let d = if self.word.is_some() {
            scaled(t, self.size.max(56.0))
        } else {
            self.size
        };
        let on = self.spot.at.is_some();
        let (x, y) = self.spot.at.unwrap_or_default();
        let mut ring = row()
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(d, d)
            .center()
            .radius(d * 0.5)
            .border(1.5, c.accent)
            .translate(x - d * 0.5, y - d * 0.5)
            .scale(if on { 1.0 } else { 0.4 })
            .opacity(if on { 1.0 } else { 0.0 })
            .animate(Motion::spring(320.0, 26.0));
        if let Some(word) = self.word {
            ring = ring.fill(c.accent).child(
                text(word)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.on_accent),
            );
        }
        follow(area, self.get, 2.0)
            .child(self.content)
            .child(layer().child(ring))
    }
}

// ---------------------------------------------------------------------------
// CursorSparks and ImageTrail
// ---------------------------------------------------------------------------

/// What the pointer has left behind over a [`CursorSparks`] or an [`ImageTrail`]: the points it
/// passed, each gone a moment after. Keep one per part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrailModel {
    drops: Vec<(u64, f32, f32)>,
    last: Option<(f32, f32)>,
    next: u64,
}

impl TrailModel {
    /// How many marks are showing.
    pub fn len(&self) -> usize {
        self.drops.len()
    }

    /// Whether nothing is showing.
    pub fn is_empty(&self) -> bool {
        self.drops.is_empty()
    }

    /// Leaves a mark at `(x, y)` when the pointer has gone `step` px since the last one, and
    /// keeps at most `keep` marks. Returns the new mark's number.
    fn pass(&mut self, x: f32, y: f32, step: f32, keep: usize) -> Option<u64> {
        let (x, y) = (finite(x), finite(y));
        let (lx, ly) = *self.last.get_or_insert((x, y));
        if (x - lx).hypot(y - ly) < step {
            return None;
        }
        self.last = Some((x, y));
        self.next += 1;
        self.drops.push((self.next, x, y));
        let over = self.drops.len().saturating_sub(keep);
        self.drops.drain(..over);
        Some(self.next)
    }

    fn gone(&mut self, id: u64) {
        self.drops.retain(|d| d.0 != id);
    }
}

/// How a mark is left: `step` px apart, at most `keep` of them, each for `life` seconds.
#[derive(Clone, Copy)]
struct Trail {
    step: f32,
    keep: usize,
    life: f32,
}

/// Keeps in `get` the marks the pointer leaves over `area`, and takes each away after its time.
fn trail<S: 'static>(
    area: El<S>,
    key: String,
    get: fn(&mut S) -> &mut TrailModel,
    how: Trail,
) -> El<S> {
    area.on_pointer_move_with(move |s, a, p| {
        let Some(id) = get(s).pass(p.x, p.y, how.step, how.keep) else {
            a.view_unchanged();
            return;
        };
        // One timer for each place in the ring, so a fast pointer does not pile them up.
        a.after(
            format!("{key}:mark:{}", id % how.keep as u64),
            how.life,
            move |s: &mut S, _| get(s).gone(id),
        );
    })
    .on_hover_with(move |s, a, on| {
        a.view_unchanged();
        if !on {
            get(s).last = None;
        }
    })
}

/// Small sparks that fly off the pointer as it moves over an area.
pub struct CursorSparks<S> {
    key: Key,
    content: El<S>,
    model: TrailModel,
    get: fn(&mut S) -> &mut TrailModel,
}

impl<S: 'static> CursorSparks<S> {
    /// `content`, with sparks where the pointer kept in `model` has just been.
    pub fn new(
        key: impl Into<Key>,
        content: El<S>,
        model: &TrailModel,
        get: fn(&mut S) -> &mut TrailModel,
    ) -> Self {
        CursorSparks {
            key: key.into(),
            content,
            model: model.clone(),
            get,
        }
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_owned();
        let area = col().key(self.key).clip();
        if cx.reduced_motion() {
            return area.child(self.content);
        }
        let mut sparks = layer().clip();
        for &(id, x, y) in &self.model.drops {
            // Each flies its own way, from the golden angle, so no two beside each other
            // go alike.
            let angle = id as f32 * 2.399_963;
            let (dx, dy) = (angle.cos() * 14.0, angle.sin() * 14.0);
            let size = 4.0 + (id % 3) as f32 * 1.5;
            let color = match id % 3 {
                0 => t.colors.accent,
                1 => t.colors.warning,
                _ => t.colors.success,
            };
            sparks = sparks.child(
                el().key(format!("{key}:spark:{id}"))
                    .absolute()
                    .left(x - size * 0.5)
                    .top(y - size * 0.5)
                    .size(size, size)
                    .radius(size * 0.5)
                    .fill(color)
                    .translate(dx, dy)
                    .enter(
                        Transition::new(Motion::ease(0.5))
                            .offset(-dx, -dy)
                            .scale(1.6),
                    )
                    .exit(
                        Transition::fade(Motion::ease(0.25))
                            .scale(0.2)
                            .offset(dx * 0.4, 8.0),
                    ),
            );
        }
        trail(
            area,
            key,
            self.get,
            Trail {
                step: 16.0,
                keep: 24,
                life: 0.4,
            },
        )
        .child(self.content)
        .child(sparks)
    }
}

/// Pictures dropped along the way the pointer takes, each gone a moment later.
pub struct ImageTrail<S> {
    key: Key,
    content: El<S>,
    pictures: Vec<Picture>,
    model: TrailModel,
    get: fn(&mut S) -> &mut TrailModel,
    size: (f32, f32),
}

impl<S: 'static> ImageTrail<S> {
    /// `content`, with `pictures` left in turn where the pointer kept in `model` passes.
    pub fn new(
        key: impl Into<Key>,
        content: El<S>,
        pictures: impl IntoIterator<Item = Picture>,
        model: &TrailModel,
        get: fn(&mut S) -> &mut TrailModel,
    ) -> Self {
        ImageTrail {
            key: key.into(),
            content,
            pictures: pictures.into_iter().collect(),
            model: model.clone(),
            get,
            size: (96.0, 72.0),
        }
    }

    /// The size of each picture, px (96 by 72).
    pub fn picture_size(mut self, width: f32, height: f32) -> Self {
        self.size = (length(width), length(height));
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_owned();
        let area = col().key(self.key).clip().radius(t.radii.large);
        if cx.reduced_motion() || self.pictures.is_empty() {
            return area.child(self.content);
        }
        let (w, h) = self.size;
        let mut drops = layer().clip().radius(t.radii.large);
        for &(id, x, y) in &self.model.drops {
            let picture = &self.pictures[(id % self.pictures.len() as u64) as usize];
            drops = drops.child(
                image(picture)
                    .key(format!("{key}:picture:{id}"))
                    .absolute()
                    .left(x - w * 0.5)
                    .top(y - h * 0.5)
                    .size(w, h)
                    .fit(ImageFit::Cover)
                    .radius(t.radii.medium)
                    .rotate(((id % 5) as f32 - 2.0) * 4.0)
                    .enter(Transition::fade(snappy(t)).scale(0.6))
                    .exit(
                        Transition::fade(Motion::ease(0.2))
                            .scale(0.9)
                            .offset(0.0, 12.0),
                    ),
            );
        }
        trail(
            area,
            key,
            self.get,
            Trail {
                step: 64.0,
                keep: 8,
                life: 0.7,
            },
        )
        .child(self.content)
        .child(drops)
    }
}

// ---------------------------------------------------------------------------
// Magnifier
// ---------------------------------------------------------------------------

/// A picture with a round lens over it where the pointer is, showing it larger. With the focus,
/// Enter or Space puts the lens in the middle, the arrows move it (further with Shift) and
/// Escape takes it away.
pub struct Magnifier<S> {
    key: Key,
    label: String,
    picture: Picture,
    size: (f32, f32),
    spot: PointerSpot,
    get: fn(&mut S) -> &mut PointerSpot,
    zoom: f32,
    lens: f32,
}

impl<S: 'static> Magnifier<S> {
    /// `picture`, `width` by `height` px (cut to fill that box), named `label`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        picture: Picture,
        width: f32,
        height: f32,
        spot: &PointerSpot,
        get: fn(&mut S) -> &mut PointerSpot,
    ) -> Self {
        Magnifier {
            key: key.into(),
            label: label.into(),
            picture,
            size: (length(width).max(1.0), length(height).max(1.0)),
            spot: *spot,
            get,
            zoom: 2.5,
            lens: 64.0,
        }
    }

    /// How much larger the lens shows (2.5).
    pub fn zoom(mut self, times: f32) -> Self {
        self.zoom = finite(times).clamp(1.0, 8.0);
        self
    }

    /// The radius of the lens, px (64).
    pub fn lens(mut self, radius: f32) -> Self {
        self.lens = length(radius).max(12.0);
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let (w, h) = self.size;
        let (z, r) = (self.zoom, self.lens);
        let get = self.get;
        let mut area = el()
            .key(self.key)
            .size(w, h)
            .shrink(0.0)
            .radius(t.radii.large)
            .role(Role::Image)
            .label(self.label)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(Cursor::Crosshair)
            .on_key(move |s, e: &KeyEvent| {
                if e.mods.cmd || e.mods.ctrl || e.mods.alt {
                    return false;
                }
                let spot = get(s);
                let step = if e.mods.shift { 48.0 } else { 16.0 };
                let (dx, dy) = match e.key.as_str() {
                    "ArrowLeft" => (-step, 0.0),
                    "ArrowRight" => (step, 0.0),
                    "ArrowUp" => (0.0, -step),
                    "ArrowDown" => (0.0, step),
                    "Enter" | " " | "Space" => (0.0, 0.0),
                    "Escape" if spot.at.is_some() => {
                        spot.at = None;
                        return true;
                    }
                    _ => return false,
                };
                let (x, y) = spot.at.unwrap_or((w * 0.5, h * 0.5));
                spot.at = Some(((x + dx).clamp(0.0, w), (y + dy).clamp(0.0, h)));
                true
            })
            .child(
                image(&self.picture)
                    .size(w, h)
                    .fit(ImageFit::Cover)
                    .radius(t.radii.large)
                    .a11y_hidden(true),
            );
        area = follow(area, self.get, 1.0);
        if let Some((x, y)) = self.spot.at {
            let (x, y) = (x.clamp(0.0, w), y.clamp(0.0, h));
            area = area.child(
                el().key(format!("{key}:lens"))
                    .absolute()
                    .left(x - r)
                    .top(y - r)
                    .size(r * 2.0, r * 2.0)
                    .radius(r)
                    .clip()
                    .fill(c.sunken)
                    .ignore_pointer()
                    .a11y_hidden(true)
                    .enter(popover_enter(t).scale(0.8))
                    .exit(popover_exit(t).scale(0.8))
                    .child(
                        image(&self.picture)
                            .absolute()
                            .left(r - x * z)
                            .top(r - y * z)
                            .size(w * z, h * z)
                            .fit(ImageFit::Cover),
                    )
                    .child(layer().radius(r).border(2.0, c.line_strong)),
            );
        }
        area
    }
}

// ---------------------------------------------------------------------------
// ScratchCard
// ---------------------------------------------------------------------------

/// The cells of a cover: 48 across and 30 down, one bit each.
const COLS: usize = 48;
const ROWS: usize = 30;
/// Bits kept in each number the shader reads (a float holds 24 exactly).
const BITS: usize = 24;
const WORDS: usize = COLS * ROWS / BITS;
/// The share wiped off that takes the rest of the cover away.
const ENOUGH: f32 = 0.55;

/// What of the cover of a [`ScratchCard`] is wiped off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScratchModel {
    wiped: [u32; WORDS],
    last: Option<(f32, f32)>,
    revealed: bool,
}

impl Default for ScratchModel {
    fn default() -> Self {
        ScratchModel {
            wiped: [0; WORDS],
            last: None,
            revealed: false,
        }
    }
}

impl ScratchModel {
    /// Whether the cover is gone.
    pub fn revealed(&self) -> bool {
        self.revealed
    }

    /// The share of the cover wiped off, 0 to 1.
    pub fn share(&self) -> f32 {
        let set: u32 = self.wiped.iter().map(|w| w.count_ones()).sum();
        set as f32 / (COLS * ROWS) as f32
    }

    /// Puts the whole cover back.
    pub fn reset(&mut self) {
        *self = ScratchModel::default();
    }

    /// Wipes a round brush of `radius` px from `from` to `to` over a cover `w` by `h` px.
    /// Returns whether anything more came off.
    fn wipe(&mut self, from: (f32, f32), to: (f32, f32), radius: f32, (w, h): (f32, f32)) -> bool {
        if !(w > 0.0 && h > 0.0) {
            return false;
        }
        let (cw, ch) = (w / COLS as f32, h / ROWS as f32);
        let (ax, ay) = (finite(from.0), finite(from.1));
        let (dx, dy) = (finite(to.0) - ax, finite(to.1) - ay);
        let len = dx * dx + dy * dy;
        let mut changed = false;
        for row in 0..ROWS {
            for col in 0..COLS {
                let (px, py) = ((col as f32 + 0.5) * cw, (row as f32 + 0.5) * ch);
                let along = if len > 0.0 {
                    (((px - ax) * dx + (py - ay) * dy) / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bit = row * COLS + col;
                // Each cell holds on a little more or less than the next, up to a third of one: a
                // stroke that leans is torn along its edge, and has no steps of a cell's height.
                let holds = ((bit as u32).wrapping_mul(0x9e37_79b1) >> 24) as f32 / 255.0 - 0.5;
                let reach = radius + holds * 0.66 * cw.min(ch);
                if (px - ax - dx * along).hypot(py - ay - dy * along) > reach {
                    continue;
                }
                let word = &mut self.wiped[bit / BITS];
                let was = *word;
                *word |= 1 << (bit % BITS);
                changed |= *word != was;
            }
        }
        changed
    }
}

static SCRATCH_SHADER: LazyLock<Shader> = LazyLock::new(|| {
    Shader::picture(include_str!("scratch.wgsl")).expect("the kit's shader is right")
});

/// A cover over something, wiped off by dragging over it; once more than half is off, the rest
/// goes too. From the keyboard (and to a tool) the cover is a button that takes it all off.
pub struct ScratchCard<S> {
    key: Key,
    label: String,
    content: El<S>,
    size: (f32, f32),
    model: ScratchModel,
    get: fn(&mut S) -> &mut ScratchModel,
    brush: f32,
    on_reveal: Option<Action<S>>,
}

impl<S: 'static> ScratchCard<S> {
    /// `content`, `width` by `height` px, under a cover that says `label` ("Scratch to
    /// reveal"), which is also the name of the button it is.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        content: El<S>,
        width: f32,
        height: f32,
        model: &ScratchModel,
        get: fn(&mut S) -> &mut ScratchModel,
    ) -> Self {
        ScratchCard {
            key: key.into(),
            label: label.into(),
            content,
            size: (length(width), length(height)),
            model: *model,
            get,
            brush: 18.0,
            on_reveal: None,
        }
    }

    /// The radius of what wipes, px (18).
    pub fn brush(mut self, radius: f32) -> Self {
        self.brush = length(radius).max(4.0);
        self
    }

    /// Runs when the cover goes.
    pub fn on_reveal(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_reveal = Some(Rc::new(f));
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t: &Theme = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let (w, h) = self.size;
        let shown = self.model.revealed;
        let get = self.get;
        let brush = self.brush;
        let on_reveal = self.on_reveal;
        let open: Action<S> = Rc::new(move |s, a| {
            get(s).revealed = true;
            if let Some(f) = &on_reveal {
                f(s, a);
            }
        });
        // The clip is on the face, not the card: the cover's focus ring is drawn outside it.
        let face = el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .radius(t.radii.large)
            .border(1.0, c.line)
            .clip()
            .fill(c.raised)
            // The button that had the focus goes with the cover: a tool says what was under it.
            .live(Live::Polite)
            .child(
                col()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .a11y_hidden(!shown)
                    .disabled(!shown)
                    .child(self.content.grow(1.0)),
            );
        let mut card = el().key(self.key).size(w, h).shrink(0.0).child(face);
        if shown {
            return card;
        }
        // Silver with something of the accent in it, and light on it that dark can bear less of.
        let (cover, light) = if t.scheme.is_dark() {
            (c.sunken.mix(c.accent, 0.3), 0.11)
        } else {
            (c.sunken.mix(c.accent, 0.2), 0.11)
        };
        let values = [cover.r, cover.g, cover.b, light]
            .into_iter()
            .chain(self.model.wiped.iter().map(|w| *w as f32));
        let drag = open.clone();
        let press = open.clone();
        let mut lid = pressable(t, el(), false)
            .key(format!("{key}:cover"))
            .absolute()
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .radius(t.radii.large)
            .cursor(Cursor::Crosshair)
            .role(Role::Button)
            .label(self.label.clone())
            // What is left of the foil blows away as dust.
            .effect(dissolver())
            .effect_only_away()
            .effect_reach(48.0)
            .shader_values([DissolveWay::Dust as u8 as f32, 0.0, 0.5, 1.0])
            .exit(Transition::new(Motion::linear(0.7)).effect(1.0))
            .child(
                shader(&SCRATCH_SHADER)
                    .shader_values(values)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .radius(t.radii.large)
                    .a11y_hidden(true),
            )
            .on_drag_with(move |s, a, e| {
                let model = get(s);
                let at = (e.at.x, e.at.y);
                let size = (e.size.w, e.size.h);
                match e.phase {
                    DragPhase::Start | DragPhase::Move => {
                        let from = model.last.unwrap_or(at);
                        model.last = Some(at);
                        if !model.wipe(from, at, brush, size) {
                            a.view_unchanged();
                        } else if model.share() >= ENOUGH {
                            drag(s, a);
                        }
                    }
                    DragPhase::End => {
                        model.last = None;
                        a.view_unchanged();
                    }
                }
            })
            .on_key_with(move |s, a, e: &KeyEvent| {
                if !matches!(e.key.as_str(), "Enter" | " " | "Space") {
                    return false;
                }
                press(s, a);
                true
            })
            .a11y_action_with(self.label.clone(), move |s, a| open(s, a));
        if self.model.share() == 0.0 {
            lid = lid.child(
                row()
                    .key(format!("{key}:words"))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .center()
                    .pad(t.spacing.s3)
                    .ignore_pointer()
                    .a11y_hidden(true)
                    .exit(Transition::fade(quick(t)))
                    .child(
                        text(self.label)
                            .text_align(TextAlign::Center)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    ),
            );
        }
        card = card.child(lid);
        card
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wipe_takes_off_what_the_brush_passed_over() {
        let mut m = ScratchModel::default();
        let size = (480.0, 300.0);
        assert!(m.wipe((0.0, 150.0), (480.0, 150.0), 25.0, size));
        // Five rows of cells, 10 px each, lie within 25 px of the middle line.
        assert!((m.share() - 6.0 / ROWS as f32).abs() < 0.04);
        assert!(!m.wipe((0.0, 150.0), (480.0, 150.0), 25.0, size));
        assert!(!m.wipe((f32::NAN, 0.0), (1.0, 1.0), 5.0, (0.0, 0.0)));
    }
}
