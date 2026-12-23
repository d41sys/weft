//! Glyph atlas (shelf-packed pages, R8 coverage and RGBA8 colour) and the image texture cache.

use std::collections::HashMap;

use weft_text::{FontSystem, GlyphRasterKey};

use crate::ImageData;
use crate::gpu::{Gpu, StagingPool};

const FIRST_PAGE: u32 = 512;
const PAGE: u32 = 1024;
/// Canonical pixel size for SDF glyph generation (`>= 96 px` display/zoomed glyphs reuse one
/// scale-independent SDF entry instead of re-rasterizing on every zoom step).
pub(crate) const SDF_REF_PX: f32 = 48.0;
/// Padding (in SDF reference pixels) around each SDF glyph bitmap for smooth AA falloff.
pub(crate) const SDF_PAD: u32 = 6;
/// Pages per kind before the least recently used one is recycled.
const MAX_MASK_PAGES: usize = 6;
const MAX_COLOR_PAGES: usize = 3;
/// Over-budget pages unused for this many frames are dropped.
const PAGE_IDLE_FRAMES: u64 = 120;

#[derive(Clone, Copy, Debug)]
pub(crate) struct GlyphEntry {
    pub page: usize,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub left: i32,
    pub top: i32,
}

struct Shelf {
    y: u32,
    h: u32,
    x: u32,
}

struct ShelfPacker {
    size: u32,
    shelves: Vec<Shelf>,
    next_y: u32,
}

impl ShelfPacker {
    fn new(size: u32) -> Self {
        Self {
            size,
            shelves: Vec::new(),
            next_y: 0,
        }
    }

    /// Finds room for a `w`×`h` glyph on an existing shelf or a new one.
    fn pack(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w == 0 || h == 0 || w > self.size || h > self.size {
            return None;
        }
        let max_shelf_h = h.saturating_mul(2);
        let mut best: Option<usize> = None;
        for (i, s) in self.shelves.iter().enumerate() {
            if s.h >= h
                && s.h <= max_shelf_h
                && s.x.checked_add(w).is_some_and(|end| end <= self.size)
                && best.is_none_or(|b| s.h < self.shelves[b].h)
            {
                best = Some(i);
            }
        }
        if let Some(i) = best {
            let s = &mut self.shelves[i];
            let pos = (s.x, s.y);
            s.x += w;
            return Some(pos);
        }
        let sh = h.div_ceil(4).checked_mul(4)?;
        let next_y = self.next_y.checked_add(sh)?;
        if next_y <= self.size {
            let y = self.next_y;
            self.next_y = next_y;
            self.shelves.push(Shelf { y, h: sh, x: w });
            return Some((0, y));
        }
        None
    }

    fn reset(&mut self) {
        self.shelves.clear();
        self.next_y = 0;
    }
}

pub(crate) struct Page {
    texture: wgpu::Texture,
    pub bind: wgpu::BindGroup,
    pub color: bool,
    packer: ShelfPacker,
    /// Frame number of the last glyph fetched from this page.
    last_used: u64,
}

impl Page {
    fn size(&self) -> u32 {
        self.packer.size
    }

    /// Finds room for a `w`×`h` glyph on an existing shelf or a new one.
    fn pack(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        self.packer.pack(w, h)
    }

    fn reset(&mut self) {
        self.packer.reset();
    }
}

/// Returns `w * h * bpp` as `usize`, or `None` on overflow.
fn checked_bitmap_bytes(w: u32, h: u32, bpp: u32) -> Option<usize> {
    usize::try_from(w)
        .ok()?
        .checked_mul(usize::try_from(h).ok()?)?
        .checked_mul(usize::try_from(bpp).ok()?)
}

/// Validates a monochrome glyph bitmap for SDF generation and returns its padded `(sw, sh)`
/// dimensions if `data_len` covers `w × h` and the padded glyph fits inside an atlas page.
fn sdf_dimensions(w: u32, h: u32, pad: u32, data_len: usize) -> Option<(u32, u32)> {
    if w == 0 || h == 0 {
        return None;
    }
    let need = checked_bitmap_bytes(w, h, 1)?;
    if data_len < need {
        return None;
    }
    let pad2 = pad.checked_mul(2)?;
    let sw = w.checked_add(pad2)?;
    let sh = h.checked_add(pad2)?;
    if sw > PAGE || sh > PAGE {
        return None;
    }
    Some((sw, sh))
}

pub(crate) struct Atlas {
    pub pages: Vec<Page>,
    /// `None` = the glyph has no bitmap (space) or does not fit a page.
    map: HashMap<GlyphRasterKey, Option<GlyphEntry>>,
    /// Scale-independent SDF glyphs keyed by `(font, glyph_id)` for large/zoomed text.
    sdf_map: HashMap<(weft_text::FontKey, u16), Option<GlyphEntry>>,
}

impl Atlas {
    pub fn new() -> Atlas {
        Atlas {
            pages: Vec::new(),
            map: HashMap::new(),
            sdf_map: HashMap::new(),
        }
    }

    /// How many pages are held, and their bytes.
    pub fn usage(&self) -> (usize, u64) {
        let bytes = self
            .pages
            .iter()
            .map(|p| u64::from(p.size()) * u64::from(p.size()) * if p.color { 4 } else { 1 })
            .sum();
        (self.pages.len(), bytes)
    }

    fn new_page(
        &mut self,
        device: &wgpu::Device,
        gpu: &Gpu,
        color: bool,
        size: u32,
        frame: u64,
    ) -> usize {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(if color {
                "weft glyphs rgba"
            } else {
                "weft glyphs r8"
            }),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if color {
                wgpu::TextureFormat::Rgba8Unorm
            } else {
                wgpu::TextureFormat::R8Unorm
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = gpu.tex_bind(device, &view);
        self.pages.push(Page {
            texture,
            bind,
            color,
            packer: ShelfPacker::new(size),
            last_used: frame,
        });
        self.pages.len() - 1
    }

    /// Room for a glyph: an existing page, a new one under the budget, else the least recently
    /// used page not used this frame (its glyphs are dropped), else an extra page.
    fn alloc(
        &mut self,
        device: &wgpu::Device,
        gpu: &Gpu,
        w: u32,
        h: u32,
        color: bool,
        frame: u64,
    ) -> Option<(usize, u32, u32)> {
        if w == 0 || h == 0 || w > PAGE || h > PAGE {
            return None;
        }
        for i in 0..self.pages.len() {
            if self.pages[i].color == color
                && let Some((x, y)) = self.pages[i].pack(w, h)
            {
                return Some((i, x, y));
            }
        }
        let budget = if color {
            MAX_COLOR_PAGES
        } else {
            MAX_MASK_PAGES
        };
        let count = self.pages.iter().filter(|p| p.color == color).count();
        let size = if count == 0 && w <= FIRST_PAGE && h <= FIRST_PAGE {
            FIRST_PAGE
        } else {
            PAGE
        };
        let page = if count < budget {
            self.new_page(device, gpu, color, size, frame)
        } else {
            let lru = (0..self.pages.len())
                .filter(|&i| {
                    self.pages[i].color == color
                        && self.pages[i].last_used < frame
                        && w <= self.pages[i].size()
                        && h <= self.pages[i].size()
                })
                .min_by_key(|&i| self.pages[i].last_used);
            match lru {
                Some(i) => {
                    self.pages[i].reset();
                    self.map.retain(|_, e| e.is_none_or(|e| e.page != i));
                    self.sdf_map.retain(|_, e| e.is_none_or(|e| e.page != i));
                    i
                }
                None => self.new_page(device, gpu, color, size, frame),
            }
        };
        let (x, y) = self.pages[page].pack(w, h)?;
        Some((page, x, y))
    }

    /// The atlas entry for a glyph, rasterizing and staging it on a miss.
    pub fn get(
        &mut self,
        device: &wgpu::Device,
        gpu: &Gpu,
        staging: &mut StagingPool,
        fonts: &mut FontSystem,
        key: GlyphRasterKey,
        frame: u64,
    ) -> Option<GlyphEntry> {
        if let Some(e) = self.map.get(&key) {
            if let Some(g) = e {
                self.pages[g.page].last_used = frame;
            }
            return *e;
        }
        let Some(bmp) = fonts.rasterize(key) else {
            self.map.insert(key, None);
            return None;
        };
        let bpp = if bmp.color { 4 } else { 1 };
        let Some(need) = checked_bitmap_bytes(bmp.width, bmp.height, bpp) else {
            self.map.insert(key, None);
            return None;
        };
        if bmp.width == 0 || bmp.height == 0 || bmp.data.len() < need {
            self.map.insert(key, None);
            return None;
        }
        let Some((page, x, y)) = self.alloc(device, gpu, bmp.width, bmp.height, bmp.color, frame)
        else {
            self.map.insert(key, None);
            return None;
        };
        self.pages[page].last_used = frame;
        staging.stage_texture(
            &self.pages[page].texture,
            x,
            y,
            bmp.width,
            bmp.height,
            bpp,
            &bmp.data,
        );
        let entry = GlyphEntry {
            page,
            x,
            y,
            w: bmp.width,
            h: bmp.height,
            left: bmp.left,
            top: bmp.top,
        };
        self.map.insert(key, Some(entry));
        Some(entry)
    }

    /// Scale-independent R8 signed-distance-field entry for large or continuously zoomed
    /// monochrome glyphs. Returns `None` for empty glyphs or color (emoji) glyphs (callers fall
    /// back to regular bitmap rasterization for color glyphs).
    pub fn get_sdf(
        &mut self,
        device: &wgpu::Device,
        gpu: &Gpu,
        staging: &mut StagingPool,
        fonts: &mut FontSystem,
        key: (weft_text::FontKey, u16),
        frame: u64,
    ) -> Option<GlyphEntry> {
        let (font, id) = key;
        if let Some(e) = self.sdf_map.get(&key) {
            if let Some(g) = e {
                self.pages[g.page].last_used = frame;
            }
            return *e;
        }
        let raster_key = GlyphRasterKey {
            font,
            id,
            size_64: (SDF_REF_PX * 64.0) as u32,
            subpixel: 0,
        };
        let Some(bmp) = fonts.rasterize(raster_key) else {
            self.sdf_map.insert(key, None);
            return None;
        };
        if bmp.color {
            self.sdf_map.insert(key, None);
            return None;
        }
        let pad = SDF_PAD;
        let Some((sw, sh)) = sdf_dimensions(bmp.width, bmp.height, pad, bmp.data.len()) else {
            self.sdf_map.insert(key, None);
            return None;
        };
        let sdf = bitmap_to_sdf(
            &bmp.data,
            bmp.width as usize,
            bmp.height as usize,
            pad as usize,
        );
        let Some((page, x, y)) = self.alloc(device, gpu, sw, sh, false, frame) else {
            self.sdf_map.insert(key, None);
            return None;
        };
        self.pages[page].last_used = frame;
        staging.stage_texture(&self.pages[page].texture, x, y, sw, sh, 1, &sdf);
        let entry = GlyphEntry {
            page,
            x,
            y,
            w: sw,
            h: sh,
            left: bmp.left.saturating_sub(pad as i32),
            top: bmp.top.saturating_add(pad as i32),
        };
        self.sdf_map.insert(key, Some(entry));
        Some(entry)
    }

    /// Drops idle pages beyond the budget (kept only because one frame needed more glyphs than
    /// fit), newest first so the other pages keep their indices.
    pub fn trim(&mut self, frame: u64) {
        while let Some(last) = self.pages.last() {
            let budget = if last.color {
                MAX_COLOR_PAGES
            } else {
                MAX_MASK_PAGES
            };
            let count = self.pages.iter().filter(|p| p.color == last.color).count();
            if count <= budget || frame.saturating_sub(last.last_used) <= PAGE_IDLE_FRAMES {
                break;
            }
            let idx = self.pages.len() - 1;
            self.pages.pop();
            self.map.retain(|_, e| e.is_none_or(|e| e.page != idx));
            self.sdf_map.retain(|_, e| e.is_none_or(|e| e.page != idx));
        }
    }
}

/// Felzenszwalb-Huttenlocher exact O(N) 1D squared Euclidean distance transform.
fn edt_1d(f: &[f32], out: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        let fq = f[q];
        let mut s;
        loop {
            let vk = v[k];
            let num = (fq + (q * q) as f32) - (f[vk] + (vk * vk) as f32);
            let den = 2.0 * (q as f32 - vk as f32);
            s = num / den;
            if s <= z[k] {
                if k == 0 {
                    break;
                }
                k -= 1;
            } else {
                break;
            }
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }
    let mut k = 0usize;
    for (q, dst) in out.iter_mut().enumerate() {
        let qf = q as f32;
        while z[k + 1] < qf {
            k += 1;
        }
        let d = qf - v[k] as f32;
        *dst = d * d + f[v[k]];
    }
}

/// Computes an exact 2D squared Euclidean distance field for a binary mask (`grid[i] == 0.0` at
/// feature pixels, `INF` elsewhere).
fn edt_2d(grid: &mut [f32], w: usize, h: usize) {
    let m = w.max(h);
    let mut f = vec![0.0f32; m];
    let mut d = vec![0.0f32; m];
    let mut v = vec![0usize; m];
    let mut z = vec![0.0f32; m + 1];
    for x in 0..w {
        for y in 0..h {
            f[y] = grid[y * w + x];
        }
        edt_1d(&f[..h], &mut d[..h], &mut v[..h], &mut z[..=h]);
        for y in 0..h {
            grid[y * w + x] = d[y];
        }
    }
    for y in 0..h {
        let row = &mut grid[y * w..(y + 1) * w];
        f[..w].copy_from_slice(row);
        edt_1d(&f[..w], &mut d[..w], &mut v[..w], &mut z[..=w]);
        row.copy_from_slice(&d[..w]);
    }
}

/// Converts an 8-bit coverage glyph bitmap (`w × h`) into a padded R8 signed distance field
/// (`(w + 2*pad) × (h + 2*pad)`), where `128` (`0.5`) marks the glyph contour and `±pad` maps to
/// `[0, 255]`.
pub(crate) fn bitmap_to_sdf(src: &[u8], w: usize, h: usize, pad: usize) -> Vec<u8> {
    const INF: f32 = 1e10;
    if w == 0 || h == 0 || w.checked_mul(h).is_none_or(|need| src.len() < need) {
        return Vec::new();
    }
    let Some(pad2) = pad.checked_mul(2) else {
        return Vec::new();
    };
    let (Some(sw), Some(sh)) = (w.checked_add(pad2), h.checked_add(pad2)) else {
        return Vec::new();
    };
    let Some(n) = sw.checked_mul(sh) else {
        return Vec::new();
    };
    let mut outside = vec![INF; n];
    let mut inside = vec![0.0f32; n];
    for y in 0..h {
        for x in 0..w {
            let a = src[y * w + x];
            let idx = (y + pad) * sw + (x + pad);
            if a >= 128 {
                outside[idx] = 0.0;
                inside[idx] = INF;
            }
        }
    }
    edt_2d(&mut outside, sw, sh);
    edt_2d(&mut inside, sw, sh);
    let spread = (pad as f32).max(1.0);
    let mut out = vec![0u8; n];
    for i in 0..n {
        let signed = inside[i].sqrt() - outside[i].sqrt();
        let norm = (0.5 + signed / (2.0 * spread)).clamp(0.0, 1.0);
        out[i] = (norm * 255.0).round() as u8;
    }
    out
}

struct ImgTex {
    bind: wgpu::BindGroup,
    last_used: u64,
    /// Bytes of the texture.
    bytes: u64,
    /// The `ImageData::id` whose pixels the texture holds now.
    id: u64,
    /// The texture, when it is ours to write into (a copied frame of a stream); imported
    /// textures belong to the decoder's memory and are replaced, never written.
    own: Option<wgpu::Texture>,
    size: (u32, u32),
    bgra: bool,
}

/// Image textures by `ImageData::slot`.
pub(crate) struct Images {
    map: HashMap<u64, ImgTex>,
}

/// Textures unused for this many frames are dropped.
const IMAGE_IDLE_FRAMES: u64 = 120;

impl Images {
    pub fn new() -> Images {
        Images {
            map: HashMap::new(),
        }
    }

    /// How many textures are held, and their bytes.
    pub fn usage(&self) -> (usize, u64) {
        (self.map.len(), self.map.values().map(|t| t.bytes).sum())
    }

    /// Uploads `img` if it is not cached (or, for a frame of a stream, replaces what the stream
    /// held); false when the image has no usable pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu: &Gpu,
        staging: &mut StagingPool,
        img: &ImageData,
        frame: u64,
    ) -> bool {
        let slot = img.slot();
        let (w, h) = (img.width, img.height);
        if let Some(t) = self.map.get_mut(&slot) {
            t.last_used = frame;
            if t.id == img.id {
                return true;
            }
            // A new frame of a stream, the size of the last: its pixels go into the same texture.
            if let Some(texture) = &t.own
                && img.native.is_none()
                && t.size == (w, h)
                && t.bgra == img.bgra
                && checked_bitmap_bytes(w, h, 4).is_some_and(|need| img.rgba.len() >= need)
            {
                staging.stage_texture(texture, 0, 0, w, h, 4, &img.rgba);
                t.id = img.id;
                return true;
            }
        }
        if w == 0 || h == 0 || w > gpu.max_dim || h > gpu.max_dim {
            return false;
        }
        let imported = img
            .native
            .as_ref()
            .and_then(|n| n.import(&gpu.renderer, device, queue));
        let (texture, own, bgra) = if let Some(t) = imported {
            (t, false, false)
        } else {
            // Pixels in memory: the image's own, or a frame the system could not hand over as
            // a texture, copied.
            let copied;
            let (bytes, bgra) = match &img.native {
                Some(n) => {
                    copied = match n.copy() {
                        Some(c) => c,
                        None => return false,
                    };
                    (&copied[..], true)
                }
                None => (&img.rgba[..], img.bgra),
            };
            let Some(need) = checked_bitmap_bytes(w, h, 4) else {
                return false;
            };
            if bytes.len() < need {
                return false;
            }
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("weft image"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: if bgra {
                    wgpu::TextureFormat::Bgra8Unorm
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                },
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            staging.stage_texture(&texture, 0, 0, w, h, 4, bytes);
            (texture, true, bgra)
        };
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = gpu.tex_bind(device, &view);
        self.map.insert(
            slot,
            ImgTex {
                bind,
                last_used: frame,
                bytes: u64::from(w) * u64::from(h) * 4,
                id: img.id,
                // A copied frame of a stream is written into by the frames after it, if they
                // are copied too.
                own: (own && img.stream != 0 && img.native.is_none()).then_some(texture),
                size: (w, h),
                bgra,
            },
        );
        true
    }

    pub fn bind(&self, slot: u64) -> Option<&wgpu::BindGroup> {
        self.map.get(&slot).map(|t| &t.bind)
    }

    pub fn evict(&mut self, frame: u64) {
        self.map
            .retain(|_, t| frame.saturating_sub(t.last_used) <= IMAGE_IDLE_FRAMES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn poll_ready<F: Future>(fut: F) -> Option<F::Output> {
        let mut fut = pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(out) => Some(out),
            Poll::Pending => None,
        }
    }

    fn test_gpu() -> Option<(wgpu::Device, wgpu::Queue, Gpu)> {
        let instance = wgpu::Instance::default();
        let adapter = poll_ready(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
            ..Default::default()
        }))?
        .ok()?;
        let (device, queue) =
            poll_ready(adapter.request_device(&wgpu::DeviceDescriptor::default()))?.ok()?;
        let gpu = Gpu::new(&device, wgpu::TextureFormat::Bgra8UnormSrgb);
        Some((device, queue, gpu))
    }

    #[test]
    fn shelf_packer_rejects_zero_and_oversized_glyphs() {
        let mut p = ShelfPacker::new(FIRST_PAGE);
        assert_eq!(p.pack(0, 20), None);
        assert_eq!(p.pack(20, 0), None);
        assert_eq!(p.pack(600, 20), None);
        assert_eq!(p.pack(20, 600), None);
        assert_eq!(p.pack(u32::MAX, 20), None);
        assert_eq!(p.pack(20, u32::MAX), None);

        // Packing a valid glyph does not allow a subsequent oversized glyph to sneak in.
        assert_eq!(p.pack(100, 20), Some((0, 0)));
        assert_eq!(p.pack(600, 20), None);
        // Remaining space on the first shelf is 412; a 413-wide glyph opens a new shelf.
        assert_eq!(p.pack(413, 20), Some((0, 20)));

        // A 1024 page accepts 600x20 cleanly.
        let mut large = ShelfPacker::new(PAGE);
        assert_eq!(large.pack(600, 20), Some((0, 0)));
    }

    #[test]
    fn atlas_alloc_promotes_wide_glyph_to_1024_page_after_512_page() {
        let Some((device, _queue, gpu)) = test_gpu() else {
            return;
        };
        let mut atlas = Atlas::new();
        // First small glyph creates a 512x512 Page 0.
        let (p0, x0, y0) = atlas
            .alloc(&device, &gpu, 32, 32, false, 1)
            .expect("small glyph fits on first page");
        assert_eq!((p0, x0, y0), (0, 0, 0));
        assert_eq!(atlas.pages[0].size(), FIRST_PAGE);

        // A 600x20 glyph must NOT pack into Page 0 (512x512); it allocates a 1024x1024 Page 1.
        let (p1, x1, y1) = atlas
            .alloc(&device, &gpu, 600, 20, false, 1)
            .expect("600x20 glyph fits on 1024 page");
        assert_eq!((p1, x1, y1), (1, 0, 0));
        assert_eq!(atlas.pages.len(), 2);
        assert_eq!(atlas.pages[1].size(), PAGE);

        // Zero and > PAGE glyphs are rejected without allocating extra pages.
        assert_eq!(atlas.alloc(&device, &gpu, 0, 20, false, 1), None);
        assert_eq!(atlas.alloc(&device, &gpu, 20, 0, false, 1), None);
        assert_eq!(atlas.alloc(&device, &gpu, PAGE + 1, 20, false, 1), None);
        assert_eq!(atlas.alloc(&device, &gpu, 20, PAGE + 1, false, 1), None);
        assert_eq!(atlas.pages.len(), 2);
    }

    #[test]
    fn checked_bitmap_bytes_avoids_u32_wrap_to_zero() {
        assert_eq!(checked_bitmap_bytes(64, 64, 4), Some(16_384));
        assert_eq!(checked_bitmap_bytes(0, 64, 4), Some(0));

        // 65536 * 65536 overflows u32 to 0 if multiplied in u32; checked_bitmap_bytes must
        // either return None (32-bit usize) or the true 64-bit product, never Some(0).
        let huge_r8 = checked_bitmap_bytes(65_536, 65_536, 1);
        assert_ne!(huge_r8, Some(0));
        if usize::BITS >= 64 {
            assert_eq!(huge_r8, Some(1usize << 32));
        } else {
            assert_eq!(huge_r8, None);
        }

        let huge_rgba = checked_bitmap_bytes(65_536, 65_536, 4);
        assert_ne!(huge_rgba, Some(0));
        if usize::BITS >= 64 {
            assert_eq!(huge_rgba, Some(4usize << 32));
        } else {
            assert_eq!(huge_rgba, None);
        }
    }

    #[test]
    fn sdf_dimensions_rejects_short_zero_and_oversized_bitmaps() {
        assert_eq!(sdf_dimensions(0, 10, SDF_PAD, 100), None);
        assert_eq!(sdf_dimensions(10, 0, SDF_PAD, 100), None);
        // Short buffer rejected before EDT.
        assert_eq!(sdf_dimensions(10, 10, SDF_PAD, 99), None);
        // Valid bitmap fits with padding.
        assert_eq!(
            sdf_dimensions(10, 10, SDF_PAD, 100),
            Some((10 + SDF_PAD * 2, 10 + SDF_PAD * 2))
        );
        // Exact PAGE fit succeeds; one pixel larger is rejected before EDT.
        let max_src = PAGE - SDF_PAD * 2;
        assert_eq!(
            sdf_dimensions(max_src, max_src, SDF_PAD, (max_src * max_src) as usize),
            Some((PAGE, PAGE))
        );
        assert_eq!(
            sdf_dimensions(max_src + 1, 10, SDF_PAD, ((max_src + 1) * 10) as usize),
            None
        );
        // Arithmetic overflow in w + pad * 2 is rejected.
        assert_eq!(sdf_dimensions(u32::MAX, 10, SDF_PAD, usize::MAX), None);
    }

    #[test]
    fn bitmap_to_sdf_handles_short_and_zero_buffers_without_panic() {
        assert!(bitmap_to_sdf(&[255; 99], 10, 10, 6).is_empty());
        assert!(bitmap_to_sdf(&[], 0, 10, 6).is_empty());
        assert!(bitmap_to_sdf(&[], 10, 0, 6).is_empty());
        assert!(bitmap_to_sdf(&[255; 4], usize::MAX, 2, 6).is_empty());
    }

    #[test]
    fn bitmap_to_sdf_produces_monotonic_signed_distances() {
        // 12x12 filled square with 4-px pad -> 20x20 SDF.
        let src = vec![255u8; 12 * 12];
        let pad = 4usize;
        let sdf = bitmap_to_sdf(&src, 12, 12, pad);
        assert_eq!(sdf.len(), 20 * 20);
        let at = |x: usize, y: usize| sdf[y * 20 + x];
        // Center of square is deep inside (> 128), far corner is outside (< 128).
        assert!(at(10, 10) > 200, "center={}", at(10, 10));
        assert!(at(0, 0) < 64, "corner={}", at(0, 0));
        // Monotonic decrease walking outward from center to left edge.
        for x in (1..=10).rev() {
            assert!(
                at(x, 10) >= at(x - 1, 10),
                "non-monotonic at x={x}: {} < {}",
                at(x, 10),
                at(x - 1, 10)
            );
        }
    }
}
