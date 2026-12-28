//! The wheel and a pinch on what pans and zooms: every one of them goes the way a page goes, and
//! zooms about the pointer.

use crate::common;

use common::rect;
use weft::{
    Cx, El, GestureEvent, GesturePhase, Mods, Picture, Point, Runtime, Size, WheelDelta, col, text,
};
use weft_kit::{
    Board, BoardModel, CropperLabels, CropperModel, GeoPoint, ImageCropper, MapView, TileMap,
    ZoomPan, ZoomPanModel,
};

struct Ui {
    map: MapView,
    pan: ZoomPanModel,
    board: BoardModel,
    crop: CropperModel,
    shot: Picture,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    // Away from the window's corner, so that a place from there is not one from the element's.
    col()
        .pad(30.0)
        .gap(20.0)
        .child(
            TileMap::new("map", "Offices", &s.map, |s: &mut Ui| &mut s.map)
                .size(400.0, 200.0)
                .build(cx),
        )
        .child(
            ZoomPan::new(
                "pan",
                "Diagram",
                &s.pan,
                |s: &mut Ui| &mut s.pan,
                text("Stage"),
            )
            .build(cx),
        )
        .child(
            Board::new("board", "Sketch", &s.board, |s: &mut Ui| &mut s.board)
                .size(400.0, 200.0)
                .build(cx),
        )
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
            .build(cx),
        )
}

fn app() -> Runtime<Ui> {
    Runtime::new(
        Ui {
            map: MapView::new(GeoPoint::new(10.0, 20.0), 3.0).range(0.0, 18.0),
            pan: ZoomPanModel::new(),
            board: BoardModel::new(Vec::new()),
            crop: CropperModel::new(400, 300),
            shot: Picture::from_rgba(400, 300, vec![0; 400 * 300 * 4]),
        },
        view,
        (700.0, 1600.0),
        1.0,
        false,
    )
}

/// How close `key` is zoomed.
fn zoom(s: &Ui, key: &str) -> f32 {
    match key {
        "map" => s.map.zoom.exp2(),
        "pan" => s.pan.zoom,
        "board" => s.board.view.zoom,
        _ => s.crop.zoom(),
    }
}

/// Where in what `key` shows the point `at` of its box is, in the content's own measure.
fn under(s: &Ui, key: &str, at: Point, size: Size) -> (f32, f32) {
    let of = |v: &ZoomPanModel| {
        (
            (at.x - size.w * 0.5 - v.pan_x) / v.zoom,
            (at.y - size.h * 0.5 - v.pan_y) / v.zoom,
        )
    };
    match key {
        "map" => {
            let p = s.map.unproject(at, size);
            (p.lon, p.lat)
        }
        "pan" => of(&s.pan),
        _ => of(&s.board.view),
    }
}

/// A point of the box of `key` away from its middle, from the box's corner, and the box.
fn place(rt: &mut Runtime<Ui>, key: &str) -> (Point, Point, Size) {
    let r = rect(rt, key);
    let at = Point::new(r.w * 0.25, r.h * 0.3);
    (at, Point::new(r.x + at.x, r.y + at.y), Size::new(r.w, r.h))
}

#[track_caller]
fn same(a: (f32, f32), b: (f32, f32), what: &str) {
    assert!(
        (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05,
        "{what}: {a:?} and {b:?}"
    );
}

#[test]
fn a_wheel_moves_the_content_as_far_and_the_way_a_page_goes() {
    for key in ["map", "pan", "board"] {
        let mut rt = app();
        let (at, on, size) = place(&mut rt, key);
        let before = under(rt.state(), key, at, size);
        // Down and to the right through the content, which goes up and to the left.
        rt.wheel(on.x, on.y, -30.0, -40.0);
        let moved = Point::new(at.x - 30.0, at.y - 40.0);
        same(before, under(rt.state(), key, moved, size), key);
    }
}

#[test]
fn a_wheel_turned_away_comes_closer_and_back_goes_away_again() {
    for key in ["map", "pan", "board", "crop:stage"] {
        for mods in [
            Mods {
                cmd: true,
                ..Mods::default()
            },
            Mods {
                ctrl: true,
                ..Mods::default()
            },
        ] {
            let mut rt = app();
            let (at, on, size) = place(&mut rt, key);
            let start = zoom(rt.state(), key);
            let before = under(rt.state(), key, at, size);
            rt.wheel_with(on, WheelDelta::Pixels(0.0, 100.0), mods);
            rt.advance(2.0);
            let closer = zoom(rt.state(), key);
            assert!(closer > start * 1.1, "{key}: {start} to {closer}");
            if key != "crop:stage" {
                same(before, under(rt.state(), key, at, size), key);
            }
            rt.wheel_with(on, WheelDelta::Pixels(0.0, -100.0), mods);
            rt.advance(2.0);
            assert!(zoom(rt.state(), key) < closer, "{key}");
        }
    }
}

#[test]
fn a_pinch_zooms_by_its_factor_about_the_fingers() {
    for key in ["map", "pan", "board", "crop:stage"] {
        let mut rt = app();
        let (at, on, size) = place(&mut rt, key);
        let start = zoom(rt.state(), key);
        let before = under(rt.state(), key, at, size);
        for (phase, scale) in [
            (GesturePhase::Begin, 1.0),
            (GesturePhase::Update, 1.5),
            (GesturePhase::End, 1.0),
        ] {
            assert!(rt.gesture(&GestureEvent::pinch(phase, on, scale)), "{key}");
        }
        let now = zoom(rt.state(), key);
        assert!((now / start - 1.5).abs() < 1e-3, "{key}: {start} to {now}");
        if key != "crop:stage" {
            same(before, under(rt.state(), key, at, size), key);
        }
    }
}
