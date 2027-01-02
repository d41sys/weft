//! Pictures the GPU draws: the checks of a shader, and the pixels of a shader and of a mesh.

#![forbid(unsafe_code)]
#![cfg(not(target_family = "wasm"))]

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use weft_base::{BlendMode, Color, Filter, Projective, Radii, Rect, Size};
use weft_gfx::{
    Cmd, DisplayList, DrawSpec, DrawTarget, Drawing, GpuMesh, ImageData, Layer, LayerEffect,
    MeshView, OutputSpace, Renderer, RgbaImage, Shader, Vertex,
};
use weft_text::FontSystem;

fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
}

/// A renderer on a device with the limits of the web, which windows ask for; none without a GPU.
fn rig() -> Option<Rig> {
    rig_for(wgpu::TextureFormat::Rgba8Unorm)
}

/// The same for a target of `format`.
fn rig_for(format: wgpu::TextureFormat) -> Option<Rig> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()));
    let Ok(adapter) = adapter else {
        eprintln!("no GPU adapter: skipped");
        return None;
    };
    let (device, queue) = block_on(
        adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits())
                .using_alignment(adapter.limits()),
            ..Default::default()
        }),
    )
    .expect("a device");
    let renderer = Renderer::new(&device, &queue, format);
    Some(Rig {
        device,
        queue,
        renderer,
    })
}

impl Rig {
    /// `image` over all of a black 64 x 64 picture.
    fn draw(&mut self, image: &Arc<ImageData>) -> RgbaImage {
        let list = DisplayList {
            cmds: vec![Cmd::Image {
                rect: Rect::new(0.0, 0.0, 64.0, 64.0),
                radii: Radii::ZERO,
                image: Arc::clone(image),
                opacity: 1.0,
                tint: None,
                exact: true,
            }],
            clear: Color::BLACK,
            size: Size::new(64.0, 64.0),
            scale: 1.0,
        };
        self.renderer
            .render_to_image(&self.device, &self.queue, &mut FontSystem::new(), &list)
    }
}

fn picture(shader: &Shader, values: &[f32], time: f32, target: &Arc<DrawTarget>) -> Arc<ImageData> {
    let spec = DrawSpec {
        shader: shader.clone(),
        mesh: None,
        values: values.to_vec(),
    };
    Drawing::image(spec, time, (64.0, 64.0), (64, 64), target)
}

fn px(img: &RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * img.width + x) * 4) as usize;
    [img.data[i], img.data[i + 1], img.data[i + 2]]
}

fn near(got: [u8; 3], want: [u8; 3]) {
    let ok = got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 2);
    assert!(ok, "{got:?} is not {want:?}");
}

#[test]
fn a_wrong_shader_is_an_error_with_its_line() {
    let line = |source: &str| Shader::picture(source).expect_err("it is wrong").line;
    // Not WGSL, a name that is not there, a type that does not fit.
    assert_eq!(
        line("fn paint(at: vec2f) -> vec4f {\n    let a = ;\n}"),
        Some(2)
    );
    assert_eq!(
        line("fn paint(at: vec2f) -> vec4f {\n\n    return nothing;\n}"),
        Some(3)
    );
    assert_eq!(
        line("fn paint(at: vec2f) -> vec4f {\n    return at;\n}"),
        Some(1)
    );
    // `paint` is not there, or is something else.
    assert_eq!(line(""), None);
    assert!(Shader::picture("fn paint(at: vec3f) -> vec4f { return vec4f(1.0); }").is_err());
    // A surface is not a picture.
    assert!(Shader::surface("fn paint(at: vec2f) -> vec4f { return vec4f(1.0); }").is_err());
}

#[test]
fn a_shader_has_no_entry_points_or_bindings_of_its_own() {
    let paint = "fn paint(at: vec2f) -> vec4f { return vec4f(1.0); }";
    for extra in [
        "@compute @workgroup_size(1) fn main() {}",
        "@group(0) @binding(1) var<uniform> mine: vec4f;",
        "@group(0) @binding(1) var<storage, read_write> mine: array<vec4f>;",
        "override wide: f32 = 1.0;",
    ] {
        assert!(
            Shader::picture(&format!("{extra}\n{paint}")).is_err(),
            "{extra}"
        );
    }
    // Constants, functions, structs and private variables are its own.
    let whole = format!(
        "const A = 1.0; struct S {{ a: f32 }} var<private> p: f32; fn f() -> f32 {{ return A; }}\n{paint}"
    );
    Shader::picture(&whole).expect("nothing of it is refused");
}

#[test]
fn a_shader_reads_the_box_the_time_and_its_values() {
    let Some(mut rig) = rig() else { return };
    let shader = Shader::picture(
        "fn paint(at: vec2f) -> vec4f {
            if at.y < 32.0 { return vec4f(at / frame.size, frame.time, 1.0); }
            return vec4f(value(0), value(63), value(64), value(1));
        }",
    )
    .expect("it is right");
    let target = Arc::new(DrawTarget::new());
    let mut values = vec![0.0; 64];
    (values[0], values[1], values[63]) = (1.0, 0.5, 0.4);
    let img = rig.draw(&picture(&shader, &values, 0.25, &target));
    near(px(&img, 0, 0), [2, 2, 64]);
    near(px(&img, 63, 16), [253, 66, 64]);
    // Straight alpha, over black.
    near(px(&img, 10, 50), [128, 51, 0]);
    // New values on the same target replace what was there.
    values[0] = 0.0;
    let img = rig.draw(&picture(&shader, &values, 0.25, &target));
    near(px(&img, 10, 50), [0, 51, 0]);
}

/// Two triangles making a square of side 2 at `z`, facing `z` up when `front`.
fn square(z: f32, color: [f32; 4], front: bool) -> (Vec<Vertex>, [[u32; 3]; 2]) {
    let corner = |x: f32, y: f32| Vertex {
        position: [x, y, z],
        normal: [0.0, 0.0, 1.0],
        color,
    };
    let v = vec![
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ];
    let t = if front {
        [[0, 1, 2], [0, 2, 3]]
    } else {
        [[0, 2, 1], [0, 3, 2]]
    };
    (v, t)
}

/// Seen from +z, flat: x and y as they are, `z` 1 nearest and -1 farthest.
const FROM_Z: MeshView = MeshView {
    camera: [
        [0.5, 0.0, 0.0, 0.0],
        [0.0, 0.5, 0.0, 0.0],
        [0.0, 0.0, -0.5, 0.0],
        [0.0, 0.0, 0.5, 1.0],
    ],
    eye: [0.0, 0.0, 10.0],
    light: [0.0, 0.0, 1.0],
    ambient: 0.5,
};

fn meshes(
    parts: &[(Vec<Vertex>, [[u32; 3]; 2])],
    view: MeshView,
    target: &Arc<DrawTarget>,
) -> Arc<ImageData> {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (v, t) in parts {
        let base = vertices.len() as u32;
        vertices.extend_from_slice(v);
        triangles.extend(t.iter().map(|t| t.map(|i| i + base)));
    }
    let spec = DrawSpec {
        shader: Shader::lit(),
        mesh: Some((Arc::new(GpuMesh::new(vertices, triangles)), view)),
        values: Vec::new(),
    };
    Drawing::image(spec, 0.0, (64.0, 64.0), (64, 64), target)
}

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

#[test]
fn the_near_side_hides_the_far_one_in_either_order_and_backs_are_not_drawn() {
    let Some(mut rig) = rig() else { return };
    let target = Arc::new(DrawTarget::new());
    let (near_red, far_blue) = (square(0.5, RED, true), square(-0.5, BLUE, true));
    for parts in [
        [near_red.clone(), far_blue.clone()],
        [far_blue.clone(), near_red.clone()],
    ] {
        let img = rig.draw(&meshes(&parts, FROM_Z, &target));
        near(px(&img, 32, 32), [255, 0, 0]);
        // Clear outside the mesh, which ends a quarter in from each side.
        near(px(&img, 8, 32), [0, 0, 0]);
    }
    let img = rig.draw(&meshes(
        &[square(0.5, RED, false), far_blue],
        FROM_Z,
        &target,
    ));
    near(px(&img, 32, 32), [0, 0, 255]);
}

#[test]
fn a_slanted_edge_is_smooth() {
    let Some(mut rig) = rig() else { return };
    let (corners, triangles) = square(0.0, RED, true);
    let half = GpuMesh::new(corners, [triangles[0]]);
    let spec = DrawSpec {
        shader: Shader::lit(),
        mesh: Some((
            Arc::new(half),
            MeshView {
                // Half as tall, so its slanted side does not run through the corners of pixels.
                camera: [
                    FROM_Z.camera[0],
                    [0.0, 0.27, 0.0, 0.0],
                    FROM_Z.camera[2],
                    FROM_Z.camera[3],
                ],
                ..FROM_Z
            },
        )),
        values: Vec::new(),
    };
    let target = Arc::new(DrawTarget::new());
    let img = rig.draw(&Drawing::image(spec, 0.0, (64.0, 64.0), (64, 64), &target));
    let partly = (0..64 * 64)
        .filter(|i| (30..225).contains(&px(&img, i % 64, i / 64)[0]))
        .count();
    assert!(partly >= 16, "{partly} pixels are partly covered");
}

#[test]
fn what_faces_away_from_the_light_has_the_ambient_light() {
    let Some(mut rig) = rig() else { return };
    let away = MeshView {
        light: [0.0, 0.0, -1.0],
        ..FROM_Z
    };
    let img = meshes(
        &[square(0.0, RED, true)],
        away,
        &Arc::new(DrawTarget::new()),
    );
    near(px(&rig.draw(&img), 32, 32), [128, 0, 0]);
}

#[test]
fn a_mesh_with_nothing_to_draw_is_clear() {
    let Some(mut rig) = rig() else { return };
    let spec = DrawSpec {
        shader: Shader::lit(),
        // Its one triangle names corners it does not have.
        mesh: Some((Arc::new(GpuMesh::new(Vec::new(), [[0, 1, 2]])), FROM_Z)),
        values: Vec::new(),
    };
    let img = Drawing::image(
        spec,
        0.0,
        (64.0, 64.0),
        (64, 64),
        &Arc::new(DrawTarget::new()),
    );
    near(px(&rig.draw(&img), 32, 32), [0, 0, 0]);
}

#[test]
fn a_window_draws_without_a_shader_until_it_is_compiled_and_is_told_then() {
    let Some(mut rig) = rig() else { return };
    let (wake, woken) = std::sync::mpsc::channel();
    let wake = std::sync::Mutex::new(wake);
    rig.renderer
        .compile_apart(move || wake.lock().unwrap().send(()).unwrap());
    let shader =
        Shader::picture("fn paint(at: vec2f) -> vec4f { return vec4f(1.0, 0.0, 0.0, 1.0); }")
            .expect("it is right");
    let img = picture(&shader, &[], 0.0, &Arc::new(DrawTarget::new()));
    near(px(&rig.draw(&img), 5, 5), [0, 0, 0]);
    woken
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("the window is told");
    near(px(&rig.draw(&img), 5, 5), [255, 0, 0]);
    // It is there from now on, with nothing to wait for.
    near(px(&rig.draw(&img), 5, 5), [255, 0, 0]);
    assert!(woken.try_recv().is_err(), "told once");
}

#[test]
fn one_shader_draws_on_two_devices() {
    let (Some(mut a), Some(mut b)) = (rig(), rig()) else {
        return;
    };
    let shader =
        Shader::picture("fn paint(at: vec2f) -> vec4f { return vec4f(value(0), 0.0, 0.0, 1.0); }")
            .expect("it is right");
    let target = Arc::new(DrawTarget::new());
    for value in [0.2, 0.6, 1.0] {
        let img = picture(&shader, &[value], 0.0, &target);
        let want = (value * 255.0).round() as u8;
        near(px(&a.draw(&img), 5, 5), [want, 0, 0]);
        near(px(&b.draw(&img), 5, 5), [want, 0, 0]);
    }
}

/// A red and a blue square, 20 px each, side by side from (`x`, 10), in a layer of `effect`.
fn squares(x: f32, effect: Option<LayerEffect>) -> DisplayList {
    let square = |x: f32, color| Cmd::Rect {
        rect: Rect::new(x, 10.0, 20.0, 20.0),
        radii: Radii::ZERO,
        paint: weft_gfx::Paint::Solid(color),
    };
    DisplayList {
        cmds: vec![
            Cmd::PushLayer(Layer {
                id: 1,
                bounds: Rect::new(x, 10.0, 40.0, 20.0),
                radii: Radii::ZERO,
                opacity: 1.0,
                transform: Projective::IDENTITY,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: effect.map(Box::new),
                backdrop: Vec::new(),
            }),
            square(x, Color::rgba8(255, 0, 0, 255)),
            square(x + 20.0, Color::rgba8(0, 0, 255, 255)),
            Cmd::PopLayer,
        ],
        clear: Color::BLACK,
        size: Size::new(64.0, 64.0),
        scale: 1.0,
    }
}

#[test]
fn an_effect_draws_a_layer_again_from_its_own_picture() {
    // Its layer has the order of channels of the target.
    for format in [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Bgra8Unorm,
    ] {
        let Some(rig) = rig_for(format) else { return };
        an_effect_draws_a_layer_again(rig);
    }
}

fn an_effect_draws_a_layer_again(mut rig: Rig) {
    let mirror = Shader::effect(
        "fn paint(at: vec2f) -> vec4f {
             let c = content(vec2f(frame.size.x - at.x, at.y));
             return vec4f(c.rgb, c.a * (1.0 - progress()) * value(0));
         }",
    )
    .expect("the shader is right");
    let effect = |x: f32, progress: f32| LayerEffect {
        shader: mirror.clone(),
        values: vec![1.0],
        time: 0.0,
        progress,
        rect: Rect::new(x, 10.0, 40.0, 20.0),
    };
    let mut show = |list: &DisplayList| {
        rig.renderer
            .render_to_image(&rig.device, &rig.queue, &mut FontSystem::new(), list)
    };
    let plain = show(&squares(12.0, None));
    let turned = show(&squares(12.0, Some(effect(12.0, 0.0))));
    let gone = show(&squares(12.0, Some(effect(12.0, 1.0))));
    assert_eq!(px(&plain, 14, 20), [255, 0, 0]);
    assert_eq!(
        px(&turned, 14, 20),
        [0, 0, 255],
        "the far end is drawn here"
    );
    assert_eq!(px(&turned, 50, 20), [255, 0, 0]);
    assert_eq!(px(&turned, 12, 10), [0, 0, 255], "up to its very corner");
    assert_eq!(px(&turned, 8, 20), [0, 0, 0], "and nothing outside");
    assert_eq!(px(&gone, 14, 20), [0, 0, 0]);
}

#[test]
fn an_effect_takes_no_shader_that_is_none_and_reads_only_what_there_is() {
    assert!(Shader::picture("fn paint(at: vec2f) -> vec4f { return content(at); }").is_err());
    let more = "@group(0) @binding(3) var other: sampler;
                fn paint(at: vec2f) -> vec4f { return content(at); }";
    assert!(Shader::effect(more).is_err());
    let effect = Shader::effect("fn paint(at: vec2f) -> vec4f { return content(at); }");
    assert!(effect.expect("it is right").is_effect());
}

/// In a wide window a shader reads and gives the colours it does in any other.
#[test]
fn an_effect_gives_the_colours_of_everything_else_in_display_p3() {
    let Some(mut rig) = rig() else { return };
    rig.renderer.set_output_space(OutputSpace::DisplayP3);
    let effect = |source: &str| LayerEffect {
        shader: Shader::effect(source).expect("the shader is right"),
        values: Vec::new(),
        time: 0.0,
        progress: 0.0,
        rect: Rect::new(10.0, 10.0, 40.0, 20.0),
    };
    let mut show = |effect: Option<LayerEffect>| {
        let list = squares(10.0, effect);
        rig.renderer
            .render_to_image(&rig.device, &rig.queue, &mut FontSystem::new(), &list)
    };
    let plain = show(None);
    let same = show(Some(effect(
        "fn paint(at: vec2f) -> vec4f { return content(at); }",
    )));
    let red = show(Some(effect(
        "fn paint(at: vec2f) -> vec4f { return vec4f(1.0, 0.0, 0.0, 1.0); }",
    )));
    assert_ne!(px(&plain, 20, 20), [255, 0, 0], "red of sRGB is not P3's");
    near(px(&same, 20, 20), px(&plain, 20, 20));
    near(px(&same, 40, 20), px(&plain, 40, 20));
    near(px(&red, 40, 20), px(&plain, 20, 20));

    let mut list = squares(10.0, None);
    let Cmd::PushLayer(layer) = &mut list.cmds[0] else {
        unreachable!("the layer is first")
    };
    layer.filters = vec![Filter::DropShadow {
        x: 0.0,
        y: 20.0,
        blur: 0.0,
        color: Color::rgba8(255, 0, 0, 255),
    }];
    let shadow =
        rig.renderer
            .render_to_image(&rig.device, &rig.queue, &mut FontSystem::new(), &list);
    near(px(&shadow, 40, 40), px(&plain, 20, 20));
}
