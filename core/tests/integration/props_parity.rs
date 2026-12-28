//! Margin, z-index, self-alignment, rotation and scale, gradients, backdrop blur, blend modes
//! and opacity: where boxes go, what the pointer finds, and the pixels.

use std::time::Duration;

use weft_core::motion::Motion;
use weft_core::{
    Align, BlendMode, Color, Cx, Edges, El, Picture, RgbaImage, Runtime, col, el, image, row, text,
};
use weft_gfx::{Cmd, Paint, encode_png};

#[derive(Default)]
struct App {
    pressed: Vec<&'static str>,
    lift_first: bool,
    /// Each faded sample holds a second, all but clear, shape: it is drawn through a layer.
    layered: bool,
}

const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const GREEN: Color = Color::new(0.0, 1.0, 0.0, 1.0);
const BLUE: Color = Color::new(0.0, 0.0, 1.0, 1.0);
const BLACK: Color = Color::BLACK;
const WHITE: Color = Color::WHITE;

fn runtime(view: fn(&App, &Cx) -> El<App>, size: (f32, f32)) -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, size, 1.0, false);
    rt.frame();
    rt
}

fn picture(rt: &mut Runtime<App>) -> Option<RgbaImage> {
    match rt.snapshot() {
        Ok(image) => Some(image),
        Err(e) if std::env::var_os("WEFT_NO_GPU").is_some() => {
            eprintln!("SKIPPED picture check: WEFT_NO_GPU is set ({e})");
            None
        }
        Err(e) => panic!("no picture: {e}"),
    }
}

fn px(image: &RgbaImage, x: usize, y: usize) -> [u8; 3] {
    let i = (y * image.width as usize + x) * 4;
    [image.data[i], image.data[i + 1], image.data[i + 2]]
}

fn press(rt: &mut Runtime<App>, x: f32, y: f32) -> Vec<&'static str> {
    rt.update(|s, _| s.pressed.clear());
    rt.press_at(x, y);
    rt.state().pressed.clone()
}

// ---- Margin ----

fn margins(_: &App, _: &Cx) -> El<App> {
    col().size(400.0, 300.0).align(Align::Start).child(
        row()
            .key("strip")
            .child(el().key("a").size(50.0, 20.0).margin_edges(Edges {
                top: 3.0,
                right: 5.0,
                bottom: 7.0,
                left: 11.0,
            }))
            .child(el().key("b").size(50.0, 20.0))
            .child(el().key("c").size(50.0, 20.0).margin_xy(4.0, 0.0)),
    )
}

#[test]
fn a_margin_is_room_outside_the_box_on_each_side() {
    let mut rt = runtime(margins, (400.0, 300.0));
    let strip = rt.rect_of("strip").unwrap();
    let a = rt.rect_of("a").unwrap();
    let b = rt.rect_of("b").unwrap();
    let c = rt.rect_of("c").unwrap();
    assert_eq!((a.x - strip.x, a.y - strip.y), (11.0, 3.0));
    assert_eq!((a.w, a.h), (50.0, 20.0), "the margin is not in the size");
    assert_eq!(b.x - a.right(), 5.0, "the right margin of a is before b");
    assert_eq!(
        strip.h,
        3.0 + 20.0 + 7.0,
        "the strip is as tall as a with its margins"
    );
    assert_eq!(c.x - b.right(), 4.0);
    assert_eq!(
        strip.w,
        11.0 + 50.0 + 5.0 + 50.0 + 4.0 + 50.0 + 4.0,
        "the strip holds every margin"
    );
}

// ---- Self-alignment ----

fn aligned(_: &App, _: &Cx) -> El<App> {
    col().size(400.0, 300.0).child(
        row()
            .key("bar")
            .size(300.0, 100.0)
            .align(Align::Start)
            .child(el().key("top").size(40.0, 20.0))
            .child(el().key("mid").size(40.0, 20.0).align_self(Align::Center))
            .child(el().key("end").size(40.0, 20.0).align_self(Align::End))
            .child(el().key("stretch").w(40.0).align_self(Align::Stretch)),
    )
}

#[test]
fn an_element_chooses_its_own_place_on_the_cross_axis() {
    let mut rt = runtime(aligned, (400.0, 300.0));
    let bar = rt.rect_of("bar").unwrap();
    let top = rt.rect_of("top").unwrap();
    let mid = rt.rect_of("mid").unwrap();
    let end = rt.rect_of("end").unwrap();
    let stretch = rt.rect_of("stretch").unwrap();
    assert_eq!(top.y, bar.y);
    assert_eq!(mid.y, bar.y + 40.0);
    assert_eq!(end.bottom(), bar.bottom());
    assert_eq!((stretch.y, stretch.h), (bar.y, bar.h));
}

// ---- Z-index ----

fn stacked(s: &App, _: &Cx) -> El<App> {
    // `b` is later, and is drawn over `a` where they meet: 20 px of overlap.
    col()
        .size(200.0, 200.0)
        .child(
            el().key("a")
                .size(100.0, 40.0)
                .fill(RED)
                .z_index(if s.lift_first { 1 } else { 0 })
                .on_press(|s: &mut App| s.pressed.push("a")),
        )
        .child(
            el().key("b")
                .size(100.0, 40.0)
                .fill(BLUE)
                .margin_edges(Edges {
                    top: -20.0,
                    ..Edges::default()
                })
                .on_press(|s: &mut App| s.pressed.push("b")),
        )
}

fn colours(rt: &mut Runtime<App>) -> Vec<Color> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                paint: Paint::Solid(c),
                ..
            } if *c == RED || *c == BLUE => Some(*c),
            _ => None,
        })
        .collect()
}

#[test]
fn a_later_sibling_is_over_an_earlier_one_unless_the_earlier_has_a_higher_z_index() {
    let mut rt = runtime(stacked, (200.0, 200.0));
    let a = rt.rect_of("a").unwrap();
    let b = rt.rect_of("b").unwrap();
    assert_eq!(b.y, a.bottom() - 20.0, "a negative margin pulls it up");
    let both = (a.x + 50.0, b.y + 10.0);
    assert_eq!(colours(&mut rt), [RED, BLUE], "b is drawn last");
    assert_eq!(press(&mut rt, both.0, both.1), ["b"]);

    rt.update(|s, _| s.lift_first = true);
    assert_eq!(colours(&mut rt), [BLUE, RED], "a is lifted over b");
    assert_eq!(press(&mut rt, both.0, both.1), ["a"], "and found first");
    // Where only b is, b still answers.
    assert_eq!(press(&mut rt, a.x + 50.0, b.bottom() - 5.0), ["b"]);
}

// ---- Rotate and scale ----

fn turned(_: &App, _: &Cx) -> El<App> {
    // A bar 100 × 20 about the point (100, 100), turned a quarter: it stands, 20 wide and 100 tall.
    col()
        .size(200.0, 200.0)
        .fill(WHITE)
        .child(
            el().absolute()
                .left(50.0)
                .top(90.0)
                .size(100.0, 20.0)
                .fill(RED)
                .rotate(90.0)
                .on_press(|s: &mut App| s.pressed.push("bar")),
        )
        .child(
            el().absolute()
                .left(10.0)
                .top(10.0)
                .size(40.0, 20.0)
                .fill(BLUE)
                .scale_xy(2.0, 1.0)
                .on_press(|s: &mut App| s.pressed.push("wide")),
        )
}

#[test]
fn a_turned_element_is_found_where_it_is_drawn() {
    let mut rt = runtime(turned, (200.0, 200.0));
    // Inside the turned bar, outside the one it was laid out as.
    assert_eq!(press(&mut rt, 100.0, 55.0), ["bar"]);
    assert_eq!(press(&mut rt, 100.0, 145.0), ["bar"]);
    // Inside the laid out one (x 50..150, y 90..110), outside the turned.
    assert!(press(&mut rt, 60.0, 100.0).is_empty());
    assert!(press(&mut rt, 140.0, 100.0).is_empty());
    // Just beside the turned bar.
    assert!(press(&mut rt, 115.0, 100.0).is_empty());
    assert_eq!(press(&mut rt, 105.0, 100.0), ["bar"]);
}

#[test]
fn a_scaled_element_is_found_across_its_drawn_size() {
    let mut rt = runtime(turned, (200.0, 200.0));
    // Laid out at x 10..50, drawn about its centre (30, 20) twice as wide: 90 − 40 = x −10..70.
    assert_eq!(press(&mut rt, 65.0, 20.0), ["wide"]);
    assert!(press(&mut rt, 75.0, 20.0).is_empty());
    assert!(press(&mut rt, 30.0, 45.0).is_empty(), "no taller");
}

#[test]
fn a_mirrored_element_turns_over_both_ways() {
    fn v(mirrored: &bool, _: &Cx) -> El<bool> {
        let side = if *mirrored { -1.0 } else { 1.0 };
        col().size(200.0, 100.0).child(
            el().absolute()
                .left(50.0)
                .top(20.0)
                .size(100.0, 20.0)
                .fill(RED)
                .scale_xy(side, 1.0)
                .animate(Motion::linear(0.4))
                .on_press(|_: &mut bool| {}),
        )
    }
    // How wide it is soon after it sets off, below zero while it is mirrored.
    let [over, back] = [false, true].map(|mirrored| {
        let mut rt = Runtime::new(mirrored, v, (200.0, 100.0), 1.0, false);
        rt.advance(1.0);
        rt.update(|m, _| *m = !*m);
        rt.frame();
        rt.advance(0.1);
        rt.frame()
            .cmds
            .iter()
            .find_map(|c| match c {
                Cmd::PushLayer(l) => Some(l.transform.m[0]),
                _ => None,
            })
            .expect("a layer that is scaled")
    });
    assert!((over - 0.5).abs() < 0.05, "{over}");
    assert!(
        (over + back).abs() < 1e-3,
        "{over} going over, {back} coming back"
    );
}

#[test]
fn a_turned_element_is_drawn_turned() {
    let mut rt = runtime(turned, (200.0, 200.0));
    let Some(image) = picture(&mut rt) else {
        return;
    };
    assert_eq!(px(&image, 100, 60), [255, 0, 0], "the bar stands");
    assert_eq!(px(&image, 100, 140), [255, 0, 0]);
    assert_eq!(
        px(&image, 65, 100),
        [255, 255, 255],
        "where it lay it does not"
    );
    assert_eq!(px(&image, 135, 100), [255, 255, 255]);
}

// ---- Gradients ----

fn gradients(_: &App, _: &Cx) -> El<App> {
    col()
        .size(200.0, 200.0)
        .fill(WHITE)
        .child(
            el().key("linear")
                .size(200.0, 40.0)
                .linear_gradient(90.0, [(0.0, RED), (1.0, BLUE)]),
        )
        .child(
            el().key("down")
                .size(200.0, 40.0)
                .linear_gradient(180.0, [(0.0, BLACK), (1.0, WHITE)]),
        )
        .child(
            el().key("radial")
                .size(100.0, 100.0)
                .fill(BLACK)
                .radial_gradient([(0.0, WHITE), (1.0, BLACK)]),
        )
}

#[test]
fn a_linear_gradient_runs_across_the_box_at_its_angle() {
    let mut rt = runtime(gradients, (200.0, 200.0));
    let Some(image) = picture(&mut rt) else {
        return;
    };
    let (left, mid, right) = (px(&image, 3, 20), px(&image, 100, 20), px(&image, 196, 20));
    assert!(left[0] > 230 && left[2] < 25, "red at the left: {left:?}");
    assert!(
        right[2] > 230 && right[0] < 25,
        "blue at the right: {right:?}"
    );
    assert!(
        (100..155).contains(&mid[0]) && (100..155).contains(&mid[2]),
        "between at the middle: {mid:?}"
    );
    // 180 degrees goes down: dark at the top, light at the bottom.
    let (top, bottom) = (px(&image, 100, 43), px(&image, 100, 77));
    assert!(top[0] < 40 && bottom[0] > 215, "{top:?} {bottom:?}");
}

#[test]
fn a_radial_gradient_goes_out_from_its_centre() {
    let mut rt = runtime(gradients, (200.0, 200.0));
    let Some(image) = picture(&mut rt) else {
        return;
    };
    let r = rt.rect_of("radial").unwrap();
    let centre = px(&image, (r.x + 50.0) as usize, (r.y + 50.0) as usize);
    let edge = px(&image, (r.x + 50.0) as usize, (r.y + 2.0) as usize);
    let corner = px(&image, (r.x + 3.0) as usize, (r.y + 3.0) as usize);
    assert!(centre[0] > 240, "light in the middle: {centre:?}");
    assert!(
        edge[0] < centre[0] && edge[0] > corner[0],
        "{edge:?} {corner:?}"
    );
    assert!(corner[0] < 25, "dark in the corner: {corner:?}");
}

// ---- Backdrop blur and blend ----

fn backdrop(s: &App, _: &Cx) -> El<App> {
    // Black on the left half, white on the right, and a clear panel over the seam.
    let panel = el()
        .absolute()
        .left(60.0)
        .top(20.0)
        .size(80.0, 60.0)
        .fill(Color::TRANSPARENT);
    col().size(200.0, 100.0).child(
        row()
            .size(200.0, 100.0)
            .child(el().size(100.0, 100.0).fill(BLACK))
            .child(el().size(100.0, 100.0).fill(WHITE))
            .child(if s.lift_first {
                panel.backdrop_blur(8.0)
            } else {
                panel
            }),
    )
}

#[test]
fn a_backdrop_blur_softens_what_is_behind_the_box_and_only_there() {
    let mut rt = runtime(backdrop, (200.0, 100.0));
    let Some(crisp) = picture(&mut rt) else {
        return;
    };
    assert_eq!(px(&crisp, 98, 50), [0, 0, 0]);
    assert_eq!(px(&crisp, 101, 50), [255, 255, 255]);

    rt.update(|s, _| s.lift_first = true);
    let Some(blurred) = picture(&mut rt) else {
        return;
    };
    let (left, right) = (px(&blurred, 98, 50), px(&blurred, 101, 50));
    assert!(left[0] > 40 && left[0] < 140, "the seam is grey: {left:?}");
    assert!(right[0] > 115 && right[0] < 215, "on both sides: {right:?}");
    // Outside the panel, above it and to its left, nothing changed.
    assert_eq!(px(&blurred, 98, 10), [0, 0, 0]);
    assert_eq!(px(&blurred, 101, 90), [255, 255, 255]);
    assert_eq!(px(&blurred, 30, 50), [0, 0, 0]);
    // Far from the seam, inside the panel, black stays black.
    assert!(px(&blurred, 62, 50)[0] < 12);
    assert_eq!(px(&crisp, 30, 50), px(&blurred, 30, 50));
}

fn blended(s: &App, _: &Cx) -> El<App> {
    let over = el().size(60.0, 60.0).fill(GREEN).margin(20.0);
    col().size(100.0, 100.0).fill(RED).child(if s.lift_first {
        over.blend(BlendMode::Multiply)
    } else {
        over
    })
}

#[test]
fn a_blend_mode_mixes_the_box_with_what_is_behind_it() {
    let mut rt = runtime(blended, (100.0, 100.0));
    let Some(normal) = picture(&mut rt) else {
        return;
    };
    assert_eq!(px(&normal, 50, 50), [0, 255, 0]);
    rt.update(|s, _| s.lift_first = true);
    let Some(multiplied) = picture(&mut rt) else {
        return;
    };
    // Green times red is black; the red around the box is as it was.
    assert_eq!(px(&multiplied, 50, 50), [0, 0, 0]);
    assert_eq!(px(&multiplied, 5, 5), [255, 0, 0]);
}

// ---- Opacity without a layer ----

thread_local! {
    /// 8 x 8: red, then green, blue and a half-clear orange in its quarters.
    static PHOTO: Picture = Picture::from_bytes({
        let mut data = Vec::new();
        for y in 0..8 {
            for x in 0..8 {
                data.extend_from_slice(match (x < 4, y < 4) {
                    (true, true) => &[230, 20, 20, 255],
                    (false, true) => &[20, 200, 40, 255],
                    (true, false) => &[30, 40, 220, 255],
                    (false, false) => &[240, 140, 20, 128],
                });
            }
        }
        encode_png(&RgbaImage {
            width: 8,
            height: 8,
            data,
            space: Default::default(),
        })
    });
}

/// A rect, a rounded border, text and an image, each in a box at 45 % opacity: one shape in
/// each, drawn fainter without a layer, or with a second shape that is all but clear, which
/// keeps the layer.
fn faded(s: &App, _: &Cx) -> El<App> {
    let shapes: [El<App>; 4] = [
        el().size(60.0, 40.0).fill(RED),
        el().size(60.0, 40.0).radius(14.0).border(4.0, BLUE),
        text("Wag").font_size(30.0).color(BLACK),
        PHOTO.with(|p| image(p).size(48.0, 48.0)),
    ];
    let mut out = row().size(400.0, 100.0).fill(WHITE).gap(20.0).pad(10.0);
    for shape in shapes {
        let mut sample = el().opacity(0.45).child(shape);
        if s.layered {
            sample = sample.child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(1.0, 1.0)
                    .fill(Color::new(0.0, 0.0, 0.0, 0.001)),
            );
        }
        out = out.child(sample);
    }
    out
}

#[test]
fn a_faded_shape_drawn_without_a_layer_looks_as_it_does_in_one() {
    let mut rt = runtime(faded, (400.0, 100.0));
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    let layers = |rt: &mut Runtime<App>| {
        rt.frame()
            .cmds
            .iter()
            .filter(|c| matches!(c, Cmd::PushLayer(_)))
            .count()
    };
    assert_eq!(layers(&mut rt), 0, "one shape each: no layer");
    let Some(fast) = picture(&mut rt) else {
        return;
    };
    rt.update(|s, _| s.layered = true);
    assert_eq!(layers(&mut rt), 4, "two shapes each: a layer each");
    let Some(layered) = picture(&mut rt) else {
        return;
    };
    assert_eq!((fast.width, fast.height), (layered.width, layered.height));
    let (mut worst, mut at) = (0u8, 0);
    for (i, (a, b)) in fast.data.iter().zip(&layered.data).enumerate() {
        if a.abs_diff(*b) > worst {
            (worst, at) = (a.abs_diff(*b), i / 4);
        }
    }
    let w = fast.width as usize;
    assert!(
        worst <= 3,
        "the two differ by {worst} at ({}, {})",
        at % w,
        at / w
    );
    // And the samples are there, faded: the middle of the red rect is pink.
    let pink = px(&fast, 40, 40);
    assert!(pink[0] > 240 && (130..175).contains(&pink[1]), "{pink:?}");
}

// ---- 3D perspective, ignore_pointer, and circular radial gradient ----

fn tilted_3d(_: &App, _: &Cx) -> El<App> {
    col().size(200.0, 200.0).fill(WHITE).child(
        el().key("card")
            .absolute()
            .left(50.0)
            .top(50.0)
            .size(100.0, 100.0)
            .fill(RED)
            .perspective(300.0)
            .rotate_x(35.0)
            .on_press(|s: &mut App| s.pressed.push("card")),
    )
}

#[test]
fn a_3d_perspective_element_renders_as_a_trapezoid_and_hit_tests_accurately() {
    let mut rt = runtime(tilted_3d, (200.0, 200.0));
    // Flared bottom-left (x=47, y=140) is outside original x=50..150, yet inside the projected trapezoid.
    assert_eq!(press(&mut rt, 47.0, 140.0), ["card"]);
    // Narrowed top-left (x=52, y=66) is inside original x=50..150, yet outside the projected trapezoid.
    assert!(press(&mut rt, 52.0, 66.0).is_empty());
    assert_eq!(press(&mut rt, 100.0, 100.0), ["card"]);

    let Some(image) = picture(&mut rt) else {
        return;
    };
    let flared = px(&image, 47, 140);
    let narrowed = px(&image, 52, 66);
    let center = px(&image, 100, 100);
    assert!(
        flared[0] > 220 && flared[1] < 30,
        "flared bottom corner should be red: {flared:?}"
    );
    assert!(
        narrowed[0] > 235 && narrowed[1] > 235 && narrowed[2] > 235,
        "narrowed top corner should be white background: {narrowed:?}"
    );
    assert_eq!(center, [255, 0, 0]);
}

fn pass_through_scene(_: &App, _: &Cx) -> El<App> {
    col()
        .size(200.0, 100.0)
        .child(
            el().key("under")
                .size(200.0, 100.0)
                .fill(BLUE)
                .on_press(|s: &mut App| s.pressed.push("under")),
        )
        .child(
            el().key("cover")
                .absolute()
                .left(0.0)
                .top(0.0)
                .right(0.0)
                .bottom(0.0)
                .ignore_pointer()
                .on_press(|s: &mut App| s.pressed.push("cover")),
        )
}

#[test]
fn ignore_pointer_lets_presses_pass_through_to_elements_behind() {
    let mut rt = runtime(pass_through_scene, (200.0, 100.0));
    assert_eq!(press(&mut rt, 100.0, 50.0), ["under"]);
}

fn radial_circle_scene(_: &App, _: &Cx) -> El<App> {
    col()
        .size(200.0, 60.0)
        .fill(BLACK)
        .child(el().size(200.0, 60.0).radial_circle_gradient_radius(
            0.5,
            0.5,
            30.0,
            [(0.0, WHITE), (1.0, BLACK)],
        ))
}

#[test]
fn a_circular_radial_gradient_has_equal_radii_in_a_wide_box() {
    let mut rt = runtime(radial_circle_scene, (200.0, 60.0));
    let Some(image) = picture(&mut rt) else {
        return;
    };
    let center = px(&image, 100, 30);
    let right_20 = px(&image, 120, 30);
    let down_20 = px(&image, 100, 50);
    let far_right = px(&image, 160, 30);
    assert!(center[0] > 240, "bright center: {center:?}");
    assert!(
        right_20[0].abs_diff(down_20[0]) <= 6,
        "equal distance on x and y must match brightness: right={right_20:?}, down={down_20:?}"
    );
    assert!(
        far_right[0] < 10,
        "outside circle radius 30px must be black: {far_right:?}"
    );
}

fn origin_scaled_scene(_: &App, _: &Cx) -> El<App> {
    col().size(200.0, 200.0).fill(WHITE).child(
        el().key("box")
            .absolute()
            .left(40.0)
            .top(40.0)
            .size(40.0, 40.0)
            .fill(RED)
            .transform_origin(0.0, 0.0)
            .scale(2.0)
            .on_press(|s: &mut App| s.pressed.push("box")),
    )
}

#[test]
fn transform_origin_top_left_pins_corner_for_rendering_and_hit_testing() {
    let mut rt = runtime(origin_scaled_scene, (200.0, 200.0));
    // Box at (40, 40) size 40x40 scaled 2x around (0, 0) spans (40..120, 40..120).
    assert!(
        press(&mut rt, 30.0, 30.0).is_empty(),
        "above/left of pinned corner"
    );
    assert_eq!(
        press(&mut rt, 45.0, 45.0),
        ["box"],
        "just inside pinned corner"
    );
    assert_eq!(
        press(&mut rt, 110.0, 110.0),
        ["box"],
        "expanded bottom-right"
    );
    assert!(
        press(&mut rt, 125.0, 125.0).is_empty(),
        "outside expanded box"
    );

    let Some(image) = picture(&mut rt) else {
        return;
    };
    assert_eq!(px(&image, 30, 30), [255, 255, 255]);
    assert_eq!(px(&image, 45, 45), [255, 0, 0]);
    assert_eq!(px(&image, 110, 110), [255, 0, 0]);
    assert_eq!(px(&image, 125, 125), [255, 255, 255]);
}
