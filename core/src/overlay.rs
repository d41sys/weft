//! Overlays: a box placed against another element, above everything else.
//!
//! An [`overlay`] is written where it belongs in the view, usually next to the element it opens
//! from, and the runtime draws it over every other element, finds it first for the pointer, and
//! does not cut it by a scroll view or a clip it was written in. That holds wherever it is
//! written, in a row of a `list` or in a part kept by `memo` too: the box is placed in the
//! window, and what is around it does not shift, clip or scroll it. It is there while the view
//! says so, so a popover is open while a flag of the app's state is. It lives and goes with what
//! it was written in: an overlay in a row of a `list` is gone when the row is not built any
//! more (a long scroll), and then its `on_dismiss` runs so the app's state says it closed; one
//! in a `memo` part stays while the part is kept.
//!
//! - It is placed against the element named by `anchor` on the side `placement` asks for, and
//!   flips to the other side when the room is short there; it is kept inside the window and
//!   made no bigger than the room there is (see [`place`](crate::place)). With no anchor, or
//!   when no element has the key, it is in the middle of the window.
//! - A press outside it, and Escape, call its `on_dismiss`, and the press goes no further: what
//!   is under an overlay does not answer while it is open, and the pointer, the wheel and Tab do
//!   not reach it either. What `on_dismiss` does is the app's: it closes the overlay by changing
//!   the state the view reads.
//! - The focus moves in when the overlay opens, to the element named by `initial_focus` or the
//!   first that can take it, and is given back to what had it when the overlay is gone.
//! - Overlays stack in the order they are written: the last one is on top and is the one that
//!   takes the press and the key. One inside another (a select in a dialog) closes first.
//!
//! An overlay with `exit` stays, drawn, while its exit plays; the focus has been given back
//! by then.

use std::rc::Rc;

use weft_base::Rect;

use crate::act::Act;
use crate::el::{El, Handler, Key, Props, RawEl, downcast_mut};
use crate::place::{Cross, Placement, Side};
use crate::theme::Theme;

/// What an overlay is placed against.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Anchor {
    /// The middle of the window.
    Window,
    /// The element with this key.
    Key(Key),
    /// The caret of the text field with this key, a box as high as its line and no wide.
    Caret(Key),
    /// A box in window space: a point where a menu was asked for, or what the runtime knew of
    /// an element when it made the overlay.
    Rect(Rect),
}

/// What makes an element an overlay.
pub(crate) struct OverlaySpec {
    pub anchor: Anchor,
    pub placement: Placement,
    /// The pointer goes through it and it takes no focus, press or key: a tooltip.
    pub passive: bool,
    /// It answers the pointer, but the focus stays where it was, and so do the keys: the
    /// suggestions under a text field.
    pub keep_focus: bool,
    pub focus: Option<Key>,
    pub on_dismiss: Option<Handler>,
    /// At least as wide as the anchor.
    pub match_width: bool,
    /// It lies over its anchor and this many px past every side of it, wherever that is, instead
    /// of beside it and inside the window.
    pub over: Option<f32>,
    /// A press outside it closes it (`on_dismiss`) and then goes on to what it is on, as if the
    /// overlay had not been there; unless it is on the anchor, which closes it and goes no
    /// further, so that the button that opened it does not open it again.
    pub press_through: bool,
    /// The overlay is the submenu of the menu item with this key: it is there only while the
    /// runtime has that submenu open (see `menus`).
    pub submenu: Option<Key>,
    /// The element with this key, and what is in it, still answers the pointer while the
    /// overlay is open: the bar a menu drops from, whose other buttons open their menus on hover.
    pub hover_through: Option<Key>,
}

/// Where an overlay was put: the side of its anchor it is on, and where the anchor was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OverlayAt {
    pub side: Option<Side>,
    pub anchor: Option<Rect>,
}

impl OverlaySpec {
    /// Whether two specs place their overlay the same way.
    pub(crate) fn layout_eq(&self, other: &OverlaySpec) -> bool {
        self.anchor == other.anchor
            && self.placement == other.placement
            && self.match_width == other.match_width
            && self.over == other.over
    }
}

/// A box above everything, placed against an element (`anchor`) and closed by a press outside
/// it or Escape (`on_dismiss`); see the module's description. Its content is the element's own
/// children, and its look (fill, border, radius, shadow, padding) is the caller's, from tokens.
///
/// ```
/// use weft_core::{Cx, El, Side, col, el, overlay, text};
///
/// struct App { open: bool }
///
/// fn view(s: &App, _: &Cx) -> El<App> {
///     let mut root = col().child(
///         text("Options")
///             .key("trigger")
///             .focusable()
///             .on_press(|s: &mut App| s.open = !s.open),
///     );
///     if s.open {
///         root = root.child(
///             overlay()
///                 .key("popover")
///                 .anchor("trigger")
///                 .side(Side::Bottom)
///                 .on_dismiss(|s: &mut App| s.open = false)
///                 .child(el().key("first").size(120.0, 40.0).focusable()),
///         );
///     }
///     root
/// }
///
/// let mut rt = weft_core::Runtime::new(App { open: false }, view, (300.0, 200.0), 1.0, false);
/// rt.press_key("trigger");
/// assert!(rt.rect_of("popover").is_some());
/// assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("first"));
/// ```
#[track_caller]
pub fn overlay<S>() -> El<S> {
    let mut e = crate::el::el::<S>();
    e.raw.props.overlay = Some(Box::new(OverlaySpec {
        anchor: Anchor::Window,
        placement: Placement::default(),
        passive: false,
        keep_focus: false,
        focus: None,
        on_dismiss: None,
        match_width: false,
        over: None,
        press_through: false,
        submenu: None,
        hover_through: None,
    }));
    e
}

impl<S> El<S> {
    #[track_caller]
    fn spec(&mut self) -> &mut OverlaySpec {
        self.p()
            .overlay
            .as_deref_mut()
            .expect("this builder is for an `overlay()`")
    }

    /// The overlay is placed against the element with this key (laid out in the same window,
    /// and found again whenever it moves). When no element has the key the overlay is in the
    /// middle of the window.
    #[track_caller]
    pub fn anchor(mut self, key: impl Into<Key>) -> Self {
        self.spec().anchor = Anchor::Key(key.into());
        self
    }

    /// The overlay is placed against the caret of the text field or area with this key, and goes
    /// with it as it moves: the list of suggestions of a field that offers `@` and `/`. When the
    /// field has no caret to show (it is not laid out yet) the overlay is in the middle of the
    /// window.
    #[track_caller]
    pub fn anchor_caret(mut self, key: impl Into<Key>) -> Self {
        self.spec().anchor = Anchor::Caret(key.into());
        self
    }

    /// The overlay is placed against a box in window space, a point for a context menu
    /// (`Rect::new(x, y, 0.0, 0.0)`).
    #[track_caller]
    pub fn anchor_rect(mut self, rect: Rect) -> Self {
        self.spec().anchor = Anchor::Rect(rect);
        self
    }

    /// Where the overlay goes against its anchor: side, alignment, gap and margin.
    #[track_caller]
    pub fn placement(mut self, placement: Placement) -> Self {
        self.spec().placement = placement;
        self
    }

    /// The side of the anchor the overlay prefers (it flips when there is no room).
    #[track_caller]
    pub fn side(mut self, side: Side) -> Self {
        self.spec().placement.side = side;
        self
    }

    /// How the overlay lines up with its anchor's edge.
    #[track_caller]
    pub fn cross(mut self, cross: Cross) -> Self {
        self.spec().placement.cross = cross;
        self
    }

    /// The element (by key) the focus moves to when the overlay opens, scrolled into view in what
    /// it is in; the first element in the overlay that can take the focus when there is none, or
    /// this one is not there.
    #[track_caller]
    pub fn initial_focus(mut self, key: impl Into<Key>) -> Self {
        self.spec().focus = Some(key.into());
        self
    }

    /// A press outside the overlay closes it and then also reaches what is under it (`true`), or
    /// closes it and goes no further (`false`, what an overlay does unless it is a menu). A press
    /// on the anchor never goes through: it only closes the overlay, so that the button that
    /// opens it with a press does not open it again at once. A press outside a menu that is
    /// not wanted underneath is `.press_through(false)` on the `menu` it returns.
    #[track_caller]
    pub fn press_through(mut self, on: bool) -> Self {
        self.spec().press_through = on;
        self
    }

    /// The element with this key, and what is in it, still answers the pointer while the
    /// overlay is open, where everything else under it does not: the bar a menu drops from, so
    /// that the pointer going over another of its buttons can open that one's menu in its place.
    /// Only the pointer's hover goes through; a press outside the overlay closes it as before.
    #[track_caller]
    pub fn hover_through(mut self, key: impl Into<Key>) -> Self {
        self.spec().hover_through = Some(key.into());
        self
    }

    /// The overlay is the submenu of the menu item with this key: the runtime draws it while it
    /// has the submenu open and otherwise leaves it out, and it answers the pointer without taking
    /// the focus away from the menu it hangs from. A menu built outside this crate (a kit's own
    /// menu rows) uses it with [`Act::menu_hover`](crate::Act::menu_hover),
    /// [`Act::menu_open`](crate::Act::menu_open) and [`Act::menu_close`](crate::Act::menu_close)
    /// to get the same submenus as [`menu`](crate::menu).
    #[track_caller]
    pub fn submenu_of(mut self, item: impl Into<Key>) -> Self {
        let s = self.spec();
        s.submenu = Some(item.into());
        s.keep_focus = true;
        self
    }

    /// The overlay is at least as wide as its anchor: the list of a select under its button.
    #[track_caller]
    pub fn match_anchor_width(mut self) -> Self {
        self.spec().match_width = true;
        self
    }

    /// The overlay lies over its anchor, as big as it and `outset` px more on every side, and is
    /// found again when the anchor moves or changes size: a mark round an element, or the light a
    /// tour leaves on it. It is not kept inside the window, its own size and `placement` count for
    /// nothing, and with no anchor to lie over it is round the middle of the window.
    #[track_caller]
    pub fn over_anchor(mut self, outset: f32) -> Self {
        self.spec().over = Some(outset);
        self
    }

    /// The overlay lets the pointer through and takes no focus, press or key: a tooltip, a hint.
    #[track_caller]
    pub fn passive(mut self) -> Self {
        self.spec().passive = true;
        self
    }

    /// The overlay answers the pointer but takes no focus: opening it leaves the focus where it
    /// was (in the text field it hangs under), Tab and the keys go on to the focused element,
    /// a press on it does not move the focus, and closing it moves nothing back. A press
    /// anywhere else (not on its anchor) runs `on_dismiss` and goes on to what it is on, and
    /// Escape runs it when the keys did not use it. Suggestions under a field are the use:
    /// each is pressed with the pointer, and chosen with the keys by the field's own `on_key`.
    #[track_caller]
    pub fn no_focus(mut self) -> Self {
        self.spec().keep_focus = true;
        self
    }

    /// A hint shown by the element's side when the pointer has rested on it for the theme's
    /// `motion.tooltip_delay`. A press, a key or the wheel hides it until the pointer has left
    /// and come back. It is an overlay the runtime makes: passive, above everything, flipped to
    /// fit the window. Under reduced motion it does not fade; the delay is the same. A disabled
    /// element shows its tooltip as well.
    #[track_caller]
    pub fn tooltip(mut self, words: impl Into<String>) -> Self {
        self.p().tooltip = Some(words.into());
        self
    }

    /// The most the element's tooltip is wide, in px: longer words wrap onto more lines (280 when
    /// this is not set). A tooltip shows on a disabled element too, which is where a person
    /// most wants to be told why it is.
    #[track_caller]
    pub fn tooltip_max_width(mut self, px: f32) -> Self {
        self.p().tooltip_w = Some(px);
        self
    }

    /// A text that does not fit its box (it ends in "…", by `max_lines`) shows itself whole in a
    /// tooltip when the pointer rests on it. While all of it shows there is no tooltip. An
    /// [`El::tooltip`] of its own takes its place.
    #[track_caller]
    pub fn tooltip_when_cut(mut self) -> Self {
        self.p().tooltip_cut = true;
        self
    }
}

impl<S: 'static> El<S> {
    /// Runs when a press lands outside the overlay and when Escape is pressed and nothing
    /// in the focus took it: close the overlay by changing the state the view reads.
    #[track_caller]
    pub fn on_dismiss(self, handler: impl Fn(&mut S) + 'static) -> Self {
        self.on_dismiss_with(move |s, _| handler(s))
    }

    /// `on_dismiss`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_dismiss_with(mut self, handler: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.spec().on_dismiss = Some(Rc::new(move |s, a| handler(downcast_mut::<S>(s), a)));
        self
    }
}

impl Props {
    /// An overlay that takes the pointer, the focus and the keys (not a tooltip).
    pub(crate) fn takes_input(&self) -> bool {
        self.overlay
            .as_deref()
            .is_some_and(|o| !o.passive && !o.keep_focus)
    }
}

/// Takes the overlays out of where they were written, in the order they are met (one inside
/// another comes after the ones that are not, so it is above them), and returns them. An
/// overlay that is the root itself stays where it is.
///
/// A submenu is taken out only when `open` says its item has it open; its item is told so for
/// tools (expanded or not), and a submenu that is not open is left out.
pub(crate) fn lift(root: &mut RawEl, open: &dyn Fn(&Key) -> bool) -> Vec<RawEl> {
    let mut done = Vec::new();
    let mut queue = std::collections::VecDeque::new();
    queue.extend(extract(root, open));
    while let Some(mut el) = queue.pop_front() {
        queue.extend(extract(&mut el, open));
        done.push(el);
    }
    done
}

/// The overlays in the subtree under `top`, taken out of it, in tree order. One written in a part
/// with a theme of its own (`Cx::themed`) takes that theme with it.
fn extract(top: &mut RawEl, open: &dyn Fn(&Key) -> bool) -> Vec<RawEl> {
    let mut found = Vec::new();
    let mut stack: Vec<(&mut RawEl, Option<Rc<Theme>>)> = vec![(top, None)];
    while let Some((el, around)) = stack.pop() {
        let theme = el.props.theme.clone().or(around);
        if el.children.iter().any(|c| c.props.overlay.is_some()) {
            let kids = std::mem::take(&mut el.children);
            for mut c in kids {
                if c.props.overlay.is_some() && c.props.theme.is_none() {
                    c.props.theme.clone_from(&theme);
                }
                if let Some(item) = c.props.overlay.as_deref().and_then(|o| o.submenu.as_ref()) {
                    let on = open(item);
                    el.props.a11y.expanded = Some(on);
                    if on {
                        found.push(c);
                    }
                } else if c.props.overlay.is_some() {
                    found.push(c);
                } else {
                    el.children.push(c);
                }
            }
        }
        stack.extend(el.children.iter_mut().rev().map(|c| (c, theme.clone())));
    }
    found
}
