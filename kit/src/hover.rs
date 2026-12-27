//! A hover card: more about a thing, in a card that opens when the pointer rests on it (or the
//! keyboard is on it) and stays while the pointer is on the card.

use weft::{Cross, Cx, El, Key, Placement, Point, Rect, Role, Side, col, overlay};

use crate::look::{overlay_origin, overlay_surface, popover_enter, popover_exit};

/// How long the card stays after the pointer left, in seconds, so the pointer can cross the gap.
const LINGER: f32 = 0.25;

/// How often the model looks at the clock while it waits to open or close.
const TICK: f32 = 0.05;

/// Where a hover card is in its opening and closing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Closed,
    /// The pointer rests on the trigger; the card opens when `left` is over.
    Opening {
        left: f32,
    },
    Open,
    /// The pointer left; the card closes when `left` is over unless it came back.
    Closing {
        left: f32,
    },
}

/// What a hover card needs the app to keep: whether it is open, and the time it waits to open
/// or close. Keep one in the state and bind the card to it ([`HoverCard::bind`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoverModel {
    phase: Phase,
    over_trigger: bool,
    over_card: bool,
    focused: bool,
    pointer: Option<Point>,
}

/// Where a [`HoverCard`]'s card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverPlacement {
    /// Beside the trigger, on this side when there is room.
    Side(Side),
    /// Over the trigger itself, filling its box: actions over a media tile.
    Cover,
    /// Beside the pointer, following it while it moves over the trigger.
    Cursor,
}

impl Default for HoverPlacement {
    fn default() -> Self {
        HoverPlacement::Side(Side::Bottom)
    }
}

impl HoverModel {
    /// Creates a closed hover card model.
    pub fn new() -> HoverModel {
        HoverModel::default()
    }

    /// Returns `true` while the hover card is visible.
    pub fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Open | Phase::Closing { .. })
    }

    /// Whether a timer is needed: the card is about to open or to close.
    pub(crate) fn waiting(&self) -> bool {
        matches!(self.phase, Phase::Opening { .. } | Phase::Closing { .. })
    }

    fn over(&self) -> bool {
        self.over_trigger || self.over_card || self.focused
    }

    /// Moves the phase to what the pointer and the focus say; `delay` is how long the pointer
    /// rests before the card opens.
    fn settle(&mut self, delay: f32) {
        self.phase = match (self.phase, self.over()) {
            (Phase::Closed, true) if self.focused => Phase::Open,
            (Phase::Closed, true) => Phase::Opening { left: delay },
            (Phase::Opening { .. }, false) | (Phase::Closed, false) => Phase::Closed,
            (Phase::Opening { .. }, true) if self.focused => Phase::Open,
            (Phase::Opening { left }, true) => Phase::Opening { left },
            (Phase::Open, false) => Phase::Closing { left: LINGER },
            (Phase::Closing { .. }, true) | (Phase::Open, true) => Phase::Open,
            (Phase::Closing { left }, false) => Phase::Closing { left },
        };
        self.forget_closed_pointer();
    }

    /// A closed card forgets where the pointer was: the next opening (from the keyboard, after
    /// the page moved) is not pinned to an old window point.
    fn forget_closed_pointer(&mut self) {
        if self.phase == Phase::Closed {
            self.pointer = None;
        }
    }

    pub(crate) fn hover_trigger(&mut self, on: bool, delay: f32) {
        self.over_trigger = on;
        if !on && self.focused {
            // Held open by the focus: it goes back under the trigger, which may move away.
            self.pointer = None;
        }
        self.settle(delay);
    }

    pub(crate) fn hover_card(&mut self, on: bool, delay: f32) {
        self.over_card = on;
        self.settle(delay);
    }

    pub(crate) fn focus(&mut self, within: bool, delay: f32) {
        self.focused = within;
        self.settle(delay);
    }

    /// Lets `seconds` go by.
    pub(crate) fn tick(&mut self, seconds: f32) {
        self.phase = match self.phase {
            Phase::Opening { left } if left - seconds <= 0.0 => Phase::Open,
            Phase::Opening { left } => Phase::Opening {
                left: left - seconds,
            },
            Phase::Closing { left } if left - seconds <= 0.0 => Phase::Closed,
            Phase::Closing { left } => Phase::Closing {
                left: left - seconds,
            },
            other => other,
        };
        self.forget_closed_pointer();
    }

    /// Escape or a press elsewhere: closed at once.
    pub fn close(&mut self) {
        *self = HoverModel::default();
    }

    /// Where the pointer last was over the trigger, in the window: logical px from its top left.
    pub fn pointer(&self) -> Option<Point> {
        self.pointer
    }

    pub(crate) fn point(&mut self, at: Point) {
        self.pointer = Some(at);
    }

    /// Opens the card at once, as a press or a key on the trigger may.
    pub fn open(&mut self) {
        self.phase = Phase::Open;
    }
}

/// A trigger and the card it opens: the card opens after the pointer has rested on the trigger
/// for the theme's tooltip delay, or at once when the keyboard comes to it, stays while the
/// pointer is on either, and closes a moment after it leaves, or on Escape or a press elsewhere.
/// The card does not take the focus. For tools it is a group named `label`; the app's words.
pub struct HoverCard<S> {
    key: Key,
    label: String,
    trigger: El<S>,
    card: El<S>,
    model: HoverModel,
    get: Option<fn(&mut S) -> &mut HoverModel>,
    placement: HoverPlacement,
}

impl<S: 'static> HoverCard<S> {
    /// Creates a hover card pairing `trigger` with floating `card` content.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        trigger: El<S>,
        card: El<S>,
    ) -> HoverCard<S> {
        HoverCard {
            key: key.into(),
            label: label.into(),
            trigger,
            card,
            model: HoverModel::default(),
            get: None,
            placement: HoverPlacement::default(),
        }
    }

    /// Which side of the trigger the card is on when there is room (below by default).
    pub fn side(mut self, side: Side) -> Self {
        self.placement = HoverPlacement::Side(side);
        self
    }

    /// Where the card shows: beside the trigger, over it, or by the pointer.
    pub fn placement(mut self, placement: HoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// The card shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &HoverModel, get: fn(&mut S) -> &mut HoverModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Builds the hover card trigger and optional overlay element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let delay = t.motion.tooltip_delay;
        let key = self.key.as_str().to_string();
        let mut wrap = col().key(self.key.clone()).child(self.trigger);
        let Some(get) = self.get else {
            return wrap;
        };
        wrap = wrap
            .on_hover_with(move |s, _, on| get(s).hover_trigger(on, delay))
            .on_focus_change_with(move |s, _, within| get(s).focus(within, delay));
        if self.placement == HoverPlacement::Cursor {
            wrap = wrap.on_pointer_move_with(move |s, a, _| {
                if let Some(at) = a.pointer() {
                    get(s).point(at);
                }
            });
        }
        if self.model.waiting() {
            wrap = wrap.on_interval_with(TICK, move |s, a| get(s).tick(a.elapsed()));
        }
        if !self.model.is_open() {
            return wrap;
        }
        let card_key = format!("{key}:card");
        let card = match self.placement {
            HoverPlacement::Side(side) => overlay_origin(
                cx,
                overlay_surface(
                    t,
                    overlay()
                        .key(card_key)
                        .role(Role::Group)
                        .label(self.label)
                        .anchor(key.as_str())
                        .placement(Placement::default().side(side).cross(Cross::Start).gap(4.0))
                        .no_focus()
                        .pad(t.spacing.s4)
                        .on_hover_with(move |s, _, on| get(s).hover_card(on, delay))
                        .on_dismiss(move |s| get(s).close())
                        .child(self.card),
                ),
                side,
                Cross::Start,
            ),
            // Inside the trigger's box, so the pointer on it is still on the trigger.
            HoverPlacement::Cover => col()
                .key(card_key)
                .role(Role::Group)
                .label(self.label)
                .absolute()
                .left(0.0)
                .top(0.0)
                .right(0.0)
                .bottom(0.0)
                .z_index(1)
                .enter(popover_enter(t))
                .exit(popover_exit(t))
                .child(self.card),
            // An overlay at the pointer, so no clipping or later sibling cuts it. Passive: the
            // pointer goes through it to the trigger, which keeps hearing the moves, so the card
            // never catches the pointer and closes under it.
            HoverPlacement::Cursor => {
                // Opened from the keyboard, with no pointer on it yet: under the trigger.
                let card = overlay_origin(
                    cx,
                    overlay_surface(
                        t,
                        overlay()
                            .key(card_key)
                            .role(Role::Group)
                            .label(self.label)
                            .passive()
                            .anchor(key.as_str())
                            .placement(
                                Placement::default()
                                    .side(Side::Bottom)
                                    .cross(Cross::Start)
                                    .gap(4.0),
                            )
                            .pad(t.spacing.s4)
                            .child(self.card),
                    ),
                    Side::Bottom,
                    Cross::Start,
                );
                match self.model.pointer {
                    // Across by the gap from the anchor, and down by the placement's gap.
                    Some(at) => card
                        .anchor_rect(Rect::new(at.x + CURSOR_GAP, at.y, 0.0, 0.0))
                        .placement(
                            Placement::default()
                                .side(Side::Bottom)
                                .cross(Cross::Start)
                                .gap(CURSOR_GAP),
                        ),
                    None => card,
                }
            }
        };
        wrap.child(card)
    }
}

/// How far from the pointer a [`HoverPlacement::Cursor`] card is, across and down.
const CURSOR_GAP: f32 = 12.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_after_the_delay_and_not_before() {
        let mut m = HoverModel::new();
        m.hover_trigger(true, 0.5);
        m.tick(0.4);
        assert!(!m.is_open());
        m.tick(0.2);
        assert!(m.is_open());
    }

    #[test]
    fn leaving_before_it_opened_cancels_it() {
        let mut m = HoverModel::new();
        m.hover_trigger(true, 0.5);
        m.tick(0.3);
        m.hover_trigger(false, 0.5);
        m.tick(1.0);
        assert!(!m.is_open());
    }

    #[test]
    fn the_pointer_can_cross_to_the_card_and_it_stays() {
        let mut m = HoverModel::new();
        m.hover_trigger(true, 0.1);
        m.tick(0.2);
        m.hover_trigger(false, 0.1);
        m.tick(0.1);
        m.hover_card(true, 0.1);
        m.tick(5.0);
        assert!(m.is_open());
        m.hover_card(false, 0.1);
        m.tick(1.0);
        assert!(!m.is_open());
    }

    #[test]
    fn the_keyboard_opens_it_at_once_and_leaving_closes_it() {
        let mut m = HoverModel::new();
        m.focus(true, 0.5);
        assert!(m.is_open());
        m.focus(false, 0.5);
        m.tick(1.0);
        assert!(!m.is_open());
    }
}
