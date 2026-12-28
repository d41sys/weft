//! How things stand: the bell that rings on something new ([`NotificationBell`]), the mark of a
//! run ([`StatusGlyph`], [`StatusPill`]) and the word that something is new ([`NewBadge`]).

use std::rc::Rc;

use weft::motion::Motion;
use weft::{
    Act, Builtin, Cap, Color, Cx, El, Join, Key, Path, Point, Rect, Repeat, Role, Transition, el,
    icon, path, row, text,
};

use crate::choice::Tone;
use crate::look::{
    Action, Press, Pressing, Travel, check_enter, count_words, eased_width, held, hover_veil,
    mark_enter, mark_exit, pressable, quick, scaled, solid_danger_fill, solid_success_fill,
    switch_in, tone_color, tone_ink, tone_tint,
};

// ---- The bell ----

/// What a [`NotificationBell`] remembers: the count, and how many times it has grown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BellModel {
    count: u32,
    rings: u64,
}

impl BellModel {
    /// A bell that starts with `count` unread, without ringing for them.
    pub fn new(count: u32) -> BellModel {
        BellModel { count, rings: 0 }
    }

    /// The unread count.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// How many times the count has grown.
    pub fn rings(&self) -> u64 {
        self.rings
    }

    /// The count now; the bell rings when it grew.
    pub fn set(&mut self, count: u32) {
        if count > self.count {
            self.rings = self.rings.wrapping_add(1);
        }
        self.count = count;
    }
}

/// A button with a bell that swings when the count grows, with a number or a dot on it while
/// something is unread.
pub struct NotificationBell<S> {
    key: Key,
    label: String,
    model: BellModel,
    dot: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> NotificationBell<S> {
    /// A bell called `label`; put what is unread into the words ("Notifications, 3 unread").
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &BellModel,
    ) -> NotificationBell<S> {
        NotificationBell {
            key: key.into(),
            label: label.into(),
            model: *model,
            dot: false,
            on_press: None,
        }
    }

    /// A dot instead of the number.
    pub fn dot(mut self, on: bool) -> Self {
        self.dot = on;
        self
    }

    /// Called when it is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.clone();
        let BellModel { count, rings } = self.model;
        let side = scaled(t, 36.0);
        let glyph_side = scaled(t, 18.0);
        // A new element for each ring, so it swings in from the side and settles.
        let bell = row()
            .key(format!("{k}:bell:{rings}"))
            .size(glyph_side, glyph_side)
            .center()
            .transform_origin(0.5, 0.1)
            .enter(
                Transition::new(Motion::spring_bouncy(0.42, 0.78))
                    .opacity(1.0)
                    .turn(26.0),
            )
            .child(
                icon(Builtin::Bell)
                    .size(glyph_side)
                    .color(c.text_strong)
                    .el(),
            );
        let mut button = el()
            .key(self.key)
            .role(Role::Button)
            .label(self.label)
            .size(side, side)
            .shrink(0.0)
            .center()
            .radius(t.radii.pill)
            .hover_fill(hover_veil(t))
            .pressed_fill(held(t))
            .press(t, Press::Compact)
            .child(bell);
        if count > 0 {
            let fill = solid_danger_fill(t);
            let mark = if self.dot {
                el().key(format!("{k}:dot"))
                    .absolute()
                    .top(side * 0.19)
                    .end(side * 0.19)
                    .size(9.0, 9.0)
                    .radius(4.5)
                    .fill(fill)
                    .border(1.5, c.raised)
            } else {
                let words = count_words(cx, count);
                let h = scaled(t, 16.0);
                button = button.value_text(words.clone());
                row()
                    .key(format!("{k}:count"))
                    .absolute()
                    // Over the bell's shoulder: most of the bell stays in sight.
                    .top(side * -0.02)
                    .end(side * -0.08)
                    .h(h)
                    .min_w(h)
                    .pad_xy(4.0, 0.0)
                    .center()
                    .clip()
                    .radius(t.radii.pill)
                    .fill(fill)
                    .border(1.5, c.raised)
                    .child(switch_in(
                        format!("{k}:count:{words}"),
                        Travel::Swap,
                        t,
                        text(words)
                            .font_size(t.text.xs.size.min(h * 0.69))
                            .weight(t.text.weight.semibold)
                            .color(Color::WHITE)
                            .tabular_nums()
                            .wrap(false)
                            .a11y_hidden(true),
                    ))
            };
            button = button.child(mark.enter(mark_enter()).exit(mark_exit(t)));
        }
        if let Some(f) = self.on_press {
            button = button.on_press_with(move |s, a| f(s, a));
        }
        pressable(t, button, false)
    }
}

// ---- The mark of a run ----

/// Where a run of something stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunState {
    /// Not begun.
    #[default]
    Queued,
    /// At work.
    Running,
    /// It succeeded.
    Passed,
    /// It failed.
    Failed,
    /// It was stopped.
    Cancelled,
    /// It was left out.
    Skipped,
}

impl RunState {
    /// Every state.
    pub const ALL: [RunState; 6] = [
        RunState::Queued,
        RunState::Running,
        RunState::Passed,
        RunState::Failed,
        RunState::Cancelled,
        RunState::Skipped,
    ];

    /// The tone it is drawn in.
    pub fn tone(self) -> Tone {
        match self {
            RunState::Passed => Tone::Success,
            RunState::Failed => Tone::Danger,
            RunState::Running => Tone::Warning,
            RunState::Queued | RunState::Cancelled | RunState::Skipped => Tone::Neutral,
        }
    }
}

const VIEW: f32 = 16.0;

/// The drawing of a state, `size` px square.
fn glyph<S>(cx: &Cx, key: &str, state: RunState, size: f32) -> El<S> {
    let t = cx.theme();
    let ink = tone_color(t, state.tone());
    let layer = |p: Path| {
        path(p)
            .view_box(Rect::new(0.0, 0.0, VIEW, VIEW))
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(size, size)
            .a11y_hidden(true)
    };
    let line = |p: Path, color: Color, w: f32| {
        layer(p)
            .path_stroke(color, w)
            .stroke_cap(Cap::Round)
            .stroke_join(Join::Round)
    };
    let circle = |r: f32| Path::circle(Point::new(8.0, 8.0), r);
    let mut out = el().size(size, size).shrink(0.0);
    match state {
        RunState::Queued => {
            out = out.child(line(circle(6.5), ink, 1.5).stroke_dash([2.2, 2.9]));
        }
        RunState::Running => {
            let mut arc = Path::new();
            arc.arc(
                Point::new(8.0, 8.0),
                6.5,
                6.5,
                -std::f32::consts::FRAC_PI_2,
                std::f32::consts::FRAC_PI_2 * 1.4,
            );
            let spin = el()
                .key(format!("{key}:spin"))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(size, size)
                .child(line(arc, ink, 2.0));
            let spin = if cx.reduced_motion() {
                spin
            } else {
                // A whole turn, on the renderer's clock.
                spin.enter(
                    Transition::new(Motion::linear(0.9).repeat(Repeat::Forever, false))
                        .opacity(1.0)
                        .turn(-360.0),
                )
            };
            out = out
                .child(line(circle(6.5), ink.with_alpha(0.22), 2.0))
                .child(spin)
                .child(layer(circle(2.0)).path_fill(ink));
        }
        RunState::Passed => {
            let mut check = Path::new();
            check
                .move_to(Point::new(4.8, 8.3))
                .line_to(Point::new(7.0, 10.5))
                .line_to(Point::new(11.3, 5.9));
            let fill = solid_success_fill(t);
            out = out.child(layer(circle(7.5)).path_fill(fill)).child(
                line(check, crate::look::ink_on_fill(fill), 1.7)
                    .key(format!("{key}:check"))
                    .enter(check_enter(t)),
            );
        }
        RunState::Failed => {
            let mut cross = Path::new();
            cross
                .move_to(Point::new(5.5, 5.5))
                .line_to(Point::new(10.5, 10.5))
                .move_to(Point::new(10.5, 5.5))
                .line_to(Point::new(5.5, 10.5));
            out = out.child(layer(circle(7.5)).path_fill(ink)).child(line(
                cross,
                crate::look::ink_on_fill(ink),
                1.7,
            ));
        }
        RunState::Cancelled => {
            out = out.child(line(circle(6.5), ink, 1.5)).child(
                layer(Path::rect(Rect::new(5.5, 5.5, 5.0, 5.0)))
                    .path_fill(ink)
                    .path_round_corners(1.0),
            );
        }
        RunState::Skipped => {
            let mut slash = Path::new();
            slash
                .move_to(Point::new(5.4, 10.6))
                .line_to(Point::new(10.6, 5.4));
            out = out
                .child(line(circle(6.5), ink, 1.5))
                .child(line(slash, ink, 1.5));
        }
    }
    out
}

/// The small mark of a run: queued, running, passed, failed, cancelled or skipped. One crosses
/// into the next in place.
pub struct StatusGlyph {
    key: Key,
    state: RunState,
    label: String,
    size: Option<f32>,
}

impl StatusGlyph {
    /// The mark of `state`, which tools hear as `label` ("Passed").
    pub fn new(key: impl Into<Key>, state: RunState, label: impl Into<String>) -> StatusGlyph {
        StatusGlyph {
            key: key.into(),
            state,
            label: label.into(),
            size: None,
        }
    }

    /// Its side in px, `10..=128`; by default 16 at the theme's text size.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = Some(px.clamp(10.0, 128.0));
        }
        self
    }

    /// Builds the mark.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.clone();
        let size = self.size.unwrap_or_else(|| scaled(t, 16.0));
        let mark = glyph(cx, k.as_str(), self.state, size);
        el().key(self.key)
            .role(Role::Image)
            .label(self.label)
            .size(size, size)
            .shrink(0.0)
            .child(switch_in(
                format!("{k}:{:?}", self.state),
                Travel::Icon,
                t,
                mark,
            ))
    }
}

/// The mark of a run with its word, on a wash of its tone.
pub struct StatusPill {
    key: Key,
    state: RunState,
    words: String,
}

impl StatusPill {
    /// `state`, said as `words`.
    pub fn new(key: impl Into<Key>, state: RunState, words: impl Into<String>) -> StatusPill {
        StatusPill {
            key: key.into(),
            state,
            words: words.into(),
        }
    }

    /// Builds the pill.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let tone = self.state.tone();
        let k = self.key.clone();
        let h = scaled(t, 24.0);
        let mark = glyph(cx, k.as_str(), self.state, scaled(t, 12.0));
        let pill = row()
            .key(self.key)
            .role(Role::Status)
            .label(self.words.clone())
            .h(h)
            .shrink(0.0)
            .align(weft::Align::Center)
            .gap(6.0)
            .pad_start(7.0)
            .pad_end(10.0)
            .radius(t.radii.pill)
            .clip()
            .fill(tone_tint(t, tone))
            .animate(quick(t))
            .child(switch_in(
                format!("{k}:mark:{:?}", self.state),
                Travel::Icon,
                t,
                mark,
            ))
            .child(switch_in(
                format!("{k}:words:{}", self.words),
                Travel::Swap,
                t,
                text(self.words)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(tone_ink(t, tone))
                    .wrap(false)
                    .a11y_hidden(true),
            ));
        eased_width(pill)
    }
}

// ---- New ----

/// A small "new" pill that a band of light crosses once as it comes.
pub struct NewBadge {
    key: Key,
    words: String,
}

impl NewBadge {
    /// The badge saying `words` ("New").
    pub fn new(key: impl Into<Key>, words: impl Into<String>) -> NewBadge {
        NewBadge {
            key: key.into(),
            words: words.into(),
        }
    }

    /// Builds the badge. Give it a new key to play the light again.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let fill = t.colors.accent;
        let ink = t.colors.on_accent;
        let h = scaled(t, 18.0);
        let k = self.key.clone();
        let words = text(self.words.clone())
            .key(format!("{k}:words"))
            .font_size(t.text.xs.size.min(h * 0.62))
            .weight(t.text.weight.semibold)
            .color(ink)
            .wrap(false)
            .a11y_hidden(true)
            .text_sheen(0.55, 24.0)
            .enter(
                Transition::new(Motion::linear(1.1))
                    .opacity(1.0)
                    .sweep(-0.5),
            );
        row()
            .key(self.key)
            .role(Role::Text)
            .label(self.words)
            .h(h)
            .shrink(0.0)
            .pad_xy(7.0, 0.0)
            .center()
            .radius(t.radii.pill)
            .fill(fill)
            .enter(mark_enter())
            .child(words)
    }
}
