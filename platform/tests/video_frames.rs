//! Frames of a video on the GPU: the frames of one stream take the place of each other, whatever
//! order their bytes are in, and a frame that stays on the decoder's surface is drawn from there,
//! or copied when the device cannot take it.
//!
//! These draw with the machine's GPU; on one with none they say so and pass.

#![cfg(not(target_family = "wasm"))]

use std::sync::Arc;

use weft_base::{Color, Radii, Rect, Size};
use weft_gfx::{Cmd, DisplayList, ImageData, NativeTexture, Renderer};
use weft_text::FontSystem;

struct Rig {
    device: &'static wgpu::Device,
    queue: &'static wgpu::Queue,
    fonts: FontSystem,
    renderer: Option<Renderer>,
}

fn rig() -> Option<Rig> {
    let _guard = weft_platform::shared_headless_lock();
    let (device, queue) = match weft_platform::shared_headless_device() {
        Ok(parts) => parts,
        Err(reason) if reason.starts_with("no GPU adapter:") => {
            eprintln!("{reason}: skipped");
            return None;
        }
        Err(reason) => panic!("could not create the test device: {reason}"),
    };
    let renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    Some(Rig {
        device,
        queue,
        fonts: FontSystem::new(),
        renderer: Some(renderer),
    })
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _guard = weft_platform::shared_headless_lock();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        if let Some(r) = self.renderer.as_mut() {
            r.release();
        }
        self.renderer = None;
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

impl Rig {
    /// The pixel at the middle of a 40 x 40 picture that is `image` over all of it.
    fn middle(&mut self, image: &Arc<ImageData>) -> [u8; 4] {
        let _guard = weft_platform::shared_headless_lock();
        let list = DisplayList {
            cmds: vec![Cmd::Image {
                rect: Rect::new(0.0, 0.0, 40.0, 40.0),
                radii: Radii::ZERO,
                image: Arc::clone(image),
                opacity: 1.0,
                tint: None,
                exact: false,
            }],
            clear: Color::BLACK,
            size: Size::new(40.0, 40.0),
            scale: 1.0,
        };
        let shot = self
            .renderer
            .as_mut()
            .expect("rig renderer")
            .render_to_image(self.device, self.queue, &mut self.fonts, &list);
        let at = ((20 * shot.width + 20) * 4) as usize;
        shot.data[at..at + 4].try_into().unwrap()
    }
}

fn solid(w: u32, h: u32, px: [u8; 4]) -> Vec<u8> {
    px.iter()
        .copied()
        .cycle()
        .take((w * h * 4) as usize)
        .collect()
}

#[test]
fn frames_of_a_stream_replace_each_other_in_the_order_the_decoder_wrote() {
    let Some(mut rig) = rig() else { return };
    let red = ImageData::frame(7, 8, 4, false, solid(8, 4, [255, 0, 0, 255]));
    let green = ImageData::frame(7, 8, 4, false, solid(8, 4, [0, 255, 0, 255]));
    // Blue, green, red, alpha: this is red.
    let bgra_red = ImageData::frame(7, 8, 4, true, solid(8, 4, [0, 0, 255, 255]));
    assert_eq!(rig.middle(&red), [255, 0, 0, 255]);
    assert_eq!(rig.middle(&green), [0, 255, 0, 255]);
    assert_eq!(rig.middle(&bgra_red), [255, 0, 0, 255]);
    // Back to a frame drawn before: its pixels, not the stream's last ones.
    assert_eq!(rig.middle(&green), [0, 255, 0, 255]);
}

#[test]
fn a_stream_that_changes_size_draws_the_new_size() {
    let Some(mut rig) = rig() else { return };
    let small = ImageData::frame(9, 8, 4, false, solid(8, 4, [255, 0, 0, 255]));
    let large = ImageData::frame(9, 16, 16, false, solid(16, 16, [0, 0, 255, 255]));
    assert_eq!(rig.middle(&small), [255, 0, 0, 255]);
    assert_eq!(rig.middle(&large), [0, 0, 255, 255]);
}

/// A frame the decoder holds: it makes a texture of the colour on the device it is asked for.
#[derive(Debug)]
struct Surface {
    color: [u8; 4],
    importable: bool,
}

impl NativeTexture for Surface {
    fn import(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<wgpu::Texture> {
        if !self.importable {
            return None;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test surface"),
            size: wgpu::Extent3d {
                width: 8,
                height: 4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            &solid(8, 4, self.color),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(32),
                rows_per_image: Some(4),
            },
            wgpu::Extent3d {
                width: 8,
                height: 4,
                depth_or_array_layers: 1,
            },
        );
        Some(texture)
    }

    fn copy(&self) -> Option<Vec<u8>> {
        Some(solid(8, 4, self.color))
    }
}

#[test]
fn a_frame_on_the_decoders_surface_is_drawn_from_it() {
    let Some(mut rig) = rig() else { return };
    // The surface is blue, green, red, alpha: red.
    let frame = ImageData::native_frame(
        3,
        8,
        4,
        Arc::new(Surface {
            color: [0, 0, 255, 255],
            importable: true,
        }),
    );
    assert_eq!(rig.middle(&frame), [255, 0, 0, 255]);
    let next = ImageData::native_frame(
        3,
        8,
        4,
        Arc::new(Surface {
            color: [0, 255, 0, 255],
            importable: true,
        }),
    );
    assert_eq!(rig.middle(&next), [0, 255, 0, 255]);
}

#[test]
fn a_frame_the_device_cannot_import_is_copied_and_still_drawn() {
    let Some(mut rig) = rig() else { return };
    let frame = ImageData::native_frame(
        4,
        8,
        4,
        Arc::new(Surface {
            color: [255, 0, 0, 255],
            importable: false,
        }),
    );
    // The copy is blue, green, red, alpha: blue.
    assert_eq!(rig.middle(&frame), [0, 0, 255, 255]);
}
