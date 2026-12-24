//! [`TextSwap`]: one text takes another's place.

use std::collections::BTreeMap;

use weft::motion::{Motion, Transition};
use weft::{Cx, El, Key, Role, el};

use super::face::{Face, Ink, face_options, letters};
use crate::effects::{FRAME, FxClock, letter_scramble, rand01};
use crate::look::{eased_width, quick, slip_spring};

/// How a [`TextSwap`] puts the new text where the old one was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwapWay {
    /// The letters that differ roll up, one after another; those that stay do not move.
    #[default]
    Roll,
    /// Random letters that settle from the start to the end. It needs a clock
    /// ([`TextSwap::bind`]); without one it blurs.
    Scramble,
    /// Each letter on a plate that flaps over, like a departure board.
    Flap,
    /// Each letter on a reel that spins down to it.
    Slots,
    /// Letters both texts have travel to their new places; the others fade.
    Morph,
    /// The new text pushes the old one out.
    Push,
    /// The old text blurs away as the new one comes into focus.
    Blur,
}

impl SwapWay {
    /// Every way, for a picker.
    pub const ALL: [SwapWay; 7] = [
        SwapWay::Roll,
        SwapWay::Scramble,
        SwapWay::Flap,
        SwapWay::Slots,
        SwapWay::Morph,
        SwapWay::Push,
        SwapWay::Blur,
    ];
}

/// Where the app keeps the clock a scramble runs on.
type ClockGet<S> = fn(&mut S) -> &mut FxClock;

/// What scrambled letters and reels are drawn from: nothing much wider than a letter.
const NOISE: &str = "ABCDEFGHJKLNPRSTUVXYZ23456789";

/// A character to pass by on the way to `ch`, a digit for a digit and of its case.
fn noise_like(ch: char, at: f32) -> char {
    let pick = |set: &str| {
        let n = (at * set.len() as f32) as usize;
        set.chars().nth(n.min(set.len() - 1)).unwrap_or(ch)
    };
    if ch.is_numeric() {
        pick("0123456789")
    } else if ch.is_lowercase() {
        pick(NOISE).to_ascii_lowercase()
    } else {
        pick(NOISE)
    }
}

/// Seconds the whole of a scramble takes.
const SCRAMBLE: f32 = 0.6;
/// Letters a reel passes before it lands.
const REEL: usize = 5;
/// The longest the last letter waits after the first, seconds.
const SPREAD: f32 = 0.2;

/// Text in a slot: give it another value and it takes the old one's place in the chosen
/// [`SwapWay`], while the slot eases to its new width. The state is the value; a scramble also
/// needs a [`FxClock`] the app keeps, binds with [`TextSwap::bind`] and starts when it changes
/// the value.
///
/// Under reduced motion the texts only cross-fade. Assistive tools read the value.
pub struct TextSwap<S> {
    key: Key,
    value: String,
    way: SwapWay,
    face: Face,
    clock: Option<(FxClock, ClockGet<S>)>,
}

impl<S: 'static> TextSwap<S> {
    /// Shows `value`.
    pub fn new(key: impl Into<Key>, value: impl Into<String>) -> TextSwap<S> {
        TextSwap {
            key: key.into(),
            value: value.into(),
            way: SwapWay::default(),
            face: Face::default(),
            clock: None,
        }
    }

    face_options!();

    /// How the new text takes the old one's place (default [`SwapWay::Roll`]).
    pub fn way(mut self, way: SwapWay) -> Self {
        self.way = way;
        self
    }

    /// The clock a scramble runs on, and where the app keeps it.
    pub fn bind(mut self, clock: &FxClock, get: fn(&mut S) -> &mut FxClock) -> Self {
        self.clock = Some((*clock, get));
        self
    }

    /// Builds the slot.
    pub fn build(self, cx: &Cx) -> El<S> {
        let ink = self.face.ink(cx, cx.theme().text.lg.size);
        let way = match self.way {
            SwapWay::Scramble if self.clock.is_none() => SwapWay::Blur,
            way => way,
        };
        let slot = eased_width(
            el().key(self.key.clone())
                .role(Role::Text)
                .label(self.value.clone()),
        );
        match way {
            SwapWay::Push | SwapWay::Blur => slot.clip().child(self.whole(cx, &ink, way)),
            SwapWay::Scramble => self.scramble(cx, &ink, slot),
            SwapWay::Morph => slot.child(self.morph(cx, &ink)),
            SwapWay::Roll | SwapWay::Flap | SwapWay::Slots => slot.child(self.cells(cx, &ink, way)),
        }
    }

    /// The text as one piece, keyed by what it says.
    fn whole(&self, cx: &Cx, ink: &Ink, way: SwapWay) -> El<S> {
        let out = quick(cx.theme());
        let dx = ink.size * 2.0;
        let (enter, exit) = if way == SwapWay::Push {
            (
                Transition::fade(slip_spring()).offset(dx, 0.0).along_line(),
                Transition::fade(out).offset(-dx, 0.0).along_line(),
            )
        } else {
            (
                Transition::fade(Motion::ease(0.26)).blur(ink.size * 0.25),
                Transition::fade(out).blur(ink.size * 0.25),
            )
        };
        ink.glyphs(self.value.clone())
            .wrap(false)
            .key(format!("{}:is:{}", self.key, self.value))
            .enter(enter)
            .exit(exit)
    }

    /// One cell a letter, each changing on its own when its letter does.
    fn cells(&self, cx: &Cx, ink: &Ink, way: SwapWay) -> El<S> {
        let count = self.value.chars().count();
        let step = 0.03_f32.min(SPREAD / count.saturating_sub(1).max(1) as f32);
        let h = ink.line();
        let out = quick(cx.theme());
        let c = &cx.theme().colors;
        let flap = way == SwapWay::Flap;
        let mut row = letters(&self.value).gap(if flap { 2.0 } else { 0.0 });
        for (i, ch) in self.value.chars().enumerate() {
            let delay = step * i as f32;
            let k = format!("{}:{i}:{ch}", self.key);
            let glyph = |ch: char| ink.letter::<S>(ch).h(h);
            let content = match way {
                // A space has no reel.
                SwapWay::Slots if ch.is_whitespace() => glyph(ch).key(k),
                SwapWay::Slots => {
                    // The letter it lands on on top, those it passes under it: it starts
                    // showing the last and runs down to the first.
                    // Only the letter it lands on takes room; the others hang under it.
                    let mut reel = el().key(k).align(weft::Align::Center).child(glyph(ch));
                    for n in 0..REEL {
                        let at = rand01(i as u64, n as u64, u64::from(ch));
                        reel = reel.child(
                            el().absolute()
                                .left(-ink.size)
                                .right(-ink.size)
                                .top(h * (n + 1) as f32)
                                .center()
                                .child(glyph(noise_like(ch, at))),
                        );
                    }
                    let spin = Motion::ease(0.45 + delay * 1.5);
                    el().h(h).clip().child(
                        reel.enter(Transition::new(spin).offset(0.0, -h * REEL as f32))
                            .exit(Transition::fade(out).offset(0.0, h).blur(2.0)),
                    )
                }
                SwapWay::Flap => el().h(h).child(
                    glyph(ch)
                        .key(k)
                        .transform_origin(0.5, 0.5)
                        .enter(
                            Transition::fade(Motion::ease(0.22).delay(delay + 0.08))
                                .offset(0.0, -h * 0.45)
                                .scale(0.6),
                        )
                        .exit(Transition::fade(out).offset(0.0, h * 0.45).scale(0.6)),
                ),
                _ => el().h(h).clip().child(
                    glyph(ch)
                        .key(k)
                        .enter(
                            Transition::fade(Motion::ease(0.26).delay(delay))
                                .offset(0.0, h * 0.7)
                                .blur(2.0),
                        )
                        .exit(Transition::fade(out).offset(0.0, -h * 0.7).blur(2.0)),
                ),
            };
            let mut cell = el()
                .key(format!("{}:cell:{i}", self.key))
                .align(weft::Align::Center)
                .child(content);
            if flap {
                // A plate with the hinge across its middle.
                cell = cell
                    .w((ink.size * 0.9).round())
                    .h(h + 6.0)
                    .justify(weft::Justify::Center)
                    .clip()
                    .fill(c.sunken)
                    .radius(cx.theme().radii.small)
                    .child(
                        el().absolute()
                            .left(0.0)
                            .right(0.0)
                            .top((h + 6.0) / 2.0)
                            .h(1.0)
                            .fill(c.page),
                    );
            }
            row = row.child(cell);
        }
        row
    }

    /// Letters keyed by which one of their kind they are, so one that stays in the text moves
    /// with its key.
    fn morph(&self, cx: &Cx, ink: &Ink) -> El<S> {
        let mut seen: BTreeMap<char, usize> = BTreeMap::new();
        let mut row = letters(&self.value).key(format!("{}:morph", self.key));
        for ch in self.value.chars() {
            let n = seen.entry(ch).or_default();
            row = row.child(
                ink.letter(ch)
                    .key(format!("{}:m:{ch}:{n}", self.key))
                    .animate(Motion::spring_bouncy(0.3, 0.05))
                    .enter(Transition::fade(Motion::ease(0.24).delay(0.08)).blur(3.0))
                    .exit(Transition::fade(quick(cx.theme())).blur(3.0)),
            );
            *n += 1;
        }
        row
    }

    fn scramble(&self, cx: &Cx, ink: &Ink, slot: El<S>) -> El<S> {
        let Some((clock, get)) = self.clock else {
            return slot;
        };
        let running = clock.is_running() && !cx.reduced_motion();
        let shown = if running {
            let progress = clock.progress(SCRAMBLE);
            let tick = (clock.elapsed() / 0.05) as u64;
            letter_scramble(&self.value, progress, tick, NOISE, 0x5750)
        } else {
            self.value.clone()
        };
        let mut row = letters(&self.value);
        for (i, (ch, real)) in shown.chars().zip(self.value.chars()).enumerate() {
            let settled = ch == real;
            let ch = if real.is_lowercase() {
                ch.to_lowercase().next().unwrap_or(ch)
            } else {
                ch
            };
            // A noise letter takes the room of the letter it will be, so nothing jitters.
            let cell = el()
                .key(format!("{}:s:{i}", self.key))
                .align(weft::Align::Center)
                .child(ink.letter(real).opacity(if settled { 1.0 } else { 0.0 }));
            row = row.child(if settled {
                cell
            } else {
                let mut noise = *ink;
                noise.color = cx.theme().colors.text_muted;
                cell.child(
                    el().absolute()
                        .left(-ink.size * 0.3)
                        .right(-ink.size * 0.3)
                        .top(0.0)
                        .center()
                        .child(noise.glyphs(ch.to_string()).wrap(false)),
                )
            });
        }
        let slot = slot.child(row);
        if !running {
            return slot;
        }
        slot.on_visible_interval_with(FRAME, move |s, a| {
            get(s).advance(a.elapsed(), Some(SCRAMBLE));
        })
    }
}
