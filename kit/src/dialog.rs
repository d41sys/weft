//! Dialogs, confirmation alerts, and edge-anchored sheets: a panel over a dimmed window that asks
//! for the person's attention, holds the focus until it is closed, and gives it back.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Cross, Cx, El, Key, Placement, Rect, Role, Side, col, el, overlay, row,
    text,
};

use crate::button::{Button, ButtonVariant};
use crate::button::{ButtonSize, IconButton};
use crate::choice::Tone;
use crate::look::{Action, action_row, dialog_enter, dialog_exit, overlay_border, scrim_for};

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
    grab_handle: bool,
    scroll_body: bool,
    children: Vec<El<S>>,
    footer: Option<El<S>>,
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
            grab_handle: false,
            scroll_body: false,
            children: Vec::new(),
            footer: None,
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
            let f = Rc::clone(f);
            head = head.child(
                IconButton::new(format!("{key}:close"), label.clone(), Builtin::Close)
                    .size(ButtonSize::XSmall)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| f(s, a))
                    .build(cx),
            );
        }
        let mut body = col().gap(t.spacing.s4);
        if self.scroll_body || self.footer.is_some() {
            body = body.w_full().h_full();
        }
        if self.grab_handle {
            let handle = row().w_full().center().pad_xy(0.0, 2.0).child(
                el().size(48.0, 5.0)
                    .radius(2.5)
                    .fill(c.line_strong)
                    .shrink(0.0),
            );
            body = body.child(handle);
        }
        body = body.child(head);
        if self.scroll_body {
            body = body.child(
                col()
                    .w_full()
                    .grow(1.0)
                    .gap(t.spacing.s3)
                    .scroll_y()
                    .children(self.children),
            );
        } else {
            body = body.children(self.children);
        }
        if let Some(foot) = self.footer {
            body = body.child(foot);
        }

        let sheet = self.edge;
        let border_col = overlay_border(t);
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
        panel = match sheet {
            None => panel
                .w(self.width)
                .max_w((w - 32.0).max(120.0))
                .radius(t.radii.large)
                .enter(dialog_enter(t))
                .exit(dialog_exit(t)),
            Some(edge) => {
                let r = t.radii.large;
                let tall = self.width.min((h - 40.0).max(120.0));
                let (anchor, side, size, away, corners) = match edge {
                    Edge::Right => (
                        Rect::new(w, 0.0, 0.0, h),
                        Side::Left,
                        (self.width, h),
                        (self.width, 0.0),
                        [r, 0.0, 0.0, r],
                    ),
                    Edge::Left => (
                        Rect::new(0.0, 0.0, 0.0, h),
                        Side::Right,
                        (self.width, h),
                        (-self.width, 0.0),
                        [0.0, r, r, 0.0],
                    ),
                    Edge::Bottom => (
                        Rect::new(0.0, h, w, 0.0),
                        Side::Top,
                        (w, tall),
                        (0.0, tall),
                        [r, r, 0.0, 0.0],
                    ),
                    Edge::Top => (
                        Rect::new(0.0, 0.0, w, 0.0),
                        Side::Bottom,
                        (w, tall),
                        (0.0, -tall),
                        [0.0, 0.0, r, r],
                    ),
                };
                // It slides whole from its edge, solid, along with the dim. Without motion
                // there is only the fade.
                let slide = |seconds: f32| {
                    let m = Motion::ease(seconds);
                    if cx.reduced_motion() {
                        Transition::fade(m)
                    } else {
                        Transition::new(m).offset(away.0, away.1)
                    }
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
                    .enter(slide(t.motion.normal))
                    .exit(slide(t.motion.fast))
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

    /// Shows or hides a centered drag-handle pill above the header (typically used on bottom sheets).
    pub fn grab_handle(mut self, on: bool) -> Self {
        self.0.grab_handle = on;
        self
    }

    /// Makes the sheet body vertically scrollable inside a full-height flex slot.
    pub fn scroll_body(mut self, on: bool) -> Self {
        self.0.scroll_body = on;
        self
    }

    /// Pins an optional footer element beneath the sheet body.
    pub fn footer(mut self, footer: El<S>) -> Self {
        self.0.footer = Some(footer);
        self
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

/// Modal confirmation dialog with dedicated Cancel + Confirm/Destructive footer actions.
///
/// Built on [`Dialog`] with initial focus placed on the Cancel button (`{key}:cancel`).
pub struct AlertDialog<S> {
    key: Key,
    title: String,
    description: String,
    cancel_label: String,
    confirm_label: String,
    destructive: bool,
    width: f32,
    on_cancel: Option<Action<S>>,
    on_confirm: Option<Action<S>>,
}

impl<S: 'static> AlertDialog<S> {
    /// Creates an alert dialog with `title` and explanatory `description`.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> AlertDialog<S> {
        AlertDialog {
            key: key.into(),
            title: title.into(),
            description: description.into(),
            cancel_label: "Cancel".to_string(),
            confirm_label: "Continue".to_string(),
            destructive: false,
            width: 440.0,
            on_cancel: None,
            on_confirm: None,
        }
    }

    /// Sets custom labels for the Cancel and Confirm buttons.
    pub fn labels(mut self, cancel: impl Into<String>, confirm: impl Into<String>) -> Self {
        self.cancel_label = cancel.into();
        self.confirm_label = confirm.into();
        self
    }

    /// Styles the confirm button as destructive danger when `true`.
    pub fn destructive(mut self, on: bool) -> Self {
        self.destructive = on;
        self
    }

    /// Sets the dialog width in logical px (default `440.0`).
    pub fn width(mut self, px: f32) -> Self {
        self.width = px.max(280.0);
        self
    }

    /// Called when Cancel is pressed or Escape is hit.
    pub fn on_cancel(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    /// Called when the Confirm action button is pressed.
    pub fn on_confirm(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    /// Builds `[scrim, dialog]` overlays to append at the end of the root view.
    pub fn build(self, cx: &Cx) -> [El<S>; 2] {
        let key = self.key.as_str().to_string();

        let mut cancel_btn =
            Button::new(format!("{key}:cancel"), self.cancel_label).variant(ButtonVariant::Outline);
        if let Some(cb) = &self.on_cancel {
            let cb = Rc::clone(cb);
            cancel_btn = cancel_btn.on_press(move |s, a| cb(s, a));
        }

        let mut confirm_btn = Button::new(format!("{key}:confirm"), self.confirm_label)
            .variant(ButtonVariant::Primary)
            .danger(self.destructive);
        if let Some(cb) = &self.on_confirm {
            let cb = Rc::clone(cb);
            confirm_btn = confirm_btn.on_press(move |s, a| cb(s, a));
        }

        let footer = action_row(cx.theme(), [cancel_btn.build(cx), confirm_btn.build(cx)]);

        let mut dlg = Dialog::new(self.key, self.title)
            .description(self.description)
            .size(self.width)
            .initial_focus(format!("{key}:cancel"))
            .child(footer);
        if let Some(cb) = self.on_cancel {
            dlg = dlg.on_dismiss(move |s, a| cb(s, a));
        }
        dlg.build(cx)
    }
}
