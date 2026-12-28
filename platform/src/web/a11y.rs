//! The tree of assistive tools as the page's elements: carries out what `mirror::Tree` says.
//!
//! A screen reader on a page reads elements, so the page has a container beside the canvas,
//! placed over it, which cannot be seen and does not take the pointer, and in it an element for
//! each node of the scene's accessibility tree (what `mirror.rs` makes of the updates). The
//! container is made when the window opens; the elements only when a screen reader is there,
//! which a page is not told. The canvas's attribute `data-a11y` chooses: `on` (the tree is
//! always kept), `off` (never), or, by default, `auto`: the container starts with a button, the
//! first thing in the page for a screen reader, whose press turns the tree on, as a platform's
//! adapter is switched on by the first tool that attaches. It is taken away then.
//!
//! What comes back: a click on an element is a press of the node (or a focus, for what cannot
//! be pressed), the focus coming onto an element is a request for the focus, a custom action's
//! button is that action, all through `mirror::request`; a key typed while an element has the
//! page's focus is sent on to the canvas as the same key, so that the keys of the app work
//! wherever the page's focus is.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use accesskit::{ActionRequest, TreeUpdate};
use wasm_bindgen::JsCast;
use web_sys::{
    Element, Event, FocusEvent, HtmlCanvasElement, HtmlElement, KeyboardEvent, KeyboardEventInit,
    Node,
};
use winit::event_loop::EventLoopProxy;

use super::{Listener, PageEvent, document};
use crate::a11y::HostEvent;
use crate::mirror::{self, Gesture, Op, Tree, parse_dom_id};

/// What the page's elements tell the host.
pub(crate) enum A11yEvent {
    /// The person (a screen reader) asked for the tree.
    Activate,
    /// A request of a tool for a node.
    Action(ActionRequest),
}

/// Whether the canvas's `data-a11y` asks for the tree to be kept without waiting to be asked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Auto,
    On,
}

/// The container, and the elements in it.
pub(crate) struct Mirror {
    canvas: HtmlCanvasElement,
    container: HtmlElement,
    polite: Element,
    assertive: Element,
    switch: Option<Element>,
    els: HashMap<u64, Element>,
    tree: Tree,
    /// The element the host itself gave the focus: the event it makes is not a request.
    focusing: Rc<Cell<Option<u64>>>,
    _listeners: Vec<Listener>,
}

fn make(tag: &str) -> Result<Element, String> {
    document()
        .ok_or("the page has no document")?
        .create_element(tag)
        .map_err(|_| format!("cannot make a <{tag}>"))
}

fn attrs(el: &Element, list: &[(&str, &str)]) {
    for (name, value) in list {
        let _ = el.set_attribute(name, value);
    }
}

/// The node an event is on: its id, what its element lists, and the number of the custom action
/// if it is on the button of one.
fn target(event: &Event) -> Option<(u64, String, Option<usize>)> {
    let at = event.target()?.dyn_into::<Element>().ok()?;
    let custom = at
        .closest("[data-weft-custom]")
        .ok()
        .flatten()
        .and_then(|b| b.get_attribute("data-weft-custom"))
        .and_then(|k| k.parse().ok());
    let el = at.closest("[id^='weft-a11y-']").ok().flatten()?;
    let id = parse_dom_id(&el.id())?;
    Some((
        id,
        el.get_attribute("data-weft-actions").unwrap_or_default(),
        custom,
    ))
}

impl Mirror {
    /// The container beside `canvas`. `None` when the page says it is not wanted. `proxy` is
    /// told when the tree is asked for and what is asked of it.
    pub(crate) fn new(
        canvas: &HtmlCanvasElement,
        proxy: &EventLoopProxy<HostEvent>,
    ) -> Result<Option<Mirror>, String> {
        let mode = match canvas.get_attribute("data-a11y").as_deref() {
            Some("off") => return Ok(None),
            Some("on") => Mode::On,
            _ => Mode::Auto,
        };
        let container: HtmlElement = make("div")?
            .dyn_into()
            .map_err(|_| "cannot make the container")?;
        // The `transform` moves nothing: it makes the container what the `fixed` elements in it
        // are placed from. What is out of the window is clipped and not `hidden` where the browser
        // knows the word: a screen reader brings an element into view, which would scroll a
        // `hidden` container and leave every element out of its place.
        attrs(
            &container,
            &[
                ("data-weft-a11y", ""),
                (
                    "style",
                    "position:fixed;left:0;top:0;width:0;height:0;overflow:hidden;overflow:clip;\
                     opacity:0;transform:translate(0);\
                     pointer-events:none;user-select:none;-webkit-user-select:none",
                ),
            ],
        );
        let polite = make("div")?;
        attrs(
            &polite,
            &[
                ("role", "status"),
                ("aria-live", "polite"),
                ("aria-atomic", "true"),
            ],
        );
        let assertive = make("div")?;
        attrs(
            &assertive,
            &[
                ("role", "alert"),
                ("aria-live", "assertive"),
                ("aria-atomic", "true"),
            ],
        );
        let _ = container.append_child(&polite);
        let _ = container.append_child(&assertive);
        let send = {
            let proxy = proxy.clone();
            move |event: A11yEvent| {
                drop(proxy.send_event(HostEvent::Page(PageEvent::A11y(event))));
            }
        };
        let mut listeners = Vec::new();
        let mut switch = None;
        if mode == Mode::Auto {
            let button = make("button")?;
            button.set_text_content(Some("Turn on screen reader support"));
            attrs(&button, &[("type", "button"), ("data-weft-switch", "")]);
            let _ = container.insert_before(&button, container.first_child().as_ref());
            switch = Some(button.clone());
            let send = send.clone();
            let target: web_sys::EventTarget = button.into();
            listeners.push(Listener::new(&target, "click", false, move |_: Event| {
                send(A11yEvent::Activate)
            }));
        } else {
            send(A11yEvent::Activate);
        }
        let focusing = Rc::new(Cell::new(None));
        let root: web_sys::EventTarget = container.clone().into();
        {
            let send = send.clone();
            listeners.push(Listener::new(&root, "click", false, move |e: Event| {
                let Some((id, listed, custom)) = target(&e) else {
                    return;
                };
                let gesture = custom.map_or(Gesture::Click, Gesture::Custom);
                if let Some(request) = mirror::request(gesture, id, &listed) {
                    e.prevent_default();
                    send(A11yEvent::Action(request));
                }
            }));
        }
        {
            let (send, focusing) = (send.clone(), Rc::clone(&focusing));
            listeners.push(Listener::new(
                &root,
                "focusin",
                false,
                move |e: FocusEvent| {
                    let Some((id, listed, custom)) = target(&e) else {
                        return;
                    };
                    if custom.is_some() || focusing.replace(None) == Some(id) {
                        return;
                    }
                    if let Some(request) = mirror::request(Gesture::Focus, id, &listed) {
                        send(A11yEvent::Action(request));
                    }
                },
            ));
        }
        for kind in ["keydown", "keyup"] {
            let canvas = canvas.clone();
            listeners.push(Listener::new(
                &root,
                kind,
                false,
                move |e: KeyboardEvent| {
                    forward(&canvas, &e);
                },
            ));
        }
        // After the canvas, so that a screen reader that reads the page in order meets the
        // canvas and then what it holds.
        let parent = canvas
            .parent_node()
            .ok_or("the canvas is not in the page")?;
        parent
            .insert_before(&container, canvas.next_sibling().as_ref())
            .map_err(|_| "cannot add the container to the page")?;
        Ok(Some(Mirror {
            canvas: canvas.clone(),
            container,
            polite,
            assertive,
            switch,
            els: HashMap::new(),
            tree: Tree::default(),
            focusing,
            _listeners: listeners,
        }))
    }

    /// A screen reader is there: the button that asked is not needed.
    pub(crate) fn activated(&mut self) {
        if let Some(button) = self.switch.take() {
            button.remove();
        }
    }

    /// Puts the container over the canvas, where it is now.
    fn place(&self) {
        let r = self.canvas.get_bounding_client_rect();
        let style = self.container.style();
        let px = |v: f64| format!("{v}px");
        let _ = style.set_property("left", &px(r.left()));
        let _ = style.set_property("top", &px(r.top()));
        let _ = style.set_property("width", &px(r.width()));
        let _ = style.set_property("height", &px(r.height()));
    }

    /// Brings the elements up to date with an update of the tree. `scale` is the canvas's pixels
    /// to a px of the page.
    pub(crate) fn apply(&mut self, update: &TreeUpdate, scale: f64) {
        self.place();
        for op in self.tree.apply(update, scale) {
            self.run(op);
        }
    }

    fn run(&mut self, op: Op) {
        match op {
            Op::Reset => {
                for (_, el) in self.els.drain() {
                    el.remove();
                }
            }
            Op::Create { id } => {
                if let Ok(el) = make("div") {
                    self.els.insert(id, el);
                }
            }
            Op::Root { id } => {
                if let Some(el) = self.els.get(&id) {
                    let _ = self.container.append_child(el);
                }
            }
            Op::Attr { id, name, value } => {
                if let Some(el) = self.els.get(&id) {
                    let _ = el.set_attribute(name, &value);
                }
            }
            Op::Unattr { id, name } => {
                if let Some(el) = self.els.get(&id) {
                    let _ = el.remove_attribute(name);
                }
            }
            Op::Text { id, text } => {
                if let Some(el) = self.els.get(&id) {
                    set_text(el, &text);
                }
            }
            Op::Actions { id, names } => {
                if let Some(el) = self.els.get(&id) {
                    set_actions(el, &names);
                }
            }
            Op::Children { id, children } => {
                let wanted: Vec<&Element> =
                    children.iter().filter_map(|c| self.els.get(c)).collect();
                if let Some(el) = self.els.get(&id) {
                    set_children(el, &wanted);
                }
            }
            Op::Remove { id } => {
                if let Some(el) = self.els.remove(&id) {
                    el.remove();
                }
            }
            Op::Focus { id, field } => self.focus(id, field),
            Op::Announce { text, assertive } => {
                let region = if assertive {
                    &self.assertive
                } else {
                    &self.polite
                };
                // A browser says what a live region changes to; the same words again are not a
                // change, so they are told with a no-break space after them.
                let text = if region.text_content().as_deref() == Some(text.as_str()) {
                    format!("{text}\u{a0}")
                } else {
                    text
                };
                region.set_text_content(Some(&text));
            }
        }
    }

    /// The focus is on node `id`. A text field has the keyboard through the page's text input
    /// (`text.rs`), which is given the field's name; anything else takes the page's focus.
    fn focus(&self, id: u64, field: bool) {
        let Some(el) = self.els.get(&id) else {
            return;
        };
        let ime =
            document().and_then(|d| d.query_selector("textarea[data-weft-ime]").ok().flatten());
        if let Some(area) = &ime {
            // The text input is a thing to hear only while it is the field being typed in.
            if field {
                let _ = area.remove_attribute("aria-hidden");
                match el.get_attribute("aria-label") {
                    Some(l) => {
                        let _ = area.set_attribute("aria-label", &l);
                    }
                    None => {
                        let _ = area.remove_attribute("aria-label");
                    }
                }
                match el.get_attribute("aria-description") {
                    Some(d) => {
                        let _ = area.set_attribute("aria-description", &d);
                    }
                    None => {
                        let _ = area.remove_attribute("aria-description");
                    }
                }
            } else {
                let _ = area.set_attribute("aria-hidden", "true");
                let _ = area.remove_attribute("aria-label");
                let _ = area.remove_attribute("aria-description");
            }
        }
        if field {
            return;
        }
        if let Ok(html) = el.clone().dyn_into::<HtmlElement>() {
            let options = web_sys::FocusOptions::new();
            options.set_prevent_scroll(true);
            self.focusing.set(Some(id));
            let _ = html.focus_with_options(&options);
            // The browser sends no event for what was already focused.
            if document()
                .and_then(|d| d.active_element())
                .is_none_or(|a| a != *el)
            {
                self.focusing.set(None);
            }
        }
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        self.container.remove();
    }
}

/// The text of an element, kept as its first child so that the elements and buttons after it are
/// not touched.
fn set_text(el: &Element, text: &str) {
    let first = el.first_child();
    match first {
        Some(n) if n.node_type() == Node::TEXT_NODE => {
            if text.is_empty() {
                let _ = el.remove_child(&n);
            } else {
                n.set_node_value(Some(text));
            }
        }
        _ if text.is_empty() => {}
        first => {
            if let Some(doc) = document() {
                let _ = el.insert_before(&doc.create_text_node(text), first.as_ref());
            }
        }
    }
}

/// Whether the element is a button of a custom action (and not a node's element).
fn is_action(el: &Element) -> bool {
    el.has_attribute("data-weft-custom")
}

/// The buttons of the custom actions an element lists, last in it.
fn set_actions(el: &Element, names: &[String]) {
    let mut at = el.first_element_child();
    while let Some(child) = at {
        at = child.next_element_sibling();
        if is_action(&child) {
            child.remove();
        }
    }
    for (k, name) in names.iter().enumerate() {
        if let Ok(button) = make("button") {
            button.set_text_content(Some(name));
            attrs(&button, &[("type", "button"), ("tabindex", "-1")]);
            let _ = button.set_attribute("data-weft-custom", &k.to_string());
            let _ = el.append_child(&button);
        }
    }
}

/// The first element at or after `at` that is a node's and not a custom action's button.
fn next_node(mut at: Option<Element>) -> Option<Element> {
    while let Some(e) = at {
        if !is_action(&e) {
            return Some(e);
        }
        at = e.next_element_sibling();
    }
    None
}

/// Puts `wanted`, in this order, as the node elements in `el`, before the buttons of custom
/// actions. One that is somewhere else is moved here; one in `el` that is not wanted is taken
/// out (it is a node that went, or one that another element now has).
fn set_children(el: &Element, wanted: &[&Element]) {
    let mut cursor = next_node(el.first_element_child());
    let mut at = el.first_element_child();
    while let Some(e) = &at {
        if is_action(e) {
            break;
        }
        at = e.next_element_sibling();
    }
    let anchor = at;
    for want in wanted {
        if cursor.as_ref() == Some(*want) {
            cursor = next_node(want.next_element_sibling());
            continue;
        }
        let before: Option<Node> = cursor.clone().or_else(|| anchor.clone()).map(Into::into);
        let _ = el.insert_before(want, before.as_ref());
    }
    while let Some(left) = cursor {
        cursor = next_node(left.next_element_sibling());
        let _ = el.remove_child(&left);
    }
}

/// Sends a key typed on an element of the page on to the canvas, as the same key.
fn forward(canvas: &HtmlCanvasElement, e: &KeyboardEvent) {
    // Enter and Space on a button press it, as they do on any button.
    if let Some(at) = e.target().and_then(|t| t.dyn_into::<Element>().ok())
        && is_action(&at)
        && matches!(e.key().as_str(), "Enter" | " ")
    {
        return;
    }
    let init = KeyboardEventInit::new();
    init.set_key(&e.key());
    init.set_code(&e.code());
    init.set_location(e.location());
    init.set_repeat(e.repeat());
    init.set_ctrl_key(e.ctrl_key());
    init.set_alt_key(e.alt_key());
    init.set_shift_key(e.shift_key());
    init.set_meta_key(e.meta_key());
    init.set_bubbles(true);
    init.set_cancelable(true);
    if let Ok(copy) = KeyboardEvent::new_with_keyboard_event_init_dict(&e.type_(), &init) {
        e.prevent_default();
        e.stop_propagation();
        let _ = canvas.dispatch_event(&copy);
    }
}
