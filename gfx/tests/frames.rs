//! Frames that follow one another: one given little time for new glyphs and those that add the
//! rest, and layers drawn from the pictures of the frame before.

#![forbid(unsafe_code)]
#![cfg(not(target_family = "wasm"))]

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use weft_base::{BlendMode, Color, Point, Projective, Radii, Rect, Size, TextAlign};
use weft_gfx::{Cmd, DisplayList, FrameStats, ImageData, Layer, Paint, Renderer};
use weft_text::{FontSystem, LayoutOptions, TextRun, TextStyle};

const SIZE: (u32, u32) = (256, 128);

fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    fonts: FontSystem,
    renderer: Renderer,
    target: wgpu::Texture,
}

fn rig() -> Option<Rig> {
    rig_within(wgpu::Limits::default())
}

fn rig_within(limits: wgpu::Limits) -> Option<Rig> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) = block_on(instance.request_adapter(&Default::default())) else {
        eprintln!("no GPU adapter: skipped");
        return None;
    };
    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    }))
    .expect("a device");
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("new glyphs target"),
        size: wgpu::Extent3d {
            width: SIZE.0,
            height: SIZE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    Some(Rig {
        renderer: Renderer::new(&device, &queue, target.format()),
        fonts: FontSystem::new(),
        device,
        queue,
        target,
    })
}

impl Rig {
    fn draw(&mut self, list: &DisplayList) -> FrameStats {
        let view = self.target.create_view(&Default::default());
        self.renderer.render(
            &self.device,
            &self.queue,
            &mut self.fonts,
            list,
            &view,
            SIZE.0,
            SIZE.1,
        )
    }

    fn text(&mut self, at: (f32, f32), text: &str, size: f32) -> Cmd {
        let style = TextStyle {
            size,
            ..TextStyle::default()
        };
        self.styled(at, text, style)
    }

    fn styled(&mut self, at: (f32, f32), text: &str, style: TextStyle) -> Cmd {
        let run = TextRun {
            range: 0..text.len(),
            style,
        };
        Cmd::Text {
            origin: Point::new(at.0, at.1),
            layout: self.fonts.layout(text, &[run], &LayoutOptions::default()),
            colors: Arc::from([Color::BLACK]),
        }
    }

    /// The pixels of the target; a row of them is as long as a copy needs it.
    fn pixels(&self) -> Vec<u8> {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("new glyphs pixels"),
            size: u64::from(SIZE.0 * SIZE.1 * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE.0 * 4),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
        self.queue.submit(Some(encoder.finish()));
        buffer.map_async(wgpu::MapMode::Read, .., |read| read.expect("the pixels"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the copy completes");
        buffer
            .slice(..)
            .get_mapped_range()
            .expect("the pixels")
            .to_vec()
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

/// Text on the window, in a turned layer, and larger than glyphs are kept at.
#[test]
fn what_a_frame_leaves_out_comes_with_those_after_it() {
    let Some(mut rig) = rig() else { return };
    let mut cmds = vec![
        rig.text((8.0, 4.0), "abcdefgh", 16.0),
        Cmd::PushLayer(Layer {
            id: 1,
            bounds: Rect::new(8.0, 30.0, 120.0, 40.0),
            radii: Radii::ZERO,
            opacity: 0.5,
            transform: Projective::rotate(0.1),
            blend: BlendMode::Normal,
            filters: Vec::new(),
            effect: None,
            backdrop: Vec::new(),
        }),
        rig.text((10.0, 34.0), "ijklmnop", 16.0),
        Cmd::PopLayer,
        rig.text((120.0, 0.0), "QR", 100.0),
    ];
    let dot = |x: f32| Cmd::Rect {
        rect: Rect::new(x, 120.0, 4.0, 4.0),
        radii: Radii::ZERO,
        paint: Paint::Solid(Color::BLACK),
    };
    cmds.push(dot(0.0));
    rig.draw(&list(vec![dot(0.0)]));
    rig.renderer.limit_new_glyphs(Some(Duration::ZERO));

    let mut frames = 0;
    while rig.draw(&list(cmds.clone())).unfinished {
        frames += 1;
        assert!(frames < 40, "each frame adds a glyph");
        // Something else moves meanwhile.
        *cmds.last_mut().expect("the dot") = dot(frames as f32 * 4.0);
    }
    assert!(frames >= 10, "{frames} frames for 18 glyphs");
    // The frame before may have been drawn past the one that is kept, which this brings up to it.
    rig.draw(&list(cmds.clone()));
    assert!(rig.draw(&list(cmds.clone())).damage.is_none());
    let filled_in = rig.pixels();
    rig.renderer.release();
    assert!(!rig.draw(&list(cmds)).unfinished, "a first frame is whole");
    // The edges of the turned layer round by a step where a frame is drawn in part.
    let off = |(a, b): (&u8, &u8)| a.abs_diff(*b);
    let off = filled_in.iter().zip(&rig.pixels()).map(off).max();
    assert!(
        off <= Some(2),
        "it is the picture drawn at once: off by {off:?}"
    );
}

/// A glyph that is on the screen does not go away while its size or weight changes, for which
/// some fonts have other faces.
#[test]
fn a_glyph_that_was_drawn_is_never_left_out() {
    let Some(mut rig) = rig() else { return };
    let small = rig.text((8.0, 8.0), "abcdefgh", 16.0);
    rig.draw(&list(vec![small]));
    rig.renderer.limit_new_glyphs(Some(Duration::ZERO));
    for size in [17.0, 18.5, 40.0] {
        let grown = rig.text((8.0, 8.0), "abcdefgh", size);
        assert!(!rig.draw(&list(vec![grown])).unfinished, "at {size}");
    }
    let bold = TextStyle {
        size: 16.0,
        weight: 700,
        ..TextStyle::default()
    };
    let bold = rig.styled((8.0, 8.0), "abcdefgh", bold);
    assert!(!rig.draw(&list(vec![bold])).unfinished, "in bold");
    let new = rig.text((8.0, 8.0), "abcdefghijk", 16.0);
    assert!(rig.draw(&list(vec![new])).unfinished);
}

/// Cards that move, fade, change, come and go are what a renderer draws that never saw them.
#[test]
fn layers_drawn_from_kept_pictures_are_as_drawn_anew() {
    let (Some(mut on), Some(mut anew)) = (rig(), rig()) else {
        return;
    };
    let words: Vec<Cmd> = (0..12)
        .map(|i| on.text((4.0, 4.0), &format!("card {i}"), 11.0))
        .collect();
    let frame = |t: usize| {
        let mut cmds = Vec::new();
        for (i, word) in words.iter().enumerate() {
            // One goes, another comes; one changes colour each frame.
            if (i == 2 && t > 3) || (i == 7 && t < 5) {
                continue;
            }
            let red = if i == 4 { t as f32 * 0.1 } else { 0.2 };
            // One is cut to less and less of what is in it.
            let high = if i == 9 { 30.0 - t as f32 * 2.0 } else { 30.0 };
            let at = (i % 4 * 62) as f32 + t as f32 * 1.3 - 6.0;
            cmds.push(Cmd::PushLayer(Layer {
                id: i as u64,
                bounds: Rect::new(0.0, 0.0, 56.0, high),
                radii: Radii::ZERO,
                opacity: 0.4 + 0.05 * ((i + t) % 12) as f32,
                transform: Projective::translate(at, (i / 4 * 38) as f32 + t as f32 * 0.6),
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }));
            cmds.push(Cmd::Rect {
                rect: Rect::new(0.0, 0.0, 56.0, 30.0),
                radii: Radii::all(6.0),
                paint: Paint::Solid(Color::new(red, 0.6, 0.8, 1.0)),
            });
            cmds.extend([word.clone(), Cmd::PopLayer]);
        }
        list(cmds)
    };
    let mut drawn = Vec::new();
    for t in 0..12 {
        let now = frame(t);
        drawn.push(on.draw(&now).glyphs);
        anew.renderer = Renderer::new(&anew.device, &anew.queue, anew.target.format());
        // The texts were laid out with the fonts of the first.
        std::mem::swap(&mut on.fonts, &mut anew.fonts);
        anew.draw(&now);
        std::mem::swap(&mut on.fonts, &mut anew.fonts);
        let off = on
            .pixels()
            .iter()
            .zip(&anew.pixels())
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(off <= Some(1), "frame {t}: a channel is {off:?} off");
    }
    assert!(drawn[11] * 4 < drawn[0], "glyphs of each frame: {drawn:?}");
}

/// Texts that move, change colour and are cut by what they are in are what a renderer draws that
/// never saw them, letters of two baselines, of colours of their own and large ones among them.
#[test]
fn texts_drawn_again_are_as_drawn_anew() {
    let Some(mut rig) = rig() else { return };
    let red = Color::new(1.0, 0.0, 0.0, 1.0);
    let of = |cmd: Cmd, colors: &[Color]| match cmd {
        Cmd::Text { origin, layout, .. } => Cmd::Text {
            origin,
            layout,
            colors: Arc::from(colors),
        },
        cmd => cmd,
    };
    let words = "Two \u{1f600} runs of a text";
    let runs = [(0..4, 15.0), (4..words.len(), 11.0)].map(|(range, size)| TextRun {
        range,
        style: TextStyle {
            size,
            ..TextStyle::default()
        },
    });
    let title = "a line of small letters\n\nBIG";
    let large = title.len() - 3;
    let titled = [(0..large, 14.0), (large..title.len(), 100.0)].map(|(range, size)| TextRun {
        range,
        style: TextStyle {
            size,
            ..TextStyle::default()
        },
    });
    let titled = Cmd::Text {
        origin: Point::new(2.0, 70.0),
        layout: rig.fonts.layout(title, &titled, &LayoutOptions::default()),
        colors: Arc::from([Color::BLACK]),
    };
    let mixed = rig.fonts.layout(words, &runs, &LayoutOptions::default());
    let texts = [
        rig.text((4.25, 0.0), "over\nthree\nlines, e\u{301}", 13.0),
        rig.text((90.6, 5.5), "A quick brown fox", 14.0),
        rig.text((180.0, 2.0), "B", 100.0),
        titled,
        rig.text((2.0, 124.0), "ABCDEFGHIJKLMNOPQRST", 100.0),
    ];
    let frame = |t: usize| {
        // Down, and then up at a stroke: what was out of view comes in.
        let down = if t < 10 {
            t as f32 * 7.3 - 20.0
        } else {
            f32::from(t as u8) * -9.0
        };
        let ink = if t.is_multiple_of(3) {
            red
        } else {
            Color::BLACK
        };
        let hidden = if t % 4 == 1 { Color::TRANSPARENT } else { ink };
        let mut cmds = vec![Cmd::PushClip {
            rect: Rect::new(0.0, 4.0, 250.0, 100.0),
            radii: Radii::ZERO,
        }];
        cmds.extend(texts.iter().cloned().map(|c| of(c, &[ink])));
        cmds.push(Cmd::Text {
            origin: Point::new(90.0, 40.0),
            layout: Arc::clone(&mixed),
            colors: Arc::from([hidden, red]),
        });
        for cmd in &mut cmds {
            if let Cmd::Text { origin, .. } = cmd {
                origin.y += down;
            }
        }
        cmds.push(Cmd::PopClip);
        list(cmds)
    };
    let mut again = Vec::new();
    // Drawn twice before they are kept.
    rig.draw(&frame(20));
    rig.draw(&frame(4));
    for t in 0..14 {
        let stats = rig.draw(&frame(t));
        again.push((stats.glyphs, rig.pixels()));
    }
    for (t, again) in again.iter().enumerate() {
        rig.renderer.release();
        let stats = rig.draw(&frame(t));
        assert!(stats.glyphs == again.0, "frame {t}: as many glyphs");
        assert!(rig.pixels() == again.1, "frame {t}: the same picture");
    }
}

/// The pixels of a frame drawn after `before` where it differs, and of one drawn whole.
fn in_part_and_whole(rig: &mut Rig, before: &DisplayList, now: &DisplayList) -> [Vec<u8>; 2] {
    rig.renderer = Renderer::new(&rig.device, &rig.queue, rig.target.format());
    // The first frames after a start are drawn whole.
    for _ in 0..3 {
        rig.draw(before);
    }
    let damage = rig.draw(now).damage.expect("something changed");
    assert!(damage.w < 200.0, "drawn in part: {damage:?}");
    let part = rig.pixels();
    rig.renderer.release();
    rig.draw(now);
    [part, rig.pixels()]
}

#[test]
fn a_line_at_the_end_of_a_wide_box_is_drawn_when_only_what_is_over_it_changes() {
    let Some(mut rig) = rig() else { return };
    let options = LayoutOptions {
        max_width: Some(240.0),
        align: TextAlign::End,
        ..LayoutOptions::default()
    };
    let word = "words";
    let run = TextRun {
        range: 0..word.len(),
        style: TextStyle::default(),
    };
    let text = Cmd::Text {
        origin: Point::new(8.0, 40.0),
        layout: rig.fonts.layout(word, &[run], &options),
        colors: Arc::from([Color::BLACK]),
    };
    let frame = |red: f32| {
        let under = Cmd::Rect {
            rect: Rect::new(225.0, 38.0, 20.0, 24.0),
            radii: Radii::ZERO,
            paint: Paint::Solid(Color::new(red, 0.9, 0.9, 1.0)),
        };
        list(vec![under, text.clone()])
    };
    let [part, whole] = in_part_and_whole(&mut rig, &frame(0.5), &frame(0.9));
    assert!(part == whole, "the letters are in both");
}

#[test]
fn a_scaled_layer_that_is_cut_is_solid_to_the_edge_of_the_cut() {
    let Some(mut rig) = rig() else { return };
    let frame = |blue: f32| {
        let square = Cmd::Rect {
            rect: Rect::new(0.0, 0.0, 100.0, 100.0),
            radii: Radii::ZERO,
            paint: Paint::Solid(Color::BLACK),
        };
        let spot = Cmd::Rect {
            rect: Rect::new(20.0, 10.0, 5.0, 5.0),
            radii: Radii::ZERO,
            paint: Paint::Solid(Color::new(0.0, 0.0, blue, 1.0)),
        };
        list(vec![
            Cmd::PushLayer(Layer {
                id: 1,
                bounds: Rect::new(0.0, 0.0, 100.0, 100.0),
                radii: Radii::ZERO,
                opacity: 1.0,
                transform: Projective::scale(4.0, 4.0),
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }),
            square,
            spot,
            Cmd::PopLayer,
        ])
    };
    let [part, whole] = in_part_and_whole(&mut rig, &frame(1.0), &frame(0.0));
    for (pixels, name) in [(part, "in part"), (whole, "whole")] {
        // All but the left and the top, which are edges of the layer.
        let row = SIZE.0 as usize * 4;
        let light = pixels
            .chunks(row)
            .skip(1)
            .any(|row| row[4..].chunks_exact(4).any(|p| p[..3] != [0, 0, 0]));
        assert!(!light, "drawn {name}: the white behind is seen");
    }
}

#[test]
fn more_new_pictures_than_a_buffer_holds_are_all_drawn() {
    const MOST: u64 = 2 << 20;
    let limits = wgpu::Limits {
        max_buffer_size: MOST,
        ..wgpu::Limits::default()
    };
    let Some(mut rig) = rig_within(limits) else {
        return;
    };
    let solid = |w: u32, h: u32, color: [u8; 4]| {
        let image = ImageData::new(w, h, color.repeat((w * h) as usize));
        (image, color)
    };
    // The second is more than a buffer by itself.
    let pictures = [
        solid(600, 500, [200, 0, 0, 255]),
        solid(900, 700, [0, 200, 0, 255]),
        solid(500, 600, [0, 0, 200, 255]),
    ];
    let place = |i: usize| Rect::new(i as f32 * 80.0, 0.0, 80.0, 128.0);
    let cmds = pictures
        .iter()
        .enumerate()
        .map(|(i, (image, _))| Cmd::Image {
            rect: place(i),
            radii: Radii::ZERO,
            image: Arc::clone(image),
            opacity: 1.0,
            tint: None,
            exact: true,
        });
    rig.draw(&list(cmds.collect()));
    let pixels = rig.pixels();
    for (i, (_, color)) in pictures.iter().enumerate() {
        for y in [1, 64, 126] {
            let at = ((y * SIZE.0) as usize + place(i).x as usize + 40) * 4;
            assert_eq!(pixels[at..at + 4], *color, "picture {i} at {y}");
        }
    }
}
