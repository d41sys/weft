//! Floating tooltip: a short explanation (and optional shortcut hint) shown on hover or keyboard
//! focus after a brief delay.

use weft::{
    Align, ColorExt, Cross, Cx, El, Family, Key, KeyEvent, Placement, Role, Side, col, overlay,
    row, text,
};

use crate::hover::HoverModel;
use crate::kbd::{Kbd, KbdVariant};
use crate::look::overlay_origin;

/// Delay before a pointer-hovered tooltip opens, in seconds.
const DELAY: f32 = 0.4;
const TICK: f32 = 0.05;

/// The widest a tooltip with a description gets, px.
const RICH_W: f32 = 240.0;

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
    description: Option<String>,
    shortcut: Option<Vec<String>>,
    side: Side,
    delay: f32,
    open: bool,
    waiting: bool,
    bind: Option<fn(&mut S) -> &mut TooltipModel>,
}

impl<S: 'static> Tooltip<S> {
    /// Wraps `trigger` with a tooltip displaying `words`.
    pub fn new(key: impl Into<Key>, trigger: El<S>, words: impl Into<String>) -> Tooltip<S> {
        Tooltip {
            key: key.into(),
            trigger,
            words: words.into(),
            description: None,
            shortcut: None,
            side: Side::Top,
            delay: DELAY,
            open: false,
            waiting: false,
            bind: None,
        }
    }

    /// Adds a secondary description line below `words`, turning the tooltip into a rich card.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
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
        self.waiting = model.0.waiting();
        self.bind = Some(get);
        self
    }

    /// Builds the wrapped trigger element (and floating tooltip overlay when open).
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let delay = self.delay;
        let anchor_key = format!("{}:anchor", self.key);
        let tip_key = format!("{}:tip", self.key);
        let mut trig = self.trigger.key(anchor_key.clone());
        if self.open {
            trig = trig.described_by(tip_key.clone());
        }

        let mut wrap = row().key(self.key).child(trig);
        if let Some(get) = self.bind {
            wrap = wrap
                .on_hover_with(move |s, _, on| {
                    get(s).0.hover_trigger(on, delay);
                })
                .on_focus_change_with(move |s, _, within| {
                    get(s).0.focus(within, delay);
                });
            if self.waiting {
                wrap = wrap.on_interval_with(TICK, move |s, a| {
                    get(s).0.tick(a.elapsed());
                });
            }
            if self.open {
                wrap = wrap.on_key_with(move |s, _, ev: &KeyEvent| {
                    if ev.key == "Escape"
                        && !ev.mods.shift
                        && !ev.mods.ctrl
                        && !ev.mods.alt
                        && !ev.mods.cmd
                    {
                        get(s).0.close();
                        return true;
                    }
                    false
                });
            }
        }

        if !self.open {
            return wrap;
        }

        let rich = self.description.is_some();
        let surface = if rich { c.raised } else { c.text_strong };
        let ink = if rich { c.text_strong } else { c.page };

        let mut bubble = overlay_origin(cx, overlay(), self.side, Cross::Center)
            .key(tip_key)
            .role(Role::Tooltip)
            .label(self.words.clone())
            .anchor(anchor_key)
            .placement(
                Placement::default()
                    .side(self.side)
                    .cross(Cross::Center)
                    .gap(5.0),
            )
            .no_focus()
            .pad_xy(
                t.spacing.s3,
                if rich {
                    t.spacing.s2
                } else {
                    t.spacing.s1 + 2.0
                },
            )
            .radius(if rich { t.radii.medium } else { t.radii.small })
            .fill(surface);

        if let Some(get) = self.bind {
            bubble = bubble
                .on_hover_with(move |s, _, on| {
                    get(s).0.hover_card(on, delay);
                })
                .on_dismiss(move |s| {
                    get(s).0.close();
                });
        }

        if rich {
            bubble = bubble.max_w(RICH_W).border(
                1.0,
                if t.scheme.is_dark() {
                    c.line_strong
                } else {
                    c.line
                },
            );
        }

        let mut head = row().align(Align::Center).gap(t.spacing.s2).child(
            text(self.words)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(ink),
        );
        if let Some(sc) = self.shortcut {
            head = head.child(if rich {
                Kbd::new(sc).variant(KbdVariant::Boxed).build(cx)
            } else {
                // The bubble is the inverse of the page: its keys are a step quieter than its
                // words, not the page's muted ink.
                Kbd::new(sc)
                    .variant(KbdVariant::Inline)
                    .build(cx)
                    .color(ink.mix(surface, 0.3))
            });
        }
        if let Some(desc) = self.description {
            // As wide as its longest line, or words that wrap leave more room after them than
            // before.
            let most = RICH_W - 2.0 * (t.spacing.s3 + 1.0);
            let (size, weight) = (t.text.xs.size, t.text.weight.regular);
            let wide = cx
                .measure_text(&desc, size, weight, Family::default(), Some(most))
                .width;
            bubble = bubble.child(
                col().gap(3.0).child(head).child(
                    text(desc)
                        .w(wide.ceil())
                        .font_size(size)
                        .color(c.text_muted),
                ),
            );
        } else {
            bubble = bubble.child(head);
        }

        wrap.child(bubble)
    }
}
