//! Pinch and rotation on a page: a trackpad's pinch comes to a page as a wheel event with Control
//! held (and the page would zoom itself if it were not stopped), Safari has its own gesture
//! events, and fingers on a touch screen reach the window library as touches (`gesture`).

use std::cell::Cell;
use std::rc::Rc;

use web_sys::{Event, HtmlCanvasElement, WheelEvent};
use weft_base::Point;

use super::Listener;
use crate::browser;
use crate::gesture::{GestureEvent, GesturePhase};
use crate::windows::SharedScene;

fn number(e: &Event, name: &str) -> f32 {
    js_sys::Reflect::get(e, &name.into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as f32
}

/// Tells `scene` what the pinches and rotations over `canvas` do, and keeps the page from zooming
/// for them. `wake` asks for a frame.
pub(crate) fn watch(
    canvas: &HtmlCanvasElement,
    scene: &SharedScene,
    wake: Rc<dyn Fn()>,
) -> Vec<Listener> {
    let target: web_sys::EventTarget = canvas.clone().into();
    let at = {
        let canvas = canvas.clone();
        move |x: f64, y: f64| {
            let r = canvas.get_bounding_client_rect();
            Point::new((x - r.left()) as f32, (y - r.top()) as f32)
        }
    };
    let send = {
        let (scene, wake) = (Rc::clone(scene), Rc::clone(&wake));
        move |events: &[GestureEvent]| {
            if let Ok(mut scene) = scene.try_borrow_mut() {
                for e in events {
                    scene.gesture(e);
                }
            }
            wake();
        }
    };
    let mut listeners = Vec::new();
    // A pinch is a wheel with Control held. Nothing says where one begins or ends, so each begins
    // one: a step that only went on would go to the element the first of them was over.
    {
        let (at, send) = (at.clone(), send.clone());
        listeners.push(Listener::new(
            &target,
            "wheel",
            true,
            move |e: WheelEvent| {
                if !e.ctrl_key() {
                    return;
                }
                e.prevent_default();
                e.stop_immediate_propagation();
                let scale = browser::pinch_of_wheel(e.delta_y(), e.delta_mode());
                send(&[GestureEvent::pinch(
                    GesturePhase::Begin,
                    at(e.client_x(), e.client_y()),
                    scale,
                )]);
            },
        ));
    }
    // Safari's gesture events say how far the gesture has come, not the step.
    let last = Rc::new(Cell::new((1.0f32, 0.0f32)));
    for (kind, phase) in [
        ("gesturestart", GesturePhase::Begin),
        ("gesturechange", GesturePhase::Update),
        ("gestureend", GesturePhase::End),
    ] {
        let (at, send, last) = (at.clone(), send.clone(), Rc::clone(&last));
        listeners.push(Listener::new(&target, kind, true, move |e: Event| {
            e.prevent_default();
            let place = at(
                f64::from(number(&e, "clientX")),
                f64::from(number(&e, "clientY")),
            );
            let now = (number(&e, "scale"), number(&e, "rotation"));
            if phase == GesturePhase::Begin {
                last.set((1.0, 0.0));
            }
            let (scale, turn) = browser::gesture_step(last.get(), now);
            if phase == GesturePhase::Update {
                last.set(now);
            }
            let (scale, turn) = if phase == GesturePhase::Update {
                (scale, turn)
            } else {
                (1.0, 0.0)
            };
            send(&[
                GestureEvent::pinch(phase, place, scale),
                GestureEvent::rotate(phase, place, turn),
            ]);
        }));
    }
    listeners
}
