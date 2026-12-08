//! `Scene3D`: orbiting and zooming a mesh, and an idle spin that keeps still under reduced
//! motion.

#![forbid(unsafe_code)]

mod common;

use std::rc::Rc;

use common::{key, rect};
use weft::{Cx, El, Point, Runtime, WheelDelta, col};
use weft_kit::{Mesh, OrbitCamera, Scene3D};

struct Ui {
    cam: OrbitCamera,
    mesh: Rc<Mesh>,
    spin: f32,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().key("root").child(
        Scene3D::new("s", "A torus", Rc::clone(&s.mesh), &s.cam, |s: &mut Ui| {
            &mut s.cam
        })
        .size(240.0, 180.0)
        .spin(s.spin)
        .build(cx),
    )
}

fn app(spin: f32) -> Runtime<Ui> {
    Runtime::new(
        Ui {
            cam: OrbitCamera::new(0.0, 20.0, 4.0),
            mesh: Rc::new(Mesh::torus(1.0, 0.35, 24, 12)),
            spin,
        },
        view,
        (320.0, 240.0),
        1.0,
        false,
    )
}

#[test]
fn a_drag_orbits_and_the_wheel_zooms() {
    let mut rt = app(0.0);
    let r = rect(&mut rt, "s");
    rt.pointer_down(r.x + 100.0, r.y + 90.0);
    rt.pointer_move(r.x + 80.0, r.y + 100.0);
    rt.pointer_move(r.x + 50.0, r.y + 115.0);
    rt.pointer_up(r.x + 50.0, r.y + 115.0);
    let cam = rt.state().cam;
    assert_eq!((cam.yaw, cam.pitch), (20.0, 30.0));
    assert!(!cam.is_dragging());

    rt.wheel_with(
        Point::new(r.x + 100.0, r.y + 90.0),
        WheelDelta::Pixels(0.0, -100.0),
        Default::default(),
    );
    assert!(rt.state().cam.distance < 4.0);
}

#[test]
fn keys_orbit_and_zoom_with_the_focus_on_it() {
    let mut rt = app(0.0);
    assert!(rt.focus("s"));
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowUp");
    key(&mut rt, "+");
    let cam = rt.state().cam;
    assert_eq!((cam.yaw, cam.pitch, cam.distance), (10.0, 30.0, 3.2));
}

#[test]
fn the_idle_spin_turns_but_keeps_still_and_quiet_under_reduced_motion() {
    let mut rt = app(90.0);
    let a = format!("{:?}", rt.frame());
    rt.advance(0.5);
    let b = format!("{:?}", rt.frame());
    assert_ne!(a, b, "it turns");
    assert_eq!(
        rt.state().cam.yaw,
        0.0,
        "the spin is drawn, not written to the camera"
    );

    let mut rt = app(90.0);
    rt.set_reduced_motion(true);
    let a = format!("{:?}", rt.frame());
    rt.advance(0.5);
    assert_eq!(a, format!("{:?}", rt.frame()));
    assert!(!rt.is_animating());
}
