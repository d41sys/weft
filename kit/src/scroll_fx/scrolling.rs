//! Views that act out their own scrolling.
//!
//! [`StickyStack`] and [`SectionStack`] are drawn by the engine's sticky elements alone: the
//! view does not run as they scroll. The others keep a [`ScrollSpot`], and a scroll step runs
//! the view only when what they draw has changed.

use std::rc::Rc;

use weft::Path;
use weft::{
    Act, Builtin, Cx, El, Key, Rect, Role, ScrollState, Theme, col, el, icon, path, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::look::{
    Action, Travel, gentle, hover_surface, popover_enter, popover_exit, pressable, scaled,
    switch_in,
};
use crate::progress::Spinner;
use crate::scroll_fx::{finite, length};

/// What a scroll-driven part remembers: the one number it draws from (how far something has
/// got, or which step is read). Keep one per part.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollSpot {
    value: f32,
}

impl ScrollSpot {
    /// The number: px, a share of 1 or a step, as the part says.
    pub fn value(&self) -> f32 {
        self.value
    }
}

/// Tells `get` what `read` makes of each scroll of `view`, and leaves the view alone when it
/// has not changed.
fn watch<S: 'static>(
    view: El<S>,
    get: fn(&mut S) -> &mut ScrollSpot,
    read: impl Fn(ScrollState) -> f32 + 'static,
) -> El<S> {
    view.on_scroll_with(move |s, a, state| {
        let value = finite(read(state));
        let spot = get(s);
        if spot.value == value {
            a.view_unchanged();
        } else {
            spot.value = value;
        }
    })
}

/// A scroll view of the kit: `height` px high, in a hairline frame, reached by the keyboard.
fn scroller<S>(t: &Theme, key: Key, label: String, height: f32) -> El<S> {
    col()
        .key(key)
        .h(length(height))
        .w_full()
        .scroll_y()
        .radius(t.radii.large)
        .border(1.0, t.colors.line)
        .role(Role::Group)
        .label(label)
        .focusable()
        .focus_ring(t.colors.focus_ring)
}

// ---------------------------------------------------------------------------
// StickyStack and SectionStack
// ---------------------------------------------------------------------------

/// Cards that pile up as they are scrolled: each stops a little below the one before, over it,
/// so the pile shows a strip of every card under the top one.
pub struct StickyStack<S> {
    key: Key,
    label: String,
    height: f32,
    cards: Vec<El<S>>,
    peek: f32,
    gap: Option<f32>,
}

impl<S: 'static> StickyStack<S> {
    /// A view `height` px high named `label` over `cards`, each with a fill of its own.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        height: f32,
        cards: impl IntoIterator<Item = El<S>>,
    ) -> Self {
        StickyStack {
            key: key.into(),
            label: label.into(),
            height,
            cards: cards.into_iter().collect(),
            peek: 14.0,
            gap: None,
        }
    }

    /// How much of each card shows above the next in the pile, px (14).
    pub fn peek(mut self, px: f32) -> Self {
        self.peek = length(px);
        self
    }

    /// The room between cards before they pile, px (the theme's `s4`).
    pub fn gap(mut self, px: f32) -> Self {
        self.gap = Some(length(px));
        self
    }

    /// Builds the view.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let gap = self.gap.unwrap_or(t.spacing.s4);
        let n = self.cards.len();
        let mut view = scroller(t, self.key, self.label, self.height)
            .pad_xy(t.spacing.s4, 0.0)
            .gap(gap)
            .child(el().h(0.0).shrink(0.0));
        for (i, card) in self.cards.into_iter().enumerate() {
            let down = i as f32 * self.peek;
            // The room above the card is what holds it that far down once it sticks; the
            // margin takes the same away from the gap before it.
            view = view.child(
                col()
                    .w_full()
                    .shrink(0.0)
                    .sticky_top()
                    .margin_edges(weft::Edges {
                        top: -down,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .pad_edges(weft::Edges {
                        top: down + t.spacing.s3,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .child(card),
            );
        }
        // Room to scroll the last card onto the pile.
        let tail = (self.height - n as f32 * self.peek).max(0.0) * 0.45;
        view.child(el().h(tail).shrink(0.0))
    }
}

/// Full sections that cover each other: each stays at the top while the next slides over it.
pub struct SectionStack<S> {
    key: Key,
    label: String,
    height: f32,
    sections: Vec<El<S>>,
}

impl<S: 'static> SectionStack<S> {
    /// A view `height` px high named `label` over `sections`, each made to fill it and each
    /// with a fill of its own.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        height: f32,
        sections: impl IntoIterator<Item = El<S>>,
    ) -> Self {
        SectionStack {
            key: key.into(),
            label: label.into(),
            height,
            sections: sections.into_iter().collect(),
        }
    }

    /// Builds the view.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let inner = (length(self.height) - 2.0).max(0.0);
        let mut view = scroller(t, self.key, self.label, self.height);
        for (i, section) in self.sections.into_iter().enumerate() {
            let mut slot = col()
                .w_full()
                .h(inner)
                .shrink(0.0)
                .sticky_top()
                .clip()
                .child(section.grow(1.0));
            if i > 0 {
                slot = slot.child(
                    el().absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .h(1.0)
                        .fill(t.colors.line_strong)
                        .a11y_hidden(true),
                );
            }
            view = view.child(slot);
        }
        view
    }
}

// ---------------------------------------------------------------------------
// ParallaxLayers
// ---------------------------------------------------------------------------

/// A scene whose layers move at different speeds as the page under it is scrolled.
pub struct ParallaxLayers<S> {
    key: Key,
    label: String,
    height: f32,
    scene: f32,
    layers: Vec<(f32, El<S>)>,
    content: Option<El<S>>,
    spot: ScrollSpot,
    get: fn(&mut S) -> &mut ScrollSpot,
}

impl<S: 'static> ParallaxLayers<S> {
    /// A view `height` px high named `label`; `spot` keeps how far it is scrolled (px).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        height: f32,
        spot: &ScrollSpot,
        get: fn(&mut S) -> &mut ScrollSpot,
    ) -> Self {
        ParallaxLayers {
            key: key.into(),
            label: label.into(),
            height,
            scene: height * 0.8,
            layers: Vec::new(),
            content: None,
            spot: *spot,
            get,
        }
    }

    /// The height of the scene, px (four fifths of the view).
    pub fn scene(mut self, px: f32) -> Self {
        self.scene = length(px);
        self
    }

    /// A layer of the scene, the farthest first. `depth` 0 moves with the page, 1 stands still.
    /// The layer fills the scene.
    pub fn layer(mut self, depth: f32, content: El<S>) -> Self {
        self.layers.push((finite(depth).clamp(-1.0, 1.0), content));
        self
    }

    /// What follows the scene.
    pub fn content(mut self, content: El<S>) -> Self {
        self.content = Some(content);
        self
    }

    /// Builds the view.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let still = cx.reduced_motion();
        let scene = length(self.scene);
        let y = if still { 0.0 } else { self.spot.value };
        let mut stage = el().w_full().h(scene).shrink(0.0).clip();
        for (depth, layer) in self.layers {
            stage = stage.child(
                col()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .translate(0.0, y * depth)
                    .child(layer.grow(1.0)),
            );
        }
        let mut view = scroller(t, self.key, self.label, self.height).child(stage);
        if let Some(content) = self.content {
            view = view.child(content.shrink(0.0));
        }
        // Once the scene is gone nothing more moves.
        watch(view, self.get, move |s| {
            if still {
                0.0
            } else {
                s.offset.y.clamp(0.0, scene).round()
            }
        })
    }
}

// ---------------------------------------------------------------------------
// ZoomReveal
// ---------------------------------------------------------------------------

/// A picture that grows from a card to the whole width while the page is scrolled past it,
/// and stays put while it grows.
pub struct ZoomReveal<S> {
    key: Key,
    label: String,
    height: f32,
    picture: El<S>,
    before: Option<(f32, El<S>)>,
    after: Option<El<S>>,
    from: f32,
    spot: ScrollSpot,
    get: fn(&mut S) -> &mut ScrollSpot,
}

impl<S: 'static> ZoomReveal<S> {
    /// A view `height` px high named `label` with `picture` (anything that fills a box);
    /// `spot` keeps how far it has grown, 0 to 1.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        height: f32,
        picture: El<S>,
        spot: &ScrollSpot,
        get: fn(&mut S) -> &mut ScrollSpot,
    ) -> Self {
        ZoomReveal {
            key: key.into(),
            label: label.into(),
            height,
            picture,
            before: None,
            after: None,
            from: 0.6,
            spot: *spot,
            get,
        }
    }

    /// What comes before the picture, `height` px of it.
    pub fn before(mut self, height: f32, content: El<S>) -> Self {
        self.before = Some((length(height), content));
        self
    }

    /// What follows the picture.
    pub fn after(mut self, content: El<S>) -> Self {
        self.after = Some(content);
        self
    }

    /// The size it starts at, a share of its full size (0.6).
    pub fn from(mut self, share: f32) -> Self {
        self.from = finite(share).clamp(0.1, 1.0);
        self
    }

    /// Builds the view.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let still = cx.reduced_motion();
        let inner = (length(self.height) - 2.0).max(0.0);
        // How far the scroll goes while the picture is held and grows.
        let run = if still { 0.0 } else { inner * 0.8 };
        let lead = self.before.as_ref().map_or(0.0, |b| b.0);
        let grown = if still { 1.0 } else { self.spot.value };
        let scale = self.from + (1.0 - self.from) * grown;
        let mut view = scroller(t, self.key, self.label, self.height);
        if let Some((h, content)) = self.before {
            view = view.child(col().w_full().h(h).shrink(0.0).child(content));
        }
        view = view.child(
            col().w_full().h(inner + run).shrink(0.0).child(
                col().w_full().h(inner).shrink(0.0).sticky_top().child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .scale(scale)
                        .radius(t.radii.large * (1.0 - grown))
                        .clip()
                        .child(self.picture.grow(1.0)),
                ),
            ),
        );
        if let Some(content) = self.after {
            view = view.child(content.shrink(0.0));
        }
        watch(view, self.get, move |s| {
            if run <= 0.0 {
                1.0
            } else {
                (((s.offset.y - lead) / run).clamp(0.0, 1.0) * 200.0).round() / 200.0
            }
        })
    }
}

// ---------------------------------------------------------------------------
// FooterReveal
// ---------------------------------------------------------------------------

/// A page whose footer lies under it: the page lifts off the footer as its end is reached.
pub struct FooterReveal<S> {
    key: Key,
    label: String,
    height: f32,
    content: El<S>,
    footer: El<S>,
    footer_height: f32,
    spot: ScrollSpot,
    get: fn(&mut S) -> &mut ScrollSpot,
}

impl<S: 'static> FooterReveal<S> {
    /// A view `height` px high named `label`: `content`, then the [`FooterReveal::footer`].
    /// `spot` keeps how much of the footer is still covered (px).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        height: f32,
        content: El<S>,
        spot: &ScrollSpot,
        get: fn(&mut S) -> &mut ScrollSpot,
    ) -> Self {
        FooterReveal {
            key: key.into(),
            label: label.into(),
            height,
            content,
            footer: el(),
            footer_height: 0.0,
            spot: *spot,
            get,
        }
    }

    /// The footer under the content, `height` px high.
    pub fn footer(mut self, height: f32, footer: El<S>) -> Self {
        self.footer_height = height;
        self.footer = footer;
        self
    }

    /// Builds the view.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let still = cx.reduced_motion();
        let fh = length(self.footer_height);
        let covered = if still { 0.0 } else { self.spot.value };
        let view = scroller(t, self.key, self.label, self.height)
            .child(self.content.shrink(0.0))
            .child(
                col()
                    .w_full()
                    .h(fh)
                    .shrink(0.0)
                    .clip()
                    .border(1.0, t.colors.line)
                    // Held against the bottom of the view: what has not come up yet is cut
                    // off at the top of its place.
                    .child(self.footer.h(fh).shrink(0.0).translate(0.0, -covered)),
            );
        watch(view, self.get, move |s| {
            if still {
                0.0
            } else {
                (s.content.h - s.offset.y - s.viewport.h)
                    .clamp(0.0, fh)
                    .round()
            }
        })
    }
}

// ---------------------------------------------------------------------------
// ScrollStory
// ---------------------------------------------------------------------------

type Stage<S> = Box<dyn Fn(&Cx, usize) -> El<S>>;

/// Steps of a story read by scrolling, beside a stage that stays and shows the step being read.
pub struct ScrollStory<S> {
    key: Key,
    label: String,
    height: f32,
    steps: Vec<El<S>>,
    stage: Stage<S>,
    spot: ScrollSpot,
    get: fn(&mut S) -> &mut ScrollSpot,
}

impl<S: 'static> ScrollStory<S> {
    /// A view `height` px high named `label` over `steps`; `stage(i)` shows step `i`. `spot`
    /// keeps the step being read.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        height: f32,
        steps: impl IntoIterator<Item = El<S>>,
        stage: impl Fn(&Cx, usize) -> El<S> + 'static,
        spot: &ScrollSpot,
        get: fn(&mut S) -> &mut ScrollSpot,
    ) -> Self {
        ScrollStory {
            key: key.into(),
            label: label.into(),
            height,
            steps: steps.into_iter().collect(),
            stage: Box::new(stage),
            spot: *spot,
            get,
        }
    }

    /// Builds the view.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_owned();
        let inner = (length(self.height) - 2.0).max(1.0);
        let n = self.steps.len();
        let step = (inner * 0.75).round().max(1.0);
        let at = (self.spot.value as usize).min(n.saturating_sub(1));
        let mut words = col().w(0.0).grow(1.0);
        for (i, s) in self.steps.into_iter().enumerate() {
            words = words.child(
                col()
                    .w_full()
                    .h(if i + 1 == n { inner } else { step })
                    .shrink(0.0)
                    .justify(weft::Justify::Center)
                    .pad(t.spacing.s5)
                    .opacity(if i == at { 1.0 } else { 0.4 })
                    .animate(gentle(t))
                    .child(s),
            );
        }
        let mut dots = row().gap(t.spacing.s2).center().a11y_hidden(true);
        for i in 0..n {
            dots = dots.child(
                el().size(if i == at { 16.0 } else { 6.0 }, 6.0)
                    .radius(t.radii.pill)
                    .fill(if i == at {
                        t.colors.accent
                    } else {
                        t.colors.line_strong
                    })
                    .animate(gentle(t)),
            );
        }
        let shown = if n == 0 {
            el()
        } else {
            switch_in(
                format!("{key}:stage:{at}"),
                Travel::Swap,
                t,
                col()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .center()
                    .child((self.stage)(cx, at)),
            )
        };
        let stage = col().w(0.0).grow(1.0).child(
            col()
                .w_full()
                .h(inner)
                .shrink(0.0)
                .sticky_top()
                .pad(t.spacing.s4)
                .gap(t.spacing.s3)
                .child(el().key(format!("{key}:stage")).grow(1.0).child(shown))
                .child(dots),
        );
        let view = scroller(t, self.key, self.label, self.height)
            .value_text(format!("{}/{}", at + 1, n))
            .child(
                row()
                    .w_full()
                    .shrink(0.0)
                    .align(weft::Align::Stretch)
                    .child(words)
                    .child(stage),
            );
        watch(view, self.get, move |s| {
            ((s.offset.y + inner * 0.5) / step)
                .floor()
                .clamp(0.0, n.saturating_sub(1) as f32)
        })
    }
}

// ---------------------------------------------------------------------------
// ScrollTimeline
// ---------------------------------------------------------------------------

/// A timeline whose line fills as it is read: each entry's dot lights as the line reaches it.
pub struct ScrollTimeline<S> {
    key: Key,
    label: String,
    height: f32,
    entries: Vec<El<S>>,
    entry: f32,
    spot: ScrollSpot,
    get: fn(&mut S) -> &mut ScrollSpot,
}

impl<S: 'static> ScrollTimeline<S> {
    /// A view `height` px high named `label` over `entries`; `spot` keeps how far down the
    /// line has got (px).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        height: f32,
        entries: impl IntoIterator<Item = El<S>>,
        spot: &ScrollSpot,
        get: fn(&mut S) -> &mut ScrollSpot,
    ) -> Self {
        ScrollTimeline {
            key: key.into(),
            label: label.into(),
            height,
            entries: entries.into_iter().collect(),
            entry: 96.0,
            spot: *spot,
            get,
        }
    }

    /// The height of one entry, px (96).
    pub fn entry_height(mut self, px: f32) -> Self {
        self.entry = length(px).max(24.0);
        self
    }

    /// Builds the view.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let entry = scaled(t, self.entry);
        let top = t.spacing.s4;
        let read = self.spot.value;
        let n = self.entries.len();
        let total = entry * n as f32;
        let dot = 12.0;
        let mid = 14.0;
        let mut list = col().w_full().shrink(0.0).pad_edges(weft::Edges {
            top,
            right: 0.0,
            bottom: top,
            left: 0.0,
        });
        for (i, content) in self.entries.into_iter().enumerate() {
            let at = i as f32 * entry + mid;
            let lit = read >= at;
            let mut rail = el().w(dot).h(entry).shrink(0.0);
            if i + 1 < n {
                let line = |h: f32, color| {
                    el().absolute()
                        .left(dot * 0.5 - 1.0)
                        .top(mid)
                        .w(2.0)
                        .h(h)
                        .fill(color)
                };
                rail = rail
                    .child(line(entry, c.line_strong))
                    .child(line((read - at).clamp(0.0, entry), c.accent).animate(gentle(t)));
            }
            rail = rail.child(
                el().absolute()
                    .left(0.0)
                    .top(mid - dot * 0.5)
                    .size(dot, dot)
                    .radius(t.radii.pill)
                    .fill(if lit { c.accent } else { c.raised })
                    .border(2.0, if lit { c.accent } else { c.line_strong })
                    .animate(gentle(t)),
            );
            list = list.child(
                row()
                    .w_full()
                    .h(entry)
                    .shrink(0.0)
                    .gap(t.spacing.s3)
                    .pad_xy(t.spacing.s4, 0.0)
                    .role(Role::ListItem)
                    .child(rail.a11y_hidden(true))
                    .child(col().grow(1.0).min_w(0.0).child(content)),
            );
        }
        let view = scroller(t, self.key, self.label, self.height).child(list);
        watch(view, self.get, move |s| {
            // The line reads two thirds of the way down the view, and is full at the end.
            let end = (s.content.h - s.viewport.h - s.offset.y).max(0.0);
            let near = s.viewport.h * 0.66;
            let read = s.offset.y - top + near + (s.viewport.h - near - end).max(0.0);
            (read / 4.0).round().clamp(0.0, (total / 4.0).round()) * 4.0
        })
    }
}

// ---------------------------------------------------------------------------
// BackToTop
// ---------------------------------------------------------------------------

/// A round button that shows once a scroll view is down, with a ring that fills as the end
/// nears, and glides back to the top when pressed.
pub struct BackToTop {
    key: Key,
    label: String,
    scroll: String,
    top: Key,
    offset: f32,
}

impl BackToTop {
    /// A button keyed `key`, named `label`, for the scroll view keyed `scroll`, that brings
    /// the element keyed `top` (the first thing in it) back into view.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        scroll: impl Into<String>,
        top: impl Into<Key>,
    ) -> BackToTop {
        BackToTop {
            key: key.into(),
            label: label.into(),
            scroll: scroll.into(),
            top: top.into(),
            offset: 120.0,
        }
    }

    /// How far down, px, before the button shows (120).
    pub fn offset(mut self, px: f32) -> Self {
        self.offset = length(px);
        self
    }

    /// Builds the button, or an empty element near the top. Place it `absolute` over a corner
    /// of the view.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let Some(state) = cx.scroll(&self.scroll).filter(|s| s.offset.y > self.offset) else {
            return el().a11y_hidden(true);
        };
        let t = cx.theme();
        let c = &t.colors;
        let run = (state.content.h - state.viewport.h).max(1.0);
        let share = finite(state.offset.y / run).clamp(0.0, 1.0);
        let side = 40.0;
        let ring = |share: f32, ink| {
            let width = 2.0;
            let mut circle = Path::new();
            circle.arc(
                weft::Point::new(side * 0.5, side * 0.5),
                (side - width) * 0.5,
                (side - width) * 0.5,
                -std::f32::consts::FRAC_PI_2,
                std::f32::consts::TAU,
            );
            path(circle)
                .view_box(Rect::new(0.0, 0.0, side, side))
                .size(side, side)
                .path_stroke(ink, width)
                .trim(0.0, share)
                .absolute()
                .left(-1.0)
                .top(-1.0)
                .a11y_hidden(true)
        };
        let top = self.top;
        pressable(t, row(), false)
            .key(self.key)
            .size(side, side)
            .center()
            .radius(t.radii.pill)
            .fill(c.overlay)
            .border(1.0, c.line)
            .hover_fill(hover_surface(t, c.overlay))
            .role(Role::Button)
            .label(self.label)
            .value_text(cx.percent(f64::from(share), 0))
            .on_press_with(move |_: &mut S, a: &mut Act| a.glide_into_view(top.clone()))
            .child(ring(1.0, c.line))
            .child(ring(share, c.accent))
            .child(
                icon(Builtin::ArrowUp)
                    .size(18.0)
                    .color(c.text_strong)
                    .into(),
            )
            .enter(popover_enter(t))
            .exit(popover_exit(t))
    }
}

// ---------------------------------------------------------------------------
// InfiniteLoader
// ---------------------------------------------------------------------------

/// Where a list that loads more as it goes has got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoaderState {
    /// There is more, and it has not been asked for: a button asks.
    #[default]
    Idle,
    /// It is coming.
    Loading,
    /// It did not come: a button asks again.
    Failed,
    /// There is no more.
    End,
}

/// The words of an [`InfiniteLoader`].
#[derive(Clone, Debug)]
pub struct LoaderLabels {
    /// Asking for more ("Load more").
    pub more: String,
    /// While it comes ("Loading more").
    pub loading: String,
    /// When it did not ("Could not load more").
    pub failed: String,
    /// Asking again ("Try again").
    pub retry: String,
    /// At the end ("That is everything").
    pub end: String,
}

/// The mark under a list that loads in pieces: ask for more, loading, failed with a way to try
/// again, or the end. It keeps its height, so the list does not jump between them.
pub struct InfiniteLoader<S> {
    key: Key,
    state: LoaderState,
    labels: LoaderLabels,
    on_load: Option<Action<S>>,
}

impl<S: 'static> InfiniteLoader<S> {
    /// The mark in `state`.
    pub fn new(key: impl Into<Key>, state: LoaderState, labels: LoaderLabels) -> Self {
        InfiniteLoader {
            key: key.into(),
            state,
            labels,
            on_load: None,
        }
    }

    /// Runs when more is asked for, the first time or again.
    pub fn on_load(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_load = Some(Rc::new(f));
        self
    }

    /// Builds the mark.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let words = |s: &str, color| text(s).font_size(t.text.xs.size).color(color);
        let button = |label: &str| {
            let mut b = Button::new(format!("{key}:load"), label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small);
            if let Some(f) = self.on_load.clone() {
                b = b.on_press(move |s, a| f(s, a));
            }
            b.build(cx)
        };
        let rule = || el().grow(1.0).h(1.0).fill(c.line).a11y_hidden(true);
        let line = || row().gap(t.spacing.s3).center().w_full();
        let (name, face) = match self.state {
            LoaderState::Idle => ("idle", line().child(button(&self.labels.more))),
            LoaderState::Loading => (
                "loading",
                line()
                    .gap(t.spacing.s2)
                    .child(
                        Spinner::new(format!("{key}:spin"), self.labels.loading.clone())
                            .size(14.0)
                            .build(cx),
                    )
                    .child(words(&self.labels.loading, c.text_muted).a11y_hidden(true)),
            ),
            LoaderState::Failed => (
                "failed",
                line()
                    .child(icon(Builtin::CircleAlert).size(14.0).color(c.danger).into())
                    .child(words(&self.labels.failed, c.text_body))
                    .child(button(&self.labels.retry)),
            ),
            LoaderState::End => (
                "end",
                line()
                    .child(rule())
                    .child(words(&self.labels.end, c.text_muted))
                    .child(rule()),
            ),
        };
        el().key(self.key)
            .w_full()
            .h(scaled(t, 40.0))
            .shrink(0.0)
            .role(Role::Status)
            .child(switch_in(
                format!("{key}:{name}"),
                Travel::Swap,
                t,
                face.absolute().left(0.0).top(0.0).right(0.0).bottom(0.0),
            ))
    }
}
