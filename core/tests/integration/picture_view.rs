//! Pictures decoded at the size they are drawn at, and the picture view: zoomed and moved by
//! pinch, smart zoom, the pointer, the wheel and the keys, and copied.

use std::sync::Arc;
use std::time::Duration;

use weft_core::{
    Cx, El, GestureEvent, GestureKind, GesturePhase, KeyEvent, Mods, Picture, PictureState, Point,
    RgbaImage, Runtime, ZoomView, col, el, picture_view,
};
use weft_gfx::{Cmd, ImageData, encode_png};

const WAIT: Duration = Duration::from_secs(20);

struct App {
    picture: Picture,
    size: (f32, f32),
    zooms: Vec<ZoomView>,
    gestures: Vec<(GestureKind, GesturePhase)>,
}

fn view(s: &App, _: &Cx) -> El<App> {
    col()
        .child(
            picture_view::<App>(&s.picture)
                .key("view")
                .size(s.size.0, s.size.1)
                .label("A picture")
                .on_zoom(|s, z| s.zooms.push(*z))
                .on_gesture(|s, g| s.gestures.push((g.kind, g.phase))),
        )
        .child(el().key("other").size(10.0, 10.0))
}

/// Left half red, right half blue.
fn halves(w: u32, h: u32) -> Vec<u8> {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..h {
        for x in 0..w {
            data.extend_from_slice(if x < w / 2 {
                &[220, 30, 30, 255]
            } else {
                &[30, 30, 220, 255]
            });
        }
    }
    encode_png(&RgbaImage {
        width: w,
        height: h,
        data,
        space: Default::default(),
    })
}

fn app(bytes: Vec<u8>, size: (f32, f32), window: (f32, f32), scale: f32) -> Runtime<App> {
    let s = App {
        picture: Picture::from_bytes(bytes),
        size,
        zooms: Vec::new(),
        gestures: Vec::new(),
    };
    let mut rt = Runtime::new(s, view, window, scale, false);
    assert!(rt.wait_for_pictures(WAIT));
    rt
}

fn shown(rt: &mut Runtime<App>) -> Vec<(weft_core::Rect, Arc<ImageData>)> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Image { rect, image, .. } => Some((*rect, Arc::clone(image))),
            _ => None,
        })
        .collect()
}

fn zoom(rt: &mut Runtime<App>) -> ZoomView {
    rt.zoom_view("view").unwrap()
}

fn pinch(rt: &mut Runtime<App>, at: (f32, f32), scale: f32) {
    let at = Point::new(at.0, at.1);
    rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, at, 1.0));
    rt.gesture(&GestureEvent::pinch(GesturePhase::Update, at, scale));
    rt.gesture(&GestureEvent::pinch(GesturePhase::End, at, 1.0));
}

fn key(rt: &mut Runtime<App>, k: &str, cmd: bool) -> bool {
    let mut ev = KeyEvent::new(k);
    ev.mods = Mods {
        cmd,
        ..Mods::default()
    };
    rt.key_down(&ev)
}

// ---- Decoding at the size it is drawn ----

#[test]
fn a_photograph_drawn_small_is_kept_as_a_small_picture_and_decoded_again_when_drawn_larger() {
    let mut rt = app(halves(2000, 1500), (100.0, 75.0), (400.0, 300.0), 1.0);
    // Its own size is still known, for what is laid out by it.
    let pic = rt.state().picture.clone();
    assert_eq!(
        rt.picture_state(&pic),
        PictureState::Ready {
            width: 2000,
            height: 1500
        }
    );
    let small = rt.picture_cache_bytes();
    assert!(small < 150_000, "{small} bytes kept for a 100 px picture");
    let (rect, data) = shown(&mut rt).remove(0);
    assert_eq!((rect.w, rect.h), (100.0, 75.0));
    assert!(data.width >= 100 && data.width < 400, "{}", data.width);

    // A window on a sharper display draws it with more pixels, so it is decoded again.
    rt.resize((400.0, 300.0), 2.0);
    assert!(rt.wait_for_pictures(WAIT));
    let sharp = rt.picture_cache_bytes();
    assert!(sharp > small, "{sharp} {small}");
    let (_, data) = shown(&mut rt).remove(0);
    assert!(data.width >= 200, "{}", data.width);
    let pic = rt.state().picture.clone();
    assert_eq!(
        rt.picture_state(&pic),
        PictureState::Ready {
            width: 2000,
            height: 1500
        }
    );
}

#[test]
fn zooming_in_decodes_the_picture_again_with_the_pixels_the_zoom_shows() {
    let mut rt = app(halves(2000, 1500), (200.0, 150.0), (400.0, 300.0), 1.0);
    let before = shown(&mut rt).remove(0).1.width;
    pinch(&mut rt, (100.0, 75.0), 6.0);
    assert!(rt.wait_for_pictures(WAIT));
    let after = shown(&mut rt).remove(0).1.width;
    assert!(after >= 1200, "{before} -> {after}");
    // Zooming out again lets the pixels go.
    pinch(&mut rt, (100.0, 75.0), 1.0 / 6.0);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(
        rt.picture_cache_bytes() < 3_000_000,
        "{}",
        rt.picture_cache_bytes()
    );
}

// ---- Pinch, smart zoom, drag, wheel, keys ----

#[test]
fn a_pinch_zooms_about_the_fingers_and_the_picture_follows_what_is_under_them() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    assert_eq!(zoom(&mut rt), ZoomView::FIT);
    // The fingers are on the right quarter of the picture (x 150 of 0..200).
    pinch(&mut rt, (150.0, 75.0), 2.0);
    let z = zoom(&mut rt);
    assert_eq!(z.scale, 2.0);
    let (rect, _) = shown(&mut rt).remove(0);
    assert_eq!((rect.w, rect.h), (400.0, 300.0));
    // What was under the point is under it still: 150 is 3/4 of the old width.
    assert!(((150.0 - rect.x) / rect.w - 0.75).abs() < 1e-4, "{rect:?}");
    // The app was told, and heard the gesture itself.
    assert_eq!(rt.state().zooms.last().map(|z| z.scale), Some(2.0));
    assert_eq!(
        rt.state().gestures.first(),
        Some(&(GestureKind::Pinch, GesturePhase::Begin))
    );
    assert_eq!(
        rt.state().gestures.last(),
        Some(&(GestureKind::Pinch, GesturePhase::End))
    );
}

#[test]
fn the_picture_is_cut_off_at_the_element_and_cannot_be_pushed_off_it() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    pinch(&mut rt, (100.0, 75.0), 2.0);
    // Wheel far to the right: the picture goes as far as its edge reaches the element's.
    rt.wheel(100.0, 75.0, 5000.0, -5000.0);
    let z = zoom(&mut rt);
    assert_eq!((z.x, z.y), (100.0, -75.0));
    let (rect, _) = shown(&mut rt).remove(0);
    assert_eq!(
        (rect.x, rect.y, rect.w, rect.h),
        (0.0, -150.0, 400.0, 300.0)
    );
    // What hangs out of the element is clipped, so it is not drawn over what is around it.
    let clips = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::PushClip { .. }))
        .count();
    assert!(clips >= 1);
}

#[test]
fn pinching_below_the_fit_does_nothing_and_above_the_range_stops_at_it() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    pinch(&mut rt, (100.0, 75.0), 0.5);
    assert_eq!(zoom(&mut rt), ZoomView::FIT);
    assert!(rt.state().zooms.is_empty(), "no change, nothing told");
    pinch(&mut rt, (100.0, 75.0), 100.0);
    assert_eq!(zoom(&mut rt).scale, 8.0);
}

#[test]
fn a_smart_zoom_goes_in_on_what_is_under_the_pointer_and_out_again() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    let at = Point::new(180.0, 20.0);
    assert!(rt.gesture(&GestureEvent::smart_zoom(at)));
    let z = zoom(&mut rt);
    assert_eq!(z.scale, 2.5);
    assert!(
        z.x < 0.0 && z.y > 0.0,
        "{z:?}: the top right of the picture comes to the middle"
    );
    rt.gesture(&GestureEvent::smart_zoom(at));
    assert_eq!(zoom(&mut rt), ZoomView::FIT);
}

#[test]
fn dragging_moves_a_zoomed_picture_and_a_double_click_zooms() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    // At the fit a drag has nowhere to take it.
    rt.pointer_down(100.0, 75.0);
    rt.pointer_move(140.0, 75.0);
    rt.pointer_up(140.0, 75.0);
    assert_eq!(zoom(&mut rt), ZoomView::FIT);

    pinch(&mut rt, (100.0, 75.0), 2.0);
    let start = zoom(&mut rt);
    rt.pointer_down(100.0, 75.0);
    rt.pointer_move(130.0, 60.0);
    rt.pointer_up(130.0, 60.0);
    let z = zoom(&mut rt);
    assert_eq!((z.x - start.x, z.y - start.y), (30.0, -15.0));

    // A double click goes back to the fit from a zoom, and in from the fit.
    rt.pointer_down_with(100.0, 75.0, 2, Mods::default());
    rt.pointer_up(100.0, 75.0);
    assert_eq!(zoom(&mut rt), ZoomView::FIT);
    rt.pointer_down_with(100.0, 75.0, 2, Mods::default());
    rt.pointer_up(100.0, 75.0);
    assert_eq!(zoom(&mut rt).scale, 2.5);
}

#[test]
fn the_wheel_scrolls_what_is_around_a_picture_at_the_fit_and_moves_it_once_zoomed() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    assert!(
        !rt.wheel(100.0, 75.0, 0.0, 30.0),
        "at the fit the wheel is the page's"
    );
    pinch(&mut rt, (100.0, 75.0), 2.0);
    assert!(rt.wheel(100.0, 75.0, -20.0, 0.0));
    assert_eq!(zoom(&mut rt).x, -20.0);
}

#[test]
fn the_keys_zoom_and_move_the_picture_that_has_the_focus() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    assert!(!key(&mut rt, "+", false), "nothing has the focus");
    rt.focus("view");
    assert!(key(&mut rt, "+", false));
    assert_eq!(zoom(&mut rt).scale, 1.25);
    assert!(key(&mut rt, "=", false));
    assert!(key(&mut rt, "-", false));
    assert_eq!(zoom(&mut rt).scale, 1.25);
    assert!(key(&mut rt, "ArrowRight", false));
    assert!(
        zoom(&mut rt).x < 0.0,
        "the right of the picture comes into view"
    );
    assert!(key(&mut rt, "0", false));
    assert_eq!(zoom(&mut rt), ZoomView::FIT);
    // Arrows at the fit are the scroll keys', which nothing here has.
    assert!(!key(&mut rt, "ArrowRight", false));
}

#[test]
fn act_zooms_a_picture_by_its_key() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    rt.update(|_, a| a.set_zoom("view", 3.0));
    assert_eq!(zoom(&mut rt).scale, 3.0);
    rt.update(|_, a| a.reset_zoom("view"));
    assert_eq!(zoom(&mut rt), ZoomView::FIT);
}

#[test]
fn a_gesture_where_nothing_listens_is_not_taken() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    assert!(!rt.gesture(&GestureEvent::pinch(
        GesturePhase::Update,
        Point::new(300.0, 250.0),
        2.0
    )));
    assert_eq!(zoom(&mut rt), ZoomView::FIT);
}

#[test]
fn a_rotation_reaches_the_picture_views_own_handler_and_leaves_the_zoom() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    let at = Point::new(100.0, 75.0);
    rt.gesture(&GestureEvent::rotate(GesturePhase::Begin, at, 0.0));
    rt.gesture(&GestureEvent::rotate(GesturePhase::Update, at, 15.0));
    rt.gesture(&GestureEvent::rotate(GesturePhase::End, at, 0.0));
    assert_eq!(zoom(&mut rt), ZoomView::FIT);
    assert_eq!(rt.state().gestures.len(), 3);
}

// ---- Copying ----

#[test]
fn a_shown_picture_is_copied_at_its_full_size_not_the_size_it_is_drawn_at() {
    let mut rt = app(halves(2000, 1500), (100.0, 75.0), (400.0, 300.0), 1.0);
    rt.focus("view");
    assert!(key(&mut rt, "c", true));
    let item = rt.clipboard_item();
    let png = item.image.expect("a picture was copied");
    assert_eq!(png.format, weft_core::ImageFormat::Png);
    let info = png_size(&png.data);
    assert_eq!(info, (2000, 1500));
}

#[test]
fn a_picture_that_is_not_a_png_is_copied_as_one() {
    let jpeg = include_bytes!("../fixtures/two_halves.jpg").to_vec();
    let mut rt = app(jpeg, (100.0, 50.0), (400.0, 300.0), 1.0);
    rt.update(|s, a| a.copy_picture(&s.picture.clone()));
    let png = rt.clipboard_item().image.expect("a picture was copied");
    assert_eq!(png_size(&png.data), (16, 8));
    assert_eq!(&png.data[..4], b"\x89PNG");
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    let r = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let i = r.info();
    (i.width, i.height)
}

#[test]
fn non_finite_zoom_inputs_and_infinite_range_never_poison_picture_view() {
    let mut rt = app(halves(64, 48), (200.0, 150.0), (400.0, 300.0), 1.0);
    rt.update(|_, a| a.set_zoom("view", 2.0));
    let before = zoom(&mut rt);
    assert_eq!(before.scale, 2.0);
    let count_before = rt.state().zooms.len();

    // Non-finite / non-positive set_zoom calls are ignored and settle cleanly (no spurious on_zoom).
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -1.0] {
        rt.update(|_, a| a.set_zoom("view", bad));
        assert_eq!(zoom(&mut rt), before, "set_zoom({bad:?})");
        assert_eq!(rt.state().zooms.len(), count_before);
    }

    // Pinch gestures with NaN, Inf, or <= 0.0 scale do not poison state.
    let at = Point::new(100.0, 75.0);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -2.0] {
        rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, at, 1.0));
        rt.gesture(&GestureEvent::pinch(GesturePhase::Update, at, bad));
        rt.gesture(&GestureEvent::pinch(GesturePhase::End, at, 1.0));
        assert_eq!(zoom(&mut rt), before, "pinch({bad:?})");
    }

    // Infinite zoom_range falls back to finite defaults and still zooms cleanly.
    let mut inf_rt = Runtime::new(
        Picture::from_bytes(halves(64, 48)),
        |pic, _| {
            picture_view(pic)
                .key("view")
                .size(200.0, 150.0)
                .zoom_range(f32::INFINITY, f32::INFINITY)
        },
        (400.0, 300.0),
        1.0,
        false,
    );
    assert!(inf_rt.wait_for_pictures(WAIT));
    inf_rt.update(|_, a| a.set_zoom("view", 3.0));
    let z = inf_rt.zoom_view("view").unwrap();
    assert_eq!(z.scale, 3.0);
    assert!(z.x.is_finite() && z.y.is_finite());
}

#[test]
fn a_disabled_or_leaving_ancestor_blocks_zoom_and_gesture_inputs() {
    use weft_core::Transition;
    use weft_core::motion::Motion;

    struct Guarded {
        picture: Picture,
        disabled: bool,
        present: bool,
        gestures: u32,
    }

    fn guarded_view(s: &Guarded, _: &Cx) -> El<Guarded> {
        let mut root = col().size(400.0, 300.0);
        if s.present {
            root = root.child(
                col()
                    .key("wrap")
                    .disabled(s.disabled)
                    .exit(Transition::fade(Motion::ease(0.5)))
                    .child(
                        picture_view::<Guarded>(&s.picture)
                            .key("view")
                            .size(200.0, 150.0)
                            .focus_when_disabled()
                            .on_gesture(|s, _| s.gestures += 1),
                    ),
            );
        }
        root
    }

    let s = Guarded {
        picture: Picture::from_bytes(halves(64, 48)),
        disabled: false,
        present: true,
        gestures: 0,
    };
    let mut rt = Runtime::new(s, guarded_view, (400.0, 300.0), 1.0, false);
    assert!(rt.wait_for_pictures(WAIT));
    rt.update(|_, a| a.set_zoom("view", 2.0));
    let zoomed = rt.zoom_view("view").unwrap();
    assert_eq!(zoomed.scale, 2.0);

    // Disable the ancestor: gestures, drag, double-click, wheel, and keys must all be blocked.
    rt.update(|s, _| s.disabled = true);
    rt.focus("view");
    let at = Point::new(100.0, 75.0);
    assert!(!rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, at, 1.0)));
    assert!(!rt.gesture(&GestureEvent::pinch(GesturePhase::Update, at, 2.0)));
    assert!(!rt.gesture(&GestureEvent::smart_zoom(at)));
    assert!(!rt.wheel(100.0, 75.0, -30.0, 0.0));
    assert!(!rt.key_down(&KeyEvent::new("+")));
    assert!(!rt.key_down(&KeyEvent::new("ArrowRight")));
    rt.pointer_down(100.0, 75.0);
    rt.pointer_move(140.0, 75.0);
    rt.pointer_up(140.0, 75.0);
    rt.pointer_down_with(100.0, 75.0, 2, Mods::default());
    rt.pointer_up(100.0, 75.0);
    assert_eq!(rt.zoom_view("view").unwrap(), zoomed);
    assert_eq!(rt.state().gestures, 0);

    // Re-enable, start a drag and a double-click, then disable mid-interaction.
    rt.update(|s, _| s.disabled = false);
    rt.pointer_down(100.0, 75.0);
    rt.update(|s, _| s.disabled = true);
    rt.pointer_move(140.0, 75.0);
    rt.pointer_up(140.0, 75.0);
    assert_eq!(rt.zoom_view("view").unwrap(), zoomed);

    rt.update(|s, _| s.disabled = false);
    rt.pointer_down_with(100.0, 75.0, 2, Mods::default());
    rt.update(|s, _| s.disabled = true);
    rt.pointer_up(100.0, 75.0);
    assert_eq!(rt.zoom_view("view").unwrap(), zoomed);

    // Re-enable and start leaving via the ancestor's exit transition.
    rt.update(|s, _| s.disabled = false);
    rt.update(|s, _| s.present = false);
    rt.advance(0.05);
    assert!(!rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, at, 1.0)));
    assert!(!rt.gesture(&GestureEvent::smart_zoom(at)));
    assert!(!rt.wheel(100.0, 75.0, -30.0, 0.0));
    assert_eq!(rt.state().gestures, 0);
}

#[test]
fn stale_gesturing_target_is_dropped_on_begin_disable_or_modal_overlay() {
    use weft_core::{Role, overlay};

    struct ModalZoom {
        picture: Picture,
        disabled: bool,
        modal: bool,
        gestures: u32,
    }

    fn modal_zoom_view(s: &ModalZoom, _: &Cx) -> El<ModalZoom> {
        let mut root = col().size(400.0, 300.0).child(
            col().key("wrap").disabled(s.disabled).child(
                picture_view::<ModalZoom>(&s.picture)
                    .key("view")
                    .size(200.0, 150.0)
                    .on_gesture(|s, _| s.gestures += 1),
            ),
        );
        if s.modal {
            root = root.child(
                overlay()
                    .key("modal")
                    .role(Role::Dialog)
                    .size(120.0, 60.0)
                    .child(el().size(80.0, 24.0)),
            );
        }
        root
    }

    let s = ModalZoom {
        picture: Picture::from_bytes(halves(64, 48)),
        disabled: false,
        modal: false,
        gestures: 0,
    };
    let mut rt = Runtime::new(s, modal_zoom_view, (400.0, 300.0), 1.0, false);
    assert!(rt.wait_for_pictures(WAIT));
    let on_view = Point::new(100.0, 75.0);
    let empty = Point::new(350.0, 250.0);

    // 1. Begin without End, then open a modal overlay: Update must be blocked and gesturing dropped.
    assert!(rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, on_view, 1.0)));
    rt.update(|s, _| s.modal = true);
    assert!(!rt.gesture(&GestureEvent::pinch(GesturePhase::Update, on_view, 2.0)));
    assert_eq!(rt.zoom_view("view").unwrap(), ZoomView::FIT);
    assert_eq!(rt.state().gestures, 1);
    rt.update(|s, _| s.modal = false);
    assert!(
        !rt.gesture(&GestureEvent::pinch(GesturePhase::Update, empty, 2.0)),
        "dropped target must not resume after modal closes"
    );

    // 2. Begin without End, then disable ancestor: Update must be blocked and gesturing dropped.
    assert!(rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, on_view, 1.0)));
    rt.update(|s, _| s.disabled = true);
    assert!(!rt.gesture(&GestureEvent::pinch(GesturePhase::Update, on_view, 2.0)));
    assert_eq!(rt.zoom_view("view").unwrap(), ZoomView::FIT);
    rt.update(|s, _| s.disabled = false);
    assert!(
        !rt.gesture(&GestureEvent::pinch(GesturePhase::Update, empty, 2.0)),
        "dropped target must not resume after re-enabling"
    );

    // 3. Begin without End, then a fresh Begin over empty space must not hijack to old target.
    assert!(rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, on_view, 1.0)));
    assert!(!rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, empty, 1.0)));
    assert!(!rt.gesture(&GestureEvent::pinch(GesturePhase::Update, empty, 2.0)));
    assert_eq!(rt.zoom_view("view").unwrap(), ZoomView::FIT);
}
