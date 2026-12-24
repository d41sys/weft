//! Text input through winit's `Ime` events, for the systems whose view is not subclassed.
//!
//! An input method tells winit the text it is composing (`Ime::Preedit`, with the part it
//! highlights) and the text it finishes (`Ime::Commit`); the window tells it where the caret is
//! so that it can put its candidate list beside it. That is less than macOS's protocol offers:
//! the input method cannot read the text around the caret or name a range of it to rewrite, so
//! `Scene::ime_marked` and `Scene::ime_insert` are called with no replacement range, and what
//! is marked is whatever the scene had marked before.
//!
//! The input method is on while the scene has a place for text (`Scene::ime_cursor_rect`);
//! while it is off keys are keys.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use web_time::Instant;
use weft_base::Rect;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::Ime;
use winit::window::{Window, WindowId};

use crate::arrival::Arrival;
use crate::scene::Scene;

/// A window's input as the host names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct View(WindowId);

struct Client {
    scene: Rc<RefCell<dyn Scene>>,
    window: Arc<Window>,
    /// The input method is on for the window.
    enabled: Cell<bool>,
    /// When text came in that the host has not drawn yet.
    activity: Arrival,
    /// The input method has text marked that it did not end.
    composing: Cell<bool>,
    /// The soft keyboard's document and the field's, kept the same (Android).
    #[cfg(target_os = "android")]
    link: RefCell<crate::softkeys::Link>,
    /// The document the keyboard last held, as the host read it.
    #[cfg(target_os = "android")]
    seen: RefCell<Option<crate::softkeys::Snapshot>>,
}

thread_local! {
    static CLIENTS: RefCell<HashMap<View, Rc<Client>>> = RefCell::new(HashMap::new());
}

fn client(view: View) -> Option<Rc<Client>> {
    CLIENTS.with(|c| c.borrow().get(&view).cloned())
}

/// Makes `window` a client of the input method with `scene` behind it.
pub(crate) fn install(window: &Arc<Window>, scene: Rc<RefCell<dyn Scene>>) -> Option<View> {
    let view = View(window.id());
    let client = Rc::new(Client {
        scene,
        window: Arc::clone(window),
        enabled: Cell::new(false),
        activity: Arrival::default(),
        composing: Cell::new(false),
        #[cfg(target_os = "android")]
        link: RefCell::default(),
        #[cfg(target_os = "android")]
        seen: RefCell::default(),
    });
    CLIENTS.with(|c| c.borrow_mut().insert(view, client));
    Some(view)
}

/// The window is gone: the input method reaches no scene any more.
pub(crate) fn uninstall(view: View) {
    // Let go after the map is released, in case dropping the client calls back.
    let client = CLIENTS.with(|c| c.borrow_mut().remove(&view));
    if let Some(client) = &client {
        client.window.set_ime_allowed(false);
    }
    drop(client);
}

/// Turns the input method on or off for the window.
pub(crate) fn set_enabled(view: View, on: bool) {
    if let Some(c) = client(view)
        && c.enabled.replace(on) != on
    {
        #[cfg(target_os = "android")]
        {
            // What the keyboard holds is the last field's: it is not news, and the new field's
            // document is given to it at the next `sync`.
            c.link.borrow_mut().reset();
            *c.seen.borrow_mut() = crate::mobile::android::read_text_state();
        }
        c.window.set_ime_allowed(on);
    }
}

/// Android's soft keyboard keeps its document in the activity and says nothing when it edits it:
/// the host looks at it after each turn of the loop. What the keyboard changed goes to the field,
/// and what the field made of it (or what the app did to the field) goes back to the keyboard.
/// True when the scene was told something.
#[cfg(target_os = "android")]
pub(crate) fn sync(view: View) -> bool {
    use crate::softkeys::SceneDocument;
    let Some(c) = client(view) else {
        return false;
    };
    if !c.enabled.get() {
        return false;
    }
    let Ok(mut scene) = c.scene.try_borrow_mut() else {
        return false;
    };
    let mut doc = SceneDocument(&mut *scene);
    let mut link = c.link.borrow_mut();
    let mut seen = c.seen.borrow_mut();
    let reported = crate::mobile::android::read_text_state();
    if reported.is_some() && reported != *seen {
        *seen = reported.clone();
        let back = reported.and_then(|r| link.apply_keyboard(&mut doc, r));
        if let Some(back) = back {
            crate::mobile::android::write_text_state(&back);
            *seen = Some(back);
        }
        c.activity.note();
        return true;
    }
    if let Some(now) = link.sync_field(&mut doc) {
        crate::mobile::android::write_text_state(&now);
        *seen = Some(now);
    }
    false
}

/// When text came in, if it did since this was last asked.
pub(crate) fn take_activity(view: View) -> Option<Instant> {
    client(view)?.activity.take()
}

/// The scene dropped the marked text (a press moved the caret): the input method drops what it
/// was composing too, by being turned off and on again. When it ended the composition itself
/// (a commit) there is nothing to drop, and turning it off would reset its mode.
pub(crate) fn discard_marked(view: View) {
    if let Some(c) = client(view)
        && c.enabled.get()
        && c.composing.replace(false)
    {
        c.window.set_ime_allowed(false);
        c.window.set_ime_allowed(true);
    }
}

/// Tells the input method where text goes in, in logical px from the window's top left.
pub(crate) fn invalidate_coordinates(view: View, area: Option<Rect>) {
    let (Some(c), Some(r)) = (client(view), area) else {
        return;
    };
    c.window.set_ime_cursor_area(
        LogicalPosition::new(f64::from(r.x), f64::from(r.y)),
        LogicalSize::new(f64::from(r.w.max(1.0)), f64::from(r.h.max(1.0))),
    );
}

/// UTF-16 units before byte `at` of `text` (the input method's places are bytes, the scene's
/// are units).
fn units(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    text[..at].encode_utf16().count()
}

/// What an `Ime` event says, passed to the scene. True when the scene was told something.
pub(crate) fn event(view: View, ime: &Ime) -> bool {
    let Some(c) = client(view) else {
        return false;
    };
    // The scene is not borrowed by the host while it handles an event.
    let Ok(mut scene) = c.scene.try_borrow_mut() else {
        return false;
    };
    match ime {
        Ime::Enabled => return false,
        Ime::Preedit(text, cursor) => {
            let n = text.encode_utf16().count();
            let selected = match cursor {
                Some((from, to)) => units(text, *from)..units(text, *to),
                None => n..n,
            };
            c.composing.set(!text.is_empty());
            scene.ime_marked(text, selected, None);
        }
        Ime::Commit(text) => {
            c.composing.set(false);
            scene.ime_insert(text, None);
        }
        // The input source changed, or another program took the input method, while text was
        // marked: what the person converted stays, as text, as `unmarkText` does on macOS.
        Ime::Disabled => {
            c.composing.set(false);
            if scene.ime_marked_range().is_none() {
                return false;
            }
            scene.ime_unmark();
        }
    }
    c.activity.note();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_in_text_count_utf16_units() {
        assert_eq!(units("héllo", 3), 2);
        assert_eq!(units("a😀b", 5), 3);
        // Inside a character: the one before.
        assert_eq!(units("é", 1), 0);
        assert_eq!(units("ab", 99), 2);
    }
}
