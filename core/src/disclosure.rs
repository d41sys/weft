//! A disclosure: a summary that opens and closes a body beneath it.

use std::rc::Rc;

use crate::cx::Cx;
use crate::el::{Align, Edges, El, Key, Role, col, el, row};
use crate::icon::{Builtin, icon};

/// A part of the page the person opens and closes. `summary` is always shown, with a chevron
/// before it; pressing it (the pointer, Enter or Space with it focused, or an assistive tool's
/// Expand and Collapse) runs `on_toggle` with the state it is to have. `open` is the app's: the
/// body is built, and shown, only while it is `true`, so what is closed costs nothing.
///
/// The summary has the key `{key}/summary`, and is a focusable element with the role
/// `Role::Summary` and the expanded state of `open`; the element returned has `Role::Disclosure`
/// and the key `key`.
///
/// ```
/// use weft_core::{Cx, El, col, disclosure, text};
///
/// struct App {
///     open: bool,
/// }
///
/// fn view(s: &App, cx: &Cx) -> El<App> {
///     col().child(disclosure(
///         cx,
///         "more",
///         text("More options"),
///         s.open,
///         |s: &mut App, open| s.open = open,
///         text("Shown while it is open"),
///     ))
/// }
/// ```
pub fn disclosure<S: 'static>(
    cx: &Cx,
    key: impl Into<Key>,
    summary: impl Into<El<S>>,
    open: bool,
    on_toggle: impl Fn(&mut S, bool) + 'static,
    body: impl Into<El<S>>,
) -> El<S> {
    let t = cx.theme();
    let chevron = if open {
        Builtin::ChevronDown
    } else {
        Builtin::ChevronRight
    };
    let head = row()
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s2, t.spacing.s2)
        .radius(t.radii.small)
        .hover_fill(if t.scheme.is_dark() {
            crate::Color::WHITE.with_alpha(0.07)
        } else {
            crate::Color::BLACK.with_alpha(0.05)
        })
        .cursor(crate::el::Cursor::Pointer)
        .child(icon(chevron).size(14.0).color(t.colors.text_muted).el())
        .child(summary.into());
    let indent = Edges {
        left: t.spacing.s2 + 14.0 + t.spacing.s2,
        top: t.spacing.s1,
        right: 0.0,
        bottom: t.spacing.s2,
    };
    assemble(key.into(), head, open, on_toggle, body.into(), indent)
}

/// A [`disclosure`] whose summary row is the app's own: `summary` is any element, drawn as it
/// is, with the chevron (or none, or a different mark) wherever the app puts it in it, and the
/// body under it with no padding of its own. The element is made what the person opens and
/// closes the part with: it gets the key `{key}/summary`, the role `Role::Summary`, the expanded
/// state of `open`, the keyboard focus, and a press that runs `on_toggle` with the state to
/// have, so the pointer, Enter and Space with it focused, and an assistive tool's Expand and
/// Collapse all work as they do for `disclosure`. Its own `key`, `role`, `focusable`, `expanded`
/// and `on_press` are replaced. The element returned has `Role::Disclosure` and the key `key`;
/// the body, built only while `open` is `true`, has the key `{key}/body`.
///
/// ```
/// use weft_core::{Align, Builtin, Cx, El, col, disclosure_with, icon, row, text};
///
/// struct App {
///     open: bool,
/// }
///
/// fn view(s: &App, _: &Cx) -> El<App> {
///     let mark = if s.open { Builtin::ChevronDown } else { Builtin::ChevronRight };
///     col().child(disclosure_with(
///         "more",
///         row()
///             .align(Align::Center)
///             .gap(6.0)
///             .child(text("More options"))
///             .child(icon(mark).size(12.0).el()),
///         s.open,
///         |s: &mut App, open| s.open = open,
///         text("Shown while it is open"),
///     ))
/// }
/// ```
pub fn disclosure_with<S: 'static>(
    key: impl Into<Key>,
    summary: impl Into<El<S>>,
    open: bool,
    on_toggle: impl Fn(&mut S, bool) + 'static,
    body: impl Into<El<S>>,
) -> El<S> {
    assemble(
        key.into(),
        summary.into(),
        open,
        on_toggle,
        body.into(),
        Edges::default(),
    )
}

/// The summary made the control of the part, over `body` while it is open.
fn assemble<S: 'static>(
    key: Key,
    head: El<S>,
    open: bool,
    on_toggle: impl Fn(&mut S, bool) + 'static,
    body: El<S>,
    indent: Edges,
) -> El<S> {
    let on_toggle = Rc::new(on_toggle);
    let head = head
        .key(format!("{key}/summary"))
        .role(Role::Summary)
        .focusable()
        .expanded(open)
        .on_press(move |s: &mut S| on_toggle(s, !open));
    let mut out = col().key(key.clone()).role(Role::Disclosure).child(head);
    if open {
        out = out.child(
            el().key(format!("{key}/body"))
                .pad_edges(indent)
                .child(body),
        );
    }
    out
}
