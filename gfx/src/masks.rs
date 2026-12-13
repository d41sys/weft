//! Coverage masks of paths: how much of each pixel a filled or stroked path covers, made on the
//! CPU, held on the GPU as one-channel textures and kept while a frame may ask for them again.
//!
//! Small masks (`<= 256 × 256` px) are shelf-packed into shared `1024 × 1024` R8 atlas pages with
//! a 1 px zeroed gutter around every entry so consecutive vector icons batch into one instanced
//! draw call. Oversized masks fall back to standalone R8 textures under the same `48 MiB` budget.

use std::collections::HashMap;

use crate::gpu::Gpu;
use crate::plan::IRect;
use crate::raster::Coverage;

/// Masks unused for this many frames are dropped.
const IDLE_FRAMES: u64 = 90;
/// What the masks may hold between frames, in bytes; the least recently used go first.
const BUDGET: u64 = 48 << 20;
/// Maximum width or height (in pixels) for a path mask to pack into a shared atlas page.
pub(crate) const ATLAS_MAX_DIM: u32 = 256;
/// Width and height (in texels) of each shared R8 path-mask atlas page (`1 MiB`).
const ATLAS_PAGE_SIZE: u32 = 1024;
/// Zeroed gutter (in texels) reserved around every packed atlas entry.
const GUTTER: u32 = 1;

/// Where a cached path coverage mask lives on the GPU.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MaskSource {
    /// Packed into a shared `1024 × 1024` R8 atlas page.
    Atlas(usize),
    /// Stored in a standalone R8 texture keyed by its cache key.
    Standalone(u64),
}

/// Resolved placement of a cached path coverage mask.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct MaskSlot {
    /// Pixel bounds covered by the mask in its rasterization coordinate space.
    pub rect: IRect,
    /// Texture binding holding the mask texels.
    pub source: MaskSource,
    /// Sub-rectangle `(x, y, w, h)` in texels within the bound texture.
    pub subrect: [u32; 4],
}

impl MaskSlot {
    /// Returns `subrect` as `[ax, ay, aw, ah]` floats for `PrimInst::radii`.
    pub fn subrect_f32(self) -> [f32; 4] {
        [
            self.subrect[0] as f32,
            self.subrect[1] as f32,
            self.subrect[2] as f32,
            self.subrect[3] as f32,
        ]
    }
}

struct Shelf {
    y: u32,
    h: u32,
    x: u32,
}

/// Shelf packer reserving a [`GUTTER`]-texel zeroed border around every packed slot.
struct MaskPacker {
    size: u32,
    shelves: Vec<Shelf>,
    next_y: u32,
}

impl MaskPacker {
    fn new(size: u32) -> Self {
        Self {
            size,
            shelves: Vec::new(),
            next_y: GUTTER,
        }
    }

    /// Finds room for a `w`×`h` mask on an existing shelf or a new one.
    ///
    /// Every returned `(x, y)` guarantees `x >= 1`, `y >= 1`, `x + w + 1 <= size`, and
    /// `y + h + 1 <= size` so the surrounding 1 px gutter never overlaps another slot's pixels.
    fn pack(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w == 0 || h == 0 {
            return None;
        }
        let step_w = w.checked_add(GUTTER)?;
        let step_h = h.checked_add(GUTTER)?;
        if GUTTER.checked_add(step_w)? > self.size || GUTTER.checked_add(step_h)? > self.size {
            return None;
        }
        let max_shelf_h = step_h.saturating_mul(2);
        let mut best: Option<usize> = None;
        for (i, s) in self.shelves.iter().enumerate() {
            if s.h >= step_h
                && s.h <= max_shelf_h
                && s.x.checked_add(step_w).is_some_and(|end| end <= self.size)
                && best.is_none_or(|b| s.h < self.shelves[b].h)
            {
                best = Some(i);
            }
        }
        if let Some(i) = best {
            let s = &mut self.shelves[i];
            let pos = (s.x, s.y);
            s.x += step_w;
            return Some(pos);
        }
        let sh = step_h.div_ceil(4).checked_mul(4)?;
        let next_y = self.next_y.checked_add(sh)?;
        if next_y <= self.size {
            let y = self.next_y;
            self.next_y = next_y;
            self.shelves.push(Shelf {
                y,
                h: sh,
                x: GUTTER + step_w,
            });
            return Some((GUTTER, y));
        }
        None
    }

    fn reset(&mut self) {
        self.shelves.clear();
        self.next_y = GUTTER;
    }
}

struct AtlasPage {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    packer: MaskPacker,
    last_used: u64,
}

impl AtlasPage {
    fn size(&self) -> u32 {
        self.packer.size
    }

    fn bytes(&self) -> u64 {
        u64::from(self.size()) * u64::from(self.size())
    }
}

enum MaskBacking {
    /// The path covers nothing in the region it was asked for.
    Empty,
    /// Packed into shared atlas page `page` at `subrect`.
    Atlas {
        page: usize,
        rect: IRect,
        subrect: [u32; 4],
    },
    /// Standalone R8 texture owned by this entry.
    Standalone {
        bind: wgpu::BindGroup,
        rect: IRect,
        bytes: u64,
    },
}

struct MaskTex {
    backing: MaskBacking,
    last_used: u64,
}

impl MaskTex {
    fn standalone_bytes(&self) -> u64 {
        match self.backing {
            MaskBacking::Standalone { bytes, .. } => bytes,
            MaskBacking::Empty | MaskBacking::Atlas { .. } => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EvictItem {
    Standalone(u64),
    AtlasPage(usize),
}

pub(crate) struct Masks {
    map: HashMap<u64, MaskTex>,
    pages: Vec<Option<AtlasPage>>,
    standalone_bytes: u64,
    atlas_bytes: u64,
    rasterizations: u64,
}

impl Masks {
    pub fn new() -> Masks {
        Masks {
            map: HashMap::new(),
            pages: Vec::new(),
            standalone_bytes: 0,
            atlas_bytes: 0,
            rasterizations: 0,
        }
    }

    /// Total GPU memory in bytes held by both atlas pages and standalone mask textures.
    pub fn bytes(&self) -> u64 {
        self.atlas_bytes.saturating_add(self.standalone_bytes)
    }

    /// Snapshot of cache counts, memory usage, and cumulative rasterizations.
    pub fn stats(&self) -> crate::MaskCacheStats {
        let mut atlas_masks = 0u32;
        let mut standalone_masks = 0u32;
        for entry in self.map.values() {
            match entry.backing {
                MaskBacking::Atlas { .. } => atlas_masks = atlas_masks.saturating_add(1),
                MaskBacking::Standalone { .. } => {
                    standalone_masks = standalone_masks.saturating_add(1);
                }
                MaskBacking::Empty => {}
            }
        }
        let atlas_pages = self.pages.iter().filter(|p| p.is_some()).count() as u32;
        crate::MaskCacheStats {
            atlas_pages,
            atlas_masks,
            standalone_masks,
            bytes: self.bytes(),
            rasterizations: self.rasterizations,
        }
    }

    /// The cached mask slot for `key`, if it is held: `Some(None)` is a mask that covers nothing.
    pub fn get(&mut self, key: u64, frame: u64) -> Option<Option<MaskSlot>> {
        let m = self.map.get_mut(&key)?;
        m.last_used = frame;
        match m.backing {
            MaskBacking::Empty => Some(None),
            MaskBacking::Atlas {
                page,
                rect,
                subrect,
            } => {
                if let Some(p) = self.pages.get_mut(page).and_then(Option::as_mut) {
                    p.last_used = frame;
                }
                Some(Some(MaskSlot {
                    rect,
                    source: MaskSource::Atlas(page),
                    subrect,
                }))
            }
            MaskBacking::Standalone { rect, .. } => Some(Some(MaskSlot {
                rect,
                source: MaskSource::Standalone(key),
                subrect: [0, 0, rect.w(), rect.h()],
            })),
        }
    }

    /// Resolves the GPU bind group for a standalone mask (or an atlas-backed key).
    pub fn bind(&self, key: u64) -> Option<&wgpu::BindGroup> {
        match &self.map.get(&key)?.backing {
            MaskBacking::Standalone { bind, .. } => Some(bind),
            MaskBacking::Atlas { page, .. } => self.page_bind(*page),
            MaskBacking::Empty => None,
        }
    }

    /// Resolves the GPU bind group for shared atlas page `page`.
    pub fn page_bind(&self, page: usize) -> Option<&wgpu::BindGroup> {
        self.pages.get(page)?.as_ref().map(|p| &p.bind)
    }

    fn put(&mut self, key: u64, entry: MaskTex) {
        let added = entry.standalone_bytes();
        if let Some(old) = self.map.insert(key, entry) {
            self.standalone_bytes = self.standalone_bytes.saturating_sub(old.standalone_bytes());
        }
        self.standalone_bytes = self.standalone_bytes.saturating_add(added);
    }

    /// Validates a coverage mask against `max_dim` and its pixel buffer length, returning
    /// `(w, h, need)` when it can be safely uploaded to an R8 texture.
    fn valid_coverage_dims(c: &Coverage, max_dim: u32) -> Option<(u32, u32, usize)> {
        if c.rect.is_empty() {
            return None;
        }
        let (w, h) = (c.rect.w(), c.rect.h());
        if w == 0 || h == 0 || w > max_dim || h > max_dim {
            return None;
        }
        let need = usize::try_from(w)
            .ok()?
            .checked_mul(usize::try_from(h).ok()?)?;
        if c.data.len() < need {
            return None;
        }
        Some((w, h, need))
    }

    fn clear_page(queue: &wgpu::Queue, texture: &wgpu::Texture, size: u32) {
        let zeros = vec![0u8; size as usize * size as usize];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &zeros,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size),
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
    }

    fn new_page(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu: &Gpu,
        frame: u64,
    ) -> usize {
        let size = ATLAS_PAGE_SIZE;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("weft path mask atlas"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self::clear_page(queue, &texture, size);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = gpu.tex_bind(device, &view);
        let page = AtlasPage {
            texture,
            bind,
            packer: MaskPacker::new(size),
            last_used: frame,
        };
        self.atlas_bytes = self.atlas_bytes.saturating_add(page.bytes());
        if let Some(slot) = self.pages.iter().position(Option::is_none) {
            self.pages[slot] = Some(page);
            slot
        } else {
            self.pages.push(Some(page));
            self.pages.len() - 1
        }
    }

    fn drop_page_entries(&mut self, page_idx: usize) {
        self.map.retain(
            |_, m| !matches!(m.backing, MaskBacking::Atlas { page, .. } if page == page_idx),
        );
    }

    fn drop_page(&mut self, page_idx: usize) {
        if let Some(page) = self.pages.get_mut(page_idx).and_then(Option::take) {
            self.atlas_bytes = self.atlas_bytes.saturating_sub(page.bytes());
            self.drop_page_entries(page_idx);
        }
    }

    /// Finds or allocates an atlas slot `(page, x, y)` for a `w`×`h` mask (`w, h <= ATLAS_MAX_DIM`).
    fn alloc_atlas_slot(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu: &Gpu,
        w: u32,
        h: u32,
        frame: u64,
    ) -> Option<(usize, u32, u32)> {
        for (i, slot) in self.pages.iter_mut().enumerate() {
            if let Some(p) = slot.as_mut()
                && let Some((x, y)) = p.packer.pack(w, h)
            {
                p.last_used = frame;
                return Some((i, x, y));
            }
        }
        let page_bytes = u64::from(ATLAS_PAGE_SIZE) * u64::from(ATLAS_PAGE_SIZE);
        let page_idx = if self.bytes().saturating_add(page_bytes) > BUDGET {
            let lru = self
                .pages
                .iter()
                .enumerate()
                .filter_map(|(i, p)| p.as_ref().filter(|p| p.last_used < frame).map(|p| (i, p)))
                .min_by_key(|(_, p)| p.last_used)
                .map(|(i, _)| i);
            match lru {
                Some(i) => {
                    if let Some(p) = self.pages[i].as_mut() {
                        Self::clear_page(queue, &p.texture, p.size());
                        p.packer.reset();
                        p.last_used = frame;
                    }
                    self.drop_page_entries(i);
                    i
                }
                None => self.new_page(device, queue, gpu, frame),
            }
        } else {
            self.new_page(device, queue, gpu, frame)
        };
        let p = self.pages[page_idx].as_mut()?;
        let (x, y) = p.packer.pack(w, h)?;
        p.last_used = frame;
        Some((page_idx, x, y))
    }

    /// Uploads `data` (`w × h`) into `texture` at `(x, y)` surrounded by a 1 px zeroed gutter.
    fn upload_atlas_entry(
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        data: &[u8],
    ) {
        let Some(pw) = w.checked_add(2 * GUTTER) else {
            return;
        };
        let Some(ph) = h.checked_add(2 * GUTTER) else {
            return;
        };
        let Some(len) = usize::try_from(pw)
            .ok()
            .and_then(|a| usize::try_from(ph).ok().and_then(|b| a.checked_mul(b)))
        else {
            return;
        };
        let mut padded = vec![0u8; len];
        let w_us = w as usize;
        let pw_us = pw as usize;
        let g_us = GUTTER as usize;
        for row in 0..h as usize {
            let src_start = row * w_us;
            let dst_start = (row + g_us) * pw_us + g_us;
            padded[dst_start..dst_start + w_us].copy_from_slice(&data[src_start..src_start + w_us]);
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: x - GUTTER,
                    y: y - GUTTER,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &padded,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pw),
                rows_per_image: Some(ph),
            },
            wgpu::Extent3d {
                width: pw,
                height: ph,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Holds the coverage as the mask for `key`; returns its GPU slot and pixel bounds.
    ///
    /// Small masks (`<= 256 × 256`) pack into shared `1024 × 1024` R8 atlas pages when
    /// `allow_atlas` is `true`; larger masks (or scissor-clipped masks with `allow_atlas = false`)
    /// use standalone R8 textures.
    #[allow(clippy::too_many_arguments)]
    pub fn insert(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu: &Gpu,
        key: u64,
        cov: Option<&Coverage>,
        allow_atlas: bool,
        frame: u64,
    ) -> Option<MaskSlot> {
        let Some((c, (w, h, need))) =
            cov.and_then(|c| Self::valid_coverage_dims(c, gpu.max_dim).map(|d| (c, d)))
        else {
            self.put(
                key,
                MaskTex {
                    backing: MaskBacking::Empty,
                    last_used: frame,
                },
            );
            return None;
        };
        self.rasterizations = self.rasterizations.saturating_add(1);
        let rect = IRect {
            x0: c.rect.x0,
            y0: c.rect.y0,
            x1: c.rect.x1,
            y1: c.rect.y1,
        };

        if allow_atlas
            && w <= ATLAS_MAX_DIM
            && h <= ATLAS_MAX_DIM
            && ATLAS_PAGE_SIZE <= gpu.max_dim
            && let Some((page, x, y)) = self.alloc_atlas_slot(device, queue, gpu, w, h, frame)
            && let Some(p) = self.pages[page].as_ref()
        {
            Self::upload_atlas_entry(queue, &p.texture, x, y, w, h, &c.data[..need]);
            let subrect = [x, y, w, h];
            self.put(
                key,
                MaskTex {
                    backing: MaskBacking::Atlas {
                        page,
                        rect,
                        subrect,
                    },
                    last_used: frame,
                },
            );
            return Some(MaskSlot {
                rect,
                source: MaskSource::Atlas(page),
                subrect,
            });
        }

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("weft path mask"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &c.data[..need],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = gpu.tex_bind(device, &view);
        let bytes = u64::from(w) * u64::from(h);
        self.put(
            key,
            MaskTex {
                backing: MaskBacking::Standalone { bind, rect, bytes },
                last_used: frame,
            },
        );
        Some(MaskSlot {
            rect,
            source: MaskSource::Standalone(key),
            subrect: [0, 0, w, h],
        })
    }

    /// Drops masks and atlas pages not asked for lately, and the least recently used while over
    /// the `48 MiB` budget (never one used this frame).
    pub fn evict(&mut self, frame: u64) {
        self.map.retain(|_, m| {
            let keep = frame.saturating_sub(m.last_used) <= IDLE_FRAMES;
            if !keep {
                self.standalone_bytes = self.standalone_bytes.saturating_sub(m.standalone_bytes());
            }
            keep
        });

        let mut page_has_live = vec![false; self.pages.len()];
        for entry in self.map.values() {
            if let MaskBacking::Atlas { page, .. } = entry.backing
                && let Some(flag) = page_has_live.get_mut(page)
            {
                *flag = true;
            }
        }
        for (i, &has_live) in page_has_live.iter().enumerate() {
            let drop_it = self.pages[i].as_ref().is_some_and(|p| {
                let idle = frame.saturating_sub(p.last_used) > IDLE_FRAMES;
                let empty_old = !has_live && p.last_used < frame;
                idle || empty_old
            });
            if drop_it {
                self.drop_page(i);
            }
        }

        if self.bytes() > BUDGET {
            let mut by_age: Vec<(u64, EvictItem)> = Vec::new();
            for (&k, m) in &self.map {
                if m.last_used < frame && matches!(m.backing, MaskBacking::Standalone { .. }) {
                    by_age.push((m.last_used, EvictItem::Standalone(k)));
                }
            }
            for (i, slot) in self.pages.iter().enumerate() {
                if let Some(p) = slot.as_ref()
                    && p.last_used < frame
                {
                    by_age.push((p.last_used, EvictItem::AtlasPage(i)));
                }
            }
            by_age.sort_unstable();
            for (_, item) in by_age {
                if self.bytes() <= BUDGET {
                    break;
                }
                match item {
                    EvictItem::Standalone(key) => {
                        if let Some(m) = self.map.remove(&key) {
                            self.standalone_bytes =
                                self.standalone_bytes.saturating_sub(m.standalone_bytes());
                        }
                    }
                    EvictItem::AtlasPage(idx) => {
                        self.drop_page(idx);
                    }
                }
            }
        }

        while self.pages.last().is_some_and(Option::is_none) {
            self.pages.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::PixelRect;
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

    fn standalone_map_bytes(masks: &Masks) -> u64 {
        masks.map.values().map(MaskTex::standalone_bytes).sum()
    }

    fn live_atlas_bytes(masks: &Masks) -> u64 {
        masks
            .pages
            .iter()
            .filter_map(Option::as_ref)
            .map(AtlasPage::bytes)
            .sum()
    }

    #[test]
    fn mask_packer_reserves_one_px_gutter_on_all_four_sides() {
        let mut p = MaskPacker::new(ATLAS_PAGE_SIZE);
        assert_eq!(p.pack(0, 16), None);
        assert_eq!(p.pack(16, 0), None);
        assert_eq!(p.pack(ATLAS_PAGE_SIZE, 16), None);
        assert_eq!(p.pack(16, ATLAS_PAGE_SIZE), None);

        let a = p.pack(24, 24).expect("first 24x24 mask");
        let b = p.pack(24, 24).expect("second 24x24 mask");
        assert_eq!(a, (1, 1));
        // 1 px gutter between a ([1..25)) and b ([26..50)).
        assert_eq!(b, (26, 1));

        // Verify packing to the edge leaves a 1 px right & bottom gutter inside the page.
        let mut slots = vec![(a.0, a.1, 24u32, 24u32), (b.0, b.1, 24, 24)];
        while let Some((x, y)) = p.pack(256, 256) {
            assert!(x >= GUTTER && y >= GUTTER);
            assert!(x + 256 + GUTTER <= ATLAS_PAGE_SIZE);
            assert!(y + 256 + GUTTER <= ATLAS_PAGE_SIZE);
            slots.push((x, y, 256, 256));
        }
        assert!(slots.len() >= 10, "expected multiple packed slots");

        // No two slots may touch or overlap (minimum 1 px separation on at least one axis).
        for i in 0..slots.len() {
            for j in (i + 1)..slots.len() {
                let (ax, ay, aw, ah) = slots[i];
                let (bx, by, bw, bh) = slots[j];
                let sep_x = ax + aw + GUTTER <= bx || bx + bw + GUTTER <= ax;
                let sep_y = ay + ah + GUTTER <= by || by + bh + GUTTER <= ay;
                assert!(
                    sep_x || sep_y,
                    "slots {:?} and {:?} violate 1 px gutter",
                    slots[i],
                    slots[j]
                );
            }
        }
    }

    #[test]
    fn valid_coverage_dims_rejects_empty_oversized_and_short_data() {
        let empty = Coverage {
            rect: PixelRect {
                x0: 5,
                y0: 5,
                x1: 5,
                y1: 10,
            },
            data: vec![],
        };
        assert_eq!(Masks::valid_coverage_dims(&empty, 8192), None);

        let oversized = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 8193,
                y1: 1,
            },
            data: vec![255; 8193],
        };
        assert_eq!(Masks::valid_coverage_dims(&oversized, 8192), None);

        let short = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 10,
                y1: 10,
            },
            data: vec![255; 99],
        };
        assert_eq!(Masks::valid_coverage_dims(&short, 8192), None);

        let exact = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 10,
                y1: 10,
            },
            data: vec![255; 100],
        };
        assert_eq!(
            Masks::valid_coverage_dims(&exact, 8192),
            Some((10, 10, 100))
        );

        let padded = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 10,
                y1: 10,
            },
            data: vec![255; 128],
        };
        assert_eq!(
            Masks::valid_coverage_dims(&padded, 8192),
            Some((10, 10, 100))
        );
    }

    #[test]
    fn insert_small_packs_into_atlas_and_oversized_uses_standalone() {
        let Some((device, queue, gpu)) = test_gpu() else {
            return;
        };
        let mut masks = Masks::new();
        let small = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 24,
                y1: 24,
            },
            data: vec![200; 24 * 24],
        };
        let s1 = masks
            .insert(&device, &queue, &gpu, 1, Some(&small), true, 1)
            .expect("small mask 1");
        let s2 = masks
            .insert(&device, &queue, &gpu, 2, Some(&small), true, 1)
            .expect("small mask 2");
        assert_eq!(s1.source, MaskSource::Atlas(0));
        assert_eq!(s2.source, MaskSource::Atlas(0));
        assert_eq!(s1.subrect, [1, 1, 24, 24]);
        assert_eq!(s2.subrect, [26, 1, 24, 24]);
        assert!(masks.page_bind(0).is_some());
        assert_eq!(masks.bytes(), u64::from(ATLAS_PAGE_SIZE * ATLAS_PAGE_SIZE));

        // Oversized (> 256 px) falls back to standalone texture.
        let big = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 300,
                y1: 16,
            },
            data: vec![128; 300 * 16],
        };
        let sb = masks
            .insert(&device, &queue, &gpu, 3, Some(&big), true, 1)
            .expect("oversized mask");
        assert_eq!(sb.source, MaskSource::Standalone(3));
        assert_eq!(sb.subrect, [0, 0, 300, 16]);
        assert!(masks.bind(3).is_some());
        assert_eq!(
            masks.bytes(),
            u64::from(ATLAS_PAGE_SIZE * ATLAS_PAGE_SIZE) + 300 * 16
        );
        assert_eq!(masks.standalone_bytes, standalone_map_bytes(&masks));
        assert_eq!(masks.atlas_bytes, live_atlas_bytes(&masks));
    }

    #[test]
    fn insert_overwrite_none_and_short_buffer_keeps_bytes_accurate() {
        let Some((device, queue, gpu)) = test_gpu() else {
            return;
        };
        let mut masks = Masks::new();
        let valid = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 300,
                y1: 16,
            },
            data: vec![128; 300 * 16],
        };

        assert!(
            masks
                .insert(&device, &queue, &gpu, 42, Some(&valid), false, 1)
                .is_some()
        );
        assert_eq!(masks.bytes(), 4800);

        // Overwriting with None must subtract old bytes instead of leaking them.
        assert_eq!(
            masks.insert(&device, &queue, &gpu, 42, None, false, 2),
            None
        );
        assert_eq!(masks.bytes(), 0);
        assert_eq!(masks.standalone_bytes, standalone_map_bytes(&masks));

        // Re-insert valid mask, then overwrite with truncated data: must not panic and must
        // subtract the previous 4800 bytes.
        assert!(
            masks
                .insert(&device, &queue, &gpu, 42, Some(&valid), false, 3)
                .is_some()
        );
        assert_eq!(masks.bytes(), 4800);
        let short = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 300,
                y1: 16,
            },
            data: vec![128; 10],
        };
        assert_eq!(
            masks.insert(&device, &queue, &gpu, 42, Some(&short), false, 4),
            None
        );
        assert_eq!(masks.bytes(), 0);
        assert_eq!(masks.standalone_bytes, standalone_map_bytes(&masks));
    }

    #[test]
    fn atlas_page_recycling_and_eviction_respect_48_mib_budget() {
        let Some((device, queue, gpu)) = test_gpu() else {
            return;
        };
        let mut masks = Masks::new();
        let big_tile = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: ATLAS_MAX_DIM as i32,
                y1: ATLAS_MAX_DIM as i32,
            },
            data: vec![255; (ATLAS_MAX_DIM * ATLAS_MAX_DIM) as usize],
        };

        // Each 1024x1024 page holds 9 tiles of 256x256 (with 1 px gutter). Insert across 55 frames
        // (enough to fill ~55 MiB without recycling) and verify the 48 MiB budget is never broken.
        let mut key = 1u64;
        for frame in 1..=55u64 {
            for _ in 0..9 {
                let slot = masks
                    .insert(&device, &queue, &gpu, key, Some(&big_tile), true, frame)
                    .expect("atlas tile fits");
                assert!(matches!(slot.source, MaskSource::Atlas(_)));
                key += 1;
            }
            masks.evict(frame);
            assert!(
                masks.bytes() <= BUDGET,
                "frame {frame}: bytes {} exceeded budget {BUDGET}",
                masks.bytes()
            );
            assert_eq!(masks.atlas_bytes, live_atlas_bytes(&masks));
            assert_eq!(masks.standalone_bytes, standalone_map_bytes(&masks));
        }

        // Idle eviction after IDLE_FRAMES reclaims all atlas pages back to 0 bytes.
        masks.evict(55 + IDLE_FRAMES + 1);
        assert_eq!(masks.bytes(), 0);
        assert_eq!(masks.stats().atlas_pages, 0);
        assert!(masks.map.is_empty());
    }
}
