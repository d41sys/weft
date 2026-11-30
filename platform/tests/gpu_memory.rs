//! What the renderer holds on the GPU, and when: pipelines are made by the frames that need
//! them, and a window that has gone idle gives back the textures and buffers only a busy one
//! needs, without losing the frame it shows.
//!
//! These draw with the machine's GPU; on one with none they say so and pass.

use weft_base::{BlendMode, Color, Radii, Rect, Size, Transform};
use weft_gfx::{Cmd, DisplayList, Layer, Paint, Renderer};
use weft_text::FontSystem;

const SIZE: (u32, u32) = (320, 240);

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target: wgpu::TextureView,
    fonts: FontSystem,
    renderer: Renderer,
}

fn rig() -> Option<Rig> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        eprintln!("no GPU adapter: skipped");
        return None;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&Default::default())).expect("a device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("test target"),
            size: wgpu::Extent3d {
                width: SIZE.0,
                height: SIZE.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default());
    let renderer = Renderer::new(&device, &queue, format);
    Some(Rig {
        device,
        queue,
        target,
        fonts: FontSystem::new(),
        renderer,
    })
}

fn rect(x: f32, color: Color) -> Cmd {
    Cmd::Rect {
        rect: Rect::new(x, 20.0, 100.0, 80.0),
        radii: Radii::all(8.0),
        paint: Paint::Solid(color),
    }
}

fn list(cmds: Vec<Cmd>) -> DisplayList {
    DisplayList {
        cmds,
        clear: Color::WHITE,
        size: Size::new(SIZE.0 as f32, SIZE.1 as f32),
        scale: 1.0,
    }
}

/// Rectangles only.
fn flat(x: f32) -> DisplayList {
    list(vec![rect(x, Color::new(0.2, 0.4, 0.8, 1.0))])
}

/// A rectangle in a layer that is half see-through: the layer draws into a texture of its own.
fn layered(x: f32) -> DisplayList {
    let bounds = Rect::new(x, 20.0, 100.0, 80.0);
    list(vec![
        Cmd::PushLayer(Layer {
            id: 1,
            bounds,
            radii: Radii::ZERO,
            opacity: 0.5,
            transform: Transform::IDENTITY,
            blend: BlendMode::Normal,
            filters: Vec::new(),
            backdrop: Vec::new(),
        }),
        rect(x, Color::new(0.8, 0.2, 0.2, 1.0)),
        Cmd::PopLayer,
    ])
}

impl Rig {
    fn draw(&mut self, l: &DisplayList) -> weft_gfx::FrameStats {
        self.renderer.render(
            &self.device,
            &self.queue,
            &mut self.fonts,
            l,
            &self.target,
            SIZE.0,
            SIZE.1,
        )
    }

    fn picture(&mut self, l: &DisplayList) -> Vec<u8> {
        self.renderer
            .render_to_image(&self.device, &self.queue, &mut self.fonts, l)
            .data
    }
}

#[test]
fn a_new_renderer_has_made_no_pipeline_and_holds_no_buffer() {
    let Some(rig) = rig() else { return };
    let u = rig.renderer.usage();
    assert_eq!(
        u.pipelines, 0,
        "nothing is compiled before a frame needs it"
    );
    assert_eq!(u.buffer_bytes, 0);
    assert_eq!(u.pool_textures, 0);
    assert_eq!(u.atlas_pages, 0);
}

#[test]
fn a_frame_makes_the_pipelines_it_draws_with_and_no_others() {
    let Some(mut rig) = rig() else { return };
    rig.draw(&flat(10.0));
    let first = rig.renderer.usage().pipelines;
    assert!(
        (1..=3).contains(&first),
        "the first frame fills and blits, and does not make all of them: {first}"
    );
    // The change of the next frame is redrawn over the last: the rectangle pipelines.
    rig.draw(&flat(30.0));
    let flat_only = rig.renderer.usage().pipelines;
    assert!(
        flat_only < 6,
        "rectangles take the rectangle pipelines and the blit, not all of them: {flat_only}"
    );
    rig.draw(&flat(50.0));
    assert_eq!(
        rig.renderer.usage().pipelines,
        flat_only,
        "a frame like the last makes nothing"
    );
    rig.draw(&layered(50.0));
    assert!(
        rig.renderer.usage().pipelines > flat_only,
        "the layer's composite is made when a layer first draws"
    );
}

#[test]
fn warm_makes_every_pipeline_and_so_every_shader_is_checked() {
    let Some(mut rig) = rig() else { return };
    rig.renderer.warm(&rig.device);
    // The 14 of the frame, and the blit.
    assert_eq!(rig.renderer.usage().pipelines, 15);
    rig.renderer.warm(&rig.device);
    assert_eq!(
        rig.renderer.usage().pipelines,
        15,
        "warming twice makes nothing new"
    );
}

#[test]
fn an_idle_trim_gives_back_the_layer_textures_and_buffers_but_not_the_frame() {
    let Some(mut rig) = rig() else { return };
    rig.draw(&layered(10.0));
    let busy = rig.renderer.usage();
    assert!(
        busy.pool_textures >= 2,
        "the frame and the layer's texture are held: {busy:?}"
    );
    assert!(busy.buffer_bytes > 0);

    rig.renderer.trim_idle();
    let idle = rig.renderer.usage();
    assert_eq!(
        idle.pool_textures, 1,
        "only the retained frame is kept: {idle:?}"
    );
    assert!(idle.pool_bytes < busy.pool_bytes);
    assert_eq!(idle.buffer_bytes, 0);
    assert_eq!(
        idle.pipelines, busy.pipelines,
        "pipelines are the small part: kept"
    );

    // The next frame is drawn as if nothing had been given back.
    let want = rig.picture(&layered(40.0));
    let stats = rig.draw(&layered(40.0));
    assert!(stats.draw_calls > 0 && stats.damage.is_some());
    assert_eq!(rig.picture(&layered(40.0)), want);
    let after = rig.renderer.usage();
    assert!(
        after.pool_textures >= 2 && after.buffer_bytes > 0,
        "made again: {after:?}"
    );
}

#[test]
fn a_trim_before_any_frame_and_twice_in_a_row_is_harmless() {
    let Some(mut rig) = rig() else { return };
    rig.renderer.trim_idle();
    rig.renderer.trim_idle();
    rig.draw(&flat(10.0));
    rig.renderer.trim_idle();
    rig.renderer.trim_idle();
    assert_eq!(rig.renderer.usage().pool_textures, 1);
    rig.draw(&flat(50.0));
}
