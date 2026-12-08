//! Vertical activity [`Timeline`] and [`TimelineItem`] with semantic tone indicators, optional
//! vector icons, timestamps, and hairline connector rails.

use weft::{Align, Builtin, Cx, El, Family, Key, Role, col, el, icon, row, text};

use crate::choice::Tone;
use crate::look::{tone_color, tone_tint};
use crate::status_indicator::StatusIndicator;

/// One entry in a vertical [`Timeline`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineItem {
    /// Headline of the event.
    pub title: String,
    /// Optional supporting description below the title.
    pub detail: Option<String>,
    /// Optional monospace timestamp or version tag aligned on the trailing edge.
    pub time: Option<String>,
    /// Semantic tone for the timeline marker dot/icon.
    pub tone: Tone,
    /// Optional vector icon rendered inside the marker node.
    pub icon: Option<Builtin>,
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
        }
    }

    /// Sets an optional detail line below the title.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Sets an optional trailing timestamp string (e.g. `"2m ago"`, `"v0.1.0"`).
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// Sets the marker semantic tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Renders a vector icon inside the marker node instead of a plain dot.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }
}

/// A vertical sequence of timestamped events linked by a hairline rail.
pub struct Timeline {
    key: Option<Key>,
    items: Vec<TimelineItem>,
}

impl Timeline {
    /// Creates a timeline from `items`.
    pub fn new(items: impl IntoIterator<Item = TimelineItem>) -> Timeline {
        Timeline {
            key: None,
            items: items.into_iter().collect(),
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Builds the timeline element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let len = self.items.len();

        let mut list = col().w_full().role(Role::List);
        if let Some(k) = self.key {
            list = list.key(k);
        }

        for (i, item) in self.items.into_iter().enumerate() {
            let is_last = i + 1 == len;
            let color = tone_color(t, item.tone);

            let node: El<S> = if let Some(g) = item.icon {
                el().size(22.0, 22.0)
                    .shrink(0.0)
                    .radius(t.radii.pill)
                    .center()
                    .fill(if item.tone == Tone::Neutral {
                        c.sunken
                    } else {
                        tone_tint(t, item.tone)
                    })
                    .border(
                        1.0,
                        if item.tone == Tone::Neutral {
                            c.line_strong
                        } else {
                            color.with_alpha(0.4)
                        },
                    )
                    .child(icon(g).size(12.0).color(color).el().a11y_hidden(true))
            } else {
                el().size(22.0, 22.0).shrink(0.0).center().child(
                    StatusIndicator::tone(item.tone)
                        .dot_only()
                        .build(cx)
                        .a11y_hidden(true),
                )
            };

            let mut rail = col().w(22.0).shrink(0.0).align(Align::Center).child(node);
            if !is_last {
                rail = rail.child(el().w(1.0).grow(1.0).min_h(14.0).fill(c.line));
            }

            let mut header = row().w_full().align(Align::Center).gap(8.0).child(
                text(item.title)
                    .grow(1.0)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
            if let Some(ts) = item.time {
                header = header.child(
                    text(ts)
                        .shrink(0.0)
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .color(c.text_muted),
                );
            }

            let mut body = col()
                .grow(1.0)
                .gap(2.0)
                .pad_edges(weft::Edges {
                    top: 2.0,
                    right: 0.0,
                    bottom: if is_last { 0.0 } else { 14.0 },
                    left: 0.0,
                })
                .child(header);
            if let Some(detail) = item.detail {
                body = body.child(text(detail).font_size(t.text.xs.size).color(c.text_muted));
            }

            list = list.child(
                row()
                    .w_full()
                    .role(Role::ListItem)
                    .gap(10.0)
                    .child(rail)
                    .child(body),
            );
        }

        list
    }
}
