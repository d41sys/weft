//! [`LogoLoader`]: a brand's mark that shows something is loading.

use weft::motion::{Motion, Repeat, Transition};
use weft::{Cap, Color, Cx, El, Join, Key, Path, Point, Rect, Role, Seg, el, path};

use crate::choice::Tone;
use crate::look::tone_color;
use crate::progress::{SPIN_STEP, glide};

/// Steps of the clock ([`SPIN_STEP`]) in one run of the loader: the outline draws itself on,
/// the shape fills in, a sheen crosses it, it holds, and it fades away to start again.
const RUN: u64 = 24;
/// Steps each outline takes to draw, and the step its last fill begins.
const DRAW: u64 = 5;
const FILL_AT: u64 = 7;
/// Steps each fill takes.
const FILL: u64 = 4;
/// The step the sheen sets off, and the steps it takes to cross.
const SHINE_AT: u64 = 14;
const SHINE: u64 = 5;
/// The step the mark starts to fade away, and the steps it takes: gone at the last step.
const FADE_AT: u64 = SHINE_AT + SHINE;
const FADE: u64 = RUN - 1 - FADE_AT;

/// A mark that loads (Once UI's `LogoLoader` and `LogoSpinner`). Each run its outline draws
/// itself on, its shape fills in, a sheen crosses it and it fades away to start again: four
/// tiles in a square one after another round it, or the app's own drawing
/// ([`LogoLoader::drawing`]). The app's own mark as an element ([`LogoLoader::mark`]) breathes
/// in and out instead. While it is loading tools hear a busy progress bar named `label`; when
/// it is not, a picture named `label`, drawn still, and the view is not run again for it.
/// Reduced motion draws it still and whole, and it is still busy.
pub struct LogoLoader<S> {
    key: Key,
    label: String,
    mark: Option<El<S>>,
    drawing: Option<Path>,
    size: f32,
    tone: Tone,
    ink: Option<Color>,
    loading: bool,
}

impl<S: 'static> LogoLoader<S> {
    /// A 32 px loader of four tiles in the accent, loading.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Self {
        LogoLoader {
            key: key.into(),
            label: label.into(),
            mark: None,
            drawing: None,
            size: 32.0,
            tone: Tone::Accent,
            ink: None,
            loading: true,
        }
    }

    /// The app's own mark in place of the tiles, drawn as it is and breathing while loading.
    pub fn mark(mut self, mark: El<S>) -> Self {
        self.mark = Some(mark);
        self
    }

    /// The app's own drawing in place of the tiles: a path whose outline draws itself on and
    /// whose inside fills in, fitted into the square in the middle. Its closed pieces are the
    /// ones that fill.
    pub fn drawing(mut self, drawing: Path) -> Self {
        self.drawing = Some(drawing);
        self
    }

    /// The side of the square, in px (at least 8).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(8.0);
        self
    }

    /// The tone of the mark (the accent unless told otherwise).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Draws the mark in this colour instead of a tone's.
    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Whether it is loading (`true` unless told otherwise).
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// Builds the loader.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let moving = self.loading && !cx.reduced_motion();
        let mut out = el().key(self.key).label(self.label).shrink(0.0);
        out = if self.loading {
            out.role(Role::ProgressBar).busy(true)
        } else {
            out.role(Role::Image)
        };
        if let Some(mark) = self.mark {
            // A breath the renderer plays on its own: the view is not built again for it. The
            // mark keeps its own key in a holder that breathes, and stops when it is still.
            let holder = if moving {
                el().key(format!("{key}:breath")).enter(
                    Transition::new(Motion::ease(1.2).repeat(Repeat::Forever, true))
                        .opacity(0.35)
                        .scale(0.94),
                )
            } else {
                el().key(format!("{key}:still"))
            };
            return out.child(holder.a11y_hidden(true).child(mark));
        }

        let s = self.size;
        let color = self.ink.unwrap_or_else(|| tone_color(t, self.tone));
        // The shapes, each in the units of `view`, which fills the square.
        let (view, shapes) = match self.drawing {
            Some(drawing) => {
                let b = drawing.bounds();
                let side = b.w.max(b.h).max(1.0);
                let view = Rect::new(
                    b.x - (side - b.w) * 0.5,
                    b.y - (side - b.h) * 0.5,
                    side,
                    side,
                );
                (view, vec![drawing])
            }
            None => {
                let gap = (s / 10.0).round().max(1.0);
                let tile = (s - gap) / 2.0;
                let radius = (tile / 4.0).min(t.radii.small);
                // Round the square: top left, top right, bottom right, bottom left.
                let places = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                let tiles = places
                    .map(|(x, y)| rounded_square(x * (tile + gap), y * (tile + gap), tile, radius));
                (Rect::new(0.0, 0.0, s, s), tiles.into())
            }
        };
        // The outline's width in px, in the units of the view.
        let line = (s / 16.0).clamp(1.25, 2.5) * view.w / s;
        // The step of the run, asked for by the loader it draws, so a loader off screen asks
        // for no frame; none when nothing moves.
        let ask = moving.then(|| cx.phased(SPIN_STEP));
        out = out.size(s, s).phased(ask);

        // Where the run is; a still loader is drawn whole, as it is before it fades.
        let at = ask.map_or(FADE_AT, |p| p.step % RUN);
        let n = shapes.len() as u64;
        // One shape after another round the square; one shape takes the whole of the time.
        let lag = if n > 1 { 1 } else { 0 };
        let draw = if n > 1 { DRAW } else { DRAW + 2 };
        let fill = if n > 1 { FILL } else { FILL + 1 };

        let frame = |e: El<S>| e.absolute().left(0.0).top(0.0).size(s, s);
        let mut mark = el().size(s, s);
        for (i, shape) in shapes.iter().enumerate() {
            let i = i as u64;
            let fill_at = FILL_AT + i * lag;
            let (filled, part) = stage(at, fill_at, fill);
            mark = mark.child(part(
                &format!("{key}:fill{i}"),
                frame(path(shape.clone()))
                    .view_box(view)
                    .path_fill(color)
                    .opacity(filled),
            ));
            let (drawn, part) = stage(at, i * lag, draw);
            mark = mark.child(part(
                &format!("{key}:line{i}"),
                frame(path(shape.clone()))
                    .view_box(view)
                    .path_stroke(color, line)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round)
                    .trim(0.0, drawn),
            ));
        }
        if moving && (SHINE_AT..=SHINE_AT + SHINE).contains(&at) {
            // A sheen crossing the shapes from the left, held inside them.
            let p = ease((at - SHINE_AT) as f32 / SHINE as f32);
            let band = s * 0.5;
            // Light on a dark mark, dark on a light one, so it shows on either.
            let light = 0.299 * color.r + 0.587 * color.g + 0.114 * color.b;
            let sheen = if light > 0.6 {
                Color::BLACK.with_alpha(0.3)
            } else {
                Color::WHITE.with_alpha(0.55)
            };
            let mut inside = Path::new();
            for shape in &shapes {
                append(&mut inside, shape);
            }
            mark = mark.child(
                frame(el()).clip_path_in(inside, view).child(
                    frame(el())
                        .key(format!("{key}:shine"))
                        .w(band)
                        .linear_gradient(
                            90.0,
                            [
                                (0.0, sheen.with_alpha(0.0)),
                                (0.5, sheen),
                                (1.0, sheen.with_alpha(0.0)),
                            ],
                        )
                        .translate(-band + (s + band) * p, 0.0)
                        .animate(glide()),
                ),
            );
        }
        // The fade at the end of a run is the mark's own, as one piece.
        let (faded, part) = stage(at, FADE_AT, FADE);
        let mark = if moving && at >= FADE_AT {
            part(&format!("{key}:fade"), mark.opacity(1.0 - faded))
        } else {
            mark
        };
        out.child(mark.a11y_hidden(true))
    }
}

/// How far a part that moves from `start` over `len` steps of the run is at step `at` (0 to
/// 1, eased in and out), and how to key it: while it moves it gets a key of its own and
/// [`glide`]s, and before and after it is a part that holds still. A part that holds is never
/// left with a motion that would play again.
fn stage<S>(at: u64, start: u64, len: u64) -> (f32, impl Fn(&str, El<S>) -> El<S>) {
    let moving = (start..=start + len).contains(&at);
    let p = if at < start {
        0.0
    } else {
        ease(((at - start) as f32 / len as f32).min(1.0))
    };
    let still = if at < start { "before" } else { "after" };
    (p, move |key: &str, e: El<S>| {
        if moving {
            e.key(format!("{key}:moving")).animate(glide())
        } else {
            e.key(format!("{key}:{still}"))
        }
    })
}

/// Slow at both ends and quick in the middle (smoothstep).
fn ease(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// A square of side `w` at `(x, y)` with corners rounded by `r`, drawn from the middle of its
/// top edge round clockwise, so that its outline draws itself on from there.
fn rounded_square(x: f32, y: f32, w: f32, r: f32) -> Path {
    let (right, bottom) = (x + w, y + w);
    let mut p = Path::new();
    p.move_to(Point::new(x + w * 0.5, y))
        .line_to(Point::new(right - r, y))
        .quad_to(Point::new(right, y), Point::new(right, y + r))
        .line_to(Point::new(right, bottom - r))
        .quad_to(Point::new(right, bottom), Point::new(right - r, bottom))
        .line_to(Point::new(x + r, bottom))
        .quad_to(Point::new(x, bottom), Point::new(x, bottom - r))
        .line_to(Point::new(x, y + r))
        .quad_to(Point::new(x, y), Point::new(x + r, y))
        .close();
    p
}

/// Adds the pieces of `from` to `to`.
fn append(to: &mut Path, from: &Path) {
    for seg in from.segments() {
        match *seg {
            Seg::Move(p) => to.move_to(p),
            Seg::Line(p) => to.line_to(p),
            Seg::Quad(c, p) => to.quad_to(c, p),
            Seg::Cubic(a, b, p) => to.cubic_to(a, b, p),
            Seg::Close => to.close(),
        };
    }
}
