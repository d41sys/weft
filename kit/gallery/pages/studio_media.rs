//! Once: Studio & Media gallery page (Tier 2): TransformHandles, SnapGuides, Scrubber,
//! PhotoViewer, PeerCursor / PeerCursorStage, OgCard, and MediaLibrary.

use weft::{Align, Builtin, Cx, El, Role, col, el, row, text};
use weft_kit::{
    Button, ButtonSize, ButtonVariant, CanvasBox, MediaAsset, MediaKind, MediaLibrary, OgCard,
    OgData, OgSize, PeerCursorData, PeerCursorStage, PhotoViewer, PhotoViewerItem,
    PhotoViewerLabels, Scrubber, ScrubberBlock, ScrubberTrack, Tone, TransformHandles,
    fmt_timecode,
};

use super::readout;
use crate::Kit;

thread_local! {
    /// The OgCard's cover and site icon: what an app would have fetched and loaded.
    static OG_COVER: weft::Picture =
        weft::Picture::from_bytes(include_bytes!("../../../gallery/assets/swatch.png").to_vec());
    static OG_ICON: weft::Picture = weft::Picture::from_bytes(
        include_bytes!("../../../gallery/assets/icon/weft-256.png").to_vec(),
    );
}

/// Sample photo items shared between the inline gallery preview and fullscreen lightbox overlay.
pub fn sample_photos() -> Vec<PhotoViewerItem> {
    vec![
        PhotoViewerItem::new("metal", "Metal Shader Pass")
            .caption("Hardware-accelerated vector & blur pipeline rendered at 120 Hz.")
            .meta("3840 × 2160 · PNG")
            .tone(Tone::Accent)
            .icon(Builtin::Zap),
        PhotoViewerItem::new("icons", "Vector Icon Grid")
            .caption("72 rounded 1.5 px linear icons calibrated for light and dark schemes.")
            .meta("2400 × 1600 · SVG")
            .tone(Tone::Success)
            .icon(Builtin::Sun),
        PhotoViewerItem::new("spatial", "Spatial Canvas")
            .caption("Magnetic alignment guides with edge & center snapping feedback.")
            .meta("2560 × 1440 · WEBP")
            .tone(Tone::Warning)
            .icon(Builtin::Compass),
        PhotoViewerItem::new("tokens", "Token Matrix")
            .caption("Semantic zinc surface hierarchy across light, dark, and penta presets.")
            .meta("1920 × 1200 · PNG")
            .tone(Tone::Danger)
            .icon(Builtin::Blocks),
    ]
}

/// Sample assets for the desktop [`MediaLibrary`].
pub fn sample_media_assets() -> Vec<MediaAsset> {
    vec![
        MediaAsset::new("hero", "hero-frame.png", MediaKind::Image, "2.4 MB")
            .dimensions("2400 × 1600"),
        MediaAsset::new("reel", "launch-reel.mp4", MediaKind::Video, "18.6 MB").dimensions("00:30"),
        MediaAsset::new("chime", "ui-chime.wav", MediaKind::Audio, "1.8 MB").dimensions("00:08"),
        MediaAsset::new("spec", "design-spec.pdf", MediaKind::Document, "940 KB")
            .dimensions("14 pages"),
        MediaAsset::new("pass", "shader-pass.png", MediaKind::Image, "3.1 MB")
            .dimensions("3840 × 2160"),
        MediaAsset::new("cut", "demo-cut.mp4", MediaKind::Video, "12.4 MB").dimensions("00:18"),
    ]
}

/// Sample collaborators for [`PeerCursorStage`].
pub fn sample_peer_cursors() -> Vec<PeerCursorData> {
    vec![
        PeerCursorData::new("ada", "Ada", 0.14, 0.16)
            .tone(Tone::Accent)
            .status("Editing hero"),
        PeerCursorData::new("lin", "Lin", 0.56, 0.52)
            .tone(Tone::Success)
            .status("Checking grid"),
        PeerCursorData::new("mina", "Mina", 0.24, 0.72)
            .tone(Tone::Warning)
            .status("Reviewing copy"),
    ]
}

/// Builds the Once: Studio & Media gallery page showcasing Tier 2 Studio, Media, and Collab
/// components.
pub fn studio_media(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let section = |title: &str, blurb: &str, extra: Option<El<Kit>>, body: El<Kit>| {
        let mut head = row().w_full().align(Align::Center).gap(8.0).child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(
                    text(title)
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted)),
        );
        if let Some(right) = extra {
            head = head.child(right);
        }
        col().w_full().gap(8.0).child(head).child(body)
    };

    // 1. TransformHandles + SnapGuides
    let xform_sec = section(
        "TransformHandles & SnapGuides",
        "8-point resize handles, vector rotation knob, Arrow nudge, and live edge/center snap guides with pixel gaps.",
        None,
        TransformHandles::new("os-xform", "Artboard Selection", s.os_box)
            .size(800.0, 194.0)
            .snap_threshold(10.0)
            .selection_label("Hero Frame")
            .targets([
                ("Nav Rail", CanvasBox::new(28.0, 58.0, 152.0, 74.0)),
                ("Inspector", CanvasBox::new(612.0, 58.0, 160.0, 74.0)),
            ])
            .on_change(|k: &mut Kit, _, next| {
                k.os_box = next;
                k.os_note = format!(
                    "Box {:.0},{:.0} {:.0}x{:.0} {:.0}deg",
                    next.x, next.y, next.w, next.h, next.rotation_deg
                );
            })
            .build(cx),
    );

    // 2. Scrubber (Multi-track timeline)
    let tracks = [
        ScrubberTrack::new(
            "video",
            "Video",
            [
                ScrubberBlock::new("v-intro", "Intro Title", 0.0, 7_500.0).tone(Tone::Accent),
                ScrubberBlock::new("v-hero", "Hero Cut", 8_200.0, 21_200.0).tone(Tone::Accent),
                ScrubberBlock::new("v-outro", "Outro Fade", 22_000.0, 29_500.0).tone(Tone::Warning),
            ],
        )
        .icon(Builtin::Camera),
        ScrubberTrack::new(
            "audio",
            "Audio",
            [
                ScrubberBlock::new("a-synth", "Synth Bed", 1_200.0, 17_400.0).tone(Tone::Success),
                ScrubberBlock::new("a-voice", "Voiceover", 18_200.0, 28_600.0).tone(Tone::Success),
            ],
        )
        .icon(Builtin::Music),
        ScrubberTrack::new(
            "captions",
            "Captions",
            [
                ScrubberBlock::new("c-en", "EN Subtitles", 4_000.0, 15_600.0).tone(Tone::Neutral),
                ScrubberBlock::new("c-cta", "CTA Callout", 19_400.0, 27_400.0).tone(Tone::Neutral),
            ],
        )
        .icon(Builtin::File),
    ];

    let scrubber_sec = section(
        "Scrubber",
        "Multi-track clip timeline with ruler ticks, 1×/2× zoom, playhead seeking, and clip selection.",
        None,
        Scrubber::new(
            "os-scrubber",
            "Launch Cut",
            30_000.0,
            s.os_playhead_ms,
            tracks,
        )
        .zoom(s.os_scrubber_zoom)
        .playing(s.os_scrubber_playing)
        .selected_block(s.os_scrubber_block.clone())
        .on_toggle_play(|k: &mut Kit, _| {
            k.os_scrubber_playing = !k.os_scrubber_playing;
            k.os_note = if k.os_scrubber_playing {
                "Timeline playing".into()
            } else {
                "Timeline paused".into()
            };
        })
        .on_seek(|k: &mut Kit, _, ms| {
            k.os_playhead_ms = ms;
            k.os_note = format!("Seeked timeline to {}", fmt_timecode(ms));
        })
        .on_select_block(|k: &mut Kit, _, bid| {
            k.os_scrubber_block = Some(bid.clone());
            k.os_note = format!("Selected clip {bid}");
        })
        .on_zoom(|k: &mut Kit, _, z| {
            k.os_scrubber_zoom = z;
            k.os_note = format!("Timeline zoom {z:.0}x");
        })
        .build(cx),
    );

    // 3. PeerCursorStage + OgCard (2-column row)
    let peers_sec = section(
        "PeerCursorStage",
        "Live multiplayer pointers with vector arrows, presence chips, and status pills.",
        None,
        PeerCursorStage::new("os-peers", "Design Canvas", s.os_peers.clone())
            .height(206.0)
            .selected(s.os_peer_sel.clone())
            .on_select(|k: &mut Kit, _, id| {
                k.os_peer_sel = Some(id.clone());
                k.os_note = format!("Focused peer {id}");
            })
            .on_toggle(|k: &mut Kit, _, id| {
                if let Some(p) = k.os_peers.iter_mut().find(|p| p.id == id) {
                    p.active = !p.active;
                    let state = if p.active { "shown" } else { "hidden" };
                    k.os_note = format!("Peer {id} {state}");
                }
            })
            .build(cx),
    );

    let og_toggle = Button::new(
        "os-og-toggle",
        if s.os_og_loading {
            "Show loaded"
        } else {
            "Skeleton mode"
        },
    )
    .variant(ButtonVariant::Outline)
    .size(ButtonSize::Small)
    .on_press(|k: &mut Kit, _| {
        k.os_og_loading = !k.os_og_loading;
        k.os_note = if k.os_og_loading {
            "OgCard loading skeleton".into()
        } else {
            "OgCard loaded".into()
        };
    })
    .build(cx);

    let og_sec = section(
        "OgCard",
        "Open Graph link preview: the app's loaded cover and site icon, title, description, and a Skeleton while it loads.",
        Some(og_toggle),
        OgCard::new(
            "os-og",
            OgData::new("https://weft.dev/blog/studio-primitives")
                .title("Zero-Idle-CPU Studio Primitives on Metal & WebGPU")
                .description(
                    "Architecture notes on spatial snapping, multi-track scrubbing, and deterministic snapshot testing.",
                )
                .cover(OG_COVER.with(Clone::clone))
                .favicon(OG_ICON.with(Clone::clone)),
        )
        .size(OgSize::S)
        .loading(s.os_og_loading)
        .on_press(|k: &mut Kit, _| {
            k.os_note = "Opened OgCard weft.dev".into();
        })
        .build(cx),
    );

    // 4. PhotoViewer inline preview + lightbox trigger
    let photos = sample_photos();
    let photo_sec = section(
        "PhotoViewer",
        "Inline gallery preview strip with fullscreen modal lightbox, keyboard navigation, zoom, and filmstrip.",
        None,
        PhotoViewer::new("os-photo", photo_labels(), photos, s.os_photo_idx)
            .zoom(s.os_photo_zoom)
            .on_select(|k: &mut Kit, _, idx| {
                k.os_photo_idx = idx;
                k.os_note = format!("Selected photo {}", idx + 1);
            })
            .on_open(|k: &mut Kit, _, idx| {
                k.os_photo_idx = idx;
                k.os_photo_open = true;
                k.os_note = format!("Opened lightbox photo {}", idx + 1);
            })
            .build(cx),
    );

    // 5. MediaLibrary
    let media_sec = section(
        "MediaLibrary",
        "Desktop asset browser composing SearchBar and ProgressBar with kind filters, Grid/List toggle, and selection.",
        None,
        MediaLibrary::new("os-media", "Project Assets", sample_media_assets())
            .query(s.os_media_query.clone())
            .kind_filter(s.os_media_kind)
            .view_mode(s.os_media_view)
            .selected(s.os_media_selected.iter().cloned())
            .uploading("export-4k.mov", 0.68)
            .on_query(|k: &mut Kit, _, q| {
                k.os_media_query = q;
            })
            .on_kind(|k: &mut Kit, _, kind| {
                k.os_media_kind = kind;
                let lbl = kind.map_or("All", MediaKind::label);
                k.os_note = format!("Media filter: {lbl}");
            })
            .on_view_mode(|k: &mut Kit, _, mode| {
                k.os_media_view = mode;
                k.os_note = format!("Media view: {mode:?}");
            })
            .on_toggle_select(|k: &mut Kit, _, id| {
                if !k.os_media_selected.remove(&id) {
                    k.os_media_selected.insert(id.clone());
                }
                k.os_note = format!("Media selected: {}", k.os_media_selected.len());
            })
            .on_clear_selection(|k: &mut Kit, _| {
                k.os_media_selected.clear();
                k.os_note = "Media selection cleared".into();
            })
            .build(cx),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s5)
        .child(xform_sec)
        .child(scrubber_sec)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.18).child(peers_sec))
                .child(col().w(0.0).grow(0.82).child(og_sec)),
        )
        .child(photo_sec)
        .child(media_sec)
        .child(el().h(2.0))
        .child(readout(
            t,
            "os-note",
            if s.os_note.is_empty() {
                "Nudge the selection box, scrub the timeline, toggle peers, open the photo lightbox, or browse media assets."
                    .into()
            } else {
                s.os_note.clone()
            },
        ))
}

/// The words of the photo viewer.
fn photo_labels() -> PhotoViewerLabels {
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

/// Appends the fullscreen [`PhotoViewer`] modal lightbox overlay to `root` when open.
pub fn studio_media_overlays(mut root: El<Kit>, s: &Kit, cx: &Cx) -> El<Kit> {
    if s.os_photo_open {
        let [dim, panel] =
            PhotoViewer::new("os-photo", photo_labels(), sample_photos(), s.os_photo_idx)
                .zoom(s.os_photo_zoom)
                .on_select(|k: &mut Kit, _, idx| {
                    k.os_photo_idx = idx;
                    k.os_note = format!("Lightbox photo {}", idx + 1);
                })
                .on_zoom(|k: &mut Kit, _, z| {
                    k.os_photo_zoom = z;
                    k.os_note = format!("Lightbox zoom {:.0}%", z * 100.0);
                })
                .on_close(|k: &mut Kit, _| {
                    k.os_photo_open = false;
                    k.os_note = "Closed lightbox".into();
                })
                .build_overlay(cx);
        root = root.child(dim).child(panel);
    }
    root
}
