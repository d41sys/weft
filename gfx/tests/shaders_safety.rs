//! WGSL shader safety, uniformity, and rendering regression tests.

#![forbid(unsafe_code)]
#![cfg(not(target_family = "wasm"))]

use std::pin::pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use weft_base::{Color, Edges, Point, Radii, Rect, Size};
use weft_gfx::{
    BorderKind, Cmd, DisplayList, GradientStop, OutputSpace, Paint, Renderer, RgbaImage,
};
use weft_text::{FontSystem, LayoutOptions, TextRun, TextStyle};

fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    struct ThreadWaker(Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut fut = pin!(fut);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => thread::park(),
        }
    }
}

fn shared_device() -> Option<(&'static wgpu::Device, &'static wgpu::Queue)> {
    static DEVICE: OnceLock<Option<(wgpu::Device, wgpu::Queue)>> = OnceLock::new();
    DEVICE
        .get_or_init(|| {
            let instance =
                wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                ..Default::default()
            }))
            .ok()?;
            let desc = wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits())
                    .using_alignment(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            };
            block_on(adapter.request_device(&desc)).ok()
        })
        .as_ref()
        .map(|(d, q)| (d, q))
}

struct Rig {
    device: &'static wgpu::Device,
    queue: &'static wgpu::Queue,
    fonts: FontSystem,
    renderer: Renderer,
}

fn rig() -> Option<Rig> {
    let Some((device, queue)) = shared_device() else {
        eprintln!("no GPU adapter: skipped");
        return None;
    };
    let renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    Some(Rig {
        device,
        queue,
        fonts: FontSystem::new(),
        renderer,
    })
}

impl Rig {
    fn draw(&mut self, w: f32, h: f32, clear: Color, cmds: Vec<Cmd>) -> RgbaImage {
        let list = DisplayList {
            cmds,
            clear,
            size: Size::new(w, h),
            scale: 1.0,
        };
        self.renderer
            .render_to_image(self.device, self.queue, &mut self.fonts, &list)
    }
}

fn px(img: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    [
        img.data[i],
        img.data[i + 1],
        img.data[i + 2],
        img.data[i + 3],
    ]
}

#[test]
fn all_wgsl_shaders_compile_and_validate_under_wgpu() {
    let Some((device, queue)) = shared_device() else {
        eprintln!("no GPU adapter: skipped");
        return;
    };

    let common = include_str!("../src/shaders/common.wgsl");
    let modules = [
        (
            "prim",
            format!("{common}\n{}", include_str!("../src/shaders/prim.wgsl")),
        ),
        (
            "glyph",
            format!("{common}\n{}", include_str!("../src/shaders/glyph.wgsl")),
        ),
        (
            "image",
            format!("{common}\n{}", include_str!("../src/shaders/image.wgsl")),
        ),
        (
            "comp",
            format!("{common}\n{}", include_str!("../src/shaders/comp.wgsl")),
        ),
        (
            "fx",
            format!("{common}\n{}", include_str!("../src/shaders/fx.wgsl")),
        ),
        ("blit", include_str!("../src/shaders/blit.wgsl").to_string()),
    ];

    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    for (name, source) in &modules {
        let _ = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(source.as_str().into()),
        });
    }

    let renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    renderer.prewarm(device);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !renderer.prewarm_done() {
        assert!(
            std::time::Instant::now() < deadline,
            "GPU pipeline prewarm timed out after 30s"
        );
        thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        !renderer.prewarm_failed(),
        "GPU pipeline prewarm thread panicked or failed to spawn"
    );
    assert!(
        renderer.is_prewarmed(),
        "not all GPU pipelines finished warming"
    );

    let err = block_on(scope.pop());
    assert!(err.is_none(), "wgpu validation error: {err:?}");
}

#[test]
fn bottom_only_partial_border_has_zero_alpha_on_other_sides() {
    let Some(mut rig) = rig() else { return };

    // Rounded corners put outer == inner == 0.5 along the top-left / top-right arcs, which
    // previously leaked a ~25% alpha ghost border via `outer * (1.0 - inner)`.
    let img = rig.draw(
        80.0,
        80.0,
        Color::TRANSPARENT,
        vec![Cmd::Border {
            rect: Rect::new(10.0, 10.0, 60.0, 60.0),
            radii: Radii::all(12.0),
            widths: Edges::new(0.0, 0.0, 4.0, 0.0),
            colors: Edges::all(Color::new(1.0, 0.0, 0.0, 1.0)),
            kind: BorderKind::Solid,
        }],
    );

    // Top half (including top edge and rounded top-left / top-right corners) must be completely transparent.
    for y in 0..45 {
        for x in 0..80 {
            let p = px(&img, x, y);
            assert_eq!(
                p[3], 0,
                "unexpected ghost border alpha at ({x}, {y}): {p:?}"
            );
        }
    }

    // Left and right edges above the bottom border arc must also be completely transparent.
    for y in 10..56 {
        for x in [9, 10, 11, 68, 69, 70] {
            let p = px(&img, x, y);
            assert_eq!(
                p[3], 0,
                "unexpected side ghost border alpha at ({x}, {y}): {p:?}"
            );
        }
    }

    // Bottom edge center (y = 66..70) must render the solid red bottom border.
    let bottom = px(&img, 40, 68);
    assert_eq!(
        bottom,
        [255, 0, 0, 255],
        "bottom border missing: {bottom:?}"
    );
}

#[test]
fn conic_gradient_center_has_no_nan_or_glitch() {
    let Some(mut rig) = rig() else { return };

    // Center at (32.5, 32.5) matches pixel (32, 32)'s exact fragment position `in.pos.xy`,
    // forcing `d = (0.0, 0.0)` in `paint_at`.
    let stops: Arc<[GradientStop]> = Arc::from([
        GradientStop {
            offset: 0.0,
            color: Color::new(0.0, 0.5, 1.0, 1.0),
        },
        GradientStop {
            offset: 1.0,
            color: Color::new(1.0, 0.25, 0.0, 1.0),
        },
    ]);

    let img = rig.draw(
        64.0,
        64.0,
        Color::TRANSPARENT,
        vec![Cmd::Rect {
            rect: Rect::new(0.0, 0.0, 64.0, 64.0),
            radii: Radii::ZERO,
            paint: Paint::Conic {
                center: Point::new(32.5, 32.5),
                start: 0.0,
                stops,
                repeat: false,
            },
        }],
    );

    // Every pixel in the rect (including the exact conic center) must be fully opaque and finite.
    let center = px(&img, 32, 32);
    assert_eq!(center[3], 255, "conic center alpha corrupted: {center:?}");
    // With angle = 0.0 and start = 0.0, t = 0.0 -> stop 0 (~(0, 128, 255, 255), ±2 for dither).
    assert!(
        center[0] <= 4 && (124..=132).contains(&center[1]) && center[2] >= 250,
        "conic center color unexpected: {center:?}"
    );

    // Zero-stop gradients must also render safely without u32 underflow or device error.
    let scope = rig.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let empty_img = rig.draw(
        32.0,
        32.0,
        Color::TRANSPARENT,
        vec![Cmd::Rect {
            rect: Rect::new(4.0, 4.0, 24.0, 24.0),
            radii: Radii::ZERO,
            paint: Paint::Conic {
                center: Point::new(16.5, 16.5),
                start: 0.0,
                stops: Arc::from([]),
                repeat: false,
            },
        }],
    );
    assert_eq!(px(&empty_img, 16, 16)[3], 0);
    assert!(block_on(scope.pop()).is_none());
}

#[test]
fn sdf_and_bitmap_glyphs_render_cleanly() {
    let Some(mut rig) = rig() else { return };

    let small_text = "Hi";
    let small_style = TextStyle {
        size: 18.0,
        ..TextStyle::default()
    };
    let small_layout = rig.fonts.layout(
        small_text,
        &[TextRun {
            range: 0..small_text.len(),
            style: small_style,
        }],
        &LayoutOptions::default(),
    );

    // >= 96 physical px routes through the GPU SDF path in `glyph.wgsl`.
    let big_text = "H";
    let big_style = TextStyle {
        size: 112.0,
        ..TextStyle::default()
    };
    let big_layout = rig.fonts.layout(
        big_text,
        &[TextRun {
            range: 0..big_text.len(),
            style: big_style,
        }],
        &LayoutOptions::default(),
    );

    let scope = rig.device.push_error_scope(wgpu::ErrorFilter::Validation);
    // Include an HDR-bright color (lum > 1.0 before clamp) to cover the `pow()` exponent guard.
    let img = rig.draw(
        200.0,
        200.0,
        Color::TRANSPARENT,
        vec![
            Cmd::Text {
                origin: Point::new(8.0, 8.0),
                layout: small_layout,
                colors: Arc::from([Color::new(2.0, 2.0, 2.0, 1.0)]),
            },
            Cmd::Text {
                origin: Point::new(8.0, 40.0),
                layout: big_layout,
                colors: Arc::from([Color::new(0.1, 0.2, 0.9, 1.0)]),
            },
        ],
    );
    let err = block_on(scope.pop());
    assert!(err.is_none(), "glyph render validation error: {err:?}");

    // Count lit pixels in the bitmap region (y < 36) and SDF region (y >= 40).
    let img_ref = &img;
    let bitmap_lit = (0..36u32)
        .flat_map(|y| (0..200u32).map(move |x| px(img_ref, x, y)))
        .filter(|p| p[3] > 64)
        .count();
    let sdf_lit = (40..200u32)
        .flat_map(|y| (0..200u32).map(move |x| px(img_ref, x, y)))
        .filter(|p| p[3] > 64)
        .count();

    assert!(
        bitmap_lit > 10,
        "bitmap glyphs rendered too few pixels: {bitmap_lit}"
    );
    assert!(
        sdf_lit > 100,
        "SDF glyph rendered too few pixels: {sdf_lit}"
    );
}

#[test]
fn wide_color_and_rounded_clip_render_safely() {
    let Some(mut rig) = rig() else { return };
    rig.renderer.set_output_space(OutputSpace::DisplayP3);

    // Negative / extended sRGB channel exercises `srgb_to_linear` / `linear_to_srgb` pow guards.
    let img = rig.draw(
        48.0,
        48.0,
        Color::TRANSPARENT,
        vec![
            Cmd::PushClip {
                rect: Rect::new(4.0, 4.0, 40.0, 40.0),
                radii: Radii::all(6.0),
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 48.0, 48.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(Color::new(-0.1, 0.5, 1.1, 1.0)),
            },
            Cmd::PopClip,
        ],
    );

    assert_eq!(px(&img, 0, 0)[3], 0, "outside clip should stay transparent");
    assert_eq!(px(&img, 24, 24)[3], 255, "inside clip should be opaque");
}
