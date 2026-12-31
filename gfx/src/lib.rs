//! weft-gfx: the GPU renderer. Turns a `DisplayList` into pixels with wgpu
//! (Metal): rounded rects and borders by signed distance, analytic shadows,
//! gradients (linear, radial and conic, dithered so that they do not band), paths (filled and
//! stroked, with dashes, joins, caps and a trimmed length), images, a glyph atlas fed by
//! `weft-text`, clips (rounded boxes, and any path), and
//! compositing layers with opacity, transforms, blend modes, filters and
//! backdrop filters (blur behind glass). Keeps the last frame and redraws only
//! the damaged region.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file; private modules hold the implementation.

#![forbid(unsafe_code)]

mod atlas;
mod batch;
mod damage;
mod drawn;
mod filters;
mod gpu;
mod kept;
mod masks;
mod path;
mod placed;
mod plan;
pub mod raster;
mod timing;

use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use web_time::{Duration, Instant};

use weft_base::{BlendMode, Color, Edges, Filter, Point, Projective, Radii, Rect, Size, Transform};
use weft_text::{FontSystem, TextLayout};

pub use crate::damage::{Stretch, stretches};
pub use crate::drawn::{
    DrawSpec, DrawTarget, Drawing, GpuMesh, LayerEffect, MeshView, SHADER_VALUES, Shader,
    ShaderError, Vertex,
};
pub use crate::path::{Cap, Dash, FillRule, Join, Path, Seg, Stroke, Trim};
pub use crate::timing::{FrameTimer, GpuTiming};

use crate::atlas::{Atlas, Images};
use crate::gpu::{DataTex, Gpu, PASS_BYTES, Pool, StagingPool, StreamBuf};
use crate::kept::Kept;
use crate::masks::Masks;
use crate::plan::{Bind, IRect, Planner, Scratch, Step};

/// One color stop in a gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// 0..=1.
    pub offset: f32,
    /// Stop color.
    pub color: Color,
}

/// Fill or stroke paint: a solid color or a gradient.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// Uniform solid color.
    Solid(Color),
    /// Stops along `start` → `end` (same space as the shape). `repeat` tiles the stops.
    Linear {
        /// Starting point of the gradient line.
        start: Point,
        /// Ending point of the gradient line.
        end: Point,
        /// Color stops ordered by offset.
        stops: Arc<[GradientStop]>,
        /// Whether the gradient repeats beyond `0..=1`.
        repeat: bool,
    },
    /// Elliptical: `radius` per axis.
    Radial {
        /// Center point of the ellipse.
        center: Point,
        /// Horizontal and vertical radii.
        radius: Size,
        /// Color stops ordered by offset.
        stops: Arc<[GradientStop]>,
        /// Whether the gradient repeats beyond `0..=1`.
        repeat: bool,
    },
    /// Round `center`: the stops run once around it, clockwise, from the direction `start`
    /// radians clockwise from straight up. `repeat` tiles the stops within the turn.
    Conic {
        /// Center point of the sweep.
        center: Point,
        /// Starting angle in radians clockwise from straight up.
        start: f32,
        /// Color stops ordered by offset.
        stops: Arc<[GradientStop]>,
        /// Whether the gradient repeats within the full turn.
        repeat: bool,
    },
}

/// How the inside of a path is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PathFill {
    /// Paint used to fill the interior.
    pub paint: Paint,
    /// Winding rule determining which regions are inside.
    pub rule: FillRule,
}

/// How the line of a path is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PathStroke {
    /// Paint used to draw the stroke.
    pub paint: Paint,
    /// Stroke geometry parameters (width, cap, join, dashes, trim).
    pub stroke: Stroke,
}

/// Visual style of a box border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BorderKind {
    /// Continuous solid line.
    #[default]
    Solid,
    /// Repeated rectangular dashes.
    Dashed,
    /// Repeated circular dots.
    Dotted,
}

/// Which renderer asks. Two devices cannot be told apart by `==`, which compares places within
/// their own instances: the device a window gets after it lost one is equal to the lost one.
#[derive(Clone, Debug)]
pub struct RendererId(Arc<drawn::Apart>);

/// A frame that already lives in memory the GPU can read, handed over by the system that decoded
/// it (a video frame on a surface of the decoder, a page's video element): `import` makes a
/// texture of it on `device`, with `queue` for an API that copies on the GPU's own timeline,
/// without copying the pixels through memory where the API allows. The texture holds what keeps the frame's
/// memory alive until the GPU is done with it.
pub trait NativeTexture: std::fmt::Debug + Send + Sync {
    /// The frame as a texture that can be sampled, or `None` when this device cannot take it.
    /// What it keeps of the GPU for the next frame it keeps by `renderer`: a texture or a pipeline
    /// belongs to the device it was made on.
    fn import(
        &self,
        renderer: &RendererId,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<wgpu::Texture>;

    /// The frame copied to memory as blue, green, red, alpha, rows packed: what the renderer
    /// draws when `import` cannot make a texture.
    fn copy(&self) -> Option<Vec<u8>> {
        None
    }
}

/// Decoded pixels. `id` is unique per `ImageData::new` call; the renderer
/// caches the GPU texture by it and drops it when unused for a while.
#[derive(Debug)]
pub struct ImageData {
    /// Unique identifier assigned when this image was created.
    pub id: u64,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// RGBA8, sRGB, premultiplied alpha, rows packed (BGRA8 when `bgra`). Empty for a frame
    /// that is `native`.
    pub rgba: Vec<u8>,
    /// The bytes are in the order blue, green, red, alpha, which the GPU reads as they are.
    pub bgra: bool,
    /// The frames of one video share a stream: the renderer keeps one texture for it and
    /// replaces its pixels with each new frame, where an ordinary image has a texture of its own
    /// until it is not drawn for a while. 0 for an ordinary image.
    pub stream: u64,
    /// The frame's pixels where the decoder made them, when they are not in `rgba`.
    pub native: Option<Arc<dyn NativeTexture>>,
}

impl PartialEq for ImageData {
    /// An id is made for each image, so two images are the same when they have the same id.
    fn eq(&self, o: &ImageData) -> bool {
        self.id == o.id
    }
}

static NEXT_IMAGE: AtomicU64 = AtomicU64::new(1);

impl ImageData {
    /// Creates an RGBA8 premultiplied image with a fresh unique `id`.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Arc<ImageData> {
        Arc::new(ImageData {
            id: NEXT_IMAGE.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            rgba,
            bgra: false,
            stream: 0,
            native: None,
        })
    }

    /// A frame of the video `stream`, as bytes the decoder wrote in the order blue, green, red,
    /// alpha (`bgra`) or red, green, blue, alpha, opaque or premultiplied, rows packed.
    pub fn frame(
        stream: u64,
        width: u32,
        height: u32,
        bgra: bool,
        pixels: Vec<u8>,
    ) -> Arc<ImageData> {
        Arc::new(ImageData {
            id: NEXT_IMAGE.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            rgba: pixels,
            bgra,
            stream,
            native: None,
        })
    }

    /// A frame of the video `stream` that stays where the decoder made it.
    pub fn native_frame(
        stream: u64,
        width: u32,
        height: u32,
        native: Arc<dyn NativeTexture>,
    ) -> Arc<ImageData> {
        Arc::new(ImageData {
            id: NEXT_IMAGE.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            rgba: Vec::new(),
            bgra: false,
            stream,
            native: Some(native),
        })
    }

    /// The key the renderer keeps the texture under: the stream, or the image's own id.
    pub(crate) fn slot(&self) -> u64 {
        if self.stream == 0 {
            self.id
        } else {
            self.stream | (1 << 63)
        }
    }
}

/// A compositing group. Its content draws into an offscreen texture that is
/// then composited with `opacity`, `blend` and `filters`. `backdrop` filters
/// apply to what is already drawn behind `bounds` (clipped by `radii`) before
/// the content draws on top.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// Stable per node; damage tracking and inspectors use it.
    pub id: u64,
    /// The layer's extent in the parent space, before `transform`.
    pub bounds: Rect,
    /// Corner radii applied when clipping the backdrop copy.
    pub radii: Radii,
    /// Group opacity multiplier (`0.0..=1.0`).
    pub opacity: f32,
    /// Applied to the content (already includes the transform origin).
    pub transform: Projective,
    /// Blend mode used when compositing this layer onto its parent.
    pub blend: BlendMode,
    /// Filter chain applied to the layer's rendered content.
    pub filters: Vec<Filter>,
    /// Draws the layer's picture again with a shader, before the filters.
    pub effect: Option<Box<LayerEffect>>,
    /// Filter chain applied to the backdrop behind `bounds`.
    pub backdrop: Vec<Filter>,
}

/// One drawing command. Coordinates are logical px in the space of the
/// enclosing layers (window space when no transformed layer is open).
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// A filled rectangle with optional rounded corners.
    Rect {
        /// Bounding box in logical px.
        rect: Rect,
        /// Corner radii.
        radii: Radii,
        /// Fill paint.
        paint: Paint,
    },
    /// A stroked box border around a rounded rectangle.
    Border {
        /// Outer border box in logical px.
        rect: Rect,
        /// Outer corner radii.
        radii: Radii,
        /// Border thickness per edge.
        widths: Edges<f32>,
        /// Border color per edge.
        colors: Edges<Color>,
        /// Solid, dashed, or dotted line style.
        kind: BorderKind,
    },
    /// `rect` is the box casting the shadow; `inset` draws inside it.
    Shadow {
        /// Reference box casting the shadow.
        rect: Rect,
        /// Corner radii of the reference box.
        radii: Radii,
        /// Shadow offset from `rect`.
        offset: Point,
        /// Blur standard deviation in logical px.
        blur: f32,
        /// Expansion (or contraction when negative) in logical px.
        spread: f32,
        /// Shadow color.
        color: Color,
        /// Whether the shadow is drawn inside the box instead of outside.
        inset: bool,
    },
    /// Glyphs of `layout` with their top-left at `origin`; each glyph takes `colors[glyph.run]`
    /// (the last colour if the run index is out of range).
    Text {
        /// Top-left position of the text layout.
        origin: Point,
        /// Laid-out paragraph glyphs.
        layout: Arc<TextLayout>,
        /// Per-run foreground colors.
        colors: Arc<[Color]>,
    },
    /// Scaled to fill `rect`. With a `tint`, only the image's opacity is used and the pixels take
    /// the tint's colour (straight sRGB, its alpha multiplies); this is how a coverage bitmap,
    /// such as an icon, is recoloured with no new picture. With `exact`, and a `rect` that
    /// covers as many device pixels as the image has, each device pixel takes the image pixel
    /// under it with no filtering; otherwise the image is resampled.
    Image {
        /// Destination rectangle in logical px.
        rect: Rect,
        /// Corner radii clipping the image.
        radii: Radii,
        /// Source image pixels or native texture.
        image: Arc<ImageData>,
        /// Opacity multiplier (`0.0..=1.0`).
        opacity: f32,
        /// Optional tint color overriding the image's RGB channels.
        tint: Option<Color>,
        /// Whether to sample 1:1 without filtering when pixel dimensions match.
        exact: bool,
    },
    /// A path filled and/or stroked. The path is in its own space; `transform` takes it to the
    /// space of the commands around (the stroke's width goes with it). The fill is drawn first.
    /// Paints are in the space of the enclosing commands, as a rectangle's are.
    Path {
        /// Vector outline to render.
        path: Arc<Path>,
        /// Transform from path space to enclosing command space.
        transform: Transform,
        /// Optional interior fill.
        fill: Option<PathFill>,
        /// Optional outline stroke.
        stroke: Option<PathStroke>,
    },
    /// Pushes a rounded-rectangle clip onto the clip stack.
    PushClip {
        /// Clip rectangle in logical px.
        rect: Rect,
        /// Corner radii of the clip region.
        radii: Radii,
    },
    /// Pops the most recent rounded-rectangle clip.
    PopClip,
    /// Everything up to the matching `PopPathClip` is seen only inside the path (outside it,
    /// with `invert`), edges anti-aliased like a path's own.
    PushPathClip {
        /// Vector outline defining the clip mask.
        path: Arc<Path>,
        /// Transform from path space to enclosing command space.
        transform: Transform,
        /// Winding rule for the clip outline.
        rule: FillRule,
        /// When `true`, keeps pixels outside the path instead of inside.
        invert: bool,
    },
    /// Pops the most recent path clip.
    PopPathClip,
    /// Opens an offscreen compositing layer.
    PushLayer(Layer),
    /// Closes and composites the most recent layer.
    PopLayer,
}

/// Complete list of drawing commands for one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayList {
    /// Ordered drawing commands to execute.
    pub cmds: Vec<Cmd>,
    /// The window's background; transparent windows use `Color::TRANSPARENT`.
    pub clear: Color,
    /// Logical size.
    pub size: Size,
    /// Physical px per logical px.
    pub scale: f32,
}

/// Rendering statistics collected for the most recent frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameStats {
    /// Total commands in the display list.
    pub cmds: u32,
    /// Number of GPU draw calls issued.
    pub draw_calls: u32,
    /// Number of offscreen compositing layers rendered.
    pub layers: u32,
    /// Number of layers that used backdrop filters.
    pub backdrops: u32,
    /// Number of glyphs emitted during the frame.
    pub glyphs: u32,
    /// Number of allocated glyph atlas pages.
    pub atlas_pages: u32,
    /// The logical rect that holds everything redrawn this frame; `None` = nothing was.
    pub damage: Option<Rect>,
    /// How many rectangles it was redrawn in: changes that are far apart are redrawn apart.
    pub damage_rects: u32,
    /// CPU time spent in `render`, ms.
    pub cpu_ms: f32,
    /// Some of the text lacks glyphs, left out to keep to `Renderer::limit_new_glyphs`: drawing
    /// the same list again adds them.
    pub unfinished: bool,
}

/// What a `Renderer` holds on the GPU (see `Renderer::usage`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuUse {
    /// Layer textures held (the retained frame's too).
    pub pool_textures: u32,
    /// Total GPU memory in bytes for pooled layer textures.
    pub pool_bytes: u64,
    /// Pages of the glyph atlas.
    pub atlas_pages: u32,
    /// Total GPU memory in bytes for glyph atlas pages.
    pub atlas_bytes: u64,
    /// Textures of the pictures drawn.
    pub image_textures: u32,
    /// Total GPU memory in bytes for cached image textures.
    pub image_bytes: u64,
    /// The buffers and tables the draw commands are uploaded in: instances, clips, gradient
    /// stops and passes. They are kept for the next frame, not given back by `release`.
    pub buffer_bytes: u64,
}

/// The colour space the pixels of a frame are in: what the surface (or the picture read back) is
/// told its numbers mean.
///
/// Colours in a `DisplayList` are extended sRGB (`Color::display_p3` makes one beyond sRGB). In
/// `Srgb` they are drawn as they are, a component outside 0..=1 held to it; in `DisplayP3` each
/// colour, gradient stop and picture is converted to Display P3 first, so that a colour sRGB has
/// looks the same and one it has not is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OutputSpace {
    /// Standard sRGB output space.
    #[default]
    Srgb,
    /// Wide-gamut Display P3 output space.
    DisplayP3,
}

impl OutputSpace {
    /// The surface colour space that shows this one's numbers as they are.
    pub fn surface(self) -> wgpu::SurfaceColorSpace {
        match self {
            OutputSpace::Srgb => wgpu::SurfaceColorSpace::Srgb,
            OutputSpace::DisplayP3 => wgpu::SurfaceColorSpace::DisplayP3,
        }
    }
}

/// Pixels read back from the GPU: RGBA8, straight alpha, rows packed, in the colour space the
/// renderer drew them in (a PNG made of one says which).
#[derive(Clone, Debug, PartialEq)]
pub struct RgbaImage {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Packed straight-alpha RGBA8 pixel bytes (`width * height * 4`).
    pub data: Vec<u8>,
    /// Output color space the pixels were rendered in.
    pub space: OutputSpace,
}

/// Encodes a PNG file; a picture in Display P3 carries the `cICP` chunk that says so (an sRGB
/// one says it with `sRGB`), so a viewer shows its colours as drawn.
pub fn encode_png(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width, img.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if img.space == OutputSpace::Srgb {
            enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        }
        let mut writer = enc
            .write_header()
            .expect("png header for a valid RgbaImage");
        if img.space == OutputSpace::DisplayP3 {
            // Primaries of Display P3 (12), the sRGB curve (13), RGB (0), full range (1).
            writer
                .write_chunk(png::chunk::cICP, &[12, 13, 0, 1])
                .expect("png colour chunk");
        }
        writer
            .write_image_data(&img.data)
            .expect("png data matches width * height * 4");
        writer.finish().expect("png trailer");
    }
    out
}

/// The GPU renderer. One per device; keeps the previous frame so it can redraw only what changed.
///
/// Colours blend in sRGB-encoded space (as browsers do) on a retained 8-bit texture holding
/// premultiplied pixels; the final blit converts for *Srgb targets. Frames that change most of the
/// window one after the other are drawn into a target of the same format itself, whole, without the
/// blit. Layer `radii` clip only the backdrop copy; clip layer content with a `PushClip` when it
/// should be rounded too.
pub struct Renderer {
    gpu: Gpu,
    atlas: Atlas,
    images: Images,
    masks: Masks,
    pool: Pool,
    staging: StagingPool,
    scratch: Scratch,
    inst_buf: StreamBuf,
    clip_tex: DataTex,
    stop_tex: DataTex,
    pass_buf: StreamBuf,
    pass_bytes: Vec<u8>,
    bg0: Option<wgpu::BindGroup>,
    /// Pool texture holding the last frame, with the size it was made for.
    retained: Option<(usize, u32, u32)>,
    /// The last frame was drawn into its target itself: the retained one is an older frame.
    behind: bool,
    /// The last frame changed most of the window, and nothing in it read the frame so far.
    sweeping: bool,
    prev: Option<DisplayList>,
    /// The last work the queue was given for a frame.
    submitted: Option<wgpu::SubmissionIndex>,
    /// Pictures of the layers of `prev`.
    kept: Kept,
    stats: FrameStats,
    layers: Vec<(u64, Rect, bool)>,
    frame: u64,
    /// The effects it has begun to compile, by how many had been made.
    effects_seen: u64,
    space: OutputSpace,
    new_glyphs: Option<Duration>,
    /// The texts of the frame being drawn that lack glyphs.
    unfinished: Vec<usize>,
    /// Gives every layer a texture of its own, for a test to compare with.
    #[cfg(test)]
    apart: bool,
}

impl Renderer {
    /// `format` is the surface (or target) texture format the frames end in.
    /// Every pipeline is created here, so shader validation errors surface at startup.
    pub fn new(
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Renderer {
        Renderer {
            gpu: Gpu::new(device, format),
            atlas: Atlas::new(),
            images: Images::new(),
            masks: Masks::new(),
            pool: Pool::new(),
            staging: StagingPool::new(),
            scratch: Scratch::new(),
            inst_buf: StreamBuf::new(device, "weft instances", wgpu::BufferUsages::VERTEX, false),
            clip_tex: DataTex::new(device, "weft clips"),
            stop_tex: DataTex::new(device, "weft stops"),
            pass_buf: StreamBuf::new(device, "weft passes", wgpu::BufferUsages::UNIFORM, true),
            pass_bytes: Vec::new(),
            bg0: None,
            retained: None,
            behind: false,
            sweeping: false,
            prev: None,
            submitted: None,
            kept: Kept::default(),
            stats: FrameStats::default(),
            layers: Vec::new(),
            frame: 0,
            effects_seen: 0,
            space: OutputSpace::Srgb,
            new_glyphs: None,
            unfinished: Vec::new(),
            #[cfg(test)]
            apart: false,
        }
    }

    /// Starts compiling the non-essential GPU render pipelines on a background thread so the UI
    /// thread is not stalled at startup.
    pub fn prewarm(&self, device: &wgpu::Device) {
        self.gpu.prewarm(device);
    }

    /// Compiles the shaders of the app's drawings on a thread from now on: a drawing whose shader
    /// is not ready is left out of the frame, which would wait for it otherwise, and `wake` is
    /// called from that thread when the next frame can show it. For a window; a picture that is
    /// kept needs every drawing in its first frame. Without threads nothing changes.
    pub fn compile_apart(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.gpu.renderer.0.set_wake(wake);
    }

    /// Whether every render pipeline has finished compiling.
    pub fn is_prewarmed(&self) -> bool {
        self.gpu.is_prewarmed()
    }

    /// Whether the background prewarm worker has exited (whether it completed, was cancelled, or
    /// failed). Use alongside [`Self::prewarm_failed`] so callers never spin forever if prewarm
    /// panics or cannot spawn a worker thread.
    pub fn prewarm_done(&self) -> bool {
        self.gpu.prewarm_done()
    }

    /// Whether the background prewarm worker panicked or failed to spawn.
    pub fn prewarm_failed(&self) -> bool {
        self.gpu.prewarm_failed()
    }

    /// The colour space frames are drawn in from now on (`OutputSpace`). A change redraws the
    /// whole frame next time; a target in `DisplayP3` has to be a surface configured for it.
    pub fn set_output_space(&mut self, space: OutputSpace) {
        if self.space != space {
            self.space = space;
            self.prev = None;
        }
    }

    /// How long each frame from now on may rasterize glyphs that were never drawn. The rest of
    /// them it leaves out, for the frames after to add (`FrameStats::unfinished`), at least one
    /// in each. `None`, as at first, is for frames that are whole however long they take, as the
    /// first one of each window size always is.
    pub fn limit_new_glyphs(&mut self, limit: Option<Duration>) {
        self.new_glyphs = limit;
    }

    /// The colour space frames are drawn in.
    pub fn output_space(&self) -> OutputSpace {
        self.space
    }

    /// Draws `list` into `target` (`width`×`height` physical px, the `format`
    /// given to `new`). Compares with the previous list and redraws only the
    /// changed area into a retained texture, then copies it to `target`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut FontSystem,
        list: &DisplayList,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> FrameStats {
        let target = Target::Here(target.clone());
        self.render_with_timing(device, queue, fonts, list, target, width, height, None)
            .0
    }

    /// Like [`Self::render`], into a target that may be asked for late, with an optional timer
    /// that samples from the first render pass through the final blit. A busy timer returns no
    /// sample, and is not waited for. With a timer a [`Target::Late`] is asked for before
    /// anything is drawn, so that the wait for it is not in the sample; without one to be had
    /// nothing is drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn render_with_timing(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut FontSystem,
        list: &DisplayList,
        target: Target<'_>,
        width: u32,
        height: u32,
        timer: Option<&mut FrameTimer>,
    ) -> (FrameStats, Option<GpuTiming>) {
        let target = match target {
            Target::Late(ask) if timer.is_some() => ask().map(Target::Here),
            target => Some(target),
        };
        let mut t0 = Instant::now();
        let Some(target) = target.filter(|_| width > 0 && height > 0) else {
            self.stats = FrameStats {
                cmds: list.cmds.len() as u32,
                ..FrameStats::default()
            };
            return (self.stats, None);
        };
        drawn::warm_effects(&mut self.effects_seen, &self.gpu.renderer, device);
        if self.gpu.renderer.0.take_ready() {
            // The list may be the last one's, and what was left out of it can be drawn now.
            self.invalidate();
        }
        let (timer, timing) = match timer.and_then(|timer| timer.begin().map(|t| (&*timer, t))) {
            Some((timer, timing)) => (Some(timer), Some(timing)),
            None => (None, None),
        };
        let mut start = timer.map(|timer| &timer.queries);
        self.frame += 1;
        let recreated = self.ensure_retained(device, width, height);
        let viewport = IRect {
            x0: 0,
            y0: 0,
            x1: width as i32,
            y1: height as i32,
        };
        let mut dmg = self.plan_damage(list, recreated, viewport);
        // In a scroll of the window all of it is drawn or copied either way, so it is drawn where
        // it is shown. The first such frame is drawn as any other: a change on its own is mostly
        // followed by small ones, which the retained frame serves.
        let sweeps = dmg.as_ref().is_some_and(|(rects, _)| {
            let area = |r: &IRect| u64::from(r.w()) * u64::from(r.h());
            rects.iter().map(area).sum::<u64>() * 4 >= area(&viewport) * 3
        });
        let straight = match &target {
            Target::Here(view)
                if sweeps && self.sweeping && self.gpu.blit_format == self.gpu.format =>
            {
                Some(view.clone())
            }
            _ => None,
        };
        if straight.is_some() || self.behind {
            dmg = Some((vec![viewport], true));
        }
        self.sweeping = sweeps;
        self.atlas.begin(self.new_glyphs.filter(|_| !recreated));

        let mut draw_calls = 0;
        let mut damage = None;
        let mut damage_rects = 0;
        let mut blitted = false;
        if let Some((rects, full)) = &dmg {
            let (root, ..) = self.retained.expect("retained frame");
            self.set_layers(list);
            let s = safe_inv_scale(list.scale);
            let mut bound: Option<IRect> = None;
            let last = rects.len().saturating_sub(1);
            // Each rectangle has layers of its own: they are kept where there is one.
            let keep = last == 0;
            if !keep || self.prev.is_none() {
                self.kept.clear(&mut self.pool, self.frame);
            }
            // Each rectangle has a pass of its own, submitted before the next is planned: what a
            // plan uploads (the instances, the clips) is in the queue ahead of its own commands
            // only, and the next plan overwrites it. The final rectangle shares its command
            // encoder with the blit to a target that is here, so single-damage frames issue one
            // GPU submission; one still to be asked for is not waited for with work to submit.
            for (idx, &d) in rects.iter().enumerate() {
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("weft frame"),
                });
                draw_calls += self.draw_frame(
                    device,
                    queue,
                    fonts,
                    list,
                    root,
                    width,
                    height,
                    d,
                    *full,
                    keep,
                    &mut encoder,
                    &mut start,
                    straight.as_ref().map(|view| (view, timer)),
                );
                blitted = self.behind;
                if idx == last
                    && !self.behind
                    && let Target::Here(view) = &target
                {
                    self.blit(device, &mut encoder, view, timer, start.is_some());
                    draw_calls += 1;
                    blitted = true;
                }
                self.submitted = Some(queue.submit(Some(encoder.finish())));
                bound = Some(bound.map_or(d, |b| IRect {
                    x0: b.x0.min(d.x0),
                    y0: b.y0.min(d.y0),
                    x1: b.x1.max(d.x1),
                    y1: b.y1.max(d.y1),
                }));
            }
            damage_rects = rects.len() as u32;
            damage = bound.map(|d| {
                Rect::new(
                    d.x0 as f32 * s,
                    d.y0 as f32 * s,
                    (d.x1 - d.x0) as f32 * s,
                    (d.y1 - d.y0) as f32 * s,
                )
            });
        }
        let glyphs = if dmg.is_some() {
            self.scratch.glyphs
        } else {
            0
        };
        let view = match target {
            _ if blitted => None,
            Target::Here(view) => Some(view),
            Target::Late(ask) => {
                let asked = Instant::now();
                let view = ask();
                t0 += asked.elapsed();
                view
            }
        };
        if let Some(view) = &view {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("weft blit"),
            });
            self.blit(device, &mut encoder, view, timer, start.is_some());
            draw_calls += 1;
            self.submitted = Some(queue.submit(Some(encoder.finish())));
        }
        let unfinished = !self.unfinished.is_empty();
        if dmg.is_some() {
            let mut drawn = list.clone();
            // A text that lacks glyphs is not the one in the list, so the next frame draws it.
            for i in self.unfinished.drain(..) {
                if let Cmd::Text { colors, .. } = &mut drawn.cmds[i] {
                    *colors = Arc::from([]);
                }
            }
            self.prev = Some(drawn);
        }
        self.images.evict(self.frame);
        self.masks.evict(self.frame);
        self.atlas.trim(self.frame);
        self.pool.trim(self.frame);
        self.stats = FrameStats {
            cmds: list.cmds.len() as u32,
            draw_calls,
            layers: self.layers.len() as u32,
            backdrops: self.layers.iter().filter(|l| l.2).count() as u32,
            glyphs,
            atlas_pages: self.atlas.pages.len() as u32,
            damage,
            damage_rects,
            cpu_ms: t0.elapsed().as_secs_f32() * 1000.0,
            unfinished,
        };
        (self.stats, timing)
    }

    /// Draws `list` offscreen at `list.size × list.scale` and reads it back.
    /// Works without a window (headless harness). Leaves the retained frame alone.
    pub fn render_to_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut FontSystem,
        list: &DisplayList,
    ) -> RgbaImage {
        let t0 = Instant::now();
        let (w, h) = image_target_dims(list.size, list.scale, self.gpu.max_dim);
        self.frame += 1;
        self.atlas.begin(None);
        self.set_layers(list);
        let root = self.pool.alloc(device, &self.gpu, w, h, self.frame);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("weft image"),
        });
        let full = IRect {
            x0: 0,
            y0: 0,
            x1: w as i32,
            y1: h as i32,
        };
        let behind = self.behind;
        let draw_calls = self.draw_frame(
            device,
            queue,
            fonts,
            list,
            root,
            w,
            h,
            full,
            true,
            false,
            &mut encoder,
            &mut None,
            None,
        );
        self.behind = behind;

        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback_size = u64::from(row) * u64::from(h);
        let buffer = self.staging.readback(device, readback_size);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.pool.get(root).texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        self.images.evict(self.frame);
        self.masks.evict(self.frame);
        self.atlas.trim(self.frame);
        self.pool.trim(self.frame);

        let buffer = self.staging.readback(device, readback_size);
        let slice = buffer.slice(..readback_size);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU poll while reading back a frame");
        // The GPU copy from the offscreen render target is complete; drop its transient texture
        // before allocating the CPU output buffer so they do not overlap at peak.
        self.pool.drop_slot(root);
        let buffer = self.staging.readback(device, readback_size);
        let slice = buffer.slice(..readback_size);
        let mut data = Vec::with_capacity(w as usize * h as usize * 4);
        {
            let mapped = slice.get_mapped_range().expect("mapped readback buffer");
            let row_bytes = w as usize * 4;
            for y in 0..h as usize {
                let start = y * row as usize;
                let src_row = &mapped[start..start + row_bytes];
                if src_row.chunks_exact(4).all(|px| px[3] == 255) {
                    data.extend_from_slice(src_row);
                    continue;
                }
                for px in src_row.chunks_exact(4) {
                    let a = px[3] as u32;
                    // The frame is premultiplied; the image is straight alpha.
                    let un = |c: u8| {
                        if a == 0 || a == 255 {
                            c
                        } else {
                            ((c as u32 * 255 + a / 2) / a).min(255) as u8
                        }
                    };
                    if a == 0 {
                        data.extend_from_slice(&[0, 0, 0, 0]);
                    } else {
                        data.extend_from_slice(&[un(px[0]), un(px[1]), un(px[2]), px[3]]);
                    }
                }
            }
        }
        buffer.unmap();
        if self.gpu.format == wgpu::TextureFormat::Bgra8Unorm {
            data.chunks_exact_mut(4).for_each(|px| px.swap(0, 2));
        }
        self.stats = FrameStats {
            cmds: list.cmds.len() as u32,
            draw_calls,
            layers: self.layers.len() as u32,
            backdrops: self.layers.iter().filter(|l| l.2).count() as u32,
            glyphs: self.scratch.glyphs,
            atlas_pages: self.atlas.pages.len() as u32,
            damage: Some(Rect::new(0.0, 0.0, list.size.w, list.size.h)),
            damage_rects: 1,
            cpu_ms: t0.elapsed().as_secs_f32() * 1000.0,
            unfinished: false,
        };
        RgbaImage {
            width: w,
            height: h,
            data,
            space: self.space,
        }
    }

    /// Forgets the retained frame so the next `render` redraws everything
    /// (after a resize, a lost surface, or a theme change).
    pub fn invalidate(&mut self) {
        self.prev = None;
    }

    /// Gives back what the renderer keeps only to be quick when frames come: the textures the
    /// layers drew into, and the room and bind groups of the last frame's plan. The retained
    /// frame stays, so the next frame redraws only what changed; what is needed again is made
    /// again then. A window that has drawn nothing for a while calls this.
    pub fn trim_idle(&mut self) {
        self.kept.clear(&mut self.pool, self.frame);
        self.pool.trim_idle();
        self.atlas.placed.clear();
        self.staging.trim_cpu();
        self.scratch.release();
    }

    /// Gives back everything the renderer holds on the GPU that it can make again: the glyph
    /// pages, the uploaded pictures, every layer texture and the retained frame (so the next
    /// frame is drawn whole). A window that is hidden or minimised calls this, since nothing
    /// is shown for it; the first frame after it costs what a first frame costs.
    pub fn release(&mut self) {
        self.atlas = Atlas::new();
        self.images = Images::new();
        self.masks = Masks::new();
        self.pool = Pool::new();
        self.kept = Kept::default();
        self.staging.trim_cpu();
        self.scratch.release();
        self.bg0 = None;
        self.retained = None;
        self.prev = None;
        self.layers.clear();
    }

    /// The work of the last frame, to wait for with `wgpu::Device::poll`.
    pub fn submitted(&self) -> Option<&wgpu::SubmissionIndex> {
        self.submitted.as_ref()
    }

    /// What the renderer holds on the GPU now.
    pub fn usage(&self) -> GpuUse {
        let (pool_textures, pool_bytes) = self.pool.usage();
        let (atlas_pages, atlas_bytes) = self.atlas.usage();
        let (image_textures, image_bytes) = self.images.usage();
        GpuUse {
            pool_textures: pool_textures as u32,
            pool_bytes,
            atlas_pages: atlas_pages as u32,
            atlas_bytes,
            image_textures: image_textures as u32,
            image_bytes,
            buffer_bytes: self.inst_buf.bytes()
                + self.pass_buf.bytes()
                + self.clip_tex.bytes()
                + self.stop_tex.bytes()
                + self.staging.gpu_bytes(),
        }
    }

    /// Statistics from the most recently rendered frame.
    pub fn last_stats(&self) -> FrameStats {
        self.stats
    }

    /// Layers of the last frame, for inspectors: (id, bounds in window space, has backdrop).
    pub fn last_layers(&self) -> Vec<(u64, Rect, bool)> {
        self.layers.clone()
    }

    fn set_layers(&mut self, list: &DisplayList) {
        self.layers = damage::layers(list);
    }

    /// (Re)creates the retained texture for a new size; true when it was recreated (full redraw needed).
    fn ensure_retained(&mut self, device: &wgpu::Device, w: u32, h: u32) -> bool {
        if let Some((id, rw, rh)) = self.retained {
            if (rw, rh) == (w, h) {
                return false;
            }
            self.pool.free(id, self.frame);
        }
        let id = self.pool.alloc(device, &self.gpu, w, h, self.frame);
        self.retained = Some((id, w, h));
        self.prev = None;
        true
    }

    /// What to redraw: `None` = nothing changed; else the pixel regions (apart from each other)
    /// and whether it is the whole frame.
    fn plan_damage(
        &self,
        list: &DisplayList,
        recreated: bool,
        viewport: IRect,
    ) -> Option<(Vec<IRect>, bool)> {
        let prev = match &self.prev {
            Some(p)
                if !recreated
                    && p.size == list.size
                    && p.scale == list.scale
                    && p.clear == list.clear =>
            {
                p
            }
            _ => return Some((vec![viewport], true)),
        };
        if damage::lists_equal(prev, list) {
            return None;
        }
        // Rectangles that are made whole pixels may meet: they are merged again.
        let mut px: Vec<IRect> = Vec::new();
        for d in damage::damage_rects(prev, list) {
            let r = IRect::round_out(&d.scale(list.scale))
                .outset(1)
                .intersect(&viewport);
            if r.is_empty() {
                continue;
            }
            let mut r = r;
            while let Some(k) = px.iter().position(|o| !o.intersect(&r).is_empty()) {
                let o = px.swap_remove(k);
                r = IRect {
                    x0: r.x0.min(o.x0),
                    y0: r.y0.min(o.y0),
                    x1: r.x1.max(o.x1),
                    y1: r.y1.max(o.y1),
                };
            }
            px.push(r);
        }
        if px.is_empty() {
            return None;
        }
        let whole = px.len() == 1 && px[0] == viewport;
        px.sort_by_key(|r| (r.y0, r.x0));
        Some((px, whole))
    }

    /// Plans `list` onto pool texture `root` and records the passes into `encoder`. Returns the draw
    /// call count. With a view `straight`, what would go to `root` goes there, and `root` is left
    /// `behind`, unless something in the frame reads what is drawn so far.
    #[allow(clippy::too_many_arguments)]
    fn draw_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut FontSystem,
        list: &DisplayList,
        root: usize,
        w: u32,
        h: u32,
        damage: IRect,
        full: bool,
        keep: bool,
        encoder: &mut wgpu::CommandEncoder,
        start: &mut Option<&wgpu::QuerySet>,
        straight: Option<(&wgpu::TextureView, Option<&FrameTimer>)>,
    ) -> u32 {
        self.scratch.reset();
        {
            let mut planner = Planner::new(
                device,
                queue,
                &self.gpu,
                fonts,
                &mut self.atlas,
                &mut self.images,
                &mut self.masks,
                &mut self.pool,
                &mut self.staging,
                &mut self.scratch,
                self.frame,
                list,
                self.space == OutputSpace::DisplayP3,
            );
            #[cfg(test)]
            if self.apart {
                planner.share = false;
            }
            if keep {
                planner.keep(self.prev.as_ref(), std::mem::take(&mut self.kept));
            }
            let kept = planner.run(root, w, h, damage, full);
            if keep {
                self.kept = kept;
            }
            self.unfinished.append(&mut planner.unfinished);
        }
        let read = self.scratch.steps.iter().any(|step| match step {
            Step::Copy { src, .. } | Step::Effect { src, .. } => *src == root,
            Step::Pass { draws, .. } => draws.iter().any(|d| d.bind == Bind::Tex(root)),
        });
        self.sweeping &= !read;
        let straight = straight.filter(|_| !read).map(|(view, timer)| Straight {
            root,
            view,
            size: (w, h),
            timer,
        });
        self.behind = straight.is_some();
        self.encode(device, queue, encoder, start, straight)
    }

    /// Uploads the staged data and records every planned step, those onto the frame into the
    /// target of `straight`.
    fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        start: &mut Option<&wgpu::QuerySet>,
        straight: Option<Straight<'_>>,
    ) -> u32 {
        let straight = straight.as_ref();
        self.staging.flush(device, queue, encoder);
        let stride = self.gpu.uniform_stride as usize;
        self.pass_bytes.clear();
        for step in &self.scratch.steps {
            if let Step::Pass { target, .. } = step {
                let (_, (w, h)) = place(&self.pool, straight, *target);
                // The size, and whether the picture shaders convert to Display P3.
                let wide = f32::from(self.space == OutputSpace::DisplayP3);
                let start = self.pass_bytes.len();
                self.pass_bytes.resize(start + stride, 0);
                let u = [w as f32, h as f32, wide, 0.0];
                self.pass_bytes[start..start + size_of_val(&u)]
                    .copy_from_slice(bytemuck::cast_slice(&u));
            }
        }
        let instances = || {
            let draws = self.scratch.steps.iter().filter_map(|step| match step {
                Step::Pass { draws, .. } => Some(draws),
                _ => None,
            });
            draws.flatten().map(|d| &d.data[..])
        };
        let bytes = instances().map(|d| d.len() as u64).sum();
        self.inst_buf.upload(device, queue, bytes, instances());
        let mut rebuilt = self.bg0.is_none();
        rebuilt |= self
            .clip_tex
            .upload(device, queue, bytemuck::cast_slice(&self.scratch.clips));
        rebuilt |= self
            .stop_tex
            .upload(device, queue, bytemuck::cast_slice(&self.scratch.stops));
        let bytes = self.pass_bytes.len() as u64;
        let passes = std::iter::once(&self.pass_bytes[..]);
        rebuilt |= self.pass_buf.upload(device, queue, bytes, passes);
        if rebuilt {
            self.bg0 = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("weft pass"),
                layout: &self.gpu.bgl0,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: self.pass_buf.buf(),
                            offset: 0,
                            size: NonZeroU64::new(PASS_BYTES),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.clip_tex.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&self.stop_tex.view),
                    },
                ],
            }));
        }
        let bg0 = self.bg0.as_ref().expect("pass bind group");

        let mut calls = 0;
        let mut slot = 0u32;
        let mut start_at = 0u64;
        let pass = |step: &Step| matches!(step, Step::Pass { .. });
        let last = self.scratch.steps.iter().rposition(pass);
        for (i, step) in self.scratch.steps.iter().enumerate() {
            match step {
                Step::Copy {
                    src,
                    dst,
                    x,
                    y,
                    w,
                    h,
                } => encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.pool.get(*src).texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x: *x, y: *y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.pool.get(*dst).texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::Extent3d {
                        width: *w,
                        height: *h,
                        depth_or_array_layers: 1,
                    },
                ),
                Step::Effect {
                    effect,
                    picture,
                    src,
                    dst,
                } => {
                    effect.encode(
                        &self.gpu.renderer,
                        device,
                        queue,
                        encoder,
                        *picture,
                        &self.pool.get(*src).view,
                        &self.pool.get(*dst).view,
                    );
                    calls += 1;
                }
                Step::Pass {
                    target,
                    clear,
                    draws,
                } => {
                    let load = match clear {
                        Some(c) => wgpu::LoadOp::Clear(wgpu::Color {
                            r: c[0],
                            g: c[1],
                            b: c[2],
                            a: c[3],
                        }),
                        None => wgpu::LoadOp::Load,
                    };
                    let (view, (w, h)) = place(&self.pool, straight, *target);
                    // The blit ends the sample of a frame that has one.
                    let ends = straight.and_then(|s| s.timer).filter(|_| last == Some(i));
                    let begins = start.take();
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("weft pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: begins.or(ends.map(|timer| &timer.queries)).map(
                            |query_set| wgpu::RenderPassTimestampWrites {
                                query_set,
                                beginning_of_pass_write_index: begins.map(|_| 0),
                                end_of_pass_write_index: ends.map(|_| 1),
                            },
                        ),
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_bind_group(0, bg0, &[slot * stride as u32]);
                    slot += 1;
                    let whole = IRect {
                        x0: 0,
                        y0: 0,
                        x1: w as i32,
                        y1: h as i32,
                    };
                    // As a pass starts.
                    let mut cur_sc = whole;
                    let (mut cur_pipe, mut cur_bind) = (None, None);
                    for d in draws {
                        let from = start_at;
                        start_at += d.data.len() as u64;
                        if cur_pipe != Some(d.pipe) {
                            pass.set_pipeline(self.gpu.pipe(device, d.pipe));
                            cur_pipe = Some(d.pipe);
                            cur_bind = None;
                        }
                        let sc = d.scissor.unwrap_or(whole);
                        if cur_sc != sc {
                            pass.set_scissor_rect(sc.x0 as u32, sc.y0 as u32, sc.w(), sc.h());
                            cur_sc = sc;
                        }
                        if d.bind != Bind::None && cur_bind != Some(d.bind) {
                            let bg = match d.bind {
                                Bind::Page(i) => Some(&self.atlas.pages[i].bind),
                                Bind::Image(id) => self.images.bind(id),
                                Bind::Tex(t) => Some(&self.pool.get(t).bind),
                                Bind::Adv(i) => Some(&self.scratch.adv[i]),
                                Bind::Mask(k) => self.masks.bind(k),
                                Bind::None => None,
                            };
                            let Some(bg) = bg else { continue };
                            pass.set_bind_group(1, bg, &[]);
                            cur_bind = Some(d.bind);
                        }
                        pass.set_vertex_buffer(0, self.inst_buf.buf().slice(from..start_at));
                        pass.draw(0..4, 0..d.count);
                        calls += 1;
                    }
                    if let Some(timer) = ends {
                        timer.sampled_after(&pass);
                    }
                }
            }
        }
        calls
    }

    /// Copies the retained frame to the target view, converting for sRGB targets.
    fn blit(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        timer: Option<&FrameTimer>,
        first_pass: bool,
    ) {
        let (root, ..) = self.retained.expect("retained frame");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("weft blit"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: timer.map(|timer| wgpu::RenderPassTimestampWrites {
                query_set: &timer.queries,
                beginning_of_pass_write_index: first_pass.then_some(0),
                end_of_pass_write_index: Some(1),
            }),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(self.gpu.blit_pipe(device));
        pass.set_bind_group(0, &self.pool.get(root).bind, &[]);
        pass.draw(0..3, 0..1);
        if let Some(timer) = timer {
            timer.sampled_after(&pass);
        }
    }
}

/// A frame that is drawn into its target itself.
struct Straight<'a> {
    /// The pool texture the plan has in the place of the target.
    root: usize,
    view: &'a wgpu::TextureView,
    size: (u32, u32),
    /// What the last pass ends the sample of.
    timer: Option<&'a FrameTimer>,
}

/// What a pass onto pool texture `target` draws into, and its size in px.
fn place<'a>(
    pool: &'a Pool,
    straight: Option<&'a Straight<'_>>,
    target: usize,
) -> (&'a wgpu::TextureView, (u32, u32)) {
    match straight {
        Some(s) if s.root == target => (s.view, s.size),
        _ => {
            let t = pool.get(target);
            (&t.view, (t.w, t.h))
        }
    }
}

/// Where a frame is copied to once it is drawn.
pub enum Target<'a> {
    /// Known before anything is drawn.
    Here(wgpu::TextureView),
    /// Asked for once the drawing is submitted, unless the frame is timed. The next picture of a
    /// window may only be free some milliseconds into the refresh, which left the GPU too little
    /// of it when the drawing waited too. `None` when there is none: the frame is kept, and the next one draws only
    /// what changed since.
    Late(&'a mut dyn FnMut() -> Option<wgpu::TextureView>),
}

/// Returns `1.0 / scale` for positive finite scales whose reciprocal is finite, else `1.0`.
fn safe_inv_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        let inv = 1.0 / scale;
        if inv.is_finite() {
            return inv;
        }
    }
    1.0
}

/// Computes safe offscreen target dimensions `(w, h)` from logical `size` and `scale`,
/// guarding non-finite/non-positive inputs and clamping to `1..=max_dim` (and within `i32::MAX`
/// and RGBA readback row-stride limits).
fn image_target_dims(size: Size, scale: f32, max_dim: u32) -> (u32, u32) {
    const MAX_READBACK_DIM: u32 = (u32::MAX - (wgpu::COPY_BYTES_PER_ROW_ALIGNMENT - 1)) / 4;
    let cap = max_dim.min(i32::MAX as u32).clamp(1, MAX_READBACK_DIM);
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let axis = |v: f32| -> u32 {
        if !v.is_finite() || v <= 0.0 {
            return 1;
        }
        let scaled = (f64::from(v) * f64::from(scale)).round();
        if !scaled.is_finite() || scaled <= 1.0 {
            return 1;
        }
        (scaled.min(f64::from(cap)) as u32).clamp(1, cap)
    };
    (axis(size.w), axis(size.h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_target_dims_clamps_non_finite_non_positive_and_oversized() {
        assert_eq!(
            image_target_dims(Size::new(100.0, 200.0), 2.0, 8192),
            (200, 400)
        );
        assert_eq!(
            image_target_dims(Size::new(10.4, 10.6), 1.0, 8192),
            (10, 11)
        );
        assert_eq!(image_target_dims(Size::new(0.0, -50.0), 2.0, 8192), (1, 1));
        assert_eq!(
            image_target_dims(Size::new(f32::NAN, 50.0), 2.0, 8192),
            (1, 100)
        );
        assert_eq!(
            image_target_dims(Size::new(f32::INFINITY, f32::NEG_INFINITY), 2.0, 8192),
            (1, 1)
        );
        for bad_scale in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -2.0] {
            assert_eq!(
                image_target_dims(Size::new(100.0, 200.0), bad_scale, 8192),
                (100, 200),
                "bad_scale={bad_scale}"
            );
        }
        assert_eq!(
            image_target_dims(Size::new(100_000.0, 50_000.0), 2.0, 8192),
            (8192, 8192)
        );
        assert_eq!(
            image_target_dims(Size::new(f32::MAX, f32::MAX), f32::MAX, 16_384),
            (16_384, 16_384)
        );
        // Even with max_dim == u32::MAX, w * 4 and COPY_BYTES_PER_ROW_ALIGNMENT never overflow
        // u32 and w/h never wrap i32.
        let (w, h) = image_target_dims(Size::new(1e20, 1e20), 1.0, u32::MAX);
        assert!(w >= 1 && w <= i32::MAX as u32);
        assert!(h >= 1 && h <= i32::MAX as u32);
        assert!(
            w.checked_mul(4)
                .and_then(|b| b.checked_next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT))
                .is_some()
        );
        assert_eq!(image_target_dims(Size::new(100.0, 100.0), 1.0, 0), (1, 1));
    }

    /// A path under a small change that moves each frame (a crosshair over a chart) keeps the
    /// one mask it was made with: the damage rect is not part of what the mask is.
    #[test]
    fn path_mask_survives_moving_damage() {
        use std::pin::pin;
        use std::task::{Context, Poll, Waker};
        fn ready<F: Future>(fut: F) -> Option<F::Output> {
            let mut fut = pin!(fut);
            match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(out) => Some(out),
                Poll::Pending => None,
            }
        }
        let instance = wgpu::Instance::default();
        let Some(Ok(adapter)) = ready(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        })) else {
            return;
        };
        let Some(Ok((device, queue))) =
            ready(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        else {
            return;
        };
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let (w, h) = (400u32, 300u32);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let mut fonts = FontSystem::new();
        let mut r = Renderer::new(&device, &queue, format);
        let mut area = Path::new();
        area.move_to(Point::new(20.0, 280.0))
            .line_to(Point::new(120.0, 60.0))
            .line_to(Point::new(260.0, 140.0))
            .line_to(Point::new(380.0, 40.0))
            .line_to(Point::new(380.0, 280.0))
            .close();
        let area = Arc::new(area);
        let list = |x: f32| DisplayList {
            cmds: vec![
                Cmd::Path {
                    path: area.clone(),
                    transform: Transform::IDENTITY,
                    fill: Some(PathFill {
                        paint: Paint::Solid(Color::rgba8(40, 160, 120, 255)),
                        rule: FillRule::NonZero,
                    }),
                    stroke: None,
                },
                Cmd::Rect {
                    rect: Rect::new(x, 20.0, 2.0, 260.0),
                    radii: Radii::default(),
                    paint: Paint::Solid(Color::BLACK),
                },
            ],
            clear: Color::WHITE,
            size: Size::new(w as f32, h as f32),
            scale: 1.0,
        };
        for step in 0..8 {
            let stats = r.render(
                &device,
                &queue,
                &mut fonts,
                &list(40.0 + 40.0 * step as f32),
                &view,
                w,
                h,
            );
            if step > 0 {
                let d = stats.damage.expect("the crosshair moved");
                assert!(d.size().w < w as f32, "a partial frame: {d:?}");
            }
        }
        assert_eq!(r.masks.len(), 1);
    }

    /// Small layers that share a texture are drawn as they are with one each, whatever is in
    /// them, in fewer passes.
    #[test]
    fn small_layers_look_the_same_in_a_sheet() {
        use std::pin::pin;
        use std::task::{Context, Poll, Waker};
        fn ready<F: Future>(fut: F) -> Option<F::Output> {
            let mut fut = pin!(fut);
            match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(out) => Some(out),
                Poll::Pending => None,
            }
        }
        let instance = wgpu::Instance::default();
        let Some(Ok(adapter)) =
            ready(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        else {
            return;
        };
        let Some(Ok((device, queue))) =
            ready(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        else {
            return;
        };
        let mut heart = Path::new();
        heart
            .move_to(Point::new(2.0, 2.0))
            .line_to(Point::new(38.0, 9.0))
            .line_to(Point::new(17.0, 38.0))
            .close();
        let heart = Arc::new(heart);
        let layer = |id: u64, bounds: Rect, turn: f32| {
            let c = bounds.center();
            Layer {
                id,
                bounds,
                radii: Radii::all(6.0),
                opacity: 1.0,
                transform: Projective::translate(-c.x, -c.y)
                    .then(&Projective::from(Transform::rotate(turn)))
                    .then(&Projective::translate(c.x, c.y)),
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }
        };
        let mut cmds = vec![Cmd::Rect {
            rect: Rect::new(0.0, 0.0, 400.0, 300.0),
            radii: Radii::ZERO,
            paint: Paint::Solid(Color::rgba8(230, 236, 250, 255)),
        }];
        for i in 0..48u64 {
            let (x, y) = ((i % 8) as f32 * 49.3 + 6.4, (i / 8) as f32 * 48.7 + 5.2);
            let bounds = Rect::new(x, y, 40.0, 40.0);
            let mut outer = layer(i, bounds, i as f32 * 0.13);
            match i % 8 {
                1 => outer.opacity = 0.5,
                2 => outer.filters = vec![Filter::Blur(2.0)],
                3 => outer.blend = BlendMode::Multiply,
                4 => outer.filters = vec![Filter::Sepia(0.8)],
                5 => outer.backdrop = vec![Filter::Blur(3.0)],
                _ => {}
            }
            cmds.push(Cmd::PushLayer(outer));
            cmds.push(Cmd::PushClip {
                rect: bounds,
                radii: Radii::all(9.0),
            });
            cmds.push(Cmd::Rect {
                rect: bounds,
                radii: Radii::ZERO,
                paint: Paint::Solid(Color::rgba8((i * 5) as u8, 120, 200, 190)),
            });
            cmds.push(Cmd::PushPathClip {
                path: heart.clone(),
                transform: Transform::translate(x, y),
                rule: FillRule::NonZero,
                invert: i % 3 == 0,
            });
            let mut inner = layer(100 + i, Rect::new(x + 8.0, y + 8.0, 24.0, 24.0), 0.6);
            inner.opacity = 0.7;
            if i % 5 == 0 {
                inner.blend = BlendMode::Screen;
            }
            if i % 7 == 0 {
                inner.backdrop = vec![Filter::Invert(1.0)];
            }
            cmds.push(Cmd::PushLayer(inner));
            cmds.push(Cmd::Border {
                rect: Rect::new(x + 8.0, y + 8.0, 24.0, 24.0),
                radii: Radii::all(5.0),
                widths: Edges::all(3.0),
                colors: Edges::all(Color::rgba8(200, 40, 60, 255)),
                kind: BorderKind::Solid,
            });
            cmds.extend([Cmd::PopLayer, Cmd::PopPathClip, Cmd::PopClip, Cmd::PopLayer]);
        }
        let list = DisplayList {
            cmds,
            clear: Color::WHITE,
            size: Size::new(400.0, 300.0),
            scale: 2.0,
        };
        let mut r = Renderer::new(&device, &queue, wgpu::TextureFormat::Bgra8Unorm);
        let passes = |r: &Renderer| {
            let pass = |s: &&plan::Step| matches!(s, plan::Step::Pass { .. });
            r.scratch.steps.iter().filter(pass).count()
        };
        let mut fonts = FontSystem::new();
        let shared = r.render_to_image(&device, &queue, &mut fonts, &list);
        let few = passes(&r);
        r.apart = true;
        let apart = r.render_to_image(&device, &queue, &mut fonts, &list);
        assert!(few < passes(&r), "{few} passes");
        let off = shared
            .data
            .iter()
            .zip(&apart.data)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(off <= Some(1), "a channel is {off:?} off");

        // A thousand of them are in a few sheets still.
        let mut cmds = Vec::new();
        for i in 0..1000u64 {
            let (x, y) = ((i % 40) as f32 * 9.0, (i / 40) as f32 * 9.0);
            let bounds = Rect::new(x, y, 72.0, 44.0);
            cmds.push(Cmd::PushLayer(layer(i, bounds, i as f32 * 0.1)));
            cmds.push(Cmd::Rect {
                rect: bounds,
                radii: Radii::ZERO,
                paint: Paint::Solid(Color::BLACK),
            });
            cmds.push(Cmd::PopLayer);
        }
        r.apart = false;
        r.render_to_image(&device, &queue, &mut fonts, &DisplayList { cmds, ..list });
        assert!(passes(&r) < 40, "{} passes", passes(&r));
    }

    #[test]
    fn path_mask_reuses_cache_across_scroll_translation() {
        use std::pin::pin;
        use std::task::{Context, Poll, Waker};
        fn ready<F: Future>(fut: F) -> Option<F::Output> {
            let mut fut = pin!(fut);
            match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(out) => Some(out),
                Poll::Pending => None,
            }
        }
        let instance = wgpu::Instance::default();
        let Some(Ok(adapter)) = ready(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        })) else {
            return;
        };
        let Some(Ok((device, queue))) =
            ready(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        else {
            return;
        };
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let mut r = Renderer::new(&device, &queue, format);
        let mut fonts = FontSystem::new();
        let (w, h) = (320u32, 240u32);
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scroll-mask-test"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let mut line = Path::new();
        line.move_to(Point::new(0.0, 20.0));
        for i in 1..40 {
            let x = i as f32 * 5.0;
            let y = 20.0 + (i as f32 * 0.4).sin() * 14.0;
            line.line_to(Point::new(x, y));
        }
        let line = Arc::new(line);
        let stroke = PathStroke {
            paint: Paint::Solid(Color::rgba8(0, 122, 255, 255)),
            stroke: Stroke::new(2.0),
        };
        for step in 0..10 {
            let dy = step as f32 * 13.0;
            let dl = DisplayList {
                cmds: vec![Cmd::Path {
                    path: line.clone(),
                    transform: Transform::translate(20.0, 10.0 + dy),
                    fill: None,
                    stroke: Some(stroke.clone()),
                }],
                clear: Color::WHITE,
                size: Size::new(w as f32, h as f32),
                scale: 1.0,
            };
            r.render(&device, &queue, &mut fonts, &dl, &view, w, h);
        }
        assert_eq!(
            r.masks.len(),
            1,
            "integer scroll translation must reuse the single cached path mask"
        );
    }

    #[test]
    fn safe_inv_scale_guards_non_finite_and_non_positive() {
        assert_eq!(safe_inv_scale(2.0), 0.5);
        assert_eq!(safe_inv_scale(1.0), 1.0);
        assert_eq!(safe_inv_scale(0.5), 2.0);
        for bad in [
            f32::NAN,
            0.0,
            -0.0,
            -1.0,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::from_bits(1),
        ] {
            assert_eq!(safe_inv_scale(bad), 1.0, "bad={bad:?}");
        }
    }
}
