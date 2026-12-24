//! `shader` and `mesh`: when they are drawn again, and when they play.

use std::sync::Arc;

use weft_core::{
    Cx, El, GpuMesh, ImageData, MeshView, Runtime, Shader, Vertex, col, el, mesh, shader,
};
use weft_gfx::Cmd;

struct Ui {
    shader: Shader,
    value: f32,
    plays: bool,
    title: u32,
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    col().child(weft_core::text(format!("{}", s.title))).child(
        col().key("scroll").scroll().h(100.0).child(
            el().h(400.0).shrink(0.0).child(
                shader(&s.shader)
                    .key("glow")
                    .shader_values([s.value])
                    .shader_plays(s.plays)
                    .size(50.0, 40.0)
                    .radius(6.0),
            ),
        ),
    )
}

fn app(plays: bool) -> Runtime<Ui> {
    let shader = Shader::picture("fn paint(at: vec2f) -> vec4f { return vec4f(value(0)); }")
        .expect("it is right");
    let ui = Ui {
        shader,
        value: 0.0,
        plays,
        title: 0,
    };
    Runtime::new(ui, view, (300.0, 200.0), 2.0, false)
}

fn drawn(rt: &mut Runtime<Ui>) -> Arc<ImageData> {
    let list = rt.frame();
    let found = list.cmds.iter().find_map(|c| match c {
        Cmd::Image { image, .. } => Some(Arc::clone(image)),
        _ => None,
    });
    found.expect("the shader is drawn")
}

#[test]
fn it_is_drawn_again_only_for_what_it_is_drawn_from() {
    let mut rt = app(false);
    let first = drawn(&mut rt);
    assert_eq!((first.width, first.height), (100, 80), "physical px");
    rt.update(|s, _| s.title = 7);
    assert_eq!(
        drawn(&mut rt).id,
        first.id,
        "the view ran for something else"
    );
    rt.update(|s, _| s.value = 0.5);
    let second = drawn(&mut rt);
    assert_ne!(second.id, first.id);
    rt.resize((300.0, 200.0), 1.0);
    let third = drawn(&mut rt);
    assert_ne!(third.id, second.id);
    assert_eq!((third.width, third.height), (50, 40));
    rt.advance(1.0);
    assert_eq!(drawn(&mut rt).id, third.id);
    assert!(!rt.is_animating());
}

/// Long enough for the scroll bar to fade.
fn rest(rt: &mut Runtime<Ui>) {
    for _ in 0..100 {
        rt.advance(0.05);
        rt.frame();
    }
}

#[test]
fn one_that_plays_is_drawn_every_frame_without_running_the_view() {
    let mut rt = app(true);
    let first = drawn(&mut rt);
    let views = rt.stats().views_run;
    assert!(rt.is_animating() && !rt.is_settling());
    rt.advance(0.016);
    assert_ne!(drawn(&mut rt).id, first.id);
    assert_eq!(rt.stats().views_run, views);

    // Held while it is scrolled out of sight, or the window is hidden.
    rt.wheel(100.0, 60.0, 0.0, -300.0);
    rt.frame();
    rest(&mut rt);
    assert!(!rt.is_animating(), "it cannot be seen");
    rt.wheel(100.0, 60.0, 0.0, 300.0);
    rt.frame();
    rest(&mut rt);
    assert!(rt.is_animating(), "it can be seen again");
    rt.set_hidden(true);
    assert!(!rt.is_animating());
}

#[test]
fn it_stays_at_its_start_under_reduced_motion() {
    let mut rt = app(true);
    rt.frame();
    rt.advance(0.5);
    let moved = drawn(&mut rt);
    rt.set_reduced_motion(true);
    let still = drawn(&mut rt);
    assert_ne!(still.id, moved.id, "it went back to its start");
    rt.advance(0.5);
    assert_eq!(drawn(&mut rt).id, still.id);
    assert!(!rt.is_animating());
}

const VIEW: MeshView = MeshView {
    camera: [[0.0; 4]; 4],
    eye: [0.0; 3],
    light: [0.0; 3],
    ambient: 1.0,
};

#[test]
#[should_panic(expected = "a surface shader is for a `mesh`")]
fn a_surface_cannot_fill_a_box() {
    let _ = shader::<()>(&Shader::lit());
}

#[test]
#[should_panic(expected = "a picture shader is for `shader`")]
fn a_picture_cannot_be_a_surface() {
    let paint = Shader::picture("fn paint(at: vec2f) -> vec4f { return vec4f(1.0); }")
        .expect("it is right");
    let corners: Vec<Vertex> = Vec::new();
    let _ = mesh::<()>(&Arc::new(GpuMesh::new(corners, [])), VIEW).surface(&paint);
}

#[test]
#[should_panic(expected = "a shader takes 64 values, not 65")]
fn more_values_than_there_is_room_for_are_refused() {
    let _ = mesh::<()>(&Arc::new(GpuMesh::new(Vec::new(), [])), VIEW).shader_values([0.0; 65]);
}
