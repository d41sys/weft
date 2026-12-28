//! What comes after the `#` of a page's address in a browser, which names the place in the app
//! that the page shows, and the history the browser keeps of it. Other systems have no address:
//! nothing is read there and nothing is changed.

/// What the address names, without its `#`, as the browser writes it (percent-encoded): empty
/// when it names nothing. `None` where there is no address: anywhere but on a page.
pub fn page_address() -> Option<String> {
    imp::read()
}

/// Makes the address name `name`, one place after the last in the browser's history. The name
/// it has already adds nothing. `on_change` hears of it, as of any other change.
pub fn show(name: &str) {
    imp::show(name);
}

/// Goes `by` places along the browser's history (-1 is Back), as its own buttons do.
pub fn travel(by: i32) {
    imp::travel(by);
}

/// Calls `call` with what the address names each time that changes: Back and Forward, an
/// address typed or a link followed, and `show`. It is called for as long as the page is open.
pub fn on_change(call: impl Fn(String) + 'static) {
    imp::on_change(call);
}

#[cfg(target_family = "wasm")]
mod imp {
    use crate::web::{Listener, window};

    pub(super) fn read() -> Option<String> {
        let hash = window().location().hash().unwrap_or_default();
        Some(hash.strip_prefix('#').unwrap_or(&hash).to_string())
    }

    pub(super) fn show(name: &str) {
        // A browser refuses only a page that changes its address hundreds of times in a row.
        let _ = window().location().set_hash(name);
    }

    pub(super) fn travel(by: i32) {
        if let Ok(history) = window().history() {
            let _ = history.go_with_delta(by);
        }
    }

    pub(super) fn on_change(call: impl Fn(String) + 'static) {
        let listener = Listener::new(&window(), "hashchange", false, move |_: web_sys::Event| {
            call(read().unwrap_or_default());
        });
        // It listens for as long as the page is open.
        std::mem::forget(listener);
    }
}

#[cfg(not(target_family = "wasm"))]
mod imp {
    pub(super) fn read() -> Option<String> {
        None
    }

    pub(super) fn show(_: &str) {}

    pub(super) fn travel(_: i32) {}

    pub(super) fn on_change(_: impl Fn(String) + 'static) {}
}
