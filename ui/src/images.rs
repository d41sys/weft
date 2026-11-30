//! Image registry: PNG (decoded to premultiplied RGBA) and SVG (parsed once
//! with usvg, rasterized with resvg at the drawn physical size, cached per size).
//!
//! OWNER: misc agent.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use weft_base::Size;
use weft_gfx::ImageData;

use crate::Ui;

/// Rasterized sizes kept per SVG before the least recently used one is dropped.
const MAX_SVG_SIZES: usize = 8;
/// Largest side (physical px) an SVG is rasterized at.
const MAX_SVG_SIDE: u32 = 8192;
/// Largest pixel count an SVG raster may have (256 MiB of RGBA).
const MAX_SVG_PIXELS: u64 = 64 * 1024 * 1024;

/// One registered image.
enum Entry {
    /// Decoded once; the renderer scales it.
    Png(Arc<ImageData>),
    /// Parsed once; rasterized per drawn size (`cache` is ordered least to most recently used).
    Svg {
        tree: Box<usvg::Tree>,
        size: Size,
        cache: Vec<((u32, u32), Arc<ImageData>)>,
    },
}

/// Registered images (field `Ui::images`).
#[derive(Default)]
pub(crate) struct ImageStore {
    entries: HashMap<String, Entry>,
}

impl ImageStore {
    /// Natural size in logical px (PNG: pixels / 1; SVG: its size).
    pub(crate) fn intrinsic(&self, name: &str) -> Option<Size> {
        match self.entries.get(name)? {
            Entry::Png(img) => Some(Size {
                w: img.width as f32,
                h: img.height as f32,
            }),
            Entry::Svg { size, .. } => Some(*size),
        }
    }

    /// Pixels to draw `name` into a `phys_w` x `phys_h` physical-pixel box (PNG: the decoded image;
    /// SVG: rasterized at that size, cached). `None` when unknown.
    pub(crate) fn get(&mut self, name: &str, phys_w: u32, phys_h: u32) -> Option<Arc<ImageData>> {
        match self.entries.get_mut(name)? {
            Entry::Png(img) => Some(img.clone()),
            Entry::Svg { tree, size, cache } => {
                let (w, h) = clamp_raster(phys_w, phys_h);
                if let Some(i) = cache.iter().position(|(k, _)| *k == (w, h)) {
                    let hit = cache.remove(i);
                    let img = hit.1.clone();
                    cache.push(hit);
                    return Some(img);
                }
                let img = rasterize(tree, *size, w, h)?;
                if cache.len() >= MAX_SVG_SIZES {
                    cache.remove(0);
                }
                cache.push(((w, h), img.clone()));
                Some(img)
            }
        }
    }
}

/// Keeps a raster request in a range tiny-skia can allocate.
fn clamp_raster(w: u32, h: u32) -> (u32, u32) {
    let mut w = w.clamp(1, MAX_SVG_SIDE);
    let mut h = h.clamp(1, MAX_SVG_SIDE);
    let pixels = w as u64 * h as u64;
    if pixels > MAX_SVG_PIXELS {
        let k = (MAX_SVG_PIXELS as f64 / pixels as f64).sqrt();
        w = ((w as f64 * k) as u32).max(1);
        h = ((h as f64 * k) as u32).max(1);
    }
    (w, h)
}

/// Renders `tree` (natural size `size`) into a `w` x `h` premultiplied RGBA image.
fn rasterize(tree: &usvg::Tree, size: Size, w: u32, h: u32) -> Option<Arc<ImageData>> {
    let mut pixmap = Pixmap::new(w, h)?;
    let sx = w as f32 / size.w;
    let sy = h as f32 / size.h;
    resvg::render(tree, Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    Some(ImageData::new(w, h, pixmap.take()))
}

/// The bytes look like an SVG document (plain or gzip-compressed).
fn looks_like_svg(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return true;
    }
    let mut b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    while let [first, rest @ ..] = b {
        if first.is_ascii_whitespace() {
            b = rest;
        } else {
            break;
        }
    }
    let starts = |p: &[u8]| b.len() >= p.len() && b[..p.len()].eq_ignore_ascii_case(p);
    starts(b"<svg") || starts(b"<?xml") || starts(b"<!doctype svg") || starts(b"<!--")
}

const PNG_SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Decodes any PNG to straight, then premultiplied, RGBA8.
fn decode_png(bytes: &[u8]) -> Result<Arc<ImageData>, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| format!("png: {e}"))?;
    let len = reader.output_buffer_size().ok_or("png: image too large")?;
    let mut buf = vec![0u8; len];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("png: {e}"))?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(format!("png: unsupported bit depth {:?}", info.bit_depth));
    }
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0 || h == 0 {
        return Err("png: empty image".into());
    }
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err("png: unexpanded palette".into()),
    };
    if info.line_size < w * channels || buf.len() < info.line_size * h {
        return Err("png: truncated pixel data".into());
    }
    let mut out = vec![0u8; w * h * 4];
    for (src_row, dst_row) in buf
        .chunks_exact(info.line_size)
        .zip(out.chunks_exact_mut(w * 4))
    {
        for (s, d) in src_row
            .chunks_exact(channels)
            .zip(dst_row.chunks_exact_mut(4))
        {
            let (r, g, b, a) = match channels {
                1 => (s[0], s[0], s[0], 255),
                2 => (s[0], s[0], s[0], s[1]),
                3 => (s[0], s[1], s[2], 255),
                _ => (s[0], s[1], s[2], s[3]),
            };
            if a == 255 {
                d.copy_from_slice(&[r, g, b, 255]);
            } else {
                let premul = |c: u8| ((c as u32 * a as u32 + 127) / 255) as u8;
                d.copy_from_slice(&[premul(r), premul(g), premul(b), a]);
            }
        }
    }
    Ok(ImageData::new(w as u32, h as u32, out))
}

/// Parses an SVG once; its natural size is the document size.
fn parse_svg(bytes: &[u8]) -> Result<Entry, String> {
    let tree =
        usvg::Tree::from_data(bytes, &usvg::Options::default()).map_err(|e| format!("svg: {e}"))?;
    let s = tree.size();
    let size = Size {
        w: s.width(),
        h: s.height(),
    };
    if !(size.w.is_finite() && size.h.is_finite() && size.w > 0.0 && size.h > 0.0) {
        return Err("svg: empty size".into());
    }
    Ok(Entry::Svg {
        tree: Box::new(tree),
        size,
        cache: Vec::new(),
    })
}

impl Ui {
    /// Registers an image for `<img src="name">` and `url(name)`. PNG and SVG
    /// bytes are decoded (SVG re-rasterized at the drawn size and scale).
    /// Re-registering a name replaces it; layout and paint are invalidated.
    pub fn register_image(&mut self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        let entry = if bytes.starts_with(PNG_SIGNATURE) {
            Entry::Png(decode_png(&bytes)?)
        } else if looks_like_svg(&bytes) {
            parse_svg(&bytes)?
        } else {
            return Err("unsupported image data (expected PNG or SVG)".into());
        };
        self.images.entries.insert(name.to_string(), entry);
        self.dirty.layout = true;
        self.dirty.paint = true;
        self.layout_all_dirty();
        Ok(())
    }
}
