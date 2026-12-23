//! The `video` element.

use crate::cx::Cx;
use crate::el::{Align, El, Role, col, el, text};
use crate::image::{ImageFit, ImageSpec, Picture};

use super::Video;

/// What an element that shows a video is made from.
#[derive(Clone, PartialEq)]
pub(crate) struct VideoSpec {
    pub video: Video,
    pub fit: ImageFit,
}

/// An element that shows `video`: its frames as they arrive, and before the first one its
/// `poster`. Give it a width, a height, or both (and `fit` for what happens when they are not the
/// video's proportions); with neither it is the video's size, once the decoder says it. The box
/// is black behind a video that does not fill it. `label` is what a screen reader says of it.
///
/// The element only shows: play, pause and the rest are `Act::video_play` and its kin, and a
/// control bar is the kit's `MediaControls`.
///
/// ```
/// use weft_core::{ImageFit, Video, video};
///
/// let clip = Video::from_file("holiday.mp4").looping(true).muted(true);
/// let _view = video::<()>(&clip)
///     .size(480.0, 270.0)
///     .fit(ImageFit::Cover)
///     .radius(8.0)
///     .label("The beach, at dusk");
/// ```
#[track_caller]
pub fn video<S>(video: &Video) -> El<S> {
    let mut e: El<S> = el()
        .role(Role::Video)
        .shrink(0.0)
        .fill(crate::Color::BLACK)
        .clip();
    e.raw.props.video = Some(Box::new(VideoSpec {
        video: video.clone(),
        fit: ImageFit::default(),
    }));
    e
}

impl<S: 'static> El<S> {
    /// For a `video`: the picture shown until the first frame arrives (and after the video fails).
    #[track_caller]
    pub fn poster(mut self, poster: &Picture) -> Self {
        let fit = match self.p().video.as_deref() {
            Some(v) => v.fit,
            None => panic!("`poster` is for a `video`"),
        };
        self.p().image = Some(Box::new(ImageSpec {
            picture: poster.clone(),
            fit,
        }));
        self
    }

    /// For a `video`: draws the words of the caption track that was chosen
    /// (`Act::video_caption`) in a band at the foot of the video, in the colours of the theme's
    /// overlay. The view runs again when the words change, and not for each frame.
    #[track_caller]
    pub fn captions(mut self, cx: &Cx) -> Self {
        let Some(video) = self.p().video.as_deref().map(|v| v.video.clone()) else {
            panic!("`captions` is for a `video`");
        };
        let Some(words) = cx.video_caption(&video) else {
            return self;
        };
        let t = cx.theme();
        let size = t.text.md.size;
        let band = col()
            .absolute()
            .left(0.0)
            .right(0.0)
            .bottom(12.0)
            .align(Align::Center)
            .child(
                text(words)
                    .font_size(size)
                    .color(crate::Color::WHITE)
                    .text_align(crate::TextAlign::Center)
                    .fill(crate::Color::BLACK.with_alpha(0.72))
                    .radius(t.radii.small)
                    .pad_xy(8.0, 3.0)
                    .max_w(cx.size().0 * 0.8),
            );
        self.child(band)
    }
}
