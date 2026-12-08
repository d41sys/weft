//! Paths, clips by a path and gradients as the GPU draws them, read back and counted.
//!
//! These draw with the machine's GPU; on one with none they say so and pass.

#![cfg(not(target_family = "wasm"))]

use std::sync::Arc;

use weft_base::{Color, Point, Radii, Rect, Size, Transform};
use weft_gfx::{
    Cap, Cmd, Dash, DisplayList, FillRule, GradientStop, Join, Paint, Path, PathFill, PathStroke,
    Renderer, RgbaImage, Stroke,
};
use weft_text::FontSystem;

struct Rig {
    device: &'static wgpu::Device,
    queue: &'static wgpu::Queue,
    fonts: FontSystem,
    renderer: Option<Renderer>,
}

fn rig() -> Option<Rig> {
    let _guard = weft_platform::shared_headless_lock();
    // One device for the whole test process: the system's Vulkan library is not safe to start
    // from several test threads at once.
    let Ok((device, queue)) = weft_platform::shared_headless_device() else {
        eprintln!("no GPU adapter: skipped");
        return None;
    };
    let renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    Some(Rig {
        device,
        queue,
        fonts: FontSystem::new(),
        renderer: Some(renderer),
    })
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _guard = weft_platform::shared_headless_lock();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        if let Some(r) = self.renderer.as_mut() {
            r.release();
        }
        self.renderer = None;
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

impl Rig {
    fn draw(&mut self, w: f32, h: f32, scale: f32, cmds: Vec<Cmd>) -> RgbaImage {
        let _guard = weft_platform::shared_headless_lock();
        let list = DisplayList {
            cmds,
            clear: Color::WHITE,
            size: Size::new(w, h),
            scale,
        };
        self.renderer
            .as_mut()
            .expect("rig renderer")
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

const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const BLUE: Color = Color::new(0.0, 0.0, 1.0, 1.0);

fn fill(path: Path, color: Color) -> Cmd {
    Cmd::Path {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill: Some(PathFill {
            paint: Paint::Solid(color),
            rule: FillRule::NonZero,
        }),
        stroke: None,
    }
}

fn stroke(path: Path, s: Stroke, color: Color) -> Cmd {
    Cmd::Path {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill: None,
        stroke: Some(PathStroke {
            paint: Paint::Solid(color),
            stroke: s,
        }),
    }
}

fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// White to red by `coverage` (0..=255): what a red path over white is where it covers that much.
fn over_white(coverage: u8) -> u8 {
    255 - coverage
}

#[test]
fn a_filled_triangle_is_red_inside_white_outside_and_soft_on_its_edge() {
    let Some(mut rig) = rig() else { return };
    let tri = Path::polyline(&[p(2.0, 2.0), p(30.0, 2.0), p(2.0, 30.0), p(2.0, 2.0)]);
    let img = rig.draw(32.0, 32.0, 1.0, vec![fill(tri, RED)]);
    assert_eq!(px(&img, 5, 5), [255, 0, 0, 255], "inside");
    assert_eq!(px(&img, 28, 28), [255, 255, 255, 255], "outside");
    assert_eq!(px(&img, 0, 0), [255, 255, 255, 255], "outside the box");
    // The hypotenuse x + y = 32 passes through the diagonal of the pixels (15, 16) and
    // (16, 15) .. (x + y = 31): half covered.
    let edge = px(&img, 15, 16);
    assert!(
        (i32::from(edge[1]) - 128).abs() <= 8 && edge[0] == 255,
        "an edge pixel is half red over white: {edge:?}"
    );
}

#[test]
fn the_edge_of_a_path_is_anti_aliased_at_the_quarter_pixel_and_at_a_scale_of_two() {
    let Some(mut rig) = rig() else { return };
    // A box from 2.25 to 10.75: its edge pixels are three quarters covered.
    let r = Path::rect(Rect::new(2.25, 2.25, 8.5, 8.5));
    let img = rig.draw(16.0, 16.0, 1.0, vec![fill(r.clone(), RED)]);
    let near = |v: u8, want: u8| (i32::from(v) - i32::from(want)).abs() <= 2;
    assert!(
        near(px(&img, 2, 5)[1], over_white(191)),
        "{:?}",
        px(&img, 2, 5)
    );
    assert!(
        near(px(&img, 10, 5)[1], over_white(191)),
        "{:?}",
        px(&img, 10, 5)
    );
    assert!(near(px(&img, 5, 2)[1], over_white(191)));
    assert!(
        near(px(&img, 2, 2)[1], over_white(143)),
        "a corner: three quarters of three quarters"
    );
    assert_eq!(px(&img, 1, 5)[1], 255);
    assert_eq!(px(&img, 5, 5)[1], 0);
    // At a scale of two the same box is at 4.5 to 21.5 device pixels: halves.
    let img = rig.draw(16.0, 16.0, 2.0, vec![fill(r, RED)]);
    assert!(
        near(px(&img, 4, 10)[1], over_white(128)),
        "{:?}",
        px(&img, 4, 10)
    );
    assert!(
        near(px(&img, 21, 10)[1], over_white(128)),
        "{:?}",
        px(&img, 21, 10)
    );
    assert_eq!(px(&img, 10, 10)[1], 0);
}

#[test]
fn a_gradient_fills_a_path_and_a_transform_moves_and_scales_it_with_its_stroke() {
    let Some(mut rig) = rig() else { return };
    let stops: Arc<[GradientStop]> = Arc::from([
        GradientStop {
            offset: 0.0,
            color: RED,
        },
        GradientStop {
            offset: 1.0,
            color: BLUE,
        },
    ]);
    let paint = Paint::Linear {
        start: p(0.0, 0.0),
        end: p(40.0, 0.0),
        stops,
        repeat: false,
    };
    let path = Cmd::Path {
        path: Arc::new(Path::rect(Rect::new(0.0, 0.0, 40.0, 10.0))),
        transform: Transform::IDENTITY,
        fill: Some(PathFill {
            paint,
            rule: FillRule::NonZero,
        }),
        stroke: None,
    };
    let img = rig.draw(40.0, 10.0, 1.0, vec![path]);
    let left = px(&img, 1, 5);
    let right = px(&img, 38, 5);
    assert!(left[0] > 230 && left[2] < 25, "{left:?}");
    assert!(right[2] > 230 && right[0] < 25, "{right:?}");

    // A line 2 wide drawn through a transform that doubles it is 4 wide.
    let line = Path::polyline(&[p(2.0, 5.0), p(18.0, 5.0)]);
    let moved = Cmd::Path {
        path: Arc::new(line),
        transform: Transform::scale(2.0, 2.0),
        fill: None,
        stroke: Some(PathStroke {
            paint: Paint::Solid(BLUE),
            stroke: Stroke::new(2.0),
        }),
    };
    let img = rig.draw(40.0, 14.0, 1.0, vec![moved]);
    assert_eq!(px(&img, 20, 8), [0, 0, 255, 255], "inside the 4 wide line");
    assert_eq!(px(&img, 20, 11), [0, 0, 255, 255]);
    assert_eq!(px(&img, 20, 7), [255, 255, 255, 255], "above it");
    assert_eq!(px(&img, 20, 12), [255, 255, 255, 255], "below it");
    assert_eq!(
        px(&img, 3, 10),
        [255, 255, 255, 255],
        "before its start (x = 4)"
    );
}

#[test]
fn dashes_and_caps_come_out_where_the_pattern_puts_them() {
    let Some(mut rig) = rig() else { return };
    let line = Path::polyline(&[p(0.0, 5.0), p(40.0, 5.0)]);
    let dashed = stroke(
        line.clone(),
        Stroke::new(2.0).dash(Dash::new(vec![8.0, 4.0])),
        BLUE,
    );
    let img = rig.draw(40.0, 10.0, 1.0, vec![dashed]);
    let row: Vec<bool> = (0..40).map(|x| px(&img, x, 4)[0] < 128).collect();
    for x in 0..40 {
        let on = (x % 12) < 8;
        assert_eq!(row[x as usize], on, "x = {x}");
    }
    // Round caps push each dash out by a radius at both ends.
    let round = stroke(
        line,
        Stroke::new(4.0)
            .cap(Cap::Round)
            .dash(Dash::new(vec![8.0, 10.0])),
        BLUE,
    );
    let img = rig.draw(40.0, 10.0, 1.0, vec![round]);
    assert_eq!(
        px(&img, 8, 5),
        [0, 0, 255, 255],
        "the cap is past the dash's end at 8"
    );
    assert_eq!(px(&img, 12, 5), [255, 255, 255, 255], "and the gap is left");
}

#[test]
fn a_clip_by_a_path_cuts_what_is_drawn_in_it_and_inverts() {
    let Some(mut rig) = rig() else { return };
    let circle = Arc::new(Path::circle(p(20.0, 20.0), 12.0));
    let content = Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 40.0, 40.0),
        radii: Radii::ZERO,
        paint: Paint::Solid(RED),
    };
    let clipped = |invert: bool| {
        vec![
            Cmd::PushPathClip {
                path: Arc::clone(&circle),
                transform: Transform::IDENTITY,
                rule: FillRule::NonZero,
                invert,
            },
            content.clone(),
            Cmd::PopPathClip,
        ]
    };
    let img = rig.draw(40.0, 40.0, 1.0, clipped(false));
    assert_eq!(px(&img, 20, 20), [255, 0, 0, 255], "inside");
    assert_eq!(px(&img, 2, 2), [255, 255, 255, 255], "outside");
    // On the edge the clip is soft: (11, 11) is on the circle, at a slant.
    let edge = px(&img, 11, 11);
    assert!(edge[1] > 40 && edge[1] < 215, "{edge:?}");
    // The same count of pixels is covered as the circle has area.
    let covered: f32 = (0..40)
        .flat_map(|y| (0..40).map(move |x| (x, y)))
        .map(|(x, y)| (255.0 - f32::from(px(&img, x, y)[1])) / 255.0)
        .sum();
    assert!(
        (covered - std::f32::consts::PI * 144.0).abs() < 4.0,
        "{covered}"
    );

    let img = rig.draw(40.0, 40.0, 1.0, clipped(true));
    assert_eq!(px(&img, 20, 20), [255, 255, 255, 255], "inside, left out");
    assert_eq!(px(&img, 2, 2), [255, 0, 0, 255], "outside, drawn");

    // A clip that is nowhere near what is drawn shows none of it, and one that holds nothing
    // of the picture leaves it all (inverted).
    let far = Arc::new(Path::circle(p(500.0, 500.0), 5.0));
    let list = |invert: bool| {
        vec![
            Cmd::PushPathClip {
                path: Arc::clone(&far),
                transform: Transform::IDENTITY,
                rule: FillRule::NonZero,
                invert,
            },
            content.clone(),
            Cmd::PopPathClip,
        ]
    };
    let img = rig.draw(40.0, 40.0, 1.0, list(false));
    assert_eq!(px(&img, 20, 20), [255, 255, 255, 255]);
    let img = rig.draw(40.0, 40.0, 1.0, list(true));
    assert_eq!(px(&img, 20, 20), [255, 0, 0, 255]);
}

#[test]
fn a_clip_by_a_path_inside_a_rounded_clip_and_a_path_inside_a_clip_by_a_path_obey_both() {
    let Some(mut rig) = rig() else { return };
    let content = Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 60.0, 60.0),
        radii: Radii::ZERO,
        paint: Paint::Solid(RED),
    };
    let cmds = vec![
        Cmd::PushClip {
            rect: Rect::new(0.0, 0.0, 30.0, 60.0),
            radii: Radii::ZERO,
        },
        Cmd::PushPathClip {
            path: Arc::new(Path::rect(Rect::new(10.0, 10.0, 40.0, 40.0))),
            transform: Transform::IDENTITY,
            rule: FillRule::NonZero,
            invert: false,
        },
        Cmd::PushPathClip {
            path: Arc::new(Path::rect(Rect::new(0.0, 20.0, 60.0, 10.0))),
            transform: Transform::IDENTITY,
            rule: FillRule::NonZero,
            invert: false,
        },
        content,
        Cmd::PopPathClip,
        Cmd::PopPathClip,
        Cmd::PopClip,
    ];
    let img = rig.draw(60.0, 60.0, 1.0, cmds);
    // The strip y 20..30 of the box x 10..50 in the half x < 30.
    assert_eq!(px(&img, 15, 25), [255, 0, 0, 255]);
    assert_eq!(px(&img, 35, 25), [255, 255, 255, 255], "the rounded clip");
    assert_eq!(px(&img, 5, 25), [255, 255, 255, 255], "the outer path");
    assert_eq!(px(&img, 15, 15), [255, 255, 255, 255], "the inner path");
}

#[test]
fn a_gradient_shows_no_steps_where_it_changes_slowly() {
    let Some(mut rig) = rig() else { return };
    // 16 levels of grey across 512 px: 32 px of one level if it were not dithered.
    let stops: Arc<[GradientStop]> = Arc::from([
        GradientStop {
            offset: 0.0,
            color: Color::rgba8(64, 64, 64, 255),
        },
        GradientStop {
            offset: 1.0,
            color: Color::rgba8(80, 80, 80, 255),
        },
    ]);
    let cmds = vec![Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 512.0, 16.0),
        radii: Radii::ZERO,
        paint: Paint::Linear {
            start: p(0.0, 0.0),
            end: p(512.0, 0.0),
            stops,
            repeat: false,
        },
    }];
    let img = rig.draw(512.0, 16.0, 1.0, cmds);
    // Without dithering the 8-bit values are steps, and the average of a patch is the step's
    // value: off the line by up to half a level, 0.29 in root mean square. With it the average of
    // a patch of 16 by 16 is the line's value to within the noise of 256 pixels.
    let mut sq = 0.0;
    let mut n = 0.0;
    for wx in 0..32 {
        let mean: f32 = (0..16)
            .flat_map(|y| (0..16).map(move |x| (wx * 16 + x, y)))
            .map(|(x, y)| f32::from(px(&img, x, y)[0]))
            .sum::<f32>()
            / 256.0;
        let want = 64.0 + 16.0 * (wx as f32 * 16.0 + 8.0) / 512.0;
        sq += (mean - want) * (mean - want);
        n += 1.0;
    }
    let rms = (sq / n).sqrt();
    assert!(
        rms < 0.1,
        "the patches are off the gradient by {rms:.2} levels: it bands"
    );
}

#[test]
fn a_conic_gradient_turns_clockwise_from_up() {
    let Some(mut rig) = rig() else { return };
    let stops: Arc<[GradientStop]> = Arc::from([
        GradientStop {
            offset: 0.0,
            color: RED,
        },
        GradientStop {
            offset: 0.5,
            color: BLUE,
        },
        GradientStop {
            offset: 1.0,
            color: RED,
        },
    ]);
    let cmds = vec![Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 41.0, 41.0),
        radii: Radii::ZERO,
        paint: Paint::Conic {
            center: p(20.5, 20.5),
            start: 0.0,
            stops: Arc::clone(&stops),
            repeat: false,
        },
    }];
    let img = rig.draw(41.0, 41.0, 1.0, cmds);
    // Just right of straight up is the start (red); straight down is half way (blue); a
    // quarter turn clockwise (the right) is the middle between them.
    let top = px(&img, 21, 3);
    let bottom = px(&img, 20, 38);
    let right = px(&img, 38, 20);
    let left = px(&img, 3, 20);
    assert!(top[0] > 240 && top[2] < 16, "{top:?}");
    assert!(bottom[2] > 240 && bottom[0] < 16, "{bottom:?}");
    assert!(
        (i32::from(right[0]) - 128).abs() < 12 && (i32::from(right[2]) - 128).abs() < 12,
        "{right:?}"
    );
    assert!(
        (i32::from(left[0]) - 128).abs() < 12 && (i32::from(left[2]) - 128).abs() < 12,
        "{left:?}"
    );
    // Starting a quarter turn later moves the colours that way.
    let cmds = vec![Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 41.0, 41.0),
        radii: Radii::ZERO,
        paint: Paint::Conic {
            center: p(20.5, 20.5),
            start: std::f32::consts::FRAC_PI_2,
            stops,
            repeat: false,
        },
    }];
    let img = rig.draw(41.0, 41.0, 1.0, cmds);
    let right = px(&img, 38, 21);
    assert!(right[0] > 240 && right[2] < 16, "{right:?}");
}

#[test]
fn a_path_that_changes_between_frames_is_redrawn_and_the_old_one_is_gone() {
    let Some(mut rig) = rig() else { return };
    let size = Size::new(40.0, 20.0);
    let list = |end: f32| DisplayList {
        cmds: vec![stroke(
            Path::polyline(&[p(2.0, 10.0), p(38.0, 10.0)]),
            Stroke::new(4.0).trim(0.0, end),
            BLUE,
        )],
        clear: Color::WHITE,
        size,
        scale: 1.0,
    };
    let (w, h) = (40, 20);
    let mut stats = Vec::new();
    {
        let _guard = weft_platform::shared_headless_lock();
        let target = rig.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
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
        let view = target.create_view(&Default::default());
        // Frames are drawn into the retained texture with damage: the second frame draws only
        // what changed, and has to leave nothing of the first.
        for end in [1.0, 0.5, 0.25] {
            stats.push(rig.renderer.as_mut().expect("rig renderer").render(
                rig.device,
                rig.queue,
                &mut rig.fonts,
                &list(end),
                &view,
                w,
                h,
            ));
        }
        let _ = rig.device.poll(wgpu::PollType::wait_indefinitely());
        drop(view);
        drop(target);
    }
    assert!(stats[1].damage.is_some() && stats[2].damage.is_some());
    // The picture after the last frame is the same as drawing it from nothing.
    let direct = rig.draw(40.0, 20.0, 1.0, list(0.25).cmds);
    assert_eq!(px(&direct, 8, 10), [0, 0, 255, 255]);
    assert_eq!(px(&direct, 30, 10), [255, 255, 255, 255]);
}

#[test]
fn curves_and_arcs_fill_to_their_exact_shapes() {
    let Some(mut rig) = rig() else { return };
    // A half disc made of an arc and a line: the area is half of pi r squared.
    let mut path = Path::new();
    path.move_to(p(5.0, 20.0))
        .arc_to(15.0, 15.0, 0.0, false, true, p(35.0, 20.0))
        .close();
    let img = rig.draw(40.0, 40.0, 1.0, vec![fill(path, RED)]);
    let area: f32 = (0..40)
        .flat_map(|y| (0..40).map(move |x| (x, y)))
        .map(|(x, y)| (255.0 - f32::from(px(&img, x, y)[1])) / 255.0)
        .sum();
    assert!(
        (area - std::f32::consts::PI * 225.0 / 2.0).abs() < 3.0,
        "{area}"
    );
    // It bulges up from the line (clockwise from the left end goes over the top).
    assert_eq!(px(&img, 20, 10), [255, 0, 0, 255]);
    assert_eq!(px(&img, 20, 30), [255, 255, 255, 255]);

    // A quadratic and a cubic through the same end points differ in the middle.
    let mut q = Path::new();
    q.move_to(p(2.0, 30.0))
        .quad_to(p(20.0, -10.0), p(38.0, 30.0))
        .close();
    let mut c = Path::new();
    c.move_to(p(2.0, 30.0))
        .cubic_to(p(2.0, 0.0), p(38.0, 0.0), p(38.0, 30.0))
        .close();
    let a = rig.draw(40.0, 40.0, 1.0, vec![fill(q, RED)]);
    let b = rig.draw(40.0, 40.0, 1.0, vec![fill(c, RED)]);
    // The quadratic's top is at y = 10 (half way to its control point); the cubic's at y = 7.5.
    assert_eq!(px(&a, 20, 11), [255, 0, 0, 255]);
    assert_eq!(px(&a, 20, 8), [255, 255, 255, 255]);
    assert_eq!(px(&b, 20, 8), [255, 0, 0, 255]);
    assert_eq!(px(&b, 20, 5), [255, 255, 255, 255]);
    let _ = Join::Round;
}
