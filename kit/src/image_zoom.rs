//! Interactive [`ImageZoom`] lightbox / stage viewer wrapping a [`Picture`] inside [`ZoomPan`]
//! with optional caption and close button.

use std::rc::Rc;

use weft::{Align, Builtin, Cx, El, ImageFit, Key, Picture, Role, col, icon, image, row, text};

use crate::look::{hover, pressable, quick};
use crate::zoom_pan::{ZoomPan, ZoomPanModel};

type Callback<S> = Rc<dyn Fn(&mut S)>;

/// Clean interactive image viewer with wheel zoom, drag pan, floating HUD, and optional header.
pub struct ImageZoom<S> {
    key: Key,
    picture: Picture,
    title: Option<String>,
    height: f32,
    model: ZoomPanModel,
    get: fn(&mut S) -> &mut ZoomPanModel,
    on_close: Option<Callback<S>>,
}

impl<S: 'static> ImageZoom<S> {
    /// Creates an image zoom viewer for `picture`.
    pub fn new(
        key: impl Into<Key>,
        picture: Picture,
        model: &ZoomPanModel,
        get: fn(&mut S) -> &mut ZoomPanModel,
    ) -> ImageZoom<S> {
        ImageZoom {
            key: key.into(),
            picture,
            title: None,
            height: 280.0,
            model: *model,
            get,
            on_close: None,
        }
    }

    /// Sets an optional title shown in a minimal header bar.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = Some(words.into());
        self
    }

    /// Sets the stage height in logical px (clamped to at least 120; non-finite values are ignored).
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.max(120.0);
        }
        self
    }

    /// Adds a close button in the header calling `f`.
    pub fn on_close(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Builds the image zoom viewer element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let stage = ZoomPan::new(
            format!("{}:stage", self.key),
            self.title.clone().unwrap_or_else(|| "Image preview".into()),
            &self.model,
            self.get,
            image(&self.picture)
                .fit(ImageFit::Contain)
                .w_full()
                .h(self.height - 16.0),
        )
        .height(self.height)
        .build(cx);

        if self.title.is_none() && self.on_close.is_none() {
            return stage;
        }

        let mut header = row()
            .w_full()
            .align(Align::Center)
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .gap(t.spacing.s2)
            .fill(c.raised)
            .child(
                text(self.title.unwrap_or_default())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .grow(1.0),
            );
        if let Some(close) = self.on_close {
            let btn = row()
                .key(format!("{}:close", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label("Close preview")
                .size(26.0, 26.0)
                .radius(t.radii.small)
                .hover_fill(hover(t))
                .animate(quick(t))
                .center()
                .child(icon(Builtin::Close).size(14.0).color(c.text_muted).el())
                .on_press_with(move |s, _| close(s));
            header = header.child(pressable(t, btn, false));
        }

        col()
            .key(self.key)
            .w_full()
            .gap(t.spacing.s2)
            .child(header)
            .child(stage)
    }
}
