//! [`Media`]: a picture in a frame of a set shape, a placeholder while it loads, a caption
//! under it, and a press that enlarges it into a lightbox.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, El, ImageFit, Key, Picture, PictureState, Role, col, el, icon, image,
};

use crate::dialog::Dialog;
use crate::image_zoom::ImageZoom;
use crate::look::{Handler, PRESS_SCALE_CARD, pressable, quick};
use crate::progress::Skeleton;
use crate::typography::{Text, TextInk, TypeSize};
use crate::zoom_pan::ZoomPanModel;

/// What a [`Media`] frame shows for the state of its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaShows {
    /// The placeholder: the picture is on its way, or the app said it is loading.
    Placeholder,
    /// The picture.
    Picture,
    /// The picture could not be read; its description is shown in its place.
    Failed,
}

/// What a frame shows for a picture in `state` when the app says it is (or is not) `loading`.
pub fn media_shows(state: Option<&PictureState>, loading: bool) -> MediaShows {
    match state {
        _ if loading => MediaShows::Placeholder,
        None | Some(PictureState::Loading) => MediaShows::Placeholder,
        Some(PictureState::Ready { .. }) => MediaShows::Picture,
        Some(PictureState::Failed(_)) => MediaShows::Failed,
    }
}

/// How the lightbox of a [`Media`] is opened and closed.
struct Lightbox<S> {
    open: bool,
    enlarge_label: String,
    close_label: String,
    on_toggle: Handler<S, bool>,
    zoom: ZoomPanModel,
    get: fn(&mut S) -> &mut ZoomPanModel,
}

/// A picture in a frame (Once UI's `Media`): a set width-to-height ratio the picture covers, a
/// pulsing placeholder in its place until it is decoded, its description (`alt`) in its place
/// when it cannot be read, and a caption under it. With [`Media::lightbox`] the frame is a
/// button that opens the picture in a dialog where it can be zoomed and panned. For tools it is
/// an image named by its description.
pub struct Media<S> {
    key: Key,
    picture: Option<Picture>,
    alt: String,
    aspect: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    fit: ImageFit,
    radius: Option<f32>,
    border: bool,
    caption: Option<String>,
    loading: bool,
    lightbox: Option<Lightbox<S>>,
}

impl<S: 'static> Media<S> {
    /// A frame for `picture`, described for those who cannot see it as `alt`.
    pub fn new(key: impl Into<Key>, picture: &Picture, alt: impl Into<String>) -> Media<S> {
        Media {
            key: key.into(),
            picture: Some(picture.clone()),
            alt: alt.into(),
            aspect: Some(16.0 / 9.0),
            width: None,
            height: None,
            fit: ImageFit::Cover,
            radius: None,
            border: false,
            caption: None,
            loading: false,
            lightbox: None,
        }
    }

    /// A frame with no picture yet: the placeholder until one is given.
    pub fn pending(key: impl Into<Key>, alt: impl Into<String>) -> Media<S> {
        Media {
            key: key.into(),
            picture: None,
            alt: alt.into(),
            aspect: Some(16.0 / 9.0),
            width: None,
            height: None,
            fit: ImageFit::Cover,
            radius: None,
            border: false,
            caption: None,
            loading: true,
            lightbox: None,
        }
    }

    /// The frame's width over its height (16 / 9 by default). Ignored when a height is set.
    pub fn aspect(mut self, ratio: f32) -> Self {
        if ratio.is_finite() && ratio > 0.0 {
            self.aspect = Some(ratio);
        }
        self
    }

    /// A fixed width, px (the frame fills its parent's width by default).
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px.max(1.0));
        self
    }

    /// A fixed height, px, in place of the ratio.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px.max(1.0));
        self.aspect = None;
        self
    }

    /// What the picture does in the frame (it covers it by default).
    pub fn fit(mut self, fit: ImageFit) -> Self {
        self.fit = fit;
        self
    }

    /// The frame's corner radius, px (the theme's medium radius by default).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(px.max(0.0));
        self
    }

    /// A hairline around the frame.
    pub fn border(mut self, on: bool) -> Self {
        self.border = on;
        self
    }

    /// Words under the picture.
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = Some(words.into());
        self
    }

    /// Shows the placeholder whatever the picture's state (the app is still fetching it).
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// The frame is a button named `enlarge_label` that opens the picture in a lightbox, open
    /// while `open`; `on_toggle` is told `true` to open it and `false` to close it (by its
    /// close button named `close_label`, Escape or a press outside). `zoom` is the lightbox's
    /// zoom and pan, kept by the app.
    pub fn lightbox(
        mut self,
        open: bool,
        enlarge_label: impl Into<String>,
        close_label: impl Into<String>,
        zoom: &ZoomPanModel,
        get: fn(&mut S) -> &mut ZoomPanModel,
        on_toggle: impl Fn(&mut S, &mut Act, bool) + 'static,
    ) -> Self {
        self.lightbox = Some(Lightbox {
            open,
            enlarge_label: enlarge_label.into(),
            close_label: close_label.into(),
            on_toggle: Rc::new(on_toggle),
            zoom: *zoom,
            get,
        });
        self
    }

    /// Builds the frame, and the lightbox while it is open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let radius = self.radius.unwrap_or(t.radii.medium);
        let state = self.picture.as_ref().map(|p| cx.picture(p));
        let shows = media_shows(state.as_ref(), self.loading);

        // A frame that enlarges is a button; the picture in it is the image tools hear.
        let pressable_frame = self.lightbox.is_some();
        let inner: El<S> = match (shows, &self.picture) {
            (MediaShows::Picture, Some(p)) => image(p)
                .fit(self.fit)
                .w_full()
                .h_full()
                .label(self.alt.clone())
                .a11y_hidden(!pressable_frame),
            (MediaShows::Failed, _) => col()
                .w_full()
                .h_full()
                .center()
                .gap(t.spacing.s2)
                .pad(t.spacing.s3)
                .fill(c.sunken)
                .child(
                    icon(Builtin::CircleAlert)
                        .size(20.0)
                        .color(c.text_muted)
                        .el(),
                )
                .child(
                    Text::new(self.alt.clone())
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
            _ => Skeleton::rect(4.0)
                .radius(0.0)
                .build(cx)
                .w_full()
                .h_full()
                .a11y_hidden(true),
        };
        let mut frame = el()
            .key(format!("{k}:frame"))
            .role(Role::Image)
            .label(self.alt.clone())
            .clip()
            .radius(radius)
            .fill(c.sunken)
            .child(inner);
        frame = match self.width {
            Some(w) => frame.w(w).shrink(0.0),
            None => frame.w_full(),
        };
        frame = match (self.height, self.aspect) {
            (Some(h), _) => frame.h(h),
            (None, Some(r)) => frame.aspect(r),
            (None, None) => frame,
        };
        if self.border {
            frame = frame.border(1.0, c.line);
        }

        let mut lightbox = None;
        if let Some(lb) = self.lightbox {
            let f = Rc::clone(&lb.on_toggle);
            frame = pressable(
                t,
                frame
                    .role(Role::Button)
                    .label(lb.enlarge_label)
                    .focusable()
                    .focus_ring(c.focus_ring)
                    .pressed_scale(PRESS_SCALE_CARD)
                    .animate(quick(t))
                    .on_press_with(move |s, a| f(s, a, true)),
                false,
            );
            if lb.open
                && let Some(p) = &self.picture
            {
                let (w, h) = cx.size();
                let close = Rc::clone(&lb.on_toggle);
                let [dim, panel] = Dialog::new(format!("{k}:lightbox"), self.alt.clone())
                    .close_label(lb.close_label)
                    .size((w * 0.9).min(1200.0))
                    .on_dismiss(move |s, a| close(s, a, false))
                    .child(
                        ImageZoom::new(format!("{k}:zoom"), p.clone(), &lb.zoom, lb.get)
                            .height((h * 0.7).max(160.0))
                            .build(cx),
                    )
                    .build(cx);
                lightbox = Some([dim, panel]);
            }
        }

        let mut out = col()
            .key(self.key)
            .gap(t.spacing.s2)
            .align(Align::Stretch)
            .child(frame);
        if self.width.is_none() {
            out = out.w_full();
        }
        if let Some(words) = self.caption {
            out = out.child(
                Text::new(words)
                    .size(TypeSize::Sm)
                    .ink(TextInk::Muted)
                    .build(cx),
            );
        }
        if let Some([dim, panel]) = lightbox {
            out = out.child(dim).child(panel);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_shows_the_placeholder_until_the_picture_is_ready() {
        assert_eq!(media_shows(None, false), MediaShows::Placeholder);
        assert_eq!(
            media_shows(Some(&PictureState::Loading), false),
            MediaShows::Placeholder
        );
        let ready = PictureState::Ready {
            width: 4,
            height: 3,
        };
        assert_eq!(media_shows(Some(&ready), false), MediaShows::Picture);
        assert_eq!(media_shows(Some(&ready), true), MediaShows::Placeholder);
        assert_eq!(
            media_shows(Some(&PictureState::Failed("gone".into())), false),
            MediaShows::Failed
        );
    }
}
