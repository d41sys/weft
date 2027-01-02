//! The page: what weft needs of a browser, through `web-sys`.
//!
//! The window library gives the canvas (events for the pointer, the keys of a canvas, its size and
//! display scale, the system's colour scheme); this module adds what it does not: the clipboard
//! (`clipboard`), files given by an input element or dropped (`files`), text from an input method
//! (`text`), the wish for less motion (`media`), and links. What a page cannot do is answered as
//! on the desktop systems that cannot either (see `PORTING.md`).
//!
//! Events of the page that the host has to act on reach it through its event loop's proxy as
//! `HostEvent::Page`; what the scene can be told at once (a key, a composition) it is told in
//! the event, so that a browser that wants a copy or a paste to be made inside the event that
//! asked for it finds it so.

mod a11y;
pub(crate) mod clipboard;
mod dragout;
pub(crate) mod files;
mod gestures;
mod listener;
pub(crate) mod media;
mod text;

use std::rc::Rc;
use std::time::Duration;

use wasm_bindgen::JsCast;
use web_sys::{ClipboardEvent, Event, HtmlCanvasElement, KeyboardEvent, MouseEvent};
use winit::event::Ime;
use winit::event_loop::EventLoopProxy;
use winit::platform::web::WindowExtWebSys;
use winit::window::Window;

pub(crate) use a11y::{A11yEvent, Mirror};
pub(crate) use listener::Listener;

use crate::a11y::HostEvent;
use crate::browser::{self, DomKey, Typed};
use crate::input;
use crate::scene::KeyEvent;
use crate::windows::{SharedScene, WindowId};

/// What the host is told by the page, beyond what the window library says.
pub(crate) enum PageEvent {
    /// The colour scheme or the wish for less motion changed.
    Media,
    /// The page gained or lost the focus (the canvas and the text input are both a part of it).
    Focus(bool),
    /// A screen reader asked for the tree, or asked something of it, through the page's
    /// elements (`a11y`).
    A11y(A11yEvent),
}

pub(crate) fn window() -> web_sys::Window {
    web_sys::window().expect("a page has a window")
}

pub(crate) fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

/// A line for the browser's console.
pub(crate) fn warn(message: &str) {
    web_sys::console::warn_1(&message.into());
}

/// Whether the person's shortcut key is Command: they are on one of Apple's systems.
pub(crate) fn is_apple() -> bool {
    thread_local! {
        static APPLE: bool = web_sys::window()
            .and_then(|w| w.navigator().platform().ok())
            .is_some_and(|p| browser::is_apple(&p));
    }
    APPLE.with(|a| *a)
}

/// Opens `url` in a new tab, without giving it the page that opened it.
pub(crate) fn open_url(url: &str) -> bool {
    window()
        .open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer")
        .is_ok_and(|w| w.is_some())
}

/// Whether the page has the focus: the canvas, the text input or anything else of it.
pub(crate) fn has_focus() -> bool {
    document().is_some_and(|d| d.has_focus().unwrap_or(false))
}

/// The canvas weft draws on: the page's own `<canvas id="weft">`, sized by the page's style, or
/// one made here that fills the window.
pub(crate) fn canvas() -> Result<HtmlCanvasElement, String> {
    let doc = document().ok_or("the page has no document")?;
    if let Some(found) = doc.get_element_by_id("weft") {
        return found
            .dyn_into::<HtmlCanvasElement>()
            .map_err(|_| "the element with the id `weft` is not a <canvas>".to_string());
    }
    let canvas = doc
        .create_element("canvas")
        .map_err(|_| "cannot make a canvas")?
        .dyn_into::<HtmlCanvasElement>()
        .map_err(|_| "cannot make a canvas")?;
    canvas.set_id("weft");
    let _ = canvas.set_attribute(
        "style",
        "position:fixed;inset:0;width:100%;height:100%;display:block;outline:none;touch-action:none",
    );
    doc.body()
        .ok_or("the page has no body")?
        .append_child(&canvas)
        .map_err(|_| "cannot add the canvas to the page")?;
    Ok(canvas)
}

/// The fonts the canvas's `data-fonts` names, fetched. One that cannot be is told in the console
/// and left out.
pub(crate) async fn fetch_fonts(canvas: &HtmlCanvasElement) -> Vec<Vec<u8>> {
    let mut fonts = Vec::new();
    for url in canvas
        .get_attribute("data-fonts")
        .unwrap_or_default()
        .split_whitespace()
    {
        match fetch(url, None).await {
            Ok(bytes) => fonts.push(bytes),
            Err(e) => warn(&format!("weft: cannot fetch the font {url}: {e}")),
        }
    }
    fonts
}

/// Fetches `url` with the browser's own `fetch`, and hands `done` the bytes, or why there are none:
/// the network, an answer that is not a success, a server that does not let this page read it, or
/// more than `limit` gone by. The browser's cache answers as the server allows it to, and the
/// request names the page (`Referer`).
///
/// `done` runs on the page's one thread, in a later turn of its loop: what it brings reaches the
/// app's state through a `Proxy`. There is no such function off the web, where a thread of the app
/// can wait for a client of its choice.
pub fn page_fetch(
    url: &str,
    limit: Duration,
    done: impl FnOnce(Result<Vec<u8>, String>) + 'static,
) {
    let url = url.to_string();
    wasm_bindgen_futures::spawn_local(async move { done(fetch(&url, Some(limit)).await) });
}

async fn fetch(url: &str, limit: Option<Duration>) -> Result<Vec<u8>, String> {
    let describe = |e: wasm_bindgen::JsValue| format!("{e:?}");
    let init = web_sys::RequestInit::new();
    if let Some(limit) = limit {
        let ms = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
        init.set_signal(Some(&web_sys::AbortSignal::timeout_with_u32(ms)));
    }
    let response =
        wasm_bindgen_futures::JsFuture::from(window().fetch_with_str_and_init(url, &init))
            .await
            .map_err(describe)?
            .dyn_into::<web_sys::Response>()
            .map_err(|_| "not a response")?;
    if !response.ok() {
        return Err(format!("{} {}", response.status(), response.status_text()));
    }
    let buffer = wasm_bindgen_futures::JsFuture::from(response.array_buffer().map_err(describe)?)
        .await
        .map_err(describe)?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// Shows why weft did not start, on the page and in the console.
pub(crate) fn report(error: &str) {
    web_sys::console::error_1(&format!("weft: {error}").into());
    let Some(doc) = document() else { return };
    let Some(body) = doc.body() else { return };
    if let Ok(p) = doc.create_element("p") {
        p.set_text_content(Some(&format!("weft could not start: {error}")));
        let _ = p.set_attribute("role", "alert");
        let _ = p.set_attribute(
            "style",
            "position:fixed;left:16px;top:16px;right:16px;font:16px system-ui,sans-serif;color:#b00020",
        );
        let _ = body.append_child(&p);
    }
}

/// Makes a panic show in the console with its message.
pub(crate) fn catch_panics() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&info.to_string().into());
    }));
}

/// What the page gives one window: its text input and its listeners, until it is dropped.
pub(crate) struct Page {
    text: text::Text,
    _listeners: Vec<Listener>,
}

impl Page {
    /// Listens for the events of the page on behalf of `scene`, whose window is `window`.
    pub(crate) fn attach(
        window: &Window,
        scene: &SharedScene,
        view: Option<input::View>,
        proxy: &EventLoopProxy<HostEvent>,
        id: WindowId,
    ) -> Result<Page, String> {
        let canvas = window.canvas().ok_or("the window has no canvas")?;
        let apple = is_apple();
        let wake: Rc<dyn Fn()> = {
            let proxy = proxy.clone();
            Rc::new(move || drop(proxy.send_event(HostEvent::Wake(id))))
        };
        let key: Rc<dyn Fn(KeyEvent)> = {
            let (scene, wake) = (Rc::clone(scene), Rc::clone(&wake));
            Rc::new(move |key| {
                if let Ok(mut scene) = scene.try_borrow_mut() {
                    scene.key_down(&key);
                }
                wake();
            })
        };
        let typed: Rc<dyn Fn(Typed)> = {
            let (key, wake) = (Rc::clone(&key), Rc::clone(&wake));
            Rc::new(move |typed| {
                let ime = match typed {
                    Typed::Key(k) => return key(k),
                    Typed::Marked(t) => Ime::Preedit(t, None),
                    Typed::Commit(t) => Ime::Commit(t),
                    Typed::Cancel => Ime::Preedit(String::new(), None),
                };
                if let Some(view) = view {
                    input::event(view, &ime);
                }
                wake();
            })
        };
        let text = text::Text::new(&canvas, apple, Rc::clone(&typed))?;
        let mut listeners = Vec::new();
        let win: web_sys::EventTarget = self::window().into();
        // A paste is held back until the page knows what the clipboard has. This is before the
        // canvas (and the window library's own handler, which would end the paste by stopping
        // the key) sees the key.
        {
            let key = Rc::clone(&key);
            listeners.push(Listener::new(
                &win,
                "keydown",
                true,
                move |e: KeyboardEvent| {
                    let dom = DomKey {
                        key: &e.key(),
                        code: &e.code(),
                        ctrl: e.ctrl_key(),
                        alt: e.alt_key(),
                        shift: e.shift_key(),
                        meta: e.meta_key(),
                        alt_graph: e.get_modifier_state("AltGraph"),
                        composing: e.is_composing() || e.key_code() == 229,
                        repeat: e.repeat(),
                    };
                    if let Some(chord) = browser::key_event(&dom, apple)
                        && browser::is_paste(&chord)
                        && !chord.repeat
                    {
                        e.prevent_default();
                        e.stop_propagation();
                        let key = Rc::clone(&key);
                        clipboard::paste(chord, move |chord| key(chord));
                    }
                },
            ));
        }
        {
            let key = Rc::clone(&key);
            listeners.push(Listener::new(
                &win,
                "paste",
                true,
                move |e: ClipboardEvent| {
                    let key = Rc::clone(&key);
                    clipboard::pasted(&e, move |chord| key(chord));
                },
            ));
        }
        // The clipboard can change while the page is not looking.
        for (kind, focused) in [("blur", false), ("focus", true)] {
            let proxy = proxy.clone();
            listeners.push(Listener::new(&win, kind, false, move |_: Event| {
                if !focused {
                    clipboard::forget();
                }
                drop(proxy.send_event(HostEvent::Page(PageEvent::Focus(focused))));
            }));
        }
        listeners.extend(media::watch({
            let proxy = proxy.clone();
            Rc::new(move || drop(proxy.send_event(HostEvent::Page(PageEvent::Media))))
        }));
        // The mouse's side buttons are back and forward for the scene (the window library turns
        // them into `MouseButton::Back` and `Forward`); the page's own history does not move. It
        // would move at the release, whose `mouseup` a browser leaves out once the window library
        // has held back the `pointerdown`: the `pointerup` is what is always there.
        {
            let canvas: web_sys::EventTarget = canvas.clone().into();
            for kind in ["mousedown", "pointerup", "mouseup", "auxclick"] {
                listeners.push(Listener::new(&canvas, kind, true, |e: MouseEvent| {
                    if browser::is_history_button(e.button()) {
                        e.prevent_default();
                    }
                }));
            }
        }
        listeners.extend(gestures::watch(&canvas, scene, Rc::clone(&wake)));
        listeners.extend(files::watch(&canvas, scene, Rc::clone(&wake)));
        listeners.extend(dragout::watch(&canvas, scene));
        Ok(Page {
            text,
            _listeners: listeners,
        })
    }

    /// The text input has the keys (`on`), or the canvas does.
    pub(crate) fn set_text_enabled(&self, on: bool) {
        self.text.set_enabled(on);
    }

    pub(crate) fn place_text(&self, at: weft_base::Rect) {
        self.text.place(at);
    }

    pub(crate) fn discard_marked(&self) {
        self.text.discard();
    }
}
