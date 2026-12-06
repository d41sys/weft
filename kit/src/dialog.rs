//! Dialogs and sheets: a panel over a dimmed window that asks for the person's attention, holds
//! the focus until it is closed, and gives it back.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Cross, Cx, El, Key, Placement, Rect, Role, Side, col, overlay, row, text,
};

use crate::look::{Action, dialog_enter, dialog_exit, gentle, icon_button, scrim_for};

/// The edge of the window a sheet comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    /// Leading (left) edge of the window.
    Left,
    /// Trailing (right) edge of the window.
    #[default]
    Right,
    /// Top edge of the window.
    Top,
    /// Bottom edge of the window.
    Bottom,
}

/// A dialog: a panel in the middle of the window, over a dim. Tab stays inside it, the focus
/// goes to `initial_focus` (or the first thing that can take it) and comes back when it is
/// closed, and a press outside or Escape runs `on_dismiss`. For tools it is a modal dialog
/// named by its title; its words (the title, the description, the close button's name, what
/// the children say) are the app's.
pub struct Dialog<S> {
    key: Key,
    title: String,
    description: Option<String>,
    close_label: Option<String>,
    width: f32,
    edge: Option<Edge>,
    children: Vec<El<S>>,
    initial_focus: Option<Key>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> Dialog<S> {
    /// Creates a modal dialog with the given key and title.
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> Dialog<S> {
        Dialog {
            key: key.into(),
            title: title.into(),
            description: None,
            close_label: None,
            width: 420.0,
            edge: None,
            children: Vec::new(),
            initial_focus: None,
            on_dismiss: None,
        }
    }

    /// Sets the descriptive text shown under the title.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// A close button in the corner, named `label`, that does what `on_dismiss` does.
    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.close_label = Some(label.into());
        self
    }

    /// The panel's width in px (a sheet from the top or the bottom: its height).
    pub fn size(mut self, px: f32) -> Self {
        self.width = px;
        self
    }

    /// Appends a child element to the dialog body.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Appends multiple child elements to the dialog body.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children.extend(children);
        self
    }

    /// Sets the key of the element that receives focus when the dialog opens.
    pub fn initial_focus(mut self, key: impl Into<Key>) -> Self {
        self.initial_focus = Some(key.into());
        self
    }

    /// Runs when a press lands outside the panel, on Escape, and on the close button.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// The dialog is built as two overlays, the dim and the panel, one after the other: write
    /// both as children of the root, at the end.
    pub fn build(self, cx: &Cx) -> [El<S>; 2] {
        let t = cx.theme();
        let c = &t.colors;
        let (w, h) = cx.size();
        let key = self.key.as_str().to_string();
        let fade = Motion::ease(t.motion.normal);
        let spring = gentle(t);

        let dim = overlay()
            .key(format!("{key}:scrim"))
            .passive()
            .placement(Placement::default().margin(0.0))
            .size(w, h)
            .fill(scrim_for(cx))
            .enter(Transition::fade(fade))
            .exit(Transition::fade(Motion::ease(t.motion.fast)));

        let mut title_stack = col().grow(1.0).gap(6.0).child(
            text(self.title.clone())
                .key(format!("{key}:title"))
                .role(Role::Heading)
                .font_size(t.text.lg.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        let described = self.description.clone();
        if let Some(d) = self.description {
            title_stack = title_stack.child(
                text(d)
                    .key(format!("{key}:description"))
                    .font_size(t.text.sm.size)
                    .color(c.text_muted),
            );
        }
        let mut head = row()
            .align(Align::Start)
            .gap(t.spacing.s3)
            .child(title_stack);
        if let (Some(label), Some(f)) = (&self.close_label, &self.on_dismiss) {
            head = head.child(icon_button(
                t,
                format!("{key}:close"),
                label,
                Builtin::Close,
                c.text_muted,
                Rc::clone(f),
            ));
        }
        let body = col().gap(t.spacing.s4).child(head).children(self.children);

        let sheet = self.edge;
        let border_col = if t.scheme.is_dark() {
            c.line_strong
        } else {
            c.line
        };
        let mut panel = overlay()
            .key(self.key.clone())
            .role(Role::Dialog)
            .label(self.title)
            .labelled_by(format!("{key}:title"))
            .modal()
            .pad(t.spacing.s5)
            .fill(c.raised)
            .border(1.0, border_col)
            .child(body);
        if let Some(d) = described {
            panel = panel.describe(d).described_by(format!("{key}:description"));
        }
        let travel = 24.0;
        panel = match sheet {
            None => panel
                .w(self.width)
                .max_w((w - 32.0).max(120.0))
                .radius(t.radii.large)
                .enter(dialog_enter(t))
                .exit(dialog_exit(t)),
            Some(edge) => {
                let r = t.radii.large;
                let (anchor, side, size, away, corners) = match edge {
                    Edge::Right => (
                        Rect::new(w, 0.0, 0.0, h),
                        Side::Left,
                        (self.width, h),
                        (travel, 0.0),
                        [r, 0.0, 0.0, r],
                    ),
                    Edge::Left => (
                        Rect::new(0.0, 0.0, 0.0, h),
                        Side::Right,
                        (self.width, h),
                        (-travel, 0.0),
                        [0.0, r, r, 0.0],
                    ),
                    Edge::Bottom => (
                        Rect::new(0.0, h, w, 0.0),
                        Side::Top,
                        (w, self.width),
                        (0.0, travel),
                        [r, r, 0.0, 0.0],
                    ),
                    Edge::Top => (
                        Rect::new(0.0, 0.0, w, 0.0),
                        Side::Bottom,
                        (w, self.width),
                        (0.0, -travel),
                        [0.0, 0.0, r, r],
                    ),
                };
                panel
                    .anchor_rect(anchor)
                    .placement(
                        Placement::default()
                            .side(side)
                            .cross(Cross::Start)
                            .gap(0.0)
                            .margin(0.0),
                    )
                    .size(size.0, size.1)
                    .radius_corners(corners)
                    .enter(Transition::fade(spring).offset(away.0, away.1))
                    .exit(Transition::fade(Motion::ease(t.motion.fast)).offset(away.0, away.1))
            }
        };
        if let Some(f) = self.on_dismiss {
            panel = panel.on_dismiss_with(move |s, a| f(s, a));
        }
        if let Some(k) = self.initial_focus {
            panel = panel.initial_focus(k);
        }
        [dim, panel]
    }
}

/// A sheet: a dialog that comes from an edge of the window and is as tall (or as wide) as it.
/// It has what a [`Dialog`] has; `size` is its width, or its height from the top or the bottom.
pub struct Sheet<S>(Dialog<S>);

impl<S: 'static> Sheet<S> {
    /// Creates a sheet anchored to `edge` with the given key and title.
    pub fn new(key: impl Into<Key>, title: impl Into<String>, edge: Edge) -> Sheet<S> {
        let mut d = Dialog::new(key, title);
        d.edge = Some(edge);
        d.width = 360.0;
        Sheet(d)
    }

    /// Sets the descriptive text shown under the title.
    pub fn description(self, words: impl Into<String>) -> Self {
        Sheet(self.0.description(words))
    }

    /// Adds a close button in the corner with accessible `label`.
    pub fn close_label(self, label: impl Into<String>) -> Self {
        Sheet(self.0.close_label(label))
    }

    /// Sets the sheet's width (for left/right) or height (for top/bottom) in pixels.
    pub fn size(self, px: f32) -> Self {
        Sheet(self.0.size(px))
    }

    /// Appends a child element to the sheet body.
    pub fn child(self, child: El<S>) -> Self {
        Sheet(self.0.child(child))
    }

    /// Appends multiple child elements to the sheet body.
    pub fn children(self, children: impl IntoIterator<Item = El<S>>) -> Self {
        Sheet(self.0.children(children))
    }

    /// Sets the key of the element that receives focus when the sheet opens.
    pub fn initial_focus(self, key: impl Into<Key>) -> Self {
        Sheet(self.0.initial_focus(key))
    }

    /// Sets the dismiss handler for backdrop press, Escape, and the close button.
    pub fn on_dismiss(self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        Sheet(self.0.on_dismiss(f))
    }

    /// Builds the scrim and sheet overlay elements.
    pub fn build(self, cx: &Cx) -> [El<S>; 2] {
        self.0.build(cx)
    }
}
