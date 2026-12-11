//! Paint safety regressions (#330): non-finite opacity, negative inner rects from over-padded
//! boxes, and non-finite gradient parameters must never leak NaN or negative dimensions into the
//! display list.

use std::time::Duration;

use weft_core::{Color, Cx, El, Picture, RgbaImage, Runtime, col, el, image};
use weft_gfx::{Cmd, Paint, encode_png};

struct Empty;

#[test]
fn nan_opacity_emits_finite_layer_and_allows_backdrop_blur() {
    fn view(_: &Empty, _: &Cx) -> El<Empty> {
        col()
            .pad(10.0)
            .gap(10.0)
            .child(
                el().key("rotated")
                    .size(80.0, 40.0)
                    .fill(Color::BLACK)
                    .opacity(f32::NAN)
                    .rotate(15.0),
            )
            .child(
                el().key("blur")
                    .size(80.0, 40.0)
                    .fill(Color::rgba8(255, 255, 255, 180))
                    .opacity(f32::NAN)
                    .backdrop_blur(8.0),
            )
            .child(
                el().key("plain")
                    .size(80.0, 40.0)
                    .fill(Color::BLACK)
                    .opacity(f32::NAN),
            )
    }

    let mut rt = Runtime::new(Empty, view, (240.0, 240.0), 1.0, false);
    let dl = rt.frame();
    let layers: Vec<_> = dl
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::PushLayer(l) => Some(l),
            _ => None,
        })
        .collect();
    assert!(!layers.is_empty(), "expected rotated and backdrop layers");
    for l in &layers {
        assert!(
            l.opacity.is_finite() && (0.0..=1.0).contains(&l.opacity),
            "layer opacity must be finite and clamped, got {}",
            l.opacity
        );
    }
    assert!(
        layers
            .iter()
            .any(|l| !l.transform.is_identity() && l.opacity == 1.0),
        "rotated NaN-opacity node must resolve to opaque 1.0"
    );
    assert!(
        layers.iter().any(|l| !l.backdrop.is_empty()),
        "NaN-opacity node with backdrop_blur must still emit backdrop layer"
    );
}

#[test]
fn overpadded_image_clamps_inner_rect_to_non_negative_dimensions() {
    struct ImgApp {
        pic: Picture,
        pending: Picture,
    }

    fn view(s: &ImgApp, _: &Cx) -> El<ImgApp> {
        col()
            .pad(10.0)
            .gap(10.0)
            .child(
                image::<ImgApp>(&s.pic)
                    .size(10.0, 10.0)
                    .border(4.0, Color::BLACK)
                    .pad(10.0),
            )
            .child(
                image::<ImgApp>(&s.pending)
                    .size(10.0, 10.0)
                    .border(4.0, Color::BLACK)
                    .pad(10.0),
            )
    }

    let rgba = RgbaImage {
        width: 4,
        height: 4,
        data: [200, 50, 50, 255].repeat(16),
        space: Default::default(),
    };
    let mut rt = Runtime::new(
        ImgApp {
            pic: Picture::from_bytes(encode_png(&rgba)),
            pending: Picture::from_bytes(Vec::new()),
        },
        view,
        (200.0, 200.0),
        1.0,
        false,
    );
    let _ = rt.wait_for_pictures(Duration::from_secs(5));
    let dl = rt.frame();
    for cmd in &dl.cmds {
        match cmd {
            Cmd::Rect { rect, .. } | Cmd::Image { rect, .. } | Cmd::PushClip { rect, .. } => {
                assert!(
                    rect.w.is_finite() && rect.h.is_finite() && rect.w >= 0.0 && rect.h >= 0.0,
                    "display list rect must be non-negative and finite, got {rect:?}"
                );
            }
            _ => {}
        }
    }
}

#[test]
fn non_finite_gradients_emit_finite_paint_commands() {
    fn view(_: &Empty, _: &Cx) -> El<Empty> {
        let stops = [(0.0, Color::BLACK), (1.0, Color::WHITE)];
        col()
            .pad(10.0)
            .gap(8.0)
            .child(el().size(60.0, 30.0).linear_gradient(f32::NAN, stops))
            .child(el().size(60.0, 30.0).linear_gradient(f32::INFINITY, stops))
            .child(
                el().size(60.0, 30.0)
                    .radial_gradient_at(f32::NAN, f32::NEG_INFINITY, stops),
            )
            .child(el().size(60.0, 30.0).conic_gradient_at(
                f32::INFINITY,
                f32::NAN,
                f32::NAN,
                stops,
            ))
    }

    let mut rt = Runtime::new(Empty, view, (200.0, 200.0), 1.0, false);
    let dl = rt.frame();
    let mut seen = 0;
    for cmd in &dl.cmds {
        if let Cmd::Rect { paint, .. } = cmd {
            match paint {
                Paint::Linear { start, end, .. } => {
                    assert!(start.x.is_finite() && start.y.is_finite());
                    assert!(end.x.is_finite() && end.y.is_finite());
                    seen += 1;
                }
                Paint::Radial { center, radius, .. } => {
                    assert!(center.x.is_finite() && center.y.is_finite());
                    assert!(radius.w.is_finite() && radius.h.is_finite());
                    seen += 1;
                }
                Paint::Conic { center, start, .. } => {
                    assert!(center.x.is_finite() && center.y.is_finite());
                    assert!(start.is_finite());
                    seen += 1;
                }
                Paint::Solid(_) => {}
            }
        }
    }
    assert_eq!(seen, 4, "expected all 4 gradient commands");
}
