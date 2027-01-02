//! The hidden text input.
//!
//! A canvas takes no text from an input method, so while a text field has the focus a
//! `<textarea>` that cannot be seen has it instead, placed where the field's caret is so that the
//! browser puts the candidate list there. Its events become what `browser` calls `Typed`: the
//! keys (which it keeps for itself, so that the field never holds text of its own), the
//! composition an input method is making, and the text a virtual keyboard types.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{
    CompositionEvent, Event, HtmlCanvasElement, HtmlTextAreaElement, InputEvent, KeyboardEvent,
};
use weft_base::Rect;

use super::{Listener, document};
use crate::browser::{self, DomKey, Typed};

pub(crate) struct Text {
    area: HtmlTextAreaElement,
    canvas: HtmlCanvasElement,
    /// The browser has the input method's composition in the field.
    composing: Rc<Cell<bool>>,
    /// The composition was dropped on purpose: the text its end brings is not wanted.
    dropped: Rc<Cell<bool>>,
    _listeners: Vec<Listener>,
}

impl Text {
    pub(crate) fn new(
        canvas: &HtmlCanvasElement,
        apple: bool,
        typed: Rc<dyn Fn(Typed)>,
    ) -> Result<Text, String> {
        let doc = document().ok_or("the page has no document")?;
        let body = doc.body().ok_or("the page has no body")?;
        let area = doc
            .create_element("textarea")
            .map_err(|_| "cannot make the text input")?
            .dyn_into::<HtmlTextAreaElement>()
            .map_err(|_| "cannot make the text input")?;
        for (name, value) in [
            ("aria-hidden", "true"),
            // What `a11y.rs` finds it by, to give it the name of the field it types in.
            ("data-weft-ime", ""),
            ("autocapitalize", "off"),
            ("autocomplete", "off"),
            ("autocorrect", "off"),
            ("spellcheck", "false"),
            ("tabindex", "-1"),
            ("rows", "1"),
            // Not display:none or visibility:hidden, which cannot be focused. Sixteen pixels is
            // where a phone stops zooming in on a focused field.
            (
                "style",
                "position:fixed;left:0;top:0;width:1px;height:1px;margin:0;padding:0;border:0;\
                 opacity:0;resize:none;overflow:hidden;pointer-events:none;font-size:16px;\
                 white-space:pre;z-index:-1",
            ),
        ] {
            let _ = area.set_attribute(name, value);
        }
        body.append_child(&area)
            .map_err(|_| "cannot add the text input to the page")?;
        let target: web_sys::EventTarget = area.clone().into();
        let composing = Rc::new(Cell::new(false));
        let dropped = Rc::new(Cell::new(false));
        let mut listeners = Vec::new();
        {
            let typed = Rc::clone(&typed);
            listeners.push(Listener::new(
                &target,
                "keydown",
                false,
                move |e: KeyboardEvent| {
                    let dom = DomKey {
                        key: &e.key(),
                        code: &e.code(),
                        ctrl: e.ctrl_key(),
                        alt: e.alt_key(),
                        shift: e.shift_key(),
                        meta: e.meta_key(),
                        alt_graph: e.get_modifier_state("AltGraph"),
                        // 229 is what a browser sends for a key an input method has.
                        composing: e.is_composing() || e.key_code() == 229,
                        repeat: e.repeat(),
                    };
                    if let Some(key) = browser::key_event(&dom, apple) {
                        e.prevent_default();
                        typed(Typed::Key(key));
                    }
                },
            ));
        }
        {
            let (composing, dropped) = (Rc::clone(&composing), Rc::clone(&dropped));
            listeners.push(Listener::new(
                &target,
                "compositionstart",
                false,
                move |_: Event| {
                    composing.set(true);
                    dropped.set(false);
                },
            ));
        }
        {
            let typed = Rc::clone(&typed);
            let dropped = Rc::clone(&dropped);
            listeners.push(Listener::new(
                &target,
                "compositionupdate",
                false,
                move |e: CompositionEvent| {
                    if !dropped.get() {
                        typed(browser::composition_update(&e.data().unwrap_or_default()));
                    }
                },
            ));
        }
        {
            let typed = Rc::clone(&typed);
            let (composing, dropped, area) =
                (Rc::clone(&composing), Rc::clone(&dropped), area.clone());
            listeners.push(Listener::new(
                &target,
                "compositionend",
                false,
                move |e: CompositionEvent| {
                    composing.set(false);
                    area.set_value("");
                    if !dropped.replace(false) {
                        typed(browser::composition_end(&e.data().unwrap_or_default()));
                    }
                },
            ));
        }
        {
            let area = area.clone();
            listeners.push(Listener::new(
                &target,
                "input",
                false,
                move |e: InputEvent| {
                    let found =
                        browser::input(&e.input_type(), e.data().as_deref(), e.is_composing());
                    if !e.is_composing() {
                        area.set_value("");
                    }
                    if let Some(t) = found {
                        typed(t);
                    }
                },
            ));
        }
        Ok(Text {
            area,
            canvas: canvas.clone(),
            composing,
            dropped,
            _listeners: listeners,
        })
    }

    fn has_focus(&self) -> bool {
        document()
            .and_then(|d| d.active_element())
            .is_some_and(|a| a == *self.area.unchecked_ref::<web_sys::Element>())
    }

    /// The text field has the keys (`on`), or does not any more.
    pub(crate) fn set_enabled(&self, on: bool) {
        if on {
            if !self.has_focus() {
                let options = web_sys::FocusOptions::new();
                options.set_prevent_scroll(true);
                self.area.focus_with_options(&options).ok();
            }
        } else if self.has_focus() {
            self.area.blur().ok();
            self.canvas.focus().ok();
        }
    }

    /// Where the caret is, in logical px from the canvas's top left.
    pub(crate) fn place(&self, at: Rect) {
        let r = self.canvas.get_bounding_client_rect();
        let style = self.area.style();
        let px = |v: f64| format!("{v}px");
        let _ = style.set_property("left", &px(r.left() + f64::from(at.x)));
        let _ = style.set_property("top", &px(r.top() + f64::from(at.y)));
        let _ = style.set_property("height", &px(f64::from(at.h.max(1.0))));
    }

    /// The scene dropped the marked text: what the input method was composing is not wanted.
    pub(crate) fn discard(&self) {
        if self.composing.replace(false) {
            self.dropped.set(true);
            self.area.set_value("");
            // Taking the focus away ends the composition; a browser that ends it by committing
            // sends text, which `dropped` holds back.
            if self.has_focus() {
                self.area.blur().ok();
                self.area.focus().ok();
            }
        }
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        self.area.remove();
    }
}
