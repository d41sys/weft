//! What every effect shares: the clock a timed effect runs on ([`FxClock`]), where the pointer
//! is over an effect that follows it ([`FxPointer`]), and the deterministic noise the effects
//! scatter their pieces with.
//!
//! Nothing here asks for a frame by itself. A timed effect asks for one per display frame only
//! while its clock runs and the element is in sight (the timer is an
//! `El::on_visible_interval_with` the element has only then), an ambient one only while it plays
//! and what it draws is in sight (`Cx::phased`), and neither does under reduced motion, so a
//! window whose effects are done, paused or scrolled away sleeps.

use std::rc::Rc;

use weft::{Act, Color, Cx, Direction, El, Theme, col, el, first_strong, row, wrap_row};

/// One display frame, the step every effect moves in.
pub(crate) const FRAME: f32 = 1.0 / 60.0;

/// Where a clock is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Run {
    /// Not started.
    #[default]
    Idle,
    Running,
    /// Ran to its end or was stopped.
    Done,
}

/// The time of a timed effect ([`TypeFx`](crate::TypeFx), [`LetterFx`](crate::LetterFx),
/// [`CountFx`](crate::CountFx), [`MatrixFx`](crate::MatrixFx),
/// [`CelebrationFx`](crate::CelebrationFx)). Keep one in the state and bind the effect to it
/// (`.bind(&clock, |s| &mut s.clock)`): the effect then moves it one display frame at a time
/// while it runs and stops it at its end, and the window sleeps once it is done.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FxClock {
    elapsed: f32,
    run: Run,
}

impl FxClock {
    /// A clock that has not started. An effect that starts by itself (an instant trigger)
    /// starts it on its first frame.
    pub fn new() -> FxClock {
        FxClock::default()
    }

    /// A clock that runs from zero.
    pub fn running() -> FxClock {
        FxClock {
            elapsed: 0.0,
            run: Run::Running,
        }
    }

    /// Runs again from zero: a replay.
    pub fn start(&mut self) {
        *self = FxClock::running();
    }

    /// Stops where it is; the effect shows its end.
    pub fn stop(&mut self) {
        self.run = Run::Done;
    }

    /// Back to not started.
    pub fn reset(&mut self) {
        *self = FxClock::new();
    }

    /// Seconds since it started.
    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    /// Whether it runs.
    pub fn is_running(&self) -> bool {
        self.run == Run::Running
    }

    /// Whether it has not started yet.
    pub fn is_idle(&self) -> bool {
        self.run == Run::Idle
    }

    /// Whether it ran to its end or was stopped.
    pub fn is_done(&self) -> bool {
        self.run == Run::Done
    }

    /// Lets `seconds` go by; at `end` it stops there.
    pub(crate) fn advance(&mut self, seconds: f32, end: Option<f32>) {
        if self.run != Run::Running {
            return;
        }
        self.elapsed += seconds.max(0.0);
        if let Some(end) = end
            && self.elapsed >= end
        {
            self.elapsed = end;
            self.run = Run::Done;
        }
    }

    /// How far through `duration` seconds it is, `0.0..=1.0`: 0 before it starts, 1 once done.
    pub(crate) fn progress(&self, duration: f32) -> f32 {
        match self.run {
            Run::Idle => 0.0,
            Run::Done => 1.0,
            Run::Running if duration <= 0.0 => 1.0,
            Run::Running => (self.elapsed / duration).clamp(0.0, 1.0),
        }
    }
}

/// How an effect reaches its clock in the app's state.
pub(crate) type ClockGet<S> = fn(&mut S) -> &mut FxClock;

/// Gives `el` the timer of a bound clock while it runs (or, with `autostart`, until it starts
/// it), due every `period` seconds ([`FRAME`] for what changes every frame, longer for what
/// holds still between changes), and stops the clock at `end`. Nothing under reduced motion:
/// the effect then shows its end and the window does not wake for it.
pub(crate) fn drive<S: 'static>(
    el: El<S>,
    cx: &Cx,
    clock: &FxClock,
    get: Option<ClockGet<S>>,
    end: Option<f32>,
    autostart: bool,
    period: f32,
) -> El<S> {
    let Some(get) = get else { return el };
    if !(clock.is_running() || (autostart && clock.is_idle())) || cx.reduced_motion() {
        return el;
    }
    el.on_visible_interval_with(period.max(FRAME), move |s, a| {
        let c = get(s);
        if c.is_idle() {
            c.start();
        } else {
            c.advance(a.elapsed(), end);
        }
    })
}

/// Gives `el` a timer that runs `tick` with the seconds gone by once per display frame, while
/// `active` and motion is not reduced.
pub(crate) fn frames<S: 'static>(
    el: El<S>,
    cx: &Cx,
    active: bool,
    tick: impl Fn(&mut S, f32) + 'static,
) -> El<S> {
    if active && !cx.reduced_motion() {
        el.on_visible_interval_with(FRAME, move |s, a| tick(s, a.elapsed()))
    } else {
        el
    }
}

/// How many zones a side of an effect that follows the pointer is cut into.
pub(crate) const ZONES: u8 = 8;

/// Where the pointer is over an effect that follows it ([`TiltFx`](crate::TiltFx),
/// [`HoloFx`](crate::HoloFx), [`ParticleFx`](crate::ParticleFx)), to the nearest of
/// [`ZONES`]² zones. Keep one in the state and bind the effect to it; the view runs again only
/// when the pointer crosses into another zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FxPointer {
    cell: Option<(u8, u8)>,
}

impl FxPointer {
    /// The pointer is away.
    pub fn new() -> FxPointer {
        FxPointer::default()
    }

    /// Where the pointer is, from `(0.0, 0.0)` at the top left of the effect to `(1.0, 1.0)`
    /// at the bottom right; `None` while it is away.
    pub fn at(&self) -> Option<(f32, f32)> {
        let n = f32::from(ZONES);
        self.cell
            .map(|(c, r)| ((f32::from(c) + 0.5) / n, (f32::from(r) + 0.5) / n))
    }

    /// Forgets the pointer.
    pub fn clear(&mut self) {
        self.cell = None;
    }

    /// The pointer is at `(fx, fy)`, fractions of the effect: it is in the zone round there.
    /// Whether that is another zone than it was in.
    pub(crate) fn place(&mut self, fx: f32, fy: f32) -> bool {
        let zone = |f: f32| (f.clamp(0.0, 0.999) * f32::from(ZONES)) as u8;
        let cell = Some((zone(fx), zone(fy)));
        let moved = self.cell != cell;
        self.cell = cell;
        moved
    }

    /// The pointer came into zone `(c, r)` (`true`) or left it (`false`). A zone it left
    /// after another was entered does not clear the newer one.
    pub(crate) fn hover(&mut self, c: u8, r: u8, on: bool) {
        if on {
            self.cell = Some((c.min(ZONES - 1), r.min(ZONES - 1)));
        } else if self.cell == Some((c, r)) {
            self.cell = None;
        }
    }
}

/// How an effect reaches its pointer in the app's state.
pub(crate) type PointerGet<S> = fn(&mut S) -> &mut FxPointer;

/// A press handler an effect passes on.
pub(crate) type Press<S> = Rc<dyn Fn(&mut S, &mut Act)>;

/// A grid of [`ZONES`]² zones over the whole of its parent that tells `get` where the pointer
/// is; a press on any of them runs `press`.
pub(crate) fn pointer_zones<S: 'static>(
    key: &str,
    get: PointerGet<S>,
    press: Option<Press<S>>,
) -> El<S> {
    let mut grid = col()
        .key(format!("{key}:zones"))
        .absolute()
        .left(0.0)
        .top(0.0)
        .right(0.0)
        .bottom(0.0);
    for r in 0..ZONES {
        let mut line = row().w_full().grow(1.0);
        for c in 0..ZONES {
            let mut zone = el()
                .key(format!("{key}:zone-{c}-{r}"))
                .grow(1.0)
                .h_full()
                .on_hover_with(move |s, _, on| get(s).hover(c, r, on));
            if let Some(p) = &press {
                let p = Rc::clone(p);
                zone = zone.on_press_with(move |s, a| p(s, a));
            }
            line = line.child(zone);
        }
        grid = grid.child(line);
    }
    grid
}

/// The theme's colours an effect paints with when the app names none: one family grown from
/// the accent (from the warning tone when the accent is a grey, as a monochrome theme's is),
/// in this order: the accent, a close analogous neighbour (the one a step down the wheel, or up
/// when down leads toward violet), the accent's shade and the neighbour's tint, at one
/// lightness and chroma for the scheme. No complementary pair, so no purple against blue or
/// pink; an accent that is a violet keeps to its own hue. No neutrals: a grey or near-black
/// piece reads as dirt in a family of light and hides text laid over it.
pub(crate) fn theme_palette(t: &Theme) -> [Color; 4] {
    const STEP: f32 = 16.0;
    let c = &t.colors;
    let (h, s, _) = hsl(c.accent);
    let seed = if s > 0.25 { h } else { hsl(c.warning).0 };
    let dark = t.scheme.is_dark();
    let (sat, light) = if dark { (0.62, 0.54) } else { (0.68, 0.52) };
    // How far round the wheel a hue is from violet (about 290 degrees).
    let off_violet = |h: f32| ((h - 290.0 + 540.0).rem_euclid(360.0) - 180.0).abs();
    let step = if off_violet(seed) < 40.0 {
        0.0
    } else if off_violet(seed - STEP) >= 40.0 {
        -STEP
    } else {
        STEP
    };
    let hue = |turn: f32, s: f32, l: f32| from_hsl(seed + turn, s, l);
    [
        hue(0.0, sat, light),
        hue(step, sat * 0.9, light + 0.04),
        hue(0.0, sat * 0.8, light - 0.12),
        hue(step, sat * 0.55, light + 0.14),
    ]
}

/// The app's palette, or the first `n` colours of the theme's ([`theme_palette`]) when it
/// named none.
pub(crate) fn palette_or(t: &Theme, colors: &[Color], n: usize) -> Vec<Color> {
    if colors.is_empty() {
        let family = theme_palette(t);
        family[..n.clamp(1, family.len())].to_vec()
    } else {
        colors.to_vec()
    }
}

/// Hue (degrees), saturation and lightness of an sRGB colour.
pub(crate) fn hsl(c: Color) -> (f32, f32, f32) {
    let (r, g, b) = (c.r, c.g, c.b);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(f32::EPSILON);
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s.min(1.0), l)
}

/// The opaque sRGB colour of hue `h` (degrees, any turn), saturation `s` and lightness `l`.
pub(crate) fn from_hsl(h: f32, s: f32, l: f32) -> Color {
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let h = h.rem_euclid(360.0) / 60.0;
    let chroma = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = chroma * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = l - chroma / 2.0;
    Color::new(r + m, g + m, b + m, 1.0)
}

/// The width an effect spreads its pieces over when it is not given one: the window's, the
/// widest its box can be. The pieces are laid out from the middle of the box
/// ([`centred`]), so whatever width the box has they cover it, and what falls outside is cut.
pub(crate) fn area_width(cx: &Cx, width: Option<f32>) -> f32 {
    width.unwrap_or_else(|| cx.size().0).max(1.0)
}

/// The width an effect composes in when it is not given one (blobs in lanes, the spots of a
/// mesh, a mark): the window's, held to what a hero box usually is, so the composition sits
/// within the box, centred by [`centred`].
pub(crate) fn compose_width(cx: &Cx, width: Option<f32>) -> f32 {
    width.unwrap_or_else(|| cx.size().0.min(880.0)).max(1.0)
}

/// A layer over the whole of its parent whose `pieces` are laid out from the middle of its
/// top edge: a piece placed at `x - w / 2` for a composition `w` wide stays centred in a box
/// of any width, which the view cannot know before it is laid out.
pub(crate) fn centred<S>(pieces: El<S>) -> El<S> {
    row()
        .absolute()
        .left(0.0)
        .top(0.0)
        .right(0.0)
        .bottom(0.0)
        .justify(weft::Justify::Center)
        .child(pieces.w(0.0).h(0.0).shrink(0.0))
}

/// The way `source` reads: that of its first strong letter, or left to right for what has none
/// (figures and symbols, as "2026" or "v1.2", read left to right in any window).
fn reading_dir(source: &str) -> Direction {
    first_strong(source).unwrap_or(Direction::Ltr)
}

/// A row for text set one letter to an element: it runs the way `source` reads
/// ([`reading_dir`]), so a word of a right-to-left script is not set back to front in a
/// left-to-right window, nor a Latin word or a number in a right-to-left one.
pub(crate) fn letter_row<S>(source: &str) -> El<S> {
    row().dir(reading_dir(source))
}

/// A wrapping row for the words of `source`, one element to a word, in the order the text
/// reads ([`reading_dir`]) whatever the window's direction.
pub(crate) fn word_flow<S>(source: &str) -> El<S> {
    wrap_row().dir(reading_dir(source))
}

/// The box of an ambient effect: `width` (the parent's when `None`) by `height`, its corners
/// rounded by `radius`, what is drawn outside it cut away.
pub(crate) fn stage<S>(key: weft::Key, width: Option<f32>, height: f32, radius: f32) -> El<S> {
    let e = el().key(key).h(height).radius(radius).clip();
    match width {
        Some(w) => e.w(w),
        None => e.w_full(),
    }
}

/// Content laid over the whole of an effect's box, centred.
pub(crate) fn over<S>(content: El<S>) -> El<S> {
    col()
        .absolute()
        .left(0.0)
        .top(0.0)
        .right(0.0)
        .bottom(0.0)
        .center()
        .child(content)
}

/// An element over the whole of its parent.
pub(crate) fn fill_parent<S>() -> El<S> {
    el().absolute().left(0.0).top(0.0).right(0.0).bottom(0.0)
}

/// A well-mixed 64-bit hash (SplitMix64's finaliser).
pub(crate) fn mix(mut h: u64) -> u64 {
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// A number in `0.0..1.0` that is the same for the same `seed`, piece `i` and `salt`.
pub(crate) fn rand01(seed: u64, i: u64, salt: u64) -> f32 {
    let h = mix(seed
        ^ i.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// `rand01` spread over `lo..hi`.
pub(crate) fn rand_in(seed: u64, i: u64, salt: u64, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * rand01(seed, i, salt)
}

/// Fast at first, slowing into the end.
pub(crate) fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_runs_to_its_end_and_stops_there() {
        let mut c = FxClock::new();
        assert!(c.is_idle());
        assert_eq!(c.progress(2.0), 0.0);
        c.advance(1.0, Some(2.0));
        assert_eq!(
            c.elapsed(),
            0.0,
            "a clock that has not started does not move"
        );
        c.start();
        c.advance(0.5, Some(2.0));
        assert!(c.is_running());
        assert!((c.progress(2.0) - 0.25).abs() < 1e-6);
        c.advance(5.0, Some(2.0));
        assert!(c.is_done());
        assert_eq!(c.elapsed(), 2.0);
        assert_eq!(c.progress(2.0), 1.0);
        c.advance(1.0, Some(2.0));
        assert_eq!(c.elapsed(), 2.0, "a done clock stays");
    }

    #[test]
    fn a_clock_without_an_end_runs_on() {
        let mut c = FxClock::running();
        for _ in 0..600 {
            c.advance(FRAME, None);
        }
        assert!(c.is_running());
        assert!((c.elapsed() - 10.0).abs() < 1e-3);
    }

    #[test]
    fn the_pointer_keeps_the_newer_zone_when_an_older_one_is_left_after_it() {
        let mut p = FxPointer::new();
        p.hover(1, 1, true);
        p.hover(2, 1, true);
        p.hover(1, 1, false);
        let (x, y) = p.at().unwrap();
        assert!((x - 2.5 / f32::from(ZONES)).abs() < 1e-6);
        assert!((y - 1.5 / f32::from(ZONES)).abs() < 1e-6);
        p.hover(2, 1, false);
        assert_eq!(p.at(), None);
    }

    #[test]
    fn noise_is_deterministic_and_in_range() {
        for i in 0..1000 {
            let v = rand01(7, i, 3);
            assert!((0.0..1.0).contains(&v));
            assert_eq!(v, rand01(7, i, 3));
        }
        assert_ne!(rand01(7, 1, 3), rand01(8, 1, 3));
    }
}
