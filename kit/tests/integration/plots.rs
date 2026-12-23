//! The parts of `plots`: what a person sees and can do with them.

use weft::{Cx, El, KeyEvent, Runtime, col};
use weft_kit::{
    BarRace, BeeswarmPlot, BoxPlot, BulletChart, BulletRow, BumpChart, BumpLine, ChordChart,
    ConfusionMatrix, DensityPlot, DotMatrix, DumbbellPlot, DumbbellRow, FlowLink, Histogram,
    MarimekkoChart, MarimekkoColumn, PolarAreaChart, PolarPart, RaceBar, RidgePlot, SampleGroup,
    SankeyChart, ScatterPlot, ScatterPoint, ScatterSeries, StreamChart, StreamSeries,
    SunburstChart, SunburstNode, ViolinPlot,
};

struct Ui {
    at: Option<usize>,
    race: [f64; 3],
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .w(500.0)
        .child(
            BoxPlot::new(
                "box",
                "Waiting",
                [
                    SampleGroup::new("Mon", [1.0, 2.0, 3.0]),
                    SampleGroup::new("Tue", [4.0, 5.0, 6.0]),
                ],
            )
            .active(s.at)
            .on_active(|s: &mut Ui, _, at| s.at = at)
            .build(cx),
        )
        .child(
            BarRace::new(
                "race",
                "Race",
                ["a", "b", "c"]
                    .into_iter()
                    .zip(s.race)
                    .map(|(n, v)| RaceBar::new(n, v)),
            )
            .build(cx),
        )
}

fn app() -> Runtime<Ui> {
    let ui = Ui {
        at: None,
        race: [3.0, 2.0, 1.0],
    };
    Runtime::new(ui, view, (500.0, 700.0), 1.0, false)
}

#[test]
fn the_arrow_keys_walk_the_marks_and_the_name_says_where() {
    let mut rt = app();
    rt.focus("box:plot");
    rt.key_down(&KeyEvent::new("ArrowRight"));
    assert_eq!(rt.state().at, Some(0));
    rt.key_down(&KeyEvent::new("ArrowRight"));
    assert_eq!(rt.state().at, Some(1));
    let plot = crate::common::node(&mut rt, "box:plot");
    assert_eq!(plot["name"], "Waiting: Tue, 5 (4–6)");
    rt.key_down(&KeyEvent::new("Escape"));
    assert_eq!(rt.state().at, None);
}

#[test]
fn a_bar_moves_to_the_place_of_its_value() {
    let mut rt = app();
    let (a, c) = (
        rt.rect_of("race:bar:a").unwrap(),
        rt.rect_of("race:bar:c").unwrap(),
    );
    assert!(a.y < c.y);
    rt.update(|s, _| s.race = [1.0, 2.0, 3.0]);
    rt.advance(2.0);
    let (a, c) = (
        rt.rect_of("race:bar:a").unwrap(),
        rt.rect_of("race:bar:c").unwrap(),
    );
    assert!(c.y < a.y);
}

/// Every chart with nothing, with what is not a number, and with one value.
#[test]
fn no_values_and_odd_values_are_drawn_without_harm() {
    fn view(v: &[f64; 2], cx: &Cx) -> El<[f64; 2]> {
        let v = *v;
        let some = |n: usize| (0..n).map(move |i| v[i % 2]);
        let mut out = col().w(400.0);
        for n in [0, 1, 3] {
            let k = |s: &str| format!("{s}{n}");
            let groups = || (0..n).map(|_| SampleGroup::new("g", some(n)));
            out = out
                .child(Histogram::new(k("h"), "x", some(n)).rising().build(cx))
                .child(DensityPlot::new(k("d"), "x", groups()).build(cx))
                .child(DensityPlot::new(k("e"), "x", groups()).rising().build(cx))
                .child(BoxPlot::new(k("b"), "x", groups()).build(cx))
                .child(ViolinPlot::new(k("v"), "x", groups()).build(cx))
                .child(BeeswarmPlot::new(k("w"), "x", groups()).build(cx))
                .child(RidgePlot::new(k("r"), "x", groups()).build(cx))
                .child(
                    ScatterPlot::new(
                        k("s"),
                        "x",
                        [ScatterSeries::new(
                            "s",
                            some(n).map(|v| ScatterPoint::new("p", v, v).size(v)),
                        )],
                    )
                    .trend()
                    .build(cx),
                )
                .child(
                    DumbbellPlot::new(
                        k("u"),
                        "x",
                        ("a", "b"),
                        some(n).map(|v| DumbbellRow::new("r", v, -v)),
                    )
                    .build(cx),
                )
                .child(
                    BulletChart::new(
                        k("l"),
                        "x",
                        some(n).map(|v| BulletRow::new("r", v, v).grades([v, 1.0])),
                    )
                    .build(cx),
                )
                .child(
                    BumpChart::new(
                        k("m"),
                        "x",
                        ["t"; 2],
                        (0..n).map(|_| BumpLine::new("l", [None, Some(0), Some(u32::MAX)])),
                    )
                    .build(cx),
                )
                .child(
                    StreamChart::new(
                        k("t"),
                        "x",
                        ["t"],
                        (0..n).map(|i| StreamSeries::new("s", some(i))),
                    )
                    .build(cx),
                )
                .child(
                    MarimekkoChart::new(
                        k("k"),
                        "x",
                        ["p"],
                        (0..n).map(|_| MarimekkoColumn::new("c", some(3))),
                    )
                    .build(cx),
                )
                .child(
                    SankeyChart::new(
                        k("y"),
                        "x",
                        ["a", "b"],
                        some(n)
                            .enumerate()
                            .map(|(i, v)| FlowLink::new(i, 1 - i % 2, v)),
                    )
                    .build(cx),
                )
                .child(
                    ChordChart::new(k("c"), "x", vec!["g"; n], (0..n).map(|_| some(n).collect()))
                        .build(cx),
                )
                .child(
                    SunburstChart::new(k("z"), "x", some(n).map(|v| SunburstNode::new("n", v)))
                        .build(cx),
                )
                .child(
                    PolarAreaChart::new(k("p"), "x", some(n).map(|v| PolarPart::new("p", v)))
                        .build(cx),
                )
                .child(
                    ConfusionMatrix::new(k("f"), "x", vec!["c"; n], [some(n).collect::<Vec<_>>()])
                        .build(cx),
                )
                .child(BarRace::new(k("a"), "x", some(n).map(|v| RaceBar::new("b", v))).build(cx))
                .child(DotMatrix::new(k("o"), "x", some(n).map(|v| ("p", v))).build(cx));
        }
        out
    }
    for v in [
        [f64::NAN, 1.0],
        [f64::INFINITY, f64::NEG_INFINITY],
        [0.0, 0.0],
        [-3.0, 1e300],
    ] {
        let mut rt = Runtime::new(v, view, (400.0, 4000.0), 1.0, false);
        rt.frame();
    }
}
