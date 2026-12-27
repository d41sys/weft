//! The parts of `files`: what a person sees and can do with them, and what the app gets.

use crate::common;

use common::{key, node, rect};
use weft::{Cx, El, KeyEvent, Picture, Runtime, col};
use weft_kit::{
    AttachmentItem, AttachmentLabels, AttachmentList, AvatarStyle, AvatarUpload,
    AvatarUploadLabels, BellModel, CategoryBar, CategorySlice, Crop, CropEvent, CropHandle,
    CropperLabels, CropperModel, FileCard, FileCardLabels, FileIcon, FileState, FileUnits,
    FolderCard, GeneratedAvatar, ImageCropper, LevelBadge, NotificationBell, QueuedFile, RunState,
    StatusGlyph, UploadQueue, UploadQueueLabels, UploadState, crop_pixels, queue_progress,
};

/// A picture of 3 x 2 whose pixels are numbered 0..6 in their first byte.
fn numbered() -> Vec<u8> {
    (0..6u8).flat_map(|i| [i, 0, 0, 255]).collect()
}

fn part(x: u32, y: u32, width: u32, height: u32, turns: u8) -> Crop {
    Crop {
        x,
        y,
        width,
        height,
        turns,
    }
}

#[test]
fn crop_pixels_turns_and_refuses() {
    let px = numbered();
    let ids = |turns, w, h| -> Vec<u8> {
        let out = crop_pixels(&px, 3, 2, part(0, 0, w, h, turns)).unwrap();
        out.rgba.chunks(4).map(|p| p[0]).collect()
    };
    // 0 1 2 / 3 4 5
    assert_eq!(ids(0, 3, 2), [0, 1, 2, 3, 4, 5]);
    assert_eq!(ids(1, 2, 3), [3, 0, 4, 1, 5, 2]);
    assert_eq!(ids(2, 3, 2), [5, 4, 3, 2, 1, 0]);
    assert_eq!(ids(3, 2, 3), [2, 5, 1, 4, 0, 3]);
    let one = crop_pixels(&px, 3, 2, part(2, 1, 1, 1, 0)).unwrap();
    assert_eq!(one.rgba[0], 5);
    for bad in [
        part(0, 0, 0, 1, 0),
        part(1, 0, 3, 1, 0),
        part(u32::MAX, 0, 2, 1, 0),
        part(0, 0, 3, 2, 1),
    ] {
        assert_eq!(crop_pixels(&px, 3, 2, bad), None, "{bad:?}");
    }
    assert_eq!(crop_pixels(&px, 4, 2, part(0, 0, 1, 1, 0)), None);
    assert_eq!(
        crop_pixels(&px, u32::MAX, u32::MAX, part(0, 0, 1, 1, 0)),
        None
    );
}

#[test]
fn a_cropper_model_keeps_the_frame_in_the_picture() {
    let inside = |m: &CropperModel, w: u32, h: u32| {
        let c = m.crop();
        let (tw, th) = if c.turns.is_multiple_of(2) {
            (w, h)
        } else {
            (h, w)
        };
        assert!(c.width >= 1 && c.x + c.width <= tw, "{c:?}");
        assert!(c.height >= 1 && c.y + c.height <= th, "{c:?}");
    };
    let mut m = CropperModel::new(640, 440).with_aspect(16.0 / 9.0);
    let start = m.crop();
    for ev in [
        CropEvent::Grab(CropHandle::SouthEast),
        CropEvent::Drag(9999.0, 9999.0),
        CropEvent::Drop,
        CropEvent::Zoom(4.0),
        CropEvent::Nudge(-9999.0, f32::NAN),
        CropEvent::Turn,
        CropEvent::Zoom(f32::INFINITY),
        CropEvent::Zoom(1.0),
    ] {
        m.apply(ev);
        inside(&m, 640, 440);
    }
    let turned = m.crop();
    assert_eq!(turned.turns, 1);
    assert!((turned.width as f32 / turned.height as f32 - 16.0 / 9.0).abs() < 0.05);
    m.apply(CropEvent::Reset);
    assert_eq!(m.crop(), start);
    for (w, h) in [(0, 0), (1, 1), (u32::MAX, 1)] {
        let mut m = CropperModel::new(w, h).stage(f32::NAN, -1.0);
        m.apply(CropEvent::Zoom(8.0));
        m.apply(CropEvent::Grow(-50.0, 0.0));
        m.apply(CropEvent::Turn);
        assert!(m.crop().width >= 1);
    }
}

struct Ui {
    crop: CropperModel,
    changes: Vec<Crop>,
    bell: BellModel,
    said: Vec<String>,
    shot: Picture,
    queue: Vec<QueuedFile>,
}

fn file_labels() -> FileCardLabels {
    FileCardLabels {
        queued: "Waiting".into(),
        uploading: "Uploading".into(),
        done: "Uploaded".into(),
        retry: "Try again".into(),
        remove: "Remove".into(),
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let units = || FileUnits::new(["B", "KB", "MB", "GB", "TB"]);
    col()
        .size(700.0, 1600.0)
        .gap(8.0)
        .child(
            ImageCropper::new(
                "crop",
                &s.shot,
                &s.crop,
                CropperLabels {
                    frame: "Frame".into(),
                    zoom: "Zoom".into(),
                    turn: "Turn".into(),
                    reset: "Reset".into(),
                    shape: "Shape".into(),
                },
            )
            .bind(|s: &mut Ui| &mut s.crop)
            .on_change(|s: &mut Ui, _, c| s.changes.push(c))
            .build(cx),
        )
        .child(
            UploadQueue::new(
                "queue",
                s.queue.clone(),
                UploadQueueLabels {
                    name: "Uploads".into(),
                    summary: std::rc::Rc::new(|d, n| format!("{d}/{n}")),
                    clear: "Clear".into(),
                    file: file_labels(),
                    units: units(),
                },
            )
            .on_retry(|s: &mut Ui, _, id| s.said.push(format!("retry {id}")))
            .on_remove(|s: &mut Ui, _, id| s.said.push(format!("remove {id}")))
            .build(cx),
        )
        .child(
            AttachmentList::new(
                "att",
                [AttachmentItem::new("x", "plan.pdf").detail("4 KB")],
                AttachmentLabels {
                    name: "Attachments".into(),
                    remove: "Remove".into(),
                },
            )
            .on_open(|s: &mut Ui, _, id| s.said.push(format!("open {id}")))
            .on_remove(|s: &mut Ui, _, id| s.said.push(format!("drop {id}")))
            .build(cx),
        )
        .child(
            NotificationBell::new("bell", "Notifications", &s.bell)
                .on_press(|s: &mut Ui, _| s.bell.set(0))
                .build(cx),
        )
        .child(
            FolderCard::new("dir", "Design", "24 files")
                .on_open(|s: &mut Ui, _| s.said.push("folder".into()))
                .build(cx),
        )
        .child(StatusGlyph::new("run", RunState::Running, "Running").build(cx))
        .child(
            AvatarUpload::new(
                "face",
                AvatarUploadLabels {
                    name: "Picture".into(),
                    choose: "Choose".into(),
                    replace: "Replace".into(),
                    remove: "Remove".into(),
                    retry: "Retry".into(),
                    uploading: "Uploading".into(),
                },
            )
            .progress(Some(f32::NAN))
            .size(f32::INFINITY)
            .on_choose(|s: &mut Ui, _| s.said.push("choose".into()))
            .build(cx),
        )
        .child(FileIcon::new("").size(f32::NAN).build(cx))
        .child(GeneratedAvatar::new("").style(AvatarStyle::Faces).build(cx))
        .child(
            FileCard::new("card", "", file_labels())
                .state(FileState::Uploading(f32::NAN))
                .build(cx),
        )
        .child(
            LevelBadge::new("lvl", "Level", u32::MAX)
                .progress(f32::NAN)
                .build(cx),
        )
        .child(
            CategoryBar::new(
                "store",
                "Storage",
                [
                    CategorySlice::new("a", f64::MAX).detail(""),
                    CategorySlice::new("b", f64::NAN).detail(""),
                ],
            )
            .total(0.0)
            .headline("Full")
            .free("Free", "0")
            .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut queue = vec![
        QueuedFile::new("a", "a.jpg", 100),
        QueuedFile::new("b", "b.zip", 300),
    ];
    queue[0].state = UploadState::Done;
    queue[1].state = UploadState::Failed("Offline".into());
    let mut rt = Runtime::new(
        Ui {
            crop: CropperModel::new(400, 300),
            changes: Vec::new(),
            bell: BellModel::new(3),
            said: Vec::new(),
            shot: Picture::from_rgba(400, 300, vec![0; 400 * 300 * 4]),
            queue,
        },
        view,
        (700.0, 1600.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

fn press(rt: &mut Runtime<Ui>, k: &str) {
    let r = rect(rt, k);
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.frame();
}

#[test]
fn an_enlarged_picture_is_moved_under_the_frame_and_never_leaves_it() {
    let mut m = CropperModel::new(640, 440);
    // Fitted, there is nothing to move.
    let start = m.crop();
    m.apply(CropEvent::Grab(CropHandle::Picture));
    m.apply(CropEvent::Drag(80.0, 40.0));
    m.apply(CropEvent::Drop);
    assert_eq!(m.crop(), start);
    m.apply(CropEvent::Zoom(3.0));
    let before = m.crop();
    m.apply(CropEvent::Grab(CropHandle::Picture));
    m.apply(CropEvent::Drag(30.0, 0.0));
    m.apply(CropEvent::Drop);
    let after = m.crop();
    // The picture goes right, so the frame is on what was to its left, at the same size.
    assert!(after.x < before.x, "{before:?} {after:?}");
    assert_eq!((after.width, after.height), (before.width, before.height));
    for by in [(9999.0, 9999.0), (-9999.0, -9999.0)] {
        m.apply(CropEvent::Grab(CropHandle::Picture));
        m.apply(CropEvent::Drag(by.0, by.1));
        m.apply(CropEvent::Drop);
        let c = m.crop();
        assert!(c.x + c.width <= 640 && c.y + c.height <= 440, "{c:?}");
    }
}

#[test]
fn a_frame_as_small_as_it_goes_is_sized_at_the_edge_of_the_picture() {
    // Rounding put the least right edge a hair past the picture's own here.
    let mut m = CropperModel::new(640, 440);
    for e in [
        CropEvent::Grab(CropHandle::West),
        CropEvent::Drag(295.0, 71.0),
        CropEvent::Drop,
        CropEvent::Grab(CropHandle::Move),
        CropEvent::Drag(74.0, 58.0),
        CropEvent::Drop,
        CropEvent::Zoom(2.0),
        CropEvent::Grab(CropHandle::East),
        CropEvent::Drag(121.0, -109.0),
        CropEvent::Drop,
    ] {
        m.apply(e);
    }
    // And from many other places, in the order a cheap generator gives.
    let mut seed = 7u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % n
    };
    let handles = [
        CropHandle::Move,
        CropHandle::Picture,
        CropHandle::North,
        CropHandle::South,
        CropHandle::East,
        CropHandle::West,
        CropHandle::NorthEast,
        CropHandle::SouthWest,
    ];
    for _ in 0..40_000 {
        let by = (next(800) as f32 - 400.0, next(800) as f32 - 400.0);
        match next(12) {
            0 => m.apply(CropEvent::Zoom(1.0 + next(70) as f32 / 10.0)),
            1 => m.apply(CropEvent::Turn),
            2 => m.apply(CropEvent::Aspect(
                [None, Some(1.0), Some(1.7)][next(3) as usize],
            )),
            _ => {
                m.apply(CropEvent::Grab(handles[next(8) as usize]));
                m.apply(CropEvent::Drag(by.0, by.1));
                m.apply(CropEvent::Drop);
            }
        }
        let c = m.crop();
        let (w, h) = if c.turns.is_multiple_of(2) {
            (640, 440)
        } else {
            (440, 640)
        };
        assert!(c.width > 0 && c.height > 0, "{c:?}");
        assert!(c.x + c.width <= w && c.y + c.height <= h, "{c:?}");
    }
}

#[test]
fn the_frame_is_moved_sized_and_dragged_by_keys_and_pointer() {
    let mut rt = runtime();
    let start = rt.state().crop.crop();
    rt.focus("crop:frame");
    key(&mut rt, "ArrowRight");
    rt.frame();
    let moved = rt.state().crop.crop();
    assert!(moved.x > start.x && moved.width == start.width);
    rt.key_down(&KeyEvent::new("ArrowLeft").shift());
    rt.frame();
    assert!(rt.state().crop.crop().width < start.width);
    key(&mut rt, "r");
    rt.frame();
    assert_eq!(rt.state().crop.crop().turns, 1);
    key(&mut rt, "Home");
    rt.frame();
    assert_eq!(rt.state().crop.crop(), start);
    assert_eq!(rt.state().changes.last(), Some(&start));

    // A drag reports once, when it ends.
    let n = rt.state().changes.len();
    let r = rect(&mut rt, "crop:se");
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.pointer_down(x, y);
    rt.frame();
    rt.pointer_move(x - 60.0, y - 40.0);
    rt.frame();
    assert_eq!(rt.state().changes.len(), n);
    rt.pointer_up(x - 60.0, y - 40.0);
    rt.frame();
    assert_eq!(rt.state().changes.len(), n + 1);
    let c = rt.state().crop.crop();
    assert!(c.width < start.width && c.height < start.height);
    assert_eq!((c.x, c.y), (start.x, start.y));
}

#[test]
fn files_are_retried_removed_and_opened_and_tools_read_them() {
    let mut rt = runtime();
    press(&mut rt, "queue:file:b:retry");
    press(&mut rt, "queue:file:b:remove");
    press(&mut rt, "att:item:x:open");
    press(&mut rt, "att:item:x:remove");
    press(&mut rt, "dir");
    press(&mut rt, "face:place");
    assert_eq!(
        rt.state().said,
        [
            "retry b", "remove b", "open x", "drop x", "folder", "choose"
        ]
    );
    assert_eq!(node(&mut rt, "queue:total")["value"], "25%");
    assert_eq!(
        node(&mut rt, "queue:file:b:retry")["name"],
        "Try again: b.zip"
    );
    assert_eq!(
        node(&mut rt, "att:item:x:remove")["name"],
        "Remove: plan.pdf"
    );
    assert_eq!(node(&mut rt, "run")["name"], "Running");
}

#[test]
fn the_bell_counts_rings_only_for_more_and_clears_on_press() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "bell")["value"], "3");
    assert_eq!(rt.state().bell.rings(), 0);
    press(&mut rt, "bell");
    assert_eq!(rt.state().bell.count(), 0);
    assert_eq!(rt.state().bell.rings(), 0);
    let mut b = BellModel::new(0);
    b.set(1);
    b.set(1);
    b.set(500);
    assert_eq!(b.rings(), 2);
}

#[test]
fn shares_of_queues_stay_in_bounds() {
    assert_eq!(queue_progress(&[]), 1.0);
    let mut huge = QueuedFile::new("h", "h", u64::MAX);
    huge.sent = u64::MAX;
    assert_eq!(queue_progress(&[huge.clone(), huge]), 1.0);
    let mut empty = QueuedFile::new("e", "e", 0);
    empty.state = UploadState::Done;
    assert_eq!(queue_progress(&[empty, QueuedFile::new("f", "f", 0)]), 0.5);
}
