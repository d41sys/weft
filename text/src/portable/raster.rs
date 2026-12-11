//! Glyph rasterization from outlines, colour layers and embedded bitmaps.

use swash::scale::image::Content;
use swash::scale::outline::Outline;
use swash::scale::{Render, ScaleContext, Scaler, Source, StrikeWith};
use swash::zeno::{Angle, Format, Transform, Vector};

use super::fonts::{Fonts, OBLIQUE_SKEW};
use crate::{GlyphBitmap, GlyphRasterKey};

/// Pixels added around the glyph's bounds so filtering never clips it.
const PAD: u32 = 1;
/// Largest bitmap edge produced; bigger glyphs are skipped rather than allocated.
const MAX_EDGE: u32 = 4096;
/// Upper bound on font size (px) accepted for rasterization, rejecting extreme requests even
/// when a glyph has no outline bounds (such as bitmap-only strikes).
const MAX_RASTER_SIZE: f32 = MAX_EDGE as f32 * 4.0;

fn outline_within_limit(mut outline: Outline, transform: Option<Transform>) -> bool {
    if let Some(t) = transform {
        outline.transform(&t);
    }
    let bounds = outline.bounds();
    let (w, h) = (bounds.width(), bounds.height());
    w.is_finite() && h.is_finite() && w <= MAX_EDGE as f32 && h <= MAX_EDGE as f32
}

/// Rejects glyphs whose scaled bounds exceed `MAX_EDGE` before `swash` allocates a raster buffer.
fn source_within_limit(
    font: swash::FontRef<'_>,
    scaler: &mut Scaler<'_>,
    glyph_id: u16,
    size: f32,
    color: bool,
    transform: Option<Transform>,
) -> bool {
    if color {
        if scaler.has_color_outlines()
            && let Some(outline) = scaler.scale_color_outline(glyph_id)
        {
            return outline_within_limit(outline, transform);
        }
        if scaler.has_color_bitmaps()
            && let Some(strike) = font
                .color_strikes()
                .find_by_nearest_ppem(size.min(f32::from(u16::MAX)) as u16, glyph_id)
        {
            return strike.ppem() != 0 && size <= MAX_EDGE as f32;
        }
    }
    if scaler.has_outlines()
        && let Some(outline) = scaler.scale_outline(glyph_id)
    {
        return outline_within_limit(outline, transform);
    }
    true
}

pub(crate) fn rasterize(
    fonts: &Fonts,
    ctx: &mut ScaleContext,
    key: GlyphRasterKey,
) -> Option<GlyphBitmap> {
    if key.size_64 == 0 || key.font.0 as usize >= fonts.len() {
        return None;
    }
    let size = key.size_64 as f32 / 64.0;
    if size > MAX_RASTER_SIZE {
        return None;
    }
    let face = fonts.face(key.font.0);
    let swash_font = face.swash();
    let mut builder = ctx.builder(swash_font).size(size).hint(false);
    if let Some(w) = face.wght {
        builder = builder.variations([("wght", w)]);
    }
    let mut scaler = builder.build();

    let transform = face
        .oblique
        .then(|| Transform::skew(Angle::from_radians(OBLIQUE_SKEW.atan()), Angle::ZERO));
    // Scaling an outline to measure it costs as much as the render does, so it is only done
    // when the face's bounding box at this size could pass `MAX_EDGE` (with room for font
    // variations), or for colour faces, whose bitmaps the box does not bound.
    let may_overflow = face.color || size * face.extent_em * 2.0 > MAX_EDGE as f32;
    if may_overflow
        && !source_within_limit(swash_font, &mut scaler, key.id, size, face.color, transform)
    {
        return None;
    }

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
    if transform.is_some() {
        render.transform(transform);
    }
    let image = render.render(&mut scaler, key.id)?;
    let p = image.placement;
    if p.width == 0 || p.height == 0 {
        return None;
    }
    let w = p.width.checked_add(2 * PAD)?;
    let h = p.height.checked_add(2 * PAD)?;
    if w > MAX_EDGE || h > MAX_EDGE {
        return None;
    }
    let color = image.content == Content::Color;
    let bpp = if color { 4usize } else { 1usize };
    let len = (w as usize).checked_mul(h as usize)?.checked_mul(bpp)?;
    let row = (p.width as usize).checked_mul(bpp)?;
    if image.data.len() < (p.height as usize).checked_mul(row)? {
        return None;
    }
    let mut data = vec![0u8; len];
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
        left: p.left.checked_sub(PAD as i32)?,
        top: p.top.checked_add(PAD as i32)?,
        color,
        data,
    })
}
