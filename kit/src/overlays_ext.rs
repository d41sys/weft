//! Confirmation [`AlertDialog`] and bottom-sheet [`Drawer`] with grab handle, modeled on
//! shadcn/ui v4 `alert-dialog.tsx` and `drawer.tsx`.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Cross, Cx, El, Key, Placement, Rect, Role, Side, col, el, overlay, row, text,
};

use crate::button::{Button, ButtonVariant};
use crate::look::{Action, dialog_enter, dialog_exit, gentle, scrim_for};

/// Modal confirmation dialog with dedicated Cancel + Confirm/Destructive footer actions.
///
/// Unlike [`Dialog`](crate::Dialog), pressing outside does not dismiss an [`AlertDialog`]: the
/// user must explicitly choose Cancel or Confirm (or press Escape).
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
        let t = cx.theme();
        let c = &t.colors;
        let (w, h) = cx.size();
        let key = self.key.as_str().to_string();

        let dim = overlay()
            .key(format!("{key}:scrim"))
            .passive()
            .placement(Placement::default().margin(0.0))
            .size(w, h)
            .fill(scrim_for(cx))
            .enter(Transition::fade(Motion::ease(t.motion.normal)))
            .exit(Transition::fade(Motion::ease(t.motion.fast)));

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

        let header = col()
            .gap(6.0)
            .child(
                text(self.title.clone())
                    .key(format!("{key}:title"))
                    .role(Role::Heading)
                    .font_size(t.text.lg.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                text(self.description.clone())
                    .font_size(t.text.sm.size)
                    .color(c.text_muted),
            );

        let footer = row()
            .w_full()
            .gap(t.spacing.s2)
            .align(Align::Center)
            .child(el().grow(1.0))
            .child(cancel_btn.build(cx))
            .child(confirm_btn.build(cx));

        let mut panel = overlay()
            .key(self.key)
            .role(Role::Dialog)
            .label(self.title)
            .describe(self.description)
            .modal()
            .w(self.width)
            .max_w((w - 32.0).max(220.0))
            .pad(t.spacing.s5)
            .fill(c.raised)
            .border(
                1.0,
                if t.scheme.is_dark() {
                    c.line_strong
                } else {
                    c.line
                },
            )
            .radius(t.radii.large)
            .initial_focus(format!("{key}:cancel"))
            .enter(dialog_enter(t))
            .exit(dialog_exit(t))
            .child(col().gap(t.spacing.s5).child(header).child(footer));
        if let Some(cb) = self.on_cancel {
            panel = panel.on_dismiss_with(move |s, a| cb(s, a));
        }
        [dim, panel]
    }
}

/// Bottom-anchored [`Drawer`] (shadcn/Vaul `drawer.tsx`) featuring a centered top drag-handle
/// pill, rounded top corners, header, scrollable body, and optional footer.
pub struct Drawer<S> {
    key: Key,
    title: String,
    description: Option<String>,
    height: f32,
    children: Vec<El<S>>,
    footer: Option<El<S>>,
    initial_focus: Option<Key>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> Drawer<S> {
    /// Creates a bottom drawer with `title`.
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> Drawer<S> {
        Drawer {
            key: key.into(),
            title: title.into(),
            description: None,
            height: 320.0,
            children: Vec::new(),
            footer: None,
            initial_focus: None,
            on_dismiss: None,
        }
    }

    /// Sets muted description text beneath the title.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Sets drawer height in logical px (default `320.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(160.0);
        self
    }

    /// Appends a child to the drawer body.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Sets an optional footer row pinned beneath the body.
    pub fn footer(mut self, footer: El<S>) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Sets the key of the element that receives focus when the drawer opens.
    pub fn initial_focus(mut self, key: impl Into<Key>) -> Self {
        self.initial_focus = Some(key.into());
        self
    }

    /// Called on Escape or backdrop press.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds `[scrim, drawer]` overlays to append at the end of the root view.
    pub fn build(self, cx: &Cx) -> [El<S>; 2] {
        let t = cx.theme();
        let c = &t.colors;
        let (w, h) = cx.size();
        let key = self.key.as_str().to_string();

        let dim = overlay()
            .key(format!("{key}:scrim"))
            .passive()
            .placement(Placement::default().margin(0.0))
            .size(w, h)
            .fill(scrim_for(cx))
            .enter(Transition::fade(Motion::ease(t.motion.normal)))
            .exit(Transition::fade(Motion::ease(t.motion.fast)));

        let handle = row().w_full().center().pad_xy(0.0, 2.0).child(
            el().size(48.0, 5.0)
                .radius(2.5)
                .fill(c.line_strong)
                .shrink(0.0),
        );

        let mut header = col().gap(4.0).child(
            text(self.title.clone())
                .key(format!("{key}:title"))
                .role(Role::Heading)
                .font_size(t.text.lg.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        let described = self.description.clone();
        if let Some(d) = self.description {
            header = header.child(text(d).font_size(t.text.sm.size).color(c.text_muted));
        }

        let mut content = col()
            .w_full()
            .h_full()
            .gap(t.spacing.s4)
            .child(handle)
            .child(header)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .gap(t.spacing.s3)
                    .scroll_y()
                    .children(self.children),
            );
        if let Some(foot) = self.footer {
            content = content.child(foot);
        }

        let mut panel = overlay()
            .key(self.key)
            .role(Role::Dialog)
            .label(self.title)
            .modal()
            .anchor_rect(Rect::new(0.0, h, w, 0.0))
            .placement(
                Placement::default()
                    .side(Side::Top)
                    .cross(Cross::Start)
                    .gap(0.0)
                    .margin(0.0),
            )
            .size(w, self.height.min(h - 40.0))
            .pad_xy(t.spacing.s5, t.spacing.s4)
            .fill(c.raised)
            .border(
                1.0,
                if t.scheme.is_dark() {
                    c.line_strong
                } else {
                    c.line
                },
            )
            .radius_corners([t.radii.large, t.radii.large, 0.0, 0.0])
            .enter(Transition::fade(gentle(t)).offset(0.0, 32.0))
            .exit(Transition::fade(Motion::ease(t.motion.fast)).offset(0.0, 24.0))
            .child(content);
        if let Some(d) = described {
            panel = panel.describe(d);
        }
        if let Some(k) = self.initial_focus {
            panel = panel.initial_focus(k);
        }
        if let Some(cb) = self.on_dismiss {
            panel = panel.on_dismiss_with(move |s, a| cb(s, a));
        }
        [dim, panel]
    }
}
