//! Toasts: short notices that stack in a corner, last a while, wait while they are looked at,
//! and go.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, ColorExt, Cx, El, Justify, Key, KeyEvent, Live, Role, col, el, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::look::{Action, gentle, notice_enter, notice_exit, tone_ink};
use crate::surface::{tone_glyph, tone_mark};

/// How often a stack with a toast to time looks at the clock, in seconds.
const TICK: f32 = 0.1;

/// How long a notice stays when it is not told otherwise, in seconds.
const STAY: f32 = 5.0;

/// How wide a notice is.
const TOAST_W: f32 = 360.0;

/// Where the stack is in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastPlace {
    /// Top-left corner of the window.
    TopLeft,
    /// Top-center edge of the window.
    TopCenter,
    /// Top-right corner of the window.
    TopRight,
    /// Bottom-left corner of the window.
    BottomLeft,
    /// Bottom-center edge of the window.
    BottomCenter,
    /// Bottom-right corner of the window.
    #[default]
    BottomRight,
}

impl ToastPlace {
    fn top(self) -> bool {
        matches!(
            self,
            ToastPlace::TopLeft | ToastPlace::TopCenter | ToastPlace::TopRight
        )
    }
}

/// A notice: its words, how serious it is (the tone: info, success, warning, danger), its icon,
/// how long it stays, and an action it offers. The words are the app's.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    tone: Tone,
    title: Option<String>,
    message: String,
    action: Option<String>,
    stay: Option<f32>,
    glyph: Option<Builtin>,
    show_icon: bool,
}

impl Toast {
    /// Creates a toast notice with semantic `tone` and body `message`.
    pub fn new(tone: Tone, message: impl Into<String>) -> Toast {
        Toast {
            tone,
            title: None,
            message: message.into(),
            action: None,
            stay: Some(STAY),
            glyph: None,
            show_icon: true,
        }
    }

    /// Sets an optional bold title line above the message.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Draws this icon in place of the tone's own.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Whether the icon shows (`true` unless told otherwise).
    pub fn show_icon(mut self, on: bool) -> Self {
        self.show_icon = on;
        self
    }

    /// A button on the notice ("Undo"); the stack's `on_action` hears it with the notice's id.
    pub fn action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(label.into());
        self
    }

    /// How long it stays, in seconds, counted only while it is on the screen and not looked at.
    pub fn stay(mut self, seconds: f32) -> Self {
        self.stay = Some(seconds.max(0.0));
        self
    }

    /// It stays until it is closed.
    pub fn sticky(mut self) -> Self {
        self.stay = None;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    id: u64,
    toast: Toast,
    left: Option<f32>,
}

/// The notices that wait and the ones that show. Keep one in the state, `push` to it, and put a
/// [`ToastStack`] in the view. At most `limit` show at once, the oldest first; the others wait
/// their turn and their time begins when they show. While the pointer is over the stack or the
/// keyboard is in it, time stands still.
#[derive(Clone, Debug, PartialEq)]
pub struct Toasts {
    entries: Vec<Entry>,
    next: u64,
    limit: usize,
    hovered: bool,
    focused: bool,
}

impl Toasts {
    /// Creates an empty toast queue showing at most `limit` notices at once.
    pub fn new(limit: usize) -> Toasts {
        Toasts {
            entries: Vec::new(),
            next: 1,
            limit: limit.max(1),
            hovered: false,
            focused: false,
        }
    }

    /// Adds a notice at the end of the line; its id is what the app hears of it.
    pub fn push(&mut self, toast: Toast) -> u64 {
        let id = self.next;
        self.next += 1;
        let left = toast.stay;
        self.entries.push(Entry { id, toast, left });
        id
    }

    /// Removes the toast with identifier `id`.
    pub fn dismiss(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
    }

    /// Removes all showing and queued toasts.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// How many there are, showing and waiting.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when there are no showing or queued toasts.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// How many show.
    pub fn shown(&self) -> usize {
        self.entries.len().min(self.limit)
    }

    /// The ids of those that show, oldest first.
    pub fn shown_ids(&self) -> Vec<u64> {
        self.entries.iter().take(self.limit).map(|e| e.id).collect()
    }

    /// Whether time stands still: the pointer or the keyboard is in the stack.
    pub fn is_paused(&self) -> bool {
        self.hovered || self.focused
    }

    /// Whether some notice that shows has a time to run out.
    fn running(&self) -> bool {
        !self.is_paused()
            && self
                .entries
                .iter()
                .take(self.limit)
                .any(|e| e.left.is_some())
    }

    /// Lets `seconds` go by for the notices that show, and removes those that ran out.
    pub fn tick(&mut self, seconds: f32) {
        if self.is_paused() {
            return;
        }
        let limit = self.limit;
        for e in self.entries.iter_mut().take(limit) {
            if let Some(left) = &mut e.left {
                *left -= seconds;
            }
        }
        let mut shown = 0;
        self.entries.retain(|e| {
            shown += 1;
            shown > limit || e.left.is_none_or(|l| l > 0.0)
        });
    }

    /// Records whether the pointer is hovering over the toast stack.
    pub fn set_hovered(&mut self, hovered: bool) {
        self.hovered = hovered;
    }

    /// Records whether keyboard focus is within the toast stack.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

/// The stack in the view: a column in a corner of the window, to be the last child of the root
/// so that it is drawn over the rest. It is a polite live region: a notice that comes in is
/// told to a person who cannot see it, when they are not in the middle of something else (a
/// danger or a warning at once). [`ToastStack::stacked`] lays the notices on one another, the
/// newest in front, until the pointer or the keyboard is in the stack.
pub struct ToastStack<S> {
    key: Key,
    label: String,
    close: String,
    place: ToastPlace,
    get: fn(&mut S) -> &mut Toasts,
    shown: Vec<(u64, Toast)>,
    running: bool,
    expanded: bool,
    stacked: bool,
    on_action: Option<crate::look::Handler<S, u64>>,
}

impl<S: 'static> ToastStack<S> {
    /// `label` names the region for tools ("Notifications"), `close` the button on each notice.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        close_label: impl Into<String>,
        toasts: &Toasts,
        get: fn(&mut S) -> &mut Toasts,
    ) -> ToastStack<S> {
        ToastStack {
            key: key.into(),
            label: label.into(),
            close: close_label.into(),
            place: ToastPlace::default(),
            get,
            shown: toasts
                .entries
                .iter()
                .take(toasts.limit)
                .map(|e| (e.id, e.toast.clone()))
                .collect(),
            running: toasts.running(),
            expanded: toasts.is_paused(),
            stacked: false,
            on_action: None,
        }
    }

    /// Sets the corner or edge of the window where the stack appears.
    pub fn place(mut self, place: ToastPlace) -> Self {
        self.place = place;
        self
    }

    /// Lays the notices on one another, the newest in front and up to two edges of the older
    /// ones showing behind it; they spread into a column while the pointer or the keyboard is
    /// in the stack.
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }

    /// Runs with the id of the notice whose action was pressed (it is closed first).
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut Act, u64) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Builds the toast stack element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let get = self.get;
        let top = self.place.top();
        let slide = if top { -12.0 } else { 12.0 };
        let mut stack = col()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .live(Live::Polite)
            // A notice's place animates within the stack, and the stack's own edge moves when
            // one comes or goes; both glide on the same spring, so a notice that stays where it
            // is drawn does not jump with the edge and the others glide into the room. The
            // stack hangs from a point that has no size (see `hang` below), so a window that
            // changes size moves that point at once and the stack with it, without a glide.
            .animate(gentle(t))
            .gap(t.spacing.s2)
            // As wide as a notice even while empty, so the first one rises from its corner
            // rather than growing out of a point.
            .min_w(TOAST_W)
            .align(match self.place {
                ToastPlace::TopLeft | ToastPlace::BottomLeft => Align::Start,
                ToastPlace::TopCenter | ToastPlace::BottomCenter => Align::Center,
                ToastPlace::TopRight | ToastPlace::BottomRight => Align::End,
            });
        let edge = t.spacing.s4;
        let place = self.place;
        // The point the stack hangs from: a box of no size at the window's corner or the middle
        // of its edge, which moves at once with the window. The stack's place is counted from
        // it and does not change when the window does.
        let hang = move |stack: El<S>| -> El<S> {
            let stack = stack.absolute();
            let stack = if top {
                stack.top(0.0)
            } else {
                stack.bottom(0.0)
            };
            let (stack, justify) = match place {
                ToastPlace::TopLeft | ToastPlace::BottomLeft => (stack.left(0.0), Justify::Start),
                ToastPlace::TopRight | ToastPlace::BottomRight => (stack.right(0.0), Justify::End),
                ToastPlace::TopCenter | ToastPlace::BottomCenter => {
                    (stack.left(-TOAST_W / 2.0), Justify::Center)
                }
            };
            let point = row()
                .absolute()
                .left(edge)
                .right(edge)
                .h(0.0)
                .justify(justify)
                .child(el().size(0.0, 0.0).child(stack));
            if top {
                point.top(edge)
            } else {
                point.bottom(edge)
            }
        };
        if self.shown.is_empty() {
            return hang(stack);
        }
        let deck = self.stacked && !self.expanded && self.shown.len() > 1;
        let mut items = Vec::with_capacity(self.shown.len());
        for (id, toast) in self.shown {
            let ink = tone_ink(t, toast.tone);
            let dark = t.scheme.is_dark();
            let (card_fill, card_border) = match toast.tone {
                Tone::Neutral => (c.raised, if dark { c.line_strong } else { c.line }),
                Tone::Accent => (
                    c.raised.mix(c.accent, if dark { 0.15 } else { 0.08 }),
                    c.accent.with_alpha(if dark { 0.42 } else { 0.30 }),
                ),
                Tone::Success => (
                    c.raised.mix(c.success, if dark { 0.17 } else { 0.10 }),
                    c.success.with_alpha(if dark { 0.48 } else { 0.36 }),
                ),
                Tone::Warning => (
                    c.raised.mix(c.warning, if dark { 0.17 } else { 0.11 }),
                    c.warning.with_alpha(if dark { 0.48 } else { 0.38 }),
                ),
                Tone::Danger => (
                    c.raised.mix(c.danger, if dark { 0.17 } else { 0.10 }),
                    c.danger.with_alpha(if dark { 0.48 } else { 0.36 }),
                ),
            };
            let msg_color = if toast.tone == Tone::Neutral {
                c.text_muted
            } else {
                c.text_body
            };
            let action_tone = if toast.tone == Tone::Neutral {
                Tone::Accent
            } else {
                toast.tone
            };
            let (a11y_label, a11y_desc) = match &toast.title {
                Some(title) if !title.is_empty() => (
                    title.clone(),
                    (!toast.message.is_empty()).then(|| toast.message.clone()),
                ),
                _ => (toast.message.clone(), None),
            };
            let mut words = col().grow(1.0).gap(2.0);
            if let Some(title) = toast.title {
                words = words.child(
                    text(title)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                );
            }
            words = words.child(
                text(toast.message)
                    .font_size(t.text.sm.size)
                    .color(msg_color),
            );
            let mut item = row()
                .key(format!("{key}:{id}"))
                .role(match toast.tone {
                    Tone::Warning | Tone::Danger => Role::Alert,
                    _ => Role::Status,
                })
                .label(a11y_label)
                .w(TOAST_W)
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s4, t.spacing.s3 + 2.0)
                .fill(card_fill)
                .border(1.0, card_border)
                .radius(t.radii.medium)
                .enter(notice_enter(t, slide))
                .exit(notice_exit(t, slide))
                // A notice that comes or goes makes the others glide to their new places.
                .animate(gentle(t));
            if !deck {
                item = item.transform_origin(0.5, if top { 0.0 } else { 1.0 });
            }
            item = item.on_key_with(move |s, _, ev: &KeyEvent| {
                let m = ev.mods;
                if ev.key == "Escape" && !(m.ctrl || m.alt || m.cmd || m.shift) {
                    get(s).dismiss(id);
                    return true;
                }
                false
            });
            if toast.show_icon {
                let glyph = toast.glyph.unwrap_or_else(|| tone_glyph(toast.tone));
                item = item.child(tone_mark(glyph, ink));
            }
            item = item.child(words);
            if let Some(desc) = a11y_desc {
                item = item.describe(desc);
            }
            if let Some(label) = toast.action {
                let act = self.on_action.clone();
                let run: Action<S> = Rc::new(move |s, a| {
                    get(s).dismiss(id);
                    if let Some(f) = &act {
                        f(s, a, id);
                    }
                });
                item = item.child(
                    Button::new(format!("{key}:{id}:action"), label)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Compact)
                        .tone(action_tone)
                        .on_press(move |s, a| run(s, a))
                        .build(cx),
                );
            }
            let close: Action<S> = Rc::new(move |s, _| get(s).dismiss(id));
            item = item.child(
                IconButton::new(
                    format!("{key}:{id}:close"),
                    self.close.clone(),
                    Builtin::Close,
                )
                .size(ButtonSize::XSmall)
                .tone(Tone::Neutral)
                .on_press(move |s, a| close(s, a))
                .build(cx),
            );
            items.push(item);
        }
        if deck {
            // The newest in front, in the flow; the older ones behind it, as big as it, moved
            // toward the inside of the window and a little smaller with each step back.
            let front = items.pop().expect("more than one notice");
            let toward = if top { 1.0 } else { -1.0 };
            let behind = items.len();
            let mut pile = col().key(format!("{key}:deck")).w(TOAST_W);
            for (i, item) in items.into_iter().enumerate() {
                let depth = (behind - i) as f32;
                let dy = toward * 8.0 * depth.min(2.0);
                pile = pile.child(
                    item.absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(dy)
                        .bottom(-dy)
                        .clip()
                        .scale(1.0 - 0.05 * depth.min(3.0))
                        .opacity(if depth > 2.0 { 0.0 } else { 1.0 }),
                );
            }
            stack = stack.child(pile.child(front));
        } else {
            for item in items {
                stack = stack.child(item);
            }
        }
        stack = stack
            .on_hover_with(move |s, _, on| get(s).set_hovered(on))
            .on_focus_change_with(move |s, _, within| get(s).set_focused(within));
        if self.running {
            stack = stack.on_interval_with(TICK, move |s, a| get(s).tick(a.elapsed()));
        }
        hang(stack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(message: &str) -> Toast {
        Toast::new(Tone::Neutral, message).stay(1.0)
    }

    #[test]
    fn only_the_toasts_that_show_run_down_and_the_waiting_start_after() {
        let mut q = Toasts::new(2);
        let (a, b, c) = (q.push(note("a")), q.push(note("b")), q.push(note("c")));
        q.tick(0.6);
        q.tick(0.6);
        // `a` and `b` ran out; `c` waited with its whole second.
        assert_eq!(q.shown_ids(), vec![c]);
        q.tick(0.5);
        assert_eq!(q.shown_ids(), vec![c]);
        q.tick(0.6);
        assert!(q.is_empty());
        let _ = (a, b);
    }

    #[test]
    fn time_stands_still_while_the_pointer_is_over_the_stack() {
        let mut q = Toasts::new(3);
        q.push(note("a"));
        q.set_hovered(true);
        q.tick(10.0);
        assert_eq!(q.len(), 1);
        q.set_hovered(false);
        q.tick(1.5);
        assert!(q.is_empty());
    }

    #[test]
    fn a_sticky_toast_stays_until_it_is_closed() {
        let mut q = Toasts::new(3);
        let id = q.push(Toast::new(Tone::Danger, "x").sticky());
        q.tick(1000.0);
        assert_eq!(q.len(), 1);
        assert!(!q.running());
        q.dismiss(id);
        assert!(q.is_empty());
    }
}
