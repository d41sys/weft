//! How long a window takes to show its first frame, its first picture read back and its first
//! frame with a blur behind a box, on the machine's GPU. The numbers are printed (run with
//! `--nocapture`); the ceilings are far above what a working renderer needs, so they catch only a
//! first frame that has become a stall (a shader built when it is first drawn, a glyph atlas
//! made a page at a time).
//!
//! On a machine with no GPU the test says so and passes.

#![cfg(not(target_family = "wasm"))]

use std::time::{Duration, Instant};

use weft_base::{BlendMode, Color, Filter, Radii, Rect, Size, Transform};
use weft_gfx::{Cmd, DisplayList, Layer, Paint, Renderer};
use weft_text::FontSystem;

const SIZE: (u32, u32) = (800, 600);

/// No first of these may take this long.
const CEILING: Duration = Duration::from_secs(5);

fn list(cmds: Vec<Cmd>) -> DisplayList {
    DisplayList {
        cmds,
        clear: Color::WHITE,
        size: Size::new(SIZE.0 as f32, SIZE.1 as f32),
        scale: 1.0,
    }
}

fn boxes() -> Vec<Cmd> {
    (0..40)
        .map(|i| Cmd::Rect {
            rect: Rect::new(
                (i % 8) as f32 * 90.0 + 10.0,
                (i / 8) as f32 * 100.0 + 10.0,
                80.0,
                60.0,
            ),
            radii: Radii::all(8.0),
            paint: Paint::Solid(Color::new(0.2, 0.4 + i as f32 * 0.01, 0.8, 1.0)),
        })
        .collect()
}

fn blurred() -> DisplayList {
    let mut cmds = boxes();
    cmds.push(Cmd::PushLayer(Layer {
        id: 1,
        bounds: Rect::new(100.0, 100.0, 400.0, 300.0),
        radii: Radii::all(12.0),
        opacity: 1.0,
        transform: Transform::IDENTITY,
        blend: BlendMode::Normal,
        filters: Vec::new(),
        backdrop: vec![Filter::Blur(16.0)],
    }));
    cmds.push(Cmd::PopLayer);
    list(cmds)
}

#[test]
fn the_first_frame_the_first_picture_and_the_first_blur_take_no_longer_than_they_should() {
    let _guard = weft_platform::shared_headless_lock();
    let (device, queue) = match weft_platform::shared_headless_device() {
        Ok(parts) => parts,
        Err(reason) if reason.starts_with("no GPU adapter:") => {
            eprintln!("{reason}: skipped");
            return;
        }
        Err(reason) => panic!("could not create the test device: {reason}"),
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d {
            width: SIZE.0,
            height: SIZE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = texture.create_view(&Default::default());
    let mut fonts = FontSystem::new();

    let t = Instant::now();
    let mut renderer = Renderer::new(device, queue, format);
    let pipelines = t.elapsed();

    let t = Instant::now();
    renderer.render(
        device,
        queue,
        &mut fonts,
        &list(boxes()),
        &target,
        SIZE.0,
        SIZE.1,
    );
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let first_frame = t.elapsed();

    let t = Instant::now();
    let _ = renderer.render_to_image(device, queue, &mut fonts, &list(boxes()));
    let first_picture = t.elapsed();

    let t = Instant::now();
    renderer.render(
        device,
        queue,
        &mut fonts,
        &blurred(),
        &target,
        SIZE.0,
        SIZE.1,
    );
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let first_blur = t.elapsed();

    renderer.release();
    drop(target);
    drop(texture);
    drop(renderer);
    let _ = device.poll(wgpu::PollType::wait_indefinitely());

    println!(
        "pipelines {:.1} ms, first frame {:.1} ms, first picture {:.1} ms, first blur {:.1} ms",
        pipelines.as_secs_f64() * 1000.0,
        first_frame.as_secs_f64() * 1000.0,
        first_picture.as_secs_f64() * 1000.0,
        first_blur.as_secs_f64() * 1000.0,
    );
    for (what, took) in [
        ("the renderer's pipelines", pipelines),
        ("the first frame", first_frame),
        ("the first picture", first_picture),
        ("the first blur", first_blur),
    ] {
        assert!(took < CEILING, "{what} took {took:?}");
    }
}
