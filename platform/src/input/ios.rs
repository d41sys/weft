//! iOS's soft keyboard: a view of the program's own that is the first responder while a field
//! takes text, and answers the system's text input protocol (`UITextInput`) from the scene.
//!
//! The window library's view takes only `UIKeyInput` (insert text, delete backward), which gives
//! a keyboard no marked text: a composition in Japanese or Chinese, or the word a correction
//! is about to replace, cannot be shown. This view reports the document (`Scene::ime_text`), the
//! selection and the marked range in UTF-16 units, as the protocol counts, and takes the keyboard's
//! `setMarkedText`, `insertText`, `unmarkText` and `replaceRange` as `Scene::ime_marked`,
//! `ime_insert` and `ime_unmark`. The view is a subview of the window's, one pixel in size and not
//! drawn; the scene draws the field.
//!
//! Positions and ranges are objects (`UITextPosition`, `UITextRange`); here they are subclasses
//! that hold a number of UTF-16 units, made with the runtime's class builder. The class of the
//! view is made once, and there is one window with one view: what the view needs of the program
//! is in a thread-local, as `mac.rs` does.

// The class builder's variables are read through the runtime's plain accessors, which are
// marked deprecated for a typed `Ivar` that cannot be had for a class made at run time.
#![allow(deprecated)]

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};
use web_time::Instant;
use weft_base::Rect;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::arrival::Arrival;
use crate::scene::Scene;
use crate::softkeys::{Document, SceneDocument, Snapshot};
use crate::{KeyEvent, Mods};

/// The window's keyboard view as the host names it. There is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct View(usize);

struct Client {
    scene: Rc<RefCell<dyn Scene>>,
    window: Arc<Window>,
    /// The view the keyboard talks to.
    field: Retained<AnyObject>,
    /// Something takes text now: the view is the first responder.
    enabled: Cell<bool>,
    /// When text came in that the host has not drawn yet.
    activity: Arrival,
    /// The document as the keyboard last saw it, so that a change of the scene's own is told.
    seen: RefCell<Option<Snapshot>>,
    /// Where the caret is, for the places the keyboard asks for.
    caret: Cell<Option<Rect>>,
}

thread_local! {
    static CLIENT: RefCell<Option<Rc<Client>>> = const { RefCell::new(None) };
}

fn client(view: View) -> Option<Rc<Client>> {
    CLIENT
        .with(|c| c.borrow().clone())
        .filter(|c| Retained::as_ptr(&c.field) as usize == view.0)
}

fn current() -> Option<Rc<Client>> {
    CLIENT.with(|c| c.borrow().clone())
}

/// A number of UTF-16 units, wrapped as the protocol's position and range.
fn position(offset: usize) -> *mut AnyObject {
    let class = classes().position;
    // SAFETY: the class declares the `offset` variable and no initialiser needs to run.
    unsafe {
        let obj: Retained<AnyObject> = msg_send![msg_send![class, alloc], init];
        let obj = Retained::into_raw(obj);
        *(*obj).get_mut_ivar::<usize>("offset") = offset;
        Retained::autorelease_return(Retained::from_raw(obj).expect("a made object"))
    }
}

fn range(r: Range<usize>) -> *mut AnyObject {
    let class = classes().range;
    // SAFETY: as `position`.
    unsafe {
        let obj: Retained<AnyObject> = msg_send![msg_send![class, alloc], init];
        let obj = Retained::into_raw(obj);
        *(*obj).get_mut_ivar::<usize>("from") = r.start;
        *(*obj).get_mut_ivar::<usize>("to") = r.end;
        Retained::autorelease_return(Retained::from_raw(obj).expect("a made object"))
    }
}

/// The units a position object holds; a null or foreign object is the start.
fn offset_of(position: *const AnyObject) -> usize {
    if position.is_null() {
        return 0;
    }
    // SAFETY: the keyboard hands back positions this view made.
    unsafe {
        let obj = &*position;
        if obj.class().name() != classes().position.name() {
            return 0;
        }
        *obj.get_ivar::<usize>("offset")
    }
}

fn span_of(range: *const AnyObject) -> Option<Range<usize>> {
    if range.is_null() {
        return None;
    }
    // SAFETY: as `offset_of`.
    unsafe {
        let obj = &*range;
        if obj.class().name() != classes().range.name() {
            return None;
        }
        let (a, b) = (*obj.get_ivar::<usize>("from"), *obj.get_ivar::<usize>("to"));
        Some(a.min(b)..a.max(b))
    }
}

struct Classes {
    position: &'static AnyClass,
    range: &'static AnyClass,
    field: &'static AnyClass,
}

fn classes() -> &'static Classes {
    static CLASSES: OnceLock<Classes> = OnceLock::new();
    CLASSES.get_or_init(|| Classes {
        position: position_class(),
        range: range_class(),
        field: field_class(),
    })
}

fn position_class() -> &'static AnyClass {
    let mut b = ClassBuilder::new(c"WeftTextPosition", class!(UITextPosition))
        .expect("the class name is free");
    b.add_ivar::<usize>(c"offset");
    b.register()
}

fn range_class() -> &'static AnyClass {
    let mut b =
        ClassBuilder::new(c"WeftTextRange", class!(UITextRange)).expect("the class name is free");
    b.add_ivar::<usize>(c"from");
    b.add_ivar::<usize>(c"to");
    extern "C" fn start(this: &AnyObject, _: Sel) -> *mut AnyObject {
        // SAFETY: the variable is declared above.
        position(unsafe { *this.get_ivar::<usize>("from") })
    }
    extern "C" fn end(this: &AnyObject, _: Sel) -> *mut AnyObject {
        // SAFETY: as above.
        position(unsafe { *this.get_ivar::<usize>("to") })
    }
    extern "C" fn is_empty(this: &AnyObject, _: Sel) -> Bool {
        // SAFETY: as above.
        Bool::new(unsafe { *this.get_ivar::<usize>("from") == *this.get_ivar::<usize>("to") })
    }
    // SAFETY: the signatures are the properties' getters.
    unsafe {
        b.add_method(sel!(start), start as extern "C" fn(_, _) -> _);
        b.add_method(sel!(end), end as extern "C" fn(_, _) -> _);
        b.add_method(sel!(isEmpty), is_empty as extern "C" fn(_, _) -> _);
    }
    b.register()
}

// ---- What the view answers ----

/// Runs `f` on the scene's document, `None` when the scene is in use (the system calls between
/// the host's events, so that is not expected) or has no field that takes text.
fn with_doc<R>(f: impl FnOnce(&mut SceneDocument<'_>, &Client) -> R) -> Option<R> {
    let client = current()?;
    let mut scene = client.scene.try_borrow_mut().ok()?;
    let mut doc = SceneDocument(&mut *scene);
    Some(f(&mut doc, &client))
}

fn snapshot() -> Option<Snapshot> {
    with_doc(|doc, _| doc.snapshot()).flatten()
}

/// The edit the keyboard made was applied: what it holds now is what the scene made of it.
fn applied() {
    if let Some(client) = current() {
        client.activity.note();
        let now = snapshot();
        *client.seen.borrow_mut() = now;
    }
}

fn nsstring(s: &str) -> *mut AnyObject {
    Retained::autorelease_return(NSString::from_str(s)).cast()
}

fn field_class() -> &'static AnyClass {
    let mut b =
        ClassBuilder::new(c"WeftTextInput", class!(UIView)).expect("the class name is free");
    b.add_ivar::<*mut AnyObject>(c"delegate");
    b.add_ivar::<*mut AnyObject>(c"tokenizer");
    if let Some(p) = AnyProtocol::get(c"UITextInput") {
        b.add_protocol(p);
    }

    extern "C" fn can_become(_: &AnyObject, _: Sel) -> Bool {
        Bool::YES
    }
    extern "C" fn has_text(_: &AnyObject, _: Sel) -> Bool {
        Bool::new(snapshot().is_some_and(|s| !s.text.is_empty()))
    }
    extern "C" fn insert_text(_: &AnyObject, _: Sel, text: &NSString) {
        let text = text.to_string();
        if text == "\n" {
            // Return is a key of the field (it commits, or breaks a line in a multi-line one).
            if let Some(client) = current() {
                if let Ok(mut scene) = client.scene.try_borrow_mut() {
                    scene.key_down(&KeyEvent {
                        key: "Enter".into(),
                        mods: Mods::default(),
                    });
                }
                client.activity.note();
            }
            return;
        }
        with_doc(|doc, _| {
            // Text typed over a composition ends it.
            doc.insert(&text, None);
        });
        applied();
    }
    extern "C" fn delete_backward(_: &AnyObject, _: Sel) {
        if let Some(client) = current() {
            if let Ok(mut scene) = client.scene.try_borrow_mut() {
                scene.key_down(&KeyEvent {
                    key: "Backspace".into(),
                    mods: Mods::default(),
                });
            }
            client.activity.note();
        }
        applied();
    }
    extern "C" fn text_in_range(_: &AnyObject, _: Sel, r: *const AnyObject) -> *mut AnyObject {
        let Some(span) = span_of(r) else {
            return std::ptr::null_mut();
        };
        let text = with_doc(|_, c| {
            c.scene
                .try_borrow_mut()
                .ok()
                .and_then(|mut s| s.ime_text(span))
        })
        .flatten();
        match text {
            Some((text, _)) => nsstring(&text),
            None => nsstring(""),
        }
    }
    extern "C" fn replace_range(_: &AnyObject, _: Sel, r: *const AnyObject, text: &NSString) {
        let Some(span) = span_of(r) else { return };
        let text = text.to_string();
        with_doc(|doc, _| doc.insert(&text, Some(span)));
        applied();
    }
    extern "C" fn selected_range(_: &AnyObject, _: Sel) -> *mut AnyObject {
        match snapshot() {
            Some(s) => range(s.selection),
            None => range(0..0),
        }
    }
    extern "C" fn set_selected_range(_: &AnyObject, _: Sel, _r: *const AnyObject) {
        // The caret is moved by the scene's own pointer handling; the keyboard's wish to move it
        // (a space bar drag) is not taken.
    }
    extern "C" fn marked_range(_: &AnyObject, _: Sel) -> *mut AnyObject {
        match snapshot().and_then(|s| s.compose) {
            Some(r) => range(r),
            None => std::ptr::null_mut(),
        }
    }
    extern "C" fn marked_style(_: &AnyObject, _: Sel) -> *mut AnyObject {
        std::ptr::null_mut()
    }
    extern "C" fn set_marked_style(_: &AnyObject, _: Sel, _: *const AnyObject) {}
    extern "C" fn set_marked_text(_: &AnyObject, _: Sel, text: *const NSString, selected: NSRange) {
        // SAFETY: the keyboard passes a string or nothing.
        let text = unsafe { text.as_ref() }
            .map(|t| t.to_string())
            .unwrap_or_default();
        let sel = selected.location..selected.location + selected.length;
        with_doc(|doc, _| {
            if text.is_empty() {
                // An empty mark is the end of the composition and the removal of what it held.
                doc.marked("", 0..0, None);
                doc.unmark();
            } else {
                doc.marked(&text, sel, None);
            }
        });
        applied();
    }
    extern "C" fn unmark(_: &AnyObject, _: Sel) {
        with_doc(|doc, _| doc.unmark());
        applied();
    }
    extern "C" fn beginning(_: &AnyObject, _: Sel) -> *mut AnyObject {
        position(0)
    }
    extern "C" fn end(_: &AnyObject, _: Sel) -> *mut AnyObject {
        position(length())
    }
    extern "C" fn range_from_to(
        _: &AnyObject,
        _: Sel,
        a: *const AnyObject,
        b: *const AnyObject,
    ) -> *mut AnyObject {
        let (a, b) = (offset_of(a), offset_of(b));
        range(a.min(b)..a.max(b))
    }
    extern "C" fn position_offset(
        _: &AnyObject,
        _: Sel,
        p: *const AnyObject,
        by: isize,
    ) -> *mut AnyObject {
        let to = offset_of(p) as isize + by;
        if to < 0 || to as usize > length() {
            return std::ptr::null_mut();
        }
        position(to as usize)
    }
    extern "C" fn position_direction(
        _: &AnyObject,
        _: Sel,
        p: *const AnyObject,
        direction: isize,
        by: isize,
    ) -> *mut AnyObject {
        // UITextLayoutDirection: right 2, left 3, up 4, down 5; one line is the whole field.
        let by = match direction {
            3 | 4 => -by,
            _ => by,
        };
        let to = (offset_of(p) as isize + by).clamp(0, length() as isize);
        position(to as usize)
    }
    extern "C" fn compare(
        _: &AnyObject,
        _: Sel,
        a: *const AnyObject,
        b: *const AnyObject,
    ) -> isize {
        // NSComparisonResult: ascending -1, same 0, descending 1.
        match offset_of(a).cmp(&offset_of(b)) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    }
    extern "C" fn offset_from(
        _: &AnyObject,
        _: Sel,
        a: *const AnyObject,
        b: *const AnyObject,
    ) -> isize {
        offset_of(b) as isize - offset_of(a) as isize
    }
    extern "C" fn delegate(this: &AnyObject, _: Sel) -> *mut AnyObject {
        // SAFETY: declared above.
        unsafe { *this.get_ivar::<*mut AnyObject>("delegate") }
    }
    extern "C" fn set_delegate(this: &AnyObject, _: Sel, d: *mut AnyObject) {
        // SAFETY: declared above; the delegate is a weak reference by the protocol's contract,
        // and is not retained here either.
        unsafe {
            let slot = (this as *const AnyObject as *mut AnyObject)
                .as_mut()
                .expect("not null")
                .get_mut_ivar::<*mut AnyObject>("delegate");
            *slot = d;
        }
    }
    extern "C" fn tokenizer(this: &AnyObject, _: Sel) -> *mut AnyObject {
        // SAFETY: declared above; the tokenizer is made once and kept by the view.
        unsafe {
            let slot = (this as *const AnyObject as *mut AnyObject)
                .as_mut()
                .expect("not null")
                .get_mut_ivar::<*mut AnyObject>("tokenizer");
            if slot.is_null() {
                let t: Retained<AnyObject> = msg_send![
                    msg_send![class!(UITextInputStringTokenizer), alloc],
                    initWithTextInput: this
                ];
                *slot = Retained::into_raw(t);
            }
            *slot
        }
    }
    extern "C" fn farthest(
        _: &AnyObject,
        _: Sel,
        r: *const AnyObject,
        direction: isize,
    ) -> *mut AnyObject {
        let span = span_of(r).unwrap_or(0..0);
        position(if matches!(direction, 3 | 4) {
            span.start
        } else {
            span.end
        })
    }
    extern "C" fn extend(
        _: &AnyObject,
        _: Sel,
        p: *const AnyObject,
        direction: isize,
    ) -> *mut AnyObject {
        let at = offset_of(p);
        if matches!(direction, 3 | 4) {
            range(0..at)
        } else {
            range(at..length())
        }
    }
    extern "C" fn writing_direction(_: &AnyObject, _: Sel, _: *const AnyObject, _: isize) -> isize {
        // NSWritingDirectionNatural
        -1
    }
    extern "C" fn set_writing_direction(_: &AnyObject, _: Sel, _: isize, _: *const AnyObject) {}
    extern "C" fn first_rect(_: &AnyObject, _: Sel, _: *const AnyObject) -> NSRect {
        caret_rect()
    }
    extern "C" fn caret_for(_: &AnyObject, _: Sel, _: *const AnyObject) -> NSRect {
        caret_rect()
    }
    extern "C" fn selection_rects(_: &AnyObject, _: Sel, _: *const AnyObject) -> *mut AnyObject {
        // SAFETY: an empty array.
        unsafe {
            let a: Retained<AnyObject> = msg_send![class!(NSArray), array];
            Retained::autorelease_return(a)
        }
    }
    extern "C" fn range_at_point(_: &AnyObject, _: Sel, _: NSPoint) -> *mut AnyObject {
        let at = snapshot().map_or(0, |s| s.selection.end);
        range(at..at)
    }
    extern "C" fn closest_point(_: &AnyObject, _: Sel, _: NSPoint) -> *mut AnyObject {
        position(snapshot().map_or(0, |s| s.selection.end))
    }
    extern "C" fn closest_point_in(
        _: &AnyObject,
        _: Sel,
        _: NSPoint,
        r: *const AnyObject,
    ) -> *mut AnyObject {
        position(span_of(r).map_or(0, |s| s.end))
    }

    // SAFETY: each signature is the one the protocol declares for the selector (object arguments
    // and results are object pointers; NSInteger is `isize`; the structs are CGRect and CGPoint).
    unsafe {
        b.add_method(
            sel!(canBecomeFirstResponder),
            can_become as extern "C" fn(_, _) -> _,
        );
        b.add_method(sel!(hasText), has_text as extern "C" fn(_, _) -> _);
        b.add_method(sel!(insertText:), insert_text as extern "C" fn(_, _, _));
        b.add_method(sel!(deleteBackward), delete_backward as extern "C" fn(_, _));
        b.add_method(
            sel!(textInRange:),
            text_in_range as extern "C" fn(_, _, _) -> _,
        );
        b.add_method(
            sel!(replaceRange:withText:),
            replace_range as extern "C" fn(_, _, _, _),
        );
        b.add_method(
            sel!(selectedTextRange),
            selected_range as extern "C" fn(_, _) -> _,
        );
        b.add_method(
            sel!(setSelectedTextRange:),
            set_selected_range as extern "C" fn(_, _, _),
        );
        b.add_method(
            sel!(markedTextRange),
            marked_range as extern "C" fn(_, _) -> _,
        );
        b.add_method(
            sel!(markedTextStyle),
            marked_style as extern "C" fn(_, _) -> _,
        );
        b.add_method(
            sel!(setMarkedTextStyle:),
            set_marked_style as extern "C" fn(_, _, _),
        );
        b.add_method(
            sel!(setMarkedText:selectedRange:),
            set_marked_text as extern "C" fn(_, _, _, _),
        );
        b.add_method(sel!(unmarkText), unmark as extern "C" fn(_, _));
        b.add_method(
            sel!(beginningOfDocument),
            beginning as extern "C" fn(_, _) -> _,
        );
        b.add_method(sel!(endOfDocument), end as extern "C" fn(_, _) -> _);
        b.add_method(
            sel!(textRangeFromPosition:toPosition:),
            range_from_to as extern "C" fn(_, _, _, _) -> _,
        );
        b.add_method(
            sel!(positionFromPosition:offset:),
            position_offset as extern "C" fn(_, _, _, _) -> _,
        );
        b.add_method(
            sel!(positionFromPosition:inDirection:offset:),
            position_direction as extern "C" fn(_, _, _, _, _) -> _,
        );
        b.add_method(
            sel!(comparePosition:toPosition:),
            compare as extern "C" fn(_, _, _, _) -> _,
        );
        b.add_method(
            sel!(offsetFromPosition:toPosition:),
            offset_from as extern "C" fn(_, _, _, _) -> _,
        );
        b.add_method(sel!(inputDelegate), delegate as extern "C" fn(_, _) -> _);
        b.add_method(
            sel!(setInputDelegate:),
            set_delegate as extern "C" fn(_, _, _),
        );
        b.add_method(sel!(tokenizer), tokenizer as extern "C" fn(_, _) -> _);
        b.add_method(
            sel!(positionWithinRange:farthestInDirection:),
            farthest as extern "C" fn(_, _, _, _) -> _,
        );
        b.add_method(
            sel!(characterRangeByExtendingPosition:inDirection:),
            extend as extern "C" fn(_, _, _, _) -> _,
        );
        b.add_method(
            sel!(baseWritingDirectionForPosition:inDirection:),
            writing_direction as extern "C" fn(_, _, _, _) -> _,
        );
        b.add_method(
            sel!(setBaseWritingDirection:forRange:),
            set_writing_direction as extern "C" fn(_, _, _, _),
        );
        b.add_method(
            sel!(firstRectForRange:),
            first_rect as extern "C" fn(_, _, _) -> _,
        );
        b.add_method(
            sel!(caretRectForPosition:),
            caret_for as extern "C" fn(_, _, _) -> _,
        );
        b.add_method(
            sel!(selectionRectsForRange:),
            selection_rects as extern "C" fn(_, _, _) -> _,
        );
        b.add_method(
            sel!(characterRangeAtPoint:),
            range_at_point as extern "C" fn(_, _, _) -> _,
        );
        b.add_method(
            sel!(closestPositionToPoint:),
            closest_point as extern "C" fn(_, _, _) -> _,
        );
        b.add_method(
            sel!(closestPositionToPoint:withinRange:),
            closest_point_in as extern "C" fn(_, _, _, _) -> _,
        );
    }
    b.register()
}

/// The length of the document in UTF-16 units.
fn length() -> usize {
    snapshot().map_or(0, |s| s.text.encode_utf16().count())
}

fn caret_rect() -> NSRect {
    let r = current()
        .and_then(|c| c.caret.get())
        .unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0));
    NSRect::new(
        NSPoint::new(f64::from(r.x), f64::from(r.y)),
        NSSize::new(f64::from(r.w.max(1.0)), f64::from(r.h.max(1.0))),
    )
}

// ---- What the host does ----

/// Puts a keyboard view in the window's view, and names it.
pub(crate) fn install(window: &Arc<Window>, scene: Rc<RefCell<dyn Scene>>) -> Option<View> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::UiKit(h) = handle.as_raw() else {
        return None;
    };
    // SAFETY: the handle's view is the window's, which lives as long as the window.
    let parent: &AnyObject = unsafe { h.ui_view.cast::<AnyObject>().as_ref() };
    // SAFETY: a view made on the main thread (the host runs there), added to the window's view.
    let field: Retained<AnyObject> = unsafe {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0, 1.0));
        let field: Retained<AnyObject> =
            msg_send![msg_send![classes().field, alloc], initWithFrame: frame];
        let _: () = msg_send![&*field, setAlpha: 0.0f64];
        let _: () = msg_send![&*field, setUserInteractionEnabled: false];
        let _: () = msg_send![parent, addSubview: &*field];
        field
    };
    let view = View(Retained::as_ptr(&field) as usize);
    let client = Rc::new(Client {
        scene,
        window: Arc::clone(window),
        field,
        enabled: Cell::new(false),
        activity: Arrival::default(),
        seen: RefCell::new(None),
        caret: Cell::new(None),
    });
    CLIENT.with(|c| *c.borrow_mut() = Some(client));
    Some(view)
}

/// The window is gone: the keyboard view is taken out and reaches no scene.
pub(crate) fn uninstall(view: View) {
    let client = client(view);
    CLIENT.with(|c| *c.borrow_mut() = None);
    if let Some(client) = client {
        // SAFETY: plain messages to a view this made.
        unsafe {
            let _: bool = msg_send![&*client.field, resignFirstResponder];
            let _: () = msg_send![&*client.field, removeFromSuperview];
        }
        let _ = &client.window;
    }
}

/// The keyboard is up while a field takes text: the view is the first responder.
pub(crate) fn set_enabled(view: View, on: bool) {
    let Some(c) = client(view) else { return };
    if c.enabled.replace(on) == on {
        return;
    }
    *c.seen.borrow_mut() = None;
    // SAFETY: plain messages to the view this made.
    unsafe {
        if on {
            let _: bool = msg_send![&*c.field, becomeFirstResponder];
        } else {
            let _: bool = msg_send![&*c.field, resignFirstResponder];
        }
    }
}

pub(crate) fn take_activity(view: View) -> Option<Instant> {
    client(view)?.activity.take()
}

/// The scene dropped the marked text: the keyboard is told its document changed (it asks again
/// and finds nothing marked).
pub(crate) fn discard_marked(view: View) {
    notify(view, true);
}

/// The caret moved: the keyboard asks again where it is.
pub(crate) fn invalidate_coordinates(view: View, area: Option<Rect>) {
    if let Some(c) = client(view) {
        c.caret.set(area);
        notify(view, false);
    }
}

/// What the app did to the field (or the scene did to its marked text) is told to the keyboard
/// when it is not the document it saw last, and the text the keyboard edited reports itself.
/// True when text came in from the keyboard.
pub(crate) fn sync(view: View) -> bool {
    let Some(c) = client(view) else {
        return false;
    };
    if !c.enabled.get() {
        return false;
    }
    let now = snapshot();
    let changed = *c.seen.borrow() != now;
    if changed {
        *c.seen.borrow_mut() = now;
        notify(view, true);
    }
    c.activity.waits()
}

/// Tells the input delegate the text (or just the selection) changed from under the keyboard.
fn notify(view: View, text: bool) {
    let Some(c) = client(view) else { return };
    // SAFETY: the delegate is the keyboard's, set by it through `setInputDelegate:` and valid
    // until it sets another.
    unsafe {
        let delegate: *mut AnyObject = *c.field.get_ivar::<*mut AnyObject>("delegate");
        let Some(delegate) = delegate.as_ref() else {
            return;
        };
        if text {
            let _: () = msg_send![delegate, textWillChange: &*c.field];
            let _: () = msg_send![delegate, textDidChange: &*c.field];
        } else {
            let _: () = msg_send![delegate, selectionWillChange: &*c.field];
            let _: () = msg_send![delegate, selectionDidChange: &*c.field];
        }
    }
}
