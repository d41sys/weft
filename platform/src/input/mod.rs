//! The window's side of text input: what an input method says (marked text, committed text,
//! where it may show its candidates), turned into calls on the scene (`Scene::ime_*`).
//!
//! On macOS the window's view answers the system's text input protocol itself, because winit's
//! drops what an input method that rewrites earlier letters needs (`mac`). On iOS a view of the
//! program's own is the first responder while a field takes text, and answers `UITextInput`
//! (`ios`), which is what gives a soft keyboard its marked text. On other systems winit's `Ime`
//! events carry what is there to carry (`ime`); Android's soft keyboard reports its document
//! through the activity, which the host polls (`sync`).

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
mod ime;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
pub(crate) use mac::{
    COMMAND, CONTROL, OPTION, SHIFT, View, discard_marked, install, invalidate_coordinates,
    set_enabled, take_activity, uninstall,
};

#[cfg(all(target_os = "macos", test))]
pub(crate) use mac::named_key;

#[cfg(target_os = "ios")]
pub(crate) use ios::{
    View, discard_marked, install, invalidate_coordinates, set_enabled, sync, take_activity,
    uninstall,
};

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub(crate) use ime::{
    View, discard_marked, install, invalidate_coordinates, set_enabled, take_activity, uninstall,
};

#[cfg(target_os = "android")]
pub(crate) use ime::sync;

/// What a winit `Ime` event says, for the view of the window it came to. True when the scene was
/// told something. macOS and iOS get these through the view's own methods, not as events.
pub(crate) fn event(view: View, ime: &winit::event::Ime) -> bool {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        let _ = (view, ime);
        false
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    {
        ime::event(view, ime)
    }
}
