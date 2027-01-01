//! The wheels of a [`RollingText`] turn the way the number goes, past 9 to 0 and back.

use crate::common::rect;
use weft::{Cx, El, Runtime, col};
use weft_kit::{RollDirection, RollStyle, RollingText, TypeSize};

struct Ui {
    value: f64,
    was: f64,
    style: RollStyle,
    way: RollDirection,
    size: TypeSize,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(
        RollingText::number("n", s.value)
            .since(s.was)
            .style(s.style)
            .direction(s.way)
            .size(s.size)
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
        size: TypeSize::Md,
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

/// A wheel stays on its figure when the size of the text changes, whichever way it turns.
#[test]
fn a_wheel_keeps_its_figure_when_the_text_changes_size() {
    for way in [RollDirection::Up, RollDirection::Down, RollDirection::Auto] {
        let start = Ui {
            value: 15.0,
            was: 15.0,
            style: RollStyle::Odometer,
            way,
            size: TypeSize::Md,
        };
        let mut rt = Runtime::new(start, view, (400.0, 200.0), 1.0, false);
        rt.advance(2.0);
        for size in [TypeSize::Xl, TypeSize::Xs] {
            rt.update(|s, _| s.size = size);
            for _ in 0..40 {
                rt.advance(1.0 / 60.0);
                rt.frame();
                let (slot, strip) = (rect(&mut rt, "n:p0:slot"), rect(&mut rt, "n:p0"));
                // The box of the strip eases to its new height; what is in it has it already.
                let figure = (slot.y - strip.y) / slot.h;
                assert!((figure - 5.0).abs() < 0.3, "{way:?} at {size:?}: {figure}");
            }
        }
    }
}
