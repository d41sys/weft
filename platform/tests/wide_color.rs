//! Drawing in Display P3: the numbers the GPU writes for a colour, a gradient and a picture when
//! the frame is in Display P3, against the same frame in sRGB.
//!
//! These draw with the machine's GPU; on one with none they say so and pass.

#![cfg(not(target_family = "wasm"))]

use std::sync::Arc;

use weft_base::{Color, Point, Radii, Rect, Size};
use weft_gfx::{
    Cmd, DisplayList, GradientStop, ImageData, OutputSpace, Paint, Renderer, RgbaImage,
};
use weft_text::FontSystem;

fn draw(space: OutputSpace, cmds: Vec<Cmd>) -> Option<RgbaImage> {
    let _guard = weft_platform::shared_headless_lock();
    let Ok((device, queue)) = weft_platform::shared_headless_device() else {
        eprintln!("no GPU adapter: skipped");
        return None;
    };
    let mut renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    renderer.set_output_space(space);
    let list = DisplayList {
        cmds,
        clear: Color::WHITE,
        size: Size::new(16.0, 16.0),
        scale: 1.0,
    };
    let img = renderer.render_to_image(device, queue, &mut FontSystem::new(), &list);
    renderer.release();
    drop(renderer);
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    Some(img)
}

fn fill(color: Color) -> Vec<Cmd> {
    vec![Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 16.0, 16.0),
        radii: Radii::default(),
        paint: Paint::Solid(color),
    }]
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

fn near(a: [u8; 4], b: [u8; 4]) {
    assert!(
        a.iter().zip(&b).all(|(x, y)| x.abs_diff(*y) <= 1),
        "{a:?} is not {b:?}"
    );
}

#[test]
fn an_srgb_colour_is_drawn_as_it_is_in_srgb_and_converted_in_display_p3() {
    let c = Color::rgba8(204, 51, 51, 255);
    let Some(srgb) = draw(OutputSpace::Srgb, fill(c)) else {
        return;
    };
    near(px(&srgb, 8, 8), [204, 51, 51, 255]);
    assert_eq!(srgb.space, OutputSpace::Srgb);
    let p3 = draw(OutputSpace::DisplayP3, fill(c)).unwrap();
    assert_eq!(p3.space, OutputSpace::DisplayP3);
    near(px(&p3, 8, 8), c.to_display_p3().to_rgba8());
    // A saturated sRGB red is a less saturated number in the wider gamut.
    assert!(px(&p3, 8, 8)[0] < 204 && px(&p3, 8, 8)[1] > 51);
}

#[test]
fn a_colour_beyond_srgb_is_held_to_srgb_and_drawn_whole_in_display_p3() {
    let wide = Color::display_p3(0.2, 0.9, 0.4, 1.0);
    assert!(!wide.in_srgb());
    let Some(srgb) = draw(OutputSpace::Srgb, fill(wide)) else {
        return;
    };
    near(px(&srgb, 8, 8), wide.clamped().to_rgba8());
    let p3 = draw(OutputSpace::DisplayP3, fill(wide)).unwrap();
    near(px(&p3, 8, 8), [51, 230, 102, 255]);
}

#[test]
fn greys_and_black_and_white_are_the_same_numbers_in_both_spaces() {
    for v in [0u8, 77, 128, 255] {
        let c = Color::rgba8(v, v, v, 255);
        let Some(srgb) = draw(OutputSpace::Srgb, fill(c)) else {
            return;
        };
        let p3 = draw(OutputSpace::DisplayP3, fill(c)).unwrap();
        near(px(&srgb, 3, 3), [v, v, v, 255]);
        near(px(&p3, 3, 3), [v, v, v, 255]);
    }
}

#[test]
fn the_stops_of_a_gradient_are_converted_like_a_colour() {
    let stops: Arc<[GradientStop]> = Arc::new([
        GradientStop {
            offset: 0.0,
            color: Color::rgba8(204, 51, 51, 255),
        },
        GradientStop {
            offset: 1.0,
            color: Color::rgba8(204, 51, 51, 255),
        },
    ]);
    let cmds = vec![Cmd::Rect {
        rect: Rect::new(0.0, 0.0, 16.0, 16.0),
        radii: Radii::default(),
        paint: Paint::Linear {
            start: Point::new(0.0, 0.0),
            end: Point::new(16.0, 0.0),
            stops,
            repeat: false,
        },
    }];
    let Some(p3) = draw(OutputSpace::DisplayP3, cmds) else {
        return;
    };
    near(
        px(&p3, 8, 8),
        Color::rgba8(204, 51, 51, 255).to_display_p3().to_rgba8(),
    );
}

#[test]
fn a_picture_is_converted_from_srgb_and_a_half_covered_pixel_keeps_its_cover() {
    let image = ImageData::new(1, 1, vec![204, 51, 51, 255]);
    let cmds = vec![Cmd::Image {
        rect: Rect::new(0.0, 0.0, 16.0, 16.0),
        radii: Radii::default(),
        image,
        opacity: 1.0,
        tint: None,
        exact: false,
    }];
    let Some(srgb) = draw(OutputSpace::Srgb, cmds.clone()) else {
        return;
    };
    near(px(&srgb, 8, 8), [204, 51, 51, 255]);
    let p3 = draw(OutputSpace::DisplayP3, cmds).unwrap();
    near(
        px(&p3, 8, 8),
        Color::rgba8(204, 51, 51, 255).to_display_p3().to_rgba8(),
    );
    // Half transparent: premultiplied (102, 25, 25, 128), straight again after the conversion.
    let half = vec![Cmd::Image {
        rect: Rect::new(0.0, 0.0, 16.0, 16.0),
        radii: Radii::default(),
        image: ImageData::new(1, 1, vec![102, 26, 26, 128]),
        opacity: 1.0,
        tint: None,
        exact: false,
    }];
    let p3 = draw(OutputSpace::DisplayP3, half).unwrap();
    let want = Color::rgba8(204, 52, 52, 128).to_display_p3();
    let got = px(&p3, 8, 8);
    // Over white: what a half covered pixel of the wide colour leaves.
    let over = |c: f32| (c * 0.5 + 0.5 * 1.0).clamp(0.0, 1.0) * 255.0;
    near(
        got,
        [
            over(want.r) as u8,
            over(want.g) as u8,
            over(want.b) as u8,
            255,
        ],
    );
}
