//! What a phone's system gives a program beyond the window the window library opens: its
//! clipboard, the links and share sheet, the system's settings, the short tick under a finger, and
//! (on Android) the activity the program lives in.
//!
//! The answers have the shape of `desktop/`'s: what the phone has is done through the platform's
//! own interfaces (JNI on Android, UIKit on iOS); what it has no counterpart for (file panels
//! that need a result callback from the system, the file manager) answers with nothing, as the
//! README's table says.

pub(crate) mod clipboard;
pub(crate) mod files;
pub(crate) mod motion;
pub(crate) mod screens;
pub(crate) mod settings;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "ios")]
pub(crate) mod ios;

#[cfg(target_os = "android")]
use android as system;
#[cfg(target_os = "ios")]
use ios as system;

/// Something to hand to the system's share sheet: text (and the address it is about), or a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Share {
    /// The words to share; a link goes here too.
    pub text: Option<String>,
    /// A title the sheet shows, where it has a place for one.
    pub title: Option<String>,
}

impl Share {
    /// Creates a share payload containing plain text.
    pub fn text(text: impl Into<String>) -> Share {
        Share {
            text: Some(text.into()),
            title: None,
        }
    }

    /// Sets the title displayed by the share sheet.
    pub fn title(mut self, title: impl Into<String>) -> Share {
        self.title = Some(title.into());
        self
    }
}

/// Shows the system's share sheet for `item` (Android: `ACTION_SEND` through the chooser; iOS: an
/// activity view). False when there is nothing to share or the system could not show it.
pub fn share(item: &Share) -> bool {
    item.text.as_deref().is_some_and(|t| !t.is_empty()) && system::share(item)
}

/// The short tick a phone gives under a finger for a long press.
pub fn haptic_tick() {
    system::haptic_tick();
}

/// The back button had nothing to go back to: the app goes to the background (Android's
/// convention for the last screen). iOS has no back button and does nothing.
pub fn leave_to_background() {
    system::leave_to_background();
}

/// The room the phone's own parts take at the window's edges and the height of the soft
/// keyboard, logical px.
pub(crate) fn insets(window: &winit::window::Window, scale: f32) -> (crate::insets::Insets, f32) {
    system::insets(window, scale)
}
