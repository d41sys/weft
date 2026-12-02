//! Glyph atlas (shelf-packed pages, R8 coverage and RGBA8 colour) and the image texture cache.

use std::collections::HashMap;

use weft_text::{FontSystem, GlyphRasterKey};

use crate::ImageData;
use crate::gpu::Gpu;

const PAGE: u32 = 1024;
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

pub(crate) struct Page {
    texture: wgpu::Texture,
    pub bind: wgpu::BindGroup,
    pub color: bool,
    shelves: Vec<Shelf>,
    next_y: u32,
    /// Frame number of the last glyph fetched from this page.
    last_used: u64,
}

impl Page {
    /// Finds room for a `w`×`h` glyph on an existing shelf or a new one.
    fn pack(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let mut best: Option<usize> = None;
        for (i, s) in self.shelves.iter().enumerate() {
            if s.h >= h
                && s.h <= h * 2
                && s.x + w <= PAGE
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
        let sh = h.div_ceil(4) * 4;
        if self.next_y + sh <= PAGE {
            let y = self.next_y;
            self.next_y += sh;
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

pub(crate) struct Atlas {
    pub pages: Vec<Page>,
    /// `None` = the glyph has no bitmap (space) or does not fit a page.
    map: HashMap<GlyphRasterKey, Option<GlyphEntry>>,
}

impl Atlas {
    pub fn new() -> Atlas {
        Atlas {
            pages: Vec::new(),
            map: HashMap::new(),
        }
    }

    /// How many pages are held, and their bytes.
    pub fn usage(&self) -> (usize, u64) {
        let bytes = self
            .pages
            .iter()
            .map(|p| u64::from(PAGE) * u64::from(PAGE) * if p.color { 4 } else { 1 })
            .sum();
        (self.pages.len(), bytes)
    }

    fn new_page(&mut self, device: &wgpu::Device, gpu: &Gpu, color: bool, frame: u64) -> usize {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(if color {
                "weft glyphs rgba"
            } else {
                "weft glyphs r8"
            }),
            size: wgpu::Extent3d {
                width: PAGE,
                height: PAGE,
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
            shelves: Vec::new(),
            next_y: 0,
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
        if w > PAGE || h > PAGE {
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
        let page = if count < budget {
            self.new_page(device, gpu, color, frame)
        } else {
            let lru = (0..self.pages.len())
                .filter(|&i| self.pages[i].color == color && self.pages[i].last_used < frame)
                .min_by_key(|&i| self.pages[i].last_used);
            match lru {
                Some(i) => {
                    self.pages[i].reset();
                    self.map.retain(|_, e| e.is_none_or(|e| e.page != i));
                    i
                }
                None => self.new_page(device, gpu, color, frame),
            }
        };
        let (x, y) = self.pages[page].pack(w, h)?;
        Some((page, x, y))
    }

    /// The atlas entry for a glyph, rasterizing and uploading it on a miss.
    pub fn get(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu: &Gpu,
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
        if bmp.width == 0
            || bmp.height == 0
            || bmp.data.len() < (bmp.width * bmp.height * bpp) as usize
        {
            self.map.insert(key, None);
            return None;
        }
        let Some((page, x, y)) = self.alloc(device, gpu, bmp.width, bmp.height, bmp.color, frame)
        else {
            self.map.insert(key, None);
            return None;
        };
        self.pages[page].last_used = frame;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.pages[page].texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &bmp.data[..(bmp.width * bmp.height * bpp) as usize],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bmp.width * bpp),
                rows_per_image: Some(bmp.height),
            },
            wgpu::Extent3d {
                width: bmp.width,
                height: bmp.height,
                depth_or_array_layers: 1,
            },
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
        }
    }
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

fn write_pixels(queue: &wgpu::Queue, texture: &wgpu::Texture, w: u32, h: u32, bytes: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &bytes[..(w as usize) * (h as usize) * 4],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
}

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
    pub fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu: &Gpu,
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
                && img.rgba.len() >= (w as usize) * (h as usize) * 4
            {
                write_pixels(queue, texture, w, h, &img.rgba);
                t.id = img.id;
                return true;
            }
        }
        if w == 0 || h == 0 || w > gpu.max_dim || h > gpu.max_dim {
            return false;
        }
        let imported = img.native.as_ref().and_then(|n| n.import(device, queue));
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
            if bytes.len() < (w as usize) * (h as usize) * 4 {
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
            write_pixels(queue, &texture, w, h, bytes);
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
