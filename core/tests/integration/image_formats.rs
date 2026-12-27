//! Pictures in every format the decoder reads, the colours they come out in, animation, the
//! copy of a picture drawn at a size, and what the cache keeps.

use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;

use weft_core::{Cx, El, Picture, PictureState, Runtime, col, el, image};
use weft_gfx::{Cmd, ImageData};

const WAIT: Duration = Duration::from_secs(10);

struct App {
    pictures: Vec<Picture>,
    /// Which of them the view shows, if one.
    shown: Option<usize>,
    size: Option<f32>,
}

fn view(s: &App, _: &Cx) -> El<App> {
    match s.shown {
        Some(i) => {
            let mut img = image::<App>(&s.pictures[i]).key("img").label("A picture");
            if let Some(w) = s.size {
                img = img.size(w, w);
            }
            col().child(img)
        }
        None => col().child(el()),
    }
}

fn runtime_at(
    pictures: Vec<Picture>,
    shown: Option<usize>,
    size: Option<f32>,
    scale: f32,
) -> Runtime<App> {
    Runtime::new(
        App {
            pictures,
            shown,
            size,
        },
        view,
        (400.0, 400.0),
        scale,
        false,
    )
}

fn runtime(bytes: Vec<u8>) -> Runtime<App> {
    let mut rt = runtime_at(vec![Picture::from_bytes(bytes)], Some(0), None, 1.0);
    assert!(rt.wait_for_pictures(WAIT));
    rt
}

fn drawn(rt: &mut Runtime<App>) -> Arc<ImageData> {
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Image { image, .. } => Some(Arc::clone(image)),
            _ => None,
        })
        .expect("a picture is drawn")
}

fn px(d: &ImageData, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * d.width + x) * 4) as usize;
    d.rgba[at..at + 4].try_into().unwrap()
}

fn near(a: [u8; 4], b: [u8; 4], by: i32) -> bool {
    a.iter()
        .zip(&b)
        .all(|(x, y)| (i32::from(*x) - i32::from(*y)).abs() <= by)
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

// ---- GIF files made here, frame by frame ----

const PALETTE: [u8; 12] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];

struct GifFrame {
    colour: u8,
    /// Hundredths of a second.
    delay: u16,
    dispose: gif::DisposalMethod,
    /// `(left, top, width, height)`; the whole screen when it is none.
    rect: Option<(u16, u16, u16, u16)>,
    /// The index in the palette that is transparent.
    clear: Option<u8>,
}

impl GifFrame {
    fn new(colour: u8, delay: u16) -> GifFrame {
        GifFrame {
            colour,
            delay,
            dispose: gif::DisposalMethod::Keep,
            rect: None,
            clear: None,
        }
    }
}

fn gif_bytes(w: u16, h: u16, frames: &[GifFrame], repeat: Option<gif::Repeat>) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = gif::Encoder::new(&mut out, w, h, &PALETTE).unwrap();
        if let Some(r) = repeat {
            e.set_repeat(r).unwrap();
        }
        for f in frames {
            let (left, top, fw, fh) = f.rect.unwrap_or((0, 0, w, h));
            let pixels = vec![f.colour; usize::from(fw) * usize::from(fh)];
            let mut frame = gif::Frame::from_palette_pixels(fw, fh, pixels, PALETTE, f.clear);
            frame.left = left;
            frame.top = top;
            frame.delay = f.delay;
            frame.dispose = f.dispose;
            e.write_frame(&frame).unwrap();
        }
    }
    out
}

fn rgb_cycle(delays: [u16; 3], repeat: Option<gif::Repeat>) -> Vec<u8> {
    gif_bytes(
        4,
        4,
        &[
            GifFrame::new(0, delays[0]),
            GifFrame::new(1, delays[1]),
            GifFrame::new(2, delays[2]),
        ],
        repeat,
    )
}

fn first_px(rt: &mut Runtime<App>) -> [u8; 4] {
    px(&drawn(rt), 0, 0)
}

#[test]
fn a_gif_decodes_its_first_frame() {
    let mut rt = runtime(rgb_cycle([10, 20, 30], Some(gif::Repeat::Infinite)));
    assert_eq!(
        state(&mut rt, 0),
        PictureState::Ready {
            width: 4,
            height: 4
        }
    );
    assert_eq!(first_px(&mut rt), RED);
}

#[test]
fn a_gif_plays_each_frame_for_its_delay_and_loops() {
    let mut rt = runtime(rgb_cycle([10, 20, 30], Some(gif::Repeat::Infinite)));
    assert!(rt.is_animating());
    assert!(
        !rt.is_settling(),
        "a picture that loops for ever is not waited for"
    );
    // Red lasts 100 ms, green 200 ms, blue 300 ms.
    rt.advance(0.09);
    assert_eq!(first_px(&mut rt), RED);
    rt.advance(0.02);
    assert_eq!(first_px(&mut rt), GREEN);
    rt.advance(0.18);
    assert_eq!(first_px(&mut rt), GREEN);
    rt.advance(0.03);
    assert_eq!(first_px(&mut rt), BLUE);
    rt.advance(0.27);
    assert_eq!(first_px(&mut rt), BLUE);
    rt.advance(0.02);
    assert_eq!(first_px(&mut rt), RED, "round again");
    // A long step lands where the time says, not one frame on.
    rt.advance(1.3);
    assert!(rt.is_animating());
    assert_eq!(first_px(&mut rt), GREEN);
}

#[test]
fn a_window_that_sleeps_between_frames_is_told_when_the_next_is_due() {
    let mut rt = runtime(rgb_cycle([10, 20, 30], Some(gif::Repeat::Infinite)));
    let d = rt.frame_delay().expect("only the picture moves");
    assert!((d - 0.1).abs() < 1e-4, "{d}");
    rt.advance(0.04);
    let d = rt.frame_delay().unwrap();
    assert!((d - 0.06).abs() < 1e-3, "{d}");
    rt.advance(0.06);
    let d = rt.frame_delay().unwrap();
    assert!((d - 0.2).abs() < 1e-3, "{d}");
}

#[test]
fn a_frame_with_no_delay_lasts_a_tenth_of_a_second() {
    let mut rt = runtime(rgb_cycle([0, 1, 5], Some(gif::Repeat::Infinite)));
    rt.advance(0.09);
    assert_eq!(first_px(&mut rt), RED);
    rt.advance(0.02);
    assert_eq!(
        first_px(&mut rt),
        GREEN,
        "0 and 10 ms were made for a fast machine"
    );
    rt.advance(0.1);
    assert_eq!(first_px(&mut rt), BLUE);
}

#[test]
fn a_gif_that_loops_a_number_of_times_holds_its_last_frame() {
    // A count of one repeat: it plays twice.
    let mut rt = runtime(rgb_cycle([10, 10, 10], Some(gif::Repeat::Finite(1))));
    rt.advance(0.35);
    assert_eq!(first_px(&mut rt), RED, "second time through");
    rt.advance(0.2);
    assert_eq!(first_px(&mut rt), BLUE);
    assert!(rt.is_animating());
    rt.advance(0.1);
    assert_eq!(first_px(&mut rt), BLUE);
    assert!(!rt.is_animating(), "it has played as often as it should");
    rt.advance(5.0);
    assert_eq!(first_px(&mut rt), BLUE);

    // With no count at all it plays once.
    let mut rt = runtime(rgb_cycle([10, 10, 10], None));
    rt.advance(0.35);
    assert_eq!(first_px(&mut rt), BLUE);
    assert!(!rt.is_animating());
}

#[test]
fn a_hidden_window_does_not_play_and_goes_on_where_it_was() {
    let mut rt = runtime(rgb_cycle([10, 10, 10], Some(gif::Repeat::Infinite)));
    rt.advance(0.15);
    assert_eq!(first_px(&mut rt), GREEN);
    rt.set_hidden(true);
    assert!(
        !rt.is_animating(),
        "nothing asks for frames while it is hidden"
    );
    assert!(rt.frame_delay().is_none());
    rt.advance(10.0);
    assert_eq!(first_px(&mut rt), GREEN);
    rt.set_hidden(false);
    assert!(rt.is_animating());
    rt.advance(0.1);
    assert_eq!(first_px(&mut rt), BLUE);
}

#[test]
fn reduced_motion_holds_the_first_frame_and_plays_again_when_it_ends() {
    let mut rt = runtime(rgb_cycle([10, 10, 10], Some(gif::Repeat::Infinite)));
    rt.advance(0.15);
    assert_eq!(first_px(&mut rt), GREEN);
    rt.set_reduced_motion(true);
    assert_eq!(first_px(&mut rt), RED, "back to the first frame");
    assert!(!rt.is_animating());
    rt.advance(3.0);
    assert_eq!(first_px(&mut rt), RED);
    rt.set_reduced_motion(false);
    assert!(rt.is_animating());
    rt.advance(0.15);
    assert_eq!(first_px(&mut rt), GREEN);

    // One that is decoded while motion is reduced is held from the start.
    let mut rt = runtime_at(
        vec![Picture::from_bytes(rgb_cycle(
            [10, 10, 10],
            Some(gif::Repeat::Infinite),
        ))],
        Some(0),
        None,
        1.0,
    );
    rt.set_reduced_motion(true);
    assert!(rt.wait_for_pictures(WAIT));
    rt.advance(1.0);
    assert_eq!(first_px(&mut rt), RED);
    assert!(!rt.is_animating());
}

#[test]
fn a_frame_is_drawn_on_what_the_ones_before_left() {
    // The second frame is a 2 x 2 patch of blue, with one corner transparent, kept on top.
    let frames = [
        GifFrame::new(0, 10),
        GifFrame {
            rect: Some((1, 1, 2, 2)),
            clear: Some(2),
            ..GifFrame::new(2, 10)
        },
    ];
    let mut rt = runtime(gif_bytes(4, 4, &frames, Some(gif::Repeat::Infinite)));
    rt.advance(0.11);
    let d = drawn(&mut rt);
    assert_eq!(px(&d, 0, 0), RED);
    assert_eq!(px(&d, 3, 3), RED);

    // The same patch in a colour that is not transparent covers the red under it.
    let frames = [
        GifFrame::new(0, 10),
        GifFrame {
            rect: Some((1, 1, 2, 2)),
            ..GifFrame::new(2, 10)
        },
    ];
    let mut rt = runtime(gif_bytes(4, 4, &frames, Some(gif::Repeat::Infinite)));
    rt.advance(0.11);
    let d = drawn(&mut rt);
    assert_eq!(px(&d, 0, 0), RED);
    assert_eq!(px(&d, 1, 1), BLUE);
    assert_eq!(px(&d, 2, 2), BLUE);
    assert_eq!(px(&d, 3, 3), RED);
}

#[test]
fn a_frame_disposed_to_the_background_leaves_nothing_behind() {
    let frames = [
        GifFrame {
            rect: Some((0, 0, 2, 2)),
            dispose: gif::DisposalMethod::Background,
            ..GifFrame::new(0, 10)
        },
        GifFrame {
            rect: Some((2, 2, 2, 2)),
            ..GifFrame::new(2, 10)
        },
    ];
    let mut rt = runtime(gif_bytes(4, 4, &frames, Some(gif::Repeat::Infinite)));
    assert_eq!(px(&drawn(&mut rt), 0, 0), RED);
    rt.advance(0.11);
    let d = drawn(&mut rt);
    assert_eq!(px(&d, 0, 0), [0, 0, 0, 0], "cleared to transparent");
    assert_eq!(px(&d, 3, 3), BLUE);
}

#[test]
fn a_still_gif_is_a_still() {
    let mut rt = runtime(gif_bytes(4, 4, &[GifFrame::new(1, 10)], None));
    assert_eq!(first_px(&mut rt), GREEN);
    assert!(!rt.is_animating());
}

#[test]
fn a_picture_that_is_larger_than_the_budget_fails_before_it_is_decoded() {
    // A GIF that says it is 60000 x 60000 px, and nothing after.
    let mut gif = b"GIF89a".to_vec();
    gif.extend_from_slice(&60000u16.to_le_bytes());
    gif.extend_from_slice(&60000u16.to_le_bytes());
    // No colour table; a first image of one pixel; nothing the file says is read after the size.
    gif.extend_from_slice(&[0, 0, 0]);
    gif.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 1, 0x44, 0, b';']);
    let pic = Picture::from_bytes(gif);
    let mut rt = runtime_at(vec![pic.clone()], Some(0), None, 1.0);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(
        matches!(rt.picture_state(&pic), PictureState::Failed(m) if m.contains("too large")),
        "{:?}",
        rt.picture_state(&pic)
    );

    // And a PNG of 12000 x 12000 px, which is a small file.
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, 12000, 12000);
        e.set_color(png::ColorType::Grayscale);
        e.set_depth(png::BitDepth::One);
        e.set_compression(png::Compression::Fastest);
        let mut w = e.write_header().unwrap();
        w.write_image_data(&vec![0u8; 12000 / 8 * 12000]).unwrap();
    }
    let pic = Picture::from_bytes(png);
    let mut rt = runtime_at(vec![pic.clone()], Some(0), None, 1.0);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(
        matches!(rt.picture_state(&pic), PictureState::Failed(m) if m.contains("too large")),
        "{:?}",
        rt.picture_state(&pic)
    );
}

// ---- WebP ----

#[test]
fn a_lossy_webp_is_decoded() {
    let mut rt = runtime(fixture("lossy.webp"));
    let d = drawn(&mut rt);
    assert_eq!((d.width, d.height), (16, 8));
    let (l, r) = (px(&d, 2, 4), px(&d, 13, 4));
    assert!(l[0] > 180 && l[1] < 70 && l[2] < 70 && l[3] == 255, "{l:?}");
    assert!(r[2] > 180 && r[0] < 70 && r[1] < 70 && r[3] == 255, "{r:?}");
}

#[test]
fn a_lossless_webp_is_decoded_exactly() {
    let mut data = Vec::new();
    let pixels: Vec<u8> = (0..16u32 * 8)
        .flat_map(|i| [(i * 2) as u8, 40, 200, if i == 0 { 100 } else { 255 }])
        .collect();
    image_webp::WebPEncoder::new(&mut data)
        .encode(&pixels, 16, 8, image_webp::ColorType::Rgba8)
        .unwrap();
    let mut rt = runtime(data);
    let d = drawn(&mut rt);
    assert_eq!((d.width, d.height), (16, 8));
    // Premultiplied: the first pixel has an alpha of 100.
    assert_eq!(px(&d, 0, 0), [0, 16, 78, 100]);
    assert_eq!(px(&d, 5, 0), [10, 40, 200, 255]);
}

#[test]
fn an_animated_webp_plays() {
    let mut rt = runtime(fixture("anim.webp"));
    assert!(rt.is_animating());
    assert_eq!(first_px(&mut rt), RED);
    // Lossless, but written by an encoder that may be a step off.
    let is = |rt: &mut Runtime<App>, c: [u8; 4]| near(first_px(rt), c, 2);
    rt.advance(0.11);
    assert!(is(&mut rt, GREEN));
    rt.advance(0.1);
    assert!(is(&mut rt, BLUE));
    rt.advance(0.1);
    assert!(is(&mut rt, RED), "it loops for ever");
    rt.set_reduced_motion(true);
    rt.advance(0.15);
    assert!(is(&mut rt, RED));
}

// ---- HEIC ----

#[cfg(target_os = "macos")]
#[test]
fn a_heic_picture_is_decoded_by_the_system() {
    let mut rt = runtime(fixture("two_halves.heic"));
    let d = drawn(&mut rt);
    assert_eq!((d.width, d.height), (16, 8));
    let (l, r) = (px(&d, 2, 4), px(&d, 13, 4));
    assert!(l[0] > 170 && l[1] < 80 && l[2] < 80 && l[3] == 255, "{l:?}");
    assert!(r[2] > 170 && r[0] < 80 && r[1] < 80 && r[3] == 255, "{r:?}");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn a_heic_picture_fails_saying_there_is_no_system_decoder() {
    let pic = Picture::from_bytes(fixture("two_halves.heic"));
    let mut rt = runtime_at(vec![pic.clone()], Some(0), None, 1.0);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(matches!(rt.picture_state(&pic), PictureState::Failed(m) if m.contains("HEIC")));
}

// ---- Colour profiles ----

fn s15(v: f64) -> [u8; 4] {
    ((v * 65536.0).round() as i32).to_be_bytes()
}

fn xyz_tag(v: [f64; 3]) -> Vec<u8> {
    let mut t = b"XYZ \0\0\0\0".to_vec();
    for c in v {
        t.extend(s15(c));
    }
    t
}

fn gamma_tag(g: f64) -> Vec<u8> {
    let mut t = b"curv\0\0\0\0\0\0\0\x01".to_vec();
    t.extend(((g * 256.0).round() as u16).to_be_bytes());
    t.extend([0, 0]);
    t
}

/// The sRGB curve as the parametric curve of type 3.
fn srgb_curve() -> Vec<u8> {
    let mut t = b"para\0\0\0\0\0\x03\0\0".to_vec();
    for v in [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045] {
        t.extend(s15(v));
    }
    t
}

/// An RGB profile of these primaries (as XYZ adapted to D50) and curve.
fn profile(primaries: [[f64; 3]; 3], curve: Vec<u8>) -> Vec<u8> {
    let tags: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"rXYZ", xyz_tag(primaries[0])),
        (b"gXYZ", xyz_tag(primaries[1])),
        (b"bXYZ", xyz_tag(primaries[2])),
        (b"rTRC", curve.clone()),
        (b"gTRC", curve.clone()),
        (b"bTRC", curve),
    ];
    let base = 128 + 4 + 12 * tags.len();
    let mut table = (tags.len() as u32).to_be_bytes().to_vec();
    let mut body = Vec::new();
    for (sig, data) in &tags {
        table.extend(*sig);
        table.extend(((base + body.len()) as u32).to_be_bytes());
        table.extend((data.len() as u32).to_be_bytes());
        body.extend(data);
        while body.len() % 4 != 0 {
            body.push(0);
        }
    }
    let mut head = vec![0u8; 128];
    head[..4].copy_from_slice(&((128 + table.len() + body.len()) as u32).to_be_bytes());
    head[8..12].copy_from_slice(&0x0240_0000u32.to_be_bytes());
    head[12..16].copy_from_slice(b"mntr");
    head[16..20].copy_from_slice(b"RGB ");
    head[20..24].copy_from_slice(b"XYZ ");
    head[36..40].copy_from_slice(b"acsp");
    head[68..72].copy_from_slice(&s15(0.9642));
    head[72..76].copy_from_slice(&s15(1.0));
    head[76..80].copy_from_slice(&s15(0.8249));
    [head, table, body].concat()
}

const SRGB: [[f64; 3]; 3] = [
    [0.43607, 0.22249, 0.01392],
    [0.38515, 0.71687, 0.09708],
    [0.14307, 0.06061, 0.71410],
];
const DISPLAY_P3: [[f64; 3]; 3] = [
    [0.51512, 0.24120, -0.00105],
    [0.29198, 0.69225, 0.04189],
    [0.15710, 0.06657, 0.78407],
];

/// A 2 x 2 PNG of one colour that carries `profile`.
fn png_with(profile: Vec<u8>, rgb: [u8; 3]) -> Vec<u8> {
    let mut info = png::Info::with_size(2, 2);
    info.color_type = png::ColorType::Rgba;
    info.bit_depth = png::BitDepth::Eight;
    info.icc_profile = Some(Cow::Owned(profile));
    let mut out = Vec::new();
    {
        let mut w = png::Encoder::with_info(&mut out, info)
            .unwrap()
            .write_header()
            .unwrap();
        let px = [rgb[0], rgb[1], rgb[2], 255];
        w.write_image_data(&px.repeat(4)).unwrap();
    }
    out
}

#[test]
fn a_picture_in_display_p3_is_converted_to_srgb() {
    let p3 = profile(DISPLAY_P3, srgb_curve());
    let mut rt = runtime(png_with(p3.clone(), [200, 100, 50]));
    let c = px(&drawn(&mut rt), 0, 0);
    // The same colour in sRGB primaries, worked out apart from the code.
    assert!(near(c, [215, 93, 31, 255], 2), "{c:?}");

    // A colour that sRGB cannot show is cut at the edge of it.
    let mut rt = runtime(png_with(p3.clone(), [60, 200, 120]));
    let c = px(&drawn(&mut rt), 0, 0);
    assert!(near(c, [0, 203, 111, 255], 2), "{c:?}");

    // Greys stay grey: the white of both is the same.
    let mut rt = runtime(png_with(p3, [128, 128, 128]));
    let c = px(&drawn(&mut rt), 0, 0);
    assert!(near(c, [128, 128, 128, 255], 1), "{c:?}");
}

#[test]
fn a_linear_profile_is_encoded_with_the_curve_of_srgb() {
    // Half the light is not half the code: 128 of linear light is 188 of sRGB.
    let linear = profile(SRGB, gamma_tag(1.0));
    let mut rt = runtime(png_with(linear, [128, 128, 128]));
    let c = px(&drawn(&mut rt), 0, 0);
    assert!(near(c, [188, 188, 188, 255], 1), "{c:?}");
}

#[test]
fn a_picture_that_is_srgb_already_is_left_alone() {
    let srgb = profile(SRGB, srgb_curve());
    let mut rt = runtime(png_with(srgb, [200, 100, 50]));
    assert_eq!(px(&drawn(&mut rt), 1, 1), [200, 100, 50, 255]);
}

#[test]
fn a_profile_that_is_not_one_of_matrices_is_ignored() {
    let mut rt = runtime(png_with(b"not a profile at all".to_vec(), [200, 100, 50]));
    assert_eq!(px(&drawn(&mut rt), 0, 0), [200, 100, 50, 255]);
}

#[test]
fn the_profile_of_a_webp_is_read_too() {
    // 4 x 4 of grey 128 that carries the linear profile.
    let mut rt = runtime(fixture("gray_linear.webp"));
    let c = px(&drawn(&mut rt), 1, 1);
    assert!(near(c, [188, 188, 188, 255], 1), "{c:?}");
}

// ---- Mip levels ----

/// 64 x 64, one pixel black and the next white, as a chessboard.
fn chessboard() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut w = png::Encoder::new(&mut out, 64, 64);
        w.set_color(png::ColorType::Rgb);
        w.set_depth(png::BitDepth::Eight);
        let mut w = w.write_header().unwrap();
        let mut data = Vec::new();
        for y in 0..64 {
            for x in 0..64 {
                let v = if (x + y) % 2 == 0 { 0 } else { 255 };
                data.extend([v, v, v]);
            }
        }
        w.write_image_data(&data).unwrap();
    }
    out
}

fn level_drawn_at(size: f32, scale: f32) -> (Arc<ImageData>, bool) {
    let mut rt = runtime_at(
        vec![Picture::from_bytes(chessboard())],
        Some(0),
        Some(size),
        scale,
    );
    assert!(rt.wait_for_pictures(WAIT));
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Image { image, exact, .. } => Some((Arc::clone(image), *exact)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_picture_drawn_small_is_taken_from_a_half_size_copy_and_is_not_aliased() {
    let (d, _) = level_drawn_at(16.0, 1.0);
    assert_eq!((d.width, d.height), (16, 16));
    // Every pixel of the chessboard is the mean of what it covers, not black or white.
    for (x, y) in [(0, 0), (5, 9), (15, 15)] {
        assert!(
            near(px(&d, x, y), [128, 128, 128, 255], 1),
            "{:?}",
            px(&d, x, y)
        );
    }
}

#[test]
fn the_copy_is_chosen_by_the_size_drawn_in_device_pixels() {
    // 16 px at a scale of 2 is 32 device px: the copy of 32.
    let (d, exact) = level_drawn_at(16.0, 2.0);
    assert_eq!(d.width, 32);
    assert!(exact, "one texel for each device pixel");
    // The whole picture, with a pixel for a pixel.
    let (d, exact) = level_drawn_at(64.0, 1.0);
    assert_eq!(d.width, 64);
    assert!(exact);
    // Between two copies: the larger, so nothing is made larger than it was.
    let (d, exact) = level_drawn_at(20.0, 1.0);
    assert_eq!(d.width, 32);
    assert!(!exact);
    // Larger than the picture: the picture.
    let (d, _) = level_drawn_at(150.0, 1.0);
    assert_eq!(d.width, 64);
    // Very small.
    let (d, _) = level_drawn_at(1.0, 1.0);
    assert_eq!(d.width, 1);
}

// ---- The cache ----

fn small_png() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut w = png::Encoder::new(&mut out, 16, 8);
        w.set_color(png::ColorType::Rgba);
        w.set_depth(png::BitDepth::Eight);
        let mut w = w.write_header().unwrap();
        w.write_image_data(&[200u8; 16 * 8 * 4]).unwrap();
    }
    out
}

/// What a 16 x 8 picture takes with its copies: 16x8, 8x4, 4x2, 2x1 and 1x1 px, 4 bytes each.
const SMALL: usize = (128 + 32 + 8 + 2 + 1) * 4;

fn three() -> Runtime<App> {
    let pictures = (0..3).map(|_| Picture::from_bytes(small_png())).collect();
    runtime_at(pictures, None, None, 1.0)
}

fn show(rt: &mut Runtime<App>, which: usize) {
    rt.update(|s, _| s.shown = Some(which));
    assert!(rt.wait_for_pictures(WAIT));
}

fn state(rt: &mut Runtime<App>, which: usize) -> PictureState {
    let p = rt.update(|s, _| s.pictures[which].clone());
    rt.picture_state(&p)
}

fn is_ready(rt: &mut Runtime<App>, which: usize) -> bool {
    matches!(state(rt, which), PictureState::Ready { .. })
}

#[test]
fn the_cache_counts_every_copy_of_every_frame() {
    let mut rt = three();
    show(&mut rt, 0);
    assert_eq!(rt.picture_cache_bytes(), SMALL);
    let mut rt = runtime(rgb_cycle([10, 10, 10], None));
    // Three frames of 4 x 4, and their copies of 2 x 2 and 1 x 1.
    assert_eq!(rt.picture_cache_bytes(), 3 * (16 + 4 + 1) * 4);
    let _ = first_px(&mut rt);
}

#[test]
fn pictures_no_view_shows_are_kept_until_the_cache_is_full_then_the_oldest_go() {
    let mut rt = three();
    rt.set_picture_cache_limit(2 * SMALL + 10);
    show(&mut rt, 0);
    show(&mut rt, 1);
    assert!(is_ready(&mut rt, 0), "kept while there is room");
    assert!(is_ready(&mut rt, 1));
    assert_eq!(rt.picture_cache_bytes(), 2 * SMALL);

    show(&mut rt, 2);
    assert!(
        !is_ready(&mut rt, 0),
        "the one shown longest ago is dropped"
    );
    assert!(is_ready(&mut rt, 1));
    assert!(is_ready(&mut rt, 2));
    assert_eq!(rt.picture_cache_bytes(), 2 * SMALL);

    // One that is shown again is the newest.
    show(&mut rt, 1);
    show(&mut rt, 0);
    assert!(is_ready(&mut rt, 0));
    assert!(is_ready(&mut rt, 1));
    assert!(!is_ready(&mut rt, 2), "2 was the oldest then");
}

#[test]
fn a_picture_a_view_shows_is_not_dropped_whatever_the_limit() {
    let mut rt = three();
    show(&mut rt, 0);
    show(&mut rt, 1);
    rt.set_picture_cache_limit(0);
    assert!(!is_ready(&mut rt, 0));
    assert!(is_ready(&mut rt, 1), "on screen");
    assert_eq!(rt.picture_cache_bytes(), SMALL);
    // And it is still drawn.
    assert_eq!(drawn(&mut rt).width, 16);
}

#[test]
fn a_picture_dropped_from_the_cache_is_decoded_again_when_shown() {
    let mut rt = three();
    rt.set_picture_cache_limit(SMALL + 10);
    show(&mut rt, 0);
    show(&mut rt, 1);
    assert!(!is_ready(&mut rt, 0));
    show(&mut rt, 0);
    assert!(is_ready(&mut rt, 0));
    assert!(!is_ready(&mut rt, 1));
}
