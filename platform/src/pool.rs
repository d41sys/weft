//! How a window of macOS shows its frames: pictures of its own, each an `IOSurface` a texture
//! draws into, put on a layer over the window's Metal layer one after the other.
//!
//! The Metal layer gives out two or three drawables and takes each back some time after a
//! refresh, so a frame waits for one, and each costs the work of several threads of the system.
//! The window server takes whatever picture is on the layer when it composites; one is drawn
//! into again when neither it nor the GPU has a use for it.

use std::collections::VecDeque;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFType, CGPoint};
use objc2_core_graphics::{CGColorSpace, kCGColorSpaceDisplayP3, kCGColorSpaceSRGB};
use objc2_foundation::{NSDictionary, NSNull, NSString};
use objc2_io_surface::{
    IOSurfaceRef, kIOSurfaceBytesPerElement, kIOSurfaceColorSpace, kIOSurfaceHeight,
    kIOSurfacePixelFormat, kIOSurfaceWidth,
};
use objc2_metal::{
    MTLCommandBuffer, MTLCommandQueue, MTLDevice, MTLPixelFormat, MTLStorageMode,
    MTLTextureDescriptor, MTLTextureType, MTLTextureUsage,
};
use objc2_quartz_core::{CAAction, CAAutoresizingMask, CALayer, CATransaction};
use wgpu::hal::api::Metal;

/// One on screen, one the window server may still read, and frames on their way.
const COUNT: usize = 5;

/// What the pictures are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kind {
    pub size: (u32, u32),
    pub p3: bool,
    pub opaque: bool,
}

struct Picture {
    surface: CFRetained<IOSurfaceRef>,
    texture: wgpu::Texture,
    kind: Kind,
    /// A frame is drawn into it, up to the end of the GPU's work as far as was heard of it
    /// (`wgpu::Device::poll`).
    taken: AtomicBool,
    /// It is still to be put on the layer, which may come after the end of that work.
    queued: AtomicBool,
    /// It is the one on the layer.
    shown: AtomicBool,
}

// SAFETY: an `IOSurface` is counted and asked whether it is in use from any thread; its pixels
// are only touched by the GPU, through the texture, which is `Send` and `Sync` itself.
unsafe impl Send for Picture {}
// SAFETY: as above.
unsafe impl Sync for Picture {}

/// The layer the pictures are put on, and which one is.
struct Front {
    layer: Retained<CALayer>,
    picture: Option<Arc<Picture>>,
    /// The number of the frame it shows.
    frame: u64,
    scale: f64,
}

// SAFETY: Core Animation's layers may be changed from any thread inside a transaction, and this
// one is only by who holds the lock it is in.
unsafe impl Send for Front {}

pub(crate) struct Pool {
    front: Arc<Mutex<Front>>,
    pictures: Vec<Arc<Picture>>,
    /// The work of the frames drawn into them that was not waited for, the oldest first.
    drawing: VecDeque<wgpu::SubmissionIndex>,
    frames: u64,
}

/// The system made no picture.
pub(crate) struct NoPicture;

/// A frame that is drawn into a picture of the pool.
#[must_use]
pub(crate) struct Frame {
    picture: Arc<Picture>,
    number: u64,
}

impl Frame {
    pub fn view(&self) -> wgpu::TextureView {
        self.picture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default())
    }
}

impl Pool {
    /// A pool for the window `surface` is of; `None` where it is not drawn on with Metal.
    pub fn new(surface: &wgpu::Surface<'static>) -> Option<Pool> {
        // SAFETY: the layer is only read and given a child, on the thread of the window.
        let hal = unsafe { surface.as_hal::<Metal>() }?;
        let parent = hal.render_layer().lock().clone();
        let layer = CALayer::layer();
        // A picture and its size change at once, with no animation between.
        let none = NSNull::null();
        let keys = ["bounds", "position", "contents", "contentsScale"].map(NSString::from_str);
        let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
        let actions: Vec<&ProtocolObject<dyn CAAction>> = keys
            .iter()
            .map(|_| ProtocolObject::from_ref(&*none))
            .collect();
        layer.setActions(Some(&NSDictionary::from_slices(&keys, &actions)));
        // It stays at the top left of a window that is being resized.
        let flipped = parent.contentsAreFlipped();
        layer.setAnchorPoint(CGPoint::new(0.0, if flipped { 0.0 } else { 1.0 }));
        layer.setAutoresizingMask(
            CAAutoresizingMask::LayerMaxXMargin
                | if flipped {
                    CAAutoresizingMask::LayerMaxYMargin
                } else {
                    CAAutoresizingMask::LayerMinYMargin
                },
        );
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        layer.setFrame(parent.bounds());
        parent.addSublayer(&layer);
        CATransaction::commit();
        Some(Pool {
            front: Arc::new(Mutex::new(Front {
                layer,
                picture: None,
                frame: 0,
                scale: 0.0,
            })),
            pictures: Vec::new(),
            drawing: VecDeque::new(),
            frames: 0,
        })
    }

    /// Whether the last frame was given a picture of `kind`.
    pub fn is_of(&self, kind: Kind) -> bool {
        self.pictures.last().is_some_and(|p| p.kind == kind)
    }

    /// Gives back the pictures that are not on screen.
    pub fn trim(&mut self) {
        self.pictures.retain(|p| p.shown.load(Ordering::Acquire));
    }

    /// A picture to draw a frame into, which is to be given to `show`; `None` while there is a
    /// use for each. An error when the system makes none.
    pub fn take(&mut self, device: &wgpu::Device, kind: Kind) -> Result<Option<Frame>, NoPicture> {
        self.pictures.retain(|p| p.kind == kind);
        // Hears what the GPU is done with.
        let _ = device.poll(wgpu::PollType::Poll);
        // `queued` before `shown`: a picture is the one shown before it is no more to be put on
        // the layer. The lock of the layer is not asked for, which is held for a transaction.
        let free = self.pictures.iter().find(|p| {
            !p.taken.load(Ordering::Acquire)
                && !p.queued.load(Ordering::Acquire)
                && !p.shown.load(Ordering::Acquire)
                && !p.surface.is_in_use()
        });
        let picture = match free {
            Some(p) => Arc::clone(p),
            None if self.pictures.len() < COUNT => {
                let made = Arc::new(make(device, kind).ok_or(NoPicture)?);
                self.pictures.push(Arc::clone(&made));
                made
            }
            None => return Ok(None),
        };
        picture.taken.store(true, Ordering::Release);
        self.frames += 1;
        Ok(Some(Frame {
            picture,
            number: self.frames,
        }))
    }

    /// Waits for a picture there may be a use for no more: until the GPU has drawn the oldest
    /// frame it has, or a moment where the window server alone holds them.
    pub fn wait(&mut self, device: &wgpu::Device) {
        const MOMENT: Duration = Duration::from_micros(300);
        const LONGEST: Duration = Duration::from_millis(100);
        let Some(oldest) = self.drawing.pop_front() else {
            return std::thread::sleep(MOMENT);
        };
        let _ = device.poll(wgpu::PollType::Wait {
            submission_index: Some(oldest),
            timeout: Some(LONGEST),
        });
    }

    /// Shows `frame`, whose drawing `queue` was given as `work`, when the GPU has it: the window server
    /// waits for work the GPU has, and not for what is to come.
    pub fn show(
        &mut self,
        queue: &wgpu::Queue,
        work: Option<&wgpu::SubmissionIndex>,
        frame: Frame,
        scale: f64,
    ) {
        if self.drawing.len() == COUNT {
            self.drawing.pop_front();
        }
        self.drawing.extend(work.cloned());
        // SAFETY: the queue is only given a further buffer, after those it has.
        let Some(hal) = (unsafe { queue.as_hal::<Metal>() }) else {
            return;
        };
        let Some(buffer) = hal.as_raw().commandBuffer() else {
            return;
        };
        let front = Arc::clone(&self.front);
        let Frame { picture, number } = frame;
        picture.queued.store(true, Ordering::Release);
        let drawn = Arc::clone(&picture);
        queue.on_submitted_work_done(move || drawn.taken.store(false, Ordering::Release));
        let scheduled = RcBlock::new(move |_: NonNull<ProtocolObject<dyn MTLCommandBuffer>>| {
            let mut front = front.lock().unwrap_or_else(PoisonError::into_inner);
            front.put(&picture, number, scale);
            picture.queued.store(false, Ordering::Release);
        });
        // SAFETY: the buffer is not committed yet, and Metal keeps the block, which owns all it
        // uses and may run on any thread, until it has called it.
        unsafe { buffer.addScheduledHandler(RcBlock::as_ptr(&scheduled)) };
        buffer.commit();
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        let front = self.front.lock().unwrap_or_else(PoisonError::into_inner);
        front.layer.removeFromSuperlayer();
    }
}

impl Front {
    /// Puts `picture` on the layer, unless a later frame is there.
    fn put(&mut self, picture: &Arc<Picture>, frame: u64, scale: f64) {
        if frame <= self.frame {
            return;
        }
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let kind = picture.kind;
        if self.picture.as_ref().is_none_or(|p| p.kind != kind) || self.scale != scale {
            self.layer.setContentsScale(scale);
            self.layer.setOpaque(kind.opaque);
            let mut bounds = self.layer.bounds();
            bounds.size.width = f64::from(kind.size.0) / scale;
            bounds.size.height = f64::from(kind.size.1) / scale;
            self.layer.setBounds(bounds);
            self.scale = scale;
        }
        // SAFETY: a layer takes an `IOSurface` for its contents, and a CoreFoundation object is
        // an Objective-C one.
        unsafe {
            let contents: &AnyObject = NonNull::from(&*picture.surface).cast().as_ref();
            self.layer.setContents(Some(contents));
        }
        CATransaction::commit();
        CATransaction::flush();
        // The one before is given back when the window server has the new one.
        picture.shown.store(true, Ordering::Release);
        if let Some(before) = self.picture.replace(Arc::clone(picture)) {
            before.shown.store(false, Ordering::Release);
        }
        self.frame = frame;
    }
}

fn make(device: &wgpu::Device, kind: Kind) -> Option<Picture> {
    let (width, height) = kind.size;
    let numbers = [
        i64::from(width),
        i64::from(height),
        4,
        i64::from(i32::from_be_bytes(*b"BGRA")),
    ]
    .map(CFNumber::new_i64);
    // SAFETY: constants of the framework.
    let keys = unsafe {
        [
            kIOSurfaceWidth,
            kIOSurfaceHeight,
            kIOSurfaceBytesPerElement,
            kIOSurfacePixelFormat,
        ]
    };
    let values = numbers.each_ref().map(|n| -> &CFType { n });
    let about = CFDictionary::from_slices(&keys, &values);
    // SAFETY: each key has the number it takes.
    let surface = unsafe { IOSurfaceRef::new(about.as_opaque()) }?;
    // SAFETY: constants of the framework.
    let space = unsafe {
        if kind.p3 {
            kCGColorSpaceDisplayP3
        } else {
            kCGColorSpaceSRGB
        }
    };
    let space = CGColorSpace::with_name(Some(space))?.property_list()?;
    // SAFETY: the key takes the property list of a colour space.
    unsafe { surface.set_value(kIOSurfaceColorSpace, &space) };

    let about = MTLTextureDescriptor::new();
    about.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
    // SAFETY: the size of the surface, which is not zero.
    unsafe {
        about.setWidth(width as usize);
        about.setHeight(height as usize);
    }
    about.setUsage(MTLTextureUsage::RenderTarget);
    // SAFETY: the device is only asked for a texture.
    let hal = unsafe { device.as_hal::<Metal>() }?;
    let raw = hal.raw_device();
    about.setStorageMode(if raw.hasUnifiedMemory() {
        MTLStorageMode::Shared
    } else {
        MTLStorageMode::Managed
    });
    let texture = raw.newTextureWithDescriptor_iosurface_plane(&about, &surface, 0)?;
    let extent = wgpu::hal::CopyExtent {
        width,
        height,
        depth: 1,
    };
    let format = wgpu::TextureFormat::Bgra8Unorm;
    // SAFETY: a flat BGRA8 texture of that size, with one level.
    let texture = unsafe {
        wgpu::hal::metal::Device::texture_from_raw(
            texture,
            format,
            MTLTextureType::Type2D,
            1,
            1,
            extent,
            None,
        )
    };
    let about = wgpu::TextureDescriptor {
        label: Some("weft window picture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    };
    // SAFETY: the texture is of this device and as `about` says. What it holds is of no use: a
    // frame covers all of it.
    let texture = unsafe {
        device.create_texture_from_hal::<Metal>(texture, &about, wgpu::TextureUses::UNINITIALIZED)
    };
    Some(Picture {
        surface,
        texture,
        kind,
        taken: AtomicBool::new(false),
        queued: AtomicBool::new(false),
        shown: AtomicBool::new(false),
    })
}
