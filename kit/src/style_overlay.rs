//! [`StyleOverlay`]: the [`StylePanel`] in a [`Sheet`].

use std::rc::Rc;

use weft::{Act, Cx, El, Key};

use crate::dialog::{Edge, Sheet};
use crate::look::Action;
use crate::style_panel::StylePanel;

/// The live theme settings in a sheet from an edge of the window, the right unless told
/// otherwise: a [`Sheet`] titled by the app that holds a
/// [`StylePanel`], holds the focus while it is open and closes by its button, Escape or a press
/// on the dimmed window. Like a sheet, it is put in the view while it is open; the panel scrolls
/// when the window is short.
pub struct StyleOverlay<S> {
    key: Key,
    title: String,
    panel: StylePanel<S>,
    edge: Edge,
    size: f32,
    close: Option<String>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> StyleOverlay<S> {
    /// A sheet titled `title` holding `panel`.
    pub fn new(key: impl Into<Key>, title: impl Into<String>, panel: StylePanel<S>) -> Self {
        StyleOverlay {
            key: key.into(),
            title: title.into(),
            panel,
            edge: Edge::Right,
            size: 320.0,
            close: None,
            on_dismiss: None,
        }
    }

    /// The edge it comes from ([`Edge::Right`] unless told otherwise).
    pub fn edge(mut self, edge: Edge) -> Self {
        self.edge = edge;
        self
    }

    /// Its width, or its height from the top or the bottom (320 px unless told otherwise).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }

    /// A close button in the corner, named `label`.
    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.close = Some(label.into());
        self
    }

    /// Runs when it is closed: its button, Escape, or a press on the dimmed window.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds the scrim and the sheet, clamping its span to the viewport so narrow windows never
    /// clip or overflow.
    pub fn build(self, cx: &Cx) -> [El<S>; 2] {
        let (win_w, win_h) = cx.size();
        let avail = match self.edge {
            Edge::Left | Edge::Right => (win_w - 24.0).max(200.0),
            Edge::Top | Edge::Bottom => (win_h - 24.0).max(200.0),
        };
        let mut sheet = Sheet::new(self.key, self.title, self.edge)
            .size(self.size.min(avail))
            .scroll_body(true)
            .child(self.panel.build(cx));
        if let Some(label) = self.close {
            sheet = sheet.close_label(label);
        }
        if let Some(f) = self.on_dismiss {
            sheet = sheet.on_dismiss(move |s, a| f(s, a));
        }
        sheet.build(cx)
    }
}
