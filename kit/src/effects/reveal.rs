//! [`RevealFx`]: content, or the words of a line, that slide in as they come into view, and
//! [`RevealScroll`], a scroll of items that each reveal themselves once, as they are scrolled
//! into view.

use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{Cx, El, Family, Key, Role, ScrollState, el, list, row, text, wrap_row};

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

/// Seconds the piece at `index` waits before it comes in, `step` after the one before; from
/// the fortieth on they all wait as long, so a long line does not keep the reader waiting.
pub fn reveal_stagger(step: f32, index: usize) -> f32 {
    step.max(0.0) * index.min(40) as f32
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

    /// Seconds between one piece of [`RevealFx::text`] and the next (default `0.06` a word,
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
                let step = self.stagger.unwrap_or(if letters { 0.025 } else { 0.06 });
                let seconds = self.duration * 0.8;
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
                let mut flow = wrap_row()
                    .key(self.key)
                    .role(Role::Text)
                    .gap((sz * 0.28).round());
                let mut n = 0;
                for word in line.split_whitespace() {
                    if letters {
                        let mut run = row();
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

/// How an element of `style` comes in over `seconds` from `offset` px below, after `delay`.
fn enter_of(style: RevealStyle, seconds: f32, offset: f32, delay: f32) -> Transition {
    match style {
        RevealStyle::Slide => {
            Transition::fade(Motion::spring_bouncy(seconds, 0.04).delay(delay)).offset(0.0, offset)
        }
        RevealStyle::Focus => Transition::fade(Motion::ease(seconds).delay(delay))
            .scale(0.94)
            .offset(0.0, offset * 0.25),
        RevealStyle::Blur => Transition::fade(Motion::ease(seconds * 1.2).delay(delay))
            .scale(1.08)
            .offset(0.0, offset * 0.2),
    }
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
/// It is a `list`, so only the items near the view are built. Which items are in view it
/// reads from where the scroll is, taking the items as of one height: give
/// [`RevealScroll::item_height`] when it is known, so the guess holds before they are
/// measured. Content outside such a scroll has no place in it to watch: give it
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
            duration: 0.6,
            stagger: 0.07,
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

    /// Seconds an item takes to come in (default `0.6`).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = seconds.clamp(0.05, 5.0);
        self
    }

    /// Seconds between items that come into view together (default `0.07`).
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
        let count = self.count;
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
                let content = item(s, cx, i);
                let fx = format!("{fx_key}:{i}:fx");
                let model = get(s);
                // A row built as it scrolls in plays no entrance of its own, so it is first
                // built waiting, hidden in its place. Once the scroll reports it in view, it is
                // built again, revealed: that new subtree plays its entrance, waiting its turn
                // among the items that came in with it.
                let body = if model.is_revealed(i) {
                    RevealFx::new(fx, content)
                        .style(style)
                        .offset(offset)
                        .duration(duration)
                        .delay(reveal_stagger(stagger, model.turn(i)))
                        .replay(model.generation + 1)
                        .build(cx)
                } else {
                    el().key(fx.as_str())
                        .child(el().key(format!("{fx}:wait")).opacity(0.0).child(content))
                };
                el().w_full().pad_xy(0.0, half).child(body)
            },
        )
        .overscan(0.0)
        // What the view shows, not what the list has built: before its first layout a list
        // builds rows for the height of the window, and keeps them.
        .on_scroll(move |s, view| {
            let Some(rows) = rows_in_view(count, view) else {
                return;
            };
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

/// The items a scroll of `count` shows at `view`, taking them as of one height (the content's
/// over the count); `None` before it is laid out.
fn rows_in_view(count: usize, view: ScrollState) -> Option<Range<usize>> {
    let (top, seen) = (view.offset.y.max(0.0), view.viewport.h);
    if count == 0 || seen <= 0.0 || view.content.h <= 0.0 {
        return None;
    }
    let each = view.content.h / count as f32;
    let first = ((top / each).floor() as usize).min(count);
    let last = (((top + seen) / each).ceil() as usize).clamp(first, count);
    Some(first..last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_pieces_wait_longer_up_to_forty() {
        assert_eq!(reveal_stagger(0.05, 0), 0.0);
        assert!(reveal_stagger(0.05, 3) > reveal_stagger(0.05, 2));
        assert_eq!(reveal_stagger(0.05, 40), reveal_stagger(0.05, 90));
    }

    #[test]
    fn the_rows_in_view_are_the_ones_the_view_spans() {
        let at = |y: f32| ScrollState {
            offset: weft::Point::new(0.0, y),
            content: weft::Size::new(300.0, 2400.0),
            viewport: weft::Size::new(300.0, 240.0),
            at_end: false,
        };
        assert_eq!(rows_in_view(24, at(0.0)), Some(0..3));
        assert_eq!(rows_in_view(24, at(150.0)), Some(1..4));
        assert_eq!(rows_in_view(24, at(2160.0)), Some(21..24));
        let unlaid = ScrollState {
            viewport: weft::Size::new(300.0, 0.0),
            ..at(0.0)
        };
        assert_eq!(rows_in_view(24, unlaid), None);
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
