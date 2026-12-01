//! Glyph rasterization from outlines, colour layers and embedded bitmaps.

use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Angle, Format, Transform, Vector};

use super::fonts::{Fonts, OBLIQUE_SKEW};
use crate::{GlyphBitmap, GlyphRasterKey};

/// Pixels added around the glyph's bounds so filtering never clips it.
const PAD: u32 = 1;
/// Largest bitmap edge produced; bigger glyphs are skipped rather than allocated.
const MAX_EDGE: u32 = 4096;

pub(crate) fn rasterize(
    fonts: &Fonts,
    ctx: &mut ScaleContext,
    key: GlyphRasterKey,
) -> Option<GlyphBitmap> {
    if key.size_64 == 0 || key.font.0 as usize >= fonts.len() {
        return None;
    }
    let face = fonts.face(key.font.0);
    let size = key.size_64 as f32 / 64.0;
    let mut builder = ctx.builder(face.swash()).size(size).hint(false);
    if let Some(w) = face.wght {
        builder = builder.variations([("wght", w)]);
    }
    let mut scaler = builder.build();

    let sources = [
        Source::ColorOutline(0),
        Source::ColorBitmap(StrikeWith::BestFit),
        Source::Outline,
    ];
    let outline_only = [Source::Outline];
    let mut render = Render::new(if face.color { &sources } else { &outline_only });
    render
        .format(Format::Alpha)
        .offset(Vector::new(f32::from(key.subpixel & 3) / 4.0, 0.0));
    if face.oblique {
        render.transform(Some(Transform::skew(
            Angle::from_radians(OBLIQUE_SKEW.atan()),
            Angle::ZERO,
        )));
    }
    let image = render.render(&mut scaler, key.id)?;
    let p = image.placement;
    if p.width == 0 || p.height == 0 {
        return None;
    }
    let (w, h) = (p.width + 2 * PAD, p.height + 2 * PAD);
    if w > MAX_EDGE || h > MAX_EDGE {
        return None;
    }
    let color = image.content == Content::Color;
    let bpp = if color { 4 } else { 1 };
    let mut data = vec![0u8; (w * h) as usize * bpp];
    let row = p.width as usize * bpp;
    for y in 0..p.height as usize {
        let src = &image.data[y * row..(y + 1) * row];
        let at = ((y + PAD as usize) * w as usize + PAD as usize) * bpp;
        let dst = &mut data[at..at + row];
        if color {
            // The atlas takes premultiplied colour.
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                let a = u32::from(s[3]);
                for k in 0..3 {
                    d[k] = ((u32::from(s[k]) * a + 127) / 255) as u8;
                }
                d[3] = s[3];
            }
        } else {
            dst.copy_from_slice(src);
        }
    }
    Some(GlyphBitmap {
        width: w,
        height: h,
        left: p.left - PAD as i32,
        top: p.top + PAD as i32,
        color,
        data,
    })
}
