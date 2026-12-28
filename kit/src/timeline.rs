//! [`Timeline`] and [`TimelineItem`]: a sequence of events in a [`TimelineStyle`] (a rail of
//! dots, numbered steps, cards on a rail, an alternating centre line, a horizontal line), with
//! status colours, icons, and timestamps at the end of a line or in a gutter of their own.

use weft::{
    Align, Builtin, Color, Cx, Edges, El, Family, Justify, Key, Role, TextAlign, Theme, col, el,
    icon, row, text,
};

use crate::card::{Card, CardStyle};
use crate::choice::Tone;
use crate::look::{ink_on_fill, mark_in, solid_fill, tone_color, tone_tint};

/// One entry in a [`Timeline`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineItem {
    /// Headline of the event.
    pub title: String,
    /// Optional supporting description below the title.
    pub detail: Option<String>,
    /// Optional timestamp or version tag, in mono figures.
    pub time: Option<String>,
    /// The status colour of its marker, and of the line on from it.
    pub tone: Tone,
    /// Optional vector icon rendered inside the marker node.
    pub icon: Option<Builtin>,
    /// What the entry is, for its key: an entry put in before the others is the one that comes
    /// in, not the last. Its place in the list when `None`.
    pub id: Option<String>,
}

impl TimelineItem {
    /// Creates a timeline entry with `title`.
    pub fn new(title: impl Into<String>) -> TimelineItem {
        TimelineItem {
            title: title.into(),
            detail: None,
            time: None,
            tone: Tone::Neutral,
            icon: None,
            id: None,
        }
    }

    /// Sets an optional detail line below the title.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Sets an optional timestamp string (e.g. `"2m ago"`, `"v0.1.0"`).
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// Sets the status colour: the marker takes it, and a tone other than neutral colours the
    /// line on to the next entry too, so what is done reads as one run.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Names the entry for its key, `<key>:<id>` (`timeline:<id>` when the timeline has no
    /// key; its place in the list otherwise): an event added at the top of an activity comes in,
    /// and the others stay where they are. Give a timeline whose entries have ids a key of its
    /// own: two unkeyed ones with the same id key two entries alike, and a lookup by key (a
    /// script, `rect_of`) finds the first.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Renders a vector icon inside the marker node instead of a plain dot.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }
}

/// How a [`Timeline`] is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimelineStyle {
    /// Dots (or icons) on a hairline rail at the start edge, the words beside them.
    #[default]
    Rail,
    /// Numbered circles on the rail: steps of a process, filled in their status colour.
    Numbered,
    /// Each entry on a card of its own beside the rail.
    Cards,
    /// A line down the middle, the entries on either side of it in turn, each time across from
    /// its entry.
    Alternating,
    /// A line across, the markers on it and the words under each.
    Horizontal,
}

/// A sequence of events in a [`TimelineStyle`], linked by a hairline. Its entries come in one
/// after another when it is first shown (a fade with a short rise; only the fade under reduced
/// motion). Tools hear a list.
pub struct Timeline {
    key: Option<Key>,
    items: Vec<TimelineItem>,
    style: TimelineStyle,
    gutter: Option<f32>,
}

/// The side of a marker.
const NODE: f32 = 22.0;

impl Timeline {
    /// Creates a timeline from `items`.
    pub fn new(items: impl IntoIterator<Item = TimelineItem>) -> Timeline {
        Timeline {
            key: None,
            items: items.into_iter().collect(),
            style: TimelineStyle::Rail,
            gutter: None,
        }
    }

    /// Sets an element key; each entry is keyed `<key>:<id>` by its [`TimelineItem::id`], or
    /// `<key>:<i>` by its place when it has none.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets how it is laid out ([`TimelineStyle::Rail`] unless told otherwise).
    pub fn style(mut self, style: TimelineStyle) -> Self {
        self.style = style;
        self
    }

    /// Puts the timestamps in a gutter `px` wide before the rail, lined up on its end edge with
    /// the titles, in place of the end of their lines. The alternating and horizontal styles have
    /// their own place for them and do not take it.
    pub fn gutter(mut self, px: f32) -> Self {
        self.gutter = Some(px.max(0.0));
        self
    }

    /// Builds the timeline element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_ref().map(|k| k.as_str().to_owned());
        let horizontal = self.style == TimelineStyle::Horizontal;
        let mut list = if horizontal { row() } else { col() }
            .w_full()
            .role(Role::List);
        if let Some(k) = self.key {
            list = list.key(k);
        }
        for (i, item) in self.items.iter().enumerate() {
            let next = self.items.get(i + 1);
            // Keys are matched among the entries only, so an entry with an id is keyed even when
            // the timeline is not.
            let k = key.as_deref().unwrap_or("timeline");
            let id = match &item.id {
                Some(id) => Some(format!("{k}:{id}")),
                None => key.as_ref().map(|_| format!("{k}:{i}")),
            };
            let mut entry = match self.style {
                TimelineStyle::Rail | TimelineStyle::Numbered | TimelineStyle::Cards => {
                    railed(cx, item, i, next, self.style, self.gutter)
                }
                TimelineStyle::Alternating => alternating(cx, item, i, next),
                TimelineStyle::Horizontal => across(cx, item, i, next.is_none()),
            }
            .role(Role::ListItem)
            .enter(if horizontal {
                mark_in(t, i, -8.0, 0.0).along_line()
            } else {
                mark_in(t, i, 0.0, 8.0)
            });
            if let Some(id) = id {
                entry = entry.key(id);
            }
            list = list.child(entry);
        }
        list
    }
}

/// The marker of entry `i`: a dot (or its icon) in its status colour, or its number.
fn marker<S: 'static>(cx: &Cx, item: &TimelineItem, i: usize, numbered: bool) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let color = tone_color(t, item.tone);
    let neutral = item.tone == Tone::Neutral;
    let node = el()
        .size(NODE, NODE)
        .shrink(0.0)
        .radius(t.radii.pill)
        .center()
        .a11y_hidden(true);
    if numbered {
        // Filled in its colour once it has one; a ring with a faint number until then.
        let words = cx.number((i + 1) as f64, 0);
        return if neutral {
            node.fill(c.raised).border(1.0, c.line_strong).child(
                text(words)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            )
        } else {
            let fill = solid_fill(t, item.tone);
            node.fill(fill).child(
                text(words)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(ink_on_fill(fill)),
            )
        };
    }
    match item.icon {
        Some(g) => node
            .fill(if neutral {
                c.sunken
            } else {
                tone_tint(t, item.tone)
            })
            .border(
                1.0,
                if neutral {
                    c.line_strong
                } else {
                    color.with_alpha(0.4)
                },
            )
            .child(icon(g).size(12.0).color(color).el()),
        // A dot in a faint ring of its colour.
        None => {
            let dot = 8.0;
            node.child(
                el().size(dot + 6.0, dot + 6.0)
                    .radius(t.radii.pill)
                    .center()
                    .fill(if neutral {
                        Color::TRANSPARENT
                    } else {
                        color.with_alpha(if t.scheme.is_dark() { 0.22 } else { 0.16 })
                    })
                    .child(el().size(dot, dot).radius(t.radii.pill).fill(if neutral {
                        c.line_strong
                    } else {
                        color
                    })),
            )
        }
    }
}

/// The line on from entry `item` to the next: in its status colour once it has one, faint, so
/// the run that is done reads as one.
fn link_color(t: &Theme, item: &TimelineItem) -> Color {
    if item.tone == Tone::Neutral {
        t.colors.line
    } else {
        tone_color(t, item.tone).with_alpha(0.45)
    }
}

/// The hairline on from entry `item` down to the next marker, clear of a full circle at either end
/// (a dot has room round it already).
fn link<S: 'static>(
    t: &Theme,
    item: &TimelineItem,
    next: &TimelineItem,
    numbered: bool,
    reach: f32,
) -> El<S> {
    // A dot has its own room round it.
    let clear = |item: &TimelineItem| {
        if numbered || item.icon.is_some() {
            4.0
        } else {
            0.0
        }
    };
    el().w(1.0)
        .grow(1.0)
        .min_h(t.spacing.s3)
        .margin_edges(Edges::vertical(clear(item), clear(next) - reach))
        .fill(link_color(t, item))
}

/// The title, and the time at the end of its line unless it has a place of its own.
fn heading<S: 'static>(cx: &Cx, item: &TimelineItem, time_here: bool) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let mut header = row().w_full().align(Align::Center).gap(t.spacing.s2).child(
        text(item.title.clone())
            .grow(1.0)
            .min_w(0.0)
            .font_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .weight(t.text.weight.medium)
            .color(c.text_strong),
    );
    if time_here && let Some(ts) = &item.time {
        header = header.child(stamp(cx, ts));
    }
    header
}

/// A timestamp: small mono figures, muted.
fn stamp<S: 'static>(cx: &Cx, ts: &str) -> El<S> {
    let t = cx.theme();
    text(ts.to_string())
        .shrink(0.0)
        .font_size(t.text.xs.size)
        .line_height(t.text.sm.line)
        .family(Family::Mono)
        .color(t.colors.text_muted)
}

/// The detail under a title.
fn detail<S: 'static>(cx: &Cx, words: &str) -> El<S> {
    let t = cx.theme();
    text(words.to_string())
        .font_size(t.text.xs.size)
        .line_height(t.text.xs.line)
        .color(t.colors.text_muted)
}

/// An entry of the rail styles: the time in its gutter, the rail with the marker and the line on,
/// and the words (on a card for [`TimelineStyle::Cards`]).
fn railed<S: 'static>(
    cx: &Cx,
    item: &TimelineItem,
    i: usize,
    next: Option<&TimelineItem>,
    style: TimelineStyle,
    gutter: Option<f32>,
) -> El<S> {
    let t = cx.theme();
    let last = next.is_none();
    let cards = style == TimelineStyle::Cards;
    // Between entries; the line runs on through it. The marker sits on the title's line: a
    // card's title is its room further in.
    let after = if cards { t.spacing.s3 } else { t.spacing.s5 };
    // A card's title is its room further in, and its line's.
    let inset = if cards { t.spacing.s3 + 1.0 } else { 0.0 };
    // The marker and the title share a centre line: whichever is shorter moves down.
    let numbered = style == TimelineStyle::Numbered;
    let title_top = inset + (t.text.sm.line - NODE) * 0.5;
    let words_top = (-title_top).max(0.0);
    let mut rail = col()
        .w(NODE)
        .shrink(0.0)
        .align(Align::Center)
        .pad_edges(Edges::vertical(title_top.max(0.0), 0.0))
        .child(marker(cx, item, i, numbered));
    if let Some(next) = next {
        // On to the next marker, through the room over it.
        rail = rail.child(link(t, item, next, numbered, title_top.max(0.0)));
    }
    let mut words = col()
        .gap(2.0)
        .pad_edges(Edges::vertical(if cards { 0.0 } else { words_top }, 0.0))
        .child(heading(cx, item, gutter.is_none()));
    if let Some(d) = &item.detail {
        words = words.child(detail(cx, d));
    }
    let body = if cards {
        Card::new()
            .style(CardStyle::Panel)
            .pad(t.spacing.s3)
            .child(words)
            .build(cx)
    } else {
        words
    }
    .grow(1.0)
    .min_w(0.0)
    .margin_edges(Edges::vertical(0.0, if last { 0.0 } else { after }));
    let mut entry = row().w_full().gap(t.spacing.s3);
    if let Some(w) = gutter {
        let time = match &item.time {
            Some(ts) => stamp::<S>(cx, ts).text_align(TextAlign::End).w_full(),
            None => el(),
        };
        entry = entry.child(
            col()
                .w(w)
                .shrink(0.0)
                .pad_edges(Edges::vertical(inset + words_top, 0.0))
                .child(time),
        );
    }
    entry.child(rail).child(body)
}

/// An entry of [`TimelineStyle::Alternating`]: its words on one side of the centre line and its
/// time across from them, the sides swapping every entry.
fn alternating<S: 'static>(
    cx: &Cx,
    item: &TimelineItem,
    i: usize,
    next: Option<&TimelineItem>,
) -> El<S> {
    let t = cx.theme();
    let last = next.is_none();
    let to_end = i.is_multiple_of(2);
    let title_top = (t.text.sm.line - NODE) * 0.5;
    let mut rail = col()
        .w(NODE)
        .shrink(0.0)
        .align(Align::Center)
        .pad_edges(Edges::vertical(title_top.max(0.0), 0.0))
        .child(marker(cx, item, i, false));
    if let Some(next) = next {
        rail = rail.child(link(t, item, next, false, title_top.max(0.0)));
    }
    let side = |content: El<S>, toward_rail_end: bool| {
        col()
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .align(if toward_rail_end {
                Align::End
            } else {
                Align::Start
            })
            .pad_edges(Edges::vertical(
                (-title_top).max(0.0),
                if last { 0.0 } else { t.spacing.s5 },
            ))
            .child(content)
    };
    let mut words = col()
        .gap(2.0)
        .align(if to_end { Align::Start } else { Align::End })
        .child(
            text(item.title.clone())
                .font_size(t.text.sm.size)
                .line_height(t.text.sm.line)
                .weight(t.text.weight.medium)
                .color(t.colors.text_strong)
                .text_align(if to_end {
                    TextAlign::Start
                } else {
                    TextAlign::End
                }),
        );
    if let Some(d) = &item.detail {
        words = words.child(detail::<S>(cx, d).text_align(if to_end {
            TextAlign::Start
        } else {
            TextAlign::End
        }));
    }
    let time = item.time.as_deref().map_or_else(el, |ts| stamp(cx, ts));
    let (before, after) = if to_end {
        (side(time, true), side(words, false))
    } else {
        (side(words, true), side(time, false))
    };
    row()
        .w_full()
        .gap(t.spacing.s4)
        .child(before)
        .child(rail)
        .child(after)
}

/// An entry of [`TimelineStyle::Horizontal`]: the marker on the line across, the words under it.
fn across<S: 'static>(cx: &Cx, item: &TimelineItem, i: usize, last: bool) -> El<S> {
    let t = cx.theme();
    // The line keeps as clear of the next marker as of this one: a full circle needs room, a
    // dot has its own round it.
    let clear = if item.icon.is_some() { 4.0 } else { 0.0 };
    let mut line = row()
        .w_full()
        .align(Align::Center)
        .child(marker(cx, item, i, false));
    if !last {
        line = line.child(
            el().h(1.0)
                .grow(1.0)
                .margin_xy(clear, 0.0)
                .fill(link_color(t, item)),
        );
    }
    let mut words = col()
        .gap(2.0)
        .pad_edges(Edges::top(t.spacing.s3))
        .child(heading(cx, item, false));
    if let Some(ts) = &item.time {
        words = words.child(stamp(cx, ts));
    }
    if let Some(d) = &item.detail {
        words = words.child(detail(cx, d));
    }
    col()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .justify(Justify::Start)
        .child(line)
        .child(words.margin_end(if last { 0.0 } else { t.spacing.s3 }))
}
