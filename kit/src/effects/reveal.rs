//! [`RevealFx`]: content, or the words of a line, that slide in as they come into view, and
//! [`RevealScroll`], a scroll of items that each reveal themselves once, as they are scrolled
//! into view.

use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{Cx, El, Family, Key, Role, el, list, text};

use super::clock::{letter_row, word_flow};

use crate::choice::Tone;
use crate::look::tone_ink;

/// How a [`RevealFx`] comes in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealStyle {
    /// Fades in rising from below its place; the words of a line rise out of a mask at their
    /// baseline.
    #[default]
    Slide,
    /// Fades in growing into focus, with a slight lift.
    Focus,
    /// Fades in settling from a little larger than its place, as if out of a blur, with a
    /// slight lift.
    Blur,
}

/// How [`RevealFx::text`] splits its line: each piece comes in a little after the one before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum RevealSplit {
    /// Word by word.
    #[default]
    Words,
    /// Letter by letter; a word still wraps whole.
    Letters,
}

/// The longest the pieces of one reveal wait after the first, in seconds: with the piece's own
/// time the whole reveal stays within about 0.8 s.
const SPREAD: f32 = 0.3;

/// Seconds the piece at `index` waits, `step` after the one before, up to 0.3 s.
pub fn reveal_stagger(step: f32, index: usize) -> f32 {
    (step.max(0.0) * index as f32).min(SPREAD)
}

fn stagger_step(step: f32, count: usize) -> f32 {
    step.min(SPREAD / count.saturating_sub(1).max(1) as f32)
}

/// What a [`RevealFx`] reveals.
enum Body<S> {
    Content(Box<El<S>>),
    Words(String),
}

/// Content that comes in as it comes into view (Once UI's `RevealFx`): it fades in from
/// `offset` px below its place ([`RevealStyle::Slide`]), grows into focus
/// ([`RevealStyle::Focus`]) or settles out of a blur ([`RevealStyle::Blur`]).
/// [`RevealFx::text`] reveals a line word by word, or letter by letter with
/// [`RevealFx::letters`], each piece [`RevealFx::stagger`] after the one before. It plays when the
/// element enters the tree: in a `list`, as its row scrolls into view; a new `replay` number
/// plays it again.
///
/// It is the renderer's own enter transition, so the view does not run while it plays and
/// nothing is left running after it. Under reduced motion it only fades.
pub struct RevealFx<S> {
    key: Key,
    body: Body<S>,
    style: RevealStyle,
    offset: f32,
    duration: f32,
    delay: f32,
    stagger: Option<f32>,
    split: RevealSplit,
    replay: u64,
    font_size: Option<f32>,
    weight: Option<u16>,
    mono: bool,
    tone: Option<Tone>,
}

impl<S: 'static> RevealFx<S> {
    /// Reveals `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> RevealFx<S> {
        RevealFx::of(key.into(), Body::Content(Box::new(content)))
    }

    /// Reveals the words of `line` one after another.
    pub fn text(key: impl Into<Key>, line: impl Into<String>) -> RevealFx<S> {
        RevealFx::of(key.into(), Body::Words(line.into()))
    }

    fn of(key: Key, body: Body<S>) -> RevealFx<S> {
        RevealFx {
            key,
            body,
            style: RevealStyle::Slide,
            offset: 16.0,
            duration: 0.6,
            delay: 0.0,
            stagger: None,
            split: RevealSplit::Words,
            replay: 0,
            font_size: None,
            weight: None,
            mono: false,
            tone: None,
        }
    }

    /// How it comes in (default [`RevealStyle::Slide`]).
    pub fn style(mut self, style: RevealStyle) -> Self {
        self.style = style;
        self
    }

    /// How far below its place it starts, in logical px (default `16`; for words, a share of
    /// the type size).
    pub fn offset(mut self, px: f32) -> Self {
        self.offset = px.max(0.0);
        self
    }

    /// Seconds it takes (default `0.6`).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = seconds.clamp(0.05, 5.0);
        self
    }

    /// Seconds it waits before it comes in (default `0`), to follow something else in.
    pub fn delay(mut self, seconds: f32) -> Self {
        self.delay = seconds.clamp(0.0, 5.0);
        self
    }

    /// Splits the line of [`RevealFx::text`] letter by letter instead of word by word.
    pub fn letters(mut self) -> Self {
        self.split = RevealSplit::Letters;
        self
    }

    /// Seconds between one piece of [`RevealFx::text`] and the next (default `0.05` a word,
    /// `0.025` a letter).
    pub fn stagger(mut self, seconds: f32) -> Self {
        self.stagger = Some(seconds.clamp(0.0, 1.0));
        self
    }

    /// Plays it again whenever this number changes.
    pub fn replay(mut self, generation: u64) -> Self {
        self.replay = generation;
        self
    }

    /// The size of the words of [`RevealFx::text`] in logical px (default the theme's `lg`).
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px.max(8.0));
        self
    }

    /// The weight of the words of [`RevealFx::text`] (default semibold).
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight.clamp(100, 900));
        self
    }

    /// Sets the words of [`RevealFx::text`] in the monospace face.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// Colours the words of [`RevealFx::text`] with a tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Builds the reveal.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_owned();
        let generation = self.replay;
        let style = self.style;
        match self.body {
            Body::Content(content) => el().key(self.key).child(
                el().key(format!("{k}:{generation}"))
                    .enter(enter_of(style, self.duration, self.offset, self.delay))
                    .child(*content),
            ),
            Body::Words(line) => {
                let sz = self.font_size.unwrap_or(t.text.lg.size);
                let weight = self.weight.unwrap_or(t.text.weight.semibold);
                let color = self
                    .tone
                    .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
                let lift = (sz * 0.72).round().max(self.offset.min(sz));
                let letters = self.split == RevealSplit::Letters;
                let step = self.stagger.unwrap_or(if letters { 0.025 } else { 0.05 });
                let seconds = self.duration * 0.8;
                let pieces = if letters {
                    line.chars().filter(|c| !c.is_whitespace()).count()
                } else {
                    line.split_whitespace().count()
                };
                let step = stagger_step(step, pieces);
                let mono = self.mono;
                let glyphs = |s: String| {
                    let g = text(s).font_size(sz).weight(weight).color(color);
                    if mono { g.family(Family::Mono) } else { g }
                };
                // One piece, keyed so a new `replay` builds it new, waiting its turn.
                let piece = |n: usize, body: El<S>| {
                    let enter =
                        enter_of(style, seconds, lift, self.delay + reveal_stagger(step, n));
                    let piece = el()
                        .key(format!("{k}:{generation}:{n}"))
                        .enter(enter)
                        .child(body);
                    match style {
                        // It rises out of a mask at its own baseline.
                        RevealStyle::Slide => el().clip().child(piece),
                        RevealStyle::Focus | RevealStyle::Blur => piece,
                    }
                };
                // The words run in the order the line reads, whatever the window's direction.
                let mut flow = word_flow(&line)
                    .key(self.key)
                    .role(Role::Text)
                    .gap((sz * 0.28).round());
                let mut n = 0;
                for word in line.split_whitespace() {
                    if letters {
                        // The letters of a word run the way the word reads.
                        let mut run = letter_row(word);
                        for ch in word.chars() {
                            run = run.child(piece(n, glyphs(ch.to_string())));
                            n += 1;
                        }
                        flow = flow.child(run);
                    } else {
                        flow = flow.child(piece(n, glyphs(word.to_string())));
                        n += 1;
                    }
                }
                flow.label(line)
            }
        }
    }
}

/// Where an element of `style` starts out from before it comes in: px below its place and its
/// scale.
fn hidden_pose(style: RevealStyle, offset: f32) -> (f32, f32) {
    match style {
        RevealStyle::Slide => (offset, 1.0),
        RevealStyle::Focus => (offset * 0.25, 0.94),
        RevealStyle::Blur => (offset * 0.2, 1.08),
    }
}

/// How an element of `style` comes in over `seconds` from `offset` px below, after `delay`:
/// it slows into its place, with no overshoot.
fn enter_of(style: RevealStyle, seconds: f32, offset: f32, delay: f32) -> Transition {
    let (dy, scale) = hidden_pose(style, offset);
    let t = Transition::fade(Motion::ease(seconds).delay(delay)).offset(0.0, dy);
    if scale == 1.0 { t } else { t.scale(scale) }
}

/// Which items of a [`RevealScroll`] have come into view. Keep one in the state and bind the
/// scroll to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RevealModel {
    /// Each item come into view, with its place among those that came in with it.
    seen: BTreeMap<usize, u16>,
    /// The items in view when last told.
    shown: Range<usize>,
    /// One more each time it forgets them all, so those in view play again.
    generation: u64,
}

impl RevealModel {
    /// A scroll none of whose items has come into view.
    pub fn new() -> RevealModel {
        RevealModel::default()
    }

    /// Whether item `i` has come into view.
    pub fn is_revealed(&self, i: usize) -> bool {
        self.seen.contains_key(&i)
    }

    /// Marks the items in `rows` as come into view; those new to it are numbered in order, so
    /// they come in one after another.
    pub fn reveal(&mut self, rows: Range<usize>) {
        self.shown = rows.clone();
        let mut turn = 0u16;
        for i in rows {
            self.seen.entry(i).or_insert_with(|| {
                turn = turn.saturating_add(1);
                turn - 1
            });
        }
    }

    /// Forgets the items outside `rows`: each reveals itself again when it comes back.
    pub fn keep(&mut self, rows: Range<usize>) {
        self.seen.retain(|i, _| rows.contains(i));
    }

    /// The place of item `i` among the items that came into view with it.
    fn turn(&self, i: usize) -> usize {
        self.seen.get(&i).map_or(0, |&n| usize::from(n))
    }

    /// Forgets them all: those in view play again now, the others as they come into view.
    pub fn reset(&mut self) {
        self.seen.clear();
        self.generation += 1;
        self.reveal(self.shown.clone());
    }
}

type RowFn<S> = Rc<dyn Fn(&S, &Cx, usize) -> El<S>>;

/// A scroll of items that reveal themselves as they are scrolled into view (Once UI's `RevealFx`
/// with its scroll trigger): `item(state, cx, i)` for `i` in `0..count`, keyed `{key}:{i}`. An
/// item plays its [`RevealFx`] when the first px of it comes into the view, and once only: one
/// scrolled out and back shows at once ([`RevealScroll::replay`] plays it each time). Items
/// that come in together, as the ones in view when the scroll first shows, come in one after
/// another, [`RevealScroll::stagger`] apart.
///
/// It is a `list`, so only the items near the view are built, and which items are in view it
/// takes from where the list laid them out, so items of any height reveal as they show. Give
/// [`RevealScroll::item_height`] when it is known, so the first view builds only what it
/// shows. Content outside such a scroll has no place in it to watch: give it
/// [`RevealFx::replay`] when the app knows.
pub struct RevealScroll<S> {
    key: Key,
    count: usize,
    item: RowFn<S>,
    get: fn(&S) -> &RevealModel,
    get_mut: fn(&mut S) -> &mut RevealModel,
    style: RevealStyle,
    offset: f32,
    duration: f32,
    stagger: f32,
    gap: f32,
    height: Option<f32>,
    item_height: Option<f32>,
    once: bool,
}

impl<S: 'static> RevealScroll<S> {
    /// A scroll of `count` items made by `item`, its model found by `get` and `get_mut`.
    pub fn new(
        key: impl Into<Key>,
        count: usize,
        item: impl Fn(&S, &Cx, usize) -> El<S> + 'static,
        get: fn(&S) -> &RevealModel,
        get_mut: fn(&mut S) -> &mut RevealModel,
    ) -> RevealScroll<S> {
        RevealScroll {
            key: key.into(),
            count,
            item: Rc::new(item),
            get,
            get_mut,
            style: RevealStyle::Slide,
            offset: 16.0,
            duration: 0.45,
            stagger: 0.04,
            gap: 0.0,
            height: None,
            item_height: None,
            once: true,
        }
    }

    /// How each item comes in (default [`RevealStyle::Slide`]).
    pub fn style(mut self, style: RevealStyle) -> Self {
        self.style = style;
        self
    }

    /// How far below its place an item starts, px (default `16`).
    pub fn offset(mut self, px: f32) -> Self {
        self.offset = px.max(0.0);
        self
    }

    /// Seconds an item takes to come in (default `0.45`).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = seconds.clamp(0.05, 5.0);
        self
    }

    /// Seconds between items that come into view together (default `0.04`); those in view
    /// together all come in within 0.3 s.
    pub fn stagger(mut self, seconds: f32) -> Self {
        self.stagger = seconds.clamp(0.0, 1.0);
        self
    }

    /// The room between items, px.
    pub fn gap(mut self, px: f32) -> Self {
        self.gap = px.max(0.0);
        self
    }

    /// The height of the scroll, px (the room it is given by default).
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px.max(0.0));
        self
    }

    /// The height of an item before it is built, px (with the gap), so the first view builds
    /// only the items it shows.
    pub fn item_height(mut self, px: f32) -> Self {
        self.item_height = Some(px.max(1.0));
        self
    }

    /// Plays an item each time it comes into view, not only the first.
    pub fn replay(mut self, on: bool) -> Self {
        self.once = !on;
        self
    }

    /// Builds the scroll.
    pub fn build(self, _cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        let (get, get_mut, item) = (self.get, self.get_mut, self.item);
        let (style, offset, duration, once) = (self.style, self.offset, self.duration, self.once);
        let stagger = self.stagger;
        let half = self.gap / 2.0;
        let row_key = key.clone();
        let fx_key = key.clone();
        let mut scroll = list(
            self.key,
            self.count,
            move |i| format!("{row_key}:{i}"),
            move |s: &S, cx: &Cx, i| {
                let model = get(s);
                // A row built as it scrolls in plays no entrance of its own, so it is first
                // built waiting, hidden where it starts out from. Once the list reports it in
                // view, the same element moves to its place, waiting its turn among the items
                // that came in with it. A reset builds it new, under a new key, and it enters.
                let revealed = model.is_revealed(i);
                let step = stagger_step(stagger, model.shown.len());
                let delay = reveal_stagger(step, model.turn(i));
                let (dy, scale) = if revealed || cx.reduced_motion() {
                    (0.0, 1.0)
                } else {
                    hidden_pose(style, offset)
                };
                let mut body = el()
                    .key(format!("{fx_key}:{i}:{}", model.generation))
                    .opacity(if revealed { 1.0 } else { 0.0 })
                    .translate(0.0, dy)
                    .scale(scale)
                    .animate(Motion::ease(duration).delay(delay))
                    .child(item(s, cx, i));
                if revealed {
                    body = body.enter(enter_of(style, duration, offset, delay));
                }
                el().w_full().pad_xy(0.0, half).child(body)
            },
        )
        .overscan(0.0)
        .on_rows_in_view(move |s, rows| {
            let model = get_mut(s);
            if !once {
                model.keep(rows.clone());
            }
            model.reveal(rows);
        })
        .w_full()
        .scroll_y();
        if let Some(px) = self.item_height {
            scroll = scroll.estimate(move |_| px);
        }
        scroll = match self.height {
            Some(h) => scroll.h(h),
            None => scroll.grow(1.0).min_h(0.0),
        };
        scroll
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_pieces_wait_longer_and_all_of_them_within_the_spread() {
        let short = stagger_step(0.05, 5);
        let long = stagger_step(0.05, 90);
        assert_eq!(reveal_stagger(short, 0), 0.0);
        assert!(reveal_stagger(short, 3) > reveal_stagger(short, 2));
        assert!((reveal_stagger(short, 3) - 0.15).abs() < 1e-6);
        assert!((reveal_stagger(long, 89) - SPREAD).abs() < 1e-5);
    }

    #[test]
    fn items_that_come_in_together_take_turns_and_replay_forgets_the_rest() {
        let mut m = RevealModel::new();
        m.reveal(0..3);
        assert_eq!((m.turn(0), m.turn(2)), (0, 2));
        m.reveal(2..5);
        assert_eq!(m.turn(2), 2, "one already in keeps its turn");
        assert_eq!(
            (m.turn(3), m.turn(4)),
            (0, 1),
            "the new ones count from the first"
        );
        m.keep(3..5);
        assert!(!m.is_revealed(0) && m.is_revealed(4));
    }
}
