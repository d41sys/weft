//! `MediaUpload`: dropping files, removing and reordering thumbnails, and per-file status.

#![forbid(unsafe_code)]

mod common;

use std::path::PathBuf;

use common::{alt, key, node, rect};
use weft::{Cx, El, Picture, Runtime, col};
use weft_kit::{MediaItem, MediaUpload, MediaUploadModel};

struct Ui {
    media: MediaUploadModel,
    dropped: Vec<PathBuf>,
    removed: Vec<String>,
    moves: usize,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().key("root").w(560.0).child(
        MediaUpload::new("up", "Add photos", &s.media, |s: &mut Ui| &mut s.media)
            .hint("PNG or JPEG")
            .browse_label("Browse")
            .columns(3)
            .cell_width(100.0)
            .on_files(|s, _, paths| s.dropped.extend(paths))
            .on_remove(
                |name| format!("Remove {name}"),
                |s, _, it| s.removed.push(it.id),
            )
            .on_move(|s, _| s.moves += 1)
            .build(cx),
    )
}

fn app(n: usize) -> Runtime<Ui> {
    let pic = Picture::from_bytes(Vec::<u8>::new());
    let items = (0..n)
        .map(|i| MediaItem::new(format!("m{i}"), format!("photo-{i}.jpg"), pic.clone()))
        .collect();
    Runtime::new(
        Ui {
            media: MediaUploadModel::new(items),
            dropped: Vec::new(),
            removed: Vec::new(),
            moves: 0,
        },
        view,
        (600.0, 600.0),
        1.0,
        false,
    )
}

fn order(rt: &Runtime<Ui>) -> Vec<String> {
    rt.state()
        .media
        .items
        .iter()
        .map(|i| i.id.clone())
        .collect()
}

#[test]
fn files_dropped_on_the_zone_reach_the_app() {
    let mut rt = app(0);
    let z = rect(&mut rt, "up:drop:zone");
    assert!(rt.drop_files(
        vec!["/tmp/a.png".into(), "/tmp/b.jpg".into()],
        z.x + 20.0,
        z.y + 20.0
    ));
    assert_eq!(
        rt.state().dropped,
        [PathBuf::from("/tmp/a.png"), PathBuf::from("/tmp/b.jpg")]
    );
    assert!(!rt.state().media.hovering);
}

#[test]
fn a_thumbnail_is_removed_by_its_button_or_by_delete() {
    let mut rt = app(3);
    assert!(rt.press_key("up:remove:m1"));
    assert_eq!(order(&rt), ["m0", "m2"]);
    assert!(rt.focus("up:item:m2"));
    key(&mut rt, "Delete");
    assert_eq!(order(&rt), ["m0"]);
    assert_eq!(rt.state().removed, ["m1", "m2"]);
}

#[test]
fn thumbnails_move_by_drag_and_by_alt_and_the_arrows() {
    let mut rt = app(5);
    let a = rect(&mut rt, "up:item:m0");
    let b = rect(&mut rt, "up:item:m2");
    rt.pointer_down(a.x + 50.0, a.y + 30.0);
    rt.pointer_move(a.x + 80.0, a.y + 30.0);
    rt.pointer_move(b.x + 50.0, b.y + 30.0);
    rt.pointer_up(b.x + 50.0, b.y + 30.0);
    assert_eq!(order(&rt), ["m1", "m2", "m0", "m3", "m4"]);

    assert!(rt.focus("up:item:m3"));
    assert!(alt(&mut rt, "ArrowUp"));
    assert_eq!(order(&rt), ["m3", "m1", "m2", "m0", "m4"]);
    assert_eq!(rt.state().moves, 2);
}

#[test]
fn each_thumbnail_shows_its_own_progress_or_error() {
    let mut rt = app(2);
    rt.update(|s, _| {
        s.media.set_progress("m0", 0.4);
        s.media.fail("m1", "Too large");
    });
    let _ = rt.frame();
    assert!(rt.rect_of("up:progress:m0").is_some());
    assert!(rt.rect_of("up:progress:m1").is_none());
    assert_eq!(node(&mut rt, "up:item:m1")["value"], "Too large");
}
