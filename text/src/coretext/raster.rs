//! Glyph rasterization with CoreGraphics bitmap contexts.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2_core_foundation::*;
use objc2_core_graphics::*;
use objc2_core_text::*;

use super::fonts::Fonts;
use crate::{GlyphBitmap, GlyphRasterKey};

/// Pixels added around the glyph's bounds so antialiasing is never clipped.
const PAD: i32 = 2;
/// Largest bitmap edge produced; bigger glyphs are skipped rather than allocated.
const MAX_EDGE: i32 = 4096;

/// Converts a glyph's CoreText bounding box and subpixel offset into padded integer pixel bounds
/// `(left, right, bottom, top, width, height)`, rejecting non-finite, empty, out-of-range, or
/// oversized bounds without signed integer overflow.
fn glyph_pixel_bounds(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    sub: f64,
) -> Option<(i32, i32, i32, i32, u32, u32)> {
    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite() && sub.is_finite())
        || w <= 0.0
        || h <= 0.0
    {
        return None;
    }
    let pad = f64::from(PAD);
    let left_f = (x + sub).floor() - pad;
    let right_f = (x + w + sub).ceil() + pad;
    let bottom_f = y.floor() - pad;
    let top_f = (y + h).ceil() + pad;
    let i32_range = f64::from(i32::MIN)..=f64::from(i32::MAX);
    if !(i32_range.contains(&left_f)
        && i32_range.contains(&right_f)
        && i32_range.contains(&bottom_f)
        && i32_range.contains(&top_f))
    {
        return None;
    }
    let width_f = right_f - left_f;
    let height_f = top_f - bottom_f;
    let edge_range = 1.0..=f64::from(MAX_EDGE);
    if !(edge_range.contains(&width_f) && edge_range.contains(&height_f)) {
        return None;
    }
    Some((
        left_f as i32,
        right_f as i32,
        bottom_f as i32,
        top_f as i32,
        width_f as u32,
        height_f as u32,
    ))
}

/// Baseline pen position inside the bitmap context; negates in `f64` so `i32::MIN` never panics.
fn glyph_pen(left: i32, bottom: i32, sub: f64) -> CGPoint {
    CGPoint {
        x: -f64::from(left) + sub,
        y: -f64::from(bottom),
    }
}

pub(crate) fn rasterize(fonts: &mut Fonts, key: GlyphRasterKey) -> Option<GlyphBitmap> {
    if key.size_64 == 0 {
        return None;
    }
    let font = fonts.face_font(key.font, f64::from(key.size_64) / 64.0)?;
    let color = fonts.face_is_color(key.font);
    let glyph: CGGlyph = key.id;
    let sub = f64::from(key.subpixel & 3) / 4.0;

    // SAFETY: `glyph` is a single live stack `CGGlyph`; null `bounding_rects` asks only for the
    // returned union bounding rect of that 1 glyph.
    let bounds = unsafe {
        font.bounding_rects_for_glyphs(
            CTFontOrientation::Horizontal,
            NonNull::from(&glyph),
            ptr::null_mut(),
            1,
        )
    };
    let (left, _right, bottom, top, width_u32, height_u32) = glyph_pixel_bounds(
        bounds.origin.x,
        bounds.origin.y,
        bounds.size.width,
        bounds.size.height,
        sub,
    )?;
    let (width, height) = (width_u32 as usize, height_u32 as usize);

    let bytes_per_pixel = if color { 4 } else { 1 };
    let mut data = vec![0u8; width * height * bytes_per_pixel];
    let space = if color {
        CGColorSpace::new_device_rgb()
    } else {
        None
    };
    let info = if color {
        CGImageAlphaInfo::PremultipliedLast.0
    } else {
        CGImageAlphaInfo::Only.0
    };
    // SAFETY: `data` holds `height` rows of `width * bytes_per_pixel` bytes and outlives `ctx`,
    // which is explicitly dropped before `data` is moved into `GlyphBitmap`.
    let ctx = unsafe {
        CGBitmapContextCreate(
            data.as_mut_ptr().cast::<c_void>(),
            width,
            height,
            8,
            width * bytes_per_pixel,
            space.as_deref(),
            info,
        )
    }?;

    let c = Some(&*ctx);
    CGContext::set_allows_antialiasing(c, true);
    CGContext::set_should_antialias(c, true);
    CGContext::set_allows_font_smoothing(c, false);
    CGContext::set_should_smooth_fonts(c, false);
    CGContext::set_allows_font_subpixel_positioning(c, true);
    CGContext::set_should_subpixel_position_fonts(c, true);
    CGContext::set_allows_font_subpixel_quantization(c, false);
    CGContext::set_should_subpixel_quantize_fonts(c, false);
    if color {
        CGContext::set_rgb_fill_color(c, 1.0, 1.0, 1.0, 1.0);
    } else {
        CGContext::set_gray_fill_color(c, 1.0, 1.0);
    }
    // The pen sits on the baseline `-bottom` px above the bitmap's lower edge.
    let pen = glyph_pen(left, bottom, sub);
    // SAFETY: `glyph` and `pen` are valid 1-element pointers and `ctx` is a live bitmap context.
    unsafe { font.draw_glyphs(NonNull::from(&glyph), NonNull::from(&pen), 1, &ctx) };
    drop(ctx);

    Some(GlyphBitmap {
        width: width_u32,
        height: height_u32,
        left,
        top,
        color,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_pixel_bounds_computes_padded_bounds_and_subpixel_shift() {
        assert_eq!(
            glyph_pixel_bounds(0.25, -2.5, 8.25, 12.0, 0.5),
            Some((-2, 11, -5, 12, 13, 17))
        );
        assert_eq!(
            glyph_pixel_bounds(0.0, 0.0, 1.0, 1.0, 0.0),
            Some((-2, 3, -2, 3, 5, 5))
        );
    }

    #[test]
    fn glyph_pixel_bounds_rejects_non_finite_and_empty_inputs() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(glyph_pixel_bounds(bad, 0.0, 10.0, 10.0, 0.0), None);
            assert_eq!(glyph_pixel_bounds(0.0, bad, 10.0, 10.0, 0.0), None);
            assert_eq!(glyph_pixel_bounds(0.0, 0.0, bad, 10.0, 0.0), None);
            assert_eq!(glyph_pixel_bounds(0.0, 0.0, 10.0, bad, 0.0), None);
            assert_eq!(glyph_pixel_bounds(0.0, 0.0, 10.0, 10.0, bad), None);
        }
        assert_eq!(glyph_pixel_bounds(0.0, 0.0, 0.0, 10.0, 0.0), None);
        assert_eq!(glyph_pixel_bounds(0.0, 0.0, 10.0, 0.0, 0.0), None);
        assert_eq!(glyph_pixel_bounds(0.0, 0.0, -5.0, 10.0, 0.0), None);
        assert_eq!(glyph_pixel_bounds(0.0, 0.0, 10.0, -5.0, 0.0), None);
    }

    #[test]
    fn glyph_pixel_bounds_rejects_i32_overflow_and_oversized_edges() {
        let min = f64::from(i32::MIN);
        let max = f64::from(i32::MAX);

        // Subtracting PAD from i32::MIN would underflow i32.
        assert_eq!(glyph_pixel_bounds(min, 0.0, 10.0, 10.0, 0.0), None);
        assert_eq!(glyph_pixel_bounds(0.0, min, 10.0, 10.0, 0.0), None);

        // Adding PAD to i32::MAX would overflow i32.
        assert_eq!(glyph_pixel_bounds(max - 1.0, 0.0, 1.0, 10.0, 0.0), None);
        assert_eq!(glyph_pixel_bounds(0.0, max - 1.0, 10.0, 1.0, 0.0), None);

        // Endpoints in i32 range whose span exceeds i32::MAX must not overflow right - left.
        assert_eq!(
            glyph_pixel_bounds(min + f64::from(PAD), 0.0, 4_000_000_000.0, 10.0, 0.0),
            None
        );

        // Huge finite coordinates where x + w overflows to +inf.
        assert_eq!(glyph_pixel_bounds(f64::MAX, 0.0, 10.0, 10.0, 0.0), None);
        assert_eq!(glyph_pixel_bounds(0.0, f64::MAX, 10.0, 10.0, 0.0), None);

        // Edge limit enforcement (exact MAX_EDGE passes; MAX_EDGE + 1 fails).
        let exact = f64::from(MAX_EDGE - 2 * PAD);
        assert_eq!(
            glyph_pixel_bounds(0.0, 0.0, exact, exact, 0.0),
            Some((
                -PAD,
                MAX_EDGE - PAD,
                -PAD,
                MAX_EDGE - PAD,
                MAX_EDGE as u32,
                MAX_EDGE as u32
            ))
        );
        assert_eq!(glyph_pixel_bounds(0.0, 0.0, exact + 1.0, 10.0, 0.0), None);
        assert_eq!(glyph_pixel_bounds(0.0, 0.0, 10.0, exact + 1.0, 0.0), None);
    }

    #[test]
    fn glyph_pixel_bounds_and_pen_at_i32_extremes_do_not_panic() {
        let min_origin = f64::from(i32::MIN) + f64::from(PAD);
        let (left, right, bottom, top, width, height) =
            glyph_pixel_bounds(min_origin, min_origin, 10.0, 12.0, 0.25)
                .expect("small glyph starting at i32::MIN + PAD fits cleanly");
        assert_eq!(left, i32::MIN);
        assert_eq!(right, i32::MIN + 15);
        assert_eq!(bottom, i32::MIN);
        assert_eq!(top, i32::MIN + 16);
        assert_eq!(width, 15);
        assert_eq!(height, 16);

        let pen = glyph_pen(left, bottom, 0.25);
        assert_eq!(pen.x, 2_147_483_648.25);
        assert_eq!(pen.y, 2_147_483_648.0);

        let max_origin = f64::from(i32::MAX) - 10.0 - f64::from(PAD);
        assert_eq!(
            glyph_pixel_bounds(max_origin, max_origin, 10.0, 10.0, 0.0),
            Some((i32::MAX - 14, i32::MAX, i32::MAX - 14, i32::MAX, 14, 14))
        );
    }
}
