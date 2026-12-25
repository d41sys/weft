//! [`Scroller`]: a strip of
//! items that scrolls, plainly, with arrow buttons that page through it, or on its own as a
//! marquee that pauses under the pointer, or as a ticker that shows one item at a time.

use std::rc::Rc;

use weft::{Align, Builtin, Color, Cx, El, Key, Role, col, el, row};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::effects::frames;
use crate::fade::{Fade, FadeEdge};
use crate::look::{Travel, switch_in};

/// The way a [`Scroller`] runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAxis {
    /// Side to side.
    #[default]
    Row,
    /// Up and down.
    Column,
}

/// What a marquee or ticker [`Scroller`] keeps: how far it has moved, the item a ticker shows,
/// and whether the pointer is over it. Keep one in the state and bind the scroller to it
/// ([`Scroller::marquee`], [`Scroller::ticker`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollerModel {
    offset: f32,
    shown: usize,
    hovered: bool,
    paused: bool,
}

impl ScrollerModel {
    /// A marquee at its start.
    pub fn new() -> ScrollerModel {
        ScrollerModel::default()
    }

    /// How far the strip has moved, px, within one copy of the items.
    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// How many items a ticker has gone through; it shows the item at this count modulo the
    /// number of items.
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// Takes a ticker on to its next item now.
    pub fn next(&mut self) {
        self.shown = self.shown.wrapping_add(1);
    }

    /// Whether the pointer is over it (it holds still then).
    pub fn is_hovered(&self) -> bool {
        self.hovered
    }

    /// Whether the app paused it.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Pauses or plays it.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }
}

/// Where a marquee that was at `offset` is after `seconds` at `speed` px a second, when one copy
/// of its items (with the gap after it) is `period` px long: it wraps round to the start.
///
/// ```
/// use weft_kit::marquee_step;
///
/// assert_eq!(marquee_step(10.0, 0.5, 40.0, 100.0), 30.0);
/// assert_eq!(marquee_step(90.0, 0.5, 40.0, 100.0), 10.0);
/// ```
pub fn marquee_step(offset: f32, seconds: f32, speed: f32, period: f32) -> f32 {
    if period <= 0.0 || !period.is_finite() {
        return 0.0;
    }
    (offset + seconds.max(0.0) * speed).rem_euclid(period)
}

/// The item an arrow of a [`Scroller`] brings into view to move about one view's length: the
/// view is `view` px long at `offset`, over `content` px of `count` items `gap` px apart, taken
/// as equally long. `None` when there is nothing further that way.
///
/// ```
/// use weft_kit::scroll_page_target;
///
/// // Ten items of 100 px, no gap, a view of 300 px at the start: forward brings item 5 in at
/// // the end of the view, so items 3, 4 and 5 show.
/// assert_eq!(scroll_page_target(0.0, 300.0, 1000.0, 10, 0.0, true), Some(5));
/// assert_eq!(scroll_page_target(300.0, 300.0, 1000.0, 10, 0.0, false), Some(0));
/// assert_eq!(scroll_page_target(0.0, 300.0, 1000.0, 10, 0.0, false), None);
/// ```
pub fn scroll_page_target(
    offset: f32,
    view: f32,
    content: f32,
    count: usize,
    gap: f32,
    forward: bool,
) -> Option<usize> {
    if count == 0 || view <= 0.0 || content <= view + 0.5 {
        return None;
    }
    let stride = (content + gap) / count as f32;
    let last = count - 1;
    if forward {
        if offset + view >= content - 0.5 {
            return None;
        }
        // The first item whose end is past the end of the view.
        let first_cut = ((offset + view + 0.5 + gap - stride) / stride)
            .ceil()
            .max(0.0) as usize;
        let page = ((offset + 2.0 * view + gap) / stride).floor() as usize;
        Some(page.saturating_sub(1).max(first_cut).min(last))
    } else {
        if offset <= 0.5 {
            return None;
        }
        // The last item whose start is before the start of the view.
        let last_cut = ((offset - 0.5) / stride).ceil() as usize;
        let page = ((offset - view) / stride).ceil().max(0.0) as usize;
        Some(page.min(last_cut.saturating_sub(1)).min(last))
    }
}

type ItemFn<S> = Rc<dyn Fn(&Cx, usize) -> El<S>>;

/// How a bound [`Scroller`] moves on its own.
#[derive(Clone, Copy)]
enum Auto {
    /// The strip runs at this many px a second.
    Marquee(f32),
    /// One item at a time, each held this many seconds.
    Ticker(f32),
}

/// A marquee's or a ticker's binding.
struct Marquee<S> {
    model: ScrollerModel,
    get: fn(&mut S) -> &mut ScrollerModel,
    motion: Auto,
}

/// A strip of items that scrolls. Plain, it scrolls by the wheel, the
/// keys and its bar. With [`Scroller::arrows`] the bar hides and a button at each end pages
/// through the items, greyed when there is nothing more that way, and [`Scroller::fade`] dissolves
/// the edge that has more beyond it. With [`Scroller::marquee`] it moves on its own, round and
/// round, and holds still while the pointer is over it, while something in it has the focus,
/// and under reduced motion (it is then a plain scroller). With [`Scroller::ticker`] it shows
/// one item at a time and swaps to the next after a hold: the next slips in from the end side
/// (a row) or rises into place (a column) while the one before fades where it was; it holds
/// still under the pointer, while something in it has the focus, and under reduced motion.
///
/// The items are `item(cx, i)` for `i` in `0..count`, keyed `{key}:item:{i}`; the strip that
/// scrolls is `{key}:track`.
pub struct Scroller<S> {
    key: Key,
    label: String,
    count: usize,
    item: ItemFn<S>,
    axis: ScrollAxis,
    gap: Option<f32>,
    length: Option<f32>,
    arrows: Option<(String, String)>,
    fade: bool,
    surface: Option<Color>,
    marquee: Option<Marquee<S>>,
}

impl<S: 'static> Scroller<S> {
    /// A scroller named `label` of `count` items made by `item`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        count: usize,
        item: impl Fn(&Cx, usize) -> El<S> + 'static,
    ) -> Scroller<S> {
        Scroller {
            key: key.into(),
            label: label.into(),
            count,
            item: Rc::new(item),
            axis: ScrollAxis::Row,
            gap: None,
            length: None,
            arrows: None,
            fade: false,
            surface: None,
            marquee: None,
        }
    }

    /// The way it runs (side to side by default).
    pub fn axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;
        self
    }

    /// The room between items, px (the theme's `s3` by default).
    pub fn gap(mut self, px: f32) -> Self {
        self.gap = Some(px.max(0.0));
        self
    }

    /// Its length along the way it runs, px: the height of a column (which needs one), the width
    /// of a row (the room it is given by default).
    pub fn length(mut self, px: f32) -> Self {
        self.length = Some(px.max(0.0));
        self
    }

    /// Buttons at each end, named `back` and `forward` for tools (keyed `{key}:prev` and
    /// `{key}:next`), that page through the items.
    pub fn arrows(mut self, back: impl Into<String>, forward: impl Into<String>) -> Self {
        self.arrows = Some((back.into(), forward.into()));
        self
    }

    /// Dissolves each edge that has more items beyond it.
    pub fn fade(mut self, on: bool) -> Self {
        self.fade = on;
        self
    }

    /// The colour behind the strip, which its fades dissolve into: the page's by default. On a
    /// card, give the card's.
    pub fn surface(mut self, color: Color) -> Self {
        self.surface = Some(color);
        self
    }

    /// Moves on its own at `speed` px a second, kept in `model`, which `get` finds in the state.
    pub fn marquee(
        mut self,
        model: &ScrollerModel,
        get: fn(&mut S) -> &mut ScrollerModel,
        speed: f32,
    ) -> Self {
        self.marquee = Some(Marquee {
            model: *model,
            get,
            motion: Auto::Marquee(speed.max(0.0)),
        });
        self
    }

    /// Shows one item at a time, kept in `model`, which `get` finds in the state, and swaps to
    /// the next every `hold` seconds.
    pub fn ticker(
        mut self,
        model: &ScrollerModel,
        get: fn(&mut S) -> &mut ScrollerModel,
        hold: f32,
    ) -> Self {
        self.marquee = Some(Marquee {
            model: *model,
            get,
            motion: Auto::Ticker(hold.max(0.5)),
        });
        self
    }

    /// Builds the scroller.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let track_key = format!("{key}:track");
        let gap = self.gap.unwrap_or(t.spacing.s3);
        let across = self.axis == ScrollAxis::Row;
        let state = cx.scroll(&track_key);
        let along = |s: weft::ScrollState| {
            if across {
                (s.offset.x, s.viewport.w, s.content.w)
            } else {
                (s.offset.y, s.viewport.h, s.content.h)
            }
        };
        let strip = |prefix: &str| {
            let mut strip = if across { row() } else { col() }.gap(gap);
            for i in 0..self.count {
                strip = strip.child(
                    el().key(format!("{key}:{prefix}:{i}"))
                        .child((self.item)(cx, i)),
                );
            }
            strip
        };
        let mut track = if across {
            row().key(track_key.as_str()).scroll_x()
        } else {
            col().key(track_key.as_str()).scroll_y()
        };
        track = match (across, self.length) {
            (true, Some(px)) => track.w(px),
            (true, None) => track.w_full(),
            (false, Some(px)) => track.h(px).w_full(),
            (false, None) => track.grow(1.0).min_h(0.0).w_full(),
        };

        if let Some(Marquee {
            model,
            get,
            motion: Auto::Ticker(hold),
        }) = self.marquee
        {
            let still =
                model.hovered || model.paused || cx.focus_within(&key) || cx.reduced_motion();
            let mut root = el()
                .key(self.key)
                .role(Role::Group)
                .label(self.label)
                .clip()
                .on_hover(move |s, over| get(s).hovered = over);
            if self.count == 0 {
                return root;
            }
            let i = model.shown % self.count;
            let travel = if across {
                Travel::Forward
            } else {
                Travel::Fade
            };
            let shown = switch_in(
                format!("{key}:item:{i}"),
                travel,
                t,
                el().child((self.item)(cx, i)),
            );
            root = match self.length {
                Some(px) if across => root.w(px),
                Some(px) => root.h(px).w_full(),
                None => root.w_full(),
            }
            .child(shown);
            // The swap only moves what is drawn: off screen the ticker holds its item.
            if !still && self.count > 1 {
                root = root.on_visible_interval_with(hold, move |s, _| get(s).shown += 1);
            }
            return root;
        }

        if let Some(Marquee {
            model,
            get,
            motion: Auto::Marquee(speed),
        }) = self.marquee
            && !cx.reduced_motion()
        {
            let rtl = cx.direction() == Some(weft::Direction::Rtl);
            let period = state.map(|s| (along(s).2 + gap) / 2.0).unwrap_or(0.0);
            let shift = -model.offset;
            let moved = match (across, rtl) {
                (true, false) => strip("item").translate(shift, 0.0),
                (true, true) => strip("item").translate(-shift, 0.0),
                (false, _) => strip("item").translate(0.0, shift),
            };
            let copy = strip("copy").a11y_hidden(true);
            let copy = match (across, rtl) {
                (true, false) => copy.translate(shift, 0.0),
                (true, true) => copy.translate(-shift, 0.0),
                (false, _) => copy.translate(0.0, shift),
            };
            let both = if across { row() } else { col() }
                .gap(gap)
                .child(moved)
                .child(copy);
            track = if across {
                track.hide_bar_x()
            } else {
                track.hide_bar_y()
            }
            .child(both);
            let still = model.hovered || model.paused || cx.focus_within(&key);
            let root = el()
                .key(self.key)
                .role(Role::Group)
                .label(self.label)
                .clip()
                .on_hover(move |s, over| get(s).hovered = over)
                .child(track);
            return frames(root, cx, !still && period > 0.0, move |s, dt| {
                let model = get(s);
                model.offset = marquee_step(model.offset, dt, speed, period);
            });
        }

        let (offset, view, content) = state.map(along).unwrap_or((0.0, 0.0, 0.0));
        let back = offset > 0.5;
        let more = offset + view < content - 0.5;
        if self.arrows.is_some() {
            track = if across {
                track.hide_bar_x()
            } else {
                track.hide_bar_y()
            };
        }
        track = track.child(strip("item"));
        let mut frame = el().clip().child(track);
        frame = if across {
            frame.grow(1.0).min_w(0.0)
        } else {
            frame.w_full()
        };
        if self.fade {
            let (start, end) = if across {
                (FadeEdge::Start, FadeEdge::End)
            } else {
                (FadeEdge::Top, FadeEdge::Bottom)
            };
            let depth = t.spacing.s6;
            let base = self.surface.unwrap_or(t.colors.page);
            if back {
                frame = frame.child(Fade::new(start).size(depth).base(base).build(cx));
            }
            if more {
                frame = frame.child(Fade::new(end).size(depth).base(base).build(cx));
            }
        }
        let root = if across { row() } else { col() }
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s2);
        let root = if across {
            root.w_full()
        } else {
            root.w_full().grow(1.0).min_h(0.0)
        };
        let Some((back_label, forward_label)) = self.arrows else {
            return root.child(frame);
        };
        let count = self.count;
        let arrow = |suffix: &str, label: String, glyph: Builtin, forward: bool, on: bool| {
            let prefix = key.clone();
            IconButton::new(format!("{key}:{suffix}"), label, glyph)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Compact)
                .disabled(!on)
                .on_press(move |_, a| {
                    if let Some(i) = scroll_page_target(offset, view, content, count, gap, forward)
                    {
                        a.glide_into_view(format!("{prefix}:item:{i}"));
                    }
                })
                .build(cx)
                .radius(t.radii.pill)
        };
        let (prev_glyph, next_glyph) = if across {
            (Builtin::ChevronLeft, Builtin::ChevronRight)
        } else {
            (Builtin::ChevronUp, Builtin::ChevronDown)
        };
        root.child(arrow("prev", back_label, prev_glyph, false, back))
            .child(frame)
            .child(arrow("next", forward_label, next_glyph, true, more))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marquee_wraps_round_and_holds_without_a_period() {
        assert_eq!(marquee_step(0.0, 1.0, 30.0, 100.0), 30.0);
        assert_eq!(marquee_step(95.0, 0.25, 40.0, 100.0), 5.0);
        assert_eq!(marquee_step(42.0, 1.0, 30.0, 0.0), 0.0);
        assert_eq!(marquee_step(10.0, -1.0, 30.0, 100.0), 10.0);
    }

    #[test]
    fn an_arrow_pages_by_about_a_view_and_stops_at_the_ends() {
        // Ten items of 100 px, 10 px apart: 1090 px of content, a view of 320.
        let (content, gap) = (1090.0, 10.0);
        assert_eq!(
            scroll_page_target(0.0, 320.0, content, 10, gap, true),
            Some(4)
        );
        assert_eq!(
            scroll_page_target(770.0, 320.0, content, 10, gap, true),
            None
        );
        assert_eq!(
            scroll_page_target(770.0, 320.0, content, 10, gap, false),
            Some(5)
        );
        assert_eq!(
            scroll_page_target(0.0, 2000.0, content, 10, gap, true),
            None
        );
        // Near the end, forward still reaches the last item.
        assert_eq!(
            scroll_page_target(700.0, 320.0, content, 10, gap, true),
            Some(9)
        );
    }
}
