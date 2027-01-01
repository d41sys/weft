//! The wheels of a [`RollingText`] turn the way the number goes, past 9 to 0 and back.

use crate::common::rect;
use weft::{Cx, El, Runtime, col};
use weft_kit::{RollDirection, RollStyle, RollingText};

struct Ui {
    value: f64,
    was: f64,
    style: RollStyle,
    way: RollDirection,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(
        RollingText::number("n", s.value)
            .since(s.was)
            .style(s.style)
            .direction(s.way)
            .build(cx),
    )
}

/// The figures the last wheel shows on its way from `was` to `value`, frame by frame.
fn figures(was: f64, value: f64, style: RollStyle, way: RollDirection) -> Vec<f32> {
    let start = Ui {
        value: was,
        was,
        style,
        way,
    };
    let mut rt = Runtime::new(start, view, (400.0, 200.0), 1.0, false);
    rt.advance(2.0);
    rt.update(|s, _| s.value = value);
    (0..120)
        .map(|_| {
            rt.advance(1.0 / 60.0);
            rt.frame();
            let (slot, strip) = (rect(&mut rt, "n:p0:slot"), rect(&mut rt, "n:p0"));
            (slot.y - strip.y) / (strip.h / 11.0)
        })
        .collect()
}

#[test]
fn a_wheel_turns_the_way_the_number_goes() {
    use RollDirection::{Auto, Down, Up};
    // The figures that are never on show on the way, and where it stops.
    for (was, value, way, never, stop) in [
        (19.0, 20.0, Auto, 0.5..8.5, 0.0),
        (20.0, 19.0, Auto, 0.5..8.5, 9.0),
        (12.0, 14.0, Auto, 5.0..9.5, 4.0),
        (14.0, 12.0, Up, 2.5..3.5, 2.0),
        (12.0, 14.0, Down, 2.5..3.5, 4.0),
    ] {
        for style in [RollStyle::Odometer, RollStyle::Spring, RollStyle::SplitFlap] {
            let seen = figures(was, value, style, way);
            let case = format!("{was} to {value}, {style:?}, {way:?}: {seen:?}");
            assert!(!seen.iter().any(|f| never.contains(f)), "{case}");
            let end = seen.last().unwrap().rem_euclid(10.0);
            assert!((end - stop).abs() < 0.05, "{case}");
            assert!(seen.iter().all(|f| (-0.01..=10.01).contains(f)), "{case}");
        }
    }
}
