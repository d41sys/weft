//! [`SegmentTrack`]: the one strip of pill segments in a sunken track, the chosen one raised, side
//! by side or stacked. A [`Segmented`](crate::Segmented) control and [`Tabs`](crate::Tabs) in
//! their pill style are built on it; each says what its segments are for tools and which keys
//! walk them.

use weft::{Builtin, Color, Cx, El, Justify, Key, Role, col, el, icon, row, text};

use crate::button::ButtonSize;
use crate::look::{Press, Pressing, held, held_surface, hover, hover_surface, quick, slip_spring};

/// One segment of a [`SegmentTrack`]: its words, a picture before them, and elements of the
/// app's before and after them (a pinned mark, a close button).
pub struct Segment<S> {
    label: String,
    glyph: Option<Builtin>,
    lead: Option<El<S>>,
    trail: Option<El<S>>,
    disabled: bool,
}

impl<S: 'static> Segment<S> {
    /// A segment with these words.
    pub fn new(label: impl Into<String>) -> Segment<S> {
        Segment {
            label: label.into(),
            glyph: None,
            lead: None,
            trail: None,
            disabled: false,
        }
    }

    /// A picture before the words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// An element before the picture and the words.
    pub fn lead(mut self, el: El<S>) -> Self {
        self.lead = Some(el);
        self
    }

    /// An element after the words.
    pub fn trail(mut self, el: El<S>) -> Self {
        self.trail = Some(el);
        self
    }

    /// The segment is dimmed and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// A sunken track of [`Segment`]s, the chosen one on a raised pill. With [`SegmentTrack::equal`]
/// (the default) the segments share the width and the pill slides on a spring from one to the
/// next; without it each segment is as wide as its words and is raised in place. A
/// [`SegmentTrack::vertical`] track stacks its segments, each as wide as the track.
pub struct SegmentTrack<S> {
    key: Key,
    label: String,
    role: Role,
    size: ButtonSize,
    equal: bool,
    vertical: bool,
    selected: Option<usize>,
    disabled: bool,
    segments: Vec<Segment<S>>,
}

impl<S: 'static> SegmentTrack<S> {
    /// A track keyed `key`, named `label` for tools; a radio group unless told otherwise.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> SegmentTrack<S> {
        SegmentTrack {
            key: key.into(),
            label: label.into(),
            role: Role::RadioGroup,
            size: ButtonSize::Medium,
            equal: true,
            vertical: false,
            selected: None,
            disabled: false,
            segments: Vec::new(),
        }
    }

    /// The role of the track for tools (`RadioGroup`, `TabList`, `Group`).
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// The height of the track, as a button of this size ([`ButtonSize::Medium`] unless told
    /// otherwise).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Segments that share the width, with a sliding pill (`true`, the default), or as wide as
    /// their words, raised in place (`false`).
    pub fn equal(mut self, equal: bool) -> Self {
        self.equal = equal;
        self
    }

    /// Stacks the segments top to bottom (`true`), each as wide as the track and its words at
    /// the start, as a list of sections down the side of a page; the pill slides up and down.
    /// Side by side unless told otherwise.
    pub fn vertical(mut self, on: bool) -> Self {
        self.vertical = on;
        self
    }

    /// The place of the chosen segment.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// Dims the whole track and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Appends a segment.
    pub fn segment(mut self, segment: Segment<S>) -> Self {
        self.segments.push(segment);
        self
    }

    /// Builds the track element.
    pub fn build(self, cx: &Cx) -> El<S> {
        self.build_with(cx, |_, cell| cell)
    }

    /// Builds the track, handing each built segment and its place to `finish`, which adds what
    /// its owner gives it: its key, its role and state for tools, its press. A segment with
    /// words is already named by them.
    pub fn build_with(self, cx: &Cx, mut finish: impl FnMut(usize, El<S>) -> El<S>) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let count = self.segments.len();
        // One look for every strip of segments: a 3 px rim inside a 1 px line, a 1 px gap
        // between the segments, and segments whose corners are concentric with the track's.
        let pad = 3.0;
        let gap = 1.0;
        let track_r = t.radii.medium;
        let cell_r = weft::Radii::nested(track_r, pad + 1.0);
        let cell_h = self.size.height() - 2.0 * pad - 2.0;
        let pill_fill = if t.scheme.is_dark() {
            c.overlay
        } else {
            c.raised
        };
        let pill_line = if t.scheme.is_dark() {
            c.line_strong
        } else {
            c.line
        };
        let vertical = self.vertical;
        let mut track = if vertical { col() } else { row() }
            .key(self.key.clone())
            .role(self.role)
            .label(self.label)
            .vertical(vertical)
            .shrink(0.0)
            .pad(pad)
            .gap(gap)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(track_r)
            .clip()
            .disabled(self.disabled);
        let selected = self.selected.filter(|&s| s < count);
        if self.equal
            && let Some(sel) = selected
        {
            // The pill and the room before and after it share the track's length by the number
            // of segments in each (and the gaps after them), so the pill sits over the chosen one.
            let share = |e: El<S>, n: f32| {
                if vertical {
                    e.h(n * gap).grow(n).w_full()
                } else {
                    e.w(n * gap).grow(n).h_full()
                }
            };
            let pill = share(el().key(format!("{key}:pill")), 1.0)
                .radius(cell_r)
                .fill(pill_fill)
                .border(1.0, pill_line)
                .animate(slip_spring());
            let pill = if vertical { pill.h(0.0) } else { pill.w(0.0) };
            track = track.child(
                if vertical { col() } else { row() }
                    .key(format!("{key}:glide"))
                    .absolute()
                    .left(pad)
                    .right(pad)
                    .top(pad)
                    .bottom(pad)
                    .a11y_hidden(true)
                    .child(share(el().key(format!("{key}:pre")), sel as f32))
                    .child(pill)
                    .child(share(
                        el().key(format!("{key}:post")),
                        (count - 1 - sel) as f32,
                    )),
            );
        }
        let text_size = self.size.text(t);
        let glyph_size = self.size.glyph() - 2.0;
        // Segments with no words are icons in square cells.
        let icons_only = self.segments.iter().all(|s| s.label.is_empty());
        let min_w = (self.equal && !vertical).then(|| {
            if icons_only {
                return cell_h + 4.0;
            }
            self.segments
                .iter()
                .map(|s| {
                    s.label.chars().count() as f32 * text_size * 0.6
                        + if s.glyph.is_some() { 20.0 } else { 0.0 }
                        + 28.0
                })
                .fold(56.0_f32, f32::max)
        });
        for (i, seg) in self.segments.into_iter().enumerate() {
            let on = selected == Some(i);
            let ink = if on { c.text_strong } else { c.text_muted };
            let (rest, over, down) = match (on, self.equal) {
                (true, true) => (Color::TRANSPARENT, Color::TRANSPARENT, Color::TRANSPARENT),
                (true, false) => (
                    pill_fill,
                    hover_surface(t, pill_fill),
                    held_surface(t, pill_fill),
                ),
                (false, _) => (Color::TRANSPARENT, hover(t), held(t)),
            };
            let mut cell = row()
                .h(cell_h)
                .pad_xy(if icons_only { 0.0 } else { t.spacing.s3 }, 0.0)
                .gap(6.0)
                .center()
                .justify(if vertical {
                    Justify::Start
                } else {
                    Justify::Center
                })
                .radius(cell_r)
                .fill(rest)
                .hover_fill(over)
                .pressed_fill(down)
                .border(
                    1.0,
                    if on && !self.equal {
                        pill_line
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .press(t, Press::Standard)
                .animate(if self.equal { quick(t) } else { slip_spring() });
            if vertical {
                cell = cell.w_full();
            } else if let Some(w) = min_w {
                cell = cell.min_w(w).w(0.0).grow(1.0);
            } else {
                cell = cell.shrink(0.0);
            }
            if let Some(lead) = seg.lead {
                cell = cell.child(lead);
            }
            if let Some(g) = seg.glyph {
                cell = cell.child(
                    icon(g)
                        .size(glyph_size)
                        .color(if on { c.accent } else { c.text_muted })
                        .el()
                        .shrink(0.0),
                );
            }
            if !seg.label.is_empty() {
                cell = cell.label(seg.label.clone());
                let words = text(seg.label)
                    .font_size(text_size)
                    .weight(if on {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.medium
                    })
                    .color(ink);
                // Stacked, words longer than the track end in "…"; side by side the track is as
                // wide as they are.
                cell = cell.child(if vertical {
                    words.max_lines(1).grow(1.0).min_w(0.0)
                } else {
                    words.wrap(false)
                });
            }
            if let Some(trail) = seg.trail {
                cell = cell.child(trail);
            }
            let disabled = self.disabled || seg.disabled;
            cell = cell
                .focus_ring(c.focus_ring)
                .cursor(if disabled {
                    weft::Cursor::NotAllowed
                } else {
                    weft::Cursor::Pointer
                })
                .disabled(disabled)
                .opacity(if disabled { 0.5 } else { 1.0 });
            track = track.child(finish(i, cell));
        }
        track
    }
}
