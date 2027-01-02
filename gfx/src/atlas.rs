//! Glyph atlas (shelf-packed pages: R8 coverage, R8 SDF, and RGBA8 colour) and the image texture cache.

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;

use foldhash::fast::RandomState;

use web_time::{Duration, Instant};
use weft_text::{FontKey, FontSystem, GlyphBitmap, GlyphRasterKey};

use crate::ImageData;
use crate::gpu::{Gpu, StagingPool};
use crate::placed::PlacedTexts;

const FIRST_PAGE: u32 = 512;
const PAGE: u32 = 1024;
/// 1-texel zeroed gutter reserved around every packed glyph so bilinear filtering never bleeds
/// across neighbouring atlas entries.
const GUTTER: u32 = 1;
/// Canonical pixel size for SDF glyph generation (`>= 96 px` display/zoomed glyphs reuse one
/// scale-independent SDF entry instead of re-rasterizing on every zoom step).
pub(crate) const SDF_REF_PX: f32 = 48.0;
/// Padding (in SDF reference pixels) around each SDF glyph bitmap for smooth AA falloff.
pub(crate) const SDF_PAD: u32 = 6;
/// Pages per kind before the least recently used one is recycled.
const MAX_MASK_PAGES: usize = 6;
const MAX_SDF_PAGES: usize = 2;
const MAX_COLOR_PAGES: usize = 3;
/// Over-budget pages unused for this many frames are dropped.
const PAGE_IDLE_FRAMES: u64 = 120;

/// Maximum glyph width or height that fits inside a `page_size`×`page_size` page while keeping a
/// [`GUTTER`]-texel zeroed border on all four sides.
const fn max_glyph_dim(page_size: u32) -> u32 {
    page_size.saturating_sub(GUTTER * 2)
}

/// Kind of glyph atlas page: monochrome coverage bitmaps, scale-independent SDFs, or RGBA colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PageKind {
    /// R8 monochrome coverage bitmaps sampled texel-for-texel.
    Mask,
    /// R8 signed distance fields sampled bilinearly for large or zoomed text.
    Sdf,
    /// RGBA8 premultiplied colour glyphs (such as emoji).
    Color,
}

impl PageKind {
    /// Whether this page stores RGBA8 colour texels (4 bytes/pixel) rather than R8 (1 byte/pixel).
    pub(crate) const fn is_color(self) -> bool {
        matches!(self, PageKind::Color)
    }

    const fn bpp(self) -> u32 {
        if self.is_color() { 4 } else { 1 }
    }

    const fn budget(self) -> usize {
        match self {
            PageKind::Mask => MAX_MASK_PAGES,
            PageKind::Sdf => MAX_SDF_PAGES,
            PageKind::Color => MAX_COLOR_PAGES,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            PageKind::Mask => "weft glyphs r8",
            PageKind::Sdf => "weft glyphs sdf",
            PageKind::Color => "weft glyphs rgba",
        }
    }

    const fn format(self) -> wgpu::TextureFormat {
        if self.is_color() {
            wgpu::TextureFormat::Rgba8Unorm
        } else {
            wgpu::TextureFormat::R8Unorm
        }
    }
}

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
            next_y: GUTTER,
        }
    }

    /// Finds room for a `w`×`h` glyph on an existing shelf or a new one, reserving a [`GUTTER`]-px
    /// border on all four sides within `0..self.size` (`x >= GUTTER`, `y >= GUTTER`,
    /// `x + w + GUTTER <= self.size`, `y + h + GUTTER <= self.size`).
    fn pack(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let max_dim = max_glyph_dim(self.size);
        if w == 0 || h == 0 || w > max_dim || h > max_dim {
            return None;
        }
        let need_w = w.checked_add(GUTTER)?;
        let need_h = h.checked_add(GUTTER)?;
        let max_shelf_h = need_h.saturating_mul(2);
        let mut best: Option<usize> = None;
        for (i, s) in self.shelves.iter().enumerate() {
            if s.h >= need_h
                && s.h <= max_shelf_h
                && s.x.checked_add(need_w).is_some_and(|end| end <= self.size)
                && best.is_none_or(|b| s.h < self.shelves[b].h)
            {
                best = Some(i);
            }
        }
        if let Some(i) = best {
            let s = &mut self.shelves[i];
            let pos = (s.x, s.y);
            s.x = s.x.checked_add(need_w)?;
            return Some(pos);
        }
        let avail_y = self.size.checked_sub(self.next_y)?;
        if need_h > avail_y {
            return None;
        }
        let sh = need_h
            .div_ceil(4)
            .checked_mul(4)
            .unwrap_or(avail_y)
            .min(avail_y);
        let next_x = GUTTER.checked_add(need_w)?;
        if next_x > self.size {
            return None;
        }
        let y = self.next_y;
        self.next_y = y.checked_add(sh)?;
        self.shelves.push(Shelf {
            y,
            h: sh,
            x: next_x,
        });
        Some((GUTTER, y))
    }

    fn reset(&mut self) {
        self.shelves.clear();
        self.next_y = GUTTER;
    }
}

fn create_page_texture(
    device: &wgpu::Device,
    gpu: &Gpu,
    kind: PageKind,
    size: u32,
) -> (wgpu::Texture, wgpu::BindGroup) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(kind.label()),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: kind.format(),
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind = gpu.tex_bind(device, &view);
    (texture, bind)
}

pub(crate) struct Page {
    texture: wgpu::Texture,
    pub bind: wgpu::BindGroup,
    pub kind: PageKind,
    packer: ShelfPacker,
    /// Frame number of the last glyph fetched from this page.
    pub last_used: u64,
}

impl Page {
    /// Whether this page stores RGBA8 colour glyphs rather than R8 coverage/SDF masks.
    pub(crate) fn is_color(&self) -> bool {
        self.kind.is_color()
    }

    fn size(&self) -> u32 {
        self.packer.size
    }

    /// Finds room for a `w`×`h` glyph on an existing shelf or a new one.
    fn pack(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        self.packer.pack(w, h)
    }

    /// Resets shelf packing and recreates a freshly zeroed GPU texture so recycled pages never
    /// retain stale texels in gutters or unused shelves.
    fn reset(&mut self, device: &wgpu::Device, gpu: &Gpu) {
        self.packer.reset();
        let (texture, bind) = create_page_texture(device, gpu, self.kind, self.size());
        self.texture = texture;
        self.bind = bind;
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
    let max_dim = max_glyph_dim(PAGE);
    if sw > max_dim || sh > max_dim {
        return None;
    }
    Some((sw, sh))
}

pub(crate) struct Atlas {
    pub pages: Vec<Page>,
    /// `None` = the glyph has no bitmap (space) or does not fit a page.
    map: HashMap<GlyphRasterKey, Option<GlyphEntry>, RandomState>,
    /// Scale-independent SDF glyphs keyed by `(font, glyph_id)` for large/zoomed text.
    sdf_map: HashMap<(FontKey, u16), Option<GlyphEntry>, RandomState>,
    /// Reusable CPU scratch buffer for zero-padded `(w + 2) × (h + 2)` gutter uploads.
    scratch: Vec<u8>,
    /// Every glyph rasterized so far, by the hash of the family of its font: a family has faces
    /// of its own for other weights and, in some fonts, sizes.
    seen: HashSet<(u64, u16)>,
    /// How long this frame may rasterize glyphs not seen before, and how long it has; it leaves
    /// out the rest of them. `None` = it takes the time it needs.
    limit: Option<Duration>,
    spent: Duration,
    /// A glyph was left out since `take_left_out` was last asked.
    left_out: bool,
    /// The texts drawn of late, whose glyphs are where the pages have them.
    pub placed: PlacedTexts,
}

impl Atlas {
    pub fn new() -> Atlas {
        Atlas {
            pages: Vec::new(),
            map: HashMap::default(),
            sdf_map: HashMap::default(),
            scratch: Vec::new(),
            seen: HashSet::new(),
            limit: None,
            spent: Duration::ZERO,
            left_out: false,
            placed: PlacedTexts::default(),
        }
    }

    /// Begins a frame, which leaves out new glyphs once it has rasterized some for `limit`.
    pub fn begin(&mut self, limit: Option<Duration>) {
        self.limit = limit;
        self.spent = Duration::ZERO;
    }

    /// Whether a glyph was left out since `take_left_out` was last asked.
    pub fn left_out(&self) -> bool {
        self.left_out
    }

    /// Whether a glyph was left out since this was last asked.
    pub fn take_left_out(&mut self) -> bool {
        std::mem::take(&mut self.left_out)
    }

    /// Whether a glyph waits for a later frame. One that was seen never does: it is most likely
    /// on the screen now, at another size or weight, and would blink.
    fn leaves_out(&mut self, fonts: &FontSystem, font: FontKey, id: u16) -> bool {
        let out = self.limit.is_some_and(|limit| self.spent > limit)
            && !self.seen.contains(&self.glyph(fonts, font, id));
        self.left_out |= out;
        out
    }

    /// The glyph as `seen` has it.
    fn glyph(&self, fonts: &FontSystem, font: FontKey, id: u16) -> (u64, u16) {
        (self.seen.hasher().hash_one(fonts.font_family(font)), id)
    }

    fn rasterize(&mut self, fonts: &mut FontSystem, key: GlyphRasterKey) -> Option<GlyphBitmap> {
        let glyph = self.glyph(fonts, key.font, key.id);
        let new = self.seen.insert(glyph);
        let started = (new && self.limit.is_some()).then(Instant::now);
        let bmp = fonts.rasterize(key);
        if let Some(started) = started {
            self.spent += started.elapsed();
        }
        bmp
    }

    /// How many pages are held, and their bytes.
    pub fn usage(&self) -> (usize, u64) {
        let bytes = self
            .pages
            .iter()
            .map(|p| u64::from(p.size()) * u64::from(p.size()) * u64::from(p.kind.bpp()))
            .sum();
        (self.pages.len(), bytes)
    }

    fn new_page(
        &mut self,
        device: &wgpu::Device,
        gpu: &Gpu,
        kind: PageKind,
        size: u32,
        frame: u64,
    ) -> usize {
        let (texture, bind) = create_page_texture(device, gpu, kind, size);
        self.pages.push(Page {
            texture,
            bind,
            kind,
            packer: ShelfPacker::new(size),
            last_used: frame,
        });
        self.pages.len() - 1
    }

    /// Room for a glyph: an existing page, a new one under the budget, else the least recently
    /// used page not used this frame (its glyphs are dropped and its texture is freshly zeroed),
    /// else an extra page.
    fn alloc(
        &mut self,
        device: &wgpu::Device,
        gpu: &Gpu,
        w: u32,
        h: u32,
        kind: PageKind,
        frame: u64,
    ) -> Option<(usize, u32, u32)> {
        let max_page = max_glyph_dim(PAGE);
        if w == 0 || h == 0 || w > max_page || h > max_page {
            return None;
        }
        for i in 0..self.pages.len() {
            if self.pages[i].kind == kind
                && let Some((x, y)) = self.pages[i].pack(w, h)
            {
                return Some((i, x, y));
            }
        }
        let budget = kind.budget();
        let count = self.pages.iter().filter(|p| p.kind == kind).count();
        let max_first = max_glyph_dim(FIRST_PAGE);
        let size = if count == 0 && w <= max_first && h <= max_first {
            FIRST_PAGE
        } else {
            PAGE
        };
        let page = if count < budget {
            self.new_page(device, gpu, kind, size, frame)
        } else {
            let lru = (0..self.pages.len())
                .filter(|&i| {
                    let cap = max_glyph_dim(self.pages[i].size());
                    self.pages[i].kind == kind
                        && self.pages[i].last_used < frame
                        && w <= cap
                        && h <= cap
                })
                .min_by_key(|&i| self.pages[i].last_used);
            match lru {
                Some(i) => {
                    self.pages[i].reset(device, gpu);
                    self.pages[i].last_used = frame;
                    self.placed.clear();
                    self.map.retain(|_, e| e.is_none_or(|e| e.page != i));
                    self.sdf_map.retain(|_, e| e.is_none_or(|e| e.page != i));
                    i
                }
                None => self.new_page(device, gpu, kind, size, frame),
            }
        };
        let (x, y) = self.pages[page].pack(w, h)?;
        Some((page, x, y))
    }

    /// Stages a `w`×`h` glyph bitmap (`bpp` bytes per pixel) at `(x, y)` inside `page` surrounded
    /// by a [`GUTTER`]-texel zeroed border on all four sides.
    #[allow(clippy::too_many_arguments)]
    fn stage_with_gutter(
        &mut self,
        staging: &mut StagingPool,
        page: usize,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        bpp: u32,
        src: &[u8],
    ) {
        let gw = w + GUTTER * 2;
        let gh = h + GUTTER * 2;
        let bpp_usize = bpp as usize;
        let src_row = w as usize * bpp_usize;
        let dst_row = gw as usize * bpp_usize;
        let total = dst_row * gh as usize;
        self.scratch.clear();
        self.scratch.resize(total, 0);
        let pad_x = GUTTER as usize * bpp_usize;
        for row in 0..h as usize {
            let s = row * src_row;
            let d = (row + GUTTER as usize) * dst_row + pad_x;
            self.scratch[d..d + src_row].copy_from_slice(&src[s..s + src_row]);
        }
        staging.stage_texture(
            &self.pages[page].texture,
            x - GUTTER,
            y - GUTTER,
            gw,
            gh,
            bpp,
            &self.scratch,
        );
    }

    /// The atlas entry for a glyph, rasterizing and staging it on a miss. `None` when there is
    /// nothing to draw, or when it is left out (see `take_left_out`).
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
        if self.leaves_out(fonts, key.font, key.id) {
            return None;
        }
        let Some(bmp) = self.rasterize(fonts, key) else {
            self.map.insert(key, None);
            return None;
        };
        let kind = if bmp.color {
            PageKind::Color
        } else {
            PageKind::Mask
        };
        let bpp = kind.bpp();
        let Some(need) = checked_bitmap_bytes(bmp.width, bmp.height, bpp) else {
            self.map.insert(key, None);
            return None;
        };
        if bmp.width == 0 || bmp.height == 0 || bmp.data.len() < need {
            self.map.insert(key, None);
            return None;
        }
        let Some((page, x, y)) = self.alloc(device, gpu, bmp.width, bmp.height, kind, frame) else {
            self.map.insert(key, None);
            return None;
        };
        self.pages[page].last_used = frame;
        self.stage_with_gutter(staging, page, x, y, bmp.width, bmp.height, bpp, &bmp.data);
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
        key: (FontKey, u16),
        frame: u64,
    ) -> Option<GlyphEntry> {
        let (font, id) = key;
        if let Some(e) = self.sdf_map.get(&key) {
            if let Some(g) = e {
                self.pages[g.page].last_used = frame;
            }
            return *e;
        }
        if self.leaves_out(fonts, font, id) {
            return None;
        }
        let raster_key = GlyphRasterKey {
            font,
            id,
            size_64: (SDF_REF_PX * 64.0) as u32,
            subpixel: 0,
        };
        let Some(bmp) = self.rasterize(fonts, raster_key) else {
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
        let Some((page, x, y)) = self.alloc(device, gpu, sw, sh, PageKind::Sdf, frame) else {
            self.sdf_map.insert(key, None);
            return None;
        };
        self.pages[page].last_used = frame;
        self.stage_with_gutter(staging, page, x, y, sw, sh, 1, &sdf);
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
        self.placed.trim(frame);
        while let Some(last) = self.pages.last() {
            let budget = last.kind.budget();
            let count = self.pages.iter().filter(|p| p.kind == last.kind).count();
            if count <= budget || frame.saturating_sub(last.last_used) <= PAGE_IDLE_FRAMES {
                break;
            }
            let idx = self.pages.len() - 1;
            self.pages.pop();
            self.placed.clear();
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
/// `[0, 255]`. A pixel the contour goes through is as far from it as its coverage is from a half,
/// so a stroke thinner than a pixel, of which no pixel is half covered, has a place in the field.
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
            let idx = (y + pad) * sw + (x + pad);
            (outside[idx], inside[idx]) = match src[y * w + x] {
                0 => continue,
                255 => (0.0, INF),
                a => {
                    let out = 0.5 - f32::from(a) / 255.0;
                    let squared = |d: f32| d.max(0.0) * d.max(0.0);
                    (squared(out), squared(-out))
                }
            };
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
        let max_first = max_glyph_dim(FIRST_PAGE);
        assert_eq!(p.pack(0, 20), None);
        assert_eq!(p.pack(20, 0), None);
        assert_eq!(p.pack(max_first + 1, 20), None);
        assert_eq!(p.pack(20, max_first + 1), None);
        assert_eq!(p.pack(600, 20), None);
        assert_eq!(p.pack(20, 600), None);
        assert_eq!(p.pack(u32::MAX, 20), None);
        assert_eq!(p.pack(20, u32::MAX), None);

        // Packing a valid glyph starts at (1, 1) and keeps a 1 px gutter on every side.
        assert_eq!(p.pack(100, 20), Some((1, 1)));
        assert_eq!(p.pack(600, 20), None);
        // Shelf 0 starts at x = 1, advanced by 100 + 1 -> x = 102; remaining is 410, so a 410-wide
        // glyph (needing 411 with right gutter) opens a new shelf at y = 1 + ceil4(21) = 25.
        assert_eq!(p.pack(410, 20), Some((1, 25)));
        // A 409-wide glyph (needing 410) still fits on shelf 0 with a 1 px horizontal gutter at
        // x = 101 and a 1 px right border at x = 511.
        assert_eq!(p.pack(409, 20), Some((102, 1)));

        // Exact max-fit glyph on a 512 page (510x510 -> spans 1..511 with 1 px border on all sides).
        let mut full = ShelfPacker::new(FIRST_PAGE);
        assert_eq!(full.pack(max_first, max_first), Some((1, 1)));
        assert_eq!(full.pack(1, 1), None);

        // A 1024 page accepts 600x20 cleanly.
        let mut large = ShelfPacker::new(PAGE);
        assert_eq!(large.pack(600, 20), Some((1, 1)));
    }

    #[test]
    fn shelf_packer_keeps_one_px_vertical_gutter_across_shelves() {
        let mut p = ShelfPacker::new(FIRST_PAGE);
        // h = 3 -> need_h = 4 -> shelf height = 4 (y = 1, occupies rows 1..4, gutter at row 4).
        let (x0, y0) = p.pack(16, 3).expect("first glyph");
        assert_eq!((x0, y0), (1, 1));
        // h = 4 needs need_h = 5 > shelf 0 height (4), so it MUST open shelf 1 at y = 5 instead
        // of touching row 4.
        let (x1, y1) = p.pack(16, 4).expect("taller glyph opens new shelf");
        assert_eq!((x1, y1), (1, 5));
        assert!(y1 >= y0 + 3 + GUTTER);
        // Another h = 3 glyph fits beside the first on shelf 0 with a 1 px horizontal gutter.
        let (x2, y2) = p.pack(16, 3).expect("same-height glyph shares shelf 0");
        assert_eq!((x2, y2), (18, 1));
        assert!(x2 >= x0 + 16 + GUTTER);
    }

    #[test]
    fn atlas_alloc_promotes_wide_glyph_to_1024_page_after_512_page() {
        let Some((device, _queue, gpu)) = test_gpu() else {
            return;
        };
        let mut atlas = Atlas::new();
        // First small glyph creates a 512x512 Page 0.
        let (p0, x0, y0) = atlas
            .alloc(&device, &gpu, 32, 32, PageKind::Mask, 1)
            .expect("small glyph fits on first page");
        assert_eq!((p0, x0, y0), (0, 1, 1));
        assert_eq!(atlas.pages[0].size(), FIRST_PAGE);
        assert_eq!(atlas.pages[0].kind, PageKind::Mask);

        // A 600x20 glyph must NOT pack into Page 0 (512x512); it allocates a 1024x1024 Page 1.
        let (p1, x1, y1) = atlas
            .alloc(&device, &gpu, 600, 20, PageKind::Mask, 1)
            .expect("600x20 glyph fits on 1024 page");
        assert_eq!((p1, x1, y1), (1, 1, 1));
        assert_eq!(atlas.pages.len(), 2);
        assert_eq!(atlas.pages[1].size(), PAGE);

        // Zero and > (PAGE - 2) glyphs are rejected without allocating extra pages.
        let max_page = max_glyph_dim(PAGE);
        assert_eq!(atlas.alloc(&device, &gpu, 0, 20, PageKind::Mask, 1), None);
        assert_eq!(atlas.alloc(&device, &gpu, 20, 0, PageKind::Mask, 1), None);
        assert_eq!(
            atlas.alloc(&device, &gpu, max_page + 1, 20, PageKind::Mask, 1),
            None
        );
        assert_eq!(
            atlas.alloc(&device, &gpu, 20, max_page + 1, PageKind::Mask, 1),
            None
        );
        assert_eq!(atlas.pages.len(), 2);
    }

    #[test]
    fn atlas_separates_mask_sdf_and_color_pages_and_preserves_mask_on_sdf_recycle() {
        let Some((device, _queue, gpu)) = test_gpu() else {
            return;
        };
        let mut atlas = Atlas::new();

        // Allocate one glyph of each PageKind on frame 1; each must get its own dedicated page.
        let (mask_p, _, _) = atlas
            .alloc(&device, &gpu, 32, 32, PageKind::Mask, 1)
            .expect("mask alloc");
        let (sdf_p0, _, _) = atlas
            .alloc(&device, &gpu, 480, 480, PageKind::Sdf, 1)
            .expect("first sdf alloc");
        let (color_p, _, _) = atlas
            .alloc(&device, &gpu, 32, 32, PageKind::Color, 1)
            .expect("color alloc");

        assert_ne!(mask_p, sdf_p0);
        assert_ne!(mask_p, color_p);
        assert_ne!(sdf_p0, color_p);
        assert_eq!(atlas.pages[mask_p].kind, PageKind::Mask);
        assert_eq!(atlas.pages[sdf_p0].kind, PageKind::Sdf);
        assert_eq!(atlas.pages[color_p].kind, PageKind::Color);
        assert!(!atlas.pages[mask_p].is_color());
        assert!(!atlas.pages[sdf_p0].is_color());
        assert!(atlas.pages[color_p].is_color());

        // Usage accounts accurately across Mask (1 B/px), Sdf (1 B/px), and Color (4 B/px).
        let (count, bytes) = atlas.usage();
        let first_r8 = u64::from(FIRST_PAGE) * u64::from(FIRST_PAGE);
        assert_eq!(count, 3);
        assert_eq!(bytes, first_r8 + first_r8 + first_r8 * 4);

        // Fill up to MAX_SDF_PAGES (2) on frame 1; second SDF page is 1024x1024.
        let (sdf_p1, _, _) = atlas
            .alloc(&device, &gpu, 900, 900, PageKind::Sdf, 1)
            .expect("second sdf alloc");
        assert_ne!(sdf_p1, sdf_p0);
        assert_eq!(atlas.pages[sdf_p1].kind, PageKind::Sdf);
        assert_eq!(atlas.pages[sdf_p1].size(), PAGE);

        // On frame 2, SDF pressure recycles both existing SDF pages (oldest first) without
        // touching `mask_p`, then a third same-frame burst exceeds MAX_SDF_PAGES (2) and allocates
        // an overflow SDF page.
        let (recycled, rx, ry) = atlas
            .alloc(&device, &gpu, 480, 480, PageKind::Sdf, 2)
            .expect("recycled sdf alloc");
        assert_eq!(recycled, sdf_p0);
        assert_eq!((rx, ry), (1, 1));
        assert_eq!(atlas.pages[mask_p].kind, PageKind::Mask);
        assert_eq!(atlas.pages[mask_p].last_used, 1);

        let (recycled_second, _, _) = atlas
            .alloc(&device, &gpu, 900, 900, PageKind::Sdf, 2)
            .expect("recycle second sdf page");
        assert_eq!(recycled_second, sdf_p1);

        let (overflow, _, _) = atlas
            .alloc(&device, &gpu, 900, 900, PageKind::Sdf, 2)
            .expect("overflow sdf alloc");
        assert_eq!(atlas.pages[overflow].kind, PageKind::Sdf);
        let sdf_count = atlas
            .pages
            .iter()
            .filter(|p| p.kind == PageKind::Sdf)
            .count();
        assert_eq!(sdf_count, MAX_SDF_PAGES + 1);

        atlas.trim(2 + PAGE_IDLE_FRAMES + 1);
        let sdf_count_after = atlas
            .pages
            .iter()
            .filter(|p| p.kind == PageKind::Sdf)
            .count();
        assert_eq!(sdf_count_after, MAX_SDF_PAGES);
        assert_eq!(atlas.pages[mask_p].kind, PageKind::Mask);
    }

    #[test]
    fn stage_with_gutter_zeroes_perimeter_around_opaque_payload() {
        let Some((device, _queue, gpu)) = test_gpu() else {
            return;
        };
        let mut atlas = Atlas::new();
        let mut staging = StagingPool::new();
        let (page, x, y) = atlas
            .alloc(&device, &gpu, 4, 3, PageKind::Sdf, 1)
            .expect("alloc");
        assert_eq!((x, y), (1, 1));
        let payload = vec![255u8; 4 * 3];
        atlas.stage_with_gutter(&mut staging, page, x, y, 4, 3, 1, &payload);

        // Scratch buffer must be (4 + 2) x (3 + 2) = 6 x 5 with 0 on the entire 1-texel border
        // and 255 in the interior 4 x 3.
        assert_eq!(atlas.scratch.len(), 6 * 5);
        for row in 0..5usize {
            for col in 0..6usize {
                let v = atlas.scratch[row * 6 + col];
                let in_body = (1..=4).contains(&col) && (1..=3).contains(&row);
                assert_eq!(
                    v,
                    if in_body { 255 } else { 0 },
                    "unexpected texel at ({col}, {row}): {v}"
                );
            }
        }
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn atlas_recycled_sdf_page_with_adjacent_opaque_block_has_zero_fringe() {
        use crate::gpu::{GlyphInst, PASS_BYTES, Pipe};
        use std::num::NonZeroU64;

        let Some((device, queue, gpu)) = test_gpu() else {
            return;
        };
        let mut atlas = Atlas::new();
        let mut staging = StagingPool::new();

        // Fill MAX_SDF_PAGES (2) completely on frame 1 and pollute page 0 with opaque 255s across
        // the entire 512x512 texture so any missing clear on LRU recycle would leak into gutters.
        let (p0, _, _) = atlas
            .alloc(&device, &gpu, 500, 500, PageKind::Sdf, 1)
            .expect("initial sdf page 0");
        let dirty = vec![255u8; (FIRST_PAGE * FIRST_PAGE) as usize];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas.pages[p0].texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &dirty,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(FIRST_PAGE),
                rows_per_image: Some(FIRST_PAGE),
            },
            wgpu::Extent3d {
                width: FIRST_PAGE,
                height: FIRST_PAGE,
                depth_or_array_layers: 1,
            },
        );
        let (_p1, _, _) = atlas
            .alloc(&device, &gpu, 1010, 1010, PageKind::Sdf, 1)
            .expect("sdf page 1");

        // On frame 2, recycle `p0` and pack an SDF glyph (20x20) directly adjacent to an opaque
        // 255 block (20x20) on the same shelf, separated only by the 1 px zeroed gutter.
        let sdf = bitmap_to_sdf(&[255u8; 8 * 8], 8, 8, 6);
        let sdf_dim = 20u32;
        let (rp, sx, sy) = atlas
            .alloc(&device, &gpu, sdf_dim, sdf_dim, PageKind::Sdf, 2)
            .expect("recycled sdf slot");
        assert_eq!(rp, p0);
        assert_eq!((sx, sy), (1, 1));
        atlas.stage_with_gutter(&mut staging, rp, sx, sy, sdf_dim, sdf_dim, 1, &sdf);

        let (op, ox, oy) = atlas
            .alloc(&device, &gpu, sdf_dim, sdf_dim, PageKind::Sdf, 2)
            .expect("adjacent opaque slot");
        assert_eq!(op, p0);
        assert_eq!((ox, oy), (sx + sdf_dim + GUTTER, sy));
        let opaque = vec![255u8; (sdf_dim * sdf_dim) as usize];
        atlas.stage_with_gutter(&mut staging, op, ox, oy, sdf_dim, sdf_dim, 1, &opaque);

        // Render the SDF glyph scaled 4x (80x80) through the real `Pipe::GlyphMask` pipeline.
        let target_dim = 96u32;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sdf recycle target"),
            size: wgpu::Extent3d {
                width: target_dim,
                height: target_dim,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: gpu.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());

        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sdf recycle uniform"),
            size: PASS_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The size of the target; the rest of the pass is zero.
        let mut pass_u = [0.0_f32; PASS_BYTES as usize / 4];
        pass_u[..2].fill(target_dim as f32);
        queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&pass_u));

        let dummy_u32 = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sdf recycle data"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let dummy_view = dummy_u32.create_view(&wgpu::TextureViewDescriptor::default());
        let bg0 = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sdf recycle bg0"),
            layout: &gpu.bgl0,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &ubuf,
                        offset: 0,
                        size: NonZeroU64::new(PASS_BYTES),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&dummy_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&dummy_view),
                },
            ],
        });

        let quad_x = 8u32;
        let quad_y = 8u32;
        let quad_s = 80u32;
        let inst = GlyphInst {
            pos: [quad_x as f32, quad_y as f32, quad_s as f32, quad_s as f32],
            color: [1.0, 1.0, 1.0, 1.0],
            meta: [sx, sy, 0, (sdf_dim << 16) | sdf_dim],
        };
        let ibuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sdf recycle inst"),
            size: size_of::<GlyphInst>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&ibuf, 0, bytemuck::bytes_of(&inst));

        let row_bytes = (target_dim * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback_size = u64::from(row_bytes) * u64::from(target_dim);

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        staging.flush(&device, &queue, &mut enc);
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sdf recycle pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(gpu.pipe(&device, Pipe::GlyphMask));
            pass.set_bind_group(0, &bg0, &[0]);
            pass.set_bind_group(1, &atlas.pages[rp].bind, &[]);
            pass.set_vertex_buffer(0, ibuf.slice(..));
            pass.draw(0..4, 0..1);
        }
        let readback = staging.readback(&device, readback_size);
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: Some(target_dim),
                },
            },
            wgpu::Extent3d {
                width: target_dim,
                height: target_dim,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(enc.finish()));

        let readback = staging.readback(&device, readback_size);
        let slice = readback.slice(..readback_size);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU poll while reading back recycled SDF test");
        let mapped = slice.get_mapped_range().expect("mapped readback buffer");
        let alpha_at =
            |x: u32, y: u32| -> u8 { mapped[y as usize * row_bytes as usize + x as usize * 4 + 3] };

        assert_eq!(
            alpha_at(quad_x + quad_s / 2, quad_y + quad_s / 2),
            255,
            "recycled SDF glyph interior should be opaque"
        );
        for x in (quad_x - 1)..=(quad_x + quad_s) {
            for y in [quad_y - 1, quad_y, quad_y + quad_s - 1, quad_y + quad_s] {
                assert_eq!(
                    alpha_at(x, y),
                    0,
                    "stale or neighbor alpha leaked onto top/bottom perimeter at ({x}, {y})"
                );
            }
        }
        for y in (quad_y - 1)..=(quad_y + quad_s) {
            for x in [quad_x - 1, quad_x, quad_x + quad_s - 1, quad_x + quad_s] {
                assert_eq!(
                    alpha_at(x, y),
                    0,
                    "stale or neighbor alpha leaked onto left/right perimeter at ({x}, {y})"
                );
            }
        }
        drop(mapped);
        readback.unmap();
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
        // Exact (PAGE - 2 * GUTTER) fit succeeds; one pixel larger is rejected before EDT.
        let max_page = max_glyph_dim(PAGE);
        let max_src = max_page - SDF_PAD * 2;
        assert_eq!(
            sdf_dimensions(max_src, max_src, SDF_PAD, (max_src * max_src) as usize),
            Some((max_page, max_page))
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
    fn a_stroke_no_pixel_of_which_is_half_covered_is_in_the_field() {
        // A stem a little under a pixel wide, between two columns.
        let src: Vec<u8> = (0..12 * 12)
            .map(|i| if matches!(i % 12, 5 | 6) { 120 } else { 0 })
            .collect();
        let sdf = bitmap_to_sdf(&src, 12, 12, 4);
        let at = |x: usize| sdf[10 * 20 + x];
        assert!((125..=127).contains(&at(9)), "on the contour: {}", at(9));
        assert_eq!(at(9), at(10));
        assert!(at(8) < at(9) && at(11) < at(10), "{} {}", at(8), at(11));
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
