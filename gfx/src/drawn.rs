//! Pictures the GPU draws: an app's own [`Shader`] over a box, or a [`GpuMesh`] seen through a
//! camera, with a depth buffer and 4x multisampling.
//!
//! A [`Drawing`] is a [`NativeTexture`]: it draws itself into a texture when the renderer first
//! needs the picture, and from there on it is an image like any other, clipped, rounded, faded and
//! composited by the same code. One that does not change is not drawn again.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use bytemuck::{Pod, Zeroable};
use weft_base::{Point, Rect};
use wgpu::naga;

use crate::{ImageData, NativeTexture, RendererId};

/// Of the pictures of drawings. An effect draws into a layer, which has the renderer's own.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const SAMPLES: u32 = 4;

/// How many numbers a shader can be given.
pub const SHADER_VALUES: usize = 64;

/// Something made once for each renderer that uses it, and let go after the renderer is gone.
struct Kept<T>(Mutex<Vec<(Weak<Apart>, T)>>);

impl<T: Clone> Kept<T> {
    fn new() -> Kept<T> {
        Kept(Mutex::new(Vec::new()))
    }

    /// What `renderer` has when it is `right`, else what `make` makes for it.
    fn get(
        &self,
        renderer: &RendererId,
        right: impl Fn(&T) -> bool,
        make: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let of = |r: &Weak<Apart>| std::ptr::eq(r.as_ptr(), Arc::as_ptr(&renderer.0));
        if let Some((_, t)) = kept.iter().find(|(r, t)| of(r) && right(t)) {
            return Some(t.clone());
        }
        let made = make()?;
        kept.retain(|(r, _)| r.strong_count() > 0 && !of(r));
        kept.push((Arc::downgrade(&renderer.0), made.clone()));
        Some(made)
    }
}

/// What the shaders of one renderer draw onto, and those it compiles on a thread
/// (`Renderer::compile_apart`).
pub(crate) struct Apart {
    /// The format of its layers.
    layers: wgpu::TextureFormat,
    /// Tells the window to draw again; unset for a renderer that waits for its shaders.
    wake: OnceLock<Box<dyn Fn() + Send + Sync>>,
    /// Those being compiled, by the place each is at.
    asked: Mutex<Vec<usize>>,
    /// One was finished that no frame has been drawn with.
    ready: AtomicBool,
}

impl std::fmt::Debug for Apart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Apart").finish_non_exhaustive()
    }
}

impl Apart {
    pub fn new(layers: wgpu::TextureFormat) -> Apart {
        Apart {
            layers,
            wake: OnceLock::new(),
            asked: Mutex::default(),
            ready: AtomicBool::new(false),
        }
    }

    #[cfg_attr(target_family = "wasm", allow(unused_variables))]
    pub fn set_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        #[cfg(not(target_family = "wasm"))]
        let _ = self.wake.set(Box::new(wake));
    }

    /// Whether a shader was finished since this was last asked.
    pub fn take_ready(&self) -> bool {
        self.ready.swap(false, Ordering::AcqRel)
    }

    fn asked(&self) -> std::sync::MutexGuard<'_, Vec<usize>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Why a [`Shader`] could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderError {
    /// The line of the source it is about, from 1; `None` when it is about the whole.
    pub line: Option<u32>,
    /// What is wrong.
    pub message: String,
}

impl std::fmt::Display for ShaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for ShaderError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Picture,
    Mesh,
    Effect,
}

#[derive(Clone)]
struct Built {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

struct ShaderInner {
    source: String,
    kind: Kind,
    built: Kept<Built>,
}

/// The effects made so far that are still held, each with its place in the order they were made.
static EFFECTS: Mutex<Vec<(u64, Weak<ShaderInner>)>> = Mutex::new(Vec::new());
/// How many effects have been made.
static EFFECTS_MADE: AtomicU64 = AtomicU64::new(0);

/// Compiles the effects made since `seen` for `renderer` on a thread of its own. An element may
/// draw its effect only as it goes (`El::effect_only_away`): compiled when it is first drawn, it
/// would hold up the first frame of that motion. An effect drawn before it is compiled waits for
/// the thread. Without threads each is compiled when it is first drawn.
#[cfg_attr(target_family = "wasm", allow(unused_variables))]
pub(crate) fn warm_effects(seen: &mut u64, renderer: &RendererId, device: &wgpu::Device) {
    let made = EFFECTS_MADE.load(Ordering::Acquire);
    if *seen == made {
        return;
    }
    #[cfg(not(target_family = "wasm"))]
    {
        let new: Vec<Shader> = EFFECTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(n, _)| (*seen + 1..=made).contains(n))
            .filter_map(|(_, e)| e.upgrade().map(Shader))
            .collect();
        let (renderer, device) = (renderer.clone(), device.clone());
        // No thread to be had: each is compiled when it is first drawn.
        let _ = std::thread::Builder::new()
            .name("weft-gpu-effects".into())
            .spawn(move || {
                for shader in new {
                    shader.built(&renderer, &device);
                }
            });
    }
    *seen = made;
}

/// A program for the GPU, written in WGSL. It is checked when it is made, so a mistake in it is
/// an error with a line and not a failure while drawing. Make it once and keep it: each one made
/// is compiled for the GPU when it is first drawn, an `effect` in the background from the next
/// frame on. In a window a drawing is not seen until its shader is compiled, and the window does
/// not wait for it. Copies share what is compiled.
///
/// The source can read `frame.size` (the box, logical px), `frame.time` (seconds, for an element
/// that plays), `frame.scale` and `value(i)`, the numbers the app gives. A colour is sRGB with
/// straight alpha, as everywhere else. It cannot declare entry points or resources of its own.
///
/// The GPU runs it for every pixel: a loop without a small bound can stall the whole system, so
/// do not make shaders of source you do not trust.
#[derive(Clone)]
pub struct Shader(Arc<ShaderInner>);

impl PartialEq for Shader {
    fn eq(&self, o: &Shader) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

impl std::fmt::Debug for Shader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Shader({:?}, {} bytes)",
            self.0.kind,
            self.0.source.len()
        )
    }
}

impl Shader {
    /// A shader that fills a box. `source` has `fn paint(at: vec2f) -> vec4f`, the colour at `at`
    /// logical px from the top left of the box.
    pub fn picture(source: &str) -> Result<Shader, ShaderError> {
        Shader::checked(
            source,
            Kind::Picture,
            concat!(
                include_str!("shaders/drawn_picture.wgsl"),
                "\n",
                include_str!("shaders/drawn_full.wgsl")
            ),
        )
    }

    /// A shader for the surface of a mesh. `source` has `fn shade(s: Surface) -> vec4f`, the
    /// colour of a point: `s.at` is where it is, `s.normal` the way it faces (length 1) and
    /// `s.color` the colour of the mesh there. It can also read `frame.eye` and `frame.light`
    /// (`xyz` the direction to the light, `w` the ambient light).
    ///
    /// A source with `fn place(at: vec3f, normal: vec3f) -> Placed` also moves the corners of the
    /// mesh, `Placed(at, normal)` being where one goes and the way it then faces: a mesh that
    /// turns or bends on `frame.time`.
    pub fn surface(source: &str) -> Result<Shader, ShaderError> {
        // A surface that does not say where a corner goes leaves it where the mesh has it.
        let stays = if source.contains("fn place(") {
            ""
        } else {
            "fn place(at: vec3f, normal: vec3f) -> Placed { return Placed(at, normal); }\n"
        };
        let entry = format!("{stays}{}", include_str!("shaders/drawn_mesh.wgsl"));
        Shader::checked(source, Kind::Mesh, &entry)
    }

    /// A shader that draws an element again from its own picture. `source` has
    /// `fn paint(at: vec2f) -> vec4f`, the colour at `at` logical px from the top left of the
    /// element, and reads the element as it was drawn with `content(at)`, clear outside of it.
    /// `progress()` is how far the element is from the screen, 0 on it to 1 away from it.
    pub fn effect(source: &str) -> Result<Shader, ShaderError> {
        let shader = Shader::checked(
            source,
            Kind::Effect,
            concat!(
                include_str!("shaders/drawn_effect.wgsl"),
                "\n",
                include_str!("shaders/drawn_full.wgsl")
            ),
        )?;
        let mut effects = EFFECTS.lock().unwrap_or_else(PoisonError::into_inner);
        effects.retain(|(_, e)| e.strong_count() > 0);
        let n = EFFECTS_MADE.load(Ordering::Acquire) + 1;
        effects.push((n, Arc::downgrade(&shader.0)));
        EFFECTS_MADE.store(n, Ordering::Release);
        Ok(shader)
    }

    /// The surface a mesh has unless it is given another: its own colour under one light.
    pub fn lit() -> Shader {
        static LIT: OnceLock<Shader> = OnceLock::new();
        LIT.get_or_init(|| {
            Shader::surface(include_str!("shaders/drawn_lit.wgsl")).expect("the crate's own shader")
        })
        .clone()
    }

    /// Whether it is for the surface of a mesh (`surface`) and not for a box (`picture`).
    pub fn is_surface(&self) -> bool {
        self.0.kind == Kind::Mesh
    }

    /// Whether it draws an element again from its own picture (`effect`).
    pub fn is_effect(&self) -> bool {
        self.0.kind == Kind::Effect
    }

    fn checked(source: &str, kind: Kind, entry: &str) -> Result<Shader, ShaderError> {
        let whole = format!("{source}\n{}\n{entry}", include_str!("shaders/drawn.wgsl"));
        let lines = source.lines().count().max(1) as u32;
        // An error in what the crate adds is about something the source lacks or names again.
        let own = |line: Option<u32>| line.filter(|&l| l <= lines);
        let module = naga::front::wgsl::parse_str(&whole).map_err(|e| ShaderError {
            line: own(e.location(&whole).map(|l| l.line_number)),
            message: e.message().to_string(),
        })?;
        if module.entry_points.len() != 2 {
            return Err(ShaderError {
                line: None,
                message: "a shader cannot have entry points of its own".into(),
            });
        }
        let resources = module
            .global_variables
            .iter()
            .filter(|(_, v)| v.binding.is_some())
            .count();
        let given = if kind == Kind::Effect { 3 } else { 1 };
        if resources != given || !module.overrides.is_empty() {
            return Err(ShaderError {
                line: None,
                message: "a shader cannot declare bindings or overrides of its own".into(),
            });
        }
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .map_err(|e| {
            let mut message = e.to_string();
            let mut source = std::error::Error::source(e.as_inner());
            while let Some(s) = source {
                message.push_str(": ");
                message.push_str(&s.to_string());
                source = s.source();
            }
            ShaderError {
                line: own(e.location(&whole).map(|l| l.line_number)),
                message,
            }
        })?;
        Ok(Shader(Arc::new(ShaderInner {
            source: whole,
            kind,
            built: Kept::new(),
        })))
    }

    /// What it is compiled to for `renderer`, compiled now if it is not yet. While another
    /// thread compiles it, this waits.
    fn built(&self, renderer: &RendererId, device: &wgpu::Device) -> Option<Built> {
        self.0
            .built
            .get(renderer, |_| true, || Some(self.build(renderer, device)))
    }

    /// What it is compiled to for `renderer`, or `None` while a thread compiles it, for a
    /// renderer that does not wait (`Renderer::compile_apart`).
    fn built_or_asked(&self, renderer: &RendererId, device: &wgpu::Device) -> Option<Built> {
        let apart = &renderer.0;
        if apart.wake.get().is_none() {
            return self.built(renderer, device);
        }
        let place = Arc::as_ptr(&self.0) as usize;
        let mut asked = apart.asked();
        if asked.contains(&place) {
            return None;
        }
        // A thread that compiles for a window does not hold the lock, so the lookup does not wait.
        if let Some(built) = self.0.built.get(renderer, |_| true, || None) {
            return Some(built);
        }
        asked.push(place);
        drop(asked);
        let (shader, id, on) = (self.clone(), renderer.clone(), device.clone());
        let thread = std::thread::Builder::new()
            .name("weft-gpu-drawing".into())
            .spawn(move || {
                // Before the lock is taken: another window looks for its own in the same place.
                let built = shader.build(&id, &on);
                shader.0.built.get(&id, |_| true, || Some(built));
                let apart = &id.0;
                apart.asked().retain(|p| *p != place);
                apart.ready.store(true, Ordering::Release);
                if let Some(wake) = apart.wake.get() {
                    wake();
                }
            });
        if thread.is_ok() {
            return None;
        }
        // No thread to be had: the frame waits.
        apart.asked().retain(|p| *p != place);
        self.built(renderer, device)
    }

    fn build(&self, renderer: &RendererId, device: &wgpu::Device) -> Built {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("weft app shader"),
            source: wgpu::ShaderSource::Wgsl(self.0.source.as_str().into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let entries = [
            entry(
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(size_of::<Uniform>() as u64),
                },
            ),
            entry(
                1,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(
                2,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
        ];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("weft app shader"),
            entries: &entries[..if self.is_effect() { 3 } else { 1 }],
        });
        let mesh = self.is_surface();
        let vertices = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4],
        })];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("weft app shader"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("weft app shader"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                }),
            ),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("weft_vertex"),
                compilation_options: Default::default(),
                buffers: if mesh { &vertices } else { &[] },
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: mesh.then_some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: mesh.then(|| wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: if mesh { SAMPLES } else { 1 },
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("weft_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: match self.0.kind {
                        Kind::Effect => renderer.0.layers,
                        Kind::Picture | Kind::Mesh => FORMAT,
                    },
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Built { pipeline, layout }
    }
}

/// A corner of a mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    /// Where it is.
    pub position: [f32; 3],
    /// The way the surface faces there. Corners that share a normal look round, corners with
    /// the normal of their own triangle look flat.
    pub normal: [f32; 3],
    /// sRGB with straight alpha, 0..=1.
    pub color: [f32; 4],
}

#[derive(Clone)]
struct Buffers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}

/// Triangles for the GPU: corners, and three places in them for each triangle, counter-clockwise
/// as seen from its front. The back of a triangle is not drawn. Make it once and share it: it is
/// copied to the GPU when it is first drawn.
pub struct GpuMesh {
    id: u64,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    built: Kept<Buffers>,
}

impl PartialEq for GpuMesh {
    fn eq(&self, o: &GpuMesh) -> bool {
        self.id == o.id
    }
}

impl std::fmt::Debug for GpuMesh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GpuMesh({} triangles)", self.triangle_count())
    }
}

impl GpuMesh {
    /// A mesh of `triangles` between `vertices`; a triangle naming a corner that is not there is
    /// dropped.
    pub fn new(vertices: Vec<Vertex>, triangles: impl IntoIterator<Item = [u32; 3]>) -> GpuMesh {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let n = vertices.len();
        let indices = triangles
            .into_iter()
            .filter(|t| t.iter().all(|&i| (i as usize) < n))
            .flatten()
            .collect();
        GpuMesh {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            vertices,
            indices,
            built: Kept::new(),
        }
    }

    /// How many triangles it has.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// `None` for a mesh with nothing to draw or too large for the device.
    fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Buffers> {
        let upload = |label, bytes: &[u8], usage| {
            let size = bytes.len() as u64;
            if size == 0 || size > device.limits().max_buffer_size {
                return None;
            }
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, bytes);
            Some(buffer)
        };
        let vertices = upload(
            "weft mesh vertices",
            bytemuck::cast_slice(&self.vertices),
            wgpu::BufferUsages::VERTEX,
        )?;
        let indices = upload(
            "weft mesh indices",
            bytemuck::cast_slice(&self.indices),
            wgpu::BufferUsages::INDEX,
        )?;
        Some(Buffers { vertices, indices })
    }
}

/// How a mesh is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshView {
    /// From the space of the mesh to clip space (x right, y up, z from 0 near to 1 far), as four
    /// columns.
    pub camera: [[f32; 4]; 4],
    /// Where the camera is.
    pub eye: [f32; 3],
    /// The direction to the light (length 1).
    pub light: [f32; 3],
    /// How bright what faces away from the light is, 0..=1.
    pub ambient: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    camera: [[f32; 4]; 4],
    size: [f32; 2],
    scale: f32,
    time: f32,
    eye: [f32; 4],
    light: [f32; 4],
    values: [f32; SHADER_VALUES],
}

#[derive(Clone)]
struct Textures {
    size: (u32, u32),
    color: wgpu::Texture,
    /// The multisampled colour and the depth, for a mesh.
    deep: Option<(wgpu::TextureView, wgpu::TextureView)>,
    uniform: wgpu::Buffer,
}

/// What one element draws into, kept from picture to picture so that one that moves does not
/// make new textures for each.
pub struct DrawTarget {
    stream: u64,
    made: Kept<Textures>,
}

impl std::fmt::Debug for DrawTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DrawTarget({})", self.stream)
    }
}

impl DrawTarget {
    /// A target nothing was drawn into yet.
    #[allow(clippy::new_without_default)]
    pub fn new() -> DrawTarget {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        DrawTarget {
            // Apart from the streams of videos, which count from 1.
            stream: (1 << 62) | NEXT.fetch_add(1, Ordering::Relaxed),
            made: Kept::new(),
        }
    }
}

/// What a [`Drawing`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawSpec {
    /// The program.
    pub shader: Shader,
    /// For a surface shader: the mesh and how it is seen.
    pub mesh: Option<(Arc<GpuMesh>, MeshView)>,
    /// What `value(i)` gives; those past [`SHADER_VALUES`] are not read.
    pub values: Vec<f32>,
}

/// A picture the GPU draws, once, when the renderer first needs it.
#[derive(Debug)]
pub struct Drawing {
    spec: DrawSpec,
    time: f32,
    /// Logical px, and physical px.
    logical: (f32, f32),
    size: (u32, u32),
    target: Arc<DrawTarget>,
}

impl Drawing {
    /// `spec` at `time` seconds, over a box of `logical` px drawn at `size` physical px, as an
    /// image to put in a display list. It replaces what `target` held before.
    pub fn image(
        spec: DrawSpec,
        time: f32,
        logical: (f32, f32),
        size: (u32, u32),
        target: &Arc<DrawTarget>,
    ) -> Arc<ImageData> {
        ImageData::native_frame(
            target.stream,
            size.0,
            size.1,
            Arc::new(Drawing {
                spec,
                time,
                logical,
                size,
                target: Arc::clone(target),
            }),
        )
    }

    fn textures(&self, device: &wgpu::Device) -> Textures {
        let deep = self.spec.shader.is_surface();
        let texture = |label, format, samples, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: self.size.0,
                    height: self.size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        // The samples and the depth are gone when the pass ends: a GPU that draws in tiles keeps
        // them there and gives them no memory.
        let passing = |label, format| {
            texture(
                label,
                format,
                SAMPLES,
                wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
            )
            .create_view(&Default::default())
        };
        Textures {
            size: self.size,
            color: texture(
                "weft drawing",
                FORMAT,
                1,
                wgpu::TextureUsages::TEXTURE_BINDING,
            ),
            deep: deep.then(|| {
                (
                    passing("weft drawing samples", FORMAT),
                    passing("weft drawing depth", DEPTH),
                )
            }),
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("weft drawing"),
                size: size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    fn uniform(&self) -> Uniform {
        let mut u = Uniform::zeroed();
        u.size = [self.logical.0, self.logical.1];
        u.scale = self.size.0 as f32 / self.logical.0;
        u.time = self.time;
        for (to, from) in u.values.iter_mut().zip(&self.spec.values) {
            *to = *from;
        }
        if let Some((_, v)) = &self.spec.mesh {
            u.camera = v.camera;
            u.eye = [v.eye[0], v.eye[1], v.eye[2], 1.0];
            u.light = [v.light[0], v.light[1], v.light[2], v.ambient];
        }
        u
    }
}

/// What a [`Layer`](crate::Layer) is drawn again with, from its own picture.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerEffect {
    /// The program, a [`Shader::effect`].
    pub shader: Shader,
    /// What `value(i)` gives; those past [`SHADER_VALUES`] are not read.
    pub values: Vec<f32>,
    /// What `frame.time` gives, in seconds.
    pub time: f32,
    /// What `progress()` gives.
    pub progress: f32,
    /// The box of the element, in the space of the layer: `at` counts from its top left and
    /// `frame.size` is its size. The bounds of the layer can be larger.
    pub rect: Rect,
}

/// The picture of a layer: where its first texel is, texels to a logical px, its size, and
/// whether its colours are in Display P3.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LayerPicture {
    pub origin: Point,
    pub scale: f32,
    pub size: (u32, u32),
    pub wide: bool,
}

impl LayerEffect {
    /// Draws `src`, a layer's picture, into `dst`, of the same size.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn encode(
        &self,
        renderer: &RendererId,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        picture: LayerPicture,
        src: &wgpu::TextureView,
        dst: &wgpu::TextureView,
    ) {
        let mut u = Uniform::zeroed();
        u.size = [self.rect.w, self.rect.h];
        u.scale = picture.scale;
        u.time = self.time;
        u.eye = [
            picture.origin.x - self.rect.x,
            picture.origin.y - self.rect.y,
            self.progress,
            0.0,
        ];
        u.light = [
            picture.size.0 as f32,
            picture.size.1 as f32,
            f32::from(picture.wide),
            0.0,
        ];
        for (to, from) in u.values.iter_mut().zip(&self.values) {
            *to = *from;
        }
        let Some(built) = self.shader.built(renderer, device) else {
            return;
        };
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("weft effect"),
            size: size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform, 0, bytemuck::bytes_of(&u));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("weft effect"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("weft effect"),
            layout: &built.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(src),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("weft effect"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_scissor_rect(0, 0, picture.size.0, picture.size.1);
        pass.set_pipeline(&built.pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl NativeTexture for Drawing {
    fn import(
        &self,
        renderer: &RendererId,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<wgpu::Texture> {
        let shader = &self.spec.shader;
        let deep = shader.is_surface();
        let mesh = match &self.spec.mesh {
            Some((m, _)) if deep => {
                let buffers = m
                    .built
                    .get(renderer, |_| true, || m.upload(device, queue))?;
                Some((buffers, m.indices.len() as u32))
            }
            None if !deep => None,
            _ => return None,
        };
        let built = shader.built_or_asked(renderer, device)?;
        let t = self.target.made.get(
            renderer,
            |t| t.size == self.size && t.deep.is_some() == deep,
            || Some(self.textures(device)),
        )?;
        queue.write_buffer(&t.uniform, 0, bytemuck::bytes_of(&self.uniform()));
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("weft drawing"),
            layout: &built.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: t.uniform.as_entire_binding(),
            }],
        });
        let color = t.color.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("weft drawing"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("weft drawing"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: t.deep.as_ref().map_or(&color, |(samples, _)| samples),
                    depth_slice: None,
                    resolve_target: deep.then_some(&color),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: if deep {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: t.deep.as_ref().map(|(_, depth)| {
                    wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }
                }),
                ..Default::default()
            });
            pass.set_pipeline(&built.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            match &mesh {
                Some((Buffers { vertices, indices }, n)) => {
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..*n, 0, 0..1);
                }
                None => pass.draw(0..3, 0..1),
            }
        }
        queue.submit([encoder.finish()]);
        Some(t.color)
    }
}
