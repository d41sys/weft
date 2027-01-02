//! What a handler can ask of the window besides changing the app's state.

use std::ops::Range;
use std::path::PathBuf;

use crate::a11y::Live;
use crate::el::{Align, AnyState, Key, downcast_mut};
use crate::files::{FileAction, OpenOptions, SaveOptions};
use crate::formats::Formats;
use crate::image::Picture;
use crate::keep::NodeId;
use crate::media::{RecordCmd, Sound, SoundCall, SoundCmd, Video, VideoCall, VideoCmd};
use crate::shell::{CredentialCall, CredentialKind, Notification, WindowRequest};
use crate::strings::Strings;
use crate::theme::{SchemeChoice, Theme};
use crate::window::{Opening, Window};
use weft_base::{Direction, Point, Size};
use weft_platform::{ClipboardItem, EditCommand, Mods, WindowId};

/// One thing a handler asked for, in the order it asked.
#[derive(Debug)]
pub(crate) enum Request {
    Focus(Key),
    Blur,
    FocusNext,
    FocusPrev,
    Scheme(SchemeChoice),
    Theme(Box<Theme>),
    Themes(Box<(Theme, Theme)>),
    ReducedMotion(bool),
    CaretBrowsing(bool),
    Direction(Direction),
    Strings(Box<Strings>),
    Formats(Box<Formats>),
    Locales(Option<Vec<String>>),
    ScrollIntoView(Key),
    GlideIntoView(Key),
    ScrollToEnd(Key),
    ScrollToRow(Key, usize, Align),
    ScrollCentre(Key),
    ScrollCentreRow(Key, usize),
    ScrollCentreInRow(Key, usize, Key),
    StopScroll(Key),
    Wheel(crate::scroll::WheelSettings),
    DoubleClick(Option<f32>),
    Pacing(weft_platform::Pacing),
    UnsteeredFps(Option<u16>),
    Copy(String),
    CopyRich(Box<ClipboardItem>),
    CopyPicture(Picture),
    FileAction(FileAction, PathBuf),
    Zoom(Key, Option<f32>),
    CopySelection { markdown: bool },
    ReplaceWord(Key, Range<usize>, String),
    Select(Key, usize, usize),
    InsertMark(Key, String, weft_edit::Mark),
    Find(String, crate::find::FindOptions),
    FindNext,
    FindPrev,
    FindClear,
    OpenPanel(String, OpenOptions),
    SavePanel(String, SaveOptions),
    OpenUrl(String),
    ShowAddress(String),
    Travel(i32),
    Share(String),
    OpenWindow(Opening),
    CloseWindow(Option<WindowId>),
    Quit,
    ShowMain,
    BringForward(WindowId),
    Badge(Option<String>),
    Title(String),
    RepresentedFile(Option<PathBuf>, bool),
    Announce(String, Live),
    Notify(Box<Notification>),
    Video(Box<crate::media::VideoCall>),
    Sound(Box<crate::media::SoundCall>),
    StopSounds,
    Record(crate::media::RecordCmd),
    NotificationPermission { request: bool },
    Credential(Box<CredentialCall>),
    LaunchAtLogin(bool),
    Window(WindowRequest),
    MinSize(Option<(f32, f32)>),
    MaxSize(Option<(f32, f32)>),
    Aspect(Option<f32>),
    CloseContextMenu,
    FieldEdit(NodeId, EditCommand),
    SelectionAction(NodeId),
    LookUp(String),
    SavePicture(Picture),
    MenuHover(Key, bool),
    MenuOpen(Key, Option<Key>),
    MenuClose(Key, bool),
    CancelPress,
    Frame,
    After(Later),
    CancelAfter(Key),
}

/// What `Act::after` asked for.
pub(crate) struct Later {
    pub name: Key,
    pub seconds: f32,
    pub run: Once,
}

/// A handler that runs once.
type Once = Box<dyn FnOnce(&mut AnyState, &mut Act)>;

impl std::fmt::Debug for Later {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Later({:?}, {} s)", self.name, self.seconds)
    }
}

/// The window, as a handler sees it: the second argument of the `_with` forms of the handlers
/// (`on_press_with`, `on_key_with`, ...), `|state: &mut State, act: &mut Act|`.
///
/// A handler cannot reach into the runtime while it runs, so what it asks for is written down
/// here and done when it returns, in the order it was asked. A request that cannot be met
/// (no element has the key, or it cannot take the focus) is dropped without a word, as a click
/// on nothing is.
///
/// ```no_run
/// use weft_core::{Cx, El, Scheme, col, text};
///
/// struct App;
///
/// fn view(_: &App, _: &Cx) -> El<App> {
///     col().child(
///         text("dark")
///             .key("dark")
///             .focusable()
///             .on_press_with(|_: &mut App, a| {
///                 a.set_scheme(Scheme::Dark);
///                 a.focus("dark");
///             }),
///     )
/// }
/// ```
#[derive(Debug)]
pub struct Act {
    requests: Vec<Request>,
    clicks: u8,
    elapsed: f32,
    rtl: bool,
    mods: Mods,
    apple: bool,
    pointer: Option<Point>,
    box_size: Option<Size>,
    kept: bool,
}

impl Default for Act {
    fn default() -> Act {
        Act::new()
    }
}

impl Act {
    pub(crate) fn new() -> Act {
        Act {
            requests: Vec::new(),
            clicks: 1,
            elapsed: 0.0,
            rtl: false,
            mods: Mods::default(),
            apple: false,
            pointer: None,
            box_size: None,
            kept: false,
        }
    }

    /// An `Act` for a timer (`El::on_interval`) that ran after `elapsed` seconds.
    pub(crate) fn timed(elapsed: f32) -> Act {
        Act {
            elapsed,
            ..Act::new()
        }
    }

    /// In an `on_interval` handler: the seconds of the runtime's clock that this run covers, the
    /// period or a whole number of periods when the window was not awake (a timer runs once for
    /// the periods it fell behind); 0 anywhere else. A timer that counts down takes this away,
    /// not the period.
    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    /// An `Act` for a handler a click ran: `clicks` presses in a row.
    pub(crate) fn clicked(clicks: u8) -> Act {
        Act {
            clicks: clicks.max(1),
            ..Act::new()
        }
    }

    /// How many presses in a row, at about the same place, the click that ran this handler
    /// was: 1 for a single click, 2 for a double click, 3 for a triple. A handler that was not
    /// run by the pointer (a key, an assistive tool, a script's `press`) counts as one. In
    /// `on_press_with` a double click runs the handler twice, the second time with 2: an
    /// element that does one thing for a click and another for two tests it there, or uses
    /// `on_double_click` for the second only.
    pub fn clicks(&self) -> u8 {
        self.clicks
    }

    /// The keys held when the click or the drag (`on_drag`) that ran this handler began (Shift
    /// and the shortcut key choose more rows of a table); none for a handler that was not run
    /// by the pointer.
    pub fn mods(&self) -> Mods {
        self.mods
    }

    /// Whether the keys follow Apple's habits here (macOS, iOS, a page on an Apple system): Enter
    /// renames where other systems press F2, Option and the arrows go through a tree where they
    /// have `*` and `+`. A runtime says so with `Runtime::set_apple_keys`; the default is no.
    pub fn apple_keys(&self) -> bool {
        self.apple
    }

    /// In an `on_pointer_move_with` handler: where the pointer is in the window, in logical
    /// px from the window's top left (the handler's own point is in the element's box). An
    /// overlay that follows the pointer is anchored here (`anchor_rect`). `None` in any other
    /// handler.
    pub fn pointer(&self) -> Option<Point> {
        self.pointer
    }

    /// In an `on_pointer_move_with` handler: the size of the box of the element whose handler
    /// runs, in logical px, so the handler's own point can be taken as a share of it (a plot
    /// that finds the sample under the pointer). `None` in any other handler.
    pub fn box_size(&self) -> Option<Size> {
        self.box_size
    }

    /// Says that the handler changed nothing the view reads (a pointer that moved within the
    /// zone it was already in), so the view does not run again for it. What the handler asked
    /// of the window is still done. Call it only when that is true: a change the view reads
    /// that is said to be none is not drawn, and the screen stays stale until something else
    /// runs the view.
    pub fn view_unchanged(&mut self) {
        self.kept = true;
    }

    /// Whether the handler that just ran said it changed nothing the view reads
    /// (`view_unchanged`), cleared for the next handler that shares this `Act`.
    pub(crate) fn take_kept(&mut self) -> bool {
        std::mem::take(&mut self.kept)
    }

    /// Runs `f` once, `seconds` from now, as a handler does. What waits under the same `name` is
    /// dropped for it, so asking at every key runs `f` once the keys have stopped: a search
    /// that waits for the person to pause, a draft that is saved when they have. The window
    /// sleeps until then, and a script's clock counts (`wait`). It runs no earlier than asked;
    /// what waits when the window closes does not run.
    ///
    /// ```
    /// use weft_core::{Cx, El, text_field};
    ///
    /// #[derive(Default)]
    /// struct App {
    ///     words: String,
    ///     searched: String,
    /// }
    ///
    /// fn view(s: &App, _: &Cx) -> El<App> {
    ///     text_field("search").value(&s.words).on_change(|s: &mut App, a, v| {
    ///         s.words = v.to_string();
    ///         a.after("search", 0.25, |s: &mut App, _| s.searched = s.words.clone());
    ///     })
    /// }
    /// ```
    pub fn after<S: 'static>(
        &mut self,
        name: impl Into<Key>,
        seconds: f32,
        f: impl FnOnce(&mut S, &mut Act) + 'static,
    ) {
        self.requests.push(Request::After(Later {
            name: name.into(),
            seconds,
            run: Box::new(move |s, a| f(downcast_mut::<S>(s), a)),
        }));
    }

    /// Drops what waits under `name` (`after`), if anything does.
    pub fn cancel_after(&mut self, name: impl Into<Key>) {
        self.requests.push(Request::CancelAfter(name.into()));
    }

    /// Notes where the pointer is in the window and the size of the box of the element told,
    /// for a pointer move handler.
    pub(crate) fn set_pointer(&mut self, at: Point, size: Size) {
        self.pointer = Some(at);
        self.box_size = Some(size);
    }

    /// Notes what a handler is run with.
    pub(crate) fn set_context(&mut self, mods: Mods, apple: bool) {
        self.mods = mods;
        self.apple = apple;
    }

    /// In a key handler: the element the handler is on is laid out right to left, so that the
    /// left arrow goes forward in it and the right arrow goes back.
    pub fn rtl(&self) -> bool {
        self.rtl
    }

    /// Notes which way the element a handler is run for is laid out.
    pub(crate) fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    pub(crate) fn into_requests(self) -> Vec<Request> {
        self.requests
    }

    /// Gives the focus to the element with this key. When the element is not there yet, or
    /// cannot take the focus yet (the handler's own change of state is what adds or enables
    /// it), the request waits for the view to run once more with that state and is tried
    /// again; if it still cannot be met it is dropped. The ring shows if the last input was
    /// a key.
    pub fn focus(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::Focus(key.into()));
    }

    /// Cancels the pending click on release. A drag handler calls this once the gesture
    /// has moved something instead of clicking it.
    pub fn cancel_press(&mut self) {
        self.requests.push(Request::CancelPress);
    }

    /// Takes the focus from whatever has it.
    pub fn blur(&mut self) {
        self.requests.push(Request::Blur);
    }

    /// Moves the focus to the next focusable element in tree order, as Tab does.
    pub fn focus_next(&mut self) {
        self.requests.push(Request::FocusNext);
    }

    /// Moves the focus to the previous focusable element in tree order, as Shift+Tab does.
    pub fn focus_prev(&mut self) {
        self.requests.push(Request::FocusPrev);
    }

    /// Light, dark, or `SchemeChoice::System` to follow the system's appearance again. An
    /// explicit light or dark holds when the system's appearance changes.
    pub fn set_scheme(&mut self, choice: impl Into<SchemeChoice>) {
        self.requests.push(Request::Scheme(choice.into()));
    }

    /// Replaces the tokens the view reads (see `Runtime::set_theme`).
    pub fn set_theme(&mut self, theme: Theme) {
        self.requests.push(Request::Theme(Box::new(theme)));
    }

    /// Gives the themes the scheme picks from, light and dark (see `Runtime::set_themes`): the
    /// view gets the one of the current scheme at once, and the other when the scheme changes,
    /// whether the app or the system changes it.
    pub fn set_themes(&mut self, light: Theme, dark: Theme) {
        self.requests.push(Request::Themes(Box::new((light, dark))));
    }

    /// Turns reduced motion on or off (see `Runtime::set_reduced_motion`). The system's
    /// setting is read when the window opens and when it changes; the last word is kept.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.requests.push(Request::ReducedMotion(reduced));
    }

    /// Turns caret browsing on or off (see `Runtime::set_caret_browsing`).
    pub fn set_caret_browsing(&mut self, on: bool) {
        self.requests.push(Request::CaretBrowsing(on));
    }

    /// Sets the direction the window is laid out in (see `Runtime::set_direction`).
    pub fn set_direction(&mut self, direction: Direction) {
        self.requests.push(Request::Direction(direction));
    }

    /// Replaces the words the toolkit says (see `Runtime::set_strings`).
    pub fn set_strings(&mut self, strings: Strings) {
        self.requests.push(Request::Strings(Box::new(strings)));
    }

    /// Chooses the languages the window is in, most wanted first, over the system's (see
    /// `Runtime::set_locale_override`); `None` follows the system again.
    pub fn set_locales(&mut self, locales: Option<Vec<String>>) {
        self.requests.push(Request::Locales(locales));
    }

    /// Replaces the functions that write numbers and dates (see `Runtime::set_formats`).
    pub fn set_formats(&mut self, formats: Formats) {
        self.requests.push(Request::Formats(Box::new(formats)));
    }

    /// Scrolls the scroll views around the element with this key as little as it takes to
    /// bring it into view, with a margin (the theme's `s2`) between it and the edge. It is done
    /// once the view has run with the handler's change of state, so it can be an element that
    /// change adds; if no element has the key then, the request is dropped. A row of a `list`
    /// that is not built has no element: use `scroll_to_row`.
    pub fn scroll_into_view(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::ScrollIntoView(key.into()));
    }

    /// `scroll_into_view` on a glide: the views ease there on the theme's gentle spring, as
    /// `scroll_center` does, instead of jumping. For a move the person asked for and watches
    /// (back to the top, the next item of a scroller); the focus walking a list keeps the jump.
    /// Under reduced motion the views go there at once. A scroll by the person, or
    /// `stop_scroll`, ends the glide where it is.
    pub fn glide_into_view(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::GlideIntoView(key.into()));
    }

    /// Scrolls the scroll view with this key to its end, and, if it sticks to its end
    /// (`stick_to_end`), makes it hold on to it again.
    pub fn scroll_to_end(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::ScrollToEnd(key.into()));
    }

    /// Scrolls the `list` with this key to its row `index`, built or not: `Align::Start` puts the
    /// top of the row at the top of the view, `Align::Center` the middle of the row in the middle
    /// of the view, `Align::End` the bottom of the row at the bottom of the view; a list cannot
    /// go past its ends, so a row near one of them lands where it can. `Align::Stretch` (the
    /// default of a box) means the least movement: a row that is built comes in by as little as
    /// it takes, with a margin (the theme's `s2`) at the edge it comes in by, and one that is not
    /// comes in at the top of the view, a margin below it, with the rows after it to read. The
    /// rows around the target are built and measured as it goes, and the row stays where it was
    /// put when they are.
    pub fn scroll_to_row(&mut self, list: impl Into<Key>, index: usize, align: Align) {
        self.requests
            .push(Request::ScrollToRow(list.into(), index, align));
    }

    /// Glides the view around the element with this key until the element is in the middle of
    /// it (along each axis the view scrolls). A view that is gliding keeps its speed. Under
    /// reduced motion the view goes there at once. A scroll by the person, or `stop_scroll`,
    /// ends the glide where it is.
    pub fn scroll_center(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::ScrollCentre(key.into()));
    }

    /// `scroll_center` for row `index` of the list with this key: a row that is not built yet is
    /// glided toward from where the list puts it, and the glide is aimed again as the rows on
    /// the way are measured, until the row is built and in the middle.
    pub fn scroll_center_row(&mut self, list: impl Into<Key>, index: usize) {
        self.requests
            .push(Request::ScrollCentreRow(list.into(), index));
    }

    /// `scroll_center` for the element with key `target` inside row `row` of the list with key
    /// `list`. When `row` is not built yet, the list glides toward it until it is built, then
    /// aims the glide at `target` inside it so `target` lands in the middle of the view. A view
    /// that is gliding keeps its speed; under reduced motion the view goes there at once.
    /// Dropped when `row` is out of bounds or `target` is not in the built row.
    pub fn scroll_center_in_row(
        &mut self,
        list: impl Into<Key>,
        row: usize,
        target: impl Into<Key>,
    ) {
        self.requests
            .push(Request::ScrollCentreInRow(list.into(), row, target.into()));
    }

    /// Stops the glide of the view around the element with this key where it is.
    pub fn stop_scroll(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::StopScroll(key.into()));
    }

    /// How the wheel scrolls in this window: how far a notch goes, and whether it glides.
    pub fn set_wheel(&mut self, settings: crate::scroll::WheelSettings) {
        self.requests.push(Request::Wheel(settings));
    }

    /// How this window paces its frames: whether they wait for the display (`Vsync`), the most
    /// frames a second for motion that nobody is steering (60 by default; `None` lets it run at
    /// the display's rate), and the most frames a second at all (`max_fps`: `None` by default,
    /// the display's top rate).
    pub fn set_pacing(&mut self, pacing: weft_platform::Pacing) {
        self.requests.push(Request::Pacing(pacing));
    }

    /// The most frames a second for motion in this window that nobody is steering (`None`: the
    /// display's rate), with the rest of its pacing left as it is.
    pub fn set_unsteered_fps(&mut self, fps: Option<u16>) {
        self.requests.push(Request::UnsteeredFps(fps));
    }

    /// The most seconds between the presses of a double click in this window; `None` follows
    /// the system's.
    pub fn set_double_click_interval(&mut self, seconds: Option<f32>) {
        self.requests.push(Request::DoubleClick(seconds));
    }

    /// Puts `text` on the clipboard as plain text. In a window that is the system's
    /// pasteboard; a runtime with no window keeps it in memory (`Runtime::clipboard`).
    pub fn copy(&mut self, text: impl Into<String>) {
        self.requests.push(Request::Copy(text.into()));
    }

    /// Puts several forms of one copy on the clipboard at once: its text, HTML, a picture, files
    /// (`ClipboardItem`). A program that pastes takes the richest form it knows; a field takes
    /// the text.
    pub fn copy_rich(&mut self, item: ClipboardItem) {
        self.requests.push(Request::CopyRich(Box::new(item)));
    }

    /// Puts `picture` on the clipboard as a picture, at its full size (not at the size it is
    /// shown): a program that pastes takes it as a PNG. Nothing is copied when the picture cannot
    /// be read or decoded. A `picture_view` copies its own with Cmd+C (Ctrl+C elsewhere).
    pub fn copy_picture(&mut self, picture: &Picture) {
        self.requests.push(Request::CopyPicture(picture.clone()));
    }

    /// Shows the file or folder at `path` in the system's file manager, selected in the folder
    /// that holds it. Does nothing where there is no file manager (a page).
    pub fn reveal_in_file_manager(&mut self, path: impl Into<PathBuf>) {
        self.requests
            .push(Request::FileAction(FileAction::Reveal, path.into()));
    }

    /// Opens the folder at `path` in the system's file manager.
    pub fn open_folder(&mut self, path: impl Into<PathBuf>) {
        self.requests
            .push(Request::FileAction(FileAction::OpenFolder, path.into()));
    }

    /// Shows the file at `path` in the system's preview: Quick Look on macOS, Sushi on a Linux
    /// desktop that has it. Does nothing where the system has none (a page).
    pub fn preview_file(&mut self, path: impl Into<PathBuf>) {
        self.requests
            .push(Request::FileAction(FileAction::Preview, path.into()));
    }

    /// Zooms the `picture_view` with this key to `scale` times the fit, about its middle.
    pub fn set_zoom(&mut self, key: impl Into<Key>, scale: f32) {
        self.requests.push(Request::Zoom(key.into(), Some(scale)));
    }

    /// Puts the `picture_view` with this key back to the fit.
    pub fn reset_zoom(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::Zoom(key.into(), None));
    }

    /// Copies the text the person has selected in the window (not in a field) to the clipboard
    /// as plain text, as Cmd+C does with no field in focus: see `selectable`. Nothing is
    /// copied when nothing is selected.
    pub fn copy_selection(&mut self) {
        self.requests
            .push(Request::CopySelection { markdown: false });
    }

    /// `copy_selection` as Markdown: the source of the Markdown blocks the selection covers.
    pub fn copy_selection_markdown(&mut self) {
        self.requests
            .push(Request::CopySelection { markdown: true });
    }

    /// Puts `text` in the place of the misspelled word `range` (bytes of the text of the field
    /// with this key, as `Runtime::misspellings` and `Runtime::misspelling_at` give them): what
    /// choosing a suggestion does. It is one change, so one undo takes it back, the caret goes
    /// after it, and `on_change` runs once. Dropped when `range` is not a misspelled word of the
    /// text as it is when the request is met.
    pub fn replace_word(
        &mut self,
        key: impl Into<Key>,
        range: Range<usize>,
        text: impl Into<String>,
    ) {
        self.requests
            .push(Request::ReplaceWord(key.into(), range, text.into()));
    }

    /// Puts the caret of the text field or area with this key at byte `at` of its text, and ends
    /// any selection there. It moves no focus: a field that has none keeps its caret where it was
    /// put for when it gets it (`focus` asks for the focus, in this handler or another, and a
    /// caret put in the same handler after `focus` holds against a field that selects all on
    /// focus). It is done once the view has run with the handler's change of state, so it can be
    /// the caret in a text that change sets (`value`): after filling a field, `set_caret(key,
    /// text.len())` puts the caret at the end, `set_caret(key, 0)` at the start. An offset past
    /// the text, or inside a letter or a cluster, is moved back to the place before it. The field
    /// shows the caret in view, scrolling to it. Dropped when no field has the key then.
    pub fn set_caret(&mut self, key: impl Into<Key>, at: usize) {
        self.requests.push(Request::Select(key.into(), at, at));
    }

    /// Selects bytes `from..to` of the text of the field with this key, with the caret at `to`
    /// (a `from` after `to` selects backwards). Like `set_caret` it moves no focus and waits for
    /// the view to have run with the handler's change of state.
    pub fn set_selection(&mut self, key: impl Into<Key>, from: usize, to: usize) {
        self.requests.push(Request::Select(key.into(), from, to));
    }

    /// Searches the selectable text for `query` (see [`RuntimeCore::find`](crate::RuntimeCore::find)):
    /// the matches are drawn, the first is brought to the middle of the view and the handler of
    /// `Runtime::on_find` is told how many there are. An empty query ends the search. It is done
    /// once the view has run with the handler's change of state.
    pub fn find(&mut self, query: impl Into<String>, options: crate::find::FindOptions) {
        self.requests.push(Request::Find(query.into(), options));
    }

    /// Makes the next match of the search the current one and shows it.
    pub fn find_next(&mut self) {
        self.requests.push(Request::FindNext);
    }

    /// Makes the match before the current one the current one and shows it.
    pub fn find_prev(&mut self) {
        self.requests.push(Request::FindPrev);
    }

    /// Ends the search: no match is drawn.
    pub fn find_clear(&mut self) {
        self.requests.push(Request::FindClear);
    }

    /// Puts `text` in the place of the selection of the field with this key as one mark: a
    /// mention, an attached file (see [`weft_edit::Mark`]; its `range` is ignored, the mark
    /// lands over `text`). The caret goes after it and one undo takes it out again. Like
    /// `set_caret` it moves no focus and waits for the view to have run with the handler's
    /// change of state; a field that cannot be changed, or whose length limit would cut `text`,
    /// ignores it. Tell the field what is typed first by changing the state, then this: a
    /// completion replaces the `@ab` that was typed with `set_selection`, then `insert_mark`.
    pub fn insert_mark(
        &mut self,
        key: impl Into<Key>,
        text: impl Into<String>,
        mark: weft_edit::Mark,
    ) {
        self.requests
            .push(Request::InsertMark(key.into(), text.into(), mark));
    }

    /// Shows the system's open panel. The answer, which is what was chosen or that the person
    /// cancelled, comes later, tagged with `tag`, to the function given to
    /// `Runtime::on_file_choice`: nothing waits for it here.
    pub fn open_panel(&mut self, tag: impl Into<String>, options: OpenOptions) {
        self.requests.push(Request::OpenPanel(tag.into(), options));
    }

    /// Shows the system's save panel; the answer comes as for `open_panel`, with the one place
    /// chosen. Nothing is written: the app writes the file.
    pub fn save_panel(&mut self, tag: impl Into<String>, options: SaveOptions) {
        self.requests.push(Request::SavePanel(tag.into(), options));
    }

    /// Opens `url` in the person's default handler for it: the browser for `https:`, the mail
    /// program for `mailto:`. An address with no scheme, with a space in it, or a `file:`
    /// address is dropped, as is one the system finds nothing to open with; nothing says so.
    pub fn open_url(&mut self, url: impl Into<String>) {
        self.requests.push(Request::OpenUrl(url.into()));
    }

    /// Opens a link of text the app did not write (a message, a model's answer): as
    /// [`Act::open_url`] for an `http:`, `https:` or `mailto:` address; any other is dropped.
    pub fn open_link(&mut self, url: &str) {
        if weft_platform::link_is_openable(url) {
            self.open_url(url);
        }
    }

    /// Makes the page's address in a browser name `name` (`#name`), so that a link to it, a
    /// reload and the browser's Back come back to what is shown now. It goes after the last one
    /// in the browser's history. `Runtime::on_address` hears of it, as of any other change.
    /// Nothing happens where there is no address (see [`page_address`](crate::page_address)).
    pub fn show_address(&mut self, name: impl Into<String>) {
        self.requests.push(Request::ShowAddress(name.into()));
    }

    /// Goes `by` places along the browser's history, -1 for Back and 1 for Forward:
    /// `Runtime::on_address` hears where it came to. Nothing happens where there is no address.
    pub fn travel(&mut self, by: i32) {
        self.requests.push(Request::Travel(by));
    }

    /// Shows the system's share sheet for `text` (on a phone; the person picks where it goes).
    /// Nothing happens on a system that has none.
    pub fn share(&mut self, text: impl Into<String>) {
        self.requests.push(Request::Share(text.into()));
    }

    /// Looks `text` up in the system's dictionary, where the system has one (a Mac's Dictionary
    /// opens on it); nothing happens where there is none.
    pub fn look_up(&mut self, text: impl Into<String>) {
        self.requests.push(Request::LookUp(text.into()));
    }

    /// Shows the system's save panel for `picture`, and writes it as a PNG to the place the
    /// person chooses; the panel starts with the picture's own name. The runtime does it: the
    /// app hears nothing, and nothing is written when the person cancels or the picture cannot be
    /// read. A file that is there is replaced only once the whole picture is written, unless its
    /// folder does not let a new file take its place: then it is written in place. A save that
    /// fails is said on standard error.
    pub fn save_picture(&mut self, picture: &Picture) {
        self.requests.push(Request::SavePicture(picture.clone()));
    }

    /// Opens `window`: it appears on the event loop of the app with its own state and view. A
    /// window that is open already is left as it is.
    pub fn open_window<T: 'static>(&mut self, window: &Window<T>) {
        self.requests.push(Request::OpenWindow(window.opening()));
    }

    /// Closes the window with this id, as if the person had closed it. An id that is not open
    /// is ignored. The app ends when the last window closes.
    pub fn close_window(&mut self, id: WindowId) {
        self.requests.push(Request::CloseWindow(Some(id)));
    }

    /// Closes the window this handler belongs to.
    pub fn close(&mut self) {
        self.requests.push(Request::CloseWindow(None));
    }

    /// Asks the application to quit: every window is closed and the run ends, whatever
    /// `Runtime::set_keep_running` said. An application that keeps running with no window ends by
    /// this and by the system's Quit item alone.
    pub fn quit(&mut self) {
        self.requests.push(Request::Quit);
    }

    /// Brings the first window forward. When it was closed and the application is running
    /// without it (`Runtime::set_keep_running`) it is opened again, as a click on the Dock icon
    /// does; when it is open it is taken out of the Dock if it was minimised, put above the
    /// other windows with the keys, and the application is made the active one if the person is
    /// in another program (see `bring_window_forward`).
    pub fn show_main_window(&mut self) {
        self.requests.push(Request::ShowMain);
    }

    /// Brings the window with this id forward, whether it is behind other windows of the
    /// app, behind the windows of other programs, or minimised to the Dock: it comes out of the
    /// Dock, goes above the others, takes the keys, and the application becomes the active one
    /// (a window that does not activate, `Window::non_activating`, leaves the application as it
    /// is, and one that takes no keys, `Window::takes_no_keys`, leaves them too). A window that
    /// is in front already is left alone. An id that is not open is ignored, except that of the
    /// first window, which is opened again if it was closed (`show_main_window`).
    pub fn bring_window_forward(&mut self, id: WindowId) {
        self.requests.push(Request::BringForward(id));
    }

    /// Puts `label` (a count, a word) on the application's Dock icon; an empty label takes it
    /// off.
    pub fn set_badge(&mut self, label: impl Into<String>) {
        let label = label.into();
        self.requests
            .push(Request::Badge((!label.is_empty()).then_some(label)));
    }

    /// Names the window this handler belongs to: the words in its title bar, and what the
    /// system's window list and switcher show. On the web it is the page's title; a system that
    /// shows no window title (a phone) keeps it and shows nothing.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.requests.push(Request::Title(title.into()));
    }

    /// Shows `path` as the file of the window this handler belongs to, and whether it has
    /// changes that are not saved: `Runtime::set_represented_file`, from a handler. macOS draws
    /// the file's icon and the edited dot in the title bar; other systems keep it and show
    /// nothing.
    pub fn set_represented_file(&mut self, path: Option<PathBuf>, edited: bool) {
        self.requests.push(Request::RepresentedFile(path, edited));
    }

    /// Tells an assistive tool `text`, as a live region would when it changed, and shows
    /// nothing: for what happened that no element says ("Message sent", "3 results"). `Live::Off`
    /// says nothing. Told only to a tool that is attached; nothing waits for one that is not.
    pub fn announce(&mut self, text: impl Into<String>, live: Live) {
        self.requests.push(Request::Announce(text.into(), live));
    }

    /// Shows a notification of the system: `id` is the app's name for it (one posted with the id
    /// of a notification that is still shown replaces it) and what `Runtime::on_notification` is
    /// told when the person clicks it. The system shows it only when the person has allowed
    /// notifications (`request_notification_permission`); the badge on the Dock icon
    /// (`set_badge`) works whatever they said.
    pub fn notify(
        &mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
    ) {
        self.notify_with(Notification::new(id, title, body));
    }

    /// `notify` for a notification with a subtitle, a payload, buttons or a field to answer in
    /// (`Notification`); the responses come to `Runtime::on_notification_event`.
    pub fn notify_with(&mut self, notification: Notification) {
        self.requests.push(Request::Notify(Box::new(notification)));
    }

    /// Reads whether the person has allowed notifications, which the system keeps. The answer
    /// comes later, to the function given to `Runtime::on_notification_permission`; nothing is
    /// shown.
    pub fn notification_permission(&mut self) {
        self.requests
            .push(Request::NotificationPermission { request: false });
    }

    /// Asks the person to allow notifications, if they were not asked (the system asks once), and
    /// tells the answer as `notification_permission` does. Nothing is posted: an app can ask
    /// when it makes sense to, and not on its first launch.
    pub fn request_notification_permission(&mut self) {
        self.requests
            .push(Request::NotificationPermission { request: true });
    }

    fn video_call(&mut self, video: &Video, cmd: VideoCmd) {
        self.requests.push(Request::Video(Box::new(VideoCall {
            video: video.clone(),
            cmd,
        })));
    }

    /// Plays `video` (opening it if no view has yet). One that had ended starts from the
    /// beginning.
    pub fn video_play(&mut self, video: &Video) {
        self.video_call(video, VideoCmd::Play);
    }

    /// Pauses `video` where it is.
    pub fn video_pause(&mut self, video: &Video) {
        self.video_call(video, VideoCmd::Pause);
    }

    /// Plays `video` if it is not playing, pauses it if it is.
    pub fn video_toggle(&mut self, video: &Video) {
        self.video_call(video, VideoCmd::Toggle);
    }

    /// Moves `video` to `seconds` from its start, kept within it. One that was playing plays on
    /// from there; one that had ended stays paused there.
    pub fn video_seek(&mut self, video: &Video, seconds: f64) {
        self.video_call(video, VideoCmd::Seek(seconds));
    }

    /// Moves `video` by `seconds` (negative goes back) from where it is.
    pub fn video_seek_by(&mut self, video: &Video, seconds: f64) {
        self.video_call(video, VideoCmd::SeekBy(seconds));
    }

    /// Plays `video` again from the start whenever it ends, or does not.
    pub fn video_set_loop(&mut self, video: &Video, looping: bool) {
        self.video_call(video, VideoCmd::Looping(looping));
    }

    /// The volume of `video`, 0 to 1. Muting is apart: the volume is what the sound returns to.
    pub fn video_set_volume(&mut self, video: &Video, volume: f32) {
        self.video_call(video, VideoCmd::Volume(volume));
    }

    /// Mutes or unmutes `video` without changing its volume.
    pub fn video_set_muted(&mut self, video: &Video, muted: bool) {
        self.video_call(video, VideoCmd::Muted(muted));
    }

    /// Toggles the muted state of `video`.
    pub fn video_toggle_muted(&mut self, video: &Video) {
        self.video_call(video, VideoCmd::ToggleMuted);
    }

    /// Chooses the caption track of `video` (an index into `VideoState::captions`), or none. A
    /// choice made while the video loads is kept until its tracks are known.
    pub fn video_caption(&mut self, video: &Video, track: Option<usize>) {
        self.video_call(video, VideoCmd::Caption(track));
    }

    /// Closes `video`: it stops and its decoder is let go. A view that shows it opens it again,
    /// at the start.
    pub fn video_close(&mut self, video: &Video) {
        self.video_call(video, VideoCmd::Close);
    }

    fn sound_call(&mut self, sound: &Sound, cmd: SoundCmd) {
        self.requests.push(Request::Sound(Box::new(SoundCall {
            sound: sound.clone(),
            cmd,
        })));
    }

    /// Opens `sound` and gets it ready, so that `sound_play` starts it with no wait: for the
    /// sounds of an interface, done when the app starts.
    pub fn sound_preload(&mut self, sound: &Sound) {
        self.sound_call(sound, SoundCmd::Preload);
    }

    /// Plays `sound` from its start; one that is sounding starts over. The first play opens it.
    pub fn sound_play(&mut self, sound: &Sound) {
        self.sound_call(sound, SoundCmd::Play);
    }

    /// Stops `sound` and goes back to its start.
    pub fn sound_stop(&mut self, sound: &Sound) {
        self.sound_call(sound, SoundCmd::Stop);
    }

    /// Stops every sound that sounds.
    pub fn sound_stop_all(&mut self) {
        self.requests.push(Request::StopSounds);
    }

    /// The volume of `sound`, 0 to 1, for what it plays from now on and what it plays now.
    pub fn sound_set_volume(&mut self, sound: &Sound, volume: f32) {
        self.sound_call(sound, SoundCmd::Volume(volume));
    }

    /// `sound` plays again from the start when it ends, until it is stopped.
    pub fn sound_set_loop(&mut self, sound: &Sound, looping: bool) {
        self.sound_call(sound, SoundCmd::Looping(looping));
    }

    /// Lets go of `sound`: it stops, and the system's player for it is closed.
    pub fn sound_release(&mut self, sound: &Sound) {
        self.sound_call(sound, SoundCmd::Release);
    }

    /// Reads what the person has allowed of the microphone and tells it as
    /// `RecordingEvent::Permission` to `Runtime::on_recording`; asks them if they were not asked
    /// (the system asks once). `record_start` asks by itself when it has to.
    pub fn request_microphone(&mut self) {
        self.requests.push(Request::Record(RecordCmd::Permission));
    }

    /// Records from the microphone, asking for the person's leave first if they were not asked.
    /// `Runtime::on_recording` hears `Started`, or `Failed` with `MediaError::Denied` when the
    /// answer was no; `Cx::recorder` has the level for a meter while it runs.
    pub fn record_start(&mut self) {
        self.requests.push(Request::Record(RecordCmd::Start));
    }

    /// Ends the recording: `RecordingEvent::Finished` brings it as the bytes of a file. A
    /// recording that still waits for the person's leave does not start.
    pub fn record_stop(&mut self) {
        self.requests.push(Request::Record(RecordCmd::Stop));
    }

    /// Keeps `secret` in the system's credential store under `service` and `account` (the
    /// keychain, the Secret Service), replacing what was there. The call is made off the main
    /// thread, and the answer comes to `Runtime::on_credential` tagged with `tag`; the store may
    /// ask the person first, and the answer says if it is locked or they refused. The secret is
    /// wiped from memory when the call is done.
    pub fn credential_set(
        &mut self,
        tag: impl Into<String>,
        service: impl Into<String>,
        account: impl Into<String>,
        secret: impl Into<weft_platform::credentials::Secret>,
    ) {
        self.credential(
            CredentialKind::Set,
            tag,
            service,
            account,
            Some(secret.into()),
        );
    }

    /// Reads the secret kept under `service` and `account`; the answer carries it (wiped when
    /// the handler returns) or says why there is none.
    pub fn credential_get(
        &mut self,
        tag: impl Into<String>,
        service: impl Into<String>,
        account: impl Into<String>,
    ) {
        self.credential(CredentialKind::Get, tag, service, account, None);
    }

    /// Removes the secret kept under `service` and `account`.
    pub fn credential_delete(
        &mut self,
        tag: impl Into<String>,
        service: impl Into<String>,
        account: impl Into<String>,
    ) {
        self.credential(CredentialKind::Delete, tag, service, account, None);
    }

    fn credential(
        &mut self,
        kind: CredentialKind,
        tag: impl Into<String>,
        service: impl Into<String>,
        account: impl Into<String>,
        secret: Option<weft_platform::credentials::Secret>,
    ) {
        self.requests
            .push(Request::Credential(Box::new(CredentialCall {
                tag: tag.into(),
                service: service.into(),
                account: account.into(),
                kind,
                secret,
                options: Default::default(),
            })));
    }

    /// Turns on or off starting the application when the person signs in (needs
    /// `Runtime::set_app_id`).
    pub fn set_launch_at_login(&mut self, on: bool) {
        self.requests.push(Request::LaunchAtLogin(on));
    }

    /// Puts the window in the Dock (the taskbar).
    pub fn minimise(&mut self) {
        self.requests.push(Request::Window(WindowRequest::Minimise));
    }

    /// Zooms the window to the size the system gives it, or takes it back.
    pub fn toggle_zoom(&mut self) {
        self.requests
            .push(Request::Window(WindowRequest::ToggleZoom));
    }

    /// Makes the window full screen, or not.
    pub fn set_full_screen(&mut self, on: bool) {
        self.requests
            .push(Request::Window(WindowRequest::FullScreen(on)));
    }

    /// Puts the window in the middle of the main screen.
    pub fn center(&mut self) {
        self.requests.push(Request::Window(WindowRequest::Center));
    }

    /// The least size the window's content may be dragged to, in logical px; `None` for none. It
    /// may change while the window runs.
    pub fn set_min_size(&mut self, size: Option<(f32, f32)>) {
        self.requests.push(Request::MinSize(size));
    }

    /// The most size the window's content may be dragged to; `None` for none.
    pub fn set_max_size(&mut self, size: Option<(f32, f32)>) {
        self.requests.push(Request::MaxSize(size));
    }

    /// The shape (width over height) the window keeps while it is resized; `None` for none.
    pub fn set_aspect(&mut self, aspect: Option<f32>) {
        self.requests.push(Request::Aspect(aspect));
    }

    /// Closes the menu the runtime opened for a text field, a link, a picture or selected text
    /// (the menu's own items use it).
    pub(crate) fn close_context_menu(&mut self) {
        self.requests.push(Request::CloseContextMenu);
    }

    /// The pointer is on the item of a menu with this key, which has a submenu or not: the item
    /// takes the focus, the submenu of another item is closed, and the submenu of this one opens
    /// when the pointer has rested (see `Motion::submenu_delay`); an open submenu the pointer is
    /// on its way to is not left for another item. A menu item calls it from its `on_hover_with`
    /// when the pointer comes onto it.
    pub fn menu_hover(&mut self, item: impl Into<Key>, has_submenu: bool) {
        self.requests
            .push(Request::MenuHover(item.into(), has_submenu));
    }

    /// Opens the submenu of the menu item with this key; from the keyboard (Right, Enter) the
    /// focus goes to `first`, the first item in it. The submenu is the overlay marked
    /// [`submenu_of`](crate::El::submenu_of) the item.
    pub fn menu_open(&mut self, item: impl Into<Key>, first: Option<Key>) {
        self.requests.push(Request::MenuOpen(item.into(), first));
    }

    /// Closes the submenu of the menu item with this key, and those inside it; with `back` the
    /// focus goes to the item (Left or Escape in the submenu).
    pub fn menu_close(&mut self, item: impl Into<Key>, back: bool) {
        self.requests.push(Request::MenuClose(item.into(), back));
    }

    /// Does an edit command to the text field with this node id (the menu's own items use it).
    pub(crate) fn field_edit(&mut self, id: NodeId, command: EditCommand) {
        self.requests.push(Request::FieldEdit(id, command));
    }

    /// Runs the `selection_action` of the element with this node id on what is selected by then
    /// (the menu's own item uses it).
    pub(crate) fn run_selection_action(&mut self, id: NodeId) {
        self.requests.push(Request::SelectionAction(id));
    }

    /// Asks for a frame to be drawn. A handler that returns already gets one; this is for a
    /// request that stands for something other than a change of state.
    pub fn request_frame(&mut self) {
        self.requests.push(Request::Frame);
    }
}
