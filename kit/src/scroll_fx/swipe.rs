//! Things that are swiped or dragged: [`SwipeActions`], [`SwipeDeck`], [`SwipeConfirm`],
//! [`PullToRefresh`] and [`DragDismiss`]. Each also works by keyboard and tells assistive
//! tools what it can do.

use std::rc::Rc;

use weft::motion::Motion;
use weft::{
    Act, Adjust, Builtin, Color, ColorExt, Cursor, Cx, Direction, DragPhase, El, Key, KeyEvent,
    Role, Theme, Transition, col, el, icon, row, text,
};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::context_menu::MenuOption;
use crate::dropdown::Dropdown;
use crate::look::{
    Action, Handler, Travel, drawn_check, gentle, ink_on_fill, pressable, scaled, snappy,
    solid_fill, switch_in, text_scale, tone_color, tone_ink,
};
use crate::progress::Spinner;
use crate::scroll_fx::{finite, length};

fn rtl(cx: &Cx) -> bool {
    cx.direction() == Some(Direction::Rtl)
}

/// The spring a dragged thing goes back or away on.
fn settle(t: &Theme) -> Motion {
    snappy(t)
}

// ---------------------------------------------------------------------------
// SwipeActions
// ---------------------------------------------------------------------------

/// One side of a swiped row: the start of the line or its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeSide {
    /// Shown by swiping the row towards the end of the line.
    Leading,
    /// Shown by swiping the row towards the start of the line.
    Trailing,
}

/// The width one action takes in an open row, px.
const ACTION: f32 = 76.0;
/// The share of the row past which a swipe does its outer action when let go.
const COMMIT: f32 = 0.6;

/// Where a row swiped `offset` px towards the end of the line (negative: towards the start)
/// comes to rest when let go, and the side whose outer action it does. The row is `width` px
/// wide, with `leading` and `trailing` px of actions. Past most of the row the action is done;
/// past half of the actions they stay open; else the row goes back.
///
/// ```
/// use weft_kit::{SwipeSide, swipe_settle};
///
/// assert_eq!(swipe_settle(30.0, 400.0, 152.0, 76.0), (0.0, None));
/// assert_eq!(swipe_settle(100.0, 400.0, 152.0, 76.0), (152.0, None));
/// assert_eq!(swipe_settle(-300.0, 400.0, 152.0, 76.0), (0.0, Some(SwipeSide::Trailing)));
/// ```
pub fn swipe_settle(
    offset: f32,
    width: f32,
    leading: f32,
    trailing: f32,
) -> (f32, Option<SwipeSide>) {
    let (offset, width) = (finite(offset), length(width));
    let (side, actions) = if offset > 0.0 {
        (SwipeSide::Leading, length(leading))
    } else {
        (SwipeSide::Trailing, length(trailing))
    };
    if actions <= 0.0 {
        return (0.0, None);
    }
    if width > 0.0 && offset.abs() > (width * COMMIT).max(actions + 24.0) {
        (0.0, Some(side))
    } else if offset.abs() > actions * 0.5 {
        (actions.copysign(offset), None)
    } else {
        (0.0, None)
    }
}

/// Where a swiped row is. Keep one per row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SwipeModel {
    offset: f32,
    from: f32,
    width: f32,
    held: bool,
    menu: bool,
}

impl SwipeModel {
    /// The side that is open, if one is.
    pub fn open_side(&self) -> Option<SwipeSide> {
        if self.held || self.offset == 0.0 {
            None
        } else if self.offset > 0.0 {
            Some(SwipeSide::Leading)
        } else {
            Some(SwipeSide::Trailing)
        }
    }

    /// Slides the row back over its actions.
    pub fn close(&mut self) {
        self.offset = 0.0;
        self.held = false;
    }
}

/// An action of a swiped row.
pub struct SwipeAction<S> {
    label: String,
    glyph: Builtin,
    tone: Tone,
    run: Action<S>,
}

impl<S> SwipeAction<S> {
    /// An action named `label` with `glyph`, coloured by `tone`, that runs `run`.
    pub fn new(
        label: impl Into<String>,
        glyph: Builtin,
        tone: Tone,
        run: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        SwipeAction {
            label: label.into(),
            glyph,
            tone,
            run: Rc::new(run),
        }
    }
}

/// A list row with actions behind it on either side. Swiping it opens a side; swiping most of
/// the way does the outer action of that side (the first of the leading ones, the last of the
/// trailing ones). From the keyboard, Left and Right open a side of the focused row, Escape
/// closes it and Tab reaches the actions; a tool is offered each action by name, and
/// [`SwipeActions::menu`] adds a button with all of them for those who do not swipe.
pub struct SwipeActions<S> {
    key: Key,
    label: String,
    content: El<S>,
    model: SwipeModel,
    get: Rc<dyn Fn(&mut S) -> &mut SwipeModel>,
    leading: Vec<SwipeAction<S>>,
    trailing: Vec<SwipeAction<S>>,
    menu: Option<String>,
}

impl<S: 'static> SwipeActions<S> {
    /// A row named `label` showing `content`, whose place is kept in `model`, which `get`
    /// finds in the state (a closure, so a list can find the model of each row).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        content: El<S>,
        model: &SwipeModel,
        get: impl Fn(&mut S) -> &mut SwipeModel + 'static,
    ) -> Self {
        SwipeActions {
            key: key.into(),
            label: label.into(),
            content,
            model: *model,
            get: Rc::new(get),
            leading: Vec::new(),
            trailing: Vec::new(),
            menu: None,
        }
    }

    /// The actions at the start of the line, outer first.
    pub fn leading(mut self, actions: impl IntoIterator<Item = SwipeAction<S>>) -> Self {
        self.leading = actions.into_iter().collect();
        self
    }

    /// The actions at the end of the line, outer last.
    pub fn trailing(mut self, actions: impl IntoIterator<Item = SwipeAction<S>>) -> Self {
        self.trailing = actions.into_iter().collect();
        self
    }

    /// A button named `label` at the end of the row with a menu of every action.
    pub fn menu(mut self, label: impl Into<String>) -> Self {
        self.menu = Some(label.into());
        self
    }

    /// Builds the row.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let mirror = if rtl(cx) { -1.0 } else { 1.0 };
        let key = self.key.as_str().to_owned();
        let m = self.model;
        let offset = finite(m.offset);
        let lead_w = self.leading.len() as f32 * ACTION;
        let trail_w = self.trailing.len() as f32 * ACTION;
        let committing = m.held && swipe_settle(offset, m.width, lead_w, trail_w).1.is_some();
        let get = self.get;

        let strip = |actions: &[SwipeAction<S>], side: SwipeSide| {
            let shown = match side {
                SwipeSide::Leading => offset.max(0.0),
                SwipeSide::Trailing => (-offset).max(0.0),
            };
            let outer = match side {
                SwipeSide::Leading => 0,
                SwipeSide::Trailing => actions.len().saturating_sub(1),
            };
            let name = match side {
                SwipeSide::Leading => "start",
                SwipeSide::Trailing => "end",
            };
            let mut strip = row()
                .absolute()
                .top(0.0)
                .bottom(0.0)
                .w(shown)
                .clip()
                .disabled(shown == 0.0)
                .a11y_hidden(shown == 0.0);
            strip = match side {
                SwipeSide::Leading => strip.start(0.0),
                SwipeSide::Trailing => strip.end(0.0),
            };
            if !m.held {
                strip = strip.animate(settle(t));
            }
            for (i, a) in actions.iter().enumerate() {
                // Past the point of no return the outer action takes the whole strip.
                let share = match (committing, i == outer) {
                    (false, _) => 1.0,
                    (true, true) => 1.0,
                    (true, false) => 0.0001,
                };
                let fill = solid_fill(t, a.tone);
                let ink = ink_on_fill(fill);
                let run = a.run.clone();
                let done = get.clone();
                let bkey = format!("{key}:{name}:{i}");
                // The strip cuts a ring drawn outside the button, so it has one inside.
                let ringed = cx.focus_visible() && cx.is_focused(&bkey);
                let mut button = pressable(t, col(), false)
                    .hover_fill(fill.mix(ink, 0.12))
                    .pressed_fill(fill.mix(ink, 0.22));
                // Under the finger the buttons are where the finger is; only the outer one
                // taking the strip, and the way home, are eased.
                if !m.held || committing {
                    button = button.animate(snappy(t));
                }
                strip = strip.child(
                    button
                        .key(bkey)
                        .role(Role::Button)
                        .label(a.label.clone())
                        .w(0.0)
                        .grow(share)
                        .h_full()
                        .center()
                        .gap(t.spacing.s1)
                        .fill(fill)
                        .clip()
                        .on_press_with(move |s, act| {
                            done(s).close();
                            run(s, act);
                        })
                        .child(icon(a.glyph).size(18.0).color(ink).into())
                        .child(
                            text(a.label.clone())
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.medium)
                                .color(ink)
                                .max_lines(1),
                        )
                        .children(ringed.then(|| {
                            el().absolute()
                                .left(2.0)
                                .top(2.0)
                                .right(2.0)
                                .bottom(2.0)
                                .border(2.0, ink)
                                .a11y_hidden(true)
                        })),
                );
            }
            strip
        };

        let drag_get = get.clone();
        let outer = (
            self.leading.first().map(|a| a.run.clone()),
            self.trailing.last().map(|a| a.run.clone()),
        );
        let has = (lead_w > 0.0, trail_w > 0.0);
        let mut face = row()
            .key(format!("{key}:face"))
            .w_full()
            .fill(t.colors.raised)
            .translate(offset * mirror, 0.0)
            .cursor(if m.held {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            })
            .on_drag_with(move |s, act, e| {
                let mirror = if e.rtl { -1.0 } else { 1.0 };
                let model = drag_get(s);
                match e.phase {
                    DragPhase::Start => {
                        model.from = model.offset;
                        model.width = e.size.w;
                        act.view_unchanged();
                    }
                    DragPhase::Move => {
                        let dx = finite(e.dx) * mirror;
                        if !model.held && dx.abs() < 4.0 {
                            act.view_unchanged();
                            return;
                        }
                        model.held = true;
                        let lo = if has.1 { -model.width } else { 0.0 };
                        let hi = if has.0 { model.width } else { 0.0 };
                        model.offset = (model.from + dx).clamp(lo, hi.max(lo));
                    }
                    DragPhase::End => {
                        if !model.held {
                            // A press on the face of an open row closes it.
                            model.offset = 0.0;
                            return;
                        }
                        let (rest, done) = swipe_settle(model.offset, model.width, lead_w, trail_w);
                        model.held = false;
                        model.offset = rest;
                        let run = match done {
                            Some(SwipeSide::Leading) => outer.0.clone(),
                            Some(SwipeSide::Trailing) => outer.1.clone(),
                            None => None,
                        };
                        if let Some(run) = run {
                            run(s, act);
                        }
                    }
                }
            })
            .child(el().grow(1.0).min_w(0.0).child(self.content));
        if !m.held {
            face = face.animate(settle(t));
        }
        if let Some(name) = self.menu {
            let items = self
                .leading
                .iter()
                .chain(&self.trailing)
                .map(|a| {
                    let run = a.run.clone();
                    let done = get.clone();
                    MenuOption::new(a.label.clone())
                        .icon(a.glyph)
                        .danger(a.tone == Tone::Danger)
                        .on_press(move |s, act| {
                            done(s).close();
                            run(s, act);
                        })
                })
                .collect();
            let open = get.clone();
            face = face.child(
                row().pad_end(t.spacing.s2).center().child(
                    Dropdown::icon(format!("{key}:menu"), name, Builtin::Dots)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .items(items)
                        .open(m.menu)
                        .on_open(move |s, on| open(s).menu = on)
                        .placement(weft::Side::Bottom, weft::Cross::End)
                        .build(cx),
                ),
            );
        }

        let keys = get.clone();
        let mirrored = rtl(cx);
        let mut root = el()
            .key(self.key)
            .w_full()
            .radius(t.radii.small)
            .clip()
            .role(Role::ListItem)
            .label(self.label)
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .on_key(move |s, e: &KeyEvent| {
                if e.mods.cmd || e.mods.ctrl || e.mods.alt {
                    return false;
                }
                // Towards the end of the line shows what is at its start.
                let towards_end = match e.key.as_str() {
                    "ArrowRight" => !mirrored,
                    "ArrowLeft" => mirrored,
                    "Escape" if keys(s).offset != 0.0 => {
                        keys(s).close();
                        return true;
                    }
                    _ => return false,
                };
                let model = keys(s);
                let next = if towards_end {
                    if model.offset < 0.0 { 0.0 } else { lead_w }
                } else if model.offset > 0.0 {
                    0.0
                } else {
                    -trail_w
                };
                model.offset = next;
                true
            })
            .child(strip(&self.leading, SwipeSide::Leading))
            .child(strip(&self.trailing, SwipeSide::Trailing))
            .child(face);
        for a in self.leading.iter().chain(&self.trailing) {
            let run = a.run.clone();
            let done = get.clone();
            root = root.a11y_action_with(a.label.clone(), move |s, act| {
                done(s).close();
                run(s, act);
            });
        }
        root
    }
}

// ---------------------------------------------------------------------------
// SwipeDeck
// ---------------------------------------------------------------------------

/// Where a card of a [`SwipeDeck`] is thrown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeWay {
    /// To the left: the pass of the two.
    Left,
    /// To the right: the keep of the two.
    Right,
    /// Upwards, where the deck allows it.
    Up,
}

/// How far a card must be dragged to be thrown, px.
const THROW: f32 = 90.0;

/// Which way a card let go at `(dx, dy)` from its place is thrown.
fn thrown(dx: f32, dy: f32, up: bool) -> Option<SwipeWay> {
    if up && -dy > THROW && -dy > dx.abs() {
        Some(SwipeWay::Up)
    } else if dx > THROW {
        Some(SwipeWay::Right)
    } else if dx < -THROW {
        Some(SwipeWay::Left)
    } else {
        None
    }
}

/// The cards of a [`SwipeDeck`] that are gone, and the one in hand.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SwipeDeckModel {
    gone: Vec<SwipeWay>,
    dx: f32,
    dy: f32,
    held: bool,
}

impl SwipeDeckModel {
    /// Which way each card that is gone was thrown, the first card first.
    pub fn thrown(&self) -> &[SwipeWay] {
        &self.gone
    }

    /// Brings the last thrown card back, and says which way it had gone.
    pub fn undo(&mut self) -> Option<SwipeWay> {
        self.put_back();
        self.gone.pop()
    }

    /// Brings every card back.
    pub fn reset(&mut self) {
        self.gone.clear();
        self.put_back();
    }

    fn put_back(&mut self) {
        (self.dx, self.dy, self.held) = (0.0, 0.0, false);
    }
}

/// The words of a [`SwipeDeck`].
#[derive(Clone, Debug)]
pub struct SwipeDeckLabels {
    /// Throwing left ("Pass").
    pub left: String,
    /// Throwing right ("Keep").
    pub right: String,
    /// Throwing up ("Save for later"), for a deck that allows it.
    pub up: String,
    /// Bringing the last card back ("Undo").
    pub undo: String,
    /// What shows when no card is left ("No more cards").
    pub empty: String,
}

type Card<S> = Box<dyn Fn(&Cx, usize) -> El<S>>;
type Thrown<S> = Handler<S, (usize, SwipeWay)>;

/// A pile of cards, one on top: it is thrown left, right or (with [`SwipeDeck::up`]) up, by
/// dragging it, with the buttons under the pile or with the arrow keys; Backspace brings the
/// last one back.
pub struct SwipeDeck<S> {
    key: Key,
    label: String,
    count: usize,
    card: Card<S>,
    labels: SwipeDeckLabels,
    model: SwipeDeckModel,
    get: fn(&mut S) -> &mut SwipeDeckModel,
    up: bool,
    width: f32,
    height: f32,
    on_swipe: Option<Thrown<S>>,
}

impl<S: 'static> SwipeDeck<S> {
    /// A deck named `label` of `count` cards made by `card`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        count: usize,
        card: impl Fn(&Cx, usize) -> El<S> + 'static,
        labels: SwipeDeckLabels,
        model: &SwipeDeckModel,
        get: fn(&mut S) -> &mut SwipeDeckModel,
    ) -> Self {
        SwipeDeck {
            key: key.into(),
            label: label.into(),
            count,
            card: Box::new(card),
            labels,
            model: model.clone(),
            get,
            up: false,
            width: 260.0,
            height: 300.0,
            on_swipe: None,
        }
    }

    /// Allows throwing a card up as well.
    pub fn up(mut self, on: bool) -> Self {
        self.up = on;
        self
    }

    /// The size of a card, px (260 by 300).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = length(width);
        self.height = length(height);
        self
    }

    /// Runs with the card's index and the way it went each time one is thrown.
    pub fn on_swipe(mut self, f: impl Fn(&mut S, &mut Act, (usize, SwipeWay)) + 'static) -> Self {
        self.on_swipe = Some(Rc::new(f));
        self
    }

    /// Builds the deck.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        // Scaled with the text, but never wider than the room there is.
        let room_key = format!("{key}:room");
        let wide = scaled(t, self.width);
        let w = cx
            .horizontal_viewport(&room_key)
            .map_or(wide, |(_, room)| wide.min(room));
        let h = scaled(t, self.height) * (w / wide.max(1.0));
        let m = &self.model;
        let top = m.gone.len().min(self.count);
        let get = self.get;
        let count = self.count;
        let up = self.up;
        let on_swipe = self.on_swipe;
        let throw: Handler<S, SwipeWay> = Rc::new(move |s, act, way| {
            let model = get(s);
            let index = model.gone.len();
            model.put_back();
            if index >= count {
                return;
            }
            model.gone.push(way);
            if let Some(f) = &on_swipe {
                f(s, act, (index, way));
            }
        });

        // How far towards being thrown the card in hand is: the pile under it comes up.
        let pull = if m.held {
            (m.dx.abs().max(if up { -m.dy } else { 0.0 }) / THROW).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut pile = el().w(w).h(h + 20.0).shrink(0.0);
        if top == self.count {
            pile = pile.child(
                row()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(w)
                    .h(h)
                    .center()
                    .pad(t.spacing.s4)
                    .radius(t.radii.large)
                    .border(1.0, c.line)
                    .child(
                        text(self.labels.empty.clone())
                            .font_size(t.text.sm.size)
                            .color(c.text_muted),
                    ),
            );
        }
        // Back to front: two under the top one, the top one, and the last thrown (out of
        // sight, so that undoing it brings it flying back).
        let first = top.saturating_sub(1);
        let last = (top + 3).min(self.count);
        for i in (first..last).rev() {
            let gone = i < top;
            let depth = i.saturating_sub(top) as f32;
            let mut card = col()
                .key(format!("{key}:card:{i}"))
                .absolute()
                .left(0.0)
                .top(0.0)
                .w(w)
                .h(h)
                .fill(c.raised)
                .border(1.0, c.line)
                .radius(t.radii.large)
                .clip()
                .child((self.card)(cx, i))
                .animate(settle(t));
            if gone {
                let way = m.gone[i];
                let (x, y, turn) = match way {
                    SwipeWay::Left => (-w * 1.4, 20.0, -16.0),
                    SwipeWay::Right => (w * 1.4, 20.0, 16.0),
                    SwipeWay::Up => (0.0, -h * 1.2, 0.0),
                };
                card = card
                    .translate(x, y)
                    .rotate(turn)
                    .opacity(0.0)
                    .ignore_pointer()
                    .disabled(true)
                    .a11y_hidden(true);
            } else if i == top {
                let (dx, dy) = if m.held { (m.dx, m.dy) } else { (0.0, 0.0) };
                let throw = throw.clone();
                card = card
                    .translate(dx, dy)
                    .rotate(dx / 20.0)
                    .cursor(if m.held {
                        Cursor::Grabbing
                    } else {
                        Cursor::Grab
                    })
                    .on_drag_with(move |s, act, e| {
                        let model = get(s);
                        match e.phase {
                            DragPhase::Start => act.view_unchanged(),
                            DragPhase::Move => {
                                model.held = true;
                                model.dx = finite(e.dx);
                                model.dy = if up { finite(e.dy) } else { finite(e.dy) * 0.3 };
                            }
                            DragPhase::End => match thrown(model.dx, model.dy, up) {
                                Some(way) => throw(s, act, way),
                                None => model.put_back(),
                            },
                        }
                    });
                if m.held {
                    card = card.animate(Motion::linear(0.0));
                    if let Some(way) = thrown(dx, dy, up).or({
                        if dx > 30.0 {
                            Some(SwipeWay::Right)
                        } else if dx < -30.0 {
                            Some(SwipeWay::Left)
                        } else {
                            None
                        }
                    }) {
                        let (word, tone) = match way {
                            SwipeWay::Left => (&self.labels.left, Tone::Danger),
                            SwipeWay::Right => (&self.labels.right, Tone::Success),
                            SwipeWay::Up => (&self.labels.up, Tone::Accent),
                        };
                        let chip = row()
                            .pad_xy(t.spacing.s3, t.spacing.s1)
                            .radius(t.radii.pill)
                            .fill(c.overlay)
                            .border(2.0, tone_color(t, tone))
                            .opacity((dx.abs().max(-dy) / THROW).clamp(0.0, 1.0))
                            .child(
                                text(word.clone())
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.bold)
                                    .color(tone_ink(t, tone)),
                            );
                        card = card.child(
                            row()
                                .absolute()
                                .left(0.0)
                                .right(0.0)
                                .top(t.spacing.s3)
                                .center()
                                .child(chip),
                        );
                    }
                }
            } else {
                let d = (depth - pull).max(0.0);
                card = card
                    .translate(0.0, d * 10.0 + d * h * 0.02)
                    .scale(1.0 - d * 0.04)
                    .disabled(true)
                    .a11y_hidden(true);
            }
            pile = pile.child(card);
        }

        let button = |suffix: &str, label: &str, glyph: Builtin, way: SwipeWay| {
            let throw = throw.clone();
            IconButton::new(format!("{key}:{suffix}"), label.to_owned(), glyph)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Large)
                .disabled(top == count)
                .on_press(move |s, a| throw(s, a, way))
                .build(cx)
        };
        let mut buttons = row().gap(t.spacing.s3).center().child(button(
            "left",
            &self.labels.left,
            Builtin::Close,
            SwipeWay::Left,
        ));
        if up {
            buttons = buttons.child(button(
                "up",
                &self.labels.up,
                Builtin::ArrowUp,
                SwipeWay::Up,
            ));
        }
        buttons = buttons
            .child(button(
                "right",
                &self.labels.right,
                Builtin::Check,
                SwipeWay::Right,
            ))
            .child(
                IconButton::new(
                    format!("{key}:undo"),
                    self.labels.undo.clone(),
                    Builtin::RotateCcw,
                )
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Large)
                .disabled(top == 0)
                .on_press(move |s: &mut S, _| {
                    get(s).undo();
                })
                .build(cx),
            );
        let keys = throw.clone();
        col()
            .key(self.key)
            .w_full()
            .align(weft::Align::Center)
            .gap(t.spacing.s3)
            .radius(t.radii.large)
            .role(Role::Group)
            .label(self.label)
            .value_text(format!("{}/{}", top, self.count))
            .focusable()
            .focus_ring(c.focus_ring)
            .on_key_with(move |s, act, e: &KeyEvent| {
                if e.mods.cmd || e.mods.ctrl || e.mods.alt {
                    return false;
                }
                match e.key.as_str() {
                    "ArrowLeft" => keys(s, act, SwipeWay::Left),
                    "ArrowRight" => keys(s, act, SwipeWay::Right),
                    "ArrowUp" if up => keys(s, act, SwipeWay::Up),
                    "Backspace" => {
                        get(s).undo();
                    }
                    _ => return false,
                }
                true
            })
            .child(room_probe(room_key))
            .child(pile)
            .child(buttons)
    }
}

/// An empty strip as wide as what holds it, to be measured by `key`.
fn room_probe<S>(key: String) -> El<S> {
    el().key(key).w_full().h(0.0).scroll_x().hide_bar_x()
}

// ---------------------------------------------------------------------------
// SwipeConfirm
// ---------------------------------------------------------------------------

/// Where the thumb of a [`SwipeConfirm`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SwipeConfirmModel {
    share: f32,
    from: f32,
    held: bool,
}

impl SwipeConfirmModel {
    /// How far across the thumb is, 0 to 1.
    pub fn share(&self) -> f32 {
        self.share
    }

    /// Puts the thumb back at the start.
    pub fn reset(&mut self) {
        *self = SwipeConfirmModel::default();
    }
}

/// A track with a thumb that is slid to its end to confirm. The solid colour grows behind the
/// thumb and turns the words to its own ink as it passes over them; at the end the whole track
/// takes the colour of success and a check draws itself in the thumb. Let go short of the end it
/// springs back. From the keyboard the arrows move the thumb a quarter at a time, End takes it
/// all the way and Home back; a tool sees a slider it can set.
pub struct SwipeConfirm<S> {
    key: Key,
    label: String,
    done_label: String,
    model: SwipeConfirmModel,
    get: fn(&mut S) -> &mut SwipeConfirmModel,
    confirmed: bool,
    tone: Tone,
    width: f32,
    on_confirm: Option<Action<S>>,
}

impl<S: 'static> SwipeConfirm<S> {
    /// A track that says `label` ("Slide to pay"), and `done_label` once confirmed.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        done_label: impl Into<String>,
        model: &SwipeConfirmModel,
        get: fn(&mut S) -> &mut SwipeConfirmModel,
    ) -> Self {
        SwipeConfirm {
            key: key.into(),
            label: label.into(),
            done_label: done_label.into(),
            model: *model,
            get,
            confirmed: false,
            tone: Tone::Accent,
            width: 300.0,
            on_confirm: None,
        }
    }

    /// Whether the action has been confirmed: the thumb stays at the end.
    pub fn confirmed(mut self, on: bool) -> Self {
        self.confirmed = on;
        self
    }

    /// The colour of the thumb and the trail behind it.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// The width of the track, px (300).
    pub fn width(mut self, px: f32) -> Self {
        self.width = length(px);
        self
    }

    /// Runs when the thumb reaches the end. Set `confirmed` there.
    pub fn on_confirm(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    /// Builds the track.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let h = 48.0 * text_scale(t).min(1.5);
        let pad = 4.0;
        let thumb = h - 2.0 * pad;
        // Children sit inside the track's 1 px line, which is part of the pad.
        let inside = pad - 1.0;
        let room_key = format!("{}:room", self.key.as_str());
        let wide = scaled(t, self.width);
        let w = cx
            .horizontal_viewport(&room_key)
            .map_or(wide, |(_, room)| wide.min(room))
            .max(thumb * 3.0);
        let travel = w - 2.0 * pad - thumb;
        let done = self.confirmed;
        let share = if done {
            1.0
        } else {
            finite(self.model.share).clamp(0.0, 1.0)
        };
        let mirror = if rtl(cx) { -1.0 } else { 1.0 };
        let get = self.get;
        let on_confirm = self.on_confirm;
        // Moves the thumb to `to`; at the end it confirms.
        let go: Handler<S, f32> = Rc::new(move |s, act, to| {
            let model = get(s);
            let to = finite(to).clamp(0.0, 1.0);
            model.held = false;
            if to >= 0.95 {
                model.share = 1.0;
                if let Some(f) = &on_confirm {
                    f(s, act);
                }
            } else {
                model.share = to;
            }
        });
        let fill = solid_fill(t, if done { Tone::Success } else { self.tone });
        let motion = (!self.model.held).then(|| settle(t));
        let at = share * travel;
        let on_fill = ink_on_fill(fill);
        let words = if done {
            self.done_label.clone()
        } else {
            self.label.clone()
        };
        // The words sit in the middle of the track, with the thumb's room at both ends. They are
        // drawn twice, on the track and on the trail, which shows its own copy as far as it goes.
        let line = |ink: Color, copy: &str| {
            row()
                .absolute()
                .start(0.0)
                .top(0.0)
                .w(w - 2.0)
                .h(h - 2.0)
                .center()
                .pad_xy(thumb + 2.0 * pad, 0.0)
                .a11y_hidden(true)
                .child(switch_in(
                    format!("{}:{copy}:{done}", self.key.as_str()),
                    Travel::Swap,
                    t,
                    text(words.clone())
                        .max_lines(2)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(ink),
                ))
        };
        // The trail is the thumb's room all round, so the thumb is as far from its edge as from
        // the track's at every point of the way.
        let mut trail = el()
            .key(format!("{}:trail", self.key.as_str()))
            .absolute()
            .start(0.0)
            .top(0.0)
            .h(h - 2.0)
            .w(at + thumb + 2.0 * inside)
            .radius(t.radii.pill)
            .clip()
            .fill(fill)
            .child(line(on_fill, "over"));
        // Which way it goes: three chevrons at the far end, stronger towards it.
        let hint = row()
            .absolute()
            .end(inside)
            .top(0.0)
            .w(thumb)
            .h(h - 2.0)
            .center()
            .a11y_hidden(true)
            .children([0.3, 0.6, 1.0].map(|strength| {
                row().w(7.0).center().child(
                    icon(Builtin::ChevronRight)
                        .size(14.0)
                        .color(c.text_muted.with_alpha(c.text_muted.a * strength))
                        .el()
                        .shrink(0.0),
                )
            }));
        let mut knob = row()
            .key(format!("{}:thumb", self.key.as_str()))
            .absolute()
            .start(inside)
            .top(inside)
            .size(thumb, thumb)
            .center()
            .radius(t.radii.pill)
            .fill(on_fill)
            .translate(at * mirror, 0.0)
            .child(if done {
                drawn_check(t, format!("{}:check", self.key.as_str()), 20.0, fill)
            } else {
                icon(Builtin::ArrowRight)
                    .size(18.0)
                    .color(fill)
                    .el()
                    .key(format!("{}:arrow", self.key.as_str()))
            });
        if let Some(motion) = motion {
            trail = trail.animate(motion);
            knob = knob.animate(motion);
        }
        let drag = go.clone();
        let keys = go.clone();
        let adjust = go.clone();
        let mirrored = mirror < 0.0;
        let under = line(c.text_body, "under");
        let mut track = el()
            .key(self.key)
            .w(w)
            .h(h)
            .shrink(0.0)
            .radius(t.radii.pill)
            .fill(c.sunken)
            .border(1.0, c.line_strong)
            .role(Role::Slider)
            .label(self.label)
            .value_text(if done {
                self.done_label
            } else {
                cx.percent(f64::from(share), 0)
            })
            .range(f64::from(share) * 100.0, 0.0, 100.0, 25.0)
            .child(under)
            .child(hint)
            .child(trail)
            .child(knob);
        track =
            pressable(t, track, false).cursor(if done { Cursor::Default } else { Cursor::Grab });
        // Takes the track's width, or what there is of it.
        let fitted = |track: El<S>| {
            col()
                .w_full()
                .max_w(wide)
                .min_w(0.0)
                .child(room_probe(room_key))
                .child(track)
        };
        if done {
            return fitted(track);
        }
        let track = track
            .on_drag_with(move |s, act, e| {
                let model = get(s);
                let mirror = if e.rtl { -1.0 } else { 1.0 };
                match e.phase {
                    DragPhase::Start => {
                        // Only the thumb can be taken: a press further along does nothing,
                        // so nothing is confirmed by a stray swipe across the end.
                        let x = if e.rtl { e.size.w - e.at.x } else { e.at.x };
                        model.held = x <= pad + model.share * travel + thumb + 8.0;
                        model.from = model.share;
                    }
                    DragPhase::Move if model.held => {
                        model.share = (model.from + finite(e.dx) * mirror / travel).clamp(0.0, 1.0);
                    }
                    DragPhase::End if model.held => {
                        let to = model.share;
                        drag(s, act, if to >= 0.9 { 1.0 } else { 0.0 });
                    }
                    _ => act.view_unchanged(),
                }
            })
            .on_key_with(move |s, act, e: &KeyEvent| {
                let now = get(s).share;
                let (on, back) = if mirrored {
                    ("ArrowLeft", "ArrowRight")
                } else {
                    ("ArrowRight", "ArrowLeft")
                };
                let to = match e.key.as_str() {
                    k if k == on || k == "ArrowUp" => now + 0.25,
                    k if k == back || k == "ArrowDown" => now - 0.25,
                    "Home" | "Escape" => 0.0,
                    "End" => 1.0,
                    _ => return false,
                };
                keys(s, act, to);
                true
            })
            .on_adjust_with(move |s, act, how| {
                let now = get(s).share;
                let to = match how {
                    Adjust::Increment => now + 0.25,
                    Adjust::Decrement => now - 0.25,
                    Adjust::Set(v) => v as f32 / 100.0,
                };
                adjust(s, act, to);
            });
        fitted(track)
    }
}

// ---------------------------------------------------------------------------
// PullToRefresh
// ---------------------------------------------------------------------------

/// How far a pull must go to refresh, px, and the farthest it goes.
const PULL: f32 = 56.0;
const PULL_MOST: f32 = 96.0;

/// The words of a [`PullToRefresh`].
#[derive(Clone, Debug)]
pub struct PullLabels {
    /// The action, as a tool is offered it ("Refresh").
    pub refresh: String,
    /// What is told while it runs ("Refreshing").
    pub busy: String,
}

/// The pull of a [`PullToRefresh`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PullModel {
    pull: f32,
    held: bool,
}

impl PullModel {
    /// How far the content is pulled down now, px.
    pub fn pulled(&self) -> f32 {
        self.pull
    }
}

/// A scrolling list that is pulled down at its top to load again. F5 does the same from the
/// keyboard while the list has the focus, and a tool is offered it by name.
pub struct PullToRefresh<S> {
    key: Key,
    label: String,
    labels: PullLabels,
    height: f32,
    content: El<S>,
    model: PullModel,
    get: fn(&mut S) -> &mut PullModel,
    refreshing: bool,
    on_refresh: Option<Action<S>>,
}

impl<S: 'static> PullToRefresh<S> {
    /// A list named `label`, `height` px high, showing `content`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        labels: PullLabels,
        height: f32,
        content: El<S>,
        model: &PullModel,
        get: fn(&mut S) -> &mut PullModel,
    ) -> Self {
        PullToRefresh {
            key: key.into(),
            label: label.into(),
            labels,
            height: length(height),
            content,
            model: *model,
            get,
            refreshing: false,
            on_refresh: None,
        }
    }

    /// Whether it is loading: a spinner stays above the list until it is not.
    pub fn refreshing(mut self, on: bool) -> Self {
        self.refreshing = on;
        self
    }

    /// Runs when a pull is let go past the mark, or F5 is pressed. Set `refreshing` there.
    pub fn on_refresh(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_refresh = Some(Rc::new(f));
        self
    }

    /// Builds the list.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let list_key = format!("{key}:list");
        let get = self.get;
        let busy = self.refreshing;
        let pull = if busy {
            44.0
        } else {
            finite(self.model.pull).clamp(0.0, PULL_MOST)
        };
        let at_top = cx.scroll(&list_key).is_none_or(|s| s.offset.y < 0.5);
        let armed = pull >= PULL;
        let mark: El<S> = if busy {
            el().child(
                Spinner::new(format!("{key}:spin"), self.labels.busy.clone())
                    .size(20.0)
                    .build(cx),
            )
        } else {
            let mut arrow = el()
                .a11y_hidden(true)
                .rotate(if armed { 180.0 } else { 0.0 })
                .opacity((pull / PULL).clamp(0.0, 1.0))
                .child(
                    icon(Builtin::ArrowDown)
                        .size(18.0)
                        .color(if armed { c.accent } else { c.text_muted })
                        .into(),
                );
            // It follows the finger as it is; the flip at the mark, and the way home, ease.
            if armed || !self.model.held {
                arrow = arrow.animate(snappy(t));
            }
            arrow
        };
        let mut head = row()
            .w_full()
            .h(pull)
            .shrink(0.0)
            .center()
            .clip()
            .child(mark);
        if !self.model.held {
            head = head.animate(gentle(t));
        }
        let refresh = self.on_refresh;
        let ran = refresh.clone();
        let tooled = refresh.clone();
        let list = col()
            .key(list_key)
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .scroll_y()
            .child(
                el().w_full()
                    .shrink(0.0)
                    .on_drag_with(move |s, act, e| {
                        let model = get(s);
                        match e.phase {
                            DragPhase::Move if at_top && !busy && (model.held || e.dy > 4.0) => {
                                model.held = true;
                                // Half as far as the pointer: the list resists.
                                model.pull = (finite(e.dy) * 0.5).clamp(0.0, PULL_MOST);
                            }
                            DragPhase::End if model.held => {
                                let go = model.pull >= PULL;
                                *model = PullModel::default();
                                if go && let Some(f) = &refresh {
                                    f(s, act);
                                }
                            }
                            _ => act.view_unchanged(),
                        }
                    })
                    .child(self.content),
            );
        col()
            .key(self.key)
            .h(self.height)
            .w_full()
            .radius(t.radii.large)
            .clip()
            .role(Role::Group)
            .label(self.label)
            .busy(busy)
            .focusable()
            .focus_ring(c.focus_ring)
            .on_key_with(move |s, act, e: &KeyEvent| {
                if e.key != "F5" || busy {
                    return false;
                }
                if let Some(f) = &ran {
                    f(s, act);
                }
                true
            })
            .a11y_action_with(self.labels.refresh, move |s, act| {
                if !busy && let Some(f) = &tooled {
                    f(s, act);
                }
            })
            .child(head)
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// DragDismiss
// ---------------------------------------------------------------------------

/// Which way a [`DragDismiss`] is dragged off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DismissWay {
    /// Down, as a sheet at the bottom is: it shows a grip.
    #[default]
    Down,
    /// To either side, as a notice is.
    Sideways,
}

/// How far a [`DragDismiss`] must be dragged to go, px.
const AWAY: f32 = 80.0;

/// Where a [`DragDismiss`] is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragDismissModel {
    at: f32,
    held: bool,
}

/// A card or a sheet that is dragged off the way it came. Let go near its place it springs
/// back. Escape and Delete dismiss it while it has the focus, and a tool is offered the same
/// by name. The app stops showing it in `on_dismiss`; it leaves the way it was dragged.
pub struct DragDismiss<S> {
    key: Key,
    label: String,
    dismiss_label: String,
    content: El<S>,
    model: DragDismissModel,
    get: fn(&mut S) -> &mut DragDismissModel,
    way: DismissWay,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> DragDismiss<S> {
    /// `content`, named `label`, that can be dragged away; `dismiss_label` names that action.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        dismiss_label: impl Into<String>,
        content: El<S>,
        model: &DragDismissModel,
        get: fn(&mut S) -> &mut DragDismissModel,
    ) -> Self {
        DragDismiss {
            key: key.into(),
            label: label.into(),
            dismiss_label: dismiss_label.into(),
            content,
            model: *model,
            get,
            way: DismissWay::default(),
            on_dismiss: None,
        }
    }

    /// Which way it is dragged off (down by default).
    pub fn way(mut self, way: DismissWay) -> Self {
        self.way = way;
        self
    }

    /// Runs when it has been dragged off.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let get = self.get;
        let way = self.way;
        let at = finite(self.model.at);
        let (x, y) = match way {
            DismissWay::Down => (0.0, at.max(0.0)),
            DismissWay::Sideways => (at, 0.0),
        };
        let gone: Action<S> = {
            let f = self.on_dismiss;
            Rc::new(move |s, a| {
                get(s).held = false;
                if let Some(f) = &f {
                    f(s, a);
                }
                // The model is ready for the next time it is shown; what leaves keeps the
                // side it was dragged to.
                get(s).at = 0.0;
            })
        };
        let out = match way {
            DismissWay::Down => Transition::fade(crate::look::quick(t)).offset(0.0, 120.0),
            DismissWay::Sideways => Transition::fade(crate::look::quick(t))
                .offset(if at < 0.0 { -240.0 } else { 240.0 }, 0.0),
        };
        let dragged = gone.clone();
        let keyed = gone.clone();
        let tooled = gone;
        let mut card = col().w_full();
        if way == DismissWay::Down {
            card = card.child(
                row()
                    .w_full()
                    .pad_xy(0.0, t.spacing.s2)
                    .center()
                    .a11y_hidden(true)
                    .child(
                        el().size(36.0, 4.0)
                            .radius(t.radii.pill)
                            .fill(c.line_strong),
                    ),
            );
        }
        let mut root = card
            .child(self.content)
            .key(self.key)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .translate(x, y)
            .opacity((1.0 - at.abs() / 320.0).clamp(0.3, 1.0))
            .exit(out)
            .role(Role::Group)
            .label(self.label)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(if self.model.held {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            })
            .on_drag_with(move |s, act, e| {
                let model = get(s);
                match e.phase {
                    DragPhase::Start => act.view_unchanged(),
                    DragPhase::Move => {
                        let d = match way {
                            DismissWay::Down => finite(e.dy),
                            DismissWay::Sideways => finite(e.dx),
                        };
                        if !model.held && d.abs() < 4.0 {
                            act.view_unchanged();
                            return;
                        }
                        model.held = true;
                        model.at = if way == DismissWay::Down && d < 0.0 {
                            d * 0.1
                        } else {
                            d
                        };
                    }
                    DragPhase::End => {
                        let far = match way {
                            DismissWay::Down => model.at > AWAY,
                            DismissWay::Sideways => model.at.abs() > AWAY,
                        };
                        if far {
                            dragged(s, act);
                        } else {
                            *model = DragDismissModel::default();
                        }
                    }
                }
            })
            .on_key_with(move |s, act, e: &KeyEvent| {
                if !matches!(e.key.as_str(), "Escape" | "Delete" | "Backspace") {
                    return false;
                }
                keyed(s, act);
                true
            })
            .a11y_action_with(self.dismiss_label, move |s, act| tooled(s, act));
        if !self.model.held {
            root = root.animate(settle(t));
        }
        root
    }
}
