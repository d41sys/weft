//! `Schematic`: moving its parts, as a person does it.

use crate::common;

use common::rect;
use weft::{Cx, El, Runtime, col};
use weft_kit::{Schematic, SchematicLine, SchematicModel, SchematicPart};

fn view(s: &SchematicModel, cx: &Cx) -> El<SchematicModel> {
    col().child(
        Schematic::new("s", "Loop", 12, 8)
            .cell(40.0)
            .model(s, |s| s)
            .line(SchematicLine::new("a", "b"))
            .build(cx),
    )
}

fn app(reduced: bool) -> Runtime<SchematicModel> {
    let model = SchematicModel::new([
        SchematicPart::new("a", "A", (1.0, 1.0), (2.0, 2.0)),
        SchematicPart::new("b", "B", (8.0, 1.0), (2.0, 2.0)),
    ]);
    let mut rt = Runtime::new(model, view, (600.0, 600.0), 1.0, false);
    rt.set_reduced_motion(reduced);
    rt
}

#[test]
fn a_part_and_its_port_stay_under_the_pointer_and_glide_to_a_cell() {
    let mut rt = app(false);
    let keys = ["s:part:a", "s:port:0"];
    let was = keys.map(|k| rect(&mut rt, k));
    let grip = (was[0].x + 20.0, was[0].y + 20.0);
    rt.pointer_down(grip.0, grip.1);
    for (dx, dy) in [(3.0, 1.0), (17.0, 9.0), (55.0, 30.0)] {
        rt.pointer_move(grip.0 + dx, grip.1 + dy);
        rt.frame();
        for (k, was) in keys.iter().zip(was) {
            let now = rt.rect_of(k).unwrap();
            let off = (now.x - was.x - dx).hypot(now.y - was.y - dy);
            assert!(off < 0.01, "{k} is {off} px from the pointer at {dx}, {dy}");
        }
    }
    // 55 px and 30 px are one cell each way: it goes back and down to it, step by step.
    rt.pointer_up(grip.0 + 55.0, grip.1 + 30.0);
    let mut last = 55.0;
    let mut steps = 0;
    while rt.rect_of("s:settle").is_some() || steps == 0 {
        rt.advance(1.0 / 120.0);
        rt.frame();
        let dx = rt.rect_of("s:part:a").unwrap().x - was[0].x;
        assert!(dx <= last && last - dx < 5.0, "from {last} to {dx}");
        last = dx;
        steps += 1;
        assert!(steps < 60, "it comes to rest in half a second");
    }
    assert!(steps > 10, "{steps} steps is a jump");
    assert_eq!((last, rt.state().parts[0].at), (40.0, (2.0, 2.0)));
    rt.advance(1.0);
    rt.frame();
    assert!(!rt.is_animating() && rt.frame_delay().is_none(), "at rest");
}

#[test]
fn with_less_motion_a_part_let_go_is_in_its_cell_at_once() {
    let mut rt = app(true);
    let was = rect(&mut rt, "s:part:a");
    rt.pointer_down(was.x + 20.0, was.y + 20.0);
    rt.pointer_move(was.x + 75.0, was.y + 20.0);
    rt.pointer_up(was.x + 75.0, was.y + 20.0);
    rt.frame();
    assert_eq!(rt.rect_of("s:part:a").unwrap().x, was.x + 40.0);
}
