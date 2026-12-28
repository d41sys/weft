//! Headless GPU verification for empty-clip subtree skipping and root opaque occluder culling.

#![forbid(unsafe_code)]
#![cfg(not(target_family = "wasm"))]

use std::pin::pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use weft_base::{BlendMode, Color, Edges, Filter, Point, Projective, Radii, Rect, Size, Transform};
use weft_gfx::{
    BorderKind, Cmd, DisplayList, FillRule, FrameStats, GradientStop, Layer, Paint, Path, PathFill,
    Renderer, RgbaImage,
};
use weft_text::{FontSystem, LayoutOptions, TextLayout, TextRun, TextStyle};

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
    fn draw(&mut self, list: &DisplayList) -> (RgbaImage, FrameStats) {
        let img = self
            .renderer
            .render_to_image(self.device, self.queue, &mut self.fonts, list);
        (img, self.renderer.last_stats())
    }

    fn text(&mut self, s: &str, size: f32) -> Arc<TextLayout> {
        self.fonts.layout(
            s,
            &[TextRun {
                range: 0..s.len(),
                style: TextStyle {
                    size,
                    ..TextStyle::default()
                },
            }],
            &LayoutOptions::default(),
        )
    }
}

/// Appends a zero-opacity layer carrying a backdrop filter. Because `opacity == 0.0`,
/// `push_layer` returns `false` without altering a single pixel, while `find_opaque_occluder`
/// sees the trailing backdrop filter and disables occluder culling — yielding an exact unculled
/// reference frame.
fn disable_occluder_cull(cmds: &mut Vec<Cmd>) {
    cmds.push(Cmd::PushLayer(Layer {
        id: 0xfeed_face,
        bounds: Rect::new(0.0, 0.0, 1.0, 1.0),
        radii: Radii::ZERO,
        opacity: 0.0,
        transform: Projective::IDENTITY,
        blend: BlendMode::Normal,
        filters: Vec::new(),
        effect: None,
        backdrop: vec![Filter::Blur(1.0)],
    }));
    cmds.push(Cmd::PopLayer);
}

fn max_diff(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len(), "pixel buffer length mismatch");
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| x.abs_diff(y))
        .max()
        .unwrap_or(0)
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

fn read_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    tex: &wgpu::Texture,
    w: u32,
    h: u32,
) -> Vec<u8> {
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let size = u64::from(row) * u64::from(h);
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("overdraw_cull readback"),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("overdraw_cull readback"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));

    let slice = buf.slice(..size);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU poll while reading back target texture");
    let mapped = slice.get_mapped_range().expect("mapped readback buffer");
    let row_bytes = (w * 4) as usize;
    let mut out = Vec::with_capacity(row_bytes * h as usize);
    for y in 0..h as usize {
        let start = y * row as usize;
        out.extend_from_slice(&mapped[start..start + row_bytes]);
    }
    drop(mapped);
    buf.unmap();
    out
}

fn target_texture(device: &wgpu::Device, w: u32, h: u32) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("overdraw_cull target"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn triangle_path(x: f32, y: f32, size: f32) -> Arc<Path> {
    let mut p = Path::new();
    p.move_to(Point::new(x, y));
    p.line_to(Point::new(x + size, y));
    p.line_to(Point::new(x + size * 0.5, y + size));
    p.close();
    Arc::new(p)
}

fn heavy_background(bg_text: Arc<TextLayout>, w: f32, h: f32) -> Vec<Cmd> {
    let stops: Arc<[GradientStop]> = Arc::from([
        GradientStop {
            offset: 0.0,
            color: Color::new(0.95, 0.15, 0.25, 1.0),
        },
        GradientStop {
            offset: 1.0,
            color: Color::new(0.10, 0.25, 0.90, 1.0),
        },
    ]);
    vec![
        Cmd::Rect {
            rect: Rect::new(0.0, 0.0, w, h),
            radii: Radii::ZERO,
            paint: Paint::Linear {
                start: Point::new(0.0, 0.0),
                end: Point::new(w, h),
                stops,
                repeat: false,
            },
        },
        Cmd::Shadow {
            rect: Rect::new(16.0, 16.0, 80.0, 60.0),
            radii: Radii::all(8.0),
            offset: Point::new(4.0, 6.0),
            blur: 10.0,
            spread: 2.0,
            color: Color::new(0.0, 0.0, 0.0, 0.5),
            inset: false,
        },
        Cmd::Border {
            rect: Rect::new(16.0, 16.0, 80.0, 60.0),
            radii: Radii::all(8.0),
            widths: Edges::all(2.0),
            colors: Edges::all(Color::new(1.0, 0.9, 0.2, 1.0)),
            kind: BorderKind::Solid,
        },
        Cmd::Text {
            origin: Point::new(12.0, 24.0),
            layout: bg_text,
            colors: Arc::from([Color::WHITE]),
        },
        Cmd::Path {
            path: triangle_path(40.0, 70.0, 50.0),
            transform: Transform::IDENTITY,
            fill: Some(PathFill {
                paint: Paint::Solid(Color::new(0.2, 0.9, 0.4, 1.0)),
                rule: FillRule::NonZero,
            }),
            stroke: None,
        },
    ]
}

#[test]
fn full_viewport_occluder_pixel_identity_and_draw_reduction() {
    let Some(mut rig) = rig() else { return };
    let bg_text = rig.text("Hidden Background Glyphs", 16.0);
    let fg_text = rig.text("Top", 16.0);

    for &scale in &[1.0f32, 2.0] {
        let mut cmds = heavy_background(bg_text.clone(), 160.0, 160.0);
        // Depth-0 opaque panel completely covering the viewport.
        cmds.push(Cmd::Rect {
            rect: Rect::new(0.0, 0.0, 160.0, 160.0),
            radii: Radii::ZERO,
            paint: Paint::Solid(Color::new(0.14, 0.18, 0.24, 1.0)),
        });
        // Foreground shadows, rounded corners, border, and text on top.
        cmds.push(Cmd::Shadow {
            rect: Rect::new(28.0, 28.0, 104.0, 96.0),
            radii: Radii::all(14.0),
            offset: Point::new(0.0, 6.0),
            blur: 12.0,
            spread: 0.0,
            color: Color::new(0.0, 0.0, 0.0, 0.45),
            inset: false,
        });
        cmds.push(Cmd::Rect {
            rect: Rect::new(28.0, 28.0, 104.0, 96.0),
            radii: Radii::all(14.0),
            paint: Paint::Solid(Color::new(0.95, 0.96, 0.98, 1.0)),
        });
        cmds.push(Cmd::Shadow {
            rect: Rect::new(28.0, 28.0, 104.0, 96.0),
            radii: Radii::all(14.0),
            offset: Point::new(0.0, 2.0),
            blur: 6.0,
            spread: 0.0,
            color: Color::new(0.0, 0.0, 0.0, 0.2),
            inset: true,
        });
        cmds.push(Cmd::Border {
            rect: Rect::new(28.0, 28.0, 104.0, 96.0),
            radii: Radii::all(14.0),
            widths: Edges::all(1.5),
            colors: Edges::all(Color::new(0.3, 0.5, 0.9, 1.0)),
            kind: BorderKind::Solid,
        });
        cmds.push(Cmd::Text {
            origin: Point::new(48.0, 62.0),
            layout: fg_text.clone(),
            colors: Arc::from([Color::new(0.1, 0.12, 0.16, 1.0)]),
        });

        let mut ref_cmds = cmds.clone();
        disable_occluder_cull(&mut ref_cmds);

        let culled_list = DisplayList {
            cmds,
            clear: Color::new(0.9, 0.1, 0.1, 1.0),
            size: Size::new(160.0, 160.0),
            scale,
        };
        let ref_list = DisplayList {
            cmds: ref_cmds,
            clear: culled_list.clear,
            size: culled_list.size,
            scale,
        };

        let (img_culled, stats_culled) = rig.draw(&culled_list);
        let (img_ref, stats_ref) = rig.draw(&ref_list);

        assert_eq!(
            max_diff(&img_culled.data, &img_ref.data),
            0,
            "scale={scale}: culled output diverged from unculled reference"
        );
        assert!(
            stats_culled.draw_calls < stats_ref.draw_calls,
            "scale={scale}: expected fewer draw calls ({} vs {})",
            stats_culled.draw_calls,
            stats_ref.draw_calls
        );
        assert!(
            stats_culled.glyphs > 0 && stats_culled.glyphs < stats_ref.glyphs,
            "scale={scale}: expected background glyphs culled ({} vs {})",
            stats_culled.glyphs,
            stats_ref.glyphs
        );
    }
}

#[test]
fn partial_damage_occluder_skips_fill_clear_and_matches_pixels() {
    let Some((device, queue)) = shared_device() else {
        eprintln!("no GPU adapter: skipped");
        return;
    };
    let mut fonts = FontSystem::new();
    let bg_text = fonts.layout(
        "Occluded Background Line",
        &[TextRun {
            range: 0..24,
            style: TextStyle {
                size: 16.0,
                ..TextStyle::default()
            },
        }],
        &LayoutOptions::default(),
    );

    let (w, h) = (160u32, 160u32);
    let mut culled = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    let mut reference = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    let (tex_c, view_c) = target_texture(device, w, h);
    let (tex_r, view_r) = target_texture(device, w, h);

    // Build a frame with a rounded-corner full-viewport opaque panel (radii = 16.0) over bright red
    // background + background text, plus an interior badge and a corner badge.
    let make_list = |interior_color: Color, corner_color: Color, unculled: bool| {
        let mut cmds = vec![
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 160.0, 160.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(Color::new(1.0, 0.0, 0.0, 1.0)),
            },
            Cmd::Text {
                origin: Point::new(8.0, 52.0),
                layout: bg_text.clone(),
                colors: Arc::from([Color::WHITE]),
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 160.0, 160.0),
                radii: Radii::all(16.0),
                paint: Paint::Solid(Color::new(0.12, 0.16, 0.22, 1.0)),
            },
            // Interior badge strictly inside the 17 px corner inset.
            Cmd::Rect {
                rect: Rect::new(48.0, 48.0, 48.0, 48.0),
                radii: Radii::all(6.0),
                paint: Paint::Solid(interior_color),
            },
            // Badge near top-left rounded corner.
            Cmd::Rect {
                rect: Rect::new(2.0, 2.0, 12.0, 12.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(corner_color),
            },
        ];
        if unculled {
            disable_occluder_cull(&mut cmds);
        }
        DisplayList {
            cmds,
            clear: Color::new(0.0, 0.0, 1.0, 1.0),
            size: Size::new(w as f32, h as f32),
            scale: 1.0,
        }
    };

    // Frame 1: full redraw.
    let f1_c = make_list(
        Color::new(0.2, 0.7, 0.4, 1.0),
        Color::new(0.9, 0.8, 0.1, 1.0),
        false,
    );
    let f1_r = make_list(
        Color::new(0.2, 0.7, 0.4, 1.0),
        Color::new(0.9, 0.8, 0.1, 1.0),
        true,
    );
    culled.render(device, queue, &mut fonts, &f1_c, &view_c, w, h);
    reference.render(device, queue, &mut fonts, &f1_r, &view_r, w, h);
    let px1_c = read_texture(device, queue, &tex_c, w, h);
    let px1_r = read_texture(device, queue, &tex_r, w, h);
    assert_eq!(max_diff(&px1_c, &px1_r), 0, "frame 1 mismatch");

    // Frame 2: partial damage strictly inside the rounded panel's opaque interior.
    // Must skip Pipe::Fill damage clear AND background text/rect!
    let f2_c = make_list(
        Color::new(0.9, 0.4, 0.15, 1.0),
        Color::new(0.9, 0.8, 0.1, 1.0),
        false,
    );
    let f2_r = make_list(
        Color::new(0.9, 0.4, 0.15, 1.0),
        Color::new(0.9, 0.8, 0.1, 1.0),
        true,
    );
    let s2_c = culled.render(device, queue, &mut fonts, &f2_c, &view_c, w, h);
    let s2_r = reference.render(device, queue, &mut fonts, &f2_r, &view_r, w, h);
    let px2_c = read_texture(device, queue, &tex_c, w, h);
    let px2_r = read_texture(device, queue, &tex_r, w, h);

    assert_eq!(
        max_diff(&px2_c, &px2_r),
        0,
        "frame 2 partial-damage mismatch"
    );
    assert_eq!(s2_c.damage_rects, 1);
    assert!(
        s2_c.draw_calls < s2_r.draw_calls,
        "expected partial-damage occluder to skip Pipe::Fill + background ({} vs {})",
        s2_c.draw_calls,
        s2_r.draw_calls
    );
    assert_eq!(
        s2_c.glyphs, 0,
        "background glyphs should be skipped on partial damage"
    );
    assert!(
        s2_r.glyphs > 0,
        "reference should draw background glyphs intersecting partial damage"
    );

    // Frame 3: partial damage touching the top-left rounded corner must NOT over-cull the red
    // corner background!
    let f3_c = make_list(
        Color::new(0.9, 0.4, 0.15, 1.0),
        Color::new(0.2, 0.9, 0.9, 1.0),
        false,
    );
    let f3_r = make_list(
        Color::new(0.9, 0.4, 0.15, 1.0),
        Color::new(0.2, 0.9, 0.9, 1.0),
        true,
    );
    culled.render(device, queue, &mut fonts, &f3_c, &view_c, w, h);
    reference.render(device, queue, &mut fonts, &f3_r, &view_r, w, h);
    let px3_c = read_texture(device, queue, &tex_c, w, h);
    let px3_r = read_texture(device, queue, &tex_r, w, h);
    assert_eq!(
        max_diff(&px3_c, &px3_r),
        0,
        "frame 3 rounded-corner partial-damage mismatch"
    );
    // Pixel (0, 0) outside the rounded corner and badge must remain bright red.
    assert_eq!(&px3_c[0..4], &[255, 0, 0, 255]);
}

#[test]
fn empty_clip_subtree_skips_nested_clips_layers_path_clips_and_text() {
    let Some(mut rig) = rig() else { return };
    let hidden_text = rig.text("Offscreen Subtree Glyphs", 18.0);

    let bg = Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 120.0, 120.0),
        radii: Radii::ZERO,
        paint: Paint::Solid(Color::new(0.15, 0.25, 0.35, 1.0)),
    };
    let fg = Cmd::Rect {
        rect: Rect::new(24.0, 24.0, 72.0, 72.0),
        radii: Radii::all(10.0),
        paint: Paint::Solid(Color::new(0.85, 0.55, 0.20, 1.0)),
    };

    let mut cmds = vec![
        bg.clone(),
        // Offscreen clip subtree with nested clips, layers (with filters & backdrop), path clips,
        // text, shadows, and borders.
        Cmd::PushClip {
            rect: Rect::new(240.0, 240.0, 80.0, 80.0),
            radii: Radii::all(6.0),
        },
        Cmd::PushLayer(Layer {
            id: 42,
            bounds: Rect::new(240.0, 240.0, 80.0, 80.0),
            radii: Radii::all(6.0),
            opacity: 0.75,
            transform: Projective::IDENTITY,
            blend: BlendMode::Normal,
            filters: vec![Filter::Blur(4.0)],
            effect: None,
            backdrop: vec![Filter::Blur(6.0)],
        }),
        Cmd::PushClip {
            rect: Rect::new(250.0, 250.0, 40.0, 40.0),
            radii: Radii::ZERO,
        },
        Cmd::PushPathClip {
            path: triangle_path(250.0, 250.0, 40.0),
            transform: Transform::IDENTITY,
            rule: FillRule::NonZero,
            invert: false,
        },
        Cmd::Text {
            origin: Point::new(252.0, 252.0),
            layout: hidden_text.clone(),
            colors: Arc::from([Color::WHITE]),
        },
        Cmd::Shadow {
            rect: Rect::new(252.0, 252.0, 30.0, 30.0),
            radii: Radii::all(4.0),
            offset: Point::new(2.0, 2.0),
            blur: 8.0,
            spread: 2.0,
            color: Color::BLACK,
            inset: false,
        },
        Cmd::PopPathClip,
        Cmd::PopClip,
        Cmd::PopLayer,
        Cmd::PopClip,
        // Disjoint nested clip (outer clip is [0..60), inner clip is [80..120) -> empty!).
        Cmd::PushClip {
            rect: Rect::new(0.0, 0.0, 60.0, 60.0),
            radii: Radii::ZERO,
        },
        Cmd::PushClip {
            rect: Rect::new(80.0, 80.0, 40.0, 40.0),
            radii: Radii::ZERO,
        },
        Cmd::Text {
            origin: Point::new(82.0, 82.0),
            layout: hidden_text,
            colors: Arc::from([Color::WHITE]),
        },
        Cmd::Rect {
            rect: Rect::new(80.0, 80.0, 40.0, 40.0),
            radii: Radii::ZERO,
            paint: Paint::Solid(Color::WHITE),
        },
        Cmd::PopClip,
        Cmd::PopClip,
        fg.clone(),
    ];

    let list_with_clipped = DisplayList {
        cmds: std::mem::take(&mut cmds),
        clear: Color::BLACK,
        size: Size::new(120.0, 120.0),
        scale: 1.0,
    };
    let list_ground_truth = DisplayList {
        cmds: vec![bg, fg],
        clear: Color::BLACK,
        size: Size::new(120.0, 120.0),
        scale: 1.0,
    };

    let (img_culled, stats_culled) = rig.draw(&list_with_clipped);
    let (img_ref, stats_ref) = rig.draw(&list_ground_truth);

    assert_eq!(max_diff(&img_culled.data, &img_ref.data), 0);
    assert_eq!(stats_culled.glyphs, 0);
    assert_eq!(stats_culled.draw_calls, stats_ref.draw_calls);
}

#[test]
fn negative_cases_never_over_cull() {
    let Some(mut rig) = rig() else { return };
    let red = Color::new(1.0, 0.0, 0.0, 1.0);
    let blue = Color::new(0.1, 0.2, 0.8, 1.0);

    // 1. Rounded-corner full-viewport rect (radii = 16.0) must preserve exposed red corners.
    {
        let cmds = vec![
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 120.0, 120.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 120.0, 120.0),
                radii: Radii::all(16.0),
                paint: Paint::Solid(blue),
            },
        ];
        let mut ref_cmds = cmds.clone();
        disable_occluder_cull(&mut ref_cmds);
        let (img, _) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(120.0, 120.0),
            scale: 1.0,
        });
        let (ref_img, _) = rig.draw(&DisplayList {
            cmds: ref_cmds,
            clear: Color::BLACK,
            size: Size::new(120.0, 120.0),
            scale: 1.0,
        });
        assert_eq!(max_diff(&img.data, &ref_img.data), 0);
        assert_eq!(
            px(&img, 1, 1),
            [255, 0, 0, 255],
            "rounded corner exposed background was over-culled"
        );
    }

    // 2. Nearly-opaque alpha = 0.99 must still blend with the red background.
    {
        let cmds = vec![
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(Color::new(0.0, 0.0, 1.0, 0.99)),
            },
        ];
        let mut ref_cmds = cmds.clone();
        disable_occluder_cull(&mut ref_cmds);
        let (img, _) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(80.0, 80.0),
            scale: 1.0,
        });
        let (ref_img, _) = rig.draw(&DisplayList {
            cmds: ref_cmds,
            clear: Color::BLACK,
            size: Size::new(80.0, 80.0),
            scale: 1.0,
        });
        assert_eq!(max_diff(&img.data, &ref_img.data), 0);
        assert!(
            px(&img, 40, 40)[0] > 0,
            "alpha=0.99 rect should blend red background"
        );
    }

    // 3. Full-viewport opaque rect inside a smaller PushClip must NOT cull outside the clip.
    {
        let cmds = vec![
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 100.0, 100.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::PushClip {
                rect: Rect::new(0.0, 0.0, 50.0, 100.0),
                radii: Radii::ZERO,
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 100.0, 100.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(blue),
            },
            Cmd::PopClip,
        ];
        let mut ref_cmds = cmds.clone();
        disable_occluder_cull(&mut ref_cmds);
        let (img, _) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(100.0, 100.0),
            scale: 1.0,
        });
        let (ref_img, _) = rig.draw(&DisplayList {
            cmds: ref_cmds,
            clear: Color::BLACK,
            size: Size::new(100.0, 100.0),
            scale: 1.0,
        });
        assert_eq!(max_diff(&img.data, &ref_img.data), 0);
        assert_eq!(px(&img, 75, 50), [255, 0, 0, 255]);
    }

    // 4. Foreground PushLayer with non-empty backdrop blur disables occluder culling cleanly.
    {
        let bg_text = rig.text("Backdrop Check", 16.0);
        let cmds = vec![
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 120.0, 120.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::Text {
                origin: Point::new(8.0, 8.0),
                layout: bg_text,
                colors: Arc::from([Color::WHITE]),
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 120.0, 120.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(blue),
            },
            Cmd::PushLayer(Layer {
                id: 99,
                bounds: Rect::new(20.0, 20.0, 80.0, 80.0),
                radii: Radii::all(8.0),
                opacity: 0.85,
                transform: Projective::IDENTITY,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: vec![Filter::Blur(8.0)],
            }),
            Cmd::Rect {
                rect: Rect::new(20.0, 20.0, 80.0, 80.0),
                radii: Radii::all(8.0),
                paint: Paint::Solid(Color::new(1.0, 1.0, 1.0, 0.25)),
            },
            Cmd::PopLayer,
        ];
        let mut ref_cmds = cmds.clone();
        disable_occluder_cull(&mut ref_cmds);
        let (img, stats) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(120.0, 120.0),
            scale: 1.0,
        });
        let (ref_img, _) = rig.draw(&DisplayList {
            cmds: ref_cmds,
            clear: Color::BLACK,
            size: Size::new(120.0, 120.0),
            scale: 1.0,
        });
        assert_eq!(max_diff(&img.data, &ref_img.data), 0);
        assert!(
            stats.glyphs > 0,
            "foreground backdrop blur should disable occluder culling"
        );
    }

    // 5. Partial-damage frame 2 with a foreground backdrop blur sampling outside the damage box
    //    must keep pixel identity with the unculled reference.
    {
        let (w, h) = (120u32, 120u32);
        let mut culled = Renderer::new(rig.device, rig.queue, wgpu::TextureFormat::Rgba8Unorm);
        let mut reference = Renderer::new(rig.device, rig.queue, wgpu::TextureFormat::Rgba8Unorm);
        let (tex_c, view_c) = target_texture(rig.device, w, h);
        let (tex_r, view_r) = target_texture(rig.device, w, h);

        let make_backdrop_frame = |badge_color: Color, unculled: bool| {
            let mut cmds = vec![
                // Striped background outside the small opaque center card.
                Cmd::Rect {
                    rect: Rect::new(0.0, 0.0, 60.0, 120.0),
                    radii: Radii::ZERO,
                    paint: Paint::Solid(red),
                },
                Cmd::Rect {
                    rect: Rect::new(60.0, 0.0, 60.0, 120.0),
                    radii: Radii::ZERO,
                    paint: Paint::Solid(Color::new(0.0, 1.0, 0.0, 1.0)),
                },
                // Small opaque rect covering only the partial-damage region [40..80), NOT the
                // full backdrop blur reach!
                Cmd::Rect {
                    rect: Rect::new(36.0, 36.0, 48.0, 48.0),
                    radii: Radii::ZERO,
                    paint: Paint::Solid(blue),
                },
                Cmd::PushLayer(Layer {
                    id: 101,
                    bounds: Rect::new(30.0, 30.0, 60.0, 60.0),
                    radii: Radii::ZERO,
                    opacity: 0.9,
                    transform: Projective::IDENTITY,
                    blend: BlendMode::Normal,
                    filters: Vec::new(),
                    effect: None,
                    backdrop: vec![Filter::Blur(8.0)],
                }),
                Cmd::Rect {
                    rect: Rect::new(44.0, 44.0, 32.0, 32.0),
                    radii: Radii::ZERO,
                    paint: Paint::Solid(badge_color),
                },
                Cmd::PopLayer,
            ];
            if unculled {
                disable_occluder_cull(&mut cmds);
            }
            DisplayList {
                cmds,
                clear: Color::BLACK,
                size: Size::new(w as f32, h as f32),
                scale: 1.0,
            }
        };

        let f1_c = make_backdrop_frame(Color::new(1.0, 1.0, 1.0, 0.2), false);
        let f1_r = make_backdrop_frame(Color::new(1.0, 1.0, 1.0, 0.2), true);
        culled.render(rig.device, rig.queue, &mut rig.fonts, &f1_c, &view_c, w, h);
        reference.render(rig.device, rig.queue, &mut rig.fonts, &f1_r, &view_r, w, h);

        let f2_c = make_backdrop_frame(Color::new(0.9, 0.8, 0.2, 0.4), false);
        let f2_r = make_backdrop_frame(Color::new(0.9, 0.8, 0.2, 0.4), true);
        culled.render(rig.device, rig.queue, &mut rig.fonts, &f2_c, &view_c, w, h);
        reference.render(rig.device, rig.queue, &mut rig.fonts, &f2_r, &view_r, w, h);

        let px_c = read_texture(rig.device, rig.queue, &tex_c, w, h);
        let px_r = read_texture(rig.device, rig.queue, &tex_r, w, h);
        assert_eq!(
            max_diff(&px_c, &px_r),
            0,
            "partial-damage backdrop blur frame diverged"
        );
    }
}

#[test]
fn unbalanced_interleaved_and_non_finite_inputs_are_safe() {
    let Some(mut rig) = rig() else { return };
    let red = Color::new(1.0, 0.0, 0.0, 1.0);
    let green = Color::new(0.0, 1.0, 0.0, 1.0);
    let blue = Color::new(0.0, 0.0, 1.0, 1.0);

    // 1. Unclosed PushClip before a full-viewport opaque rect: forward scan must NOT treat the
    //    clipped rect as depth-0 occluder!
    {
        let cmds = vec![
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::PushClip {
                rect: Rect::new(0.0, 0.0, 40.0, 80.0),
                radii: Radii::ZERO,
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(blue),
            },
        ];
        let (img, _) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(80.0, 80.0),
            scale: 1.0,
        });
        assert_eq!(px(&img, 20, 40), [0, 0, 255, 255]);
        assert_eq!(
            px(&img, 60, 40),
            [255, 0, 0, 255],
            "unclosed PushClip must not allow occluder culling of right half"
        );
    }

    // 2. Interleaved PushClip -> PushLayer -> PopClip -> PopLayer -> full opaque rect:
    //    on the root frame the outer clip is still active, so right half must stay red!
    {
        let cmds = vec![
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::PushClip {
                rect: Rect::new(0.0, 0.0, 40.0, 80.0),
                radii: Radii::ZERO,
            },
            Cmd::PushLayer(Layer {
                id: 7,
                bounds: Rect::new(0.0, 0.0, 40.0, 80.0),
                radii: Radii::ZERO,
                opacity: 0.5,
                transform: Projective::IDENTITY,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }),
            Cmd::PopClip,
            Cmd::PopLayer,
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(blue),
            },
        ];
        let (img, _) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(80.0, 80.0),
            scale: 1.0,
        });
        assert_eq!(px(&img, 60, 40), [255, 0, 0, 255]);
    }

    // 3. Interleaved PopLayer inside an empty PushClip must abort skipping so PopLayer executes
    //    and the subsequent rect draws cleanly on the root frame.
    {
        let cmds = vec![
            Cmd::PushLayer(Layer {
                id: 8,
                bounds: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                opacity: 0.5,
                transform: Projective::IDENTITY,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }),
            Cmd::PushClip {
                rect: Rect::new(200.0, 200.0, 20.0, 20.0),
                radii: Radii::ZERO,
            },
            Cmd::PopLayer,
            Cmd::PopClip,
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(green),
            },
        ];
        let (img, _) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(80.0, 80.0),
            scale: 1.0,
        });
        assert_eq!(px(&img, 40, 40), [0, 255, 0, 255]);
    }

    // 4. Unclosed PushClip inside a nested layer under an empty PushClip: the outer clip closes
    //    at the first PopClip after PopLayer, so the rect that follows MUST render!
    {
        let cmds = vec![
            Cmd::PushClip {
                rect: Rect::new(200.0, 200.0, 20.0, 20.0),
                radii: Radii::ZERO,
            },
            Cmd::PushLayer(Layer {
                id: 9,
                bounds: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                opacity: 0.5,
                transform: Projective::IDENTITY,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }),
            Cmd::PushClip {
                rect: Rect::new(0.0, 0.0, 10.0, 10.0),
                radii: Radii::ZERO,
            },
            Cmd::PopLayer,
            Cmd::PopClip,
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 80.0, 80.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(green),
            },
            Cmd::PopClip,
        ];
        let (img, _) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(80.0, 80.0),
            scale: 1.0,
        });
        assert_eq!(px(&img, 40, 40), [0, 255, 0, 255]);
    }

    // 5. NaN / INFINITY / extreme coordinates must never panic or trigger wgpu validation errors.
    {
        let scope = rig.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let cmds = vec![
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 64.0, 64.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::Rect {
                rect: Rect::new(f32::NAN, 0.0, 64.0, 64.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(blue),
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, f32::INFINITY, 64.0),
                radii: Radii::all(f32::NAN),
                paint: Paint::Solid(Color::new(0.0, 1.0, 0.0, f32::INFINITY)),
            },
            Cmd::Rect {
                rect: Rect::new(f32::NEG_INFINITY, 0.0, 1e9, 1e9),
                radii: Radii::ZERO,
                paint: Paint::Solid(blue),
            },
            Cmd::PushClip {
                rect: Rect::new(f32::NAN, 0.0, 10.0, 10.0),
                radii: Radii::all(f32::INFINITY),
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 64.0, 64.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(green),
            },
            Cmd::PopClip,
        ];
        let (img, _) = rig.draw(&DisplayList {
            cmds,
            clear: Color::BLACK,
            size: Size::new(64.0, 64.0),
            scale: 1.0,
        });
        let err = block_on(scope.pop());
        assert!(err.is_none(), "wgpu validation error: {err:?}");
        assert_eq!(px(&img, 32, 32), [255, 0, 0, 255]);
    }
}
