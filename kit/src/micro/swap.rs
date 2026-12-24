//! Buttons whose picture changes in place: [`IconSwapButton`] (with its presets for play and
//! pause, lock, sound, expand, fullscreen and bookmark), [`SortButton`] and [`RefreshButton`].

use std::rc::Rc;
use std::sync::LazyLock;

use weft::motion::Motion;
use weft::{Act, Builtin, Color, Cx, El, Icon, Key, el, icon, row, text};

use super::{Cross, face_button, faces};
use crate::button::{ButtonSize, ButtonVariant, skin};
use crate::choice::Tone;
use crate::look::{Action, Handler, slip_spring, tone_ink};

/// Seconds one turn of a [`RefreshButton`] takes.
const TURN: f32 = 0.8;

/// A filled drawing on the built-in icons' grid.
fn filled(name: &str, d: &str) -> Icon {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><g transform=\"translate(1.2 1.2) scale(0.9)\"><path fill=\"#000\" stroke=\"#000\" stroke-linejoin=\"round\" stroke-width=\"1.5\" d=\"{d}\"/></g></svg>"
    );
    Icon::from_svg(name, &svg).expect("the drawing is valid SVG")
}

pub(super) fn filled_heart() -> Icon {
    static ICON: LazyLock<Icon> = LazyLock::new(|| {
        filled(
            "heart-filled",
            "M12 20C12 20 3 15.2 3 9.2C3 6.3 5.2 4 8 4C9.7 4 11.2 4.9 12 6.3C12.8 4.9 14.3 4 16 4C18.8 4 21 6.3 21 9.2C21 15.2 12 20 12 20Z",
        )
    });
    ICON.clone()
}

fn filled_bookmark() -> Icon {
    static ICON: LazyLock<Icon> = LazyLock::new(|| {
        filled(
            "bookmark-filled",
            "M6 5C6 3.9 6.9 3 8 3H16C17.1 3 18 3.9 18 5V21L12 17L6 21Z",
        )
    });
    ICON.clone()
}

/// A square button with two or more pictures that cross in one place: the old one shrinks out
/// of focus as the new one grows in. It is named by the words of the picture it shows (play,
/// then pause), or, with [`IconSwapButton::toggle`], keeps one name and tells tools whether it
/// is on.
pub struct IconSwapButton<S> {
    key: Key,
    faces: Vec<(Icon, String)>,
    index: usize,
    name: Option<String>,
    variant: ButtonVariant,
    size: ButtonSize,
    lit: Option<Tone>,
    disabled: bool,
    change: Option<Handler<S, usize>>,
}

impl<S: 'static> IconSwapButton<S> {
    /// A button showing face `index` of `faces`, each a picture and the words of what a press
    /// on it does. A press asks for the next one.
    pub fn new(
        key: impl Into<Key>,
        faces: impl IntoIterator<Item = (Icon, String)>,
        index: usize,
    ) -> IconSwapButton<S> {
        let faces: Vec<_> = faces.into_iter().collect();
        IconSwapButton {
            key: key.into(),
            index: index.min(faces.len().saturating_sub(1)),
            faces,
            name: None,
            variant: ButtonVariant::Ghost,
            size: ButtonSize::Medium,
            lit: None,
            disabled: false,
            change: None,
        }
    }

    fn pair(
        key: impl Into<Key>,
        off: (Icon, String),
        on: (Icon, String),
        is_on: bool,
    ) -> IconSwapButton<S> {
        IconSwapButton::new(key, [off, on], usize::from(is_on))
    }

    /// Play, or pause while `playing`.
    pub fn play_pause(
        key: impl Into<Key>,
        play: impl Into<String>,
        pause: impl Into<String>,
        playing: bool,
    ) -> IconSwapButton<S> {
        Self::pair(
            key,
            (Builtin::Play.into(), play.into()),
            (Builtin::Pause.into(), pause.into()),
            playing,
        )
    }

    /// An open lock that locks, or a closed one that unlocks while `locked`.
    pub fn lock(
        key: impl Into<Key>,
        lock: impl Into<String>,
        unlock: impl Into<String>,
        locked: bool,
    ) -> IconSwapButton<S> {
        Self::pair(
            key,
            (Builtin::Unlock.into(), lock.into()),
            (Builtin::Lock.into(), unlock.into()),
            locked,
        )
    }

    /// Sound that mutes, or silence that unmutes while `muted`.
    pub fn sound(
        key: impl Into<Key>,
        mute: impl Into<String>,
        unmute: impl Into<String>,
        muted: bool,
    ) -> IconSwapButton<S> {
        Self::pair(
            key,
            (Builtin::Volume.into(), mute.into()),
            (Builtin::VolumeOff.into(), unmute.into()),
            muted,
        )
    }

    /// A chevron that expands, or collapses while `expanded`.
    pub fn expand(
        key: impl Into<Key>,
        expand: impl Into<String>,
        collapse: impl Into<String>,
        expanded: bool,
    ) -> IconSwapButton<S> {
        Self::pair(
            key,
            (Builtin::ChevronDown.into(), expand.into()),
            (Builtin::ChevronUp.into(), collapse.into()),
            expanded,
        )
    }

    /// Into the whole screen, or out of it while `on`.
    pub fn fullscreen(
        key: impl Into<Key>,
        enter: impl Into<String>,
        exit: impl Into<String>,
        on: bool,
    ) -> IconSwapButton<S> {
        Self::pair(
            key,
            (Builtin::Expand.into(), enter.into()),
            (Builtin::Shrink.into(), exit.into()),
            on,
        )
    }

    /// A bookmark that fills when `saved`, named `name` either way.
    pub fn bookmark(
        key: impl Into<Key>,
        name: impl Into<String>,
        saved: bool,
    ) -> IconSwapButton<S> {
        let name = name.into();
        Self::pair(
            key,
            (Builtin::Bookmark.into(), name.clone()),
            (filled_bookmark(), name.clone()),
            saved,
        )
        .toggle(name)
        .lit(Tone::Accent)
    }

    /// Makes it a toggle named `name` whatever it shows, on for every face but the first.
    pub fn toggle(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Draws every face but the first in a tone.
    pub fn lit(mut self, tone: Tone) -> Self {
        self.lit = Some(tone);
        self
    }

    /// The button's look.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The button's size, which is also its width.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Dims it and takes no presses.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs with the face a press asks for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = self.size;
        let ink = skin(t, self.variant, false).ink;
        let glyph = size.glyph();
        let count = self.faces.len();
        let k = self.key.as_str().to_string();
        let name = self.name.clone().unwrap_or_else(|| {
            self.faces
                .get(self.index)
                .map_or_else(String::new, |f| f.1.clone())
        });
        let pictures = self
            .faces
            .into_iter()
            .enumerate()
            .map(|(i, (g, _))| {
                let ink = match self.lit {
                    Some(tone) if i > 0 => tone_ink(t, tone),
                    _ => ink,
                };
                icon(g).size(glyph).color(ink).el()
            })
            .collect();
        let slot = faces(&k, cx, glyph, self.index, Cross::Glyph, 0.0, pictures);
        let (index, change) = (self.index, self.change);
        let press: Option<Action<S>> = change.map(|f| {
            Rc::new(move |s: &mut S, a: &mut Act| f(s, a, (index + 1) % count.max(1))) as Action<S>
        });
        let mut b = face_button(
            cx,
            self.key,
            name,
            self.variant,
            size,
            self.disabled,
            slot,
            press,
        )
        .pad_xy(0.0, 0.0)
        .w(size.resolved_height(cx.theme()));
        if self.name.is_some() {
            b = b.checked(self.index > 0);
        }
        b
    }
}

/// How something is sorted by a [`SortButton`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortState {
    /// Not by this.
    #[default]
    None,
    /// Smallest or first at the top.
    Ascending,
    /// Largest or last at the top.
    Descending,
}

impl SortState {
    /// The state a press asks for: none, then ascending, then descending, then none again.
    pub fn next(self) -> SortState {
        match self {
            SortState::None => SortState::Ascending,
            SortState::Ascending => SortState::Descending,
            SortState::Descending => SortState::None,
        }
    }
}

/// What tools say of a [`SortButton`]'s state.
#[derive(Clone, Debug)]
pub struct SortLabels {
    /// "Not sorted".
    pub none: String,
    /// "Ascending".
    pub ascending: String,
    /// "Descending".
    pub descending: String,
}

/// A button that sorts by one thing: its words and an arrow that shows none, up or down.
pub struct SortButton<S> {
    key: Key,
    label: String,
    state: SortState,
    labels: SortLabels,
    size: ButtonSize,
    change: Option<Handler<S, SortState>>,
}

impl<S: 'static> SortButton<S> {
    /// A button named `label`, sorted as `state` says.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        state: SortState,
        labels: SortLabels,
    ) -> SortButton<S> {
        SortButton {
            key: key.into(),
            label: label.into(),
            state,
            labels,
            size: ButtonSize::Compact,
            change: None,
        }
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs with the state a press asks for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, SortState) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = self.size;
        let k = self.key.as_str().to_string();
        let state = self.state;
        let sorted = state != SortState::None;
        let ink: Color = if sorted {
            t.colors.text_strong
        } else {
            t.colors.text_muted
        };
        let glyph = size.glyph();
        let arrow = icon(Builtin::ArrowUp)
            .size(glyph)
            .color(tone_ink(t, Tone::Accent))
            .el()
            .key(format!("{k}:arrow"))
            .rotate(if state == SortState::Descending {
                180.0
            } else {
                0.0
            })
            .animate(slip_spring());
        let both = icon(Builtin::ChevronsUpDown)
            .size(glyph)
            .color(t.colors.text_faint)
            .el();
        let mark = faces(
            &format!("{k}:mark"),
            cx,
            glyph,
            usize::from(sorted),
            Cross::Glyph,
            0.0,
            vec![both, arrow],
        );
        let line = size.line(t).max(glyph);
        let face = row()
            .h(line)
            .center()
            .gap(size.gap(t))
            .child(
                text(self.label.clone())
                    .font_size(size.text(t))
                    .weight(t.text.weight.medium)
                    .color(ink)
                    .wrap(false),
            )
            .child(el().size(glyph, glyph).child(mark));
        let change = self.change;
        let next = state.next();
        let press: Option<Action<S>> =
            change.map(|f| Rc::new(move |s: &mut S, a: &mut Act| f(s, a, next)) as Action<S>);
        let said = match state {
            SortState::None => self.labels.none,
            SortState::Ascending => self.labels.ascending,
            SortState::Descending => self.labels.descending,
        };
        face_button(
            cx,
            self.key,
            self.label,
            ButtonVariant::Ghost,
            size,
            false,
            face,
            press,
        )
        .value_text(said)
    }
}

/// How far a [`RefreshButton`]'s picture has turned, in whole turns. Keep one in the state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpinModel {
    turns: u32,
}

impl SpinModel {
    /// Whole turns asked for so far.
    pub fn turns(&self) -> u32 {
        self.turns
    }
}

/// An icon button that turns while what it refreshes is busy, and always finishes its turn: a
/// quick refresh still turns once, and a long one stops at the end of a round.
pub struct RefreshButton<S> {
    key: Key,
    label: String,
    busy: bool,
    model: SpinModel,
    get: fn(&mut S) -> &mut SpinModel,
    variant: ButtonVariant,
    size: ButtonSize,
    refresh: Option<Action<S>>,
}

impl<S: 'static> RefreshButton<S> {
    /// A button named `label`, `busy` while the app refreshes, bound to the model `get` finds.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        busy: bool,
        model: &SpinModel,
        get: fn(&mut S) -> &mut SpinModel,
    ) -> RefreshButton<S> {
        RefreshButton {
            key: key.into(),
            label: label.into(),
            busy,
            model: *model,
            get,
            variant: ButtonVariant::Ghost,
            size: ButtonSize::Medium,
            refresh: None,
        }
    }

    /// The button's look.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs when it is pressed while not busy.
    pub fn on_refresh(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.refresh = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = self.size;
        let k = self.key.as_str().to_string();
        let ink = skin(t, self.variant, false).ink;
        let glyph = el().size(size.glyph(), size.glyph()).child(
            icon(Builtin::Refresh)
                .size(size.glyph())
                .color(ink)
                .el()
                .key(format!("{k}:glyph"))
                .rotate(self.model.turns as f32 * 360.0)
                .animate(Motion::linear(TURN))
                .opacity(if self.busy && cx.reduced_motion() {
                    0.45
                } else {
                    1.0
                }),
        );
        let (get, refresh) = (self.get, self.refresh);
        let press: Option<Action<S>> = (!self.busy).then(|| {
            Rc::new(move |s: &mut S, a: &mut Act| {
                get(s).turns = get(s).turns.wrapping_add(1);
                if let Some(f) = &refresh {
                    f(s, a);
                }
            }) as Action<S>
        });
        let mut b = face_button(
            cx,
            self.key,
            self.label,
            self.variant,
            size,
            false,
            glyph,
            press,
        )
        .pad_xy(0.0, 0.0)
        .w(size.resolved_height(cx.theme()))
        .busy(self.busy);
        if self.busy {
            // One more round is asked for as each one ends.
            b = b.on_interval(TURN, move |s| get(s).turns = get(s).turns.wrapping_add(1));
        }
        b
    }
}
