//! Picture files to pixels: PNG, JPEG, GIF and WebP here, HEIC through the system's decoder
//! (`heic`). What a file says it is is told from its first bytes, not its name.
//!
//! Every decoder reads the size first, and a picture of more pixels than `MAX_PIXELS` fails
//! before any is decoded. What is decoded is reduced by a whole factor to no fewer pixels than
//! the longest side it is wanted at (`want`, in device px; `MAX_SIDE` at most), turned upright,
//! brought to sRGB from the profile it carries, and premultiplied; the mip levels are made last
//! (`Decoded`). A picture drawn small is so decoded small: the reduction is done on the pixels as
//! they come, and the whole picture is not kept. A picture that is then drawn larger is decoded
//! again (see `Pictures`).

use std::io::Cursor;

use super::decoded::{Decoded, Loops};
use super::{heic, icc};

/// The longest side a decoded picture keeps, in px: a larger one is reduced by a whole factor
/// as it is decoded, so that a photograph costs what a screen can show of it.
pub(crate) const MAX_SIDE: u32 = 4096;

/// Maximum compressed input bytes accepted for a single picture (64 MiB).
pub(crate) const MAX_COMPRESSED_BYTES: usize = 64 << 20;

/// Maximum single axis dimension accepted from a picture header before pixel allocation.
pub(crate) const MAX_DIMENSION: u32 = 32_768;

/// The most pixels a picture may have, checked from its header before it is decoded: one more
/// would need hundreds of megabytes for what a window cannot show.
pub(crate) const MAX_PIXELS: u64 = 100_000_000;

/// The most pixels all the frames of an animation may have together. An animation over it is
/// shown as its first frame, which does not move.
pub(crate) const MAX_ANIMATION_PIXELS: u64 = 32_000_000;

/// Maximum frames kept for an animated picture (GIF / WebP); animations with more fall back to
/// their first frame to prevent tiny-dimension frame-count bombs.
pub(crate) const MAX_FRAMES: usize = 512;

/// Maximum ICC colour profile bytes accepted.
const MAX_ICC_BYTES: usize = 4 << 20;

/// Maximum bytes the PNG decoder may allocate for headers, chunks, and pixel buffers.
const MAX_PNG_DECODE_BYTES: usize = 256 << 20;

/// Maximum progressive JPEG scans allowed (blocks progressive scan CPU bombs).
const MAX_JPEG_SCANS: usize = 64;

/// A decoded frame before it is made ready: straight alpha, the profile it came in, and how the
/// camera held it.
struct Raw {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    profile: Option<Vec<u8>>,
    turn: u16,
}

/// Fails a picture of too many pixels or extreme dimensions.
pub(crate) fn check_size(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err("the picture has no size".into());
    }
    if w > MAX_DIMENSION || h > MAX_DIMENSION {
        return Err(format!(
            "the picture dimension is too large: {w} x {h} px (at most {MAX_DIMENSION} px per side)"
        ));
    }
    let pixels = u64::from(w) * u64::from(h);
    if pixels > MAX_PIXELS {
        return Err(format!(
            "the picture is too large: {w} x {h} px (at most {} million pixels)",
            MAX_PIXELS / 1_000_000
        ));
    }
    Ok(())
}

/// The picture in the bytes of a file, with at least `want` px on its longest side (or all of
/// them when it has fewer; `u32::MAX` for as many as `MAX_SIDE` allows).
pub(crate) fn decode(bytes: &[u8], want: u32) -> Result<Decoded, String> {
    decode_within(bytes, want, MAX_ANIMATION_PIXELS)
}

/// `decode`, with an animation of more than `animation` pixels in all its frames kept as its first.
fn decode_within(bytes: &[u8], want: u32, animation: u64) -> Result<Decoded, String> {
    if bytes.len() > MAX_COMPRESSED_BYTES {
        return Err(format!(
            "the picture file is too large: {} bytes (limit is {MAX_COMPRESSED_BYTES})",
            bytes.len()
        ));
    }
    if bytes.starts_with(b"\x89PNG") {
        ready(decode_png(bytes)?, want)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        ready(decode_jpeg(bytes)?, want)
    } else if bytes.starts_with(b"GIF8") {
        decode_gif(bytes, want, animation)
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        decode_webp(bytes, want, animation)
    } else if heic::is_heic(bytes) {
        heic::decode(bytes, want)
    } else {
        Err("not a PNG, JPEG, GIF, WebP or HEIC picture".into())
    }
}

/// A still from a frame as it came: reduced, upright, in sRGB, premultiplied.
fn ready(raw: Raw, want: u32) -> Result<Decoded, String> {
    let size = upright(raw.width, raw.height, raw.turn);
    let (w, h, rgba) = finish(raw, want);
    Ok(Decoded::still(size, (w, h), rgba))
}

/// The size of a picture of `w` x `h` px that is turned by `turn`.
fn upright(w: u32, h: u32, turn: u16) -> (u32, u32) {
    if turn >= 5 { (h, w) } else { (w, h) }
}

fn finish(raw: Raw, want: u32) -> (u32, u32, Vec<u8>) {
    let Raw {
        width,
        height,
        rgba,
        profile,
        turn,
    } = raw;
    let (w, h, rgba) = reduce(width, height, rgba, want);
    let (w, h, mut rgba) = orient(w, h, rgba, turn);
    if let Some(convert) = profile.as_deref().and_then(icc::ToSrgb::new) {
        convert.apply(&mut rgba);
    }
    premultiply(&mut rgba);
    (w, h, rgba)
}

fn decode_png(bytes: &[u8]) -> Result<Raw, String> {
    let limits = png::Limits {
        bytes: MAX_PNG_DECODE_BYTES,
    };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), limits);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height) = {
        let i = reader.info();
        (i.width, i.height)
    };
    check_size(width, height)?;
    let profile = reader
        .info()
        .icc_profile
        .as_deref()
        .filter(|p| p.len() <= MAX_ICC_BYTES)
        .map(<[u8]>::to_vec);
    let size = reader
        .output_buffer_size()
        .filter(|&n| n <= MAX_PNG_DECODE_BYTES)
        .ok_or("the picture is too large")?;
    let mut data = vec![0; size];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    data.truncate(info.buffer_size());
    let n = (info.width as usize) * (info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(n * 4);
            for p in data.chunks_exact(3) {
                out.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(n * 4);
            for &g in &data {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(n * 4);
            for p in data.chunks_exact(2) {
                out.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
            }
            out
        }
        png::ColorType::Indexed => return Err("a palette picture was not expanded".into()),
    };
    Ok(Raw {
        width: info.width,
        height: info.height,
        rgba,
        profile,
        turn: 1,
    })
}

fn decode_jpeg(bytes: &[u8]) -> Result<Raw, String> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;

    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(MAX_DIMENSION as usize)
        .set_max_height(MAX_DIMENSION as usize)
        .jpeg_set_max_scans(MAX_JPEG_SCANS);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    decoder.decode_headers().map_err(|e| e.to_string())?;
    let info = decoder.info().ok_or("the picture has no size")?;
    let (w, h) = (u32::from(info.width), u32::from(info.height));
    check_size(w, h)?;
    let rgba = decoder.decode().map_err(|e| e.to_string())?;
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        return Err("the picture decoded to an unexpected size".into());
    }
    let turn = decoder.exif().map_or(1, |e| exif_orientation(e));
    Ok(Raw {
        width: w,
        height: h,
        rgba,
        profile: decoder.icc_profile(),
        turn,
    })
}

fn decode_webp(bytes: &[u8], want: u32, budget: u64) -> Result<Decoded, String> {
    use image_webp::WebPDecoder;

    let e = |e: image_webp::DecodingError| e.to_string();
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(e)?;
    decoder.set_memory_limit(64 << 20);
    let (w, h) = decoder.dimensions();
    check_size(w, h)?;
    let size = decoder
        .output_buffer_size()
        .ok_or("the picture is too large")?;
    let alpha = decoder.has_alpha();
    let expand = |buf: Vec<u8>| -> Vec<u8> {
        if alpha {
            return buf;
        }
        let mut out = Vec::with_capacity(buf.len() / 3 * 4);
        for p in buf.chunks_exact(3) {
            out.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
        out
    };
    let profile = decoder
        .icc_profile()
        .map_err(e)?
        .filter(|p| p.len() <= MAX_ICC_BYTES);
    let frames = u64::from(decoder.num_frames());
    let total_pixels = frames
        .checked_mul(u64::from(w))
        .and_then(|n| n.checked_mul(u64::from(h)));
    let moving = decoder.is_animated()
        && frames > 1
        && frames <= MAX_FRAMES as u64
        && total_pixels.is_some_and(|p| p <= budget);
    if !moving {
        // The first frame of an animation is what `read_image` gives.
        let mut buf = vec![0u8; size];
        decoder.read_image(&mut buf).map_err(e)?;
        let turn = if decoder.is_animated() {
            1
        } else {
            decoder
                .exif_metadata()
                .ok()
                .flatten()
                .map_or(1, |x| exif_orientation(&x))
        };
        return ready(
            Raw {
                width: w,
                height: h,
                rgba: expand(buf),
                profile,
                turn,
            },
            want,
        );
    }
    let convert = profile.as_deref().and_then(icc::ToSrgb::new);
    let mut out = Vec::new();
    for _ in 0..frames {
        let mut buf = vec![0u8; size];
        let ms = decoder.read_frame(&mut buf).map_err(e)?;
        let (_, _, mut rgba) = reduce(w, h, expand(buf), want);
        if let Some(c) = &convert {
            c.apply(&mut rgba);
        }
        premultiply(&mut rgba);
        out.push((rgba, ms));
    }
    let loops = match decoder.loop_count() {
        image_webp::LoopCount::Forever => Loops::Forever,
        image_webp::LoopCount::Times(n) => Loops::Times(u32::from(n.get())),
    };
    Ok(Decoded::build((w, h), reduced(w, h, want), out, loops))
}

fn decode_gif(bytes: &[u8], want: u32, budget: u64) -> Result<Decoded, String> {
    let e = |e: gif::DecodingError| e.to_string();
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(Cursor::new(bytes)).map_err(e)?;
    let (w, h) = (u32::from(decoder.width()), u32::from(decoder.height()));
    check_size(w, h)?;
    let (cw, ch) = (w as usize, h as usize);
    // What the screen of the file shows after each frame is drawn on it.
    let mut canvas = vec![0u8; cw * ch * 4];
    let mut frames: Vec<(Vec<u8>, u32)> = Vec::new();
    let mut pixels = 0u64;
    while let Some(f) = decoder.read_next_frame().map_err(e)? {
        let before = (f.dispose == gif::DisposalMethod::Previous).then(|| canvas.clone());
        let (left, top) = (usize::from(f.left), usize::from(f.top));
        let (fw, fh) = (usize::from(f.width), usize::from(f.height));
        let needed = fw.saturating_mul(fh).saturating_mul(4);
        if f.buffer.len() < needed {
            return Err("truncated GIF frame buffer".into());
        }
        for y in 0..fh.min(ch.saturating_sub(top)) {
            for x in 0..fw.min(cw.saturating_sub(left)) {
                let from = (y * fw + x) * 4;
                let px = &f.buffer[from..from + 4];
                // A transparent pixel leaves what is under it.
                if px[3] != 0 {
                    let to = ((top + y) * cw + left + x) * 4;
                    canvas[to..to + 4].copy_from_slice(px);
                }
            }
        }
        pixels = pixels.saturating_add(u64::from(w) * u64::from(h));
        if frames.is_empty() || (pixels <= budget && frames.len() < MAX_FRAMES) {
            frames.push((canvas.clone(), u32::from(f.delay) * 10));
        }
        match f.dispose {
            gif::DisposalMethod::Background => {
                for y in 0..fh.min(ch.saturating_sub(top)) {
                    let from = ((top + y) * cw + left) * 4;
                    let len = fw.min(cw.saturating_sub(left)) * 4;
                    canvas[from..from + len].fill(0);
                }
            }
            gif::DisposalMethod::Previous => {
                if let Some(b) = before {
                    canvas = b;
                }
            }
            _ => {}
        }
        if pixels > budget || frames.len() >= MAX_FRAMES {
            // Too much to keep as an animation: the first frame stands for it.
            frames.truncate(1);
            break;
        }
    }
    if frames.is_empty() {
        return Err("the picture has no frames".into());
    }
    let loops = match decoder.repeat() {
        gif::Repeat::Infinite => Loops::Forever,
        gif::Repeat::Finite(n) => Loops::Times(u32::from(n) + 1),
    };
    let frames: Vec<(Vec<u8>, u32)> = frames
        .into_iter()
        .map(|(rgba, ms)| {
            let (_, _, mut rgba) = reduce(w, h, rgba, want);
            premultiply(&mut rgba);
            (rgba, ms)
        })
        .collect();
    Ok(Decoded::build((w, h), reduced(w, h, want), frames, loops))
}

/// The orientation (1 to 8) a camera wrote in the EXIF data, which starts at the TIFF header;
/// 1, as it is, when there is none.
pub(crate) fn exif_orientation(exif: &[u8]) -> u16 {
    // Some writers keep the "Exif\0\0" that precedes the header.
    let exif = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let big = match exif.get(..2) {
        Some(b"MM") => true,
        Some(b"II") => false,
        _ => return 1,
    };
    let u16_at = |at: usize| {
        let b = exif.get(at..at + 2)?;
        Some(if big {
            u16::from_be_bytes([b[0], b[1]])
        } else {
            u16::from_le_bytes([b[0], b[1]])
        })
    };
    let u32_at = |at: usize| {
        let b = exif.get(at..at + 4)?;
        Some(if big {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
    };
    let find = || {
        let dir = u32_at(4)? as usize;
        let count = u16_at(dir)? as usize;
        (0..count).find_map(|k| {
            let entry = dir + 2 + k * 12;
            (u16_at(entry)? == 0x0112).then(|| u16_at(entry + 8))?
        })
    };
    find().filter(|o| (1..=8).contains(o)).unwrap_or(1)
}

/// The pixels turned upright, from how the camera held the picture: the EXIF orientations.
pub(crate) fn orient(w: u32, h: u32, rgba: Vec<u8>, turn: u16) -> (u32, u32, Vec<u8>) {
    if turn == 1 {
        return (w, h, rgba);
    }
    let (w, h) = (w as usize, h as usize);
    let swap = turn >= 5;
    let (nw, nh) = if swap { (h, w) } else { (w, h) };
    let mut out = vec![0u8; rgba.len()];
    for y in 0..h {
        for x in 0..w {
            // Where the pixel of the source goes.
            let (nx, ny) = match turn {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (h - 1 - y, x),
                7 => (h - 1 - y, w - 1 - x),
                8 => (y, w - 1 - x),
                _ => (x, y),
            };
            let from = (y * w + x) * 4;
            let to = (ny * nw + nx) * 4;
            out[to..to + 4].copy_from_slice(&rgba[from..from + 4]);
        }
    }
    (nw as u32, nh as u32, out)
}

/// The whole number of pixels that make one of the reduced picture: the most that leaves the
/// longest side at `want` px or more, and no side above `MAX_SIDE`.
fn factor(w: u32, h: u32, want: u32) -> u32 {
    let longest = w.max(h);
    (longest / want.max(1))
        .max(longest.div_ceil(MAX_SIDE))
        .max(1)
}

/// The size `reduce` makes of a picture of `w` x `h`.
fn reduced(w: u32, h: u32, want: u32) -> (u32, u32) {
    let factor = factor(w, h, want);
    (w.div_ceil(factor), h.div_ceil(factor))
}

/// The picture reduced by a whole factor, by the mean of the pixels it covers, as far as leaves
/// its longest side at `want` px or more (`MAX_SIDE` at the most).
pub(crate) fn reduce(w: u32, h: u32, rgba: Vec<u8>, want: u32) -> (u32, u32, Vec<u8>) {
    let factor = factor(w, h, want);
    if factor <= 1 {
        return (w, h, rgba);
    }
    let (nw, nh) = (w.div_ceil(factor), h.div_ceil(factor));
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0u32; 4];
            let mut count = 0;
            for sy in (y * factor)..((y + 1) * factor).min(h) {
                for sx in (x * factor)..((x + 1) * factor).min(w) {
                    let at = ((sy * w + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += u32::from(rgba[at + c]);
                    }
                    count += 1;
                }
            }
            let to = ((y * nw + x) * 4) as usize;
            for c in 0..4 {
                out[to + c] = (sum[c] / count) as u8;
            }
        }
    }
    (nw, nh, out)
}

pub(crate) fn premultiply(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let a = u32::from(p[3]);
        if a != 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * a + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gif(frames: usize) -> Vec<u8> {
        let palette = [255, 0, 0, 0, 0, 255];
        let mut out = Vec::new();
        {
            let mut e = gif::Encoder::new(&mut out, 4, 4, &palette).unwrap();
            for i in 0..frames {
                let mut f =
                    gif::Frame::from_palette_pixels(4, 4, [(i % 2) as u8; 16], palette, None);
                f.delay = 10;
                e.write_frame(&f).unwrap();
            }
        }
        out
    }

    #[test]
    fn an_animation_over_the_pixel_budget_is_its_first_frame() {
        // Three frames of 16 px.
        let d = decode_within(&gif(3), u32::MAX, 48).unwrap();
        assert!(d.animated());
        let d = decode_within(&gif(3), u32::MAX, 47).unwrap();
        assert!(!d.animated());
        assert_eq!(d.frames[0].levels[0].rgba[..4], [255, 0, 0, 255]);

        // The same for WebP: three frames of 64 px.
        let webp = include_bytes!("../../tests/fixtures/anim.webp");
        assert!(decode_within(webp, u32::MAX, 192).unwrap().animated());
        let d = decode_within(webp, u32::MAX, 191).unwrap();
        assert!(!d.animated());
        assert_eq!((d.width, d.height), (8, 8));
    }
}
