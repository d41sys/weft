//! GPU path-mask atlas, canonical scissor-independent keying, instanced batching, and path-clip
//! regression tests.

#![forbid(unsafe_code)]
#![cfg(not(target_family = "wasm"))]

use std::pin::pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use weft_base::{Color, Point, Radii, Rect, Size, Transform};
use weft_gfx::{
    Cmd, DisplayList, FillRule, FrameStats, Paint, Path, PathFill, PathStroke, Renderer, RgbaImage,
    Stroke,
};
use weft_text::FontSystem;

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
    fn draw_image(
        &mut self,
        w: f32,
        h: f32,
        clear: Color,
        cmds: Vec<Cmd>,
    ) -> (RgbaImage, FrameStats) {
        let list = DisplayList {
            cmds,
            clear,
            size: Size::new(w, h),
            scale: 1.0,
        };
        let img = self
            .renderer
            .render_to_image(self.device, self.queue, &mut self.fonts, &list);
        let stats = self.renderer.last_stats();
        (img, stats)
    }

    fn make_target(&self, w: u32, h: u32) -> (wgpu::Texture, wgpu::TextureView) {
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("path mask atlas test target"),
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

    fn read_target(&self, tex: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let size = u64::from(row) * u64::from(h);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("path mask atlas readback"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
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
        self.queue.submit(Some(encoder.finish()));
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU poll");
        let mapped = buf.slice(..).get_mapped_range().expect("mapped readback");
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize {
            let start = y * row as usize;
            out.extend_from_slice(&mapped[start..start + (w * 4) as usize]);
        }
        drop(mapped);
        buf.unmap();
        out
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

fn diamond(size: f32) -> Path {
    let half = size * 0.5;
    let mut p = Path::new();
    p.move_to(Point::new(half, 0.0))
        .line_to(Point::new(size, half))
        .line_to(Point::new(half, size))
        .line_to(Point::new(0.0, half))
        .close();
    p
}

fn polygon(sides: usize, radius: f32) -> Path {
    let mut p = Path::new();
    for i in 0..sides {
        let a = std::f32::consts::TAU * (i as f32) / (sides as f32);
        let pt = Point::new(radius + radius * a.cos(), radius + radius * a.sin());
        if i == 0 {
            p.move_to(pt);
        } else {
            p.line_to(pt);
        }
    }
    p.close();
    p
}

fn filled_path(path: Arc<Path>, x: f32, y: f32, color: Color) -> Cmd {
    Cmd::Path {
        path,
        transform: Transform::translate(x, y),
        fill: Some(PathFill {
            paint: Paint::Solid(color),
            rule: FillRule::NonZero,
        }),
        stroke: None,
    }
}

#[test]
fn partial_damage_scissor_shift_reuses_canonical_mask_with_zero_rerasterizations() {
    let Some(mut rig) = rig() else { return };
    let (w, h) = (256u32, 256u32);
    let (tex, view) = rig.make_target(w, h);

    let icons = [
        Arc::new(diamond(32.0)),
        Arc::new(polygon(5, 16.0)),
        Arc::new(polygon(6, 16.0)),
        Arc::new(Path::circle(Point::new(16.0, 16.0), 15.0)),
    ];

    let build_list = |badge_color: Color| DisplayList {
        cmds: vec![
            filled_path(
                Arc::clone(&icons[0]),
                20.0,
                20.0,
                Color::new(0.9, 0.2, 0.2, 1.0),
            ),
            filled_path(
                Arc::clone(&icons[1]),
                80.0,
                20.0,
                Color::new(0.2, 0.7, 0.3, 1.0),
            ),
            filled_path(
                Arc::clone(&icons[2]),
                140.0,
                20.0,
                Color::new(0.2, 0.3, 0.9, 1.0),
            ),
            filled_path(
                Arc::clone(&icons[3]),
                200.0,
                20.0,
                Color::new(0.8, 0.5, 0.1, 1.0),
            ),
            // Small badge overlapping the right half of icon 1: changing it forces a partial
            // damage scissor that slices straight across icon 1.
            Cmd::Rect {
                rect: Rect::new(96.0, 24.0, 24.0, 24.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(badge_color),
            },
        ],
        clear: Color::WHITE,
        size: Size::new(w as f32, h as f32),
        scale: 1.0,
    };

    // Frame 1: full redraw populates the mask atlas with 4 masks on 1 page.
    let list1 = build_list(Color::new(0.1, 0.1, 0.1, 1.0));
    rig.renderer
        .render(rig.device, rig.queue, &mut rig.fonts, &list1, &view, w, h);
    let stats1 = rig.renderer.mask_cache_stats();
    assert_eq!(stats1.atlas_pages, 1, "{stats1:?}");
    assert_eq!(stats1.atlas_masks, 4, "{stats1:?}");
    assert_eq!(stats1.standalone_masks, 0, "{stats1:?}");
    assert_eq!(stats1.rasterizations, 4, "{stats1:?}");

    // Frame 2: partial damage rect slicing icon 1 must reuse the cached mask with 0 misses.
    let list2 = build_list(Color::new(0.1, 0.6, 0.9, 1.0));
    let frame2 = rig
        .renderer
        .render(rig.device, rig.queue, &mut rig.fonts, &list2, &view, w, h);
    let dmg = frame2.damage.expect("partial damage expected");
    assert!(
        dmg.w < w as f32 && dmg.h < h as f32,
        "expected partial damage rect smaller than viewport, got {dmg:?}"
    );
    let stats2 = rig.renderer.mask_cache_stats();
    assert_eq!(
        stats2.rasterizations, 4,
        "partial-damage scissor shift must hit existing mask cache (0 re-rasterizations): {stats2:?}"
    );

    // Retained partial-damage output must match a fresh full render byte-for-byte.
    let shown = rig.read_target(&tex, w, h);
    let expected = rig
        .renderer
        .render_to_image(rig.device, rig.queue, &mut rig.fonts, &list2);
    assert_eq!(shown, expected.data);
    assert_eq!(
        rig.renderer.mask_cache_stats().rasterizations,
        4,
        "full render of the same paths must also hit the cache"
    );
}

#[test]
fn clipped_path_caches_full_mask_and_reveals_other_half_without_rerasterizing() {
    let Some(mut rig) = rig() else { return };
    let path = Arc::new(Path::rect(Rect::new(0.0, 0.0, 40.0, 40.0)));
    let red = Color::new(1.0, 0.0, 0.0, 1.0);

    // Frame 1: clip away the right half of the 40×40 path.
    let (img1, _) = rig.draw_image(
        100.0,
        100.0,
        Color::TRANSPARENT,
        vec![
            Cmd::PushClip {
                rect: Rect::new(20.0, 20.0, 20.0, 40.0),
                radii: Radii::ZERO,
            },
            filled_path(Arc::clone(&path), 20.0, 20.0, red),
            Cmd::PopClip,
        ],
    );
    assert_eq!(px(&img1, 25, 40), [255, 0, 0, 255], "left half visible");
    assert_eq!(px(&img1, 50, 40), [0, 0, 0, 0], "right half clipped");
    assert_eq!(rig.renderer.mask_cache_stats().rasterizations, 1);

    // Frame 2: remove the clip so the right half is revealed. Must hit the cached full mask
    // with 0 re-rasterizations AND render the right half accurately.
    let (img2, _) = rig.draw_image(
        100.0,
        100.0,
        Color::TRANSPARENT,
        vec![filled_path(path, 20.0, 20.0, red)],
    );
    assert_eq!(
        rig.renderer.mask_cache_stats().rasterizations,
        1,
        "revealing the previously clipped half must hit the canonical mask cache"
    );
    assert_eq!(px(&img2, 25, 40), [255, 0, 0, 255]);
    assert_eq!(
        px(&img2, 50, 40),
        [255, 0, 0, 255],
        "right half must not be missing from a scissor-clipped half-mask"
    );
}

#[test]
fn multiple_small_vector_icons_pack_onto_one_atlas_page_and_batch_into_one_draw_call() {
    let Some(mut rig) = rig() else { return };

    // 16 distinct small vector paths arranged on a 4×4 grid (each <= 32×32 px).
    let mut cmds = Vec::with_capacity(16);
    let mut centers = Vec::with_capacity(16);
    for idx in 0..16usize {
        let col = (idx % 4) as f32;
        let row = (idx / 4) as f32;
        let x = 16.0 + col * 60.0;
        let y = 16.0 + row * 60.0;
        let r = 10.0 + (idx % 5) as f32 * 1.5;
        let shape = Arc::new(polygon(3 + (idx % 6), r));
        let color = Color::new(
            0.2 + 0.04 * idx as f32,
            0.8 - 0.03 * idx as f32,
            0.3 + 0.03 * (idx % 5) as f32,
            1.0,
        );
        cmds.push(filled_path(shape, x, y, color));
        centers.push(((x + r) as u32, (y + r) as u32, x as u32, y as u32));
    }

    let (img, stats) = rig.draw_image(256.0, 256.0, Color::TRANSPARENT, cmds);
    let cache = rig.renderer.mask_cache_stats();
    assert_eq!(
        stats.draw_calls, 1,
        "16 consecutive small vector icons on 1 atlas page must collapse into 1 draw call, got {stats:?}"
    );
    assert_eq!(cache.atlas_pages, 1, "{cache:?}");
    assert_eq!(cache.atlas_masks, 16, "{cache:?}");
    assert_eq!(cache.standalone_masks, 0, "{cache:?}");
    assert_eq!(cache.rasterizations, 16, "{cache:?}");

    // Every icon center is opaque, and a 2 px margin outside its top-left corner is transparent
    // (confirming no atlas gutter bleed between neighboring entries).
    for (cx, cy, x0, y0) in centers {
        assert_eq!(px(&img, cx, cy)[3], 255, "icon center ({cx}, {cy}) missing");
        assert_eq!(
            px(&img, x0 - 2, y0 - 2)[3],
            0,
            "unexpected bleed outside icon at ({}, {})",
            x0 - 2,
            y0 - 2
        );
    }

    // Repeated identical icons at integer-shifted positions share ONE canonical mask and 1 draw call.
    let shared_icon = Arc::new(Path::rounded_rect(
        Rect::new(0.0, 0.0, 20.0, 20.0),
        Radii::all(4.0),
    ));
    let before = rig.renderer.mask_cache_stats().rasterizations;
    let repeated: Vec<Cmd> = (0..10)
        .map(|i| {
            filled_path(
                Arc::clone(&shared_icon),
                8.0 + i as f32 * 24.0,
                100.0,
                Color::new(0.1, 0.4, 0.9, 1.0),
            )
        })
        .collect();
    let (rep_img, rep_stats) = rig.draw_image(256.0, 140.0, Color::TRANSPARENT, repeated);
    assert_eq!(rep_stats.draw_calls, 1, "{rep_stats:?}");
    assert_eq!(
        rig.renderer.mask_cache_stats().rasterizations,
        before + 1,
        "10 integer-shifted copies of one icon must rasterize only once"
    );
    for i in 0..10u32 {
        assert_eq!(px(&rep_img, 18 + i * 24, 110)[3], 255);
    }
}

#[test]
fn path_clip_normal_inverted_and_partially_scissored_with_atlas_mask() {
    let Some(mut rig) = rig() else { return };
    let clip_path = Arc::new(diamond(48.0));
    let red = Color::new(1.0, 0.0, 0.0, 1.0);
    let blue = Color::new(0.0, 0.0, 1.0, 1.0);

    // Normal path clip (`invert = false`): paints only inside the diamond at (32, 32).
    let (normal, _) = rig.draw_image(
        128.0,
        128.0,
        Color::TRANSPARENT,
        vec![
            Cmd::PushPathClip {
                path: Arc::clone(&clip_path),
                transform: Transform::translate(32.0, 32.0),
                rule: FillRule::NonZero,
                invert: false,
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 128.0, 128.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::PopPathClip,
        ],
    );
    assert_eq!(
        px(&normal, 56, 56),
        [255, 0, 0, 255],
        "center inside diamond"
    );
    assert_eq!(px(&normal, 33, 33), [0, 0, 0, 0], "corner outside diamond");
    assert_eq!(px(&normal, 10, 10), [0, 0, 0, 0], "far outside diamond");
    let stats = rig.renderer.mask_cache_stats();
    assert_eq!(stats.atlas_pages, 1, "{stats:?}");
    assert_eq!(stats.standalone_masks, 0, "{stats:?}");
    assert_eq!(stats.rasterizations, 1, "{stats:?}");

    // Inverted path clip (`invert = true`): reuses the same canonical atlas mask and cuts a hole.
    let (inverted, _) = rig.draw_image(
        128.0,
        128.0,
        Color::TRANSPARENT,
        vec![
            Cmd::PushPathClip {
                path: Arc::clone(&clip_path),
                transform: Transform::translate(32.0, 32.0),
                rule: FillRule::NonZero,
                invert: true,
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 128.0, 128.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(blue),
            },
            Cmd::PopPathClip,
        ],
    );
    assert_eq!(
        px(&inverted, 56, 56),
        [0, 0, 0, 0],
        "diamond center punched out"
    );
    assert_eq!(
        px(&inverted, 33, 33),
        [0, 0, 255, 255],
        "corner outside diamond kept"
    );
    assert_eq!(
        px(&inverted, 10, 10),
        [0, 0, 255, 255],
        "far outside diamond kept"
    );
    assert_eq!(
        rig.renderer.mask_cache_stats().rasterizations,
        1,
        "inverted path clip must reuse the cached canonical atlas mask"
    );

    // Partially scissored normal path clip: outer PushClip slices the diamond in half.
    let (partial, _) = rig.draw_image(
        128.0,
        128.0,
        Color::TRANSPARENT,
        vec![
            Cmd::PushClip {
                rect: Rect::new(56.0, 0.0, 72.0, 128.0),
                radii: Radii::ZERO,
            },
            Cmd::PushPathClip {
                path: clip_path,
                transform: Transform::translate(32.0, 32.0),
                rule: FillRule::NonZero,
                invert: false,
            },
            Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 128.0, 128.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(red),
            },
            Cmd::PopPathClip,
            Cmd::PopClip,
        ],
    );
    assert_eq!(
        px(&partial, 48, 56),
        [0, 0, 0, 0],
        "left half outside outer clip"
    );
    assert_eq!(
        px(&partial, 64, 56),
        [255, 0, 0, 255],
        "right half inside both clips"
    );
    assert_eq!(
        px(&partial, 79, 33),
        [0, 0, 0, 0],
        "outside diamond inside outer clip"
    );
    assert_eq!(rig.renderer.mask_cache_stats().rasterizations, 1);
}

#[test]
fn oversized_path_falls_back_to_standalone_texture() {
    let Some(mut rig) = rig() else { return };
    let wide = Arc::new(Path::rect(Rect::new(0.0, 0.0, 320.0, 64.0)));
    let green = Color::new(0.0, 0.8, 0.2, 1.0);

    let (img, _) = rig.draw_image(
        360.0,
        100.0,
        Color::TRANSPARENT,
        vec![filled_path(wide, 20.0, 16.0, green)],
    );
    let cache = rig.renderer.mask_cache_stats();
    assert_eq!(cache.atlas_pages, 0, "{cache:?}");
    assert_eq!(cache.atlas_masks, 0, "{cache:?}");
    assert_eq!(cache.standalone_masks, 1, "{cache:?}");
    assert_eq!(cache.bytes, 320 * 64, "{cache:?}");
    assert_eq!(px(&img, 180, 48)[3], 255);
    assert_eq!(px(&img, 10, 48)[3], 0);
}

#[test]
fn subpixel_translation_and_stroked_paths_preserve_exact_aa() {
    let Some(mut rig) = rig() else { return };
    let sq = Arc::new(Path::rect(Rect::new(0.0, 0.0, 16.0, 16.0)));
    let white = Color::WHITE;

    // Two identical squares: one pixel-aligned (10.0), one half-pixel shifted (40.5).
    let (img, stats) = rig.draw_image(
        80.0,
        40.0,
        Color::TRANSPARENT,
        vec![
            filled_path(Arc::clone(&sq), 10.0, 10.0, white),
            filled_path(Arc::clone(&sq), 40.5, 10.0, white),
        ],
    );
    assert_eq!(
        stats.draw_calls, 1,
        "both subpixel variants batch into 1 draw call"
    );
    assert_eq!(
        rig.renderer.mask_cache_stats().rasterizations,
        2,
        "distinct subpixel phases must cache separately to avoid AA shimmer"
    );
    assert_eq!(px(&img, 10, 18)[3], 255, "aligned left edge is solid");
    assert_eq!(px(&img, 26, 18)[3], 0, "aligned right edge ends cleanly");
    let left_half = px(&img, 40, 18)[3];
    let right_half = px(&img, 56, 18)[3];
    assert!(
        (120..=136).contains(&left_half),
        "expected ~128 half-pixel left AA, got {left_half}"
    );
    assert!(
        (120..=136).contains(&right_half),
        "expected ~128 half-pixel right AA, got {right_half}"
    );

    // Stroked small path also packs into the atlas and batches cleanly.
    let (st_img, st_stats) = rig.draw_image(
        80.0,
        40.0,
        Color::TRANSPARENT,
        vec![Cmd::Path {
            path: sq,
            transform: Transform::translate(12.0, 12.0),
            fill: None,
            stroke: Some(PathStroke {
                paint: Paint::Solid(white),
                stroke: Stroke::new(2.0),
            }),
        }],
    );
    assert_eq!(st_stats.draw_calls, 1);
    assert_eq!(rig.renderer.mask_cache_stats().standalone_masks, 0);
    assert_eq!(px(&st_img, 12, 20)[3], 255, "stroke left edge");
    assert_eq!(px(&st_img, 20, 20)[3], 0, "hollow center");
}
