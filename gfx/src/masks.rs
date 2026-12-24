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

    /// How many masks are held.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn bind(&self, key: u64) -> Option<&wgpu::BindGroup> {
        self.map.get(&key)?.tex.as_ref().map(|t| &t.0)
    }

    fn put(&mut self, key: u64, entry: MaskTex) {
        let added = entry.bytes;
        if let Some(old) = self.map.insert(key, entry) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        self.bytes = self.bytes.saturating_add(added);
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
        let Some((c, (w, h, need))) =
            cov.and_then(|c| Self::valid_coverage_dims(c, gpu.max_dim).map(|d| (c, d)))
        else {
            self.put(
                key,
                MaskTex {
                    tex: None,
                    bytes: 0,
                    last_used: frame,
                },
            );
            return None;
        };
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
        let rect = IRect {
            x0: c.rect.x0,
            y0: c.rect.y0,
            x1: c.rect.x1,
            y1: c.rect.y1,
        };
        let bytes = u64::from(w) * u64::from(h);
        self.put(
            key,
            MaskTex {
                tex: Some((bind, rect)),
                bytes,
                last_used: frame,
            },
        );
        Some(rect)
    }

    /// Drops the masks not asked for lately, and the least recently used while over budget
    /// (never one used this frame).
    pub fn evict(&mut self, frame: u64) {
        self.map.retain(|_, m| {
            let keep = frame.saturating_sub(m.last_used) <= IDLE_FRAMES;
            if !keep {
                self.bytes = self.bytes.saturating_sub(m.bytes);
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
                self.bytes = self.bytes.saturating_sub(m.bytes);
            }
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

    fn map_bytes(masks: &Masks) -> u64 {
        masks.map.values().map(|m| m.bytes).sum()
    }

    #[test]
    fn put_overwrite_with_none_subtracts_old_bytes() {
        let mut masks = Masks::new();
        for frame in 1..=64u64 {
            masks.put(
                7,
                MaskTex {
                    tex: None,
                    bytes: 1 << 20,
                    last_used: frame,
                },
            );
            assert_eq!(masks.bytes, 1 << 20);
            assert_eq!(masks.bytes, map_bytes(&masks));

            // Overwriting with an empty/None mask must release the previous entry's bytes.
            masks.put(
                7,
                MaskTex {
                    tex: None,
                    bytes: 0,
                    last_used: frame + 1,
                },
            );
            assert_eq!(masks.bytes, 0);
            assert_eq!(masks.bytes, map_bytes(&masks));
        }
    }

    #[test]
    fn put_and_evict_keep_bytes_in_sync_with_map() {
        let mut masks = Masks::new();
        masks.put(
            1,
            MaskTex {
                tex: None,
                bytes: 30 << 20,
                last_used: 1,
            },
        );
        masks.put(
            2,
            MaskTex {
                tex: None,
                bytes: 25 << 20,
                last_used: 2,
            },
        );
        assert_eq!(masks.bytes, 55 << 20);
        assert_eq!(masks.bytes, map_bytes(&masks));

        // Over budget at frame 3: LRU entry (key 1) is evicted, leaving key 2 under 48 MiB.
        masks.evict(3);
        assert_eq!(masks.bytes, 25 << 20);
        assert_eq!(masks.bytes, map_bytes(&masks));
        assert!(!masks.map.contains_key(&1));
        assert!(masks.map.contains_key(&2));

        // Idle eviction after IDLE_FRAMES drops key 2 to zero bytes.
        masks.evict(2 + IDLE_FRAMES + 1);
        assert_eq!(masks.bytes, 0);
        assert!(masks.map.is_empty());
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
    fn insert_overwrite_none_and_short_buffer_keeps_bytes_accurate() {
        let Some((device, queue, gpu)) = test_gpu() else {
            return;
        };
        let mut masks = Masks::new();
        let valid = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 16,
                y1: 16,
            },
            data: vec![128; 256],
        };

        assert!(
            masks
                .insert(&device, &queue, &gpu, 42, Some(&valid), 1)
                .is_some()
        );
        assert_eq!(masks.bytes, 256);

        // Overwriting with None must subtract old bytes instead of leaking them.
        assert_eq!(masks.insert(&device, &queue, &gpu, 42, None, 2), None);
        assert_eq!(masks.bytes, 0);
        assert_eq!(masks.bytes, map_bytes(&masks));

        // Re-insert valid mask, then overwrite with truncated data: must not panic and must
        // subtract the previous 256 bytes.
        assert!(
            masks
                .insert(&device, &queue, &gpu, 42, Some(&valid), 3)
                .is_some()
        );
        assert_eq!(masks.bytes, 256);
        let short = Coverage {
            rect: PixelRect {
                x0: 0,
                y0: 0,
                x1: 16,
                y1: 16,
            },
            data: vec![128; 10],
        };
        assert_eq!(
            masks.insert(&device, &queue, &gpu, 42, Some(&short), 4),
            None
        );
        assert_eq!(masks.bytes, 0);
        assert_eq!(masks.bytes, map_bytes(&masks));
    }
}
