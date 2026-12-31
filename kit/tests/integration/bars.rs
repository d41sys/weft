//! The bar charts and the rings: where the bars stand in each layout, what is read of the one
//! under the pointer, and the keys.

use crate::common;

use std::collections::BTreeSet;

use common::{focused, key, node, rect};
use weft::{Cx, Direction, El, Runtime, col};
use weft_kit::{
    BarChart, BarLayout, BarPoint, CalendarLabels, DateRange, DateValue, RadialBars, RadialItem,
    StackedBar, StackedBarChart, StackedSeries, Tone, YearInDays,
};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

fn runtime<S: 'static>(state: S, view: fn(&S, &Cx) -> El<S>) -> Runtime<S> {
    let mut rt = Runtime::new(state, view, (640.0, 480.0), 1.0, false);
    rt.frame();
    rt.advance(2.0);
    rt.frame();
    rt
}

#[derive(Clone, Copy)]
struct Laid {
    layout: BarLayout,
    lying: bool,
}

/// Two categories, one twice the other, each three parts `x` and one part `y`.
fn laid(s: &Laid, cx: &Cx) -> El<Laid> {
    col().w(600.0).child(
        StackedBarChart::new(
            "c",
            "Work",
            [
                StackedSeries::new("x", Tone::Accent),
                StackedSeries::new("y", Tone::Success),
            ],
            [
                StackedBar::new("one", [30.0, 10.0]),
                StackedBar::new("two", [60.0, 20.0]).estimated(true),
            ],
        )
        .layout(s.layout)
        .horizontal(s.lying)
        .build(cx),
    )
}

#[test]
fn each_layout_measures_what_it_says() {
    for lying in [false, true] {
        let long = |rt: &mut Runtime<Laid>, k: &str| {
            let r = rect(rt, k);
            if lying { r.w } else { r.h }
        };
        let mut rt = runtime(
            Laid {
                layout: BarLayout::Stacked,
                lying,
            },
            laid,
        );
        let (one, two) = (long(&mut rt, "c:sb0:b0"), long(&mut rt, "c:sb1:b0"));
        assert!(one > 40.0 && close(two, one * 2.0), "stacked {one} {two}");

        rt.update(|s, _| s.layout = BarLayout::Share);
        rt.advance(2.0);
        let (one, two) = (long(&mut rt, "c:sb0:b0"), long(&mut rt, "c:sb1:b0"));
        assert!(one > 40.0 && close(two, one), "share {one} {two}");

        rt.update(|s, _| s.layout = BarLayout::Grouped);
        rt.advance(2.0);
        let (x, y) = (rect(&mut rt, "c:sb1:b0"), rect(&mut rt, "c:sb1:b1"));
        let (one, small) = (long(&mut rt, "c:sb0:b0"), long(&mut rt, "c:sb1:b1"));
        let big = long(&mut rt, "c:sb1:b0");
        assert!(close(big, small * 3.0), "grouped {big} {small}");
        assert!(close(big, one * 2.0), "grouped {big} {one}");
        // They share the axis, and stand side by side.
        if lying {
            assert!(close(x.x, y.x) && y.y >= x.y + x.h);
        } else {
            assert!(close(x.y + x.h, y.y + y.h) && y.x >= x.x + x.w);
        }
    }
}

#[test]
fn lying_bars_start_at_the_right_where_the_page_reads_from_there() {
    let state = Laid {
        layout: BarLayout::Stacked,
        lying: true,
    };
    let mut rt = runtime(state, laid);
    let plain = (rect(&mut rt, "c:sb0:b0"), rect(&mut rt, "c:sb1:b0"));
    rt.set_direction(Direction::Rtl);
    rt.advance(2.0);
    let mirrored = (rect(&mut rt, "c:sb0:b0"), rect(&mut rt, "c:sb1:b0"));
    assert!(close(plain.0.x, plain.1.x));
    assert!(close(
        mirrored.0.x + mirrored.0.w,
        mirrored.1.x + mirrored.1.w
    ));
    assert!(close(plain.0.w, mirrored.0.w) && close(plain.1.w, mirrored.1.w));
}

fn odd(_: &(), cx: &Cx) -> El<()> {
    let points = |v: [f64; 3]| {
        ["a", "b", "c"]
            .into_iter()
            .zip(v)
            .map(|(l, v)| BarPoint::new(l, v))
    };
    col()
        .w(600.0)
        .child(BarChart::new("nan", "Odd", points([f64::NAN, f64::INFINITY, 4.0])).build(cx))
        .child(
            BarChart::new("zero", "None", points([0.0; 3]))
                .trace("All")
                .build(cx),
        )
        .child(
            BarChart::new("lying", "Lying", points([0.0, 0.001, 4.0]))
                .horizontal(true)
                .build(cx),
        )
        .child(BarChart::new("empty", "Empty", []).trace("None").build(cx))
        .child(RadialBars::new("rings", "Rings", []).build(cx))
        .child(
            StackedBarChart::new(
                "share",
                "Share",
                [StackedSeries::new("x", Tone::Accent)],
                [
                    StackedBar::new("none", [0.0]),
                    StackedBar::new("some", [2.0]),
                ],
            )
            .layout(BarLayout::Share)
            .build(cx),
        )
}

#[test]
fn values_that_cannot_be_drawn_take_no_room_and_small_ones_still_show() {
    let mut rt = runtime((), odd);
    assert_eq!(rect(&mut rt, "nan:b0").h, 0.0);
    assert_eq!(rect(&mut rt, "nan:b1").h, 0.0);
    assert!(rect(&mut rt, "nan:b2").h > 40.0);
    assert_eq!(rect(&mut rt, "zero:b1").h, 0.0);
    assert_eq!(rect(&mut rt, "lying:b0").w, 0.0);
    assert!(rect(&mut rt, "lying:b1").w >= 3.0);
    assert_eq!(rect(&mut rt, "share:sb0:b0").h, 0.0);
    assert!(rect(&mut rt, "share:sb1:b0").h > 40.0);
}

#[derive(Default)]
struct Read {
    over: Option<usize>,
    picked: Option<usize>,
}

fn traced(s: &Read, cx: &Cx) -> El<Read> {
    col().w(600.0).child(
        BarChart::new(
            "t",
            "Sales",
            [
                BarPoint::new("Jan", 20.0),
                BarPoint::new("Feb", 80.0),
                BarPoint::new("Mar", 50.0),
            ],
        )
        .trace("Revenue")
        .active(s.over.or(s.picked))
        .on_hover(|s: &mut Read, _, i| s.over = i)
        .on_select(|s: &mut Read, _, i| s.picked = Some(i))
        .build(cx),
    )
}

/// How far the line is from the top of this bar.
fn off(rt: &mut Runtime<Read>, bar: &str) -> f32 {
    let (line, bar) = (rect(rt, "t:trace"), rect(rt, bar));
    (line.y + line.h * 0.5 - bar.y).abs()
}

#[test]
fn the_line_runs_from_the_bar_under_the_pointer_and_from_the_largest_without_one() {
    let mut rt = runtime(Read::default(), traced);
    assert!(off(&mut rt, "t:b1") < 1.0);
    let plot = rect(&mut rt, "t");
    let slot = rect(&mut rt, "t:col0");
    rt.pointer_move(slot.x + slot.w * 0.5, slot.y + 4.0);
    rt.advance(2.0);
    assert_eq!(rt.state().over, Some(0));
    assert!(off(&mut rt, "t:b0") < 1.0);
    // Reading another bar moves nothing else.
    let now = rect(&mut rt, "t");
    assert!(close(plot.h, now.h) && close(rect(&mut rt, "t:col0").x, slot.x));
    // The bars are as far from the value at the axis as from the other end of the plot.
    let value = rect(&mut rt, "t:trace:value");
    let (first, last) = (rect(&mut rt, "t:col0"), rect(&mut rt, "t:col2"));
    let line = rect(&mut rt, "t:trace");
    let before = first.x - (value.x + value.w);
    let after = line.x + line.w - (last.x + last.w);
    assert!(before > 0.0 && close(before, after), "{before} {after}");
    rt.pointer_leave();
    rt.advance(2.0);
    assert_eq!(rt.state().over, None);
    assert!(off(&mut rt, "t:b1") < 1.0);
}

#[test]
fn the_arrows_walk_the_bars_that_can_be_selected() {
    let mut rt = runtime(Read::default(), traced);
    let first = node(&mut rt, "t:col0");
    assert_eq!(first["role"], "button");
    assert_eq!(first["name"], "Jan");
    assert_eq!(first["value"], "20");
    assert!(rt.focus("t:col0"));
    key(&mut rt, "ArrowRight");
    rt.advance(1.0);
    assert_eq!(focused(&rt), "t:col1");
    key(&mut rt, "End");
    rt.advance(1.0);
    assert_eq!(focused(&rt), "t:col2");
    key(&mut rt, "Enter");
    rt.advance(1.0);
    assert_eq!(rt.state().picked, Some(2));
}

#[derive(Default)]
struct Rings {
    lit: Option<usize>,
    hidden: BTreeSet<usize>,
}

fn rings(s: &Rings, cx: &Cx) -> El<Rings> {
    col().w(600.0).child(
        RadialBars::new(
            "r",
            "Visitors",
            [
                RadialItem::new("a", 10.0),
                RadialItem::new("b", 8.0),
                RadialItem::new("c", 6.0),
            ],
        )
        .active(s.lit)
        .hidden(s.hidden.iter().copied())
        .on_toggle(|s: &mut Rings, _, i| {
            s.hidden.insert(i);
        })
        .on_hover(|s: &mut Rings, _, i| s.lit = i)
        .build(cx),
    )
}

#[test]
fn a_ring_lights_under_the_pointer_and_the_keys_step_over_a_hidden_one() {
    let mut rt = runtime(Rings::default(), rings);
    let r = rect(&mut rt, "r:rings");
    let (x, mid) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    rt.pointer_move(x, r.y + 3.0);
    rt.advance(1.0);
    assert_eq!(rt.state().lit, Some(0));
    rt.pointer_move(x, mid);
    rt.advance(1.0);
    assert_eq!(rt.state().lit, None);
    rt.pointer_leave();
    assert!(rt.press_key("r:legend:1"));
    rt.advance(1.0);
    assert!(rt.rect_of("r:ring:1").is_none());
    assert!(rt.focus("r:rings"));
    key(&mut rt, "Home");
    rt.advance(1.0);
    assert_eq!(rt.state().lit, Some(0));
    key(&mut rt, "ArrowRight");
    rt.advance(1.0);
    assert_eq!(rt.state().lit, Some(2));
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert_eq!(rt.state().lit, None);
}

fn quarter(day: &Option<DateValue>, cx: &Cx) -> El<Option<DateValue>> {
    let span = DateRange::new(DateValue::new(2025, 12, 20), DateValue::new(2026, 1, 10));
    col().w(600.0).child(
        YearInDays::new("y", "Days", 2026, &CalendarLabels::default())
            .span(span)
            .selected(*day)
            .on_change(|s: &mut Option<DateValue>, _, d| *s = Some(d))
            .build(cx),
    )
}

#[test]
fn a_span_over_the_new_year_shows_its_days_only_and_the_keys_stay_in_it() {
    let mut rt = runtime(None, quarter);
    assert!(rt.rect_of("y:day:2025-12-20").is_some());
    assert!(rt.rect_of("y:day:2026-01-10").is_some());
    assert!(rt.rect_of("y:day:2025-12-19").is_none());
    assert!(rt.rect_of("y:day:2026-01-11").is_none());
    assert!(rt.press_key("y:day:2025-12-31"));
    assert!(rt.focus("y"));
    key(&mut rt, "ArrowDown");
    rt.advance(1.0);
    assert_eq!(*rt.state(), Some(DateValue::new(2026, 1, 1)));
    key(&mut rt, "End");
    key(&mut rt, "ArrowDown");
    rt.advance(1.0);
    assert_eq!(*rt.state(), Some(DateValue::new(2026, 1, 10)));
}
