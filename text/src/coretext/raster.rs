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
    let (x, y, w, h) = (
        bounds.origin.x,
        bounds.origin.y,
        bounds.size.width,
        bounds.size.height,
    );
    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let left = (x + sub).floor() as i32 - PAD;
    let right = (x + w + sub).ceil() as i32 + PAD;
    let bottom = y.floor() as i32 - PAD;
    let top = (y + h).ceil() as i32 + PAD;
    let (width, height) = (right - left, top - bottom);
    if width <= 0 || height <= 0 || width > MAX_EDGE || height > MAX_EDGE {
        return None;
    }
    let (width, height) = (width as usize, height as usize);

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
    let pen = CGPoint {
        x: f64::from(-left) + sub,
        y: f64::from(-bottom),
    };
    // SAFETY: `glyph` and `pen` are valid 1-element pointers and `ctx` is a live bitmap context.
    unsafe { font.draw_glyphs(NonNull::from(&glyph), NonNull::from(&pen), 1, &ctx) };
    drop(ctx);

    Some(GlyphBitmap {
        width: width as u32,
        height: height as u32,
        left,
        top,
        color,
        data,
    })
}
