//! Showcase & dashboard components: [`Carousel`], [`AspectRatio`],
//! [`AvatarGroup`], [`Steps`] / [`StepItem`] / [`StepState`], [`StatCard`], and [`Rating`].

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Adjust, Align, Builtin, Cap, Current, Cursor, Cx, Direction, El, Join, Key, KeyEvent,
    Path, Point, Rect, Role, col, el, path, row, text,
};

use crate::avatar::Avatar;
use crate::breakpoint::{is_narrow, row_or_col};
use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::{Axis, Move, Tone, key_move};
use crate::look::{
    Handler, Press, Pressing, Travel, gentle, held, hover, pressable, quick, selection_mark,
    slip_spring, switch_in, tone_color,
};
use crate::tag::Tag;

// ---- Carousel ----

/// How a [`Carousel`] goes from one slide to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarouselMode {
    /// The next slide slips in over the last (the default).
    #[default]
    Slide,
    /// The slides cross-fade in place.
    Fade,
    /// The slides sit side by side in a strip that scrolls, by the wheel and the trackpad too, and
    /// settles on the slide shown once it stops: the nearest, which `on_change` was told of.
    Snap,
}

/// The slide a strip of slides `width` px wide each is nearest to at `offset`.
///
/// ```
/// use weft_kit::snap_index;
///
/// assert_eq!(snap_index(0.0, 300.0, 4), 0);
/// assert_eq!(snap_index(460.0, 300.0, 4), 2);
/// assert_eq!(snap_index(5000.0, 300.0, 4), 3);
/// ```
pub fn snap_index(offset: f32, width: f32, count: usize) -> usize {
    if count == 0 || width <= 0.0 || !offset.is_finite() {
        return 0;
    }
    ((offset / width).round().max(0.0) as usize).min(count - 1)
}

/// Paginated horizontal [`Carousel`] with prev/next outline buttons, dot indicators, and keyboard
/// Left/Right stepping. Its [`CarouselMode`] says how the slides change.
pub struct Carousel<S> {
    key: Key,
    label: String,
    slides: Vec<El<S>>,
    index: usize,
    previous: Option<usize>,
    height: f32,
    mode: CarouselMode,
    on_change: Option<Handler<S, usize>>,
}

impl<S: 'static> Carousel<S> {
    /// Creates a carousel showing slide `index` from `slides`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        slides: Vec<El<S>>,
        index: usize,
    ) -> Carousel<S> {
        Carousel {
            key: key.into(),
            label: label.into(),
            slides,
            index,
            previous: None,
            height: 140.0,
            mode: CarouselMode::Slide,
            on_change: None,
        }
    }

    /// The slide shown before `index` (the app keeps it when it changes the index): in
    /// [`CarouselMode::Slide`] the new slide comes in from the side of the way it went, from
    /// the start side when going back. Without it, every slide comes in from the end side.
    pub fn previous(mut self, previous: Option<usize>) -> Self {
        self.previous = previous;
        self
    }

    /// Sets slide viewport height in logical px (default `140.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(60.0);
        self
    }

    /// How the slides change (default [`CarouselMode::Slide`]). In [`CarouselMode::Snap`] the
    /// strip is keyed `{key}:track` and each slide `{key}:slide:{i}`; scrolling it to another
    /// slide runs `on_change` too.
    pub fn mode(mut self, mode: CarouselMode) -> Self {
        self.mode = mode;
        self
    }

    /// Called with the next slide index when prev/next, a dot, or Left/Right arrow is pressed.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the carousel element.
    pub fn build(mut self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let count = self.slides.len();
        let current = if count == 0 {
            0
        } else {
            self.index.min(count - 1)
        };
        let snap = self.mode == CarouselMode::Snap;
        let key = self.key.as_str().to_string();
        // In a strip, going to a slide is also gliding the strip to it.
        let go: Option<Handler<S, usize>> = match (&self.on_change, snap) {
            (Some(cb), true) => {
                let (cb, key) = (Rc::clone(cb), key.clone());
                Some(Rc::new(move |s, a, i| {
                    a.scroll_center(format!("{key}:slide:{i}"));
                    cb(s, a, i);
                }))
            }
            (cb, false) => cb.clone(),
            (None, true) => None,
        };
        let arrow_btn =
            |suffix: &str, label: &str, glyph: Builtin, target: usize, disabled: bool| {
                let mut b = IconButton::new(format!("{key}:{suffix}"), label, glyph)
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Compact)
                    .disabled(disabled);
                if let Some(cb) = &go {
                    let cb = Rc::clone(cb);
                    b = b.on_press(move |s, a| cb(s, a, target));
                }
                b.build(cx).radius(t.radii.pill)
            };

        let prev = arrow_btn(
            "prev",
            "Previous slide",
            Builtin::ChevronLeft,
            current.saturating_sub(1),
            current == 0 || count <= 1,
        );
        let next = arrow_btn(
            "next",
            "Next slide",
            Builtin::ChevronRight,
            (current + 1).min(count.saturating_sub(1)),
            count <= 1 || current + 1 >= count,
        );

        let stage = if snap {
            let track_key = format!("{key}:track");
            // How far the strip is from its start, whichever side that is, and its width.
            let strip_at = cx.horizontal_viewport(&track_key);
            let width = strip_at.map_or(cx.size().0 * 0.5, |(_, w)| w).max(1.0);
            let synced = strip_at.is_some_and(|(at, _)| snap_index(at, width, count) == current);
            let mut strip = row();
            for (i, slide) in std::mem::take(&mut self.slides).into_iter().enumerate() {
                strip = strip.child(
                    el().key(format!("{key}:slide:{i}"))
                        .role(Role::Group)
                        .label(format!("Slide {} of {count}", i + 1))
                        .w(width)
                        .h(self.height)
                        .center()
                        .child(slide),
                );
            }
            let mut track = row()
                .key(track_key.as_str())
                .w_full()
                .h(self.height)
                .scroll_x()
                .hide_bar_x()
                .child(strip);
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                let rtl = cx.direction() == Some(Direction::Rtl);
                track = track.on_scroll_with(move |s, a, st| {
                    let at = if rtl {
                        st.content.w - st.viewport.w - st.offset.x
                    } else {
                        st.offset.x
                    };
                    let near = snap_index(at, st.viewport.w, count);
                    // A strip on its way to the app's slide passes others, and one with a new
                    // width stands between two: neither is a choice of the person's.
                    if synced && (st.viewport.w - width).abs() < 0.5 && near != current {
                        cb(s, a, near);
                    }
                });
            }
            let mut frame = el().grow(1.0).min_w(0.0).clip().child(track);
            // Once the strip has stood off its slide for a moment, it settles on it: the timer is
            // keyed by where the strip is, so each move starts it again. That slide is the one
            // shown, or the nearest where no `on_change` can be told of another.
            if let Some((at, _)) = strip_at {
                let rest = if self.on_change.is_some() {
                    current
                } else {
                    snap_index(at, width, count)
                };
                if (at - rest as f32 * width).abs() > 0.5 {
                    let slide = format!("{key}:slide:{rest}");
                    let wait = if synced || self.on_change.is_none() {
                        0.18
                    } else {
                        0.05
                    };
                    frame = frame.child(
                        el().key(format!("{key}:settle:{rest}:{}", at.round() as i64))
                            .on_interval_with(wait, move |_, a| a.scroll_center(slide.as_str())),
                    );
                }
            }
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(prev)
                .child(card_frame(t, CardStyle::Sunken, frame))
                .child(next)
        } else {
            let active_slide = if count == 0 {
                el()
            } else {
                self.slides.swap_remove(current)
            };
            let fade = self.mode == CarouselMode::Fade;
            let slide_key = format!("{key}:slide:{current}");
            let mut slide = col().align(Align::Center).child(active_slide);
            if fade {
                let motion = Motion::ease(t.motion.slow.max(0.2));
                // The slides lie on one another, so the one going and the one coming cross.
                slide = slide
                    .key(slide_key)
                    .enter(Transition::fade(motion))
                    .exit(Transition::fade(motion))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .center();
            } else {
                let travel = match self.previous {
                    Some(_) => Travel::between(self.previous, current),
                    None => Travel::Forward,
                };
                slide = switch_in(slide_key, travel, t, slide)
                    .w_full()
                    .h_full()
                    .center();
            }
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(prev)
                .child(card_frame(
                    t,
                    CardStyle::Sunken,
                    el().grow(1.0).h(self.height).clip().center().child(slide),
                ))
                .child(next)
        };

        let mut dots = row().align(Align::Center).gap(6.0);
        for i in 0..count {
            let on = i == current;
            let mut d = el()
                .key(format!("{key}:dot{i}"))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(format!("Slide {}", i + 1))
                .size(if on { 18.0 } else { 6.0 }, 6.0)
                .radius(t.radii.pill)
                .fill(if on { c.accent } else { c.line_strong })
                .animate(slip_spring());
            if let Some(cb) = &go
                && !on
            {
                let cb = Rc::clone(cb);
                d = d
                    .hover_fill(c.text_muted)
                    .on_press_with(move |s, a| cb(s, a, i));
            }
            dots = dots.child(pressable(t, d, false));
        }

        let mut root = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(stage)
            .child(dots);

        if let Some(cb) = go
            && count > 1
        {
            root = root.on_key_with(move |s, a, ev: &KeyEvent| {
                match key_move(ev, Axis::Horizontal, a.rtl()) {
                    Some(Move::Previous) if current > 0 => {
                        cb(s, a, current - 1);
                        true
                    }
                    Some(Move::Next) if current + 1 < count => {
                        cb(s, a, current + 1);
                        true
                    }
                    _ => false,
                }
            });
        }
        root
    }
}

// ---- AspectRatio ----

/// Fixed aspect-ratio frame (`width / ratio`) with rounded clipping
/// `aspect-ratio.tsx`.
pub struct AspectRatio<S> {
    width: f32,
    ratio: f32,
    child: El<S>,
}

impl<S> AspectRatio<S> {
    /// Creates an aspect-ratio container of `width` px and `width / height` `ratio` (e.g. `16.0 / 9.0`).
    pub fn new(width: f32, ratio: f32, child: El<S>) -> AspectRatio<S> {
        AspectRatio {
            width: width.max(16.0),
            ratio: ratio.max(0.1),
            child,
        }
    }

    /// Builds the aspect-ratio clipped box.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let h = (self.width / self.ratio).round().max(16.0);
        el().size(self.width, h)
            .shrink(0.0)
            .radius(t.radii.medium)
            .border(1.0, t.colors.line)
            .fill(t.colors.sunken)
            .clip()
            .center()
            .child(self.child)
    }
}

// ---- AvatarGroup ----

/// Overlapping stacked avatar group with crisp `2px` cutout rings and optional `+N` overflow count.
pub struct AvatarGroup {
    entries: Vec<(String, String)>,
    size: f32,
    max: usize,
}

impl AvatarGroup {
    /// Creates an avatar group from `(name, initials)` pairs.
    pub fn new(entries: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        AvatarGroup {
            entries: entries
                .into_iter()
                .map(|(n, i)| (n.into(), i.into()))
                .collect(),
            size: 32.0,
            max: 4,
        }
    }

    /// Sets avatar diameter in logical px (default `32.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(20.0);
        self
    }

    /// Maximum number of individual avatars shown before showing a `+N` counter pill.
    pub fn max_visible(mut self, count: usize) -> Self {
        self.max = count.max(1);
        self
    }

    /// Builds the stacked avatar group element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let overlap = -(self.size * 0.28).round();
        let visible = self.entries.len().min(self.max);
        let extra = self.entries.len().saturating_sub(visible);

        let mut stack = row().role(Role::Group).label("Team").align(Align::Center);
        let ring_d = self.size + 4.0;
        // The one under the pointer lifts a few px out of the row, and settles back.
        let lift = if cx.reduced_motion() { 0.0 } else { 3.0 };
        for (i, (name, initials)) in self.entries.into_iter().take(visible).enumerate() {
            let ring = el()
                .size(ring_d, ring_d)
                .shrink(0.0)
                .radius(ring_d * 0.5)
                .fill(c.raised)
                .center()
                .translate(0.0, -lift)
                .until_reached(Transition::new(slip_spring()).offset(0.0, lift))
                .child(Avatar::new(name, initials).size(self.size).build(cx));
            // The pointer is read on a box that stays put, so a lifted face cannot slide out
            // from under it.
            let mut spot = el().size(ring_d, ring_d).shrink(0.0).child(ring);
            if i > 0 {
                spot = spot.margin_start(overlap);
            }
            stack = stack.child(spot);
        }
        if extra > 0 {
            stack = stack.child(
                el().size(ring_d, ring_d)
                    .shrink(0.0)
                    .margin_start(overlap)
                    .radius(ring_d * 0.5)
                    .fill(c.raised)
                    .center()
                    .child(
                        el().size(self.size, self.size)
                            .shrink(0.0)
                            .radius(self.size * 0.5)
                            .fill(c.sunken)
                            .border(1.0, c.line)
                            .center()
                            .child(
                                text(format!("+{extra}"))
                                    .font_size((self.size * 0.34).max(11.0))
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_muted),
                            ),
                    ),
            );
        }
        stack
    }
}

// ---- Steps ----

/// Progress state of one step in [`Steps`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    /// Completed step (checkmark badge).
    Done,
    /// Current active step.
    Current,
    /// Upcoming step.
    Upcoming,
}

/// One step inside a horizontal [`Steps`] progress stepper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepItem {
    /// Step title.
    pub title: String,
    /// Optional concise caption.
    pub caption: Option<String>,
    /// Current completion state.
    pub state: StepState,
}

impl StepItem {
    /// Creates a step item.
    pub fn new(title: impl Into<String>, state: StepState) -> StepItem {
        StepItem {
            title: title.into(),
            caption: None,
            state,
        }
    }

    /// Sets optional muted caption text beneath the title.
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = Some(words.into());
        self
    }
}

/// Horizontal multi-step wizard progress indicator with connecting hairline tracks. A change of
/// step moves: the track behind a step that is done fills toward the next, the step's mark
/// turns from a ring into a filled disc as its check draws itself in, and the halo round the
/// current step slides to the new one. A window narrower than 560 px has the steps under each
/// other.
pub struct Steps<S = ()> {
    key: Key,
    items: Vec<StepItem>,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> Steps<S> {
    /// Creates a horizontal stepper from `items`.
    pub fn new(key: impl Into<Key>, items: impl IntoIterator<Item = StepItem>) -> Steps<S> {
        Steps {
            key: key.into(),
            items: items.into_iter().collect(),
            on_select: None,
        }
    }

    /// Makes each step clickable and invokes `f` with the selected 0-based step index.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the stepper element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let narrow = is_narrow(cx);
        let mut bar = row_or_col(is_narrow(cx))
            .key(self.key.clone())
            .role(Role::Group)
            .label("Progress steps")
            .w_full()
            .align(if narrow { Align::Start } else { Align::Center })
            .gap(t.spacing.s2);

        // The check of a done step, drawn from its short arm to the end of its long one.
        let mut check = Path::new();
        check
            .move_to(Point::new(3.0, 6.3))
            .line_to(Point::new(5.2, 8.5))
            .line_to(Point::new(9.2, 3.8));
        let check_view = Rect::new(0.0, 0.0, 12.0, 12.0);

        let total = self.items.len();
        for (i, step) in self.items.into_iter().enumerate() {
            let done = step.state == StepState::Done;
            let (fill, line) = match step.state {
                StepState::Done => (c.accent, c.accent),
                StepState::Current => (c.raised, c.accent),
                StepState::Upcoming => (c.sunken, c.line),
            };
            // One disc per step whose fill and ring move to the step's state: a ring that
            // fills as the step is done and empties when it is gone back to.
            let mut dot = el()
                .key(format!("{key}:dot{i}"))
                .size(24.0, 24.0)
                .shrink(0.0)
                .radius(t.radii.pill)
                .fill(fill)
                .border(1.5, line)
                .center()
                .animate(gentle(t));
            if step.state == StepState::Current {
                // The halo of the current step, one on the screen: it slides to the next.
                dot = dot.child(selection_mark(
                    format!("{key}:mark"),
                    el().absolute()
                        // Centred on the dot: (31 - 24) / 2 out, past the dot's 1.5 border.
                        .left(-5.0)
                        .top(-5.0)
                        .size(31.0, 31.0)
                        .radius(t.radii.pill)
                        .border(1.5, c.accent.with_alpha(0.3)),
                ));
            }
            dot = dot.child(
                path(check.clone())
                    .key(format!("{key}:check{i}"))
                    .view_box(check_view)
                    .size(14.0, 14.0)
                    .absolute()
                    .left(3.5)
                    .top(3.5)
                    .path_stroke(c.on_accent, 1.8)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round)
                    .trim(0.0, if done { 1.0 } else { 0.0 })
                    .animate(Motion::ease(CHECK_DRAW)),
            );
            if !done {
                let current = step.state == StepState::Current;
                dot = dot.child(
                    text(format!("{}", i + 1))
                        .key(format!("{key}:num{i}"))
                        .font_size(t.text.xs.size)
                        .weight(if current {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if current { c.text_strong } else { c.text_muted })
                        .animate(quick(t))
                        .enter(Transition::fade(gentle(t)).scale(0.6))
                        .exit(Transition::fade(quick(t)).scale(0.6)),
                );
            }
            let upcoming = step.state == StepState::Upcoming;
            let title_text = step.title.clone();
            let mut label_col = col().gap(1.0).child(
                text(step.title)
                    .key(format!("{key}:title{i}"))
                    .font_size(t.text.xs.size)
                    .weight(if upcoming {
                        t.text.weight.regular
                    } else {
                        t.text.weight.medium
                    })
                    .color(if upcoming {
                        c.text_muted
                    } else {
                        c.text_strong
                    })
                    .animate(quick(t)),
            );
            if let Some(cap) = step.caption {
                label_col =
                    label_col.child(text(cap).font_size(t.text.xs.size).color(c.text_muted));
            }
            let item_row = row()
                .align(Align::Center)
                .gap(8.0)
                .child(dot)
                .child(label_col);
            let node = if let Some(cb) = &self.on_select {
                let f = Rc::clone(cb);
                pressable(
                    t,
                    item_row
                        .key(format!("{key}:st{i}"))
                        .role(Role::Button)
                        .press(t, Press::Standard)
                        .label(title_text)
                        .radius(t.radii.small)
                        .on_press_with(move |s, a| f(s, a, i)),
                    false,
                )
            } else {
                item_row
            };
            let node = if step.state == StepState::Current {
                node.current_kind(Current::Step)
            } else {
                node
            };
            bar = bar.child(node);
            if i + 1 < total {
                // The track to the next step, and the accent that fills it from this end once
                // this step is done (and drains back when it is not).
                let track = if narrow {
                    // Under the middle of the dot, which is 24 px wide.
                    col().w(2.0).h(12.0).margin_start(11.0)
                } else {
                    row().grow(1.0).min_w(12.0).h(2.0)
                };
                bar = bar.child(track.radius(t.radii.pill).fill(c.line).clip().child({
                    let fill = el()
                        .key(format!("{key}:line{i}"))
                        .radius(t.radii.pill)
                        .fill(c.accent)
                        .animate(Motion::ease(LINE_FILL));
                    match (narrow, done) {
                        (false, true) => fill.h_full().w_full(),
                        (false, false) => fill.h_full().w(0.0),
                        (true, true) => fill.w_full().h_full(),
                        (true, false) => fill.w_full().h(0.0),
                    }
                }));
            }
        }
        bar
    }
}

/// How long, in seconds, the track behind a step that is done takes to fill, and its check to
/// draw.
const LINE_FILL: f32 = 0.5;
const CHECK_DRAW: f32 = 0.4;

// ---- StatCard ----

/// Dashboard KPI metric card with value, semantic delta badge, caption, and
/// optional inline vector sparkline.
pub struct StatCard {
    label: String,
    value: String,
    delta: Option<(String, Tone)>,
    caption: Option<String>,
    sparkline: Vec<f64>,
    tone: Tone,
}

impl StatCard {
    /// Creates a KPI stat card with `label` and prominent `value`.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> StatCard {
        StatCard {
            label: label.into(),
            value: value.into(),
            delta: None,
            caption: None,
            sparkline: Vec::new(),
            tone: Tone::Accent,
        }
    }

    /// Adds a semantic delta badge beside the label (e.g. `("+12.4%", Tone::Success)`).
    pub fn delta(mut self, words: impl Into<String>, tone: Tone) -> Self {
        self.delta = Some((words.into(), tone));
        self
    }

    /// Sets muted caption text beneath the value.
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = Some(words.into());
        self
    }

    /// Adds a compact vector sparkline trend beside the metric.
    pub fn sparkline(mut self, values: impl IntoIterator<Item = f64>, tone: Tone) -> Self {
        self.sparkline = values.into_iter().collect();
        self.tone = tone;
        self
    }

    /// Builds the KPI stat card element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut top = row().w_full().align(Align::Center).gap(t.spacing.s2).child(
            text(self.label)
                .grow(1.0)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(c.text_muted),
        );
        if let Some((words, tone)) = self.delta {
            top = top.child(Tag::new(words).tone(tone).build(cx));
        }

        let mut mid = row().w_full().align(Align::End).gap(t.spacing.s3).child(
            text(self.value)
                .grow(1.0)
                .font_size(t.text.xl.size)
                .weight(t.text.weight.bold)
                .color(c.text_strong),
        );

        if self.sparkline.len() >= 2 {
            let (sw, sh) = (76.0_f32, 26.0_f32);
            let min_v = self.sparkline.iter().copied().fold(f64::INFINITY, f64::min);
            let max_v = self
                .sparkline
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
            let span = (max_v - min_v).max(1e-6);
            let n = (self.sparkline.len() - 1) as f32;
            let mut p = Path::new();
            for (i, &v) in self.sparkline.iter().enumerate() {
                let x = 2.0 + (i as f32 / n) * (sw - 4.0);
                let y = sh - 3.0 - (((v - min_v) / span) as f32) * (sh - 6.0);
                if i == 0 {
                    p.move_to(Point::new(x, y));
                } else {
                    p.line_to(Point::new(x, y));
                }
            }
            mid = mid.child(
                path(p)
                    .view_box(Rect::new(0.0, 0.0, sw, sh))
                    .size(sw, sh)
                    .shrink(0.0)
                    .path_stroke(tone_color(t, self.tone), 1.75)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round),
            );
        }

        let mut card = card_frame(
            t,
            CardStyle::Raised,
            col()
                .w_full()
                .pad(t.spacing.s4)
                .gap(t.spacing.s2)
                .child(top)
                .child(mid),
        );

        if let Some(cap) = self.caption {
            card = card.child(text(cap).font_size(t.text.xs.size).color(c.text_muted));
        }
        card
    }
}

// ---- Rating ----

/// Interactive 1..=N star [`Rating`] input supporting click selection and Left/Right arrow stepping.
pub struct Rating<S> {
    key: Key,
    label: String,
    value: u8,
    max: u8,
    on_change: Option<Handler<S, u8>>,
}

impl<S: 'static> Rating<S> {
    /// Creates a 5-star rating control at `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: u8) -> Rating<S> {
        Rating {
            key: key.into(),
            label: label.into(),
            value,
            max: 5,
            on_change: None,
        }
    }

    /// Sets total number of stars (clamped to `1..=10`).
    pub fn max(mut self, count: u8) -> Self {
        self.max = count.clamp(1, 10);
        self
    }

    /// Called with the selected star rating (`1..=max`).
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, u8) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the rating element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let max = self.max;
        let val = self.value.min(max);

        let mut row_el = row()
            .key(self.key.clone())
            .role(Role::Slider)
            .label(self.label)
            .range(f64::from(val), 0.0, f64::from(max), 1.0)
            .value_text(format!("{val} of {max}"))
            .radius(t.radii.small)
            .align(Align::Center)
            .shrink(0.0);

        let mut stars = row().align(Align::Center).gap(2.0).a11y_hidden(true);

        for star in 1..=max {
            let lit = star <= val;
            let star_glyph = star_path();
            let star_view = Rect::new(0.0, 0.0, 24.0, 24.0);
            let star_el = if lit {
                path(star_glyph)
                    .view_box(star_view)
                    .size(16.0, 16.0)
                    .path_fill(c.warning)
                    .path_stroke(c.warning, 1.2)
                    .stroke_join(Join::Round)
            } else {
                path(star_glyph)
                    .view_box(star_view)
                    .size(16.0, 16.0)
                    .path_stroke(c.text_muted, 1.6)
                    .stroke_join(Join::Round)
            };
            let mut hit = row()
                .key(format!("{}:s{star}", self.key))
                .size(26.0, 26.0)
                .center()
                .radius(t.radii.small)
                .cursor(Cursor::Pointer)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .press(t, Press::Compact)
                .child(star_el);
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                hit = hit.on_press_with(move |s, a| cb(s, a, star));
            }
            stars = stars.child(hit);
        }

        row_el = row_el.child(stars);

        if let Some(cb) = self.on_change {
            let cb_adj = Rc::clone(&cb);
            row_el = row_el
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    // More stars are toward the end of the line, which is the left in a line
                    // that runs right to left.
                    let (more, less) = if a.rtl() {
                        ("ArrowLeft", "ArrowRight")
                    } else {
                        ("ArrowRight", "ArrowLeft")
                    };
                    let next = match ev.key.as_str() {
                        "ArrowUp" => val.saturating_add(1).min(max),
                        "ArrowDown" => val.saturating_sub(1),
                        "Home" => 0,
                        "End" => max,
                        key if key == more => val.saturating_add(1).min(max),
                        key if key == less => val.saturating_sub(1),
                        _ => return false,
                    };
                    if next != val {
                        cb(s, a, next);
                    }
                    next != val
                })
                .on_adjust_with(move |s, a, adjust| {
                    let next = match adjust {
                        Adjust::Increment => val.saturating_add(1).min(max),
                        Adjust::Decrement => val.saturating_sub(1),
                        Adjust::Set(v) if v.is_finite() => {
                            v.round().clamp(0.0, f64::from(max)) as u8
                        }
                        Adjust::Set(_) => return,
                    };
                    cb_adj(s, a, next);
                });
        }
        pressable(t, row_el, false)
    }
}

/// Crisp 5-point GPU vector star path in a `24 × 24` viewBox (replaces Unicode `★`/`☆` glyphs).
pub(crate) fn star_path() -> Path {
    let mut p = Path::new();
    let (cx, cy, r_out, r_in) = (12.0_f32, 12.2_f32, 9.6_f32, 4.1_f32);
    for i in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * (std::f32::consts::PI / 5.0);
        let r = if i % 2 == 0 { r_out } else { r_in };
        let pt = Point::new(cx + r * angle.cos(), cy + r * angle.sin());
        if i == 0 {
            p.move_to(pt);
        } else {
            p.line_to(pt);
        }
    }
    p.close();
    p
}
