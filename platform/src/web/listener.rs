//! An event listener on a page's element that is taken off again when it is dropped.

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Event, EventTarget};

pub(crate) struct Listener {
    target: EventTarget,
    kind: &'static str,
    capture: bool,
    callback: Closure<dyn FnMut(Event)>,
}

impl Listener {
    /// Calls `handler` with each event of type `kind` that reaches `target` (before the
    /// elements below it, with `capture`), as the `E` it is; an event that is not one is skipped.
    pub(crate) fn new<E: JsCast + 'static>(
        target: &EventTarget,
        kind: &'static str,
        capture: bool,
        mut handler: impl FnMut(E) + 'static,
    ) -> Listener {
        let callback = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            if let Ok(event) = event.dyn_into::<E>() {
                handler(event);
            }
        });
        // A target that refuses a listener is one the page is tearing down.
        let _ = target.add_event_listener_with_callback_and_bool(
            kind,
            callback.as_ref().unchecked_ref(),
            capture,
        );
        Listener {
            target: target.clone(),
            kind,
            capture,
            callback,
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback_and_bool(
            self.kind,
            self.callback.as_ref().unchecked_ref(),
            self.capture,
        );
    }
}
