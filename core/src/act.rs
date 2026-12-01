//! What a handler can ask of the window besides changing the app's state.

use std::ops::Range;

use crate::el::Key;
use crate::files::{OpenOptions, SaveOptions};
use crate::theme::{SchemeChoice, Theme};
use weft_platform::ClipboardItem;

/// One thing a handler asked for, in the order it asked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Request {
    Focus(Key),
    Blur,
    FocusNext,
    FocusPrev,
    Scheme(SchemeChoice),
    Theme(Box<Theme>),
    ReducedMotion(bool),
    ScrollIntoView(Key),
    ScrollToEnd(Key),
    ScrollToRow(Key, usize),
    Copy(String),
    CopyRich(Box<ClipboardItem>),
    CopySelection { markdown: bool },
    ReplaceWord(Key, Range<usize>, String),
    OpenPanel(String, OpenOptions),
    SavePanel(String, SaveOptions),
    OpenUrl(String),
    Frame,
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
/// use weft::{Cx, El, Scheme, col, text};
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
#[derive(Debug, Default)]
pub struct Act {
    requests: Vec<Request>,
}

impl Act {
    pub(crate) fn new() -> Act {
        Act::default()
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

    /// Turns reduced motion on or off (see `Runtime::set_reduced_motion`). The system's
    /// setting is read when the window opens and when it changes; the last word is kept.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.requests.push(Request::ReducedMotion(reduced));
    }

    /// Scrolls the scroll views around the element with this key as little as it takes to
    /// bring it into view, with a margin (the theme's `s2`) between it and the edge. It is done
    /// once the view has run with the handler's change of state, so it can be an element that
    /// change adds; if no element has the key then, the request is dropped. A row of a `list`
    /// that is not built has no element: use `scroll_to_row`.
    pub fn scroll_into_view(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::ScrollIntoView(key.into()));
    }

    /// Scrolls the scroll view with this key to its end, and, if it sticks to its end
    /// (`stick_to_end`), makes it hold on to it again.
    pub fn scroll_to_end(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::ScrollToEnd(key.into()));
    }

    /// Scrolls the `list` with this key so that its row `index` is in view, built or not. A row
    /// that is built comes in by as little movement as it takes; one that is not comes in at the
    /// top of the view (a margin below it), with the rows after it to read. The rows around it
    /// are built and measured as it goes, and the row stays in view when they are.
    pub fn scroll_to_row(&mut self, list: impl Into<Key>, index: usize) {
        self.requests.push(Request::ScrollToRow(list.into(), index));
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

    /// Asks for a frame to be drawn. A handler that returns already gets one; this is for a
    /// request that stands for something other than a change of state.
    pub fn request_frame(&mut self) {
        self.requests.push(Request::Frame);
    }
}
