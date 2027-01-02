//! A picture made smaller before it is sent or kept: read, scaled down to fit a size, written
//! again as a PNG or a JPEG.

use std::sync::Arc;

use super::{decode, encode, jpeg};

/// What [`compress`] writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompressFormat {
    /// A PNG: lossless, with transparency.
    Png,
    /// A baseline JPEG of `quality` from 1 (smallest) to 100 (best); about 80 suits photos.
    /// JPEG has no transparency: a picture that has some is put on white.
    Jpeg {
        /// From 1 to 100.
        quality: u8,
    },
}

/// The picture in `bytes` (PNG, JPEG, GIF, WebP or HEIC; the first frame of one that moves),
/// upright, scaled down so that its longest side is at most `max_side` px (a smaller one keeps
/// its size), written as `format`. It reads and writes on the calling thread and takes time for a
/// large photo, so call it from a worker the app owns, not from a view or a handler.
///
/// ```
/// use weft_core::{CompressFormat, compress};
///
/// # let photo = {
/// #     let mut out = Vec::new();
/// #     let mut enc = png::Encoder::new(&mut out, 4, 2);
/// #     enc.set_color(png::ColorType::Rgba);
/// #     enc.set_depth(png::BitDepth::Eight);
/// #     let mut w = enc.write_header().unwrap();
/// #     w.write_image_data(&[200; 4 * 2 * 4]).unwrap();
/// #     w.finish().unwrap();
/// #     out
/// # };
/// let small = compress(&photo, 2, CompressFormat::Jpeg { quality: 80 }).unwrap();
/// assert!(small.starts_with(&[0xFF, 0xD8]));
/// ```
pub fn compress(bytes: &[u8], max_side: u32, format: CompressFormat) -> Result<Vec<u8>, String> {
    let max_side = max_side.max(1);
    let mut decoded = decode::decode_full(bytes, max_side)?;
    let level = decoded.frames.swap_remove(0).levels.swap_remove(0);
    let (w, h) = (level.width, level.height);
    // Taken and not copied: a large photo has hundreds of megabytes of them.
    let px = Arc::try_unwrap(level).map_or_else(|l| l.rgba.clone(), |l| l.rgba);
    let (w, h, px) = fit(w, h, px, max_side);
    match format {
        CompressFormat::Png => encode::png(w, h, &px),
        CompressFormat::Jpeg { quality } => {
            // Premultiplied over white: the colour plus the white the alpha lets through.
            let mut rgb = Vec::with_capacity(px.len() / 4 * 3);
            for p in px.chunks_exact(4) {
                let clear = 255 - p[3];
                rgb.extend(p[..3].iter().map(|&c| c.saturating_add(clear)));
            }
            jpeg::encode(w, h, &rgb, quality)
        }
    }
}

/// `w` x `h` premultiplied pixels scaled so that the longest side is at most `max_side`, each
/// output pixel the bilinear sample of the source at its centre (the decoder has reduced the
/// picture to less than twice the size already, so no source pixel is skipped).
fn fit(w: u32, h: u32, px: Vec<u8>, max_side: u32) -> (u32, u32, Vec<u8>) {
    let long = w.max(h);
    if long <= max_side {
        return (w, h, px);
    }
    let scale = max_side as f32 / long as f32;
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    let (sx, sy) = (w as f32 / nw as f32, h as f32 / nh as f32);
    let at = |x: u32, y: u32| (y as usize * w as usize + x as usize) * 4;
    let mut out = Vec::with_capacity(nw as usize * nh as usize * 4);
    for y in 0..nh {
        let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (h - 1) as f32);
        let (y0, ty) = (fy.floor() as u32, fy.fract());
        let y1 = (y0 + 1).min(h - 1);
        for x in 0..nw {
            let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (w - 1) as f32);
            let (x0, tx) = (fx.floor() as u32, fx.fract());
            let x1 = (x0 + 1).min(w - 1);
            for c in 0..4 {
                let p = |x, y| f32::from(px[at(x, y) + c]);
                let top = p(x0, y0) * (1.0 - tx) + p(x1, y0) * tx;
                let bottom = p(x0, y1) * (1.0 - tx) + p(x1, y1) * tx;
                out.push((top * (1.0 - ty) + bottom * ty).round() as u8);
            }
        }
    }
    (nw, nh, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `w` x `h` PNG of a smooth gradient.
    fn gradient(w: u32, h: u32) -> Vec<u8> {
        let mut px = Vec::new();
        for y in 0..h {
            for x in 0..w {
                px.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, 120, 255]);
            }
        }
        encode::png(w, h, &px).unwrap()
    }

    #[test]
    fn a_large_picture_is_scaled_to_fit_and_a_small_one_keeps_its_size() {
        let png = gradient(300, 120);
        let small = compress(&png, 100, CompressFormat::Png).unwrap();
        assert_eq!(size_of(&small), (100, 40));
        let same = compress(&png, 1000, CompressFormat::Png).unwrap();
        assert_eq!(size_of(&same), (300, 120));
    }

    #[test]
    fn a_picture_longer_than_a_screen_shows_keeps_its_size_when_it_is_allowed_to() {
        let png = gradient(5000, 10);
        let same = compress(&png, 6000, CompressFormat::Png).unwrap();
        assert_eq!(size_of(&same), (5000, 10));
        let less = compress(&png, 4500, CompressFormat::Png).unwrap();
        assert_eq!(size_of(&less), (4500, 9));
    }

    fn size_of(bytes: &[u8]) -> (u32, u32) {
        let d = decode::decode(bytes, u32::MAX).unwrap();
        (d.width, d.height)
    }

    #[test]
    fn a_jpeg_reads_back_close_to_the_picture_and_smaller_at_a_lower_quality() {
        let png = gradient(64, 48);
        let good = compress(&png, 64, CompressFormat::Jpeg { quality: 90 }).unwrap();
        let poor = compress(&png, 64, CompressFormat::Jpeg { quality: 20 }).unwrap();
        assert!(poor.len() < good.len());
        let back = decode::decode(&good, u32::MAX).unwrap();
        assert_eq!((back.width, back.height), (64, 48));
        let src = decode::decode(&png, u32::MAX).unwrap();
        let (a, b) = (
            &src.frames[0].levels[0].rgba,
            &back.frames[0].levels[0].rgba,
        );
        let err: f64 = a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| (f64::from(x) - f64::from(y)).powi(2))
            .sum::<f64>()
            / a.len() as f64;
        let psnr = 10.0 * (255.0f64 * 255.0 / err.max(1e-9)).log10();
        assert!(psnr > 30.0, "PSNR {psnr:.1} dB");
    }

    #[test]
    fn a_transparent_picture_goes_on_white_in_a_jpeg() {
        let png = encode::png(8, 8, &[0u8; 8 * 8 * 4]).unwrap();
        let jpg = compress(&png, 8, CompressFormat::Jpeg { quality: 90 }).unwrap();
        let back = decode::decode(&jpg, u32::MAX).unwrap();
        assert!(back.frames[0].levels[0].rgba.iter().all(|&c| c >= 250));
    }

    #[test]
    fn bytes_that_are_no_picture_are_refused() {
        assert!(compress(b"not a picture", 64, CompressFormat::Png).is_err());
    }
}
