//! The window's side of text input: what an input method says (marked text, committed text,
//! where it may show its candidates), turned into calls on the scene (`Scene::ime_*`).
//!
//! On macOS the window's view answers the system's text input protocol itself, because winit's
//! drops what an input method that rewrites earlier letters needs (`mac`). On other systems
//! winit's `Ime` events carry what is there to carry (`ime`).

#[cfg(not(target_os = "macos"))]
mod ime;
#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
pub(crate) use mac::{
    COMMAND, CONTROL, OPTION, SHIFT, View, discard_marked, install, invalidate_coordinates,
    set_enabled, take_activity, uninstall,
};

#[cfg(all(target_os = "macos", test))]
pub(crate) use mac::named_key;

#[cfg(not(target_os = "macos"))]
pub(crate) use ime::{
    View, discard_marked, install, invalidate_coordinates, set_enabled, take_activity, uninstall,
};

/// What a winit `Ime` event says, for the view of the window it came to. True when the scene was
/// told something. macOS gets these through the view's own methods, not as events.
pub(crate) fn event(view: View, ime: &winit::event::Ime) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = (view, ime);
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        ime::event(view, ime)
    }
}
