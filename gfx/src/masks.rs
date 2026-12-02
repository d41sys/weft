//! Coverage masks of paths: how much of each pixel a filled or stroked path covers, made on the
//! CPU, held on the GPU as one-channel textures and kept while a frame may ask for them again.

use std::collections::HashMap;

use crate::gpu::Gpu;
use crate::plan::IRect;
use crate::raster::Coverage;

/// Masks unused for this many frames are dropped.
const IDLE_FRAMES: u64 = 90;
/// What the masks may hold between frames, in bytes; the least recently used go first.
const BUDGET: u64 = 48 << 20;

struct MaskTex {
    /// `None` when the path covers nothing in the region it was asked for.
    tex: Option<(wgpu::BindGroup, IRect)>,
    bytes: u64,
    last_used: u64,
}

pub(crate) struct Masks {
    map: HashMap<u64, MaskTex>,
    bytes: u64,
}

impl Masks {
    pub fn new() -> Masks {
        Masks {
            map: HashMap::new(),
            bytes: 0,
        }
    }

    /// The pixels the mask for `key` covers, if it is held: `Some(None)` is a mask that covers
    /// nothing.
    pub fn get(&mut self, key: u64, frame: u64) -> Option<Option<IRect>> {
        let m = self.map.get_mut(&key)?;
        m.last_used = frame;
        Some(m.tex.as_ref().map(|t| t.1))
    }

    pub fn bind(&self, key: u64) -> Option<&wgpu::BindGroup> {
        self.map.get(&key)?.tex.as_ref().map(|t| &t.0)
    }

    /// Holds the coverage as the mask for `key`; returns the pixels it covers.
    pub fn insert(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu: &Gpu,
        key: u64,
        cov: Option<&Coverage>,
        frame: u64,
    ) -> Option<IRect> {
        let Some(c) = cov.filter(|c| {
            !c.rect.is_empty() && c.rect.w() <= gpu.max_dim && c.rect.h() <= gpu.max_dim
        }) else {
            self.map.insert(
                key,
                MaskTex {
                    tex: None,
                    bytes: 0,
                    last_used: frame,
                },
            );
            return None;
        };
        let (w, h) = (c.rect.w(), c.rect.h());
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
            &c.data,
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
        let rect = IRect {
            x0: c.rect.x0,
            y0: c.rect.y0,
            x1: c.rect.x1,
            y1: c.rect.y1,
        };
        let bytes = u64::from(w) * u64::from(h);
        self.bytes += bytes;
        if let Some(old) = self.map.insert(
            key,
            MaskTex {
                tex: Some((bind, rect)),
                bytes,
                last_used: frame,
            },
        ) {
            self.bytes -= old.bytes;
        }
        Some(rect)
    }

    /// Drops the masks not asked for lately, and the least recently used while over budget
    /// (never one used this frame).
    pub fn evict(&mut self, frame: u64) {
        self.map.retain(|_, m| {
            let keep = frame.saturating_sub(m.last_used) <= IDLE_FRAMES;
            if !keep {
                self.bytes -= m.bytes;
            }
            keep
        });
        if self.bytes <= BUDGET {
            return;
        }
        let mut by_age: Vec<(u64, u64)> = self
            .map
            .iter()
            .filter(|(_, m)| m.last_used < frame)
            .map(|(k, m)| (m.last_used, *k))
            .collect();
        by_age.sort_unstable();
        for (_, key) in by_age {
            if self.bytes <= BUDGET {
                break;
            }
            if let Some(m) = self.map.remove(&key) {
                self.bytes -= m.bytes;
            }
        }
    }
}
