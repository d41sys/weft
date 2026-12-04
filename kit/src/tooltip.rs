//! Floating tooltip: a short explanation (and optional shortcut hint) shown on hover or keyboard
//! focus after a brief delay.

use weft::motion::{Motion, Transition};
use weft::{Align, Cross, Cx, El, Key, Placement, Role, Side, overlay, row, text};

use crate::containers::{Keybind, KeybindVariant};
use crate::hover::HoverModel;

/// Delay before a pointer-hovered tooltip opens, in seconds.
const DELAY: f32 = 0.4;
const TICK: f32 = 0.05;

/// Model holding open/delay state for a [`Tooltip`] (shares timing semantics with [`HoverModel`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TooltipModel(HoverModel);

impl TooltipModel {
    /// Creates a closed tooltip model.
    pub fn new() -> TooltipModel {
        TooltipModel::default()
    }

    /// Returns `true` while the tooltip is visible.
    pub fn is_open(&self) -> bool {
        self.0.is_open()
    }
}

/// A compact floating tooltip anchored to a trigger element.
pub struct Tooltip<S> {
    key: Key,
    trigger: El<S>,
    words: String,
    shortcut: Option<Vec<String>>,
    side: Side,
    delay: f32,
    open: bool,
    bind: Option<fn(&mut S) -> &mut TooltipModel>,
}

impl<S: 'static> Tooltip<S> {
    /// Wraps `trigger` with a tooltip displaying `words`.
    pub fn new(key: impl Into<Key>, trigger: El<S>, words: impl Into<String>) -> Tooltip<S> {
        Tooltip {
            key: key.into(),
            trigger,
            words: words.into(),
            shortcut: None,
            side: Side::Top,
            delay: DELAY,
            open: false,
            bind: None,
        }
    }

    /// Shows an optional keyboard shortcut alongside the tooltip text.
    pub fn shortcut(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.shortcut = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// Sets the preferred placement side (`Side::Top` by default).
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Sets the hover open delay in seconds (default `0.4`).
    pub fn delay(mut self, seconds: f32) -> Self {
        self.delay = seconds.max(0.0);
        self
    }

    /// Forces the tooltip visible (useful for galleries or static inspection).
    pub fn open(mut self, on: bool) -> Self {
        self.open = on;
        self
    }

    /// Binds this tooltip to a [`TooltipModel`] stored in state `S`.
    pub fn bind(mut self, model: &TooltipModel, get: fn(&mut S) -> &mut TooltipModel) -> Self {
        self.open = model.is_open();
        self.bind = Some(get);
        self
    }

    /// Builds the wrapped trigger element (and floating tooltip overlay when open).
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let delay = self.delay;
        let anchor_key = format!("{}:anchor", self.key);
        let mut trig = self.trigger.key(anchor_key.clone());

        if let Some(get) = self.bind {
            trig = trig
                .on_hover_with(move |s, _, on| {
                    get(s).0.hover_trigger(on, delay);
                })
                .on_focus_change_with(move |s, _, within| {
                    get(s).0.focus(within, delay);
                })
                .on_interval_with(TICK, move |s, a| {
                    get(s).0.tick(a.elapsed());
                });
        }

        if !self.open {
            return trig;
        }

        let surface = if t.scheme.is_dark() {
            c.overlay
        } else {
            c.text_strong
        };
        let ink = if t.scheme.is_dark() {
            c.text_strong
        } else {
            c.page
        };

        let mut bubble = overlay()
            .key(format!("{}:tip", self.key))
            .role(Role::Tooltip)
            .label(self.words.clone())
            .anchor(anchor_key)
            .placement(
                Placement::default()
                    .side(self.side)
                    .cross(Cross::Center)
                    .gap(6.0),
            )
            .no_focus()
            .pad_xy(t.spacing.s2 + 2.0, t.spacing.s1 + 1.0)
            .radius(t.radii.small)
            .fill(surface)
            .shadow(t.shadows.low)
            .enter(Transition::fade(Motion::ease(t.motion.fast)));

        let mut inner = row().align(Align::Center).gap(t.spacing.s2).child(
            text(self.words)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(ink),
        );
        if let Some(sc) = self.shortcut {
            inner = inner.child(Keybind::new(sc).variant(KeybindVariant::Inline).build(cx));
        }
        bubble = bubble.child(inner);

        row().key(self.key).child(trig).child(bubble)
    }
}
