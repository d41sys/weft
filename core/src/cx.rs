//! What a view can see of the window besides the app's state.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::dnd::DragView;
use crate::el::El;
use crate::el::Key;
use crate::field::{FieldComposition, FieldSelection};
use crate::formats::{Date, Formats};
use crate::image::{Picture, PictureKey, PictureState};
use crate::media::{RecorderState, Sound, SoundState, Video, VideoState};
use crate::runtime::Looks;
use crate::scroll::ScrollState;
use crate::strings::Strings;
use crate::theme::{Scheme, Theme};
use crate::themefile::{Tuned, Tuning};
use std::fmt::Display;
use std::sync::{Arc, LazyLock};
use weft_base::Direction;
use weft_text::{FontSystem, LayoutOptions, TextRun, TextStyle};

use crate::rich::{Families, Family};

pub(crate) const READ_SIZE: u8 = 1;
pub(crate) const READ_SCALE: u8 = 2;
pub(crate) const READ_REDUCED: u8 = 4;
pub(crate) const READ_DRAG: u8 = 8;
pub(crate) const READ_WINDOW: u8 = 16;
pub(crate) const READ_SYSTEM: u8 = 32;
pub(crate) const READ_TUNE: u8 = 64;

/// Where the focus is, as keys: the focused element's own key, and the keys of the elements
/// around it, innermost first; and whether it shows (it was reached from the keyboard).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FocusPath {
    pub focused: Option<Key>,
    pub within: Vec<Key>,
    pub visible: bool,
    /// The element the pointer holds for its drag handler (`Cx::pointer_holds`).
    pub held: Option<Key>,
}

impl FocusPath {
    fn is(&self, key: &str) -> bool {
        self.focused.as_ref().is_some_and(|k| k.as_str() == key)
    }

    fn within(&self, key: &str) -> bool {
        self.within.iter().any(|k| k.as_str() == key)
    }

    pub fn answer(&self, ask: &Ask) -> bool {
        match ask.of {
            AskOf::Is => self.is(&ask.key),
            AskOf::Within => self.within(&ask.key),
            AskOf::Visible => self.visible,
        }
    }
}

/// What a view asked about the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AskOf {
    /// Whether the element with the key has it.
    Is,
    /// Whether the element with the key, or one in it, has it.
    Within,
    /// Whether it was reached from the keyboard (the key is empty).
    Visible,
}

/// A question a view asked about the focus, and what it was told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    pub key: String,
    pub of: AskOf,
    pub answer: bool,
}

/// A step of a clock a view asked for (`Cx::phase`, `Cx::phased`), and what it was told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PhaseAsk {
    pub period: f32,
    pub step: u64,
    /// What the ask is known by, unique for the runtime's life: the token of a `phased` ask
    /// (`Phased`) that the elements drawn from it carry (`El::phased`).
    pub id: u64,
    /// Asked by `phased`: it does not wake the window while every element drawn from it is
    /// out of sight.
    pub local: bool,
    /// The ask is `local`, some element is drawn from it, and every one is out of sight, as of
    /// the last layout or scroll: its next step does not wake the window.
    pub held: bool,
}

/// The step `Cx::phased` told the view, and the ask it answers: the element drawn from the step
/// says so with `El::phased(token)`, so that whether that ask wakes the window depends on
/// where that element is and on no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phased {
    /// Which step of the clock the window is in, as `Cx::phase` tells it.
    pub step: u64,
    pub(crate) ask: u64,
}

/// A question a view asked about the selection of a field, and what it was told.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SelectionAsk {
    pub key: String,
    pub answer: Option<FieldSelection>,
}

/// A question a view asked about what an input method composes in a field, and what it was
/// told.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CompositionAsk {
    pub key: String,
    pub answer: Option<FieldComposition>,
}

/// A question a view asked about a picture, and what it was told.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PictureAsk {
    pub picture: Picture,
    pub answer: PictureState,
}

/// What the runtime knows of the videos, the sounds and the microphone, for a view to ask about.
#[derive(Clone, Debug, Default)]
pub(crate) struct MediaView {
    pub videos: Vec<(u64, VideoState)>,
    pub sounds: Vec<(u64, SoundState)>,
    pub recorder: RecorderState,
}

/// A question a view asked about media, and what it was told.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MediaAsk {
    Video(u64, VideoState),
    Caption(u64, Option<String>),
    Sound(u64, SoundState),
    Recorder(RecorderState),
}

/// A question a view asked about a scroll view, and what it was told.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScrollAsk {
    pub key: String,
    pub answer: ScrollAnswer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ScrollAnswer {
    Full(Option<ScrollState>),
    Horizontal(Option<(f32, f32)>),
}

impl ScrollAnswer {
    pub(crate) fn read(self, found: Option<&(Key, ScrollState, bool)>) -> Self {
        match self {
            Self::Full(_) => Self::Full(found.map(|(_, state, _)| *state)),
            Self::Horizontal(_) => Self::Horizontal(found.map(|(_, state, rtl)| {
                let offset = if *rtl {
                    (state.content.w - state.viewport.w - state.offset.x).max(0.0)
                } else {
                    state.offset.x
                };
                (offset, state.viewport.w)
            })),
        }
    }

    fn same_kind(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// The window as a view finds it: the theme that follows the system appearance, the size,
/// the display scale, whether motion is reduced and where the focus is. A view takes it as
/// its second argument, `fn(&State, &Cx) -> El<State>`.
///
/// The runtime runs the view again when the theme changes, and when the size, the scale or
/// reduced motion changes and the last run read it; a view that never asks for the size is
/// not run on every step of a resize. The same holds for the focus: it is run again when
/// the answer to a question the last run asked (`is_focused`, `focus_within`) is no longer
/// the same, and not when the focus moves somewhere that changes none of them. A scroll view
/// is asked about in the same way (`scroll`): the view runs again when what it was told is no
/// longer what the scroll view shows.
pub struct Cx<'a> {
    theme: &'a Theme,
    size: (f32, f32),
    scale: f32,
    reduced: bool,
    read: Cell<u8>,
    focus: FocusPath,
    asked: RefCell<Vec<Ask>>,
    scrolls: &'a [(Key, ScrollState, bool)],
    scroll_asked: RefCell<Vec<ScrollAsk>>,
    shortcuts: &'a [(String, String)],
    drag: Option<DragView>,
    drop_rejections: &'a [Key],
    selections: &'a [(Key, FieldSelection)],
    selection_asked: RefCell<Vec<SelectionAsk>>,
    compositions: &'a [(Key, FieldComposition)],
    composition_asked: RefCell<Vec<CompositionAsk>>,
    pictures: &'a [(PictureKey, PictureState)],
    picture_asked: RefCell<Vec<PictureAsk>>,
    media: Option<&'a MediaView>,
    media_asked: RefCell<Vec<MediaAsk>>,
    clock: f64,
    /// The id of the first ask of `phase` or `phased` in this run of the view.
    first_ask: u64,
    phased: RefCell<Vec<PhaseAsk>>,
    /// Where the asks of the one that builds now begin (the view, or a row of a list): `phase`
    /// shares an ask of the same period only with an ask made from there on, so every row that
    /// steps on a clock holds an ask of its own, and goes with it.
    phase_from: Cell<usize>,
    strings: &'a Strings,
    formats: &'a Formats,
    direction: Option<Direction>,
    window: (weft_platform::WindowInfo, weft_platform::Inset),
    system: weft_platform::SystemSettings,
    share_sheet: bool,
    tuning: Option<&'a Tuning>,
    looks: Option<Looks<'a>>,
    fonts: Option<FontSystem>,
}

/// The room a text takes, as [`Cx::measure_text`] gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextExtent {
    /// The widest line, px.
    pub width: f32,
    /// All the lines, px.
    pub height: f32,
    /// How many lines.
    pub lines: usize,
}

static ENGLISH: LazyLock<(Strings, Formats)> = LazyLock::new(Default::default);

/// The longest step of `phase`, `phased` and a timer, some thirty years, so that the wake for
/// the next one stays a time the clock can hold.
pub(crate) const MAX_PERIOD: f32 = 1.0e9;

impl<'a> Cx<'a> {
    /// Creates a new view context with the given theme, logical size, scale factor, and reduced-motion preference.
    pub fn new(theme: &'a Theme, size: (f32, f32), scale: f32, reduced: bool) -> Cx<'a> {
        Cx {
            theme,
            size,
            scale,
            reduced,
            read: Cell::new(0),
            focus: FocusPath::default(),
            asked: RefCell::new(Vec::new()),
            scrolls: &[],
            scroll_asked: RefCell::new(Vec::new()),
            shortcuts: &[],
            drag: None,
            drop_rejections: &[],
            selections: &[],
            selection_asked: RefCell::new(Vec::new()),
            compositions: &[],
            composition_asked: RefCell::new(Vec::new()),
            pictures: &[],
            picture_asked: RefCell::new(Vec::new()),
            media: None,
            media_asked: RefCell::new(Vec::new()),
            clock: 0.0,
            first_ask: 0,
            phased: RefCell::new(Vec::new()),
            phase_from: Cell::new(0),
            strings: &ENGLISH.0,
            formats: &ENGLISH.1,
            direction: None,
            window: Default::default(),
            system: Default::default(),
            share_sheet: false,
            tuning: None,
            looks: None,
            fonts: None,
        }
    }

    /// The values a theme file sets for the app's own code (`tune`).
    pub(crate) fn with_tuning(mut self, tuning: Option<&'a Tuning>) -> Cx<'a> {
        self.tuning = tuning;
        self
    }

    /// A number the app lets a theme file change while it runs: the value `name` has in the
    /// `[tune]` section of the file (see `Runtime::watch_theme_file`), and `default` while the
    /// file has none, or has a colour under that name. The view runs again when the file
    /// changes it.
    ///
    /// ```
    /// # use weft_core::{Cx, El, col};
    /// fn view(_: &(), cx: &Cx) -> El<()> {
    ///     col().gap(cx.tune("card.gap", 12.0))
    /// }
    /// ```
    pub fn tune(&self, name: &str, default: f32) -> f32 {
        self.mark(READ_TUNE);
        match self.tuning.and_then(|t| t.get(name)) {
            Some(Tuned::Number(n)) => *n,
            _ => default,
        }
    }

    /// A colour the app lets a theme file change while it runs: as `tune`, for colours.
    pub fn tune_color(&self, name: &str, default: weft_base::Color) -> weft_base::Color {
        self.mark(READ_TUNE);
        match self.tuning.and_then(|t| t.get(name)) {
            Some(Tuned::Color(c)) => *c,
            _ => default,
        }
    }

    /// What the system says the window is, and the room its buttons take.
    pub(crate) fn with_system(mut self, system: weft_platform::SystemSettings) -> Cx<'a> {
        self.system = system;
        self
    }

    /// Whether the system has a share sheet.
    pub(crate) fn with_share_sheet(mut self, on: bool) -> Cx<'a> {
        self.share_sheet = on;
        self
    }

    /// Whether the system has a share sheet for `Act::share` to show (a phone has one). False
    /// where a share asks for nothing to be shown, and in a runtime with no window unless it was
    /// told otherwise (`Runtime::set_share_sheet`).
    pub fn can_share(&self) -> bool {
        self.share_sheet
    }

    /// The accent colour of the system: the one the person chose in its settings, else the
    /// theme's. A theme the app made itself keeps its own, and `theme().colors.accent` is
    /// that one; this is the system's, for an app that wants to match it.
    pub fn accent(&self) -> weft_base::Color {
        self.mark(READ_SYSTEM);
        self.system
            .accent
            .map_or(self.theme.colors.accent, |[r, g, b]| {
                weft_base::Color::rgba8(r, g, b, 255)
            })
    }

    /// The person asked for more contrast (the theme's text and lines are raised to a floor for
    /// it already; this is for what a view draws on its own).
    pub fn increased_contrast(&self) -> bool {
        self.mark(READ_SYSTEM);
        self.system.more_contrast
    }

    /// The person asked for less transparency: a view that draws a translucent fill of its own
    /// draws an opaque one (boxes with a `material` or a backdrop blur are made opaque by the
    /// toolkit).
    pub fn reduce_transparency(&self) -> bool {
        self.mark(READ_SYSTEM);
        self.system.reduce_transparency
    }

    /// How much larger than usual the person asked text to be, 1 for the usual size. The theme's
    /// text sizes are scaled by it already; this is for a view that sets sizes of its own.
    pub fn text_scale(&self) -> f32 {
        self.mark(READ_SYSTEM);
        self.system.text_scale
    }

    /// The screen shows colours beyond sRGB (Display P3), where the system says. Drawing is in
    /// sRGB; this is for an app that picks pictures by it.
    pub fn wide_color(&self) -> bool {
        self.mark(READ_SYSTEM);
        self.system.wide_color
    }

    pub(crate) fn with_window(
        mut self,
        info: &weft_platform::WindowInfo,
        inset: weft_platform::Inset,
    ) -> Cx<'a> {
        self.window = (info.clone(), inset);
        self
    }

    /// What the window is as the system says: full screen, zoomed, minimised, its place and the
    /// display it is on. The view runs again when it changes.
    pub fn window(&self) -> &weft_platform::WindowInfo {
        self.mark(READ_WINDOW);
        &self.window.0
    }

    /// On a phone: the room the status bar, the cutout, the rounded corners and the gesture bar
    /// take at the window's edges, logical px. The window is the whole screen, so content that
    /// must stay clear of them is padded by this. Nothing on a desktop. The view runs again when
    /// it changes (a turn of the phone).
    pub fn safe_area(&self) -> weft_platform::Insets {
        self.mark(READ_WINDOW);
        self.window.0.safe_area
    }

    /// On a phone: the height of the soft keyboard over the window's bottom, logical px, 0 while
    /// it is not shown. Content with a text field is padded by it (or by the larger of it and
    /// `safe_area().bottom`) to stay in view. The view runs again when it changes.
    pub fn keyboard(&self) -> f32 {
        self.mark(READ_WINDOW);
        self.window.0.keyboard
    }

    /// The room the window's own buttons take over a content that runs under the title bar
    /// (`WindowOptions::full_size_content`): the leading edge the buttons reach, and the title
    /// bar's height. Nothing where the window has none (a window that does not run under its title
    /// bar, one in full screen, a system that has no buttons to leave room for). The view runs
    /// again when it changes.
    pub fn titlebar_inset(&self) -> weft_platform::Inset {
        self.mark(READ_WINDOW);
        self.window.1
    }

    /// The window's words, formats and direction.
    pub(crate) fn with_locale(
        mut self,
        strings: &'a Strings,
        formats: &'a Formats,
        direction: Option<Direction>,
    ) -> Cx<'a> {
        (self.strings, self.formats, self.direction) = (strings, formats, direction);
        self
    }

    /// The table of words the window has (`Runtime::set_strings`).
    pub fn strings(&self) -> &Strings {
        self.strings
    }

    /// The language of the window's words (a BCP 47 tag; `Strings::language`).
    pub fn language(&self) -> &str {
        self.strings.language()
    }

    /// The functions that write numbers and dates (`Runtime::set_formats`).
    pub fn formats(&self) -> &Formats {
        self.formats
    }

    /// What `key` says in the window's words.
    pub fn text<'k>(&'k self, key: &'k str) -> &'k str {
        self.strings.get(key)
    }

    /// What `key` says with each `{name}` put as `args` gives it.
    pub fn format(&self, key: &str, args: &[(&str, &dyn Display)]) -> String {
        self.strings.format(key, args)
    }

    /// The form of `key` that `count` takes, with `{count}` written by the window's number
    /// format (see `Strings::plural`).
    pub fn plural(&self, key: &str, count: f64, args: &[(&str, &dyn Display)]) -> String {
        let shown = self.formats.number(count, 0);
        let mut all: Vec<(&str, &dyn Display)> = args.to_vec();
        if !args.iter().any(|(k, _)| *k == "count") {
            all.push(("count", &shown));
        }
        self.strings.plural(key, count, &all)
    }

    /// `value` with `decimals` places, written as the window's number format says.
    pub fn number(&self, value: f64, decimals: usize) -> String {
        self.formats.number(value, decimals)
    }

    /// `date`, written as the window's date format says.
    pub fn date(&self, date: Date) -> String {
        self.formats.date(date)
    }

    /// `date` with the name of the month, as the window's language writes it.
    pub fn date_long(&self, date: Date) -> String {
        self.formats.date_long(date)
    }

    /// `fraction` as a percentage (0.5 is 50%), as the window's language writes it.
    pub fn percent(&self, fraction: f64, decimals: usize) -> String {
        self.formats.percent(fraction, decimals)
    }

    /// The items joined as the window's language does: "a, b, and c".
    pub fn list<S: AsRef<str>>(&self, items: &[S], kind: crate::ListKind) -> String {
        self.formats.list(items, kind)
    }

    /// The direction the app set for the window (`Runtime::set_direction`); `None` when it did
    /// not. An element's own `dir` can say otherwise for what is in it.
    pub fn direction(&self) -> Option<Direction> {
        self.direction
    }

    /// The chords of the app's shortcuts, by the name of each action.
    pub(crate) fn with_shortcuts(mut self, shortcuts: &'a [(String, String)]) -> Cx<'a> {
        self.shortcuts = shortcuts;
        self
    }

    /// The runtime's clock, for `phase`, and the id the first ask of this run of the view takes.
    pub(crate) fn with_clock(mut self, clock: f64, first_ask: u64) -> Cx<'a> {
        self.clock = clock;
        self.first_ask = first_ask;
        self
    }

    /// Which step of a clock that steps every `period` seconds the window is in: 0 for the
    /// first `period` seconds the runtime has run, 1 for the next, and so on. The view runs
    /// again when the step changes, and the window wakes at that moment and at no other, so
    /// what is drawn from it moves `1 / period` times a second and not at the display's rate.
    /// Under a script, `tick` moves it.
    ///
    /// This wakes the window wherever what is drawn from it is; what draws one element from the
    /// step (a spinner of eight spokes that is lit in turn) asks `phased` instead.
    pub fn phase(&self, period: f32) -> u64 {
        if !period.is_finite() {
            return 0;
        }
        let period = period.clamp(0.001, MAX_PERIOD);
        let mut asked = self.phased.borrow_mut();
        let from = self.phase_from.get().min(asked.len());
        match asked[from..]
            .iter()
            .find(|a| a.period == period && !a.local)
        {
            Some(a) => a.step,
            None => self.ask_phase(&mut asked, period, false).step,
        }
    }

    /// `phase` for what one element draws: the element says so with `El::phased(token)`, given
    /// the token this returns, and the window wakes for the next step only while an element
    /// drawn from this ask is in the window and not cut off by what clips around it (a scroll
    /// view it is scrolled out of). When one comes back into sight, the view runs again with
    /// the step of that moment. An ask that no element says it is drawn from wakes the window
    /// as `phase` does, whatever other asks of the same period do.
    pub fn phased(&self, period: f32) -> Phased {
        let period = if period.is_finite() {
            period.clamp(0.001, MAX_PERIOD)
        } else {
            MAX_PERIOD
        };
        let a = self.ask_phase(&mut self.phased.borrow_mut(), period, true);
        Phased {
            step: a.step,
            ask: a.id,
        }
    }

    fn ask_phase(&self, asked: &mut Vec<PhaseAsk>, period: f32, local: bool) -> PhaseAsk {
        let a = PhaseAsk {
            period,
            step: (self.clock / f64::from(period)).floor().max(0.0) as u64,
            id: self.first_ask + asked.len() as u64,
            local,
            held: false,
        };
        asked.push(a);
        a
    }

    /// How many asks of `phase` and `phased` were made so far.
    pub(crate) fn phased_len(&self) -> usize {
        self.phased.borrow().len()
    }

    /// What is built from here on (a row of a list) holds asks of its own: `phase` does not
    /// share one made before. Gives how many asks were made before.
    pub(crate) fn own_phases(&self) -> usize {
        let len = self.phased_len();
        self.phase_from.set(len);
        len
    }

    /// What the view asked of `phase` and `phased`.
    pub(crate) fn take_phased(&self) -> Vec<PhaseAsk> {
        std::mem::take(&mut *self.phased.borrow_mut())
    }

    /// The drag in progress, for the view to be drawn from.
    pub(crate) fn with_drag(mut self, drag: Option<DragView>) -> Cx<'a> {
        self.drag = drag;
        self
    }

    pub(crate) fn with_drop_rejections(mut self, keys: &'a [Key]) -> Self {
        self.drop_rejections = keys;
        self
    }

    /// Whether a drag from outside the window is over this element and no element there takes it.
    /// Use it to draw a refused drop differently. The view runs again when the drag moves away.
    pub fn drop_rejected(&self, key: &str) -> bool {
        self.drop_rejections.iter().any(|k| k.as_str() == key)
    }

    /// What the keyed text fields held selected when the last frame was laid out.
    pub(crate) fn with_selections(mut self, selections: &'a [(Key, FieldSelection)]) -> Cx<'a> {
        self.selections = selections;
        self
    }

    /// What input methods were composing in the keyed text fields when the last frame was laid
    /// out.
    pub(crate) fn with_compositions(
        mut self,
        compositions: &'a [(Key, FieldComposition)],
    ) -> Cx<'a> {
        self.compositions = compositions;
        self
    }

    /// The element being dragged (see `El::draggable`): what it carries, its key and the drop
    /// target under the pointer, with which half of it the pointer is in; `None` when nothing is
    /// held. A view draws an insertion line or a gap from it. The view runs again when the
    /// answer changes (a different target, another half of it), and not at every move of the
    /// pointer.
    pub fn drag(&self) -> Option<DragView> {
        self.mark(READ_DRAG);
        self.drag.clone()
    }

    /// The caret and the selection of the text field or area with this key as the last frame
    /// had them (bytes of its text); `None` when no field has the key (yet: the first run of a
    /// view sees none of its own). The view runs again when the answer changes, so what it
    /// builds from it (a list of suggestions for the word the caret is in, a count of the
    /// characters selected) follows the caret.
    pub fn selection(&self, key: &str) -> Option<FieldSelection> {
        let mut asked = self.selection_asked.borrow_mut();
        if let Some(a) = asked.iter().find(|a| a.key == key) {
            return a.answer;
        }
        let answer = self
            .selections
            .iter()
            .find(|(k, _)| k.as_str() == key)
            .map(|(_, s)| *s);
        asked.push(SelectionAsk {
            key: key.to_string(),
            answer,
        });
        answer
    }

    /// What an input method is composing in the text field or area with this key, as the last
    /// frame had it: text not in the field's text yet, shown in the place of some of it. `None`
    /// when nothing is being composed there (or no field has the key, or it is masked). The view
    /// runs again when the answer changes, so what it draws in the place of the field's text
    /// (an editor's highlighted rows) makes room for it.
    pub fn composing(&self, key: &str) -> Option<FieldComposition> {
        let mut asked = self.composition_asked.borrow_mut();
        if let Some(a) = asked.iter().find(|a| a.key == key) {
            return a.answer.clone();
        }
        let answer = self
            .compositions
            .iter()
            .find(|(k, _)| k.as_str() == key)
            .map(|(_, c)| c.clone());
        asked.push(CompositionAsk {
            key: key.to_string(),
            answer: answer.clone(),
        });
        answer
    }

    /// What the view asked about compositions in fields, and was told.
    pub(crate) fn take_composition_asked(&self) -> Vec<CompositionAsk> {
        std::mem::take(&mut *self.composition_asked.borrow_mut())
    }

    /// What the view asked about the selection of fields, and was told.
    pub(crate) fn take_selection_asked(&self) -> Vec<SelectionAsk> {
        std::mem::take(&mut *self.selection_asked.borrow_mut())
    }

    /// What the runtime knows of the pictures the views show.
    pub(crate) fn with_pictures(mut self, pictures: &'a [(PictureKey, PictureState)]) -> Cx<'a> {
        self.pictures = pictures;
        self
    }

    /// How far the decoding of `picture` has got: `Loading` until the worker is done, then its
    /// size in px, or why it could not be read. Asking sends it to be decoded, as showing it
    /// does, so a view may wait for it before it shows it. The view runs again when the answer
    /// changes, so a caption with the size, or a message for a file that is not a picture,
    /// follows. A picture that is asked about and not shown keeps only its smallest pixels once
    /// it is decoded, so asking about many files holds little memory; showing it later decodes
    /// it again at the size it is drawn.
    pub fn picture(&self, picture: &Picture) -> PictureState {
        let mut asked = self.picture_asked.borrow_mut();
        if let Some(a) = asked.iter().find(|a| a.picture.key() == picture.key()) {
            return a.answer.clone();
        }
        let answer = self
            .pictures
            .iter()
            .find(|(k, _)| k == picture.key())
            .map_or(PictureState::Loading, |(_, s)| s.clone());
        asked.push(PictureAsk {
            picture: picture.clone(),
            answer: answer.clone(),
        });
        answer
    }

    /// What the view asked about pictures, and was told.
    pub(crate) fn take_picture_asked(&self) -> Vec<PictureAsk> {
        std::mem::take(&mut *self.picture_asked.borrow_mut())
    }

    /// What the runtime knows of the videos, sounds and microphone.
    pub(crate) fn with_media(mut self, media: &'a MediaView) -> Cx<'a> {
        self.media = Some(media);
        self
    }

    /// Where `video` is: loading, paused, playing, ended or failed, its position and length, its
    /// volume and its caption tracks. A video no view has shown, and none the app has played, is
    /// `Loading`. The view runs again when the answer changes, a position by a thirtieth of a
    /// second or more, so a scrubber and a clock follow a video as it plays; a view that only
    /// shows the video and does not ask is not run again for it.
    pub fn video(&self, video: &Video) -> VideoState {
        let mut asked = self.media_asked.borrow_mut();
        if let Some(MediaAsk::Video(_, a)) = asked
            .iter()
            .find(|a| matches!(a, MediaAsk::Video(id, _) if *id == video.id))
        {
            return a.clone();
        }
        let answer = self
            .media
            .and_then(|m| m.videos.iter().find(|(id, _)| *id == video.id))
            .map_or_else(|| VideoState::loading(video), |(_, s)| s.clone());
        asked.push(MediaAsk::Video(video.id, answer.clone()));
        answer
    }

    /// The words of the caption `video` shows now, `None` between captions or while no track is
    /// chosen. The view runs again when they change, not for each frame.
    pub fn video_caption(&self, video: &Video) -> Option<String> {
        let mut asked = self.media_asked.borrow_mut();
        if let Some(MediaAsk::Caption(_, a)) = asked
            .iter()
            .find(|a| matches!(a, MediaAsk::Caption(id, _) if *id == video.id))
        {
            return a.clone();
        }
        let answer = self
            .media
            .and_then(|m| m.videos.iter().find(|(id, _)| *id == video.id))
            .and_then(|(_, s)| s.caption_text.clone());
        asked.push(MediaAsk::Caption(video.id, answer.clone()));
        answer
    }

    /// What `sound` is doing. The view runs again when it starts, stops or ends.
    pub fn sound(&self, sound: &Sound) -> SoundState {
        let mut asked = self.media_asked.borrow_mut();
        if let Some(MediaAsk::Sound(_, a)) = asked
            .iter()
            .find(|a| matches!(a, MediaAsk::Sound(id, _) if *id == sound.id))
        {
            return a.clone();
        }
        let answer = self
            .media
            .and_then(|m| m.sounds.iter().find(|(id, _)| *id == sound.id))
            .map_or_else(
                || SoundState {
                    phase: crate::media::SoundPhase::Idle,
                    position: 0.0,
                    duration: None,
                    volume: 1.0,
                    looping: false,
                    error: None,
                },
                |(_, s)| s.clone(),
            );
        asked.push(MediaAsk::Sound(sound.id, answer.clone()));
        answer
    }

    /// The microphone: whether the person allowed it, whether a recording runs, how loud it is
    /// (0 to 1) and for how long it has run. The view runs again as the level and the time move
    /// while a recording runs.
    pub fn recorder(&self) -> RecorderState {
        let mut asked = self.media_asked.borrow_mut();
        if let Some(MediaAsk::Recorder(a)) =
            asked.iter().find(|a| matches!(a, MediaAsk::Recorder(_)))
        {
            return a.clone();
        }
        let answer = self.media.map(|m| m.recorder.clone()).unwrap_or_default();
        asked.push(MediaAsk::Recorder(answer.clone()));
        answer
    }

    /// What the view asked about media, and was told.
    pub(crate) fn take_media_asked(&self) -> Vec<MediaAsk> {
        std::mem::take(&mut *self.media_asked.borrow_mut())
    }

    /// The chord of the shortcut named `id` in the app's `Shortcuts` (`Runtime::set_shortcuts`),
    /// written as a menu shows it (`⌘K`); `None` when the table has no such name. A menu item
    /// shows it in its right column.
    pub fn shortcut(&self, id: &str) -> Option<&str> {
        self.shortcuts
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, chord)| chord.as_str())
    }

    /// What the scroll views of the last frame showed, by key.
    pub(crate) fn with_scrolls(mut self, scrolls: &'a [(Key, ScrollState, bool)]) -> Cx<'a> {
        self.scrolls = scrolls;
        self
    }

    pub(crate) fn with_fonts(mut self, fonts: FontSystem) -> Cx<'a> {
        self.fonts = Some(fonts);
        self
    }

    /// The room `text` takes set in `family` at `size` px and `weight`: on one line, or broken
    /// into lines at `max_width`. It is shaped with the fonts the window draws with, so a view
    /// can place letters along a curve or pick a size that fits. Shaping is cached; a `Cx`
    /// made by hand (`Cx::new`) has no window and makes fonts of its own.
    pub fn measure_text(
        &self,
        text: &str,
        size: f32,
        weight: u16,
        family: Family,
        max_width: Option<f32>,
    ) -> TextExtent {
        let size = if size.is_finite() {
            size.clamp(0.0, 4096.0)
        } else {
            0.0
        };
        if size <= 0.0 {
            return TextExtent::default();
        }
        let style = TextStyle {
            families: Arc::new(vec![
                Families::of(&self.theme.text).list(family).to_string(),
            ]),
            size,
            weight,
            ..TextStyle::default()
        };
        let runs = [TextRun {
            range: 0..text.len(),
            style,
        }];
        let options = LayoutOptions {
            max_width: max_width.filter(|w| w.is_finite()),
            ..LayoutOptions::default()
        };
        let layout = self
            .fonts
            .clone()
            .unwrap_or_default()
            .layout(text, &runs, &options);
        TextExtent {
            width: layout.size.w,
            height: layout.size.h,
            lines: layout.lines.len(),
        }
    }

    pub(crate) fn with_looks(mut self, looks: Looks<'a>) -> Cx<'a> {
        self.looks = Some(looks);
        self
    }

    pub(crate) fn with_focus(mut self, focus: FocusPath) -> Cx<'a> {
        self.focus = focus;
        self
    }

    /// Light or dark.
    pub fn scheme(&self) -> Scheme {
        self.theme.scheme
    }

    /// Whether the active color scheme is dark.
    pub fn is_dark(&self) -> bool {
        self.theme.scheme.is_dark()
    }

    /// The tokens of the look: colours, spacing, radii, type, motion and shadows.
    pub fn theme(&self) -> &Theme {
        self.theme
    }

    /// The app's theme for `scheme`, with the person's contrast and size of text in it, whichever
    /// scheme the window is in: a part of a light window that is always dark takes
    /// `cx.theme_for(Scheme::Dark)`. It is [`Cx::theme`] when that is of the scheme already.
    pub fn theme_for(&self, scheme: Scheme) -> Theme {
        if self.theme.scheme == scheme {
            return self.theme.clone();
        }
        self.looks
            .map_or_else(|| Theme::for_scheme(scheme), |l| l.theme_for(scheme))
    }

    /// A part of the view with a theme of its own: `build` gets a [`Cx`] whose [`Cx::theme`] is
    /// `theme`, and everything it makes is drawn with it, the kit's parts, the rows of a list, the
    /// overlays it opens, and what the runtime draws itself (the selection, the focus ring, the
    /// scroll bars, the tooltips).
    ///
    /// ```
    /// # use std::rc::Rc;
    /// # use weft_core::{Cx, Density, El, col};
    /// fn tools<S>(cx: &Cx) -> El<S> {
    ///     let dense = Rc::new(cx.theme().clone().with_density(Density::Compact));
    ///     cx.themed(&dense, |cx| col().gap(cx.theme().spacing.s2))
    /// }
    /// ```
    ///
    /// Start from `theme().clone()` or [`Cx::theme_for`], so that the person's contrast and size of
    /// text hold in the part too. The window behind it is still the window's: a part in another
    /// scheme fills itself with its `colors.page`.
    pub fn themed<S>(&self, theme: &Rc<Theme>, build: impl FnOnce(&Cx) -> El<S>) -> El<S> {
        self.with_theme(theme, build).with_theme_of(theme)
    }

    /// Runs `f` with this context under another theme. What it asks (`is_focused`, `scroll`,
    /// `phase`) is asked of this one.
    pub(crate) fn with_theme<R>(&self, theme: &Theme, f: impl FnOnce(&Cx) -> R) -> R {
        let inner = Cx {
            theme,
            size: self.size,
            scale: self.scale,
            reduced: self.reduced,
            read: self.read.clone(),
            focus: self.focus.clone(),
            asked: RefCell::new(self.asked.take()),
            scrolls: self.scrolls,
            scroll_asked: RefCell::new(self.scroll_asked.take()),
            shortcuts: self.shortcuts,
            drag: self.drag.clone(),
            drop_rejections: self.drop_rejections,
            selections: self.selections,
            selection_asked: RefCell::new(self.selection_asked.take()),
            compositions: self.compositions,
            composition_asked: RefCell::new(self.composition_asked.take()),
            pictures: self.pictures,
            picture_asked: RefCell::new(self.picture_asked.take()),
            media: self.media,
            media_asked: RefCell::new(self.media_asked.take()),
            clock: self.clock,
            first_ask: self.first_ask,
            phased: RefCell::new(self.phased.take()),
            phase_from: self.phase_from.clone(),
            strings: self.strings,
            formats: self.formats,
            direction: self.direction,
            window: self.window.clone(),
            system: self.system,
            share_sheet: self.share_sheet,
            tuning: self.tuning,
            looks: self.looks,
            fonts: self.fonts.clone(),
        };
        let out = f(&inner);
        self.read.set(inner.read.get());
        self.phase_from.set(inner.phase_from.get());
        self.asked.replace(inner.asked.take());
        self.scroll_asked.replace(inner.scroll_asked.take());
        self.selection_asked.replace(inner.selection_asked.take());
        self.composition_asked
            .replace(inner.composition_asked.take());
        self.picture_asked.replace(inner.picture_asked.take());
        self.media_asked.replace(inner.media_asked.take());
        self.phased.replace(inner.phased.take());
        out
    }

    /// The window's logical size in px.
    pub fn size(&self) -> (f32, f32) {
        self.mark(READ_SIZE);
        self.size
    }

    /// Physical px per logical px.
    pub fn scale(&self) -> f32 {
        self.mark(READ_SCALE);
        self.scale
    }

    /// Whether the person asked for less movement (see `Runtime::set_reduced_motion`).
    pub fn reduced_motion(&self) -> bool {
        self.mark(READ_REDUCED);
        self.reduced
    }

    /// Whether the element with this key has the focus. A view can use it to style a box
    /// while its field is being typed in.
    pub fn is_focused(&self, key: &str) -> bool {
        self.ask(key, AskOf::Is)
    }

    /// Whether the pointer holds the element with this key: the button went down on it, for
    /// its drag handler, and is still down. An element that went away in the middle of that is
    /// not held when it comes back. The view does not run again just because this changed: ask
    /// it with state that the drag changes.
    pub fn pointer_holds(&self, key: &str) -> bool {
        self.focus.held.as_ref().is_some_and(|k| k.as_str() == key)
    }

    /// Whether the element with this key has the focus or holds an element that has it.
    pub fn focus_within(&self, key: &str) -> bool {
        self.ask(key, AskOf::Within)
    }

    /// Whether the focus, wherever it is, was reached from the keyboard (Tab, an arrow, a
    /// shortcut) rather than by a press, and no text has been typed into it since: the web's
    /// `:focus-visible`, minus the ring while typing, where the caret shows the place. A control
    /// that draws its own focus ring asks it with [`Cx::focus_within`], to show the ring only to
    /// a person who moves by keys. The view runs again when it changes.
    pub fn focus_visible(&self) -> bool {
        self.ask("", AskOf::Visible)
    }

    /// What the scroll view with this key showed when the last frame was laid out: where it is,
    /// the size of its content and its view, and whether it is at its end. `None` when no
    /// scroll view has the key (yet: the first run of a view sees none of its own). The view
    /// runs again when the answer changes, so what it builds from it follows the scrolling.
    pub fn scroll(&self, key: &str) -> Option<ScrollState> {
        match self.ask_scroll(key, ScrollAnswer::Full(None)) {
            ScrollAnswer::Full(state) => state,
            _ => unreachable!(),
        }
    }

    /// The horizontal offset from the leading edge and the viewport width, in logical pixels.
    /// Unlike `scroll`, this only rebuilds the view when these horizontal values change.
    pub fn horizontal_viewport(&self, key: &str) -> Option<(f32, f32)> {
        match self.ask_scroll(key, ScrollAnswer::Horizontal(None)) {
            ScrollAnswer::Horizontal(viewport) => viewport,
            _ => unreachable!(),
        }
    }

    fn ask_scroll(&self, key: &str, kind: ScrollAnswer) -> ScrollAnswer {
        let mut asked = self.scroll_asked.borrow_mut();
        if let Some(a) = asked
            .iter()
            .find(|a| a.key == key && a.answer.same_kind(kind))
        {
            return a.answer;
        }
        let answer = kind.read(self.scrolls.iter().find(|(k, ..)| k.as_str() == key));
        asked.push(ScrollAsk {
            key: key.to_string(),
            answer,
        });
        answer
    }

    fn ask(&self, key: &str, of: AskOf) -> bool {
        let mut asked = self.asked.borrow_mut();
        if let Some(a) = asked.iter().find(|a| a.of == of && a.key == key) {
            return a.answer;
        }
        let mut ask = Ask {
            key: key.to_string(),
            of,
            answer: false,
        };
        ask.answer = self.focus.answer(&ask);
        let answer = ask.answer;
        asked.push(ask);
        answer
    }

    fn mark(&self, bit: u8) {
        self.read.set(self.read.get() | bit);
    }

    pub(crate) fn reads(&self) -> u8 {
        self.read.get()
    }

    /// What the view asked about the scroll views, and was told.
    pub(crate) fn take_scroll_asked(&self) -> Vec<ScrollAsk> {
        std::mem::take(&mut *self.scroll_asked.borrow_mut())
    }

    /// What the view asked about the focus, and was told.
    pub(crate) fn take_asked(&self) -> Vec<Ask> {
        std::mem::take(&mut *self.asked.borrow_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_ignores_non_finite_periods_and_clamps_finite_extremes() {
        let theme = Theme::light();
        let cx = Cx::new(&theme, (100.0, 100.0), 1.0, false).with_clock(1.0, 0);

        assert_eq!(cx.phase(f32::NAN), 0);
        assert_eq!(cx.phase(f32::INFINITY), 0);
        assert_eq!(cx.phase(f32::NEG_INFINITY), 0);
        assert!(
            cx.take_phased().is_empty(),
            "non-finite periods must not schedule wakes"
        );

        let steps = |cx: &Cx| -> Vec<(f32, u64)> {
            cx.take_phased()
                .iter()
                .map(|a| (a.period, a.step))
                .collect()
        };
        assert_eq!(cx.phase(f32::MAX), 0);
        let extreme = steps(&cx);
        assert_eq!(extreme, [(MAX_PERIOD, 0)]);
        let _ = std::time::Duration::from_secs_f32(extreme[0].0);

        let expected_min = (1.0 / f64::from(0.001_f32)).floor() as u64;
        assert_eq!(cx.phase(0.0), expected_min);
        assert_eq!(cx.phase(-1.0), expected_min);
        assert_eq!(steps(&cx), [(0.001, expected_min)]);

        // An element's own clock wakes at the longest period for a period that is no number.
        for bad in [f32::NAN, f32::INFINITY, f32::MAX] {
            assert_eq!(cx.phased(bad).step, 0);
        }
        assert!(steps(&cx).iter().all(|&(p, _)| p == MAX_PERIOD));
    }
}
