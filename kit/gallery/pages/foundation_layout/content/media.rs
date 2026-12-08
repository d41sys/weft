//! The Content pages of pictures, video and brands: Media, MediaPlayers, CompareImage,
//! ImageZoom, PhotoViewer, Logo, LogoCloud and OgCard.

use weft::{Align, Builtin, Cx, El, ImageFit, col, image, row, wrap_row};
use weft_kit::{
    CompareSlider, ImageZoom, Logo, LogoCloud, LogoSize, Media, MediaControls, MediaEvent,
    MediaLabels, MediaModel, MediaPlayer, OgCard, OgData, OgDirection, OgPart, OgSize, PhotoViewer,
    PhotoViewerItem, PhotoViewerLabels, Switch, Text, TextInk, Tone, TypeSize, ZoomPanModel,
};

use super::readout;
use crate::App;
use crate::doc::{DocPage, Example};

/// A small caption under a specimen.
fn caption(cx: &Cx, words: &str) -> El<App> {
    Text::new(words)
        .size(TypeSize::Xs)
        .ink(TextInk::Muted)
        .mono(true)
        .build(cx)
}

/// A specimen over its caption, `w` wide.
fn captioned(cx: &Cx, w: f32, words: &str, el: El<App>) -> El<App> {
    col()
        .w(w)
        .shrink(0.0)
        .gap(cx.theme().spacing.s2)
        .child(el)
        .child(caption(cx, words))
}

pub fn media(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    DocPage::of("media")
        .once_ui("components/media")
        .example(
            Example::new(
                "media-basic",
                "A picture with a caption",
                Media::new("media-basic-frame", &st.chart, "A colour chart")
                    .aspect(2.0)
                    .width(420.0)
                    .caption("The colour chart the visual tests draw.")
                    .build(cx),
            )
            .description("A frame that holds its shape while the picture loads.")
            .code(
                r#"Media::new("chart", &picture, "A colour chart")
    .aspect(2.0)
    .width(420.0)
    .caption("The colour chart the visual tests draw.")
    .build(cx)"#,
            )
            .note("alt is what a screen reader says, and what a failed picture shows."),
        )
        .example(
            Example::new(
                "media-fit",
                "Fit, radius and border",
                wrap_row()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(captioned(
                        cx,
                        200.0,
                        "Cover",
                        Media::new("media-fit-cover", &st.chart, "Covered")
                            .aspect(1.0)
                            .fit(ImageFit::Cover)
                            .build(cx),
                    ))
                    .child(captioned(
                        cx,
                        200.0,
                        "Contain · border",
                        Media::new("media-fit-contain", &st.chart, "Contained")
                            .aspect(1.0)
                            .fit(ImageFit::Contain)
                            .border(true)
                            .build(cx),
                    ))
                    .child(captioned(
                        cx,
                        200.0,
                        "Fill · radius 24",
                        Media::new("media-fit-fill", &st.chart, "Stretched")
                            .aspect(1.0)
                            .fit(ImageFit::Fill)
                            .radius(24.0)
                            .build(cx),
                    )),
            )
            .code(
                r#"Media::new("cover", &picture, "Covered")
    .aspect(1.0)
    .fit(ImageFit::Cover)
    .radius(24.0)
    .border(true)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "media-states",
                "Loading and failed",
                wrap_row()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(captioned(
                        cx,
                        200.0,
                        "pending",
                        Media::pending("media-states-pending", "Not fetched yet")
                            .aspect(1.5)
                            .build(cx),
                    ))
                    .child(captioned(
                        cx,
                        200.0,
                        "loading(true)",
                        Media::new("media-states-loading", &st.chart, "Still fetching")
                            .aspect(1.5)
                            .loading(true)
                            .build(cx),
                    ))
                    .child(captioned(
                        cx,
                        200.0,
                        "failed",
                        Media::new(
                            "media-states-failed",
                            &st.broken,
                            "The picture did not load",
                        )
                        .aspect(1.5)
                        .build(cx),
                    )),
            )
            .description("A skeleton until there is a picture; the alt words when there is none.")
            .code(
                r#"Media::pending("cover", "Not fetched yet").aspect(1.5).build(cx);
Media::new("cover", &picture, "Still fetching").loading(true).build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "media-lightbox",
                "Lightbox",
                Media::new("media-lightbox-frame", &st.mark, "The weft mark")
                    .aspect(1.0)
                    .width(180.0)
                    .lightbox(
                        st.media_open,
                        "Enlarge the weft mark",
                        "Close",
                        &st.media_zoom,
                        |s: &mut App| &mut s.foundation_layout.content.media_zoom,
                        |s: &mut App, _, open| {
                            let st = &mut s.foundation_layout.content;
                            st.media_open = open;
                            if !open {
                                st.media_zoom = ZoomPanModel::new();
                            }
                        },
                    )
                    .build(cx),
            )
            .description("Press the picture to open it in a dialog where it zooms and pans.")
            .code(
                r#"Media::new("mark", &picture, "The weft mark")
    .lightbox(
        s.open,
        "Enlarge the weft mark",
        "Close",
        &s.zoom,
        |s: &mut App| &mut s.zoom,
        |s: &mut App, _, open| s.open = open,
    )
    .build(cx)"#,
            )
            .note("Escape, the close button or a press outside closes it."),
        )
        .build(s, cx)
}

fn labels() -> MediaLabels {
    MediaLabels {
        play: "Play".into(),
        pause: "Pause".into(),
        seek: "Position".into(),
        mute: "Mute".into(),
        unmute: "Unmute".into(),
        volume: "Volume".into(),
        full_window: "Fill the window".into(),
        exit_full_window: "Leave full window".into(),
        video: "Sample clip".into(),
    }
}

fn event_note(ev: MediaEvent) -> String {
    match ev {
        MediaEvent::ScrubBegin { .. } => "Scrubbing".into(),
        MediaEvent::Scrub(sec) => format!("Seek {}", weft::format_time(sec)),
        MediaEvent::ScrubEnd => "Finished scrubbing".into(),
        MediaEvent::FullWindow(true) => "Full-window playback".into(),
        MediaEvent::FullWindow(false) => "Windowed playback".into(),
    }
}

pub fn media_players(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    let state = cx.video(&st.clip);
    DocPage::of("media-players")
        .once_ui("components/mediaPlayers")
        .example(
            Example::new(
                "media-players-player",
                "MediaPlayer",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        MediaPlayer::new(
                            "media-players-video",
                            &st.clip,
                            labels(),
                            &st.player,
                            |s: &mut App| &mut s.foundation_layout.content.player,
                        )
                        .poster(&st.chart)
                        .loading_label("Loading video")
                        .on_event(|s: &mut App, _, ev| {
                            s.foundation_layout.content.player_note = event_note(ev);
                        })
                        .build(cx)
                        .w(560.0),
                    )
                    .child(readout(cx, "media-players-note", st.player_note.clone())),
            )
            .description(
                "A stage and its controls: play, a scrubber, volume and full window. \
                 With the stage in focus, Space or K plays, the arrows seek and M mutes.",
            )
            .code(
                r#"let labels = MediaLabels { play: "Play".into(), pause: "Pause".into(), /* … */ };
MediaPlayer::new("player", &s.clip, labels, &s.media, |s: &mut App| &mut s.media)
    .poster(&poster)
    .loading_label("Loading video")
    .on_event(|s: &mut App, _, ev| s.note = format!("{ev:?}"))
    .build(cx)"#,
            )
            .note("The kit has no words of its own: the app names every control in MediaLabels.")
            .note("Full window lays the player over the whole window; Escape leaves it."),
        )
        .example(
            Example::new(
                "media-players-bar",
                "MediaControls",
                MediaControls::new(
                    "media-players-controls",
                    &st.clip,
                    &state,
                    labels(),
                    &st.bar,
                    |s: &mut App| -> &mut MediaModel { &mut s.foundation_layout.content.bar },
                )
                .build(cx)
                .w(560.0),
            )
            .description("The bar on its own, for a stage the app draws, or audio with none.")
            .code(
                r#"let state = cx.video(&s.clip);
MediaControls::new("bar", &s.clip, &state, labels, &s.bar, |s: &mut App| &mut s.bar)
    .build(cx)
// or .player(stage, cx) to put the bar under the app's own stage"#,
            ),
        )
        .build(s, cx)
}

pub fn compare_image(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    let side = |opacity: f32| {
        image::<App>(&st.chart)
            .fit(ImageFit::Cover)
            .w_full()
            .h_full()
            .opacity(opacity)
    };
    DocPage::of("compare-image")
        .once_ui("components/compareImage")
        .example(
            Example::new(
                "compare-image-basic",
                "Before and after",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        CompareSlider::new(
                            "compare-image-slider",
                            "Grading comparison",
                            st.compare,
                            side(0.35),
                            side(1.0),
                        )
                        .size(480.0, 240.0)
                        .labels("Flat", "Graded")
                        .on_change(|s: &mut App, _, r| s.foundation_layout.content.compare = r)
                        .build(cx),
                    )
                    .child(readout(
                        cx,
                        "compare-image-note",
                        format!("Divider at {:.0}%", st.compare * 100.0),
                    )),
            )
            .description("Drag the divider, or focus it and use the arrows; Shift moves further.")
            .code(
                r#"CompareSlider::new("grade", "Grading comparison", s.split, before, after)
    .size(480.0, 240.0)
    .labels("Flat", "Graded")
    .on_change(|s: &mut App, _, r| s.split = r)
    .build(cx)"#,
            )
            .note("Both sides are any element: two pictures, two renders, two charts."),
        )
        .build(s, cx)
}

pub fn image_zoom(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    DocPage::of("image-zoom")
        .example(
            Example::new(
                "image-zoom-basic",
                "Zoom and pan",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        ImageZoom::new(
                            "image-zoom-viewer",
                            st.mark.clone(),
                            &st.zoom,
                            |s: &mut App| &mut s.foundation_layout.content.zoom,
                        )
                        .title("weft-256.png")
                        .height(300.0)
                        .build(cx),
                    )
                    .child(readout(
                        cx,
                        "image-zoom-note",
                        format!("Zoom {:.0}%", st.zoom.zoom * 100.0),
                    )),
            )
            .description("Scroll or pinch to zoom, drag to pan, or use the buttons in the corner.")
            .code(
                r#"ImageZoom::new("viewer", picture, &s.zoom, |s: &mut App| &mut s.zoom)
    .title("weft-256.png")
    .height(300.0)
    .build(cx)"#,
            )
            .note("The app keeps the ZoomPanModel, so it can reset the view or keep it between visits."),
        )
        .build(s, cx)
}

fn photos() -> Vec<PhotoViewerItem> {
    vec![
        PhotoViewerItem::new("harbour", "Harbour at dawn")
            .caption("First light over the north pier.")
            .meta("4032 × 3024 · f/2.8")
            .tone(Tone::Accent)
            .icon(Builtin::Camera),
        PhotoViewerItem::new("ridge", "Ridge line")
            .caption("The pass, an hour before the storm.")
            .meta("6000 × 4000 · f/8")
            .tone(Tone::Success)
            .icon(Builtin::Globe),
        PhotoViewerItem::new("market", "Night market")
            .caption("Lanterns on the old quarter's main street.")
            .meta("3840 × 2160 · f/1.8")
            .tone(Tone::Warning)
            .icon(Builtin::Star),
        PhotoViewerItem::new("glass", "Glasshouse")
            .meta("5472 × 3648 · RAW")
            .tone(Tone::Danger)
            .icon(Builtin::Sun),
    ]
}

/// The PhotoViewer's words.
fn photo_words() -> PhotoViewerLabels {
    PhotoViewerLabels {
        empty: "No photos".into(),
        open: "Open".into(),
        viewer: "Photo viewer".into(),
        zoom_out: "Zoom out".into(),
        zoom_reset: "Reset zoom".into(),
        zoom_in: "Zoom in".into(),
        close: "Close".into(),
        previous: "Previous photo".into(),
        next: "Next photo".into(),
        hint: "← → to browse, Esc to close".into(),
    }
}

fn viewer(s: &App) -> PhotoViewer<App> {
    let st = &s.foundation_layout.content;
    PhotoViewer::new("photo-viewer-gallery", photo_words(), photos(), st.photo)
        .zoom(st.photo_zoom)
        .on_select(|s: &mut App, _, i| s.foundation_layout.content.photo = i)
        .on_open(|s: &mut App, _, i| {
            let st = &mut s.foundation_layout.content;
            st.photo = i;
            st.photo_open = true;
        })
        .on_zoom(|s: &mut App, _, z| s.foundation_layout.content.photo_zoom = z)
        .on_close(|s: &mut App, _| {
            let st = &mut s.foundation_layout.content;
            st.photo_open = false;
            st.photo_zoom = 1.0;
        })
}

pub fn photo_viewer(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    DocPage::of("photo-viewer")
        .once_ui("components/photoViewer")
        .example(
            Example::new(
                "photo-viewer-basic",
                "Strip and lightbox",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(viewer(s).build(cx))
                    .child(readout(
                        cx,
                        "photo-viewer-note",
                        format!(
                            "Photo {} of 4{}",
                            st.photo + 1,
                            if st.photo_open { ", in the lightbox" } else { "" }
                        ),
                    )),
            )
            .description(
                "Pick a photo in the strip, then open it: the lightbox steps with the arrows and zooms.",
            )
            .code(
                r#"let words = PhotoViewerLabels {
    empty: "No photos".into(),
    open: "Open".into(),
    viewer: "Photo viewer".into(),
    zoom_out: "Zoom out".into(),
    zoom_reset: "Reset zoom".into(),
    zoom_in: "Zoom in".into(),
    close: "Close".into(),
    previous: "Previous photo".into(),
    next: "Next photo".into(),
    hint: "← → to browse, Esc to close".into(),
};
let viewer = PhotoViewer::new("photos", words, items, s.photo)
    .zoom(s.zoom)
    .on_select(|s: &mut App, _, i| s.photo = i)
    .on_open(|s: &mut App, _, i| { s.photo = i; s.open = true; })
    .on_zoom(|s: &mut App, _, z| s.zoom = z)
    .on_close(|s: &mut App, _| s.open = false);

// in the page
viewer.build(cx)
// over the window, while s.open
let [scrim, panel] = viewer.build_overlay(cx);"#,
            )
            .note("The lightbox is an overlay: the app lays it over the window while it is open."),
        )
        .build(s, cx)
}

/// The PhotoViewer's lightbox, over the window while it is open.
pub fn photo_viewer_overlay(s: &App, cx: &Cx) -> Vec<El<App>> {
    if !s.foundation_layout.content.photo_open {
        return Vec::new();
    }
    viewer(s).build_overlay(cx).into()
}

pub fn logo(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    let sizes = [
        (LogoSize::Xs, "Xs"),
        (LogoSize::S, "S"),
        (LogoSize::M, "M"),
        (LogoSize::L, "L"),
        (LogoSize::Xl, "Xl"),
    ];
    DocPage::of("logo")
        .once_ui("components/logo")
        .example(
            Example::new(
                "logo-marks",
                "Marks",
                wrap_row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s6)
                    .child(
                        Logo::new("logo-marks-icon", "Northwind")
                            .icon(Builtin::Compass)
                            .build(cx),
                    )
                    .child(
                        Logo::new("logo-marks-monogram", "Acme Labs")
                            .monogram()
                            .build(cx),
                    )
                    .child(
                        Logo::new("logo-marks-picture", "weft")
                            .picture(&st.mark)
                            .build(cx),
                    )
                    .child(Logo::new("logo-marks-word", "Globex").build(cx))
                    .child(
                        Logo::new("logo-marks-alone", "Initech")
                            .icon(Builtin::Zap)
                            .wordmark(false)
                            .build(cx),
                    ),
            )
            .description(
                "An icon, a monogram, a picture or just the name; wordmark(false) hides the name.",
            )
            .code(
                r#"Logo::new("brand", "Northwind").icon(Builtin::Compass).build(cx);
Logo::new("brand", "Acme Labs").monogram().build(cx);
Logo::new("brand", "weft").picture(&picture).build(cx);
Logo::new("brand", "Initech").icon(Builtin::Zap).wordmark(false).build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "logo-sizes",
                "Sizes",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .children(sizes.map(|(size, name)| {
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s4)
                            .child(caption(cx, name).w(40.0))
                            .child(
                                Logo::new(format!("logo-sizes-{name}"), "Acme Labs")
                                    .monogram()
                                    .size(size)
                                    .build(cx),
                            )
                    })),
            )
            .code(r#"Logo::new("brand", "Acme Labs").monogram().size(LogoSize::L).build(cx)"#),
        )
        .example(
            Example::new(
                "logo-link",
                "As a link",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        Logo::new("logo-link-home", "Northwind")
                            .icon(Builtin::Compass)
                            .on_press(|s: &mut App, _| {
                                s.foundation_layout.content.logo_note = "Went home".into();
                            })
                            .build(cx),
                    )
                    .child(readout(cx, "logo-note", st.logo_note.clone())),
            )
            .description("A logo with on_press or href is a link that takes the focus.")
            .code(
                r#"Logo::new("brand", "Northwind")
    .icon(Builtin::Compass)
    .on_press(|s: &mut App, _| s.go_home())   // or .href("https://northwind.example")
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn logo_cloud(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("logo-cloud")
        .once_ui("components/logoCloud")
        .example(
            Example::new(
                "logo-cloud-basic",
                "Basic",
                LogoCloud::new(
                    "logo-cloud-strip",
                    "Trusted by teams who ship every day",
                    [
                        (Builtin::Compass, "Northwind"),
                        (Builtin::Zap, "Initech"),
                        (Builtin::Globe, "Globex"),
                        (Builtin::Blocks, "Acme"),
                        (Builtin::Camera, "Hooli"),
                    ],
                )
                .build(cx),
            )
            .description("A caption over a strip of brands, each an icon and a name.")
            .code(
                r#"LogoCloud::new(
    "customers",
    "Trusted by teams who ship every day",
    [(Builtin::Compass, "Northwind"), (Builtin::Zap, "Initech"), (Builtin::Globe, "Globex")],
)
.build(cx)"#,
            )
            .note("The brands share the width equally; three to six read best."),
        )
        .build(s, cx)
}

fn og_data(s: &App) -> OgData {
    let st = &s.foundation_layout.content;
    OgData::new("https://weft.dev/blog/one-frame-at-a-time")
        .site("weft")
        .title("One frame at a time")
        .description("How weft lays out every frame from the state you hand it, and stays fast.")
        .cover(st.chart.clone())
        .favicon(st.mark.clone())
}

pub fn og_card(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    DocPage::of("og-card")
        .once_ui("components/ogCard")
        .example(
            Example::new(
                "og-card-basic",
                "A link preview",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        Switch::new("og-card-loading", "Loading")
                            .on(st.og_loading)
                            .on_change(|s: &mut App, _, on| s.foundation_layout.content.og_loading = on)
                            .build(cx),
                    )
                    .child(
                        OgCard::new("og-card-basic-card", og_data(s))
                            .loading(st.og_loading)
                            .on_press(|s: &mut App, _| {
                                s.foundation_layout.content.og_note = "Opened weft.dev".into();
                            })
                            .build(cx)
                            .w(360.0),
                    )
                    .child(readout(cx, "og-card-note", st.og_note.clone())),
            )
            .description(
                "The cover, site, title, description and address the app fetched; a skeleton while it loads.",
            )
            .code(
                r#"OgCard::new(
    "preview",
    OgData::new("https://weft.dev/blog/one-frame-at-a-time")
        .site("weft")
        .title("One frame at a time")
        .description("How weft lays out every frame…")
        .cover(cover)
        .favicon(icon),
)
.loading(s.loading)
.on_press(|s: &mut App, _| s.open_link())
.build(cx)"#,
            )
            .note("The kit fetches nothing: the app loads the page and hands over what it found."),
        )
        .example(
            Example::new(
                "og-card-sizes",
                "Sizes",
                wrap_row()
                    .w_full()
                    .align(Align::Start)
                    .gap(t.spacing.s4)
                    .child(captioned(
                        cx,
                        180.0,
                        "S",
                        OgCard::new("og-card-size-s", og_data(s)).size(OgSize::S).build(cx),
                    ))
                    .child(captioned(
                        cx,
                        240.0,
                        "M",
                        OgCard::new("og-card-size-m", og_data(s)).size(OgSize::M).build(cx),
                    ))
                    .child(captioned(
                        cx,
                        300.0,
                        "L",
                        OgCard::new("og-card-size-l", og_data(s)).size(OgSize::L).build(cx),
                    )),
            )
            .code(r#"OgCard::new("preview", data).size(OgSize::S).build(cx)"#),
        )
        .example(
            Example::new(
                "og-card-direction",
                "Direction and parts",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(
                        OgCard::new("og-card-row", og_data(s))
                            .direction(OgDirection::Row)
                            .build(cx),
                    )
                    .child(
                        OgCard::new("og-card-row-reverse", og_data(s))
                            .direction(OgDirection::RowReverse)
                            .hide(OgPart::Description)
                            .hide(OgPart::Url)
                            .build(cx),
                    ),
            )
            .description("The cover beside the words, on either side; hide drops a part.")
            .code(
                r#"OgCard::new("preview", data)
    .direction(OgDirection::RowReverse)
    .hide(OgPart::Description)
    .hide(OgPart::Url)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
