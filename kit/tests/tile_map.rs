//! `TileMap`: what a person does to a slippy map and what the app hears.

#![forbid(unsafe_code)]

mod common;

use common::rect;
use weft::{Cx, El, Mods, Point, Runtime, WheelDelta, col, text};
use weft_kit::{BundledTiles, GeoPin, GeoPoint, MapView, TileId, TileMap};

struct Ui {
    view: MapView,
    tiles: BundledTiles,
    needed: Vec<TileId>,
    selected: Option<String>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let tiles = s.tiles.clone();
    col().key("root").child(
        TileMap::new("map", "Offices", &s.view, |s: &mut Ui| &mut s.view)
            .size(560.0, 320.0)
            .max_tile_zoom(2)
            .tiles(move |id| tiles.get(id))
            .on_need(|s, _, ids| s.needed.extend(ids))
            .pins([
                GeoPin::new("paris", "Paris", 48.85, 2.35).metric("12 people"),
                GeoPin::new("lyon", "Lyon", 45.76, 4.84),
                GeoPin::new("sydney", "Sydney", -33.87, 151.21),
            ])
            .cluster(48.0)
            .selected(s.selected.as_deref())
            .on_select(|s, _, id| s.selected = id)
            .popup(|pin| text(format!("About {}", pin.label)))
            .close_label("Close")
            .attribution(text("© OpenStreetMap contributors"))
            .zoom_controls("Zoom in", "Zoom out")
            .build(cx),
    )
}

fn app(zoom: f32) -> Runtime<Ui> {
    // Only the world tile is bundled: every deeper one is asked for.
    static WORLD: &[u8] = include_bytes!("../gallery/assets/osm/0-0-0.png");
    Runtime::new(
        Ui {
            view: MapView::new(GeoPoint::new(10.5, 77.0), zoom).range(0.0, 18.0),
            tiles: BundledTiles::new([("0-0-0.png", WORLD)]),
            needed: Vec::new(),
            selected: None,
        },
        view,
        (640.0, 480.0),
        1.0,
        false,
    )
}

#[test]
fn the_map_asks_once_for_the_tiles_it_has_not_got() {
    let mut rt = app(1.0);
    rt.advance(0.05);
    let mut asked = rt.state().needed.clone();
    asked.sort();
    assert_eq!(
        asked,
        [
            TileId::new(1, 0, 0),
            TileId::new(1, 0, 1),
            TileId::new(1, 1, 0),
            TileId::new(1, 1, 1)
        ]
    );
    rt.advance(0.2);
    assert_eq!(rt.state().needed.len(), 4, "not asked again");
    rt.update(|s, _| s.view.forget(TileId::new(1, 0, 0)));
    rt.advance(0.05);
    assert_eq!(rt.state().needed.len(), 5, "asked again once forgotten");
}

#[test]
fn near_pins_are_a_bubble_that_zooms_onto_them() {
    let mut rt = app(2.0);
    assert!(
        rt.rect_of("map:pin:paris").is_none(),
        "Paris is in the bubble"
    );
    assert!(rt.rect_of("map:pin:sydney").is_some());
    assert!(rt.press_key("map:cluster:paris"));
    // It glides there.
    rt.advance(1.0);
    let v = &rt.state().view;
    assert!(v.zoom >= 3.0, "zoomed in to {}", v.zoom);
    assert!(rt.rect_of("map:pin:paris").is_some() && rt.rect_of("map:pin:lyon").is_some());
}

#[test]
fn a_pin_opens_its_popup_and_dismissing_it_clears_the_choice() {
    let mut rt = app(2.0);
    assert!(rt.press_key("map:pin:sydney"));
    assert_eq!(rt.state().selected.as_deref(), Some("sydney"));
    assert!(rt.rect_of("map:popup").is_some());
    assert!(rt.press_key("map:popup:close"));
    assert_eq!(rt.state().selected, None);
}

#[test]
fn dragging_pans_and_cmd_wheel_zooms_about_the_pointer() {
    let mut rt = app(2.0);
    let m = rect(&mut rt, "map");
    let before = rt.state().view.center;
    rt.pointer_down(m.x + 200.0, m.y + 150.0);
    rt.pointer_move(m.x + 260.0, m.y + 150.0);
    rt.pointer_up(m.x + 260.0, m.y + 150.0);
    let after = rt.state().view.center;
    assert!(after.lon < before.lon, "dragging right shows what is west");
    assert!((after.lat - before.lat).abs() < 1e-3);

    let size = weft::Size::new(m.w, m.h);
    let at = Point::new(300.0, 80.0);
    let under = rt.state().view.unproject(at, size);
    let cmd = Mods {
        cmd: true,
        ..Mods::default()
    };
    rt.wheel_with(
        Point::new(m.x + at.x, m.y + at.y),
        WheelDelta::Pixels(0.0, -100.0),
        cmd,
    );
    let v = &rt.state().view;
    assert!(v.zoom > 2.0);
    let back = v.project(under, size);
    assert!(
        (back.x - at.x).abs() < 0.5 && (back.y - at.y).abs() < 0.5,
        "{back:?}"
    );
}

#[test]
fn the_zoom_buttons_step_a_level() {
    let mut rt = app(2.0);
    assert!(rt.press_key("map:zoom-in"));
    rt.advance(1.0);
    assert_eq!(rt.state().view.zoom, 3.0);
    assert!(rt.press_key("map:zoom-out"));
    assert!(rt.press_key("map:zoom-out"));
    rt.advance(1.0);
    assert_eq!(rt.state().view.zoom, 1.0);
}

#[test]
fn a_zoom_glides_over_a_few_frames_and_lands_on_its_level_then_the_clock_stops() {
    let mut rt = app(2.0);
    assert!(rt.press_key("map:zoom-in"));
    rt.advance(1.0 / 30.0);
    let z = rt.state().view.zoom;
    assert!(z > 2.0 && z < 3.0, "on its way: {z}");
    rt.advance(1.0);
    assert_eq!(rt.state().view.zoom, 3.0);
    assert!(!rt.state().view.moving());
    assert!(
        rt.rect_of("map:tick").is_none(),
        "no clock once it is still"
    );
}

#[test]
fn with_reduced_motion_the_zoom_jumps() {
    let mut rt = app(2.0);
    rt.set_reduced_motion(true);
    assert!(rt.press_key("map:zoom-in"));
    assert_eq!(rt.state().view.zoom, 3.0);
}

#[test]
fn a_press_outside_the_popup_closes_it_and_the_focus_goes_into_it() {
    let mut rt = app(2.0);
    assert!(rt.press_key("map:pin:sydney"));
    rt.advance(0.5);
    assert!(rt.rect_of("map:popup").is_some());
    assert!(
        rt.focused()
            .is_some_and(|k| k.as_str().starts_with("map:popup")),
        "{:?}",
        rt.focused()
    );
    // A press on the map, away from the popup.
    let m = rect(&mut rt, "map");
    rt.pointer_down(m.x + 20.0, m.y + m.h - 20.0);
    rt.pointer_up(m.x + 20.0, m.y + m.h - 20.0);
    assert_eq!(rt.state().selected, None);
}
