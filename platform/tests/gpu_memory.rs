//! What the renderer holds on the GPU once a window has gone idle: the textures only a busy one
//! needs are given back, and the frame it shows is not lost.
//!
//! These draw with the machine's GPU; on one with none they say so and pass.

#![cfg(not(target_family = "wasm"))]

use std::sync::{Mutex, MutexGuard};

use weft_base::{BlendMode, Color, Radii, Rect, Size, Transform};
use weft_gfx::{Cmd, DisplayList, Layer, Paint, Renderer};
use weft_text::FontSystem;

const SIZE: (u32, u32) = (320, 240);

/// Serializes calls into the shared headless wgpu device/queue across parallel test threads.
///
/// Each test keeps its own independent render target, `Renderer`, `FontSystem`, and memory
/// assertions while avoiding Mesa/lavapipe software-Vulkan multithreaded queue/teardown races
/// (`vkCreateGraphicsPipelines` / `vkQueueSubmit` / `vkDestroyImage` on the same `VkDevice`).
fn gpu_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Rig {
    device: &'static wgpu::Device,
    queue: &'static wgpu::Queue,
    texture: Option<wgpu::Texture>,
    target: Option<wgpu::TextureView>,
    fonts: FontSystem,
    renderer: Option<Renderer>,
}

fn rig() -> Option<Rig> {
    let _guard = gpu_lock();
    let (device, queue) = match weft_platform::shared_headless_device() {
        Ok(parts) => parts,
        Err(reason) if reason.starts_with("no GPU adapter:") => {
            eprintln!("{reason}: skipped");
            return None;
        }
        Err(reason) => panic!("could not create the test device: {reason}"),
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test target"),
        size: wgpu::Extent3d {
            width: SIZE.0,
            height: SIZE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target = texture.create_view(&Default::default());
    let renderer = Renderer::new(device, queue, format);
    Some(Rig {
        device,
        queue,
        texture: Some(texture),
        target: Some(target),
        fonts: FontSystem::new(),
        renderer: Some(renderer),
    })
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _guard = gpu_lock();
        if let Some(r) = self.renderer.as_mut() {
            r.release();
        }
        self.target = None;
        self.texture = None;
        self.renderer = None;
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

fn rect(x: f32, color: Color) -> Cmd {
    Cmd::Rect {
        rect: Rect::new(x, 20.0, 100.0, 80.0),
        radii: Radii::all(8.0),
        paint: Paint::Solid(color),
    }
}

fn list(cmds: Vec<Cmd>) -> DisplayList {
    DisplayList {
        cmds,
        clear: Color::WHITE,
        size: Size::new(SIZE.0 as f32, SIZE.1 as f32),
        scale: 1.0,
    }
}

/// Rectangles only.
fn flat(x: f32) -> DisplayList {
    list(vec![rect(x, Color::new(0.2, 0.4, 0.8, 1.0))])
}

/// A rectangle in a layer that is half see-through: the layer draws into a texture of its own.
fn layered(x: f32) -> DisplayList {
    let bounds = Rect::new(x, 20.0, 100.0, 80.0);
    list(vec![
        Cmd::PushLayer(Layer {
            id: 1,
            bounds,
            radii: Radii::ZERO,
            opacity: 0.5,
            transform: Transform::IDENTITY,
            blend: BlendMode::Normal,
            filters: Vec::new(),
            backdrop: Vec::new(),
        }),
        rect(x, Color::new(0.8, 0.2, 0.2, 1.0)),
        Cmd::PopLayer,
    ])
}

impl Rig {
    fn renderer(&self) -> &Renderer {
        self.renderer.as_ref().expect("rig renderer")
    }

    fn trim_idle(&mut self) {
        let _guard = gpu_lock();
        self.renderer.as_mut().expect("rig renderer").trim_idle();
    }

    fn release(&mut self) {
        let _guard = gpu_lock();
        self.renderer.as_mut().expect("rig renderer").release();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    fn draw(&mut self, l: &DisplayList) -> weft_gfx::FrameStats {
        let _guard = gpu_lock();
        self.renderer.as_mut().expect("rig renderer").render(
            self.device,
            self.queue,
            &mut self.fonts,
            l,
            self.target.as_ref().expect("rig target"),
            SIZE.0,
            SIZE.1,
        )
    }

    /// The pixels of the target as the frames so far left them.
    fn shown(&self) -> Vec<u8> {
        let _guard = gpu_lock();
        let row = SIZE.0 * 4;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test readback"),
            size: u64::from(row * SIZE.1),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: self.texture.as_ref().expect("rig texture"),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(SIZE.1),
                },
            },
            wgpu::Extent3d {
                width: SIZE.0,
                height: SIZE.1,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = buffer
            .slice(..)
            .get_mapped_range()
            .expect("mapped")
            .to_vec();
        buffer.unmap();
        data
    }

    fn picture(&mut self, l: &DisplayList) -> Vec<u8> {
        let _guard = gpu_lock();
        self.renderer
            .as_mut()
            .expect("rig renderer")
            .render_to_image(self.device, self.queue, &mut self.fonts, l)
            .data
    }
}

#[test]
fn an_idle_trim_gives_back_the_layer_textures_but_not_the_frame() {
    let Some(mut rig) = rig() else { return };
    rig.draw(&layered(10.0));
    let busy = rig.renderer().usage();
    assert!(
        busy.pool_textures >= 2,
        "the frame and the layer's texture are held: {busy:?}"
    );

    rig.trim_idle();
    let idle = rig.renderer().usage();
    assert_eq!(
        idle.pool_textures, 1,
        "only the retained frame is kept: {idle:?}"
    );
    assert!(idle.pool_bytes < busy.pool_bytes);

    // The next frame is drawn as if nothing had been given back.
    let want = rig.picture(&layered(40.0));
    let stats = rig.draw(&layered(40.0));
    assert!(stats.draw_calls > 0 && stats.damage.is_some());
    assert_eq!(rig.picture(&layered(40.0)), want);
    let after = rig.renderer().usage();
    assert!(after.pool_textures >= 2, "made again: {after:?}");
}

#[test]
fn a_trim_before_any_frame_and_twice_in_a_row_is_harmless() {
    let Some(mut rig) = rig() else { return };
    rig.trim_idle();
    rig.trim_idle();
    rig.draw(&flat(10.0));
    rig.trim_idle();
    rig.trim_idle();
    assert_eq!(rig.renderer().usage().pool_textures, 1);
    rig.draw(&flat(50.0));
}

/// Squares in the corners, each in `colors`.
fn corners(colors: [Color; 3]) -> DisplayList {
    let square = |x: f32, y: f32, color: Color| Cmd::Rect {
        rect: Rect::new(x, y, 30.0, 30.0),
        radii: Radii::ZERO,
        paint: Paint::Solid(color),
    };
    list(vec![
        square(10.0, 10.0, colors[0]),
        square(280.0, 10.0, colors[1]),
        square(140.0, 200.0, colors[2]),
    ])
}

#[test]
fn changes_far_apart_are_drawn_in_their_own_rectangles_and_leave_the_picture_whole() {
    let Some(mut rig) = rig() else { return };
    let (a, b) = (
        Color::new(0.2, 0.4, 0.8, 1.0),
        Color::new(0.9, 0.5, 0.1, 1.0),
    );
    rig.draw(&corners([a, a, a]));
    // The first and the last change; the one between does not.
    let next = corners([b, a, b]);
    let stats = rig.draw(&next);
    assert_eq!(stats.damage_rects, 2, "{stats:?}");
    let damage = stats.damage.expect("something was drawn");
    assert!(
        damage.w > 100.0 && damage.h > 150.0,
        "bound together they reach across the window: {damage:?}"
    );
    // What the two passes left is what a whole frame draws.
    assert_eq!(rig.shown(), rig.picture(&next));
    // And a change in one place is one rectangle.
    let stats = rig.draw(&corners([a, a, b]));
    assert_eq!(stats.damage_rects, 1, "{stats:?}");
    assert_eq!(rig.shown(), rig.picture(&corners([a, a, b])));
}

#[test]
fn giving_back_everything_a_hidden_window_holds_leaves_nothing_and_the_frame_after_is_whole() {
    let Some(mut rig) = rig() else { return };
    rig.draw(&layered(10.0));
    assert!(rig.renderer().usage().pool_textures >= 2);
    rig.release();
    let held = rig.renderer().usage();
    assert_eq!(
        weft_gfx::GpuUse {
            buffer_bytes: 0,
            ..held
        },
        weft_gfx::GpuUse::default(),
        "no texture is held: {held:?}"
    );
    // The window is shown again: the first frame is the whole picture, as a first frame is.
    let want = rig.picture(&layered(40.0));
    let stats = rig.draw(&layered(40.0));
    assert_eq!(stats.damage_rects, 1);
    assert_eq!(rig.shown(), want);
}

/// Text, a picture and a layer, each in the list of a frame.
fn everything(fonts: &mut FontSystem) -> DisplayList {
    use std::sync::Arc;
    use weft_text::{LayoutOptions, TextRun, TextStyle};
    let text = "Glyphs for the atlas";
    let layout = fonts.layout(
        text,
        &[TextRun {
            range: 0..text.len(),
            style: TextStyle::default(),
        }],
        &LayoutOptions::default(),
    );
    let mut l = layered(10.0);
    l.cmds.push(Cmd::Text {
        origin: weft_base::Point::new(10.0, 120.0),
        layout,
        colors: Arc::from(vec![Color::BLACK]),
    });
    l.cmds.push(Cmd::Image {
        rect: Rect::new(150.0, 120.0, 32.0, 16.0),
        radii: Radii::ZERO,
        image: weft_gfx::ImageData::new(32, 16, vec![255; 32 * 16 * 4]),
        opacity: 1.0,
        tint: None,
        exact: false,
    });
    l
}

#[test]
fn the_usage_counts_the_atlas_the_pictures_the_layers_and_the_buffers_each_by_its_bytes() {
    let Some(mut rig) = rig() else { return };
    let empty = rig.renderer().usage();
    assert_eq!(
        (empty.atlas_bytes, empty.image_bytes, empty.pool_bytes),
        (0, 0, 0)
    );
    let l = everything(&mut rig.fonts);
    rig.draw(&l);
    let used = rig.renderer().usage();
    assert!(used.atlas_pages >= 1, "{used:?}");
    // The first page starts at 512 x 512 (256 KiB for coverage) and grows to 1024 x 1024 (up to 4 MiB for colour).
    assert!(
        used.atlas_bytes >= u64::from(used.atlas_pages) * (256 * 1024)
            && used.atlas_bytes <= u64::from(used.atlas_pages) * (4 << 20),
        "{used:?}"
    );
    assert_eq!((used.image_textures, used.image_bytes), (1, 32 * 16 * 4));
    assert!(
        used.pool_bytes >= u64::from(SIZE.0) * u64::from(SIZE.1) * 4,
        "{used:?}"
    );
    assert!(used.buffer_bytes > 0, "{used:?}");

    // Giving everything back leaves the buffers, which are kept for the next frame.
    rig.release();
    let after = rig.renderer().usage();
    assert_eq!(
        (after.atlas_bytes, after.image_bytes, after.pool_bytes),
        (0, 0, 0)
    );
    assert_eq!(after.buffer_bytes, used.buffer_bytes);
}

#[test]
fn concurrent_rigs_draw_trim_and_release_safely() {
    let handles: Vec<_> = (0..4)
        .map(|worker| {
            std::thread::spawn(move || {
                let Some(mut rig) = rig() else { return };
                let x = 10.0 + worker as f32 * 15.0;
                let frame = layered(x);
                let expected = rig.picture(&frame);
                rig.draw(&frame);
                assert_eq!(rig.shown(), expected);
                rig.trim_idle();
                assert_eq!(rig.renderer().usage().pool_textures, 1);
                let moved = layered(x + 20.0);
                let expected_moved = rig.picture(&moved);
                rig.draw(&moved);
                assert_eq!(rig.shown(), expected_moved);
                rig.release();
                assert_eq!(rig.renderer().usage().pool_bytes, 0);
            })
        })
        .collect();
    for h in handles {
        h.join().expect("worker thread panicked");
    }
}

/// `n` cells of a grid, each a layer half see-through that holds two overlapping rectangles
/// (so that the overlap is the layer's, not each rectangle's, opacity). The cell at index 3
/// holds a layer that is half see-through inside its own, and every fifth is moved by its
/// transform.
fn grid_of_layers(n: usize) -> DisplayList {
    let mut cmds = Vec::new();
    for i in 0..n {
        let (x, y) = ((i % 8) as f32 * 40.0, (i / 8) as f32 * 40.0);
        let layer = |id: u64, bounds: Rect, opacity: f32, transform: Transform| {
            Cmd::PushLayer(Layer {
                id,
                bounds,
                radii: Radii::ZERO,
                opacity,
                transform,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                backdrop: Vec::new(),
            })
        };
        let square = |dx: f32, color: Color| Cmd::Rect {
            rect: Rect::new(x + dx, y, 24.0, 24.0),
            radii: Radii::all(4.0),
            paint: Paint::Solid(color),
        };
        let transform = if i % 5 == 0 {
            Transform::translate(3.0, 2.0)
        } else {
            Transform::IDENTITY
        };
        cmds.push(layer(
            i as u64 + 1,
            Rect::new(x, y, 40.0, 24.0),
            0.5,
            transform,
        ));
        cmds.push(square(0.0, Color::new(0.8, 0.2, 0.2, 1.0)));
        cmds.push(square(12.0, Color::new(0.2, 0.2, 0.8, 1.0)));
        if i == 3 {
            cmds.push(layer(
                1000,
                Rect::new(x, y, 24.0, 24.0),
                0.5,
                Transform::IDENTITY,
            ));
            cmds.push(square(0.0, Color::new(0.1, 0.7, 0.1, 1.0)));
            cmds.push(Cmd::PopLayer);
        }
        cmds.push(Cmd::PopLayer);
    }
    list(cmds)
}

#[test]
fn many_small_layers_share_textures_and_look_as_each_does_in_a_texture_of_its_own() {
    let Some(mut small) = rig() else { return };
    // Few enough that each layer has its texture; the first cells of the bigger list are these.
    let few = small.picture(&grid_of_layers(12));
    small.draw(&grid_of_layers(12));
    let own = small.renderer().usage();
    assert!(own.pool_textures >= 12, "a texture each: {own:?}");

    // A renderer that has not kept the textures of the frame before.
    let Some(mut rig) = rig() else { return };
    let many = rig.picture(&grid_of_layers(40));
    rig.release();
    let stats = rig.draw(&grid_of_layers(40));
    assert!(stats.layers >= 40, "{stats:?}");
    // The frame, the layers inside layers, and the page of each depth.
    let shared = rig.renderer().usage();
    assert!(
        shared.pool_textures <= 5,
        "forty layers draw into a few pages: {shared:?}"
    );
    assert_eq!(rig.shown(), many);

    // The first twelve cells (rows 0 and the first four of row 1) are the same picture.
    let row = SIZE.0 as usize * 4;
    for y in 0..(40 + 28) {
        let (a, b) = (&few[y * row..y * row + row], &many[y * row..y * row + row]);
        let width = if y < 40 { row } else { 4 * 4 * 40 };
        assert_eq!(a[..width], b[..width], "row {y} differs");
    }
}
