//! The pages of the kit's `plots`: charts of distributions, flows and parts.

use weft::{Cx, El, col, row};
use weft_kit::{
    BarRace, BeeswarmPlot, BoxPlot, BulletChart, BulletRow, BumpChart, BumpLine, Button,
    ChordChart, ConfusionMatrix, DensityPlot, DotMatrix, DumbbellPlot, DumbbellRow, FlowLink,
    Histogram, MarimekkoChart, MarimekkoColumn, PolarAreaChart, PolarPart, RaceBar, RidgePlot,
    SampleGroup, SankeyChart, ScatterPlot, ScatterPoint, ScatterSeries, StreamChart, StreamSeries,
    SunburstChart, SunburstNode, ViolinPlot,
};

use crate::App;
use crate::doc::{DocPage, Example};

/// The demo models of these pages.
#[derive(Default)]
pub struct State {
    /// The mark a person is on, in the chart of the page.
    active: Option<usize>,
    /// The year of the bar race, from its first.
    year: usize,
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "scatter-plot" => chart(
            s,
            cx,
            "scatter-plot",
            "Two values against each other, with groups, bubbles and a trend line.",
            r#"ScatterPlot::new("rents", "Rent by size of flat", series)
    .trend()
    .axes("m²", "Rent")
    .active(s.active)
    .on_active(|s, _, at| s.active = at)
    .build(cx)"#,
            "Points with a size are bubbles whose area is that value.",
            |at| {
                ScatterPlot::new("scatter-plot-demo", "Rent by size of flat", rents())
                    .trend()
                    .axes("m²", "Rent")
                    .active(at)
                    .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                    .build(cx)
            },
        ),
        "histogram" => chart(
            s,
            cx,
            "histogram",
            "How often values fall in each of a row of equal steps.",
            r#"Histogram::new("answers", "Time to answer", times)
    .bins(24)
    .count_words(|n| format!("{n} answers"))
    .build(cx)"#,
            "rising() adds each bar to the ones before it.",
            |at| {
                Histogram::new(
                    "histogram-demo",
                    "Time to answer",
                    normal(7, 400, 42.0, 11.0),
                )
                .bins(24)
                .count_words(|n| format!("{n} answers"))
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "density-plot" => chart(
            s,
            cx,
            "density-plot",
            "Samples as smooth curves over each other.",
            r#"DensityPlot::new("reading", "Reading time", groups).build(cx)
DensityPlot::new("reading", "Reading time", groups).rising() // the share under each value"#,
            "A press on the legend can hide a group: give it hidden and on_toggle.",
            |at| {
                DensityPlot::new("density-plot-demo", "Reading time", teams())
                    .active(at)
                    .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                    .build(cx)
            },
        ),
        "box-plot" => chart(
            s,
            cx,
            "box-plot",
            "The middle half, the median, the ends and what is far from them.",
            r#"BoxPlot::new("reading", "Reading time", [SampleGroup::new("North", times)])
    .build(cx)"#,
            "five_numbers gives the numbers behind a box.",
            |at| {
                BoxPlot::new("box-plot-demo", "Reading time", teams())
                    .active(at)
                    .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                    .build(cx)
            },
        ),
        "violin-plot" => chart(
            s,
            cx,
            "violin-plot",
            "The shape of each group as a body, with its median.",
            r#"ViolinPlot::new("reading", "Reading time", groups).build(cx)"#,
            "",
            |at| {
                ViolinPlot::new("violin-plot-demo", "Reading time", teams())
                    .active(at)
                    .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                    .build(cx)
            },
        ),
        "beeswarm-plot" => chart(
            s,
            cx,
            "beeswarm-plot",
            "Every value as a dot of its own.",
            r#"BeeswarmPlot::new("reading", "Reading time", groups).dot(6.0).build(cx)"#,
            "",
            |at| {
                BeeswarmPlot::new("beeswarm-plot-demo", "Reading time", teams())
                    .dot(6.0)
                    .active(at)
                    .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                    .build(cx)
            },
        ),
        "ridge-plot" => chart(
            s,
            cx,
            "ridge-plot",
            "Many distributions in overlapping rows.",
            r#"RidgePlot::new("temps", "Temperature by month", months)
    .overlap(1.7) // rows a hill may reach over
    .build(cx)"#,
            "",
            |at| {
                RidgePlot::new("ridge-plot-demo", "Temperature by month", months())
                    .active(at)
                    .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                    .build(cx)
            },
        ),
        "dumbbell-plot" => chart(
            s,
            cx,
            "dumbbell-plot",
            "From one value to another for each thing.",
            r#"DumbbellPlot::new("cycle", "Share who cycle", ("2015", "2025"), [
    DumbbellRow::new("Harbour", 12.0, 31.0),
])
.build(cx)"#,
            "",
            |at| {
                DumbbellPlot::new(
                    "dumbbell-plot-demo",
                    "Share who cycle",
                    ("2015", "2025"),
                    [
                        DumbbellRow::new("Harbour", 12.0, 31.0),
                        DumbbellRow::new("Old town", 22.0, 38.0),
                        DumbbellRow::new("Hillside", 9.0, 14.0),
                        DumbbellRow::new("Station", 27.0, 21.0),
                        DumbbellRow::new("Riverside", 16.0, 35.0),
                    ],
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "bullet-chart" => chart(
            s,
            cx,
            "bullet-chart",
            "Measures against their goals.",
            r#"BulletChart::new("quarter", "This quarter", [
    BulletRow::new("Revenue", 274.0, 250.0).grades([150.0, 225.0, 300.0]),
])
.build(cx)"#,
            "",
            |at| {
                BulletChart::new(
                    "bullet-chart-demo",
                    "This quarter",
                    [
                        BulletRow::new("Revenue", 274.0, 250.0).grades([150.0, 225.0, 300.0]),
                        BulletRow::new("New clients", 38.0, 45.0).grades([20.0, 35.0, 50.0]),
                        BulletRow::new("Satisfaction", 4.6, 4.5).grades([3.5, 4.25, 5.0]),
                    ],
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "bump-chart" => chart(
            s,
            cx,
            "bump-chart",
            "How an order changes over time.",
            r#"BumpChart::new("borrowed", "Most borrowed", ["2024", "2025"], [
    BumpLine::new("Novels", [Some(2), Some(1)]),
])
.build(cx)"#,
            "A time with no place leaves a gap in the line.",
            |at| {
                BumpChart::new(
                    "bump-chart-demo",
                    "Most borrowed",
                    ["2021", "2022", "2023", "2024", "2025"],
                    [
                        BumpLine::new("Novels", [1, 1, 2, 2, 1].map(Some)),
                        BumpLine::new("Travel", [4, 3, 1, 1, 2].map(Some)),
                        BumpLine::new("Cooking", [2, 2, 3, 4, 4].map(Some)),
                        BumpLine::new("History", [3, 4, 4, 3, 3].map(Some)),
                    ],
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "stream-chart" => chart(
            s,
            cx,
            "stream-chart",
            "How a whole and its parts swell and shrink.",
            r#"StreamChart::new("music", "Hours of music", months, [
    StreamSeries::new("Jazz", hours),
])
.build(cx)"#,
            "",
            |at| {
                StreamChart::new(
                    "stream-chart-demo",
                    "Hours of music",
                    [
                        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct",
                        "Nov", "Dec",
                    ],
                    streams(),
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "marimekko-chart" => chart(
            s,
            cx,
            "marimekko-chart",
            "Shares of shares, true in area.",
            r#"MarimekkoChart::new("trips", "Trips by way and area", ["Train", "Bus"], [
    MarimekkoColumn::new("Centre", [340.0, 210.0]),
])
.build(cx)"#,
            "",
            |at| {
                MarimekkoChart::new(
                    "marimekko-chart-demo",
                    "Trips by way and area",
                    ["Train", "Bus", "Bicycle", "Car"],
                    [
                        MarimekkoColumn::new("Centre", [340.0, 210.0, 260.0, 90.0]),
                        MarimekkoColumn::new("Inner", [220.0, 180.0, 120.0, 160.0]),
                        MarimekkoColumn::new("Outer", [90.0, 110.0, 30.0, 210.0]),
                        MarimekkoColumn::new("Rural", [15.0, 25.0, 10.0, 130.0]),
                    ],
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "sankey-chart" => chart(
            s,
            cx,
            "sankey-chart",
            "What flows from where to where.",
            r#"SankeyChart::new("budget", "Where the budget goes",
    ["Taxes", "Budget", "Schools"],
    [FlowLink::new(0, 1, 62.0), FlowLink::new(1, 2, 41.0)],
)
.build(cx)"#,
            "Columns come from the links; a circle of links is drawn without an end.",
            |at| {
                SankeyChart::new(
                    "sankey-chart-demo",
                    "Where the budget goes",
                    [
                        "Taxes",
                        "Fees",
                        "Grants",
                        "Budget",
                        "Schools",
                        "Roads",
                        "Parks",
                        "Savings",
                        "Repairs",
                        "New lines",
                    ],
                    [
                        FlowLink::new(0, 3, 62.0),
                        FlowLink::new(1, 3, 21.0),
                        FlowLink::new(2, 3, 14.0),
                        FlowLink::new(3, 4, 41.0),
                        FlowLink::new(3, 5, 30.0),
                        FlowLink::new(3, 6, 12.0),
                        FlowLink::new(3, 7, 14.0),
                        FlowLink::new(5, 8, 18.0),
                        FlowLink::new(5, 9, 12.0),
                    ],
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "chord-chart" => chart(
            s,
            cx,
            "chord-chart",
            "What groups give each other.",
            r#"ChordChart::new("moves", "Moves between offices", offices, [
    vec![0.0, 14.0, 22.0], // what the first gives to each
    vec![9.0, 0.0, 12.0],
    vec![18.0, 7.0, 0.0],
])
.build(cx)"#,
            "",
            |at| {
                ChordChart::new(
                    "chord-chart-demo",
                    "Moves between offices",
                    ["Lisbon", "Oslo", "Hanoi", "Quito"],
                    [
                        vec![0.0, 14.0, 22.0, 6.0],
                        vec![9.0, 0.0, 12.0, 4.0],
                        vec![18.0, 7.0, 0.0, 11.0],
                        vec![5.0, 3.0, 16.0, 0.0],
                    ],
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "sunburst-chart" => chart(
            s,
            cx,
            "sunburst-chart",
            "Parts within parts, as rings.",
            r#"SunburstChart::new("disk", "Disk", [
    SunburstNode::of("Media", [
        SunburstNode::new("Photos", 84.0),
        SunburstNode::new("Video", 120.0),
    ]),
])
.build(cx)"#,
            "",
            |at| {
                SunburstChart::new("sunburst-chart-demo", "Disk", disk())
                    .active(at)
                    .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                    .build(cx)
            },
        ),
        "polar-area-chart" => chart(
            s,
            cx,
            "polar-area-chart",
            "Amounts that belong round a clock.",
            r#"PolarAreaChart::new("rain", "Rain by month", [PolarPart::new("Jan", 81.0)])
    .build(cx)"#,
            "",
            |at| {
                PolarAreaChart::new(
                    "polar-area-chart-demo",
                    "Rain by month",
                    [
                        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct",
                        "Nov", "Dec",
                    ]
                    .into_iter()
                    .zip([
                        81.0, 64.0, 58.0, 49.0, 52.0, 43.0, 38.0, 46.0, 71.0, 96.0, 104.0, 92.0,
                    ])
                    .map(|(n, v)| PolarPart::new(n, v)),
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "confusion-matrix" => chart(
            s,
            cx,
            "confusion-matrix",
            "What it was against what was said.",
            r#"ConfusionMatrix::new("leaves", "Leaves", ["Oak", "Ash"], [
    vec![92.0, 8.0], // oaks that were called oak, ash
    vec![6.0, 94.0],
])
.shares()
.build(cx)"#,
            "Under it: predicted. Beside it: actual.",
            |at| {
                ConfusionMatrix::new(
                    "confusion-matrix-demo",
                    "Leaves, named by the model",
                    ["Oak", "Ash", "Birch", "Maple"],
                    [
                        vec![92.0, 3.0, 1.0, 4.0],
                        vec![6.0, 81.0, 9.0, 4.0],
                        vec![0.0, 11.0, 88.0, 1.0],
                        vec![7.0, 2.0, 3.0, 88.0],
                    ],
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "dot-matrix" => chart(
            s,
            cx,
            "dot-matrix",
            "Parts of a hundred as dots to count.",
            r#"DotMatrix::new("commute", "How people come to work", [("Train", 46.0), ("Car", 12.0)])
    .dots(20, 5)
    .build(cx)"#,
            "The dots always add up to the whole.",
            |at| {
                DotMatrix::new(
                    "dot-matrix-demo",
                    "How people come to work",
                    [
                        ("Train", 46.0),
                        ("Bicycle", 27.0),
                        ("On foot", 15.0),
                        ("Car", 12.0),
                    ],
                )
                .active(at)
                .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                .build(cx)
            },
        ),
        "bar-race" => bar_race(s, cx),
        _ => return None,
    })
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

/// The page of one chart: the chart, walked with the pointer or the arrow keys.
fn chart(
    s: &App,
    cx: &Cx,
    id: &'static str,
    says: &'static str,
    code: &'static str,
    note: &'static str,
    draw: impl FnOnce(Option<usize>) -> El<App>,
) -> El<App> {
    let mut example = Example::new(
        id,
        "Point at it, or walk it with the arrow keys",
        draw(s.library.plots.active),
    )
    .description(says)
    .code(code);
    if !note.is_empty() {
        example = example.note(note);
    }
    DocPage::of(id).example(example).build(s, cx)
}

/// `n` made-up measurements round `middle`, the same every time.
fn normal(seed: u32, n: usize, middle: f64, spread: f64) -> Vec<f64> {
    let mut x = seed.wrapping_mul(2_654_435_761) | 1;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        f64::from(x) / f64::from(u32::MAX)
    };
    (0..n)
        .map(|_| {
            let sum: f64 = (0..6).map(|_| next()).sum();
            ((middle + (sum - 3.0) * 1.41 * spread) * 10.0).round() / 10.0
        })
        .collect()
}

fn teams() -> Vec<SampleGroup> {
    let two = |a: Vec<f64>, b: Vec<f64>| a.into_iter().chain(b);
    vec![
        SampleGroup::new("North", normal(3, 90, 34.0, 6.0)),
        SampleGroup::new(
            "East",
            two(normal(5, 50, 28.0, 4.0), normal(9, 45, 47.0, 5.0)),
        ),
        SampleGroup::new(
            "South",
            two(normal(11, 80, 41.0, 4.5), vec![66.0, 69.5, 12.0]),
        ),
        SampleGroup::new("West", normal(13, 90, 52.0, 8.0)),
    ]
}

fn months() -> Vec<SampleGroup> {
    [
        ("January", 1.0, 3.5),
        ("March", 6.0, 3.0),
        ("May", 14.0, 3.5),
        ("July", 21.0, 2.5),
        ("September", 15.0, 3.0),
        ("November", 6.5, 4.0),
    ]
    .into_iter()
    .zip(17..)
    .map(|((name, middle, spread), seed)| SampleGroup::new(name, normal(seed, 120, middle, spread)))
    .collect()
}

fn rents() -> Vec<ScatterSeries> {
    [("Centre", 21.0, 380.0, 23), ("Suburbs", 12.0, 260.0, 31)]
        .into_iter()
        .map(|(name, per, base, seed)| {
            let sizes = normal(seed, 26, 72.0, 22.0);
            let off = normal(seed + 1, 26, 0.0, 110.0);
            let points = sizes.iter().zip(off).enumerate().map(|(i, (m, off))| {
                let p = ScatterPoint::new(
                    format!("{name} {}", i + 1),
                    *m,
                    (base + per * m + off).round(),
                );
                if i % 5 == 0 { p.size(m * 3.0) } else { p }
            });
            ScatterSeries::new(name, points)
        })
        .collect()
}

fn streams() -> Vec<StreamSeries> {
    [
        ("Jazz", 0.0, 9.0),
        ("Folk", 1.7, 7.0),
        ("Choral", 3.1, 5.0),
        ("Electronic", 4.4, 10.0),
    ]
    .into_iter()
    .map(|(name, phase, much)| {
        StreamSeries::new(
            name,
            (0..12).map(move |m| (much * (1.2 + (f64::from(m) * 0.7 + phase).sin())).round()),
        )
    })
    .collect()
}

fn disk() -> Vec<SunburstNode> {
    let leaf = SunburstNode::new;
    vec![
        SunburstNode::of(
            "Media",
            [
                SunburstNode::of("Photos", [leaf("2024", 38.0), leaf("2025", 46.0)]),
                SunburstNode::of("Video", [leaf("Trips", 71.0), leaf("Talks", 32.0)]),
                leaf("Music", 27.0),
            ],
        ),
        SunburstNode::of(
            "Work",
            [
                SunburstNode::of("Maps", [leaf("Tiles", 41.0), leaf("Drafts", 13.0)]),
                leaf("Letters", 9.0),
                leaf("Scans", 24.0),
            ],
        ),
        SunburstNode::of("System", [leaf("Apps", 33.0), leaf("Cache", 18.0)]),
    ]
}

fn bar_race(s: &App, cx: &Cx) -> El<App> {
    const YEARS: usize = 6;
    let t = cx.theme();
    let year = s.library.plots.year;
    let bars = [
        ("Port", 40.0, 6.0),
        ("Airport", 12.0, 15.0),
        ("Station", 55.0, -1.0),
        ("Bridge", 30.0, 9.0),
        ("Tunnel", 22.0, 2.0),
        ("Ferry", 48.0, -5.0),
        ("Cable car", 6.0, 12.0),
    ]
    .into_iter()
    .map(|(name, start, more)| RaceBar::new(name, start + more * year as f64));
    DocPage::of("bar-race")
        .example(
            Example::new(
                "bar-race",
                "One moment after another",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(
                        BarRace::new("bar-race-demo", "Passengers a day", bars)
                            .top(6)
                            .moment((2020 + year).to_string())
                            .active(s.library.plots.active)
                            .on_active(|s: &mut App, _, at| s.library.plots.active = at)
                            .build(cx),
                    )
                    .child(
                        row().child(
                            Button::new("bar-race-next", "Next year")
                                .on_press(|s: &mut App, _| {
                                    let p = &mut s.library.plots;
                                    p.year = (p.year + 1) % YEARS;
                                })
                                .build(cx),
                        ),
                    ),
            )
            .description("Give it the bars of the next moment; each grows and moves to its place.")
            .code(
                r#"BarRace::new("race", "Passengers a day", bars_of(s.year))
    .top(6)
    .moment(s.year.to_string())
    .build(cx)"#,
            )
            .note("Bars keep their colour, which comes from their order in the list."),
        )
        .build(s, cx)
}
