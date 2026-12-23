//! The pages of the kit's `files`: cropping a picture, files and their uploads, faces made
//! from names, and the marks of how things stand.

use std::rc::Rc;

use weft::{Align, Cx, El, Picture, col, el, row, text};
use weft_kit::{
    AchievementMedal, AttachmentItem, AttachmentLabels, AttachmentList, Avatar, AvatarSpot,
    AvatarStyle, AvatarUpload, AvatarUploadLabels, AvatarWithBadge, BellModel, Button, ButtonSize,
    ButtonVariant, Crop, CropAspect, CropperLabels, CropperModel, FileCard, FileCardLabels,
    FileIcon, FileState, FileUnits, FolderCard, GeneratedAvatar, ImageCropper, LevelBadge,
    MedalLabels, Metal, NewBadge, NotificationBell, PresenceRing, QueuedFile, RingLabels,
    RingState, RunState, Seal, StampMark, StatusGlyph, StatusPill, StorageBar, StorageLabels,
    StoragePart, Tone, UploadQueue, UploadQueueLabels, UploadState, VerifiedMark, crop_pixels,
};

use crate::App;
use crate::doc::{DocPage, Example, captioned, demos, note, say, stack};

/// The size of the demo photograph.
const SHOT: (u32, u32) = (640, 440);

/// The demo models of these pages.
pub struct State {
    shot: Picture,
    pixels: Rc<Vec<u8>>,
    cropper: CropperModel,
    round: CropperModel,
    cut: Option<(Picture, u32, u32)>,
    face: Option<Picture>,
    face_progress: Option<f32>,
    face_error: Option<(u64, String)>,
    attempts: u64,
    files: Vec<(&'static str, bool)>,
    queue: Vec<QueuedFile>,
    storage_lit: Option<usize>,
    ring: RingState,
    bell: BellModel,
    run: usize,
    earned: bool,
    celebrate: bool,
    struck: u64,
    badge: u64,
}

impl Default for State {
    fn default() -> State {
        let pixels = Rc::new(scene(SHOT.0, SHOT.1));
        let shot = Picture::from_rgba(SHOT.0, SHOT.1, pixels.to_vec());
        let mut queue = vec![
            QueuedFile::new("a", "Harbour at dusk.jpg", 3_400_000),
            QueuedFile::new("b", "Interview recording, second take.m4a", 18_200_000),
            QueuedFile::new("c", "Budget 2027.xlsx", 240_000),
            QueuedFile::new("d", "Site export.zip", 96_000_000),
        ];
        queue[0].state = UploadState::Done;
        queue[1].state = UploadState::Uploading;
        queue[1].sent = 7_900_000;
        queue[3].state = UploadState::Failed("The connection dropped".into());
        queue[3].sent = 20_000_000;
        State {
            cropper: CropperModel::new(SHOT.0, SHOT.1).stage(420.0, 300.0),
            round: CropperModel::new(SHOT.0, SHOT.1)
                .stage(300.0, 240.0)
                .with_aspect(1.0),
            shot,
            pixels,
            cut: None,
            face: None,
            face_progress: None,
            face_error: None,
            attempts: 0,
            files: vec![
                ("Floor plan.pdf", true),
                ("Harbour.jpg", true),
                ("notes.md", true),
                ("Walkthrough.mp4", true),
            ],
            queue,
            storage_lit: None,
            ring: RingState::New,
            bell: BellModel::new(2),
            run: 1,
            earned: false,
            celebrate: false,
            struck: 0,
            badge: 0,
        }
    }
}

/// A drawn landscape to stand for a photograph: sky, a sun, two ridges and water.
fn scene(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
    };
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let mut c = mix([52.0, 92.0, 150.0], [244.0, 176.0, 128.0], v / 0.62);
            let sun = ((u - 0.68) * (w as f32 / h as f32)).hypot(v - 0.34);
            c = mix(c, [255.0, 232.0, 176.0], (0.1 - sun) * 60.0);
            let far = 0.52 + 0.07 * (u * 9.0).sin() + 0.03 * (u * 23.0).sin();
            let near = 0.66 + 0.09 * (u * 5.0 + 2.0).sin() + 0.02 * (u * 31.0).sin();
            if v > far {
                c = mix([92.0, 84.0, 130.0], [130.0, 108.0, 140.0], (v - far) * 4.0);
            }
            if v > near {
                c = mix([34.0, 62.0, 74.0], [20.0, 38.0, 48.0], (v - near) * 3.0);
            }
            if v > 0.84 {
                let ripple = ((v * 210.0).sin() * (u * 17.0 + v * 40.0).sin()).max(0.0);
                c = mix([46.0, 88.0, 120.0], [210.0, 170.0, 150.0], ripple * 0.6);
            }
            out.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    out
}

fn st(s: &mut App) -> &mut State {
    &mut s.library.files
}

fn page_of(id: &str, s: &App, cx: &Cx, examples: Vec<Example>) -> El<App> {
    examples
        .into_iter()
        .fold(DocPage::of(id), DocPage::example)
        .build(s, cx)
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let examples = match id {
        "image-cropper" => cropper(s, cx),
        "avatar-upload" => avatar_upload(s, cx),
        "file-icon" => file_icons(cx),
        "file-card" => file_cards(s, cx),
        "attachment-list" => attachments(s, cx),
        "upload-queue" => queue(s, cx),
        "folder-card" => folders(s, cx),
        "storage-bar" => storage(s, cx),
        "generated-avatar" => faces(cx),
        "presence-ring" => rings(s, cx),
        "avatar-with-badge" => spots(cx),
        "notification-bell" => bell(s, cx),
        "status-glyph" => glyphs(s, cx),
        "status-pill" => pills(s, cx),
        "new-badge" => new_badge(s, cx),
        "verified-mark" => verified(cx),
        "level-badge" => levels(cx),
        "achievement-medal" => medals(s, cx),
        "seal" => seals(cx),
        "stamp-mark" => stamps(s, cx),
        _ => return None,
    };
    Some(page_of(id, s, cx, examples))
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

fn cropper_labels() -> CropperLabels {
    CropperLabels {
        frame: "Crop frame".into(),
        zoom: "Zoom".into(),
        turn: "Turn".into(),
        reset: "Reset".into(),
        shape: "Shape".into(),
    }
}

fn small(cx: &Cx, key: &str, words: &str, run: fn(&mut App)) -> El<App> {
    Button::new(key, words)
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::Compact)
        .on_press(move |s: &mut App, _| run(s))
        .build(cx)
}

fn cropper(s: &App, cx: &Cx) -> Vec<Example> {
    let m = &s.library.files;
    let free = ImageCropper::new("crop", &m.shot, &m.cropper, cropper_labels())
        .aspects([
            CropAspect::new("Free", None),
            CropAspect::new("Square", Some(1.0)),
            CropAspect::new("4:3", Some(4.0 / 3.0)),
            CropAspect::new("16:9", Some(16.0 / 9.0)),
        ])
        .bind(|s: &mut App| &mut st(s).cropper)
        .on_change(|s: &mut App, _, crop: Crop| {
            let cut = crop_pixels(&st(s).pixels, SHOT.0, SHOT.1, crop);
            st(s).cut = cut.map(|c| {
                (
                    Picture::from_rgba(c.width, c.height, c.rgba),
                    c.width,
                    c.height,
                )
            });
            say(
                s,
                "image-cropper",
                format!(
                    "{} × {} at {}, {}, turned {}",
                    crop.width, crop.height, crop.x, crop.y, crop.turns
                ),
            );
        })
        .build(cx);
    let cut = m.cut.as_ref().map_or_else(
        || el(),
        |(p, w, h)| {
            let fit = (140.0 / *w as f32).min(140.0 / *h as f32);
            let shown = weft::image(p)
                .size(*w as f32 * fit, *h as f32 * fit)
                .radius(cx.theme().radii.small)
                .clip()
                .label("The cut part");
            captioned(cx, "crop_pixels", shown)
        },
    );
    let round = ImageCropper::new("crop-round", &m.shot, &m.round, cropper_labels())
        .round(true)
        .bind(|s: &mut App| &mut st(s).round)
        .build(cx);
    vec![
        Example::new(
            "free",
            "A frame over a picture",
            stack(
                cx,
                [
                    demos(cx).align(Align::Start).child(free).child(cut),
                    note(s, cx, "image-cropper", "Drag the frame or its handles"),
                ],
            ),
        )
        .description(
            "Arrows move the frame, Shift sizes it, plus and minus zoom, r turns. The model \
             answers with whole picture pixels.",
        )
        .code(
            "ImageCropper::new(\"crop\", &picture, &s.cropper, labels)\n    \
             .aspects([CropAspect::new(\"Free\", None)])\n    \
             .bind(|s| &mut s.cropper)\n    .on_change(|s, _, crop| s.cut(crop))",
        ),
        Example::new("round", "A round frame", demos(cx).child(round))
            .code("ImageCropper::new(..).round(true)"),
    ]
}

fn upload_labels() -> AvatarUploadLabels {
    AvatarUploadLabels {
        name: "Profile picture".into(),
        choose: "Choose a picture".into(),
        replace: "Replace".into(),
        remove: "Remove".into(),
        retry: "Try again".into(),
        uploading: "Uploading".into(),
    }
}

fn avatar_upload(s: &App, cx: &Cx) -> Vec<Example> {
    let m = &s.library.files;
    let up = AvatarUpload::new("face", upload_labels())
        .picture(m.face.as_ref())
        .progress(m.face_progress)
        .failed(m.face_error.clone())
        .on_choose(|s: &mut App, _| {
            let f = st(s);
            f.face = Some(f.shot.clone());
            f.face_progress = Some(0.4);
            f.face_error = None;
        })
        .on_retry(|s: &mut App, _| {
            st(s).face_progress = Some(0.1);
            st(s).face_error = None;
        })
        .on_remove(|s: &mut App, _| {
            st(s).face = None;
            st(s).face_progress = None;
            st(s).face_error = None;
        })
        .build(cx);
    let controls = demos(cx)
        .child(small(cx, "face-finish", "Finish", |s| {
            st(s).face_progress = None;
        }))
        .child(small(cx, "face-fail", "Fail", |s| {
            let f = st(s);
            f.attempts += 1;
            f.face_progress = None;
            f.face_error = Some((f.attempts, "The picture is over 5 MB".into()));
        }));
    vec![
        Example::new("upload", "Choose, send, replace", stack(cx, [up, controls]))
            .description("The app opens its chooser and sends; the place shows how it goes.")
            .code(
                "AvatarUpload::new(\"face\", labels)\n    .picture(s.face.as_ref())\n    \
                 .progress(s.progress)\n    .on_choose(|s, act| s.choose(act))",
            ),
    ]
}

fn file_icons(cx: &Cx) -> Vec<Example> {
    let names = [
        "report.pdf",
        "photo.jpg",
        "take.m4a",
        "clip.mp4",
        "site.zip",
        "main.rs",
        "sales.csv",
        "app.toml",
        "blob",
    ];
    let row_of = |size: f32| {
        names.iter().fold(demos(cx), |row, name| {
            row.child(FileIcon::new(*name).size(size).build(cx))
        })
    };
    vec![
        Example::new("kinds", "By the name", row_of(56.0)).code("FileIcon::new(\"report.pdf\")"),
        Example::new("sizes", "Small", stack(cx, [row_of(32.0), row_of(20.0)])),
    ]
}

fn card_labels() -> FileCardLabels {
    FileCardLabels {
        queued: "Waiting".into(),
        uploading: "Uploading".into(),
        done: "Uploaded".into(),
        retry: "Try again".into(),
        remove: "Remove".into(),
    }
}

fn file_cards(s: &App, cx: &Cx) -> Vec<Example> {
    let m = &s.library.files;
    let card = |key: &str, name: &str, state: FileState| {
        FileCard::new(key.to_owned(), name, card_labels())
            .detail("2.4 MB")
            .state(state)
            .on_remove(|s: &mut App, _| say(s, "file-card", "Removed"))
            .on_retry(|s: &mut App, _| say(s, "file-card", "Sending again"))
    };
    let all = col()
        .w(380.0)
        .gap(cx.theme().spacing.s2)
        .child(
            card(
                "card-ready",
                "Quarterly review with appendices, final (3).pdf",
                FileState::Ready,
            )
            .on_open(|s: &mut App, _| say(s, "file-card", "Opened"))
            .build(cx),
        )
        .child(card("card-up", "Walkthrough.mp4", FileState::Uploading(0.62)).build(cx))
        .child(card("card-done", "notes.md", FileState::Done).build(cx))
        .child(
            card(
                "card-failed",
                "Site export.zip",
                FileState::Failed("The connection dropped".into()),
            )
            .build(cx),
        )
        .child(
            card("card-picture", "Harbour.jpg", FileState::Queued)
                .picture(Some(&m.shot))
                .build(cx),
        );
    vec![
        Example::new(
            "states",
            "States",
            stack(cx, [all, note(s, cx, "file-card", "Press a file")]),
        )
        .code(
            "FileCard::new(\"f\", \"Walkthrough.mp4\", labels)\n    .detail(\"2.4 MB\")\n    \
             .state(FileState::Uploading(0.62))\n    .on_remove(|s, _| s.remove())",
        ),
    ]
}

fn attachments(s: &App, cx: &Cx) -> Vec<Example> {
    let m = &s.library.files;
    let items = || {
        m.files.iter().filter(|(_, on)| *on).map(|(name, _)| {
            let item = AttachmentItem::new(*name, *name).detail("480 KB");
            if name.ends_with(".jpg") {
                item.picture(m.shot.clone())
            } else {
                item
            }
        })
    };
    let labels = AttachmentLabels {
        name: "Attachments".into(),
        remove: "Remove".into(),
    };
    let list = |key: &str, tiles: bool| {
        AttachmentList::new(key.to_owned(), items(), labels.clone())
            .tiles(tiles)
            .on_open(|s: &mut App, _, id| say(s, "attachment-list", format!("Opened {id}")))
            .on_remove(|s: &mut App, _, id| {
                if let Some(f) = st(s).files.iter_mut().find(|f| f.0 == id) {
                    f.1 = false;
                }
                say(s, "attachment-list", format!("Removed {id}"));
            })
            .build(cx)
    };
    let restore = small(cx, "attach-restore", "Put them back", |s| {
        st(s).files.iter_mut().for_each(|f| f.1 = true);
    });
    vec![
        Example::new(
            "rows",
            "Rows",
            col().w(360.0).child(list("att-rows", false)),
        )
        .code("AttachmentList::new(\"a\", items, labels).on_remove(|s, _, id| s.drop(id))"),
        Example::new(
            "tiles",
            "Tiles",
            stack(
                cx,
                [
                    list("att-tiles", true),
                    note(s, cx, "attachment-list", "Press a file"),
                    demos(cx).child(restore),
                ],
            ),
        )
        .code("AttachmentList::new(..).tiles(true)"),
    ]
}

fn queue_labels() -> UploadQueueLabels {
    UploadQueueLabels {
        name: "Uploads".into(),
        summary: Rc::new(|done, all| format!("{done} of {all} uploaded")),
        clear: "Clear finished".into(),
        file: card_labels(),
        units: FileUnits::new(["B", "KB", "MB", "GB", "TB"]),
    }
}

fn queue(s: &App, cx: &Cx) -> Vec<Example> {
    let up = UploadQueue::new("queue", s.library.files.queue.clone(), queue_labels())
        .on_retry(|s: &mut App, _, id| {
            if let Some(f) = st(s).queue.iter_mut().find(|f| f.id == id) {
                f.state = UploadState::Uploading;
            }
            say(s, "upload-queue", "Sending again");
        })
        .on_remove(|s: &mut App, _, id| st(s).queue.retain(|f| f.id != id))
        .on_clear(|s: &mut App, _| st(s).queue.retain(|f| f.state != UploadState::Done))
        .build(cx);
    let step = small(cx, "queue-step", "Send some", |s| {
        for f in &mut st(s).queue {
            if f.state == UploadState::Queued {
                f.state = UploadState::Uploading;
            } else if f.state == UploadState::Uploading {
                f.sent = f.sent.saturating_add(f.bytes / 3);
                if f.sent >= f.bytes {
                    f.state = UploadState::Done;
                }
            }
        }
    });
    vec![
        Example::new(
            "queue-example",
            "Many at once",
            col()
                .w(420.0)
                .gap(cx.theme().spacing.s3)
                .child(up)
                .child(demos(cx).child(step))
                .child(note(s, cx, "upload-queue", "The bar counts bytes")),
        )
        .code("UploadQueue::new(\"q\", s.files.clone(), labels).on_retry(|s, _, id| s.send(id))"),
    ]
}

fn folders(s: &App, cx: &Cx) -> Vec<Example> {
    let folder = |key: &str, name: &str, detail: &str, tone: Tone| {
        let said = name.to_owned();
        FolderCard::new(key.to_owned(), name, detail)
            .tone(tone)
            .on_open(move |s: &mut App, _| say(s, "folder-card", format!("Opened {said}")))
            .build(cx)
    };
    let row_of = demos(cx)
        .child(folder("dir-design", "Design", "24 files", Tone::Accent))
        .child(folder("dir-invoices", "Invoices", "8 files", Tone::Success))
        .child(folder(
            "dir-photos",
            "Site photos from March",
            "312 files",
            Tone::Warning,
        ))
        .child(folder("dir-old", "Old", "Empty", Tone::Neutral));
    vec![
        Example::new(
            "folders",
            "Folders",
            stack(cx, [row_of, note(s, cx, "folder-card", "Point at one")]),
        )
        .description("The flap gives way and the papers rise under the pointer or the keyboard.")
        .code("FolderCard::new(\"d\", \"Design\", \"24 files\").on_open(|s, _| s.open())"),
    ]
}

fn storage(s: &App, cx: &Cx) -> Vec<Example> {
    let labels = || StorageLabels {
        name: "Storage".into(),
        free: "Free".into(),
        used: Rc::new(|used, all| format!("{used} of {all} used")),
        units: FileUnits::new(["B", "KB", "MB", "GB", "TB"]),
    };
    let gb = 1_000_000_000;
    let parts = |k: u64| {
        [
            StoragePart::new("Photos", 38 * gb * k),
            StoragePart::new("Video", 21 * gb * k),
            StoragePart::new("Documents", 6 * gb * k),
            StoragePart::new("Other", gb / 3 * k),
        ]
    };
    let lit = StorageBar::new("storage", parts(1), 100 * gb, labels())
        .selected(s.library.files.storage_lit)
        .on_select(|s: &mut App, _, part| st(s).storage_lit = part)
        .build(cx);
    let over = StorageBar::new("storage-over", parts(2), 100 * gb, labels()).build(cx);
    vec![
        Example::new("parts", "By kind", col().w(420.0).child(lit)).code(
            "StorageBar::new(\"s\", parts, quota, labels)\n    .selected(s.lit)\n    \
             .on_select(|s, _, part| s.lit = part)",
        ),
        Example::new("over", "Over the quota", col().w(420.0).child(over)),
    ]
}

const PEOPLE: [&str; 12] = [
    "Ada Lovelace",
    "Grace Hopper",
    "Alan Turing",
    "Katherine Johnson",
    "Linus",
    "Margaret Hamilton",
    "Barbara Liskov",
    "Donald",
    "Radia Perlman",
    "Ken",
    "Frances Allen",
    "Edsger",
];

fn faces(cx: &Cx) -> Vec<Example> {
    let style = |style: AvatarStyle, size: f32| {
        PEOPLE.iter().fold(demos(cx), |row, name| {
            row.child(
                GeneratedAvatar::new(*name)
                    .style(style)
                    .size(size)
                    .build(cx),
            )
        })
    };
    let names = ["Beams", "Rings", "Pixels", "Waves", "Marble", "Faces"];
    let mut all: Vec<Example> = AvatarStyle::ALL
        .into_iter()
        .zip(names)
        .map(|(st, name)| {
            Example::new(name.to_lowercase(), name, style(st, 48.0)).code(format!(
                "GeneratedAvatar::new(name).style(AvatarStyle::{name}).size(48.0)"
            ))
        })
        .collect();
    let small = AvatarStyle::ALL.into_iter().fold(demos(cx), |row, st| {
        row.child(
            GeneratedAvatar::new("Ada Lovelace")
                .style(st)
                .size(24.0)
                .build(cx),
        )
        .child(
            GeneratedAvatar::new("Weft project")
                .style(st)
                .size(64.0)
                .square(true)
                .build(cx),
        )
    });
    all.push(Example::new(
        "shapes",
        "Small, and square for things",
        small,
    ));
    all
}

fn rings(s: &App, cx: &Cx) -> Vec<Example> {
    let labels = || RingLabels {
        new: "New story".into(),
        seen: "Seen".into(),
        live: "Live".into(),
    };
    let ring = |key: &str, name: &str, state: RingState| {
        let face = GeneratedAvatar::new(name)
            .style(AvatarStyle::Faces)
            .size(56.0)
            .build(cx);
        PresenceRing::new(key.to_owned(), name, face, 56.0, labels())
            .state(state)
            .on_press(|s: &mut App, _| {
                st(s).ring = RingState::Seen;
                say(s, "presence-ring", "Opened the story");
            })
            .build(cx)
    };
    let row_of = demos(cx)
        .child(captioned(
            cx,
            "press me",
            ring("ring-a", "Ada Lovelace", s.library.files.ring),
        ))
        .child(captioned(
            cx,
            "seen",
            ring("ring-b", "Grace Hopper", RingState::Seen),
        ))
        .child(captioned(
            cx,
            "live",
            ring("ring-c", "Alan Turing", RingState::Live),
        ));
    vec![
        Example::new(
            "rings",
            "New, seen and live",
            stack(
                cx,
                [row_of, note(s, cx, "presence-ring", "Press a new one")],
            ),
        )
        .code("PresenceRing::new(\"r\", name, face, 56.0, labels).state(RingState::Live)"),
    ]
}

fn spots(cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let face = |name: &str| GeneratedAvatar::new(name).size(56.0).build(cx);
    let count = || {
        row()
            .h(16.0)
            .min_w(16.0)
            .pad_xy(4.0, 0.0)
            .center()
            .radius(8.0)
            .fill(t.colors.accent)
            .role(weft::Role::Text)
            .label("3 new")
            .child(
                text("3")
                    .font_size(t.text.xs.size.min(11.0))
                    .color(t.colors.on_accent)
                    .a11y_hidden(true),
            )
    };
    let online = || {
        el().size(10.0, 10.0)
            .radius(5.0)
            .fill(t.colors.success)
            .role(weft::Role::Image)
            .label("Online")
    };
    let one = AvatarWithBadge::new("ada", face("Ada Lovelace"), 56.0)
        .spot(AvatarSpot::TopEnd, count())
        .spot(AvatarSpot::BottomEnd, online())
        .build(cx);
    let two = AvatarWithBadge::new("grace", face("Grace Hopper"), 56.0)
        .spot(
            AvatarSpot::BottomEnd,
            VerifiedMark::new("spot-verified", "Verified").build(cx),
        )
        .build(cx);
    let three = AvatarWithBadge::new("ken", Avatar::new("Ken", "KE").size(56.0).build(cx), 56.0)
        .spot(
            AvatarSpot::BottomStart,
            LevelBadge::new("spot-level", "Level 7", 7)
                .size(24.0)
                .build(cx),
        )
        .spot(AvatarSpot::TopEnd, online())
        .build(cx);
    vec![
        Example::new(
            "spots",
            "Marks on the corners",
            demos(cx).child(one).child(two).child(three),
        )
        .code(r#"AvatarWithBadge::new("ada", face, 56.0).spot(AvatarSpot::TopEnd, mark)"#),
    ]
}

fn bell(s: &App, cx: &Cx) -> Vec<Example> {
    let m = &s.library.files.bell;
    let label = format!("Notifications, {} unread", m.count());
    let number = NotificationBell::new("bell-live", label.clone(), m)
        .on_press(|s: &mut App, _| {
            st(s).bell.set(0);
            say(s, "notification-bell", "Read them all");
        })
        .build(cx);
    let dot = NotificationBell::new("bell-dot", label, m)
        .dot(true)
        .build(cx);
    let more = small(cx, "bell-more", "One more arrives", |s| {
        let n = st(s).bell.count();
        st(s).bell.set(n.saturating_add(1));
    });
    let many = small(cx, "bell-many", "A hundred more", |s| {
        let n = st(s).bell.count();
        st(s).bell.set(n.saturating_add(100));
    });
    vec![
        Example::new(
            "bell",
            "Rings when the count grows",
            stack(
                cx,
                [
                    demos(cx).child(number).child(dot).child(more).child(many),
                    note(s, cx, "notification-bell", "Press the bell to read"),
                ],
            ),
        )
        .code("s.bell.set(count);\nNotificationBell::new(\"b\", label, &s.bell)"),
    ]
}

const RUNS: [(RunState, &str); 6] = [
    (RunState::Queued, "Queued"),
    (RunState::Running, "Running"),
    (RunState::Passed, "Passed"),
    (RunState::Failed, "Failed"),
    (RunState::Cancelled, "Cancelled"),
    (RunState::Skipped, "Skipped"),
];

fn next_run(cx: &Cx, key: &str) -> El<App> {
    small(cx, key, "Next state", |s| {
        st(s).run = (st(s).run + 1) % RUNS.len();
    })
}

fn glyphs(s: &App, cx: &Cx) -> Vec<Example> {
    let (state, words) = RUNS[s.library.files.run % RUNS.len()];
    let all = |size: f32| {
        RUNS.iter().fold(demos(cx), |row, &(state, words)| {
            row.child(captioned(
                cx,
                words,
                StatusGlyph::new(format!("glyph-{size}-{words}"), state, words)
                    .size(size)
                    .build(cx),
            ))
        })
    };
    let one = demos(cx)
        .child(
            StatusGlyph::new("glyph-live", state, words)
                .size(32.0)
                .build(cx),
        )
        .child(next_run(cx, "glyph-next"));
    vec![
        Example::new("all", "Six states", stack(cx, [all(16.0), all(28.0)]))
            .code("StatusGlyph::new(\"g\", RunState::Passed, \"Passed\")"),
        Example::new("cross", "Crossing", one),
    ]
}

fn pills(s: &App, cx: &Cx) -> Vec<Example> {
    let (state, words) = RUNS[s.library.files.run % RUNS.len()];
    let all = RUNS.iter().fold(demos(cx), |row, &(state, words)| {
        row.child(StatusPill::new(format!("pill-{words}"), state, words).build(cx))
    });
    let one = demos(cx)
        .child(StatusPill::new("pill-live", state, words).build(cx))
        .child(next_run(cx, "pill-next"));
    vec![
        Example::new("all", "Six states", all)
            .code("StatusPill::new(\"p\", RunState::Running, \"Running\")"),
        Example::new("cross", "Crossing", one),
    ]
}

fn new_badge(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let line = row()
        .align(Align::Center)
        .gap(t.spacing.s2)
        .child(text("Saved searches").font_size(t.text.sm.size))
        .child(NewBadge::new(format!("new-{}", s.library.files.badge), "New").build(cx));
    let again = small(cx, "new-again", "Show again", |s| st(s).badge += 1);
    vec![
        Example::new("badge", "A sheen, once", demos(cx).child(line).child(again))
            .code("NewBadge::new(\"new\", \"New\")"),
    ]
}

fn verified(cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let line = row()
        .align(Align::Center)
        .gap(4.0)
        .child(text("Ada Lovelace").weight(t.text.weight.semibold))
        .child(VerifiedMark::new("verified", "Verified").build(cx));
    let sizes = demos(cx)
        .child(line)
        .child(
            VerifiedMark::new("verified-l", "Verified")
                .size(32.0)
                .build(cx),
        )
        .child(
            VerifiedMark::new("verified-g", "Official")
                .size(32.0)
                .tone(Tone::Success)
                .build(cx),
        )
        .child(
            VerifiedMark::new("verified-w", "Partner")
                .size(32.0)
                .tone(Tone::Warning)
                .build(cx),
        );
    vec![
        Example::new("mark", "Beside a name", sizes).code("VerifiedMark::new(\"v\", \"Verified\")"),
    ]
}

fn levels(cx: &Cx) -> Vec<Example> {
    let row_of = demos(cx)
        .child(
            LevelBadge::new("level-1", "Level 1", 1)
                .tone(Tone::Neutral)
                .build(cx),
        )
        .child(
            LevelBadge::new("level-7", "Level 7", 7)
                .progress(0.6)
                .build(cx),
        )
        .child(
            LevelBadge::new("level-42", "Level 42", 42)
                .progress(0.25)
                .tone(Tone::Success)
                .size(64.0)
                .build(cx),
        )
        .child(
            LevelBadge::new("level-1000", "Level 1000", 1000)
                .progress(1.0)
                .tone(Tone::Warning)
                .size(64.0)
                .build(cx),
        );
    vec![
        Example::new("levels", "Levels", row_of)
            .code("LevelBadge::new(\"l\", \"Level 7\", 7).progress(0.6)"),
    ]
}

fn medal_labels() -> MedalLabels {
    MedalLabels {
        earned: "Earned".into(),
        locked: "Locked".into(),
    }
}

fn medals(s: &App, cx: &Cx) -> Vec<Example> {
    let m = &s.library.files;
    let metals = Metal::ALL
        .into_iter()
        .zip(["Bronze", "Silver", "Gold", "Platinum"])
        .fold(demos(cx).align(Align::Start), |row, (metal, name)| {
            row.child(
                AchievementMedal::new(format!("medal-{name}"), name, metal, medal_labels())
                    .caption("12 March")
                    .earned(true)
                    .build(cx),
            )
        });
    let live = AchievementMedal::new("medal-live", "First release", Metal::Gold, medal_labels())
        .caption(if m.earned { "Today" } else { "Ship once" })
        .earned(m.earned)
        .celebrate(m.celebrate)
        .build(cx);
    let buttons = demos(cx)
        .child(
            Button::new("medal-earn", "Earn it")
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Compact)
                .on_press(|s: &mut App, a| {
                    st(s).earned = true;
                    st(s).celebrate = true;
                    a.after("medal-sparks", 0.8, |s: &mut App, _| {
                        st(s).celebrate = false
                    });
                })
                .build(cx),
        )
        .child(small(cx, "medal-lock", "Lock it", |s| st(s).earned = false));
    vec![
        Example::new("metals", "Metals", metals)
            .code("AchievementMedal::new(\"m\", \"Gold\", Metal::Gold, labels).earned(true)"),
        Example::new(
            "earn",
            "Locked, then earned",
            stack(cx, [demos(cx).child(live), buttons]),
        ),
    ]
}

fn seals(cx: &Cx) -> Vec<Example> {
    let row_of = demos(cx)
        .child(Seal::new("seal", "Certified").caption("2027").build(cx))
        .child(
            Seal::new("seal-b", "Quality checked")
                .caption("No. 0418")
                .tone(Tone::Success)
                .size(144.0)
                .build(cx),
        )
        .child(
            Seal::new("seal-c", "Original")
                .tone(Tone::Neutral)
                .size(88.0)
                .build(cx),
        );
    vec![
        Example::new("seals", "Seals", row_of)
            .code("Seal::new(\"s\", \"Certified\").caption(\"2027\")"),
    ]
}

fn stamps(s: &App, cx: &Cx) -> Vec<Example> {
    let row_of = demos(cx)
        .child(
            StampMark::new("stamp-paid", "Paid")
                .caption("12 Mar 2027")
                .tone(Tone::Success)
                .struck(s.library.files.struck)
                .build(cx),
        )
        .child(StampMark::new("stamp-void", "Void").angle(6.0).build(cx))
        .child(
            StampMark::new("stamp-draft", "Draft")
                .tone(Tone::Neutral)
                .angle(-3.0)
                .build(cx),
        );
    let again = small(cx, "stamp-again", "Stamp again", |s| st(s).struck += 1);
    vec![
        Example::new(
            "stamps",
            "Stamps",
            stack(cx, [row_of, demos(cx).child(again)]),
        )
        .code("StampMark::new(\"s\", \"Paid\").caption(date).struck(s.struck)"),
    ]
}
