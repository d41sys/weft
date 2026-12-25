//! Whole screens of a phone: a conversation, a call, what is playing.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Color, ColorExt, Cursor, Cx, DragPhase, El, Justify, Key, KeyEvent, Path,
    Point, Rect, Repeat, Role, col, el, icon, path, rich, row, span, text,
};

use crate::avatar::Avatar;
use crate::devices::phone::solid_states;
use crate::look::{
    Handler, Press, Pressing, Travel, held, hover, ink_on_fill, pop_spring, pressable, scaled,
    solid_danger_fill, solid_success_fill, switch_in,
};

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

/// How far a message of one's own has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// It left.
    Sent,
    /// It arrived.
    Delivered,
    /// It was read.
    Read,
}

/// One message of a [`MessageThread`].
#[derive(Clone, Debug)]
pub struct PhoneMessage {
    id: String,
    mine: bool,
    words: String,
    delivery: Option<Delivery>,
}

impl PhoneMessage {
    /// A message from the other side.
    pub fn theirs(id: impl Into<String>, words: impl Into<String>) -> PhoneMessage {
        PhoneMessage {
            id: id.into(),
            mine: false,
            words: words.into(),
            delivery: None,
        }
    }

    /// A message of one's own.
    pub fn mine(id: impl Into<String>, words: impl Into<String>) -> PhoneMessage {
        PhoneMessage {
            mine: true,
            ..PhoneMessage::theirs(id, words)
        }
    }

    /// How far it has got; shown under the last message of one's own.
    pub fn delivery(mut self, delivery: Delivery) -> Self {
        self.delivery = Some(delivery);
        self
    }
}

/// The words of a [`MessageThread`].
#[derive(Clone, Debug)]
pub struct MessageThreadLabels {
    /// The conversation's name.
    pub name: String,
    /// Said before one's own messages ("You").
    pub me: String,
    /// Said before the other side's.
    pub them: String,
    /// Under a message that left.
    pub sent: String,
    /// Under one that arrived.
    pub delivered: String,
    /// Under one that was read.
    pub read: String,
    /// Said while the other side writes.
    pub typing: String,
}

/// A conversation of short messages: bubbles in groups with a tail on the last of each, how far
/// the last of one's own got, and three dots while the other side writes. It scrolls, and stays
/// at the newest.
pub struct MessageThread {
    key: Key,
    labels: MessageThreadLabels,
    messages: Vec<PhoneMessage>,
    typing: bool,
}

/// The tail under the outer lower corner of a bubble at the start side.
fn tail<S>(color: Color) -> El<S> {
    let mut p = Path::new();
    p.move_to(Point::new(7.0, 0.0))
        .cubic_to(
            Point::new(7.0, 9.0),
            Point::new(4.0, 13.0),
            Point::new(0.0, 15.0),
        )
        .cubic_to(
            Point::new(7.0, 16.0),
            Point::new(12.0, 14.0),
            Point::new(16.0, 11.0),
        )
        .close();
    path(p)
        .view_box(Rect::new(0.0, 0.0, 16.0, 16.0))
        .size(16.0, 16.0)
        .path_fill(color)
        .a11y_hidden(true)
}

impl MessageThread {
    /// A conversation of `messages`, the oldest first.
    pub fn new(
        key: impl Into<Key>,
        labels: MessageThreadLabels,
        messages: impl IntoIterator<Item = PhoneMessage>,
    ) -> MessageThread {
        MessageThread {
            key: key.into(),
            labels,
            messages: messages.into_iter().collect(),
            typing: false,
        }
    }

    /// Shows that the other side is writing.
    pub fn typing(mut self, on: bool) -> Self {
        self.typing = on;
        self
    }

    /// Builds the thread. It takes the height it is given.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let l = self.labels;
        let other = c.text_strong.mix(c.page, 0.91);
        let last_mine = self.messages.iter().rposition(|m| m.mine);
        let mut list = col()
            .key(self.key.clone())
            .w_full()
            .h_full()
            .scroll_y()
            .stick_to_end()
            .focusable()
            .focus_ring(c.focus_ring)
            .role(Role::List)
            .label(l.name.clone())
            .pad_xy(16.0, 10.0);
        let count = self.messages.len();
        for (i, m) in self.messages.iter().enumerate() {
            let starts = i == 0 || self.messages[i - 1].mine != m.mine;
            let ends = i + 1 == count || self.messages[i + 1].mine != m.mine;
            let (fill, ink, who) = if m.mine {
                (c.accent, c.on_accent, &l.me)
            } else {
                (other, c.text_strong, &l.them)
            };
            let mut bubble = col()
                .max_w(230.0)
                .pad_xy(13.0, 8.0)
                .radius(18.0)
                .fill(fill)
                .child(text(m.words.clone()).font_size(t.text.md.size).color(ink));
            if ends {
                let mut t_el = tail(fill).absolute().bottom(-1.0);
                t_el = if m.mine {
                    t_el.end(-5.0).scale_xy(-1.0, 1.0).mirror_rtl()
                } else {
                    t_el.start(-5.0).mirror_rtl()
                };
                bubble = bubble.child(t_el);
            }
            let mut line = row()
                .key(format!("{}:{}", self.key, m.id))
                .w_full()
                .role(Role::ListItem)
                .label(format!("{who}: {}", m.words))
                .margin_edges(weft::Edges {
                    top: if i == 0 {
                        0.0
                    } else if starts {
                        10.0
                    } else {
                        3.0
                    },
                    ..Default::default()
                })
                .enter(Transition::fade(pop_spring()).offset(0.0, 10.0).scale(0.96));
            if m.mine {
                line = line.justify(Justify::End);
            }
            list = list.child(line.child(bubble));
            if Some(i) == last_mine
                && let Some(d) = m.delivery
            {
                let words = match d {
                    Delivery::Sent => &l.sent,
                    Delivery::Delivered => &l.delivered,
                    Delivery::Read => &l.read,
                };
                list = list.child(
                    row()
                        .w_full()
                        .justify(Justify::End)
                        .pad_xy(4.0, 3.0)
                        .child(switch_in(
                            format!("{}:delivery:{words}", self.key),
                            Travel::Swap,
                            t,
                            text(words.clone())
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_muted),
                        )),
                );
            }
        }
        if self.typing {
            let reduced = cx.reduced_motion();
            let mut dots = row()
                .align(Align::Center)
                .gap(4.0)
                .h(36.0)
                .pad_xy(14.0, 0.0)
                .radius(18.0)
                .fill(other);
            for i in 0..3u8 {
                let mut dot = el()
                    .key(format!("{}:dot:{i}", self.key))
                    .size(7.0, 7.0)
                    .radius(3.5)
                    .fill(c.text_muted);
                if !reduced {
                    dot = dot.enter(
                        Transition::new(
                            Motion::ease(0.45)
                                .delay(0.15 * f32::from(i))
                                .repeat(Repeat::Forever, true),
                        )
                        .opacity(0.25),
                    );
                }
                dots = dots.child(dot);
            }
            list = list.child(
                row()
                    .key(format!("{}:typing", self.key))
                    .w_full()
                    .role(Role::Status)
                    .label(l.typing)
                    .margin_edges(weft::Edges {
                        top: 10.0,
                        ..Default::default()
                    })
                    .enter(Transition::fade(pop_spring()).scale(0.8))
                    .child(dots),
            );
        }
        list
    }
}

// ---------------------------------------------------------------------------
// Call
// ---------------------------------------------------------------------------

/// Whether a call is coming in or going on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CallScreenState {
    /// It rings: take it or turn it down.
    Incoming,
    /// It is on: mute, keypad, speaker and end.
    #[default]
    Active,
}

/// The words of a [`CallScreen`].
#[derive(Clone, Debug)]
pub struct CallScreenLabels {
    /// The mute switch.
    pub mute: String,
    /// The keypad switch.
    pub keypad: String,
    /// The speaker switch.
    pub speaker: String,
    /// Ending the call.
    pub end: String,
    /// Taking it.
    pub accept: String,
    /// Turning it down.
    pub decline: String,
}

/// What was pressed on a [`CallScreen`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallScreenAction {
    /// Mute, on or off.
    Mute(bool),
    /// The keypad, shown or not.
    Keypad(bool),
    /// The speaker, on or off.
    Speaker(bool),
    /// The call was taken.
    Accept,
    /// The call was ended or turned down.
    End,
}

/// A phone call: who, how long, and what can be done.
pub struct CallScreen<S> {
    key: Key,
    name: String,
    initials: String,
    status: String,
    labels: CallScreenLabels,
    state: CallScreenState,
    muted: bool,
    keypad: bool,
    speaker: bool,
    on_action: Option<Handler<S, CallScreenAction>>,
}

impl<S: 'static> CallScreen<S> {
    /// A call with `name`; `status` says how it stands ("Ringing", "02:14").
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        initials: impl Into<String>,
        status: impl Into<String>,
        labels: CallScreenLabels,
    ) -> CallScreen<S> {
        CallScreen {
            key: key.into(),
            name: name.into(),
            initials: initials.into(),
            status: status.into(),
            labels,
            state: CallScreenState::Active,
            muted: false,
            keypad: false,
            speaker: false,
            on_action: None,
        }
    }

    /// Coming in or going on.
    pub fn state(mut self, state: CallScreenState) -> Self {
        self.state = state;
        self
    }

    /// Whether mute is on.
    pub fn muted(mut self, on: bool) -> Self {
        self.muted = on;
        self
    }

    /// Whether the keypad is shown.
    pub fn keypad(mut self, on: bool) -> Self {
        self.keypad = on;
        self
    }

    /// Whether the speaker is on.
    pub fn speaker(mut self, on: bool) -> Self {
        self.speaker = on;
        self
    }

    /// Called with what was pressed.
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut Act, CallScreenAction) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Builds the screen.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let prefix = self.key.to_string();
        let on_action = self.on_action;
        // A round button of `size` with its name under it.
        let round = |id: &str,
                     name: String,
                     glyph: Builtin,
                     size: f32,
                     fill: Color,
                     ink: Color,
                     action: CallScreenAction,
                     on: Option<bool>|
         -> El<S> {
            let face = row()
                .key(format!("{prefix}:{id}"))
                .size(size, size)
                .radius(size / 2.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .fill(fill)
                .child(
                    icon(glyph)
                        .size(size * 0.42)
                        .color(ink)
                        .el()
                        .a11y_hidden(true),
                );
            let mut button = solid_states(pressable(t, face, false), fill, ink)
                .role(Role::Button)
                .label(name.clone())
                .press(t, Press::Compact);
            if let Some(on) = on {
                button = button.role(Role::Switch).checked(on);
            }
            if let Some(f) = on_action.clone() {
                button = button.on_press_with(move |s, a| f(s, a, action));
            }
            col()
                .align(Align::Center)
                .gap(8.0)
                .w(84.0)
                .child(button)
                .child(
                    text(name)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .max_lines(1)
                        .a11y_hidden(true),
                )
        };
        let toggle = |on: bool| {
            if on {
                (c.text_strong, c.page)
            } else {
                (c.raised, c.text_strong)
            }
        };
        let red = solid_danger_fill(t);
        let green = solid_success_fill(t);
        let l = self.labels;

        let buttons = match self.state {
            CallScreenState::Incoming => row()
                .w_full()
                .justify(Justify::Center)
                .gap(64.0)
                .child(round(
                    "end",
                    l.decline,
                    Builtin::Close,
                    68.0,
                    red,
                    ink_on_fill(red),
                    CallScreenAction::End,
                    None,
                ))
                .child(round(
                    "accept",
                    l.accept,
                    Builtin::Phone,
                    68.0,
                    green,
                    ink_on_fill(green),
                    CallScreenAction::Accept,
                    None,
                )),
            CallScreenState::Active => {
                let (mute_fill, mute_ink) = toggle(self.muted);
                let (pad_fill, pad_ink) = toggle(self.keypad);
                let (loud_fill, loud_ink) = toggle(self.speaker);
                col()
                    .w_full()
                    .align(Align::Center)
                    .gap(30.0)
                    .child(
                        row()
                            .gap(10.0)
                            .child(round(
                                "mute",
                                l.mute,
                                Builtin::Microphone,
                                62.0,
                                mute_fill,
                                mute_ink,
                                CallScreenAction::Mute(!self.muted),
                                Some(self.muted),
                            ))
                            .child(round(
                                "keypad",
                                l.keypad,
                                Builtin::Grid,
                                62.0,
                                pad_fill,
                                pad_ink,
                                CallScreenAction::Keypad(!self.keypad),
                                Some(self.keypad),
                            ))
                            .child(round(
                                "speaker",
                                l.speaker,
                                Builtin::Volume,
                                62.0,
                                loud_fill,
                                loud_ink,
                                CallScreenAction::Speaker(!self.speaker),
                                Some(self.speaker),
                            )),
                    )
                    .child(round(
                        "end",
                        l.end,
                        Builtin::Close,
                        68.0,
                        red,
                        ink_on_fill(red),
                        CallScreenAction::End,
                        None,
                    ))
            }
        };

        col()
            .key(self.key)
            .w_full()
            .h_full()
            .align(Align::Center)
            .role(Role::Group)
            .label(self.name.clone())
            .pad_edges(weft::Edges {
                top: 54.0,
                bottom: 28.0,
                ..Default::default()
            })
            .linear_gradient(
                180.0,
                [
                    (0.0, c.page.mix(c.accent, 0.22)),
                    (0.7, c.page.mix(c.accent, 0.05)),
                ],
            )
            .child(
                Avatar::new(self.name.clone(), self.initials)
                    .size(96.0)
                    .build(cx)
                    .a11y_hidden(true),
            )
            .child(
                text(self.name)
                    .font_size(scaled(t, 26.0))
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .margin_edges(weft::Edges {
                        top: 16.0,
                        ..Default::default()
                    })
                    .max_lines(1),
            )
            .child(
                rich([span(self.status).tabular_nums()])
                    .font_size(t.text.md.size)
                    .color(c.text_muted),
            )
            .child(el().grow(1.0))
            .child(buttons)
    }
}

// ---------------------------------------------------------------------------
// Now playing
// ---------------------------------------------------------------------------

/// `seconds` as `m:ss`, or `h:mm:ss` from an hour on; nothing below zero or unknown.
pub fn track_time(seconds: f32) -> String {
    let s = if seconds.is_finite() {
        seconds.clamp(0.0, 359_999.0) as u32
    } else {
        0
    };
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The words of a [`NowPlaying`].
#[derive(Clone, Debug)]
pub struct NowPlayingLabels {
    /// Start.
    pub play: String,
    /// Stop for now.
    pub pause: String,
    /// The one before.
    pub previous: String,
    /// The one after.
    pub next: String,
    /// The slider of the place in the piece.
    pub position: String,
}

/// What is playing: its cover, names, a scrubber and the three controls. The app owns the clock.
pub struct NowPlaying<S> {
    key: Key,
    title: String,
    by: String,
    labels: NowPlayingLabels,
    cover: Option<El<S>>,
    position: f32,
    duration: f32,
    playing: bool,
    on_play: Option<Handler<S, bool>>,
    on_skip: Option<Handler<S, i32>>,
    on_seek: Option<Handler<S, f32>>,
}

impl<S: 'static> NowPlaying<S> {
    /// The piece called `title`, by `by`.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        by: impl Into<String>,
        labels: NowPlayingLabels,
    ) -> NowPlaying<S> {
        NowPlaying {
            key: key.into(),
            title: title.into(),
            by: by.into(),
            labels,
            cover: None,
            position: 0.0,
            duration: 0.0,
            playing: false,
            on_play: None,
            on_skip: None,
            on_seek: None,
        }
    }

    /// The cover, drawn in a square of 248. Without one, a plain tile.
    pub fn cover(mut self, cover: El<S>) -> Self {
        self.cover = Some(cover);
        self
    }

    /// The place in the piece and its length, in seconds.
    pub fn progress(mut self, position: f32, duration: f32) -> Self {
        let clean = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
        self.duration = clean(duration);
        self.position = clean(position).min(self.duration);
        self
    }

    /// Whether it plays now.
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Called with whether it is to play.
    pub fn on_play(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_play = Some(Rc::new(f));
        self
    }

    /// Called with -1 for the piece before, 1 for the next.
    pub fn on_skip(mut self, f: impl Fn(&mut S, &mut Act, i32) + 'static) -> Self {
        self.on_skip = Some(Rc::new(f));
        self
    }

    /// Called with a place to go to, in seconds.
    pub fn on_seek(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_seek = Some(Rc::new(f));
        self
    }

    /// Builds the screen.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.clone();
        let l = self.labels;
        let (at, len) = (self.position, self.duration);
        let share = if len > 0.0 { at / len } else { 0.0 };

        let cover = self.cover.unwrap_or_else(|| {
            col()
                .size(248.0, 248.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .linear_gradient(
                    150.0,
                    [(0.0, c.accent), (1.0, c.accent.mix(Color::BLACK, 0.45))],
                )
                .child(
                    icon(Builtin::Music)
                        .size(72.0)
                        .color(c.on_accent)
                        .el()
                        .a11y_hidden(true),
                )
        });
        // It comes forward while it plays and draws back while it waits.
        let cover = col()
            .size(248.0, 248.0)
            .shrink(0.0)
            .radius(t.radii.large)
            .clip()
            .scale(if self.playing { 1.0 } else { 0.86 })
            .animate(pop_spring())
            .child(cover);

        const TRACK: f32 = 264.0;
        let mut track = row()
            .key(format!("{key}:position"))
            .size(TRACK, 24.0)
            .align(Align::Center)
            .radius(t.radii.small)
            .child(
                el().absolute()
                    .start(0.0)
                    .top(10.0)
                    .size(TRACK, 4.0)
                    .radius(2.0)
                    .fill(c.line),
            )
            .child(
                el().absolute()
                    .start(0.0)
                    .top(10.0)
                    .size(TRACK * share, 4.0)
                    .radius(2.0)
                    .fill(c.text_strong),
            )
            .child(
                el().absolute()
                    .start((TRACK - 12.0) * share)
                    .top(6.0)
                    .size(12.0, 12.0)
                    .radius(6.0)
                    .fill(c.text_strong),
            );
        track = pressable(t, track, false)
            .role(Role::Slider)
            .label(l.position)
            .range(f64::from(at), 0.0, f64::from(len), 5.0)
            .value_text(track_time(at));
        if let Some(seek) = self.on_seek {
            let (by_key, by_tool, by_drag) = (seek.clone(), seek.clone(), seek);
            track = track
                .cursor(Cursor::Pointer)
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let way = if a.rtl() { -5.0 } else { 5.0 };
                    let to = match ev.key.as_str() {
                        "ArrowRight" => at + way,
                        "ArrowLeft" => at - way,
                        "ArrowUp" => at + 5.0,
                        "ArrowDown" => at - 5.0,
                        "Home" => 0.0,
                        "End" => len,
                        _ => return false,
                    };
                    by_key(s, a, to.clamp(0.0, len));
                    true
                })
                .on_adjust_with(move |s, a, adjust| {
                    let to = match adjust {
                        weft::Adjust::Increment => at + 5.0,
                        weft::Adjust::Decrement => at - 5.0,
                        weft::Adjust::Set(v) if v.is_finite() => v as f32,
                        weft::Adjust::Set(_) => return,
                    };
                    by_tool(s, a, to.clamp(0.0, len));
                })
                .on_drag_with(move |s, a, ev| {
                    if ev.phase != DragPhase::End && ev.size.w > 0.0 {
                        let share = (ev.at.x / ev.size.w).clamp(0.0, 1.0);
                        let share = if ev.rtl { 1.0 - share } else { share };
                        by_drag(s, a, share * len);
                    }
                });
        }

        let time = |seconds: f32| {
            rich([span(track_time(seconds)).tabular_nums()])
                .font_size(t.text.xs.size)
                .color(c.text_muted)
        };
        let control = |id: &str, name: String, glyph: Builtin, main: bool| {
            let size = if main { 64.0 } else { 48.0 };
            let face = row()
                .key(format!("{key}:{id}"))
                .size(size, size)
                .radius(size / 2.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .fill(if main {
                    c.text_strong
                } else {
                    Color::TRANSPARENT
                })
                .child(switch_in(
                    format!("{key}:{id}:{}", glyph.name()),
                    Travel::Icon,
                    t,
                    icon(glyph)
                        .size(if main { 26.0 } else { 24.0 })
                        .color(if main { c.page } else { c.text_strong })
                        .el()
                        .a11y_hidden(true),
                ));
            let face = if main {
                solid_states(face, c.text_strong, c.page)
            } else {
                face.hover_fill(hover(t)).pressed_fill(held(t))
            };
            pressable(t, face, false)
                .role(Role::Button)
                .label(name)
                .press(t, Press::Compact)
        };
        let mut previous = control("previous", l.previous, Builtin::ChevronsLeft, false);
        let mut play = if self.playing {
            control("play", l.pause, Builtin::Pause, true)
        } else {
            control("play", l.play, Builtin::Play, true)
        };
        let mut next = control("next", l.next, Builtin::ChevronsRight, false);
        if let Some(skip) = self.on_skip {
            let other = skip.clone();
            previous = previous.on_press_with(move |s, a| skip(s, a, -1));
            next = next.on_press_with(move |s, a| other(s, a, 1));
        }
        if let Some(f) = self.on_play {
            let to = !self.playing;
            play = play.on_press_with(move |s, a| f(s, a, to));
        }

        col()
            .key(self.key.clone())
            .w_full()
            .h_full()
            .align(Align::Center)
            .justify(Justify::Center)
            .gap(14.0)
            .pad(20.0)
            .role(Role::Group)
            .label(self.title.clone())
            .child(cover)
            .child(
                col()
                    .w(TRACK)
                    .child(
                        text(self.title)
                            .font_size(scaled(t, 20.0))
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .max_lines(1),
                    )
                    .child(
                        text(self.by)
                            .font_size(t.text.md.size)
                            .color(c.text_muted)
                            .max_lines(1),
                    ),
            )
            .child(
                col().w(TRACK).child(track).child(
                    row()
                        .w_full()
                        .child(time(at))
                        .child(el().grow(1.0))
                        .child(time(len)),
                ),
            )
            .child(
                row()
                    .align(Align::Center)
                    .gap(28.0)
                    .child(previous)
                    .child(play)
                    .child(next),
            )
    }
}
