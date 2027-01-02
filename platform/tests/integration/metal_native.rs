//! Native Apple Silicon Metal renderer (`weft_platform::metal::MetalRenderer`) verification.

use std::sync::Arc;

use weft_base::{Color, Edges, Point, Radii, Rect, Size};
use weft_gfx::{BorderKind, Cmd, DisplayList, GradientStop, Paint};
use weft_platform::metal::MetalRenderer;
use weft_text::{FontSystem, LayoutOptions, TextRun, TextStyle};

fn pixel(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

#[test]
fn glyphs_that_overflow_the_atlas_leave_the_ones_before_them_as_they_were() {
    let mut fonts = FontSystem::new();
    let mut text = |msg: &str, y: f32| {
        let style = TextStyle {
            size: 260.0,
            ..TextStyle::default()
        };
        let layout = fonts.layout(
            msg,
            &[TextRun {
                range: 0..msg.len(),
                style,
            }],
            &LayoutOptions::default(),
        );
        Cmd::Text {
            origin: Point::new(10.0, y),
            layout,
            colors: Arc::from([Color::WHITE]),
        }
    };
    // A page of large glyphs, all different: many more than the atlas has room for.
    let row = 330.0;
    let first = text("ABCDEF", 10.0);
    let under = Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 400.0, row),
        radii: Radii::ZERO,
        paint: Paint::Solid(Color::new(0.0, 0.0, 0.6, 1.0)),
    };
    let mut cmds = vec![under.clone(), first.clone()];
    let rows = [
        "GHIJKL", "MNOPQR", "STUVWX", "YZabcd", "efghij", "klmnop", "qrstuv", "wxyz01", "234567",
    ];
    for (i, msg) in rows.iter().enumerate() {
        cmds.push(text(msg, 10.0 + row * (i + 1) as f32));
    }
    let list = |cmds| DisplayList {
        clear: Color::new(0.1, 0.1, 0.15, 1.0),
        size: Size::new(1200.0, row * 10.0),
        scale: 1.0,
        cmds,
    };
    let mut draw = |cmds| {
        MetalRenderer::new()
            .expect("Metal device available on macOS")
            .render_image(&list(cmds), &mut fonts)
            .expect("Metal render succeeds")
    };
    let alone = draw(vec![under, first]);
    let page = draw(cmds);
    let band = (alone.width * row as u32 * 4) as usize;
    assert!(
        alone.data[..band].chunks_exact(4).any(|p| p[0] > 200),
        "the first row has glyphs"
    );
    assert!(
        alone.data[..band] == page.data[..band],
        "the first row shows other glyphs"
    );
}

#[test]
fn metal_native_renders_rects_borders_gradients_clips_shadows_and_text() {
    let mut renderer = MetalRenderer::new().expect("Metal device available on macOS");
    assert!(!renderer.device_name().is_empty());

    let mut fonts = FontSystem::new();
    let msg = "Hello Metal!";
    let layout = fonts.layout(
        msg,
        &[TextRun {
            range: 0..msg.len(),
            style: TextStyle::default(),
        }],
        &LayoutOptions::default(),
    );

    let list = DisplayList {
        clear: Color::new(0.1, 0.1, 0.15, 1.0),
        size: Size::new(200.0, 120.0),
        scale: 2.0,
        cmds: vec![
            // Drop shadow under card
            Cmd::Shadow {
                rect: Rect::new(20.0, 20.0, 80.0, 50.0),
                radii: Radii::all(8.0),
                offset: Point::new(0.0, 4.0),
                blur: 6.0,
                spread: 0.0,
                color: Color::new(0.0, 0.0, 0.0, 0.5),
                inset: false,
            },
            // Solid red rounded card
            Cmd::Rect {
                rect: Rect::new(20.0, 20.0, 80.0, 50.0),
                radii: Radii::all(8.0),
                paint: Paint::Solid(Color::new(0.9, 0.2, 0.2, 1.0)),
            },
            // White border around card
            Cmd::Border {
                rect: Rect::new(20.0, 20.0, 80.0, 50.0),
                radii: Radii::all(8.0),
                widths: Edges::all(2.0),
                colors: Edges::all(Color::WHITE),
                kind: BorderKind::Solid,
            },
            // Linear gradient rect (clipped to left half)
            Cmd::PushClip {
                rect: Rect::new(110.0, 20.0, 30.0, 40.0),
                radii: Radii::ZERO,
            },
            Cmd::Rect {
                rect: Rect::new(110.0, 20.0, 70.0, 40.0),
                radii: Radii::ZERO,
                paint: Paint::Linear {
                    start: Point::new(110.0, 20.0),
                    end: Point::new(180.0, 20.0),
                    stops: Arc::from([
                        GradientStop {
                            offset: 0.0,
                            color: Color::new(0.0, 0.8, 0.2, 1.0),
                        },
                        GradientStop {
                            offset: 1.0,
                            color: Color::new(0.0, 0.2, 0.9, 1.0),
                        },
                    ]),
                    repeat: false,
                },
            },
            Cmd::PopClip,
            // Text on bottom row
            Cmd::Text {
                origin: Point::new(20.0, 82.0),
                layout,
                colors: Arc::from([Color::WHITE]),
            },
        ],
    };

    let img = renderer
        .render_image(&list, &mut fonts)
        .expect("Metal render succeeds");
    assert_eq!((img.width, img.height), (400, 240));

    // Top-left corner must match clear color (~26, 26, 38, 255).
    let bg = pixel(&img.data, img.width, 4, 4);
    assert!((bg[0] as i32 - 26).abs() <= 2, "bg={bg:?}");
    assert!((bg[2] as i32 - 38).abs() <= 2, "bg={bg:?}");
    assert_eq!(bg[3], 255);

    // Center of red card (logical 60,45 -> phys 120,90) must be bright red.
    let card = pixel(&img.data, img.width, 120, 90);
    assert!(
        card[0] > 210 && card[1] < 70 && card[2] < 70,
        "card={card:?}"
    );

    // Top border of card (logical 60,21 -> phys 120,42) must be near-white.
    let border = pixel(&img.data, img.width, 120, 42);
    assert!(
        border[0] > 230 && border[1] > 230 && border[2] > 230,
        "border={border:?}"
    );

    // Inside gradient clip (logical 120,40 -> phys 240,80) must be greenish.
    let grad = pixel(&img.data, img.width, 240, 80);
    assert!(grad[1] > 140, "grad={grad:?}");

    // Outside gradient clip (logical 160,40 -> phys 320,80) must remain clear color.
    let clipped = pixel(&img.data, img.width, 320, 80);
    assert_eq!(clipped, bg, "clipped region must stay background");

    // Text band (phys y 164..204, x 40..320) must contain bright white glyph pixels.
    let mut bright_glyph_px = 0usize;
    for y in 164..204 {
        for x in 40..320 {
            let p = pixel(&img.data, img.width, x, y);
            if p[0] > 180 && p[1] > 180 && p[2] > 180 {
                bright_glyph_px += 1;
            }
        }
    }
    assert!(
        bright_glyph_px > 40,
        "expected rendered text pixels, found {bright_glyph_px}"
    );
    assert!(renderer.gpu_allocated_bytes() > 0);
}
