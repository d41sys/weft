//! The clipboard of the page, through the browser's asynchronous clipboard API.
//!
//! The rest of weft reads the clipboard at once (`clipboard_read`), a page cannot: its read is a
//! promise the browser may ask the person about. So the page keeps what the clipboard held the
//! last time it knew, and says so while it is true: it is learned from a paste (the chord
//! is held back until the browser has answered, see `paste`, and a paste the browser itself starts
//! brings its data with it), and from a copy the page made. It stops being true when the page
//! loses the focus, since the clipboard can change only then. A read of what is not known gives
//! nothing, and asks the browser in the background.
//!
//! A copy writes text, HTML and a PNG as one clipboard item where the browser has
//! `ClipboardItem`, and the text alone where it has not.

use std::cell::RefCell;

use js_sys::{Array, JsString, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Blob, BlobPropertyBag, ClipboardEvent, ClipboardItem as WebItem};

use crate::browser::{self, Written};
use crate::clipboard::{CLIPBOARD_LIMIT, ClipboardItem};
use crate::scene::KeyEvent;

#[derive(Default)]
struct Cache {
    item: ClipboardItem,
    /// `item` is what the clipboard holds.
    known: bool,
    /// A read is under way.
    reading: bool,
    /// The browser refused the last read: it is not asked again until the focus has gone and
    /// come back, except by a paste, which is the person asking.
    refused: bool,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

/// What a read of the clipboard found.
#[derive(Default)]
struct Found {
    text: Option<String>,
    html: Option<String>,
    png: Option<Vec<u8>>,
    over: bool,
}

pub(crate) fn read(picture: bool) -> ClipboardItem {
    let (item, ask) = CACHE.with(|c| {
        let c = c.borrow();
        (
            c.known.then(|| c.item.clone()),
            !c.known && !c.reading && !c.refused,
        )
    });
    if ask {
        spawn_local(refresh());
    }
    let mut item = item.unwrap_or_default();
    if !picture {
        item.image = None;
    }
    item
}

pub(crate) fn read_text() -> Option<String> {
    CACHE.with(|c| {
        let c = c.borrow();
        c.known.then(|| c.item.text.clone()).flatten()
    })
}

/// The page lost the focus: the clipboard may change before it has it again.
pub(crate) fn forget() {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.known = false;
        c.refused = false;
    });
}

fn learn(found: Found) {
    let mut item = browser::read_item(found.text, found.html, found.png, true);
    item.oversized |= found.over;
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.item = item;
        c.known = true;
    });
}

/// Asks the browser what the clipboard holds.
async fn refresh() {
    CACHE.with(|c| c.borrow_mut().reading = true);
    match read_all().await {
        Some(found) => learn(found),
        None => CACHE.with(|c| c.borrow_mut().refused = true),
    }
    CACHE.with(|c| c.borrow_mut().reading = false);
}

/// A paste chord was pressed: the clipboard is read, whatever was known of it (another program
/// can have changed it while the page had the focus), and then `deliver` passes the chord on, so
/// that the scene finds what is pasted when it reads. When the browser refuses the read, what the
/// page itself copied last is what is pasted.
pub(crate) fn paste(chord: KeyEvent, deliver: impl FnOnce(KeyEvent) + 'static) {
    spawn_local(async move {
        refresh().await;
        deliver(chord);
    });
}

/// The browser pasted into the page itself (its own menu, a mobile keyboard): the data comes
/// with the event, with no question asked. The page's own handling of the paste is stopped, and
/// `deliver` tells the scene.
pub(crate) fn pasted(event: &ClipboardEvent, deliver: impl FnOnce(KeyEvent) + 'static) {
    event.prevent_default();
    let Some(data) = event.clipboard_data() else {
        return;
    };
    let mut found = Found::default();
    let mut over = |s: String| {
        if s.len() > CLIPBOARD_LIMIT {
            found.over = true;
            None
        } else {
            Some(s)
        }
    };
    let text = data.get_data("text/plain").ok().and_then(&mut over);
    let html = data.get_data("text/html").ok().and_then(&mut over);
    found.text = text.filter(|t| !t.is_empty());
    found.html = html.filter(|t| !t.is_empty());
    let png = data.files().and_then(|files| {
        (0..files.length())
            .filter_map(|i| files.get(i))
            .find(|f| f.type_() == "image/png")
    });
    let chord = KeyEvent::new("v").cmd();
    match png {
        Some(file) => spawn_local(async move {
            let blob: Blob = file.into();
            if blob.size() > CLIPBOARD_LIMIT as f64 {
                found.over = true;
            } else {
                found.png = bytes(&blob).await;
            }
            learn(found);
            deliver(chord);
        }),
        None => {
            learn(found);
            deliver(chord);
        }
    }
}

async fn text_of(blob: &Blob) -> Option<String> {
    JsFuture::from(blob.text()).await.ok()?.as_string()
}

async fn bytes(blob: &Blob) -> Option<Vec<u8>> {
    let buffer = JsFuture::from(blob.array_buffer()).await.ok()?;
    Some(Uint8Array::new(&buffer).to_vec())
}

/// Everything the clipboard holds that a page can read, or `None` when the browser would not
/// say.
async fn read_all() -> Option<Found> {
    let clipboard = crate::web::window().navigator().clipboard();
    let mut found = Found::default();
    match JsFuture::from(clipboard.read()).await {
        Ok(items) => {
            for item in items.dyn_into::<Array>().ok()?.iter() {
                let Ok(item) = item.dyn_into::<WebItem>() else {
                    continue;
                };
                for kind in item.types().iter().filter_map(|t| t.as_string()) {
                    if !matches!(kind.as_str(), "text/plain" | "text/html" | "image/png") {
                        continue;
                    }
                    let Ok(blob) = JsFuture::from(item.get_type(&kind)).await else {
                        continue;
                    };
                    let Ok(blob) = blob.dyn_into::<Blob>() else {
                        continue;
                    };
                    if blob.size() > CLIPBOARD_LIMIT as f64 {
                        found.over = true;
                        continue;
                    }
                    match kind.as_str() {
                        "text/plain" => found.text = text_of(&blob).await,
                        "text/html" => found.html = text_of(&blob).await,
                        _ => found.png = bytes(&blob).await,
                    }
                }
            }
        }
        // A browser that only reads text, or one that would let the page read nothing more.
        Err(_) => {
            found.text = JsFuture::from(clipboard.read_text())
                .await
                .ok()?
                .as_string();
        }
    }
    Some(found)
}

pub(crate) fn write(item: &ClipboardItem) {
    let w = browser::written(item);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.item = ClipboardItem {
            text: w.text.map(str::to_string),
            html: w.html.map(str::to_string),
            image: item
                .image
                .clone()
                .filter(|i| w.png.is_some() && i.data.len() <= CLIPBOARD_LIMIT),
            ..ClipboardItem::default()
        };
        c.known = true;
    });
    let clipboard = crate::web::window().navigator().clipboard();
    let rich = (w.html.is_some() || w.png.is_some()) && has_item_api();
    if rich && let Some(web_item) = web_item(&w) {
        let promise = clipboard.write(&Array::of1(&web_item));
        let text = w.text.map(str::to_string);
        spawn_local(async move {
            // A browser that takes some of the types and not others refuses the whole item:
            // the text still goes.
            if JsFuture::from(promise).await.is_err()
                && let Some(text) = text
            {
                let _ = JsFuture::from(
                    crate::web::window()
                        .navigator()
                        .clipboard()
                        .write_text(&text),
                )
                .await;
            }
        });
    } else if let Some(text) = w.text {
        let promise = clipboard.write_text(text);
        spawn_local(async move {
            let _ = JsFuture::from(promise).await;
        });
    }
}

fn has_item_api() -> bool {
    Reflect::has(&js_sys::global(), &JsValue::from_str("ClipboardItem")).unwrap_or(false)
}

fn blob_of(parts: &JsValue, kind: &str) -> Option<Blob> {
    let options = BlobPropertyBag::new();
    options.set_type(kind);
    let parts = Array::of1(parts);
    Blob::new_with_str_sequence_and_options(&parts, &options).ok()
}

/// One `ClipboardItem` with each form the browser takes.
fn web_item(w: &Written) -> Option<WebItem> {
    let record = Object::new();
    let set = |kind: &str, blob: Option<Blob>| -> Option<()> {
        Reflect::set(&record, &JsValue::from_str(kind), &blob?.into())
            .ok()
            .map(|_| ())
    };
    if let Some(t) = w.text {
        set("text/plain", blob_of(&JsString::from(t), "text/plain"));
    }
    if let Some(h) = w.html {
        set("text/html", blob_of(&JsString::from(h), "text/html"));
    }
    if let Some(p) = w.png {
        set("image/png", blob_of(&Uint8Array::from(p), "image/png"));
    }
    WebItem::new_with_record_from_str_to_blob_promise(&record).ok()
}
