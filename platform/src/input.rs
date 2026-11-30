//! The window view's side of the system's text input protocol.
//!
//! winit's view takes what an input method says and passes on a part of it: the text being
//! composed and the text committed, with no place of its own to say where, and no answer to what
//! the text around the caret is. An input method that rewrites letters that are already typed
//! (a tone put on an earlier vowel in Vietnamese Telex) names them by a range in the document
//! and needs to read the text to know them; winit drops the range, so the rewrite lands in
//! the wrong place. So the view answers the protocol itself: `insertText:replacementRange:`,
//! `setMarkedText:selectedRange:replacementRange:`, `unmarkText`, `hasMarkedText`, `markedRange`,
//! `selectedRange`, `attributedSubstringForProposedRange:actualRange:`,
//! `firstRectForCharacterRange:actualRange:`, `characterIndexForPoint:` and
//! `doCommandBySelector:`, with the scene (`Scene::ime_*`) behind them, and `keyDown:`, which
//! offers a key to the input method first and passes it on as a key when the input method
//! left it alone.
//!
//! The view is winit's, made by it and owned by its window, so it cannot be subclassed in
//! the way a view is: its class is replaced by a subclass of it that adds no variable (the
//! way key-value observing does), and the methods above are the subclass's. Everything else
//! about the view stays winit's: the pointer, the modifiers, the key releases, the drawing.
//!
//! The system calls these methods between the events of the loop, not inside them, so the
//! scene is shared with the host (`Rc<RefCell<..>>`) and the calls borrow it for as long as
//! they take. A call that comes while the host holds the scene (the system asking in reply to
//! something the host did) gets the answer of a view with no text: nothing marked, nothing
//! found.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use objc2::declare::ClassBuilder;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{class, msg_send, msg_send_id, sel};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::scene::{KeyEvent, Mods, Scene};

/// What the protocol uses for "no place".
const NOT_FOUND: usize = isize::MAX as usize;

/// The name winit gives its view, and the name of the subclass that takes its place.
const WINIT_VIEW: &str = "WinitView";
const WEFT_VIEW: &str = "WeftTextView";

/// The bits of `NSEvent.modifierFlags` that matter.
pub(crate) const SHIFT: usize = 1 << 17;
pub(crate) const CONTROL: usize = 1 << 18;
pub(crate) const OPTION: usize = 1 << 19;
pub(crate) const COMMAND: usize = 1 << 20;

struct Client {
    scene: Rc<RefCell<dyn Scene>>,
    window: Arc<Window>,
    view: Retained<AnyObject>,
}

/// What the input method did with the key being offered to it.
#[derive(Clone, Copy, Default)]
struct Outcome {
    /// It called the view: the key was for it, whatever it did.
    touched: bool,
    /// It sent a command the scene does not know: the key is a key.
    forward: bool,
}

thread_local! {
    static CLIENT: RefCell<Option<Client>> = const { RefCell::new(None) };
    /// Something takes text now: keys are offered to the input method.
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    /// Text came in since the host last drew.
    static ACTIVITY: Cell<bool> = const { Cell::new(false) };
    static OUTCOME: Cell<Outcome> = const { Cell::new(Outcome { touched: false, forward: false }) };
    /// Shift is held on the key being offered to the input method.
    static SHIFT_HELD: Cell<bool> = const { Cell::new(false) };
}

/// Puts the view of `window` in charge of answering the text input protocol from `scene`.
/// False when the window's view is not the one this is made for.
pub(crate) fn install(window: &Arc<Window>, scene: Rc<RefCell<dyn Scene>>) -> bool {
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else {
        return false;
    };
    // SAFETY: the handle's view is the window's content view, which lives as long as the window.
    let view: &AnyObject = unsafe { h.ns_view.cast::<AnyObject>().as_ref() };
    if !is_winit_view(view.class()) {
        return false;
    }
    let Some(class) = subclass(view.class()) else {
        return false;
    };
    // SAFETY: the class is a subclass of the view's, adds no variable, and overrides methods
    // with the signatures they have (checked when they are added).
    unsafe { AnyObject::set_class(view, class) };
    // SAFETY: `view` is a live object; retained, it outlives the window's use of it.
    let Some(view) = (unsafe { Retained::retain(view as *const AnyObject as *mut AnyObject) })
    else {
        return false;
    };
    CLIENT.with(|c| {
        *c.borrow_mut() = Some(Client {
            scene,
            window: Arc::clone(window),
            view,
        });
    });
    true
}

/// Whether `class` is the window's view class, or a subclass of it: the adapter for assistive
/// tools puts one of its own between.
fn is_winit_view(class: &AnyClass) -> bool {
    let mut class = Some(class);
    while let Some(c) = class {
        if c.name() == WINIT_VIEW {
            return true;
        }
        class = c.superclass();
    }
    false
}

fn subclass(superclass: &AnyClass) -> Option<&'static AnyClass> {
    static CLASS: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        let mut b = ClassBuilder::new(WEFT_VIEW, superclass)?;
        // SAFETY: each function has the arguments and the result its selector has in the
        // protocol (`NSTextInputClient`) and in `NSResponder`.
        unsafe {
            b.add_method(
                sel!(hasMarkedText),
                has_marked_text as extern "C" fn(*mut AnyObject, Sel) -> Bool,
            );
            b.add_method(
                sel!(markedRange),
                marked_range as extern "C" fn(*mut AnyObject, Sel) -> NSRange,
            );
            b.add_method(
                sel!(selectedRange),
                selected_range as extern "C" fn(*mut AnyObject, Sel) -> NSRange,
            );
            b.add_method(
                sel!(setMarkedText:selectedRange:replacementRange:),
                set_marked_text
                    as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, NSRange, NSRange),
            );
            b.add_method(
                sel!(unmarkText),
                unmark_text as extern "C" fn(*mut AnyObject, Sel),
            );
            b.add_method(
                sel!(attributedSubstringForProposedRange:actualRange:),
                attributed_substring
                    as extern "C" fn(*mut AnyObject, Sel, NSRange, *mut NSRange) -> *mut AnyObject,
            );
            b.add_method(
                sel!(characterIndexForPoint:),
                character_index_for_point as extern "C" fn(*mut AnyObject, Sel, NSPoint) -> usize,
            );
            b.add_method(
                sel!(firstRectForCharacterRange:actualRange:),
                first_rect as extern "C" fn(*mut AnyObject, Sel, NSRange, *mut NSRange) -> NSRect,
            );
            b.add_method(
                sel!(insertText:replacementRange:),
                insert_text as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, NSRange),
            );
            b.add_method(
                sel!(doCommandBySelector:),
                do_command as extern "C" fn(*mut AnyObject, Sel, Sel),
            );
            b.add_method(
                sel!(keyDown:),
                key_down as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject),
            );
        }
        Some(b.register())
    })
}

// ---- What the host does ----

/// Turns the offering of keys to the input method on or off: on while something takes text.
pub(crate) fn set_enabled(on: bool) {
    ENABLED.set(on);
}

/// Whether text came in from the input method since this was last asked.
pub(crate) fn take_activity() -> bool {
    ACTIVITY.replace(false)
}

/// The input method is told to drop what it has marked: the scene dropped it.
pub(crate) fn discard_marked() {
    with_context(|ctx| {
        // SAFETY: a plain message to the view's input context.
        let _: () = unsafe { msg_send![ctx, discardMarkedText] };
    });
}

/// The input method is told that where its candidates go changed.
pub(crate) fn invalidate_coordinates() {
    with_context(|ctx| {
        // SAFETY: as above.
        let _: () = unsafe { msg_send![ctx, invalidateCharacterCoordinates] };
    });
}

fn with_context(f: impl FnOnce(&AnyObject)) {
    let view = CLIENT.with(|c| c.borrow().as_ref().map(|c| c.view.clone()));
    let Some(view) = view else { return };
    // SAFETY: `inputContext` is a plain getter that may return nothing.
    let ctx: Option<Retained<AnyObject>> = unsafe { msg_send_id![&*view, inputContext] };
    if let Some(ctx) = ctx {
        f(&ctx);
    }
}

// ---- Reaching the scene ----

/// Runs `f` on the scene; `None` when there is none or the host holds it.
fn with_scene<R>(f: impl FnOnce(&mut dyn Scene) -> R) -> Option<R> {
    CLIENT.with(|c| {
        let c = c.borrow();
        let client = c.as_ref()?;
        let mut scene = client.scene.try_borrow_mut().ok()?;
        Some(f(&mut *scene))
    })
}

/// The scene changed: a frame is wanted, and the next is of text that just came in.
fn changed() {
    ACTIVITY.set(true);
    CLIENT.with(|c| {
        if let Some(c) = c.borrow().as_ref() {
            c.window.request_redraw();
        }
    });
}

fn touched() {
    OUTCOME.with(|o| {
        let mut v = o.get();
        v.touched = true;
        o.set(v);
    });
}

// ---- Converting ----

/// The text of the string or attributed string the system hands over.
fn text_of(obj: &AnyObject) -> String {
    let attributed: Bool = unsafe { msg_send![obj, isKindOfClass: class!(NSAttributedString)] };
    if attributed.as_bool() {
        let s: Retained<NSString> = unsafe { msg_send_id![obj, string] };
        s.to_string()
    } else {
        // SAFETY: the protocol hands over an `NSString` or an `NSAttributedString`.
        unsafe { &*(obj as *const AnyObject as *const NSString) }.to_string()
    }
}

/// The range of the protocol as a range, `None` for "no place".
fn range_of(r: NSRange) -> Option<Range<usize>> {
    (r.location != NOT_FOUND).then(|| r.location..r.location.saturating_add(r.length))
}

fn ns_range(r: Option<Range<usize>>) -> NSRange {
    match r {
        Some(r) => NSRange::new(r.start, r.end.saturating_sub(r.start)),
        None => NSRange::new(NOT_FOUND, 0),
    }
}

// ---- The protocol ----

extern "C" fn has_marked_text(_this: *mut AnyObject, _: Sel) -> Bool {
    Bool::new(with_scene(|s| s.ime_marked_range().is_some()).unwrap_or(false))
}

extern "C" fn marked_range(_this: *mut AnyObject, _: Sel) -> NSRange {
    ns_range(with_scene(|s| s.ime_marked_range()).flatten())
}

extern "C" fn selected_range(_this: *mut AnyObject, _: Sel) -> NSRange {
    ns_range(with_scene(|s| s.ime_selected_range()).flatten())
}

extern "C" fn set_marked_text(
    _this: *mut AnyObject,
    _: Sel,
    string: *mut AnyObject,
    selected: NSRange,
    replacement: NSRange,
) {
    touched();
    let text = text_of(unsafe { &*string });
    // With no caret named, it is at the end of the marked text.
    let selected = range_of(selected).unwrap_or(usize::MAX..usize::MAX);
    let replace = range_of(replacement);
    if with_scene(|s| s.ime_marked(&text, selected, replace)).is_some() {
        changed();
    }
}

extern "C" fn unmark_text(_this: *mut AnyObject, _: Sel) {
    touched();
    if with_scene(|s| s.ime_unmark()).is_some() {
        changed();
    }
}

extern "C" fn insert_text(
    _this: *mut AnyObject,
    _: Sel,
    string: *mut AnyObject,
    replacement: NSRange,
) {
    let text = text_of(unsafe { &*string });
    // A control character is a key, not text (it comes here for some keys): the key goes on.
    if text.chars().next().is_some_and(char::is_control) {
        return;
    }
    touched();
    let replace = range_of(replacement);
    if with_scene(|s| s.ime_insert(&text, replace)).is_some() {
        changed();
    }
}

extern "C" fn do_command(_this: *mut AnyObject, _: Sel, command: Sel) {
    touched();
    let name = command.name();
    let name = if SHIFT_HELD.get() {
        with_shift(name)
    } else {
        name
    };
    match with_scene(|s| s.ime_command(name)) {
        Some(true) => changed(),
        _ => OUTCOME.with(|o| {
            let mut v = o.get();
            v.forward = true;
            o.set(v);
        }),
    }
}

/// The system names the command of Return the same with Shift held (an app is to look at the
/// modifiers of the event), so Shift+Enter would send what Enter sends. What Shift means for it
/// is a line break.
fn with_shift(command: &str) -> &str {
    match command {
        "insertNewline:" => "insertLineBreak:",
        other => other,
    }
}

extern "C" fn attributed_substring(
    _this: *mut AnyObject,
    _: Sel,
    range: NSRange,
    actual: *mut NSRange,
) -> *mut AnyObject {
    let Some(r) = range_of(range) else {
        return std::ptr::null_mut();
    };
    let Some(Some((text, found))) = with_scene(|s| s.ime_text(r)) else {
        return std::ptr::null_mut();
    };
    if !actual.is_null() {
        // SAFETY: the system passes a place for the range, or nothing.
        unsafe { *actual = ns_range(Some(found)) };
    }
    let string = NSString::from_str(&text);
    let alloc: Allocated<AnyObject> = unsafe { msg_send_id![class!(NSAttributedString), alloc] };
    let made: Retained<AnyObject> = unsafe { msg_send_id![alloc, initWithString: &*string] };
    Retained::autorelease_return(made)
}

/// In the view's own coordinates, which are the scene's: logical px from the top left (the
/// view is flipped).
extern "C" fn character_index_for_point(this: *mut AnyObject, _: Sel, screen: NSPoint) -> usize {
    // SAFETY: plain conversions between the screen, the window and the view.
    let this = unsafe { &*this };
    let at: NSPoint = unsafe {
        let window: Option<Retained<AnyObject>> = msg_send_id![this, window];
        let Some(window) = window else {
            return NOT_FOUND;
        };
        let in_window: NSPoint = msg_send![&*window, convertPointFromScreen: screen];
        msg_send![this, convertPoint: in_window, fromView: None::<&AnyObject>]
    };
    let at = weft_base::Point::new(at.x as f32, at.y as f32);
    with_scene(|s| s.ime_index_at(at))
        .flatten()
        .unwrap_or(NOT_FOUND)
}

extern "C" fn first_rect(
    this: *mut AnyObject,
    _: Sel,
    range: NSRange,
    actual: *mut NSRange,
) -> NSRect {
    let found = with_scene(|s| {
        let range = range_of(range).unwrap_or_else(|| {
            let at = s.ime_selected_range().map_or(0, |r| r.end);
            at..at
        });
        s.ime_rect(range.clone()).map(|r| (r, range))
    })
    .flatten();
    let Some((r, range)) = found else {
        return NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
    };
    if !actual.is_null() {
        // SAFETY: as above.
        unsafe { *actual = ns_range(Some(range)) };
    }
    let this = unsafe { &*this };
    let rect = NSRect::new(
        NSPoint::new(f64::from(r.x), f64::from(r.y)),
        NSSize::new(f64::from(r.w), f64::from(r.h)),
    );
    // SAFETY: plain conversions to the window and to the screen.
    unsafe {
        let in_window: NSRect = msg_send![this, convertRect: rect, toView: None::<&AnyObject>];
        let window: Option<Retained<AnyObject>> = msg_send_id![this, window];
        match window {
            Some(w) => msg_send![&*w, convertRectToScreen: in_window],
            None => in_window,
        }
    }
}

// ---- Keys ----

extern "C" fn key_down(this: *mut AnyObject, _: Sel, event: *mut AnyObject) {
    // SAFETY: the system passes the view and the event, alive for the call.
    let (this, event) = unsafe { (&*this, &*event) };
    // SAFETY: plain getters of the event.
    let flags: usize = unsafe { msg_send![event, modifierFlags] };
    let mods = mods_of(flags);
    // A chord with Command or Control is a shortcut: it does not compose.
    if ENABLED.get() && !mods.cmd && !mods.ctrl {
        OUTCOME.set(Outcome::default());
        SHIFT_HELD.set(mods.shift);
        // SAFETY: the system's own way to offer a key to the input method; it calls the
        // methods above while it runs.
        unsafe {
            let events: Retained<AnyObject> = msg_send_id![class!(NSArray), arrayWithObject: event];
            let _: () = msg_send![this, interpretKeyEvents: &*events];
        }
        SHIFT_HELD.set(false);
        let outcome = OUTCOME.replace(Outcome::default());
        let composing = with_scene(|s| s.ime_marked_range().is_some()).unwrap_or(false);
        // Text, a command and the keys an input method keeps for itself (it said nothing, but is
        // composing) are done with; the others are keys.
        if (outcome.touched && !outcome.forward) || (!outcome.touched && composing) {
            return;
        }
    }
    let Some(key) = key_name(event, mods) else {
        return;
    };
    if with_scene(|s| s.key_down(&KeyEvent { key, mods })).is_some() {
        changed();
    }
}

fn mods_of(flags: usize) -> Mods {
    Mods {
        shift: flags & SHIFT != 0,
        ctrl: flags & CONTROL != 0,
        alt: flags & OPTION != 0,
        cmd: flags & COMMAND != 0,
    }
}

/// The name of a key that is not a character, by the code of the key.
fn named_key(code: u16) -> Option<&'static str> {
    Some(match code {
        36 | 76 => "Enter",
        48 => "Tab",
        49 => "Space",
        51 => "Backspace",
        117 => "Delete",
        53 => "Escape",
        123 => "ArrowLeft",
        124 => "ArrowRight",
        125 => "ArrowDown",
        126 => "ArrowUp",
        115 => "Home",
        119 => "End",
        116 => "PageUp",
        121 => "PageDown",
        122 => "F1",
        120 => "F2",
        99 => "F3",
        118 => "F4",
        96 => "F5",
        97 => "F6",
        98 => "F7",
        100 => "F8",
        101 => "F9",
        109 => "F10",
        103 => "F11",
        111 => "F12",
        _ => return None,
    })
}

/// The name of the key of `event` as a `KeyEvent` has it: a named key, else the character it
/// types (with Shift, not with the other modifiers when one makes a chord).
fn key_name(event: &AnyObject, mods: Mods) -> Option<String> {
    // SAFETY: plain getters of the event.
    let code: u16 = unsafe { msg_send![event, keyCode] };
    if let Some(name) = named_key(code) {
        return Some(name.to_string());
    }
    let chars: Option<Retained<NSString>> = unsafe {
        if mods.cmd || mods.ctrl {
            msg_send_id![event, charactersIgnoringModifiers]
        } else {
            msg_send_id![event, characters]
        }
    };
    let text = chars?.to_string();
    (!text.is_empty() && !text.chars().any(char::is_control)).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_by_code() {
        assert_eq!(named_key(36), Some("Enter"));
        assert_eq!(named_key(76), Some("Enter"));
        assert_eq!(named_key(51), Some("Backspace"));
        assert_eq!(named_key(123), Some("ArrowLeft"));
        assert_eq!(named_key(122), Some("F1"));
        // The letter A.
        assert_eq!(named_key(0), None);
    }

    #[test]
    fn shift_makes_return_a_line_break() {
        assert_eq!(with_shift("insertNewline:"), "insertLineBreak:");
        assert_eq!(with_shift("insertBacktab:"), "insertBacktab:");
        assert_eq!(with_shift("moveLeft:"), "moveLeft:");
    }

    #[test]
    fn modifiers_from_flags() {
        let m = mods_of(SHIFT | COMMAND);
        assert!(m.shift && m.cmd && !m.ctrl && !m.alt);
        let m = mods_of(OPTION | CONTROL);
        assert!(m.alt && m.ctrl && !m.shift && !m.cmd);
        assert_eq!(mods_of(0), Mods::default());
    }

    #[test]
    fn ranges_of_the_protocol() {
        assert_eq!(range_of(NSRange::new(3, 2)), Some(3..5));
        assert_eq!(range_of(NSRange::new(NOT_FOUND, 0)), None);
        assert_eq!(
            range_of(NSRange::new(usize::MAX - 1, 9)),
            Some(usize::MAX - 1..usize::MAX)
        );
        assert_eq!(ns_range(Some(2..7)), NSRange::new(2, 5));
        assert_eq!(ns_range(None).location, NOT_FOUND);
    }
}
