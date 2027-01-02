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
//!
//! Every window has a view of its own and is a client of its own: what the system calls on a
//! view reaches the scene of that view's window, and what the host says (that a field takes text,
//! that marked text is to be dropped) goes to the view it names (`View`). A window that is
//! closed is no client any more, and what the system still asks of its view gets the answer of a
//! view with no text.

mod drop_target;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use objc2::declare::ClassBuilder;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSArray, NSPoint, NSRange, NSRect, NSSize, NSString};
use web_time::Instant;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::arrival::Arrival;
use crate::drag::Dragged;
use crate::scene::{EditCommand, KeyEvent, Mods, PreeditClause, Scene};

/// What the protocol uses for "no place".
const NOT_FOUND: usize = isize::MAX as usize;

/// AppKit attribute key for the clause index (`NSMarkedClauseSegmentAttributeName`).
const MARKED_CLAUSE_SEGMENT: &str = "NSMarkedClauseSegment";
/// AppKit attribute key for the underline style (`NSUnderlineStyleAttributeName`).
const UNDERLINE_STYLE: &str = "NSUnderline";
/// `NSUnderlineStyleThick` (`0x02`) in AppKit's `NSUnderlineStyle` bitmask.
const NS_UNDERLINE_STYLE_THICK: isize = 2;

/// The name winit gives its view, and the name of the subclass that takes its place.
const WINIT_VIEW: &std::ffi::CStr = c"WinitView";
const WEFT_VIEW: &std::ffi::CStr = c"WeftTextView";

/// The bits of `NSEvent.modifierFlags` that matter.
pub(crate) const SHIFT: usize = 1 << 17;
pub(crate) const CONTROL: usize = 1 << 18;
pub(crate) const OPTION: usize = 1 << 19;
pub(crate) const COMMAND: usize = 1 << 20;

/// A window's view as the host names it: the address of the view, which the client keeps alive
/// for as long as the window is a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct View(usize);

struct Client {
    scene: Rc<RefCell<dyn Scene>>,
    window: Arc<Window>,
    /// Held so that the address that names the view is not given to another object.
    _view: Retained<AnyObject>,
    /// Something takes text now: keys are offered to the input method.
    enabled: Cell<bool>,
    /// When text came in that the host has not drawn yet.
    activity: Arrival,
    incoming: RefCell<Option<Dragged>>,
}

/// What a command the input method sends does not say of the key it is for.
#[derive(Clone, Copy, Default)]
struct Offered {
    /// Shift is held on it.
    shift: bool,
    /// It is held, and the system types it again.
    repeat: bool,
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
    static CLIENTS: RefCell<HashMap<View, Rc<Client>>> = RefCell::new(HashMap::new());
    static OUTCOME: Cell<Outcome> = const { Cell::new(Outcome { touched: false, forward: false }) };
    /// The key being offered to the input method.
    static OFFERED: Cell<Offered> = const { Cell::new(Offered { shift: false, repeat: false }) };
}

/// Puts the view of `window` in charge of answering the text input protocol from `scene`, and
/// names it. `None` when the window's view is not the one this is made for.
pub(crate) fn install(window: &Arc<Window>, scene: Rc<RefCell<dyn Scene>>) -> Option<View> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::AppKit(h) = handle.as_raw() else {
        return None;
    };
    // SAFETY: the handle's view is the window's content view, which lives as long as the window.
    let view: &AnyObject = unsafe { h.ns_view.cast::<AnyObject>().as_ref() };
    if !is_winit_view(view.class()) {
        return None;
    }
    let class = subclass(view.class())?;
    // The class is made once, for the first view; a view of another class is not given it.
    if !class
        .superclass()
        .is_some_and(|s| std::ptr::eq(s, view.class()))
    {
        return None;
    }
    // SAFETY: the class is a subclass of the view's, adds no variable, and overrides methods
    // with the signatures they have (checked when they are added).
    unsafe { AnyObject::set_class(view, class) };
    // SAFETY: `view` is a live object; retained, it outlives the window's use of it.
    let retained = unsafe { Retained::retain(view as *const AnyObject as *mut AnyObject) }?;
    let key = View(view as *const AnyObject as usize);
    let client = Rc::new(Client {
        scene,
        window: Arc::clone(window),
        _view: retained,
        enabled: Cell::new(false),
        activity: Arrival::default(),
        incoming: RefCell::new(None),
    });
    CLIENTS.with(|c| c.borrow_mut().insert(key, client));
    drop_target::register(view);
    Some(key)
}

/// The window of `view` is gone: what the system asks of the view reaches no scene any more,
/// and the hold on the window and the scene is let go.
pub(crate) fn uninstall(view: View) {
    // Let go after the map is released, in case dropping the client calls the view.
    let client = CLIENTS.with(|c| c.borrow_mut().remove(&view));
    drop(client);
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
        drop_target::add_methods(&mut b);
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
                sel!(validAttributesForMarkedText),
                valid_attributes_for_marked_text
                    as extern "C" fn(*mut AnyObject, Sel) -> *mut AnyObject,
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
            // The edits of the Edit menu: the view is the first responder, so they reach it.
            for (name, f) in [
                (
                    sel!(undo:),
                    undo as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject),
                ),
                (sel!(redo:), redo),
                (sel!(cut:), cut),
                (sel!(copy:), copy),
                (sel!(paste:), paste),
                (sel!(selectAll:), select_all),
            ] {
                b.add_method(name, f);
            }
            b.add_method(
                sel!(validateMenuItem:),
                validate_menu_item as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool,
            );
        }
        Some(b.register())
    })
}

// ---- What the host does ----

/// Turns the offering of keys to the input method of `view` on or off: on while something in
/// its window takes text.
pub(crate) fn set_enabled(view: View, on: bool) {
    if let Some(client) = client(view) {
        client.enabled.set(on);
    }
}

/// When text came in from the input method of `view`, if it did since this was last asked.
pub(crate) fn take_activity(view: View) -> Option<Instant> {
    client(view)?.activity.take()
}

/// The input method of `view` is told to drop what it has marked: the scene dropped it.
pub(crate) fn discard_marked(view: View) {
    with_context(view, |ctx| {
        // SAFETY: a plain message to the view's input context.
        let _: () = unsafe { msg_send![ctx, discardMarkedText] };
    });
}

/// The input method of `view` is told that where its candidates go changed.
pub(crate) fn invalidate_coordinates(view: View, _area: Option<weft_base::Rect>) {
    with_context(view, |ctx| {
        // SAFETY: as above.
        let _: () = unsafe { msg_send![ctx, invalidateCharacterCoordinates] };
    });
}

fn with_context(view: View, f: impl FnOnce(&AnyObject)) {
    let Some(client) = client(view) else { return };
    // SAFETY: `inputContext` is a plain getter that may return nothing.
    let ctx: Option<Retained<AnyObject>> = unsafe { msg_send![&*client._view, inputContext] };
    if let Some(ctx) = ctx {
        f(&ctx);
    }
}

// ---- Reaching the scene ----

/// The client of `view`; `None` when its window is gone.
fn client(view: View) -> Option<Rc<Client>> {
    CLIENTS.with(|c| c.borrow().get(&view).cloned())
}

/// The client of the view the system called, which is `this`.
fn client_of(this: *const AnyObject) -> Option<Rc<Client>> {
    if this.is_null() {
        return None;
    }
    client(View(this as usize))
}

/// Runs `f` on the scene of the window of the view `this`; `None` when there is none or the host
/// holds it.
fn with_scene<R>(this: *const AnyObject, f: impl FnOnce(&mut dyn Scene) -> R) -> Option<R> {
    let client = client_of(this)?;
    let mut scene = client.scene.try_borrow_mut().ok()?;
    Some(f(&mut *scene))
}

/// The scene of the view `this` changed: a frame of its window is wanted, and the next is of
/// text that just came in.
fn changed(this: *const AnyObject) {
    if let Some(client) = client_of(this) {
        client.activity.note();
        client.window.request_redraw();
    }
}

fn touched() {
    OUTCOME.with(|o| {
        let mut v = o.get();
        v.touched = true;
        o.set(v);
    });
}

// ---- Converting ----

/// One attribute run extracted from an `NSAttributedString` passed to `setMarkedText:`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RawClauseRun {
    /// Range in UTF-16 code units inside the marked text.
    pub(crate) utf16_range: Range<usize>,
    /// Value of `NSMarkedClauseSegmentAttributeName`, when present.
    pub(crate) clause_segment: Option<isize>,
    /// Value of `NSUnderlineStyleAttributeName`, when present.
    pub(crate) underline_style: Option<isize>,
}

/// Whether an `NSUnderlineStyle` bitmask selects `NSUnderlineStyleThick` (`0x02`).
fn is_thick_underline(style: isize) -> bool {
    style > 0 && (style & 0x0F) == NS_UNDERLINE_STYLE_THICK
}

/// Converts a UTF-16 code unit offset in `text` to a valid UTF-8 byte boundary.
/// When `unit` lands between the two halves of a surrogate pair, `round_up == false` yields the
/// start byte of that character and `round_up == true` yields its end byte.
fn utf16_to_utf8_byte(text: &str, unit: usize, round_up: bool) -> usize {
    let mut units = 0;
    for (byte_idx, ch) in text.char_indices() {
        if units >= unit {
            return byte_idx;
        }
        units += ch.len_utf16();
        if units > unit {
            return if round_up {
                byte_idx + ch.len_utf8()
            } else {
                byte_idx
            };
        }
    }
    text.len()
}

/// Converts a UTF-16 code unit range in `text` to a valid, non-inverted UTF-8 byte range.
/// Start rounds down and end rounds up across surrogate pairs so a character is never split.
pub(crate) fn utf16_range_to_utf8(text: &str, range: Range<usize>) -> Range<usize> {
    let start = utf16_to_utf8_byte(text, range.start, false);
    if range.end <= range.start {
        return start..start;
    }
    let end = utf16_to_utf8_byte(text, range.end, true);
    start..end.max(start)
}

/// Turns raw AppKit `NSAttributedString` runs into clean, non-overlapping UTF-8 [`PreeditClause`]
/// spans. Returns an empty `Vec` for plain strings or when no run carries clause/underline
/// attributes, allowing callers to fall back to single-clause `selectedRange` handling.
pub(crate) fn parse_clauses(
    text: &str,
    runs: &[RawClauseRun],
    selected_utf16: Option<Range<usize>>,
) -> Vec<PreeditClause> {
    if text.is_empty() || runs.is_empty() {
        return Vec::new();
    }
    let has_clause_attrs = runs
        .iter()
        .any(|r| r.clause_segment.is_some() || r.underline_style.is_some_and(|s| s > 0));
    if !has_clause_attrs {
        return Vec::new();
    }

    let mut out: Vec<(Option<isize>, PreeditClause)> = Vec::new();
    for run in runs {
        if run.utf16_range.start >= run.utf16_range.end {
            continue;
        }
        let mut bytes = utf16_range_to_utf8(text, run.utf16_range.clone());
        if bytes.is_empty() {
            continue;
        }
        let selected = run.underline_style.is_some_and(is_thick_underline);
        if let Some((prev_seg, prev)) = out.last_mut() {
            let same_clause = match (*prev_seg, run.clause_segment) {
                // Explicit clause segment ids keep distinct clauses separate even when both have
                // thin underlines, while merging sub-runs of the same clause (e.g. font fallback).
                (Some(a), Some(b)) => a == b,
                // Without segment ids, coalesce contiguous runs of identical underline thickness.
                (None, None) => prev.selected == selected,
                _ => false,
            };
            if same_clause && bytes.start <= prev.range.end {
                prev.range.end = prev.range.end.max(bytes.end);
                prev.selected |= selected;
                continue;
            }
            // Clamp past the previous clause so surrogate-pair rounding never produces overlaps.
            if bytes.start < prev.range.end {
                bytes.start = prev.range.end;
                if bytes.start >= bytes.end {
                    continue;
                }
            }
        }
        out.push((
            run.clause_segment,
            PreeditClause {
                range: bytes,
                selected,
            },
        ));
    }

    let mut clauses: Vec<PreeditClause> = out.into_iter().map(|(_, c)| c).collect();

    // If the IME supplied clause segments without a thick underline style, fall back to
    // highlighting whichever clause overlaps `selectedRange`.
    if !clauses.is_empty()
        && !clauses.iter().any(|c| c.selected)
        && let Some(sel) = selected_utf16
        && sel.start < sel.end
    {
        let sel_bytes = utf16_range_to_utf8(text, sel);
        if !sel_bytes.is_empty() {
            for clause in &mut clauses {
                if clause.range.start < sel_bytes.end && sel_bytes.start < clause.range.end {
                    clause.selected = true;
                }
            }
        }
    }

    clauses
}

/// Reads an integer `NSNumber` attribute from an `NSDictionary`, if present and an `NSNumber`.
fn number_attr(attrs: &AnyObject, key: &NSString) -> Option<isize> {
    // SAFETY: `attrs` is a live `NSDictionary` returned by `attributesAtIndex:effectiveRange:`.
    let val: Option<Retained<AnyObject>> = unsafe { msg_send![attrs, objectForKey: key] };
    let val = val?;
    // SAFETY: verifying `isKindOfClass:` for `NSNumber` before invoking `integerValue`.
    let is_num: Bool = unsafe { msg_send![&*val, isKindOfClass: class!(NSNumber)] };
    if !is_num.as_bool() {
        return None;
    }
    // SAFETY: `val` was confirmed to be an `NSNumber`, which responds to `integerValue`.
    let n: isize = unsafe { msg_send![&*val, integerValue] };
    Some(n)
}

/// Walks an `NSAttributedString`'s effective attribute runs across `0..utf16_len`.
fn extract_clause_runs(obj: &AnyObject, utf16_len: usize) -> Vec<RawClauseRun> {
    let seg_key = NSString::from_str(MARKED_CLAUSE_SEGMENT);
    let underline_key = NSString::from_str(UNDERLINE_STYLE);
    let mut runs = Vec::new();
    let mut pos = 0usize;
    while pos < utf16_len {
        let mut eff = NSRange::new(0, 0);
        // SAFETY: `obj` was confirmed to be an `NSAttributedString` and `pos < utf16_len`.
        let attrs: Option<Retained<AnyObject>> =
            unsafe { msg_send![obj, attributesAtIndex: pos, effectiveRange: &mut eff] };
        let run_start = eff.location.min(utf16_len);
        let run_end = eff.location.saturating_add(eff.length).min(utf16_len);
        if let Some(attrs) = attrs
            && run_start < run_end
        {
            runs.push(RawClauseRun {
                utf16_range: run_start..run_end,
                clause_segment: number_attr(&attrs, &seg_key),
                underline_style: number_attr(&attrs, &underline_key),
            });
        }
        let next = eff.location.saturating_add(eff.length);
        if next <= pos {
            break;
        }
        pos = next;
    }
    runs
}

/// Extracts plain text and any multi-clause spans from the `NSString` or `NSAttributedString`
/// passed to `setMarkedText:selectedRange:replacementRange:`.
fn marked_text_of(
    obj: &AnyObject,
    selected_utf16: Option<Range<usize>>,
) -> (String, Vec<PreeditClause>) {
    // SAFETY: `obj` is a live ObjC object passed by AppKit's NSTextInputClient protocol.
    let attributed: Bool = unsafe { msg_send![obj, isKindOfClass: class!(NSAttributedString)] };
    if !attributed.as_bool() {
        return (text_of(obj), Vec::new());
    }
    // SAFETY: `isKindOfClass:` confirmed `obj` is an `NSAttributedString`, which responds to `string`.
    let s: Option<Retained<NSString>> = unsafe { msg_send![obj, string] };
    let Some(s) = s else {
        return (String::new(), Vec::new());
    };
    let text = s.to_string();
    let runs = extract_clause_runs(obj, s.len_utf16());
    let clauses = parse_clauses(&text, &runs, selected_utf16);
    (text, clauses)
}

/// The text of the string or attributed string the system hands over.
fn text_of(obj: &AnyObject) -> String {
    // SAFETY: `obj` is a live ObjC object passed by AppKit's NSTextInputClient protocol.
    let attributed: Bool = unsafe { msg_send![obj, isKindOfClass: class!(NSAttributedString)] };
    if attributed.as_bool() {
        // SAFETY: `isKindOfClass:` confirmed `obj` is an `NSAttributedString`, which responds to `string`.
        let s: Option<Retained<NSString>> = unsafe { msg_send![obj, string] };
        s.map(|s| s.to_string()).unwrap_or_default()
    } else {
        // SAFETY: `obj` is a live ObjC object; verify `isKindOfClass: NSString` before casting.
        unsafe {
            let is_string: Bool = msg_send![obj, isKindOfClass: class!(NSString)];
            if is_string.as_bool() {
                (&*(obj as *const AnyObject as *const NSString)).to_string()
            } else {
                String::new()
            }
        }
    }
}

/// Whether `text` is a single control character (delivered by AppKit through `insertText:` for
/// keys like Return, Tab, or Escape, rather than multi-character committed text).
fn is_single_control(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(char::is_control) && chars.next().is_none()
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

extern "C" fn has_marked_text(this: *mut AnyObject, _: Sel) -> Bool {
    Bool::new(with_scene(this, |s| s.ime_marked_range().is_some()).unwrap_or(false))
}

extern "C" fn marked_range(this: *mut AnyObject, _: Sel) -> NSRange {
    ns_range(with_scene(this, |s| s.ime_marked_range()).flatten())
}

extern "C" fn selected_range(this: *mut AnyObject, _: Sel) -> NSRange {
    ns_range(with_scene(this, |s| s.ime_selected_range()).flatten())
}

extern "C" fn valid_attributes_for_marked_text(_this: *mut AnyObject, _: Sel) -> *mut AnyObject {
    let seg = NSString::from_str(MARKED_CLAUSE_SEGMENT);
    let underline = NSString::from_str(UNDERLINE_STYLE);
    let items: [&NSString; 2] = [&seg, &underline];
    let arr = NSArray::from_slice(&items);
    Retained::autorelease_return(arr).cast()
}

extern "C" fn set_marked_text(
    this: *mut AnyObject,
    _: Sel,
    string: *mut AnyObject,
    selected: NSRange,
    replacement: NSRange,
) {
    if this.is_null() {
        return;
    }
    touched();
    let selected_opt = range_of(selected);
    let (text, clauses) = if string.is_null() {
        (String::new(), Vec::new())
    } else {
        // SAFETY: `string` is non-null and passed by AppKit for `setMarkedText:`.
        marked_text_of(unsafe { &*string }, selected_opt.clone())
    };
    // With no caret named, it is at the end of the marked text.
    let selected = selected_opt.unwrap_or(usize::MAX..usize::MAX);
    let replace = range_of(replacement);
    if with_scene(this, |s| {
        s.ime_marked_with_clauses(&text, selected, replace, &clauses)
    })
    .is_some()
    {
        changed(this);
    }
}

extern "C" fn unmark_text(this: *mut AnyObject, _: Sel) {
    if this.is_null() {
        return;
    }
    touched();
    if with_scene(this, |s| s.ime_unmark()).is_some() {
        changed(this);
    }
}

extern "C" fn insert_text(
    this: *mut AnyObject,
    _: Sel,
    string: *mut AnyObject,
    replacement: NSRange,
) {
    if this.is_null() || string.is_null() {
        return;
    }
    // SAFETY: `string` is non-null and passed by AppKit for `insertText:`.
    let text = text_of(unsafe { &*string });
    // A single control character is a key, not text (it comes here for some keys): the key goes on.
    if is_single_control(&text) {
        return;
    }
    touched();
    let replace = range_of(replacement);
    if with_scene(this, |s| s.ime_insert(&text, replace)).is_some() {
        changed(this);
    }
}

extern "C" fn do_command(this: *mut AnyObject, _: Sel, command: Sel) {
    touched();
    let name = command.name().to_str().unwrap_or("");
    let key = OFFERED.get();
    let name = if key.shift { with_shift(name) } else { name };
    match with_scene(this, |s| s.ime_command(name, key.repeat)) {
        Some(true) => changed(this),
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
    this: *mut AnyObject,
    _: Sel,
    range: NSRange,
    actual: *mut NSRange,
) -> *mut AnyObject {
    let Some(r) = range_of(range) else {
        return std::ptr::null_mut();
    };
    let Some(Some((text, found))) = with_scene(this, |s| s.ime_text(r)) else {
        return std::ptr::null_mut();
    };
    if !actual.is_null() {
        // SAFETY: the system passes a place for the range, or nothing.
        unsafe { *actual = ns_range(Some(found)) };
    }
    let string = NSString::from_str(&text);
    // SAFETY: allocating and initializing an `NSAttributedString` with a valid `NSString`.
    let made: Retained<AnyObject> = unsafe {
        let alloc: Allocated<AnyObject> = msg_send![class!(NSAttributedString), alloc];
        msg_send![alloc, initWithString: &*string]
    };
    Retained::autorelease_return(made)
}

/// In the view's own coordinates, which are the scene's: logical px from the top left (the
/// view is flipped).
extern "C" fn character_index_for_point(this: *mut AnyObject, _: Sel, screen: NSPoint) -> usize {
    if this.is_null() {
        return NOT_FOUND;
    }
    // SAFETY: `this` is non-null and AppKit invokes this method on a live `NSView` receiver on the main thread.
    let this = unsafe { &*this };
    // SAFETY: plain coordinate conversions between the screen, the window and the view.
    let at: NSPoint = unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![this, window];
        let Some(window) = window else {
            return NOT_FOUND;
        };
        let in_window: NSPoint = msg_send![&*window, convertPointFromScreen: screen];
        msg_send![this, convertPoint: in_window, fromView: None::<&AnyObject>]
    };
    let at = weft_base::Point::new(at.x as f32, at.y as f32);
    with_scene(this, |s| s.ime_index_at(at))
        .flatten()
        .unwrap_or(NOT_FOUND)
}

extern "C" fn first_rect(
    this: *mut AnyObject,
    _: Sel,
    range: NSRange,
    actual: *mut NSRange,
) -> NSRect {
    if this.is_null() {
        return NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
    }
    let found = with_scene(this, |s| {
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
    // SAFETY: `this` is non-null and AppKit invokes `firstRectForCharacterRange:actualRange:` on a live `NSView`.
    let this = unsafe { &*this };
    let rect = NSRect::new(
        NSPoint::new(f64::from(r.x), f64::from(r.y)),
        NSSize::new(f64::from(r.w), f64::from(r.h)),
    );
    // SAFETY: plain conversions to the window and to the screen.
    unsafe {
        let in_window: NSRect = msg_send![this, convertRect: rect, toView: None::<&AnyObject>];
        let window: Option<Retained<AnyObject>> = msg_send![this, window];
        match window {
            Some(w) => msg_send![&*w, convertRectToScreen: in_window],
            None => in_window,
        }
    }
}

// ---- Edits from the menu ----

/// The scene of the view does an edit, and a frame follows when it did something.
fn edit(this: *mut AnyObject, command: EditCommand) {
    if with_scene(this, |s| s.edit(command)) == Some(true) {
        changed(this);
    }
}

extern "C" fn undo(this: *mut AnyObject, _: Sel, _: *mut AnyObject) {
    edit(this, EditCommand::Undo);
}

extern "C" fn redo(this: *mut AnyObject, _: Sel, _: *mut AnyObject) {
    edit(this, EditCommand::Redo);
}

extern "C" fn cut(this: *mut AnyObject, _: Sel, _: *mut AnyObject) {
    edit(this, EditCommand::Cut);
}

extern "C" fn copy(this: *mut AnyObject, _: Sel, _: *mut AnyObject) {
    edit(this, EditCommand::Copy);
}

extern "C" fn paste(this: *mut AnyObject, _: Sel, _: *mut AnyObject) {
    edit(this, EditCommand::Paste);
}

extern "C" fn select_all(this: *mut AnyObject, _: Sel, _: *mut AnyObject) {
    edit(this, EditCommand::SelectAll);
}

/// The edit an action of the menu stands for.
fn edit_of(action: Sel) -> Option<EditCommand> {
    Some(match action.name().to_str().unwrap_or("") {
        "undo:" => EditCommand::Undo,
        "redo:" => EditCommand::Redo,
        "cut:" => EditCommand::Cut,
        "copy:" => EditCommand::Copy,
        "paste:" => EditCommand::Paste,
        "selectAll:" => EditCommand::SelectAll,
        _ => return None,
    })
}

/// Whether the item of the menu is enabled: an edit is when the scene can do it now, anything
/// else the view is asked about is.
extern "C" fn validate_menu_item(this: *mut AnyObject, _: Sel, item: *mut AnyObject) -> Bool {
    if this.is_null() || item.is_null() {
        return Bool::NO;
    }
    // SAFETY: `item` is non-null and passed by AppKit for menu validation.
    let action: Option<Sel> = unsafe { msg_send![&*item, action] };
    let Some(command) = action.and_then(edit_of) else {
        return Bool::YES;
    };
    Bool::new(with_scene(this, |s| s.can_edit(command)).unwrap_or(false))
}

// ---- Keys ----

extern "C" fn key_down(this: *mut AnyObject, _: Sel, event: *mut AnyObject) {
    if this.is_null() || event.is_null() {
        return;
    }
    // SAFETY: `this` and `event` are non-null and passed by AppKit for `keyDown:`.
    let (this, event) = unsafe { (&*this, &*event) };
    // SAFETY: plain getters of the event.
    let flags: usize = unsafe { msg_send![event, modifierFlags] };
    let mods = mods_of(flags);
    // SAFETY: a plain getter of an event that is a key's, which `keyDown:` is called with.
    let repeat: bool = unsafe { msg_send![event, isARepeat] };
    // A chord with Command or Control is a shortcut: it does not compose.
    if client_of(this).is_some_and(|c| c.enabled.get()) && !mods.cmd && !mods.ctrl {
        OUTCOME.set(Outcome::default());
        OFFERED.set(Offered {
            shift: mods.shift,
            repeat,
        });
        // SAFETY: the system's own way to offer a key to the input method; it calls the
        // methods above while it runs.
        unsafe {
            let events: Retained<AnyObject> = msg_send![class!(NSArray), arrayWithObject: event];
            let _: () = msg_send![this, interpretKeyEvents: &*events];
        }
        OFFERED.set(Offered::default());
        let outcome = OUTCOME.replace(Outcome::default());
        let composing = with_scene(this, |s| s.ime_marked_range().is_some()).unwrap_or(false);
        // Text, a command and the keys an input method keeps for itself (it said nothing, but is
        // composing) are done with; the others are keys.
        if (outcome.touched && !outcome.forward) || (!outcome.touched && composing) {
            return;
        }
    }
    let Some(key) = key_name(event, mods) else {
        return;
    };
    let key = KeyEvent { key, mods, repeat };
    if with_scene(this, |s| s.key_down(&key)).is_some() {
        changed(this);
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
pub(crate) fn named_key(code: u16) -> Option<&'static str> {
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
    // SAFETY: `event` is a live `NSEvent` key event; both selectors return an optional `NSString`.
    let chars: Option<Retained<NSString>> = unsafe {
        if mods.cmd || mods.ctrl {
            msg_send![event, charactersIgnoringModifiers]
        } else {
            msg_send![event, characters]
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

    #[test]
    fn single_control_filter_keeps_multiline_text() {
        assert!(is_single_control("\n"));
        assert!(is_single_control("\r"));
        assert!(is_single_control("\t"));
        assert!(is_single_control("\x1b"));
        assert!(is_single_control("\x7f"));

        assert!(!is_single_control(""));
        assert!(!is_single_control(" "));
        assert!(!is_single_control("a"));
        assert!(!is_single_control("\nhello"));
        assert!(!is_single_control("\tfoo"));
        assert!(!is_single_control("\r\n"));
        assert!(!is_single_control("hello\n"));
    }

    #[test]
    fn text_of_accepts_strings_and_rejects_other_objc_types() {
        let plain = NSString::from_str("hello");
        assert_eq!(text_of(plain.as_ref()), "hello");

        let attr = objc2_foundation::NSAttributedString::from_nsstring(&NSString::from_str("attr"));
        assert_eq!(text_of(attr.as_ref()), "attr");

        let other = objc2_foundation::NSObject::new();
        assert_eq!(text_of(other.as_ref()), "");
    }

    #[test]
    fn objc_callbacks_ignore_null_pointers_safely() {
        let null = std::ptr::null_mut();
        let dummy_obj = objc2_foundation::NSObject::new();
        let non_null: *mut AnyObject = (&*dummy_obj as *const objc2_foundation::NSObject)
            .cast_mut()
            .cast();

        set_marked_text(
            null,
            sel!(setMarkedText:selectedRange:replacementRange:),
            null,
            NSRange::new(0, 0),
            NSRange::new(NOT_FOUND, 0),
        );
        set_marked_text(
            non_null,
            sel!(setMarkedText:selectedRange:replacementRange:),
            null,
            NSRange::new(0, 0),
            NSRange::new(NOT_FOUND, 0),
        );
        insert_text(
            null,
            sel!(insertText:replacementRange:),
            null,
            NSRange::new(NOT_FOUND, 0),
        );
        insert_text(
            non_null,
            sel!(insertText:replacementRange:),
            null,
            NSRange::new(NOT_FOUND, 0),
        );
        unmark_text(null, sel!(unmarkText));
        assert_eq!(
            validate_menu_item(null, sel!(validateMenuItem:), null),
            Bool::NO
        );
        assert_eq!(
            validate_menu_item(non_null, sel!(validateMenuItem:), null),
            Bool::NO
        );
        key_down(null, sel!(keyDown:), null);
        key_down(non_null, sel!(keyDown:), null);
        assert_eq!(
            character_index_for_point(null, sel!(characterIndexForPoint:), NSPoint::new(0.0, 0.0)),
            NOT_FOUND
        );
        assert_eq!(
            first_rect(
                null,
                sel!(firstRectForCharacterRange:actualRange:),
                NSRange::new(0, 0),
                std::ptr::null_mut(),
            ),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0))
        );
    }

    #[test]
    fn parse_clauses_handles_multi_clause_japanese_spans() {
        // "今日は" (0..3 UTF-16, 0..9 UTF-8), "いい" (3..5, 9..15), "天気" (5..7, 15..21).
        let text = "今日はいい天気";
        let runs = [
            RawClauseRun {
                utf16_range: 0..3,
                clause_segment: Some(0),
                underline_style: Some(1),
            },
            RawClauseRun {
                utf16_range: 3..5,
                clause_segment: Some(1),
                underline_style: Some(2),
            },
            RawClauseRun {
                utf16_range: 5..7,
                clause_segment: Some(2),
                underline_style: Some(1),
            },
        ];
        assert_eq!(
            parse_clauses(text, &runs, Some(3..5)),
            vec![
                PreeditClause {
                    range: 0..9,
                    selected: false,
                },
                PreeditClause {
                    range: 9..15,
                    selected: true,
                },
                PreeditClause {
                    range: 15..21,
                    selected: false,
                },
            ]
        );
    }

    #[test]
    fn parse_clauses_merges_same_segment_and_keeps_distinct_thin_segments() {
        let text = "今日はいい天気";
        let runs = [
            // Two sub-runs of clause 0 (e.g. font fallback split) -> merged.
            RawClauseRun {
                utf16_range: 0..2,
                clause_segment: Some(0),
                underline_style: Some(1),
            },
            RawClauseRun {
                utf16_range: 2..3,
                clause_segment: Some(0),
                underline_style: Some(1),
            },
            // Adjacent thin clause 1 -> kept distinct from clause 0.
            RawClauseRun {
                utf16_range: 3..5,
                clause_segment: Some(1),
                underline_style: Some(1),
            },
            // Thick clause 2 with pattern bits (NSUnderlinePatternDot = 0x0100).
            RawClauseRun {
                utf16_range: 5..7,
                clause_segment: Some(2),
                underline_style: Some(NS_UNDERLINE_STYLE_THICK | 0x0100),
            },
        ];
        assert_eq!(
            parse_clauses(text, &runs, None),
            vec![
                PreeditClause {
                    range: 0..9,
                    selected: false,
                },
                PreeditClause {
                    range: 9..15,
                    selected: false,
                },
                PreeditClause {
                    range: 15..21,
                    selected: true,
                },
            ]
        );
    }

    #[test]
    fn parse_clauses_handles_emoji_surrogate_pairs_safely() {
        // UTF-16: 😀 (0..2, bytes 0..4), 日 (2..3, bytes 4..7), 本 (3..4, bytes 7..10), 👍 (4..6, bytes 10..14).
        let text = "😀日本👍";
        let runs = [
            RawClauseRun {
                utf16_range: 0..2,
                clause_segment: Some(0),
                underline_style: Some(2),
            },
            RawClauseRun {
                utf16_range: 2..4,
                clause_segment: Some(1),
                underline_style: Some(1),
            },
            RawClauseRun {
                utf16_range: 4..6,
                clause_segment: Some(2),
                underline_style: Some(1),
            },
        ];
        let clauses = parse_clauses(text, &runs, Some(0..2));
        assert_eq!(
            clauses,
            vec![
                PreeditClause {
                    range: 0..4,
                    selected: true,
                },
                PreeditClause {
                    range: 4..10,
                    selected: false,
                },
                PreeditClause {
                    range: 10..14,
                    selected: false,
                },
            ]
        );
        // Even if a broken run splits a surrogate pair (0..1 and 1..4), char boundaries are
        // preserved and clauses never overlap.
        let split_runs = [
            RawClauseRun {
                utf16_range: 0..1,
                clause_segment: Some(0),
                underline_style: Some(2),
            },
            RawClauseRun {
                utf16_range: 1..4,
                clause_segment: Some(1),
                underline_style: Some(1),
            },
        ];
        let split_clauses = parse_clauses(text, &split_runs, None);
        assert_eq!(
            split_clauses,
            vec![
                PreeditClause {
                    range: 0..4,
                    selected: true,
                },
                PreeditClause {
                    range: 4..10,
                    selected: false,
                },
            ]
        );
        for c in &split_clauses {
            assert!(text.is_char_boundary(c.range.start));
            assert!(text.is_char_boundary(c.range.end));
        }
    }

    #[test]
    fn parse_clauses_handles_empty_out_of_bounds_and_plain_inputs() {
        let text = "abc";
        // Plain / empty inputs fall back to empty clause list.
        assert!(parse_clauses("", &[], None).is_empty());
        assert!(parse_clauses(text, &[], Some(0..3)).is_empty());
        assert!(
            parse_clauses(
                text,
                &[RawClauseRun {
                    utf16_range: 0..3,
                    clause_segment: None,
                    underline_style: None,
                }],
                Some(0..3),
            )
            .is_empty()
        );
        // Empty, inverted, and out-of-bounds ranges are safely skipped or clamped.
        let runs = [
            RawClauseRun {
                utf16_range: 2..2,
                clause_segment: Some(0),
                underline_style: Some(1),
            },
            RawClauseRun {
                #[allow(clippy::reversed_empty_ranges)]
                utf16_range: 3..1,
                clause_segment: Some(1),
                underline_style: Some(1),
            },
            RawClauseRun {
                utf16_range: 0..99,
                clause_segment: Some(2),
                underline_style: Some(2),
            },
            RawClauseRun {
                utf16_range: 50..100,
                clause_segment: Some(3),
                underline_style: Some(1),
            },
        ];
        assert_eq!(
            parse_clauses(text, &runs, None),
            vec![PreeditClause {
                range: 0..3,
                selected: true,
            }]
        );
    }

    #[test]
    fn parse_clauses_falls_back_to_selected_range_when_no_thick_underline() {
        let text = "今日は天気";
        let runs = [
            RawClauseRun {
                utf16_range: 0..3,
                clause_segment: Some(0),
                underline_style: Some(1),
            },
            RawClauseRun {
                utf16_range: 3..5,
                clause_segment: Some(1),
                underline_style: Some(1),
            },
        ];
        assert_eq!(
            parse_clauses(text, &runs, Some(3..5)),
            vec![
                PreeditClause {
                    range: 0..9,
                    selected: false,
                },
                PreeditClause {
                    range: 9..15,
                    selected: true,
                },
            ]
        );
    }

    #[test]
    fn marked_text_of_reads_real_ns_attributed_string_and_plain_ns_string() {
        // Plain NSString -> text with empty clause list.
        let plain = NSString::from_str("hello");
        // SAFETY: `NSString` is a live Objective-C object.
        let plain_obj: &AnyObject = unsafe { &*(&*plain as *const NSString as *const AnyObject) };
        assert_eq!(
            marked_text_of(plain_obj, Some(5..5)),
            ("hello".into(), vec![])
        );

        // Real NSMutableAttributedString with 2 clauses (including an emoji surrogate pair).
        let text = NSString::from_str("😀日本");
        let seg_key = NSString::from_str(MARKED_CLAUSE_SEGMENT);
        let underline_key = NSString::from_str(UNDERLINE_STYLE);
        // SAFETY: standard Foundation object creation with valid UTF-16 NSRanges (0..2 and 2..4).
        let attr: Retained<AnyObject> = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class!(NSMutableAttributedString), alloc];
            let s: Retained<AnyObject> = msg_send![alloc, initWithString: &*text];
            let n0: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithInteger: 0isize];
            let n1: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithInteger: 1isize];
            let n2: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithInteger: 2isize];
            let _: () = msg_send![
                &*s,
                addAttribute: &*seg_key,
                value: &*n0,
                range: NSRange::new(0, 2)
            ];
            let _: () = msg_send![
                &*s,
                addAttribute: &*underline_key,
                value: &*n2,
                range: NSRange::new(0, 2)
            ];
            let _: () = msg_send![
                &*s,
                addAttribute: &*seg_key,
                value: &*n1,
                range: NSRange::new(2, 2)
            ];
            let _: () = msg_send![
                &*s,
                addAttribute: &*underline_key,
                value: &*n1,
                range: NSRange::new(2, 2)
            ];
            s
        };
        let (extracted, clauses) = marked_text_of(&attr, Some(0..2));
        assert_eq!(extracted, "😀日本");
        assert_eq!(
            clauses,
            vec![
                PreeditClause {
                    range: 0..4,
                    selected: true,
                },
                PreeditClause {
                    range: 4..10,
                    selected: false,
                },
            ]
        );

        // Non-string object passed to `marked_text_of` returns empty safely without UB.
        // SAFETY: `NSNumber` is a valid live Foundation object.
        let num: Retained<AnyObject> =
            unsafe { msg_send![class!(NSNumber), numberWithInteger: 42isize] };
        assert_eq!(marked_text_of(&num, None), (String::new(), vec![]));

        // Non-NSNumber attribute value (e.g. an NSString "2" that also responds to integerValue)
        // is ignored by `number_attr`.
        let bad_val = NSString::from_str("2");
        let text2 = NSString::from_str("ab");
        // SAFETY: creating a valid NSMutableAttributedString with a string attribute value.
        let bad_attr: Retained<AnyObject> = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class!(NSMutableAttributedString), alloc];
            let s: Retained<AnyObject> = msg_send![alloc, initWithString: &*text2];
            let _: () = msg_send![
                &*s,
                addAttribute: &*underline_key,
                value: &*bad_val,
                range: NSRange::new(0, 2)
            ];
            s
        };
        assert_eq!(marked_text_of(&bad_attr, None), ("ab".into(), vec![]));
    }
}
