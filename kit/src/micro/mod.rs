//! Buttons that act out what they do: [`ActionButton`], [`GenerateButton`], [`MergeButton`],
//! [`ConnectButton`], [`IconSwapButton`], [`SortButton`], [`RefreshButton`], [`UndoButton`],
//! [`ResendButton`], [`RevealKey`], [`PromoCode`], [`CartButton`], [`QuantityStepper`],
//! [`ClapButton`], [`LikeButton`], [`FollowButton`], [`VoteButtons`], [`RecordButton`] and
//! [`CallButton`].
//!
//! Their shared parts are here: the slot whose faces cross in place (`faces`), a kit button
//! drawn round such a slot, the cover that says what a press will do while the pointer is on a
//! button, and the short bursts a press sets off ([`PulseModel`]).

use weft::motion::Transition;
use weft::{Act, Align, Color, Cursor, Cx, Edges, El, Key, col, row};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::look::{Action, eased_width, pop_spring, quick, slip_spring};

mod action;
mod commerce;
mod countdown;
mod media;
mod social;
mod swap;

pub use action::{
    ActionButton, ActionLabels, ActionState, ConnectButton, ConnectLabels, ConnectState,
    GenerateButton, GenerateLabels, MergeButton, MergeLabels, MergeState, RestModel,
};
pub use commerce::{
    CartButton, CartLabels, PromoCode, PromoLabels, PromoModel, PromoStatus, QuantityStepper,
    StepperLabels, step_quantity,
};
pub use countdown::{
    CooldownModel, ResendButton, ResendLabels, RevealKey, RevealKeyLabels, RevealKeyModel,
    UndoButton, UndoLabels,
};
pub use media::{CallButton, CallLabels, CallState, RecordButton, RecordLabels, clock_words};
pub use social::{
    ClapButton, ClapLabels, FollowButton, FollowLabels, LikeButton, Vote, VoteButtons, VoteLabels,
    short_count,
};
pub use swap::{IconSwapButton, RefreshButton, SortButton, SortLabels, SortState, SpinModel};

/// The presses of a short burst: how many landed since the last quiet moment, and how many
/// there were in all (which restarts what each press sets off). Keep one in the state beside
/// the part that asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PulseModel {
    burst: u32,
    run: u64,
}

impl PulseModel {
    /// The presses of the burst going on, 0 when it is over.
    pub fn burst(&self) -> u32 {
        self.burst
    }

    /// Ends the burst.
    pub fn settle(&mut self) {
        self.burst = 0;
    }
}

/// One more press of the burst of the model `get` finds, over `secs` after the last one.
fn pulse<S: 'static>(
    s: &mut S,
    act: &mut Act,
    name: String,
    secs: f32,
    get: fn(&mut S) -> &mut PulseModel,
) {
    let m = get(s);
    m.burst = m.burst.saturating_add(1);
    m.run = m.run.wrapping_add(1);
    act.after(name, secs, move |s: &mut S, _| get(s).settle());
}

/// How the faces of a slot cross: words roll past each other, glyphs shrink and grow.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cross {
    Words,
    Glyph,
}

/// Faces in one place, `current` shown: the slot is as wide as the widest face and `line` px
/// high, so nothing round it moves when the face changes. The one that goes rolls or shrinks
/// out of focus as the new one comes in; `delay` holds both back (a busy face that must not
/// flash for a moment of work). Tools and presses meet only the shown face.
fn faces<S>(
    key: &str,
    cx: &Cx,
    line: f32,
    current: usize,
    cross: Cross,
    delay: f32,
    faces: Vec<El<S>>,
) -> El<S> {
    let mut out = col().align(Align::Center).shrink(0.0).h(line);
    for (i, face) in faces.into_iter().enumerate() {
        let mut cell = face_cell(key, cx, line, (i, current), cross, delay, face);
        // Every face after the first is pulled up onto it.
        if i > 0 {
            cell = cell.margin_edges(Edges::top(-line));
        }
        out = out.child(cell);
    }
    out
}

/// [`faces`] in a slot as wide as the shown face alone, easing to its width: for a face that
/// stays long enough that the room of the other one would read as a mistake.
fn hugging_faces<S>(
    key: &str,
    cx: &Cx,
    line: f32,
    current: usize,
    cross: Cross,
    faces: Vec<El<S>>,
) -> El<S> {
    let mut out = col()
        .key(format!("{key}:faces"))
        .align(Align::Center)
        .shrink(0.0)
        .h(line);
    for (i, face) in faces.into_iter().enumerate() {
        let mut cell = face_cell(key, cx, line, (i, current), cross, 0.0, face);
        if i != current {
            // Out of the layout: it takes no room.
            cell = cell.absolute().left(0.0).top(0.0);
        }
        out = out.child(cell);
    }
    eased_width(out)
}

/// Face `i` of a slot that shows `current`.
fn face_cell<S>(
    key: &str,
    cx: &Cx,
    line: f32,
    (i, current): (usize, usize),
    cross: Cross,
    delay: f32,
    face: El<S>,
) -> El<S> {
    let t = cx.theme();
    let on = i == current;
    let motion = match (on, cross) {
        (false, _) => quick(t),
        (true, Cross::Words) => slip_spring(),
        (true, Cross::Glyph) => pop_spring(),
    };
    let cell = row()
        .key(format!("{key}:face:{i}"))
        .h(line)
        .shrink(0.0)
        .center()
        .ignore_pointer()
        .a11y_hidden(!on)
        .opacity(if on { 1.0 } else { 0.0 })
        .blur(if on { 0.0 } else { 2.0 })
        .animate(motion.delay(delay))
        .child(face);
    match cross {
        _ if on => cell,
        Cross::Words => cell.translate(0.0, if i < current { -5.0 } else { 5.0 }),
        Cross::Glyph => cell.scale(0.4),
    }
}

/// A kit [`Button`] drawn round `face` and named `name`. Without `press` it keeps its place
/// in the order of the keys and does not answer the pointer (work going on, a resting result).
#[allow(clippy::too_many_arguments)]
fn face_button<S: 'static>(
    cx: &Cx,
    key: impl Into<Key>,
    name: impl Into<String>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    face: El<S>,
    press: Option<Action<S>>,
) -> El<S> {
    // Built as disabled, a button gets no press, no hover and no press feedback; one that only
    // rests is then given back its full ink and its place in the order of the keys.
    let resting = press.is_none() && !disabled;
    let mut button = Button::new(key, "")
        .variant(variant)
        .size(size)
        .lead(face)
        .disabled(disabled || resting);
    if let Some(f) = press {
        button = button.on_press(move |s, a| f(s, a));
    }
    let el = button.build(cx).label(name);
    if resting {
        return el.disabled(false).opacity(1.0).cursor(Cursor::Default);
    }
    el
}

/// `fill` over the whole of a button, shown while the pointer or the keyboard is on it: what a
/// press will do (unfollow, disconnect). The renderer shows it with no view run.
fn reach_cover<S>(cx: &Cx, size: ButtonSize, fill: Color, line: Color, words: El<S>) -> El<S> {
    let t = cx.theme();
    row()
        .absolute()
        .left(-1.0)
        .top(-1.0)
        .right(-1.0)
        .bottom(-1.0)
        .center()
        .fill(fill)
        .border(1.0, line)
        .radius(size.radius(t))
        .ignore_pointer()
        .a11y_hidden(true)
        .until_reached(Transition::fade(quick(t)))
        .child(words)
}
