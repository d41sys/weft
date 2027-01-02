//! Picture files to pixels: PNG, JPEG, GIF and WebP here, HEIC through the system's decoder
//! (`heic`). What a file says it is is told from its first bytes, not its name.
//!
//! Every decoder reads the size first, and a picture of more pixels than `MAX_PIXELS` fails
//! before any is decoded. What is decoded is reduced by a whole factor to no fewer pixels than
//! the longest side it is wanted at (`want`, in device px; `MAX_SIDE` at most, except for
//! `decode_full`), turned upright, brought to sRGB from the profile it carries, and premultiplied;
//! the mip levels are made last (`Decoded`). A picture drawn small is so decoded small: the
//! reduction is done on the pixels as they come, and the whole picture is not kept. A picture
//! that is then drawn larger is decoded again (see `Pictures`).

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
    decode_within(bytes, want, MAX_SIDE, MAX_ANIMATION_PIXELS)
}

/// `decode` for a picture that is written out again and not drawn: `MAX_SIDE`, which is what a
/// screen can show, does not hold, and one that moves is its first frame. `MAX_PIXELS` bounds
/// what it takes.
pub(crate) fn decode_full(bytes: &[u8], want: u32) -> Result<Decoded, String> {
    decode_within(bytes, want, u32::MAX, 0)
}

/// `decode`, with no side above `most`, and with an animation of more than `animation` pixels in
/// all its frames kept as its first.
fn decode_within(bytes: &[u8], want: u32, most: u32, animation: u64) -> Result<Decoded, String> {
    if bytes.len() > MAX_COMPRESSED_BYTES {
        return Err(format!(
            "the picture file is too large: {} bytes (limit is {MAX_COMPRESSED_BYTES})",
            bytes.len()
        ));
    }
    if bytes.starts_with(b"\x89PNG") {
        ready(decode_png(bytes)?, want, most)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        ready(decode_jpeg(bytes)?, want, most)
    } else if bytes.starts_with(b"GIF8") {
        decode_gif(bytes, want, most, animation)
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        decode_webp(bytes, want, most, animation)
    } else if heic::is_heic(bytes) {
        heic::decode(bytes, want, most)
    } else {
        Err("not a PNG, JPEG, GIF, WebP or HEIC picture".into())
    }
}

/// A still from a frame as it came: reduced, upright, in sRGB, premultiplied.
fn ready(raw: Raw, want: u32, most: u32) -> Result<Decoded, String> {
    let size = upright(raw.width, raw.height, raw.turn);
    let (w, h, rgba) = finish(raw, want, most);
    Ok(Decoded::still(size, (w, h), rgba))
}

/// The size of a picture of `w` x `h` px that is turned by `turn`.
fn upright(w: u32, h: u32, turn: u16) -> (u32, u32) {
    if turn >= 5 { (h, w) } else { (w, h) }
}

fn finish(raw: Raw, want: u32, most: u32) -> (u32, u32, Vec<u8>) {
    let Raw {
        width,
        height,
        rgba,
        profile,
        turn,
    } = raw;
    let (w, h, rgba) = reduce(width, height, rgba, want, most);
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

fn decode_webp(bytes: &[u8], want: u32, most: u32, budget: u64) -> Result<Decoded, String> {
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
            most,
        );
    }
    let convert = profile.as_deref().and_then(icc::ToSrgb::new);
    let mut out = Vec::new();
    for _ in 0..frames {
        let mut buf = vec![0u8; size];
        let ms = decoder.read_frame(&mut buf).map_err(e)?;
        let (_, _, mut rgba) = reduce(w, h, expand(buf), want, most);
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
    Ok(Decoded::build(
        (w, h),
        reduced(w, h, want, most),
        out,
        loops,
    ))
}

fn decode_gif(bytes: &[u8], want: u32, most: u32, budget: u64) -> Result<Decoded, String> {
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
    let mut frame_count = 0usize;
    let mut pixels = 0u64;
    while let Some(f) = decoder.read_next_frame().map_err(e)? {
        frame_count += 1;
        if frame_count > MAX_FRAMES {
            // Too many frames to keep as an animation: the first frame stands for it.
            frames.truncate(1);
            break;
        }
        let before = (f.dispose == gif::DisposalMethod::Previous).then(|| canvas.clone());
        let (left, top) = (usize::from(f.left), usize::from(f.top));
        let (fw, fh) = (usize::from(f.width), usize::from(f.height));
        let needed = fw
            .checked_mul(fh)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| String::from("truncated GIF frame buffer"))?;
        if f.buffer.len() < needed {
            return Err("truncated GIF frame buffer".into());
        }
        let on_canvas = left < cw && top < ch;
        let rows = if on_canvas { fh.min(ch - top) } else { 0 };
        let cols = if on_canvas { fw.min(cw - left) } else { 0 };
        for y in 0..rows {
            for x in 0..cols {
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
        if frames.is_empty() || pixels <= budget {
            frames.push((canvas.clone(), u32::from(f.delay) * 10));
        }
        if pixels > budget {
            // Too much to keep as an animation: the first frame stands for it.
            frames.truncate(1);
            break;
        }
        match f.dispose {
            gif::DisposalMethod::Background => {
                let len = cols * 4;
                for y in 0..rows {
                    let from = ((top + y) * cw + left) * 4;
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
            let (_, _, mut rgba) = reduce(w, h, rgba, want, most);
            premultiply(&mut rgba);
            (rgba, ms)
        })
        .collect();
    Ok(Decoded::build(
        (w, h),
        reduced(w, h, want, most),
        frames,
        loops,
    ))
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
        let end = at.checked_add(2)?;
        let b = exif.get(at..end)?;
        Some(if big {
            u16::from_be_bytes([b[0], b[1]])
        } else {
            u16::from_le_bytes([b[0], b[1]])
        })
    };
    let u32_at = |at: usize| {
        let end = at.checked_add(4)?;
        let b = exif.get(at..end)?;
        Some(if big {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
    };
    let find = || {
        let dir = usize::try_from(u32_at(4)?).ok()?;
        let count = usize::from(u16_at(dir)?);
        let entries = dir.checked_add(2)?;
        for k in 0..count {
            let entry = entries.checked_add(k.checked_mul(12)?)?;
            if u16_at(entry)? == 0x0112 {
                return u16_at(entry.checked_add(8)?);
            }
        }
        None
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
/// longest side at `want` px or more, and no side above `most`.
fn factor(w: u32, h: u32, want: u32, most: u32) -> u32 {
    let longest = w.max(h);
    (longest / want.max(1)).max(longest.div_ceil(most)).max(1)
}

/// The size `reduce` makes of a picture of `w` x `h`.
fn reduced(w: u32, h: u32, want: u32, most: u32) -> (u32, u32) {
    let factor = factor(w, h, want, most);
    (w.div_ceil(factor), h.div_ceil(factor))
}

/// The picture reduced by a whole factor, by the mean of the pixels it covers, as far as leaves
/// its longest side at `want` px or more (`most` at the most). The alpha is straight before and
/// after; each colour counts as much as its pixel is opaque, so that what a clear pixel holds
/// does not darken the edge beside it.
fn reduce(w: u32, h: u32, rgba: Vec<u8>, want: u32, most: u32) -> (u32, u32, Vec<u8>) {
    let factor = factor(w, h, want, most);
    if factor <= 1 {
        return (w, h, rgba);
    }
    let (nw, nh) = (w.div_ceil(factor), h.div_ceil(factor));
    let (w_usize, h_usize) = (w as usize, h as usize);
    let (nw_usize, nh_usize) = (nw as usize, nh as usize);
    let factor_usize = factor as usize;
    let mut out = vec![0u8; nw_usize * nh_usize * 4];
    for y in 0..nh_usize {
        let y0 = y * factor_usize;
        let y1 = y0.saturating_add(factor_usize).min(h_usize);
        for x in 0..nw_usize {
            let x0 = x * factor_usize;
            let x1 = x0.saturating_add(factor_usize).min(w_usize);
            // At most 255 * 255 for each of `MAX_PIXELS`, which is far from the end of a u64.
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for sy in y0..y1 {
                let row_start = (sy * w_usize + x0) * 4;
                let row_end = (sy * w_usize + x1) * 4;
                for px in rgba[row_start..row_end].chunks_exact(4) {
                    let a = u64::from(px[3]);
                    sum[0] += u64::from(px[0]) * a;
                    sum[1] += u64::from(px[1]) * a;
                    sum[2] += u64::from(px[2]) * a;
                    sum[3] += a;
                }
                count += (x1 - x0) as u64;
            }
            // All clear: it has no colour, and stays 0.
            if sum[3] == 0 {
                continue;
            }
            let to = (y * nw_usize + x) * 4;
            for c in 0..3 {
                out[to + c] = (sum[c] / sum[3]) as u8;
            }
            out[to + 3] = (sum[3] / count) as u8;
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
        let d = decode_within(&gif(3), u32::MAX, MAX_SIDE, 48).unwrap();
        assert!(d.animated());
        let d = decode_within(&gif(3), u32::MAX, MAX_SIDE, 47).unwrap();
        assert!(!d.animated());
        assert_eq!(d.frames[0].levels[0].rgba[..4], [255, 0, 0, 255]);

        // The same for WebP: three frames of 64 px.
        let webp = include_bytes!("../../tests/fixtures/anim.webp");
        assert!(
            decode_within(webp, u32::MAX, MAX_SIDE, 192)
                .unwrap()
                .animated()
        );
        let d = decode_within(webp, u32::MAX, MAX_SIDE, 191).unwrap();
        assert!(!d.animated());
        assert_eq!((d.width, d.height), (8, 8));
    }

    #[test]
    fn gif_off_canvas_disposal_does_not_panic() {
        let palette = [255, 0, 0, 0, 255, 0];
        let mut out = Vec::new();
        {
            let mut e = gif::Encoder::new(&mut out, 1, 1, &palette).unwrap();
            let mut f0 = gif::Frame::from_palette_pixels(1, 1, [0u8], palette, None);
            f0.delay = 10;
            e.write_frame(&f0).unwrap();

            // Off-canvas to the right (left = 2 >= cw = 1) with Background disposal.
            let mut f1 = gif::Frame::from_palette_pixels(1, 1, [1u8], palette, None);
            f1.left = 2;
            f1.top = 0;
            f1.delay = 10;
            f1.dispose = gif::DisposalMethod::Background;
            e.write_frame(&f1).unwrap();

            // Off-canvas below (top = 2 >= ch = 1) with Background disposal.
            let mut f2 = gif::Frame::from_palette_pixels(1, 1, [1u8], palette, None);
            f2.left = 0;
            f2.top = 2;
            f2.delay = 10;
            f2.dispose = gif::DisposalMethod::Background;
            e.write_frame(&f2).unwrap();

            // Off-canvas both axes with Previous disposal.
            let mut f3 = gif::Frame::from_palette_pixels(1, 1, [1u8], palette, None);
            f3.left = 5;
            f3.top = 5;
            f3.delay = 10;
            f3.dispose = gif::DisposalMethod::Previous;
            e.write_frame(&f3).unwrap();
        }
        let d = decode(&out, u32::MAX).unwrap();
        assert_eq!((d.width, d.height), (1, 1));
        assert_eq!(d.frames.len(), 4);
        assert_eq!(d.frames[0].levels[0].rgba[..4], [255, 0, 0, 255]);

        // Partially overhanging frame (2x2 at (1, 1) on a 2x2 canvas) disposes only the
        // in-bounds bottom-right pixel and leaves (0, 0) intact.
        let mut overhang = Vec::new();
        {
            let mut e = gif::Encoder::new(&mut overhang, 2, 2, &palette).unwrap();
            let mut f0 = gif::Frame::from_palette_pixels(2, 2, [0u8; 4], palette, None);
            f0.delay = 10;
            e.write_frame(&f0).unwrap();

            let mut f1 = gif::Frame::from_palette_pixels(2, 2, [1u8; 4], palette, None);
            f1.left = 1;
            f1.top = 1;
            f1.delay = 10;
            f1.dispose = gif::DisposalMethod::Background;
            e.write_frame(&f1).unwrap();

            let mut f2 = gif::Frame::from_palette_pixels(1, 1, [1u8], palette, None);
            f2.left = 2;
            f2.top = 0;
            f2.delay = 10;
            e.write_frame(&f2).unwrap();
        }
        let d = decode(&overhang, u32::MAX).unwrap();
        assert_eq!(d.frames.len(), 3);
        // Frame 1 shows green at (1, 1) and red at (0, 0).
        assert_eq!(d.frames[1].levels[0].rgba[..4], [255, 0, 0, 255]);
        assert_eq!(d.frames[1].levels[0].rgba[12..16], [0, 255, 0, 255]);
        // Frame 2 (after Background disposal of frame 1) clears (1, 1) while keeping (0, 0).
        assert_eq!(d.frames[2].levels[0].rgba[..4], [255, 0, 0, 255]);
        assert_eq!(d.frames[2].levels[0].rgba[12..16], [0, 0, 0, 0]);
    }

    #[test]
    fn reduce_4105x4105_white_does_not_overflow_channel_sums() {
        let side = 4105u32;
        let rgba = vec![255u8; (side as usize) * (side as usize) * 4];
        let (nw, nh, out) = reduce(side, side, rgba, 1, MAX_SIDE);
        assert_eq!((nw, nh), (1, 1));
        assert_eq!(out, [255, 255, 255, 255]);
    }

    #[test]
    fn a_reduced_picture_has_no_dark_edge_beside_clear_pixels() {
        // White beside clear black, at half the size: half-transparent white, premultiplied.
        let png = super::super::encode::png(2, 1, &[255, 255, 255, 255, 0, 0, 0, 0]).unwrap();
        let d = decode(&png, 1).unwrap();
        assert_eq!(d.kept, (1, 1));
        assert_eq!(d.frames[0].levels[0].rgba, [127, 127, 127, 127]);

        // Each colour counts as much as its pixel is opaque, and the alpha stays straight.
        let px = vec![200, 0, 0, 255, 0, 100, 0, 85];
        assert_eq!(reduce(2, 1, px, 1, MAX_SIDE).2, [150, 25, 0, 170]);
        // The colour a wholly clear part holds is not kept.
        let px = vec![9, 9, 9, 0, 9, 9, 9, 0];
        assert_eq!(reduce(2, 1, px, 1, MAX_SIDE).2, [0, 0, 0, 0]);
    }

    #[test]
    fn gif_max_frames_keeps_512_and_truncates_513_to_first_frame() {
        let gif_1x1 = |count: usize| -> Vec<u8> {
            let palette = [255, 0, 0, 0, 0, 255];
            let mut out = Vec::new();
            {
                let mut e = gif::Encoder::new(&mut out, 1, 1, &palette).unwrap();
                for i in 0..count {
                    let mut f =
                        gif::Frame::from_palette_pixels(1, 1, [(i % 2) as u8], palette, None);
                    f.delay = 10;
                    e.write_frame(&f).unwrap();
                }
            }
            out
        };

        let at_limit = decode(&gif_1x1(MAX_FRAMES), u32::MAX).unwrap();
        assert!(at_limit.animated());
        assert_eq!(at_limit.frames.len(), MAX_FRAMES);

        let over_limit = decode(&gif_1x1(MAX_FRAMES + 1), u32::MAX).unwrap();
        assert!(!over_limit.animated());
        assert_eq!(over_limit.frames.len(), 1);
        assert_eq!(over_limit.frames[0].levels[0].rgba[..4], [255, 0, 0, 255]);
    }

    #[test]
    fn exif_orientation_rejects_overflowing_offsets_and_huge_counts() {
        // Crafted TIFF headers with 0xFFFF_FFFF IFD offset (overflows 32-bit usize + 2).
        assert_eq!(exif_orientation(b"MM\x00\x2a\xff\xff\xff\xff"), 1);
        assert_eq!(exif_orientation(b"II\x2a\x00\xff\xff\xff\xff"), 1);
        assert_eq!(exif_orientation(b"Exif\0\0MM\x00\x2a\xff\xff\xff\xfe"), 1);
        // Valid IFD offset with huge entry count (65535) on a truncated buffer.
        assert_eq!(exif_orientation(b"MM\x00\x2a\x00\x00\x00\x08\xff\xff"), 1);
        // Valid orientation 6 (90° CW) still parses cleanly.
        let valid = [
            b'M', b'M', 0x00, 0x2a, 0x00, 0x00, 0x00, 0x08, // header + IFD0 offset 8
            0x00, 0x01, // 1 entry
            0x01, 0x12, // Orientation tag
            0x00, 0x03, // SHORT
            0x00, 0x00, 0x00, 0x01, // count 1
            0x00, 0x06, 0x00, 0x00, // value 6
        ];
        assert_eq!(exif_orientation(&valid), 6);
    }
}
