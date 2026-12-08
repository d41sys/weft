//! [`RevealFx`]: content, or the words of a line, that slide in as they come into view, and
//! [`RevealScroll`], a scroll of items that each reveal themselves once, as they are scrolled
//! into view.

use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{Cx, El, Family, Key, Role, el, list, text, wrap_row};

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
}

/// Seconds the word at `index` takes to come in, so the words of a line arrive one after
/// another: each takes a little longer than the one before, up to ten words.
pub fn reveal_stagger(base: f32, index: usize) -> f32 {
    base + (index.min(10) as f32) * 0.045
}

/// What a [`RevealFx`] reveals.
enum Body<S> {
    Content(Box<El<S>>),
    Words(String),
}

/// Content that comes in as it comes into view (Once UI's `RevealFx`): it fades in from
/// `offset` px below its place ([`RevealStyle::Slide`]) or grows into focus
/// ([`RevealStyle::Focus`]). [`RevealFx::text`] reveals a line word by word. It plays when the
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
                    .enter(enter_of(style, self.duration, self.offset))
                    .child(*content),
            ),
            Body::Words(line) => {
                let sz = self.font_size.unwrap_or(t.text.lg.size);
                let weight = self.weight.unwrap_or(t.text.weight.semibold);
                let color = self
                    .tone
                    .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
                let lift = (sz * 0.72).round().max(self.offset.min(sz));
                let mut flow = wrap_row()
                    .key(self.key)
                    .role(Role::Text)
                    .gap((sz * 0.28).round());
                for (i, word) in line.split_whitespace().enumerate() {
                    let enter = enter_of(style, reveal_stagger(self.duration * 0.5, i), lift);
                    let mut glyphs = text(word.to_string())
                        .font_size(sz)
                        .weight(weight)
                        .color(color);
                    if self.mono {
                        glyphs = glyphs.family(Family::Mono);
                    }
                    let piece = el()
                        .key(format!("{k}:{generation}:{i}"))
                        .enter(enter)
                        .child(glyphs);
                    flow = flow.child(match style {
                        // The word rises out of a mask at its own baseline.
                        RevealStyle::Slide => el().clip().child(piece),
                        RevealStyle::Focus => piece,
                    });
                }
                flow.label(line)
            }
        }
    }
}

/// How an element of `style` comes in over `seconds` from `offset` px below.
fn enter_of(style: RevealStyle, seconds: f32, offset: f32) -> Transition {
    match style {
        RevealStyle::Slide => {
            Transition::fade(Motion::spring_bouncy(seconds, 0.04)).offset(0.0, offset)
        }
        RevealStyle::Focus => Transition::fade(Motion::ease(seconds))
            .scale(0.94)
            .offset(0.0, offset * 0.25),
    }
}

/// Which items of a [`RevealScroll`] have come into view. Keep one in the state and bind the
/// scroll to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RevealModel {
    seen: BTreeSet<usize>,
}

impl RevealModel {
    /// A scroll none of whose items has come into view.
    pub fn new() -> RevealModel {
        RevealModel::default()
    }

    /// Whether item `i` has come into view.
    pub fn is_revealed(&self, i: usize) -> bool {
        self.seen.contains(&i)
    }

    /// Marks the items in `rows` as come into view.
    pub fn reveal(&mut self, rows: Range<usize>) {
        self.seen.extend(rows);
    }

    /// Forgets them all: each reveals itself again.
    pub fn reset(&mut self) {
        self.seen.clear();
    }
}

type RowFn<S> = Rc<dyn Fn(&S, &Cx, usize) -> El<S>>;

/// A scroll of items that reveal themselves as they are scrolled into view (Once UI's `RevealFx`
/// with its scroll trigger): `item(state, cx, i)` for `i` in `0..count`, keyed `{key}:{i}`. An
/// item plays its [`RevealFx`] when the first px of it comes into the view, and once only: one
/// scrolled out and back shows at once ([`RevealScroll::replay`] plays it each time). The items
/// in view when the scroll first shows are not played.
///
/// It is a `list`, so only the items in view are built; that is what tells it when one comes
/// in. Before any item is measured the list guesses their height, and a guess that is short
/// builds (and counts as seen) items below the view: give [`RevealScroll::item_height`] when it
/// is known. Content outside such a scroll has no place in it to watch: give it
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
                // A revealed item keeps the shape of its reveal, without the entrance: one that
                // is playing goes on, one that comes back shows at once.
                let body = if once && get(s).is_revealed(i) {
                    el().key(fx.as_str())
                        .child(el().key(format!("{fx}:0")).child(content))
                } else {
                    RevealFx::new(fx, content)
                        .style(style)
                        .offset(offset)
                        .duration(duration)
                        .build(cx)
                };
                el().w_full().pad_xy(0.0, half).child(body)
            },
        )
        .overscan(0.0)
        .on_visible_rows(move |s, rows| get_mut(s).reveal(rows))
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
    fn later_words_take_longer_up_to_ten() {
        assert_eq!(reveal_stagger(0.3, 0), 0.3);
        assert!(reveal_stagger(0.3, 3) > reveal_stagger(0.3, 2));
        assert_eq!(reveal_stagger(0.3, 10), reveal_stagger(0.3, 40));
    }
}
