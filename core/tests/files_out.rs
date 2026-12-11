//! What is dragged over the window and dropped on it, typed and refusable, what the person drags
//! out of it, and what the file manager is asked to show.

use std::path::PathBuf;

use serde_json::Value;
use weft_core::{
    Cx, Dragged, DropAction, DropEvent, DropKind, DropPayload, DropPhase, El, FileAction, Picture,
    RgbaImage, Runtime, col, el,
};
use weft_gfx::encode_png;
use weft_platform::DragItem;
use weft_platform::Scene;

#[derive(Default)]
struct App {
    log: Vec<String>,
    picture: Option<Picture>,
}

fn describe(ev: &DropEvent) -> String {
    let what = match &ev.payload {
        DropPayload::Files(p) => format!("files {}", p.len()),
        DropPayload::Text(t) => format!("text {t}"),
        DropPayload::Url(u) => format!("url {u}"),
        DropPayload::Picture(_) => "picture".to_string(),
    };
    format!("{:?} {what} as {:?}", ev.phase, ev.action)
}

fn view(s: &App, _: &Cx) -> El<App> {
    let picture = s.picture.clone().unwrap();
    col()
        .pad(10.0)
        .gap(8.0)
        .child(
            // Takes pictures as links, text as moves, and png files as copies; refuses the rest.
            el().key("zone")
                .size(200.0, 60.0)
                .on_drop_with(|s: &mut App, act, ev| {
                    if let (DropPhase::Drop, DropPayload::Picture(picture)) =
                        (ev.phase, &ev.payload)
                    {
                        act.copy_picture(picture);
                    }
                    s.log.push(describe(ev));
                })
                .accepts_drop(|p| match p {
                    DropPayload::Picture(_) => Some(DropAction::Link),
                    DropPayload::Text(_) => Some(DropAction::Move),
                    DropPayload::Files(f)
                        if f.iter().all(|f| f.extension().is_some_and(|e| e == "png")) =>
                    {
                        Some(DropAction::Copy)
                    }
                    _ => None,
                }),
        )
        .child(
            el().key("any")
                .size(200.0, 60.0)
                .on_drop(|s: &mut App, ev| s.log.push(format!("any: {}", describe(ev)))),
        )
        .child(
            el().key("file")
                .size(60.0, 30.0)
                .draggable_file("/tmp/report.pdf"),
        )
        .child(el().key("pic").size(60.0, 30.0).draggable_image(&picture))
        .child(el().key("plain").size(60.0, 30.0))
}

fn png() -> Vec<u8> {
    encode_png(&RgbaImage {
        width: 3,
        height: 2,
        data: vec![200; 3 * 2 * 4],
        space: Default::default(),
    })
}

fn app() -> Runtime<App> {
    let s = App {
        log: Vec::new(),
        picture: Some(Picture::from_bytes(png())),
    };
    Runtime::new(s, view, (300.0, 400.0), 1.0, false)
}

fn find<'a>(n: &'a Value, key: &str) -> Option<&'a Value> {
    if n["key"] == key {
        return Some(n);
    }
    n["children"].as_array()?.iter().find_map(|c| find(c, key))
}

fn centre(rt: &mut Runtime<App>, key: &str) -> (f32, f32) {
    let r = rt.rect_of(key).unwrap();
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn log(rt: &mut Runtime<App>) -> Vec<String> {
    rt.update(|s, _| s.log.split_off(0))
}

#[test]
fn a_drag_says_what_it_carries_and_the_action_the_element_gives_it() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "zone");
    assert!(rt.drop_payload(Dragged::Text("hello".into()), x, y));
    assert!(!rt.drop_payload(Dragged::Url("https://example.com".into()), x, y));
    let bytes = png();
    assert!(rt.drop_payload(Dragged::Image(bytes.clone()), x, y));
    assert_eq!(rt.clipboard_item().image.unwrap().data, bytes);
    assert!(rt.drop_files(vec![PathBuf::from("/tmp/a.png")], x, y));
    assert_eq!(
        log(&mut rt),
        [
            "Enter text hello as Move",
            "Drop text hello as Move",
            "Leave text hello as Move",
            "Enter picture as Link",
            "Drop picture as Link",
            "Leave picture as Link",
            "Enter files 1 as Copy",
            "Drop files 1 as Copy",
            "Leave files 1 as Copy",
        ]
    );
    assert_eq!(DropPayload::Text(String::new()).kind(), DropKind::Text);
}

#[test]
fn an_image_offer_keeps_its_file_path_for_a_handler_that_does_not_ask_for_pictures() {
    let mut rt = app();
    let picture = Dragged::Image(Vec::new());
    let files = Dragged::Files(vec![PathBuf::from("a.png")]);
    let (x, y) = centre(&mut rt, "any");
    assert!(!Scene::prefers_drop(
        &mut rt,
        &picture,
        &files,
        weft_core::Point::new(x, y)
    ));
    let (x, y) = centre(&mut rt, "zone");
    assert!(Scene::prefers_drop(
        &mut rt,
        &picture,
        &files,
        weft_core::Point::new(x, y)
    ));
    assert!(log(&mut rt).is_empty());
}

#[test]
fn a_drop_completes_the_hover_with_the_text_the_host_could_not_read_until_release() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "zone");
    rt.drop_payload_over(&Dragged::Text(String::new()), x, y);
    assert_eq!(rt.drop_action(), Some(DropAction::Move));
    assert!(rt.drop_payload(Dragged::Text("hello".into()), x, y));
    assert_eq!(
        log(&mut rt),
        [
            "Enter text  as Move",
            "Drop text hello as Move",
            "Leave text hello as Move",
        ]
    );
    assert_eq!(rt.drop_action(), None);
}

#[test]
fn a_target_that_rejects_the_final_content_still_hears_the_hover_leave() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "zone");
    rt.drop_over(&[PathBuf::from("preview.png")], x, y);
    assert_eq!(rt.drop_action(), Some(DropAction::Copy));
    assert!(!rt.drop_files(vec![PathBuf::from("actual.txt")], x, y));
    assert_eq!(
        log(&mut rt),
        ["Enter files 1 as Copy", "Leave files 1 as Copy"]
    );
    assert_eq!(rt.drop_action(), None);
}

#[test]
fn an_element_that_refuses_a_drag_shows_it_and_is_not_told() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "zone");
    rt.drop_payload_over(&Dragged::Url("https://example.com".into()), x, y);
    let tree = rt.tree();
    let zone = find(&tree, "zone").unwrap();
    assert_eq!(zone["drop_rejected"], true);
    assert_eq!(zone["drop_over"], Value::Null);
    assert_eq!(rt.drop_action(), None, "a drop here would be refused");
    // A drag that comes on a different payload is taken again.
    rt.drop_payload_over(&Dragged::Text("hi".into()), x, y);
    let tree = rt.tree();
    let zone = find(&tree, "zone").unwrap();
    assert_eq!(zone["drop_rejected"], Value::Null);
    assert_eq!(zone["drop_over"], true);
    assert_eq!(rt.drop_action(), Some(DropAction::Move));
    rt.drop_leave();
    assert_eq!(
        log(&mut rt),
        ["Enter text hi as Move", "Leave text hi as Move"]
    );
    // Files that are not all png are refused, a drop on it is not taken, and nothing is told.
    assert!(!rt.drop_files(
        vec![PathBuf::from("/tmp/a.png"), PathBuf::from("/tmp/b.txt")],
        x,
        y
    ));
    assert!(log(&mut rt).is_empty());
    // The refusal is gone with the drag.
    let tree = rt.tree();
    assert_eq!(find(&tree, "zone").unwrap()["drop_rejected"], Value::Null);
}

#[test]
fn an_element_that_says_nothing_takes_everything_as_a_copy() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "any");
    assert!(rt.drop_payload(Dragged::Url("https://example.com".into()), x, y));
    assert_eq!(
        log(&mut rt),
        [
            "any: Enter url https://example.com as Copy",
            "any: Drop url https://example.com as Copy",
            "any: Leave url https://example.com as Copy",
        ]
    );
}

#[test]
fn pressing_on_a_draggable_file_and_moving_takes_the_file_out_of_the_window() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "file");
    // A press that stays still takes nothing out.
    rt.pointer_down(x, y);
    rt.pointer_move(x + 2.0, y);
    assert!(rt.take_drag_out().is_none());
    rt.pointer_move(x + 20.0, y + 5.0);
    let out = rt.take_drag_out().expect("the drag began");
    assert_eq!(
        out.items,
        [DragItem::File(PathBuf::from("/tmp/report.pdf"))]
    );
    // It begins once, and the press is over: moving on begins nothing.
    rt.pointer_move(x + 40.0, y + 5.0);
    assert!(rt.take_drag_out().is_none());
}

#[test]
fn a_picture_goes_out_as_a_png_with_a_name_and_an_element_with_nothing_to_carry_takes_nothing() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "pic");
    rt.pointer_down(x, y);
    rt.pointer_move(x + 30.0, y);
    let out = rt.take_drag_out().expect("the drag began");
    match &out.items[..] {
        [DragItem::Image { png: bytes, name }] => {
            assert_eq!(bytes, &png(), "a PNG goes out as it is");
            assert_eq!(name, "picture.png");
        }
        other => panic!("{other:?}"),
    }
    let (x, y) = centre(&mut rt, "plain");
    rt.pointer_down(x, y);
    rt.pointer_move(x + 30.0, y);
    assert!(rt.take_drag_out().is_none());
    // A page asks what is at a place without a press.
    let (x, y) = centre(&mut rt, "file");
    assert!(rt.can_drag_out(weft_core::Point::new(x, y)));
    assert!(!rt.can_drag_out(weft_core::Point::new(x, 390.0)));
    assert!(rt.drag_out_at(weft_core::Point::new(x, y)).is_some());
}

#[test]
fn the_file_manager_is_asked_to_show_a_file_and_open_a_folder() {
    let mut rt = app();
    rt.update(|_, a| {
        a.reveal_in_file_manager("/tmp/report.pdf");
        a.open_folder("/tmp");
        a.preview_file("/tmp/report.pdf");
    });
    assert_eq!(
        rt.file_actions(),
        [
            (FileAction::Reveal, PathBuf::from("/tmp/report.pdf")),
            (FileAction::OpenFolder, PathBuf::from("/tmp")),
            (FileAction::Preview, PathBuf::from("/tmp/report.pdf")),
        ]
    );
}

#[test]
fn drop_payload_over_with_new_payload_sends_leave_to_previous_target() {
    let mut rt = app();
    let (zx, zy) = centre(&mut rt, "zone");
    let (ax, ay) = centre(&mut rt, "any");

    rt.drop_payload_over(&Dragged::Text("first".into()), zx, zy);
    rt.drop_payload_over(&Dragged::Text("second".into()), ax, ay);
    rt.drop_leave();
    assert_eq!(
        log(&mut rt),
        [
            "Enter text first as Move",
            "Leave text first as Move",
            "any: Enter text second as Copy",
            "any: Leave text second as Copy",
        ]
    );

    // Switching to a refused payload on the same target still sends Leave for the prior drag.
    rt.drop_payload_over(&Dragged::Text("keep".into()), zx, zy);
    rt.drop_payload_over(&Dragged::Url("https://example.com".into()), zx, zy);
    rt.drop_leave();
    assert_eq!(
        log(&mut rt),
        ["Enter text keep as Move", "Leave text keep as Move"]
    );
}

#[test]
fn drop_over_then_drop_on_different_target_fires_leave_on_prior_target() {
    let mut rt = app();
    let (zx, zy) = centre(&mut rt, "zone");
    let (ax, ay) = centre(&mut rt, "any");
    let a = PathBuf::from("/tmp/a.png");

    rt.drop_over(std::slice::from_ref(&a), zx, zy);
    assert!(rt.drop_files(vec![a], ax, ay));
    assert_eq!(
        log(&mut rt),
        [
            "Enter files 1 as Copy",
            "Leave files 1 as Copy",
            "any: Enter files 1 as Copy",
            "any: Drop files 1 as Copy",
            "any: Leave files 1 as Copy",
        ]
    );
}

#[test]
fn drop_over_then_drop_on_same_target_fires_enter_only_once() {
    let mut rt = app();
    let (zx, zy) = centre(&mut rt, "zone");
    let a = PathBuf::from("/tmp/a.png");

    rt.drop_over(std::slice::from_ref(&a), zx, zy);
    assert!(rt.drop_files(vec![a], zx, zy));
    assert_eq!(
        log(&mut rt),
        [
            "Enter files 1 as Copy",
            "Drop files 1 as Copy",
            "Leave files 1 as Copy",
        ]
    );

    // Web-style preview over (empty text) followed by drop with actual content fires Enter once.
    rt.drop_payload_over(&Dragged::Text(String::new()), zx, zy);
    assert!(rt.drop_payload(Dragged::Text("real".into()), zx, zy));
    assert_eq!(
        log(&mut rt),
        [
            "Enter text  as Move",
            "Drop text real as Move",
            "Leave text real as Move",
        ]
    );
}
