//! What the application is to the system around its windows: notifications that answer, links and
//! files handed to it, the secrets it keeps, how it starts and ends, and how its windows look.
//!
//! The pieces are values the app gives to `Act` (what to ask of the system) and `Runtime` (what
//! to do with what the system says); this module holds the types they share. Everything the
//! system answers later comes through the same queue a `Proxy` uses, on the thread that runs the
//! view, so a handler is an ordinary handler with the state and an `Act`.
//!
//! ```
//! use weft_core::{Cx, El, Notification, Runtime, col, text};
//!
//! #[derive(Default)]
//! struct App { opened: Vec<String> }
//!
//! fn view(_: &App, _: &Cx) -> El<App> {
//!     col().child(text("inbox"))
//! }
//!
//! let mut rt = Runtime::new(App::default(), view, (200.0, 100.0), 1.0, false);
//! rt.on_notification(|s: &mut App, _, id| s.opened.push(id.to_string()));
//! rt.update(|_, a| a.notify("mail-1", "New mail", "From Ada"));
//! // A runtime with no window keeps the notification: it is looked at and clicked.
//! assert_eq!(rt.posted_notifications()[0].title, "New mail");
//! assert!(rt.click_notification("mail-1"));
//! rt.frame();
//! assert_eq!(rt.state().opened, ["mail-1"]);
//! ```

use weft_platform::credentials::{CredentialError, Options as CredentialOptions, Secret};

pub use weft_platform::credentials;
pub use weft_platform::launch::OpenTarget;
pub use weft_platform::notify::{
    Button as NotificationButton, Event as NotificationEvent, Notification,
    Permission as NotificationPermission, Reply as NotificationReply,
    Response as NotificationResponse,
};
pub use weft_platform::power::Power;
pub use weft_platform::{
    DEFAULT_INSET, Inset, Limits, Material, QuitReason, TitleBar, WindowInfo, app_id,
};

/// What a credential call did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CredentialKind {
    /// Storing or updating a secret.
    Set,
    /// Retrieving a stored secret.
    Get,
    /// Removing a stored secret.
    Delete,
}

/// The answer to `Act::credential_set`, `credential_get` or `credential_delete`: what was asked,
/// tagged as the app tagged it, and whether the store did it. The secret in it is wiped when the
/// handler that is given the answer returns.
#[derive(Clone, Debug, PartialEq)]
pub struct CredentialAnswer {
    /// Caller-supplied tag identifying the request.
    pub tag: String,
    /// Service name associated with the credential.
    pub service: String,
    /// Account identifier within the service.
    pub account: String,
    /// Which credential operation was performed.
    pub kind: CredentialKind,
    /// `Ok(Some(secret))` for a `get`, `Ok(None)` for a `set` and a `delete`. The error says
    /// that the store is locked or the person refused, among the rest (`CredentialError`).
    pub result: Result<Option<Secret>, CredentialError>,
}

impl CredentialAnswer {
    /// The secret a `get` found.
    pub fn secret(&self) -> Option<&Secret> {
        self.result.as_ref().ok().and_then(Option::as_ref)
    }

    /// Why the store did not do it.
    pub fn error(&self) -> Option<&CredentialError> {
        self.result.as_ref().err()
    }
}

/// What a handler asked of the window it is in, in a runtime with no host to do it
/// (`Runtime::take_window_requests`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRequest {
    /// `Act::minimise`.
    Minimise,
    /// `Act::toggle_zoom`.
    ToggleZoom,
    /// `Act::set_full_screen`.
    FullScreen(bool),
    /// `Act::center`.
    Center,
}

/// A call to the store, as a handler asked for it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CredentialCall {
    pub tag: String,
    pub service: String,
    pub account: String,
    pub kind: CredentialKind,
    /// The secret to keep, for a `set`.
    pub secret: Option<Secret>,
    pub options: CredentialOptions,
}

/// What the system says to the application, on its way to the main thread.
#[derive(Debug)]
pub(crate) enum Event {
    Open(Vec<OpenTarget>),
    /// The address of the page names another place.
    Address(String),
    Notification(NotificationEvent),
    Permission(NotificationPermission),
    Power(Power),
    Credential(CredentialAnswer),
    /// The person answered the system's question about the microphone.
    Microphone(crate::media::MicrophonePermission),
    /// Something the microphone did, on its way to `Runtime::on_recording`.
    Recording(crate::media::RecordingEvent),
    /// A second launch asks for the first copy to come forward.
    Raise,
}

/// Where the system's answers wait for the main thread: any thread sends, the runtime takes them
/// at its next turn, and the window is woken.
pub(crate) struct Events {
    queue: std::sync::Mutex<Vec<Event>>,
    waker: std::sync::Mutex<Option<weft_platform::Waker>>,
}

impl Events {
    pub(crate) fn new() -> Events {
        Events {
            queue: std::sync::Mutex::new(Vec::new()),
            waker: std::sync::Mutex::new(None),
        }
    }

    fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn pending(&self) -> bool {
        !Self::lock(&self.queue).is_empty()
    }

    pub(crate) fn take(&self) -> Vec<Event> {
        std::mem::take(&mut *Self::lock(&self.queue))
    }

    pub(crate) fn send(&self, event: Event) {
        Self::lock(&self.queue).push(event);
        let waker = Self::lock(&self.waker).clone();
        if let Some(wake) = waker {
            wake();
        }
    }

    pub(crate) fn set_waker(&self, waker: weft_platform::Waker) {
        *Self::lock(&self.waker) = Some(std::sync::Arc::clone(&waker));
        if self.pending() {
            waker();
        }
    }
}
