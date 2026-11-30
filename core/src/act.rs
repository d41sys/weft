//! What a handler can ask of the window besides changing the app's state.

use crate::el::Key;
use crate::theme::{SchemeChoice, Theme};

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
    Copy(String),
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

    /// Asks for the element with this key to be scrolled into view. Nothing scrolls yet:
    /// the request is kept (the latest one) for the scroll views of phase 1 and can be read
    /// with `Runtime::scroll_request`.
    pub fn scroll_into_view(&mut self, key: impl Into<Key>) {
        self.requests.push(Request::ScrollIntoView(key.into()));
    }

    /// Puts `text` on the clipboard as plain text. In a window that is the system's
    /// pasteboard; a runtime with no window keeps it in memory (`Runtime::clipboard`).
    pub fn copy(&mut self, text: impl Into<String>) {
        self.requests.push(Request::Copy(text.into()));
    }

    /// Asks for a frame to be drawn. A handler that returns already gets one; this is for a
    /// request that stands for something other than a change of state.
    pub fn request_frame(&mut self) {
        self.requests.push(Request::Frame);
    }
}
