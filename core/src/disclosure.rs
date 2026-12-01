//! A disclosure: a summary that opens and closes a body beneath it.

use std::rc::Rc;

use crate::cx::Cx;
use crate::el::{Align, El, Key, Role, col, el, row};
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
/// use weft::{Cx, El, col, disclosure, text};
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
    let key: Key = key.into();
    let on_toggle: Rc<dyn Fn(&mut S, bool)> = Rc::new(on_toggle);
    let chevron = if open {
        Builtin::ChevronDown
    } else {
        Builtin::ChevronRight
    };
    let head = row()
        .key(format!("{key}/summary"))
        .role(Role::Summary)
        .focusable()
        .expanded(open)
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s2, t.spacing.s2)
        .radius(t.radii.small)
        .hover_fill(t.colors.sunken)
        .cursor(crate::el::Cursor::Pointer)
        .child(icon(chevron).size(14.0).color(t.colors.text_muted).el())
        .child(summary.into())
        .on_press(move |s: &mut S| on_toggle(s, !open));
    let mut out = col().key(key.clone()).role(Role::Disclosure).child(head);
    if open {
        out = out.child(
            el().key(format!("{key}/body"))
                .pad_edges(crate::el::Edges {
                    left: t.spacing.s2 + 14.0 + t.spacing.s2,
                    top: t.spacing.s1,
                    right: 0.0,
                    bottom: t.spacing.s2,
                })
                .child(body.into()),
        );
    }
    out
}
