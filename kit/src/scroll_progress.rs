//! Thin edge-anchored scroll reading progress bar [`ScrollProgress`] bound directly to a
//! [`ScrollState`] or normalized progress ratio.
//!
//! Strictly `0 Hz` idle when scroll offset is stationary and snaps cleanly under `reduced_motion`.

use weft::{Align, Cx, El, Family, Key, Role, ScrollState, el, row, text};

use crate::choice::Tone;
use crate::look::{quick, tone_color};

/// Edge orientation for [`ScrollProgress`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollProgressEdge {
    /// Horizontal bar along a top edge, filling left-to-right (default).
    #[default]
    Top,
    /// Horizontal bar along a bottom edge, filling left-to-right.
    Bottom,
    /// Vertical bar along a left edge, filling top-to-bottom.
    Left,
    /// Vertical bar along a right edge, filling top-to-bottom.
    Right,
}

impl ScrollProgressEdge {
    /// Returns `true` when the progress bar runs horizontally (`Top` or `Bottom`).
    pub fn is_horizontal(self) -> bool {
        matches!(self, ScrollProgressEdge::Top | ScrollProgressEdge::Bottom)
    }
}

/// Computes normalized scroll progress in `0.0..=1.0` from `state`.
///
/// Returns `0.0` when the content fits inside the viewport or when any dimension is non-finite.
pub fn scroll_progress_ratio(state: ScrollState, horizontal: bool) -> f32 {
    let (view, content, offset) = if horizontal {
        (state.viewport.w, state.content.w, state.offset.x)
    } else {
        (state.viewport.h, state.content.h, state.offset.y)
    };
    if !view.is_finite() || !content.is_finite() || !offset.is_finite() {
        return 0.0;
    }
    if view <= 0.0 || content <= view + 0.5 {
        return 0.0;
    }
    (offset / (content - view)).clamp(0.0, 1.0)
}

/// Thin edge progress indicator bound to a container's [`ScrollState`] or explicit `0.0..=1.0`
/// reading progress.
///
/// Exposes full AccessKit `Role::ProgressBar` range semantics (`0..=100`), optional section
/// milestone ticks, and strict `0 Hz` idle behavior.
pub struct ScrollProgress {
    key: Key,
    label: String,
    ratio: f32,
    edge: ScrollProgressEdge,
    thickness: f32,
    length: Option<f32>,
    tone: Tone,
    show_percent: bool,
    milestones: Vec<f32>,
}

impl ScrollProgress {
    /// Creates a scroll progress bar bound to vertical scrolling in `state`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        state: ScrollState,
    ) -> ScrollProgress {
        ScrollProgress::from_ratio(key, label, scroll_progress_ratio(state, false))
    }

    /// Creates a scroll progress bar bound to horizontal scrolling in `state`.
    pub fn horizontal(
        key: impl Into<Key>,
        label: impl Into<String>,
        state: ScrollState,
    ) -> ScrollProgress {
        ScrollProgress::from_ratio(key, label, scroll_progress_ratio(state, true))
    }

    /// Creates a scroll progress bar directly from a normalized `ratio` (`0.0..=1.0`).
    pub fn from_ratio(key: impl Into<Key>, label: impl Into<String>, ratio: f32) -> ScrollProgress {
        let clamped = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        ScrollProgress {
            key: key.into(),
            label: label.into(),
            ratio: clamped,
            edge: ScrollProgressEdge::Top,
            thickness: 3.0,
            length: None,
            tone: Tone::Accent,
            show_percent: false,
            milestones: Vec::new(),
        }
    }

    /// Sets the anchor edge / orientation (default [`ScrollProgressEdge::Top`]).
    pub fn edge(mut self, edge: ScrollProgressEdge) -> Self {
        self.edge = edge;
        self
    }

    /// Sets the bar thickness in logical px (default `3.0`, clamped `2.0..=12.0`).
    pub fn thickness(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.thickness = px.clamp(2.0, 12.0);
        }
        self
    }

    /// Sets an explicit track length in logical px (defaults to full available width/height).
    pub fn length(mut self, px: f32) -> Self {
        if px.is_finite() && px > 0.0 {
            self.length = Some(px.clamp(32.0, 2000.0));
        }
        self
    }

    /// Sets the fill tone (default [`Tone::Accent`]).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Displays a compact monospace percentage readout beside horizontal bars.
    pub fn show_percent(mut self, on: bool) -> Self {
        self.show_percent = on;
        self
    }

    /// Adds subtle section tick marks along the track at normalized `0.0..=1.0` fractions.
    pub fn milestones(mut self, marks: impl IntoIterator<Item = f32>) -> Self {
        self.milestones = marks
            .into_iter()
            .filter(|m| m.is_finite())
            .map(|m| m.clamp(0.0, 1.0))
            .filter(|&m| m > 0.01 && m < 0.99)
            .collect();
        self
    }

    /// Builds the scroll progress element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let fill_col = tone_color(t, self.tone);
        let track_col = if t.scheme.is_dark() { c.line } else { c.sunken };
        let radius = self.thickness * 0.5;
        let pct = (self.ratio * 100.0).round();
        let reduced = cx.reduced_motion();
        let horizontal = self.edge.is_horizontal();
        let k = self.key.as_str().to_owned();

        let track = if horizontal {
            let mut fill_el = el()
                .key(format!("{k}:fill"))
                .w(0.0)
                .grow(self.ratio)
                .h_full()
                .radius(radius)
                .fill(fill_col);
            if !reduced {
                fill_el = fill_el.animate(quick(t));
            }
            let rest_el = el().w(0.0).grow((1.0 - self.ratio).max(0.0));

            let mut bar = row()
                .h(self.thickness)
                .radius(radius)
                .fill(track_col)
                .clip()
                .child(fill_el)
                .child(rest_el);

            bar = match self.length {
                Some(len) => bar.w(len).shrink(0.0),
                None => bar.w(0.0).grow(1.0),
            };

            // Overlay milestone ticks proportionally so they track any responsive bar width.
            if !self.milestones.is_empty() {
                let mut marks = self.milestones.clone();
                marks.sort_by(|a, b| a.total_cmp(b));
                marks.dedup_by(|a, b| (*a - *b).abs() < 0.01);

                let mut ticks = row().absolute().left(0.0).top(0.0).w_full().h_full();
                let mut prev = 0.0f32;
                for m in marks {
                    let span = (m - prev).max(0.0);
                    let tick_col = if m <= self.ratio {
                        c.raised.with_alpha(0.80)
                    } else {
                        c.text_faint.with_alpha(0.55)
                    };
                    ticks = ticks
                        .child(el().w(0.0).grow(span))
                        .child(el().w(1.5).h_full().shrink(0.0).fill(tick_col));
                    prev = m;
                }
                ticks = ticks.child(el().w(0.0).grow((1.0 - prev).max(0.0)));

                let mut wrap = el().h(self.thickness).radius(radius).clip();
                wrap = match self.length {
                    Some(len) => wrap.w(len).shrink(0.0),
                    None => wrap.w(0.0).grow(1.0),
                };
                wrap = wrap
                    .child(
                        row()
                            .w_full()
                            .h_full()
                            .radius(radius)
                            .fill(track_col)
                            .clip()
                            .child(if reduced {
                                el().key(format!("{k}:fill"))
                                    .w(0.0)
                                    .grow(self.ratio)
                                    .h_full()
                                    .radius(radius)
                                    .fill(fill_col)
                            } else {
                                el().key(format!("{k}:fill"))
                                    .w(0.0)
                                    .grow(self.ratio)
                                    .h_full()
                                    .radius(radius)
                                    .fill(fill_col)
                                    .animate(quick(t))
                            })
                            .child(el().w(0.0).grow((1.0 - self.ratio).max(0.0))),
                    )
                    .child(ticks);
                bar = wrap;
            }
            bar
        } else {
            let mut fill_el = el()
                .key(format!("{k}:fill"))
                .w_full()
                .h(0.0)
                .grow(self.ratio)
                .radius(radius)
                .fill(fill_col);
            if !reduced {
                fill_el = fill_el.animate(quick(t));
            }
            let rest_el = el().w_full().h(0.0).grow((1.0 - self.ratio).max(0.0));
            let mut bar = weft::col()
                .w(self.thickness)
                .shrink(0.0)
                .radius(radius)
                .fill(track_col)
                .clip()
                .child(fill_el)
                .child(rest_el);
            bar = match self.length {
                Some(len) => bar.h(len),
                None => bar.h(120.0),
            };
            if !self.milestones.is_empty() {
                let mut marks = self.milestones.clone();
                marks.sort_by(|a, b| a.total_cmp(b));
                marks.dedup_by(|a, b| (*a - *b).abs() < 0.01);

                let mut ticks = weft::col().absolute().left(0.0).top(0.0).w_full().h_full();
                let mut prev = 0.0f32;
                for m in marks {
                    let span = (m - prev).max(0.0);
                    let tick_col = if m <= self.ratio {
                        c.raised.with_alpha(0.80)
                    } else {
                        c.text_faint.with_alpha(0.55)
                    };
                    ticks = ticks
                        .child(el().h(0.0).grow(span))
                        .child(el().w_full().h(1.5).shrink(0.0).fill(tick_col));
                    prev = m;
                }
                ticks = ticks.child(el().h(0.0).grow((1.0 - prev).max(0.0)));

                let mut wrap = el().w(self.thickness).shrink(0.0).radius(radius).clip();
                wrap = match self.length {
                    Some(len) => wrap.h(len),
                    None => wrap.h(120.0),
                };
                wrap = wrap
                    .child(
                        weft::col()
                            .w_full()
                            .h_full()
                            .radius(radius)
                            .fill(track_col)
                            .clip()
                            .child(if reduced {
                                el().key(format!("{k}:fill"))
                                    .w_full()
                                    .h(0.0)
                                    .grow(self.ratio)
                                    .radius(radius)
                                    .fill(fill_col)
                            } else {
                                el().key(format!("{k}:fill"))
                                    .w_full()
                                    .h(0.0)
                                    .grow(self.ratio)
                                    .radius(radius)
                                    .fill(fill_col)
                                    .animate(quick(t))
                            })
                            .child(el().w_full().h(0.0).grow((1.0 - self.ratio).max(0.0))),
                    )
                    .child(ticks);
                bar = wrap;
            }
            bar
        };

        if horizontal && self.show_percent {
            row()
                .key(self.key)
                .role(Role::ProgressBar)
                .label(self.label)
                .range(f64::from(pct), 0.0, 100.0, 1.0)
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(track)
                .child(
                    text(format!("{pct:.0}%"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted)
                        .shrink(0.0),
                )
        } else {
            let mut root = row()
                .key(self.key)
                .role(Role::ProgressBar)
                .label(self.label)
                .range(f64::from(pct), 0.0, 100.0, 1.0)
                .child(track);
            if horizontal && self.length.is_none() {
                root = root.w_full();
            } else {
                root = root.shrink(0.0);
            }
            root
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft::{Point, Size};

    #[test]
    fn scroll_progress_ratio_handles_edges_and_non_overflow() {
        let no_overflow = ScrollState {
            offset: Point::new(0.0, 10.0),
            content: Size::new(300.0, 200.0),
            viewport: Size::new(300.0, 200.0),
            at_end: true,
        };
        assert_eq!(scroll_progress_ratio(no_overflow, false), 0.0);

        let mid = ScrollState {
            offset: Point::new(100.0, 200.0),
            content: Size::new(500.0, 600.0),
            viewport: Size::new(300.0, 200.0),
            at_end: false,
        };
        assert!((scroll_progress_ratio(mid, false) - 0.5).abs() < 1e-5);
        assert!((scroll_progress_ratio(mid, true) - 0.5).abs() < 1e-5);

        let nan_state = ScrollState {
            offset: Point::new(f32::NAN, f32::INFINITY),
            content: Size::new(500.0, 600.0),
            viewport: Size::new(300.0, 200.0),
            at_end: false,
        };
        assert_eq!(scroll_progress_ratio(nan_state, false), 0.0);
        assert_eq!(scroll_progress_ratio(nan_state, true), 0.0);
    }
}
