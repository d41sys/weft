//! LineChart at run time: the legend as the readout and the readout card, the lit series, the
//! legend's toggle, lines that morph, the states' height, the zoom by brush, navigator and
//! keys, a year of hourly samples, and a right-to-left window.

use crate::common;

use std::collections::BTreeSet;

use common::{key, node, rect};
use serde_json::Value;
use weft::{Color, Cx, Direction, El, Mods, Runtime, Seg, col};
use weft_gfx::{Cmd, Paint};
use weft_kit::{ChartZoom, LineChart, LineSeries, TimeAxis};

/// The series' colours, told apart in the display list.
fn colors() -> [Color; 3] {
    [
        Color::rgba8(200, 30, 30, 255),
        Color::rgba8(30, 160, 60, 255),
        Color::rgba8(30, 60, 200, 255),
    ]
}

#[derive(Default)]
struct Energy {
    hover: Option<usize>,
    hidden: BTreeSet<usize>,
    lit: Option<usize>,
    zoom: ChartZoom,
    picked: Option<usize>,
    samples: usize,
    card: bool,
    loading: bool,
    stepped: bool,
    bars: bool,
    /// No select: the samples are only read by the pointer and the keys.
    hover_only: bool,
    /// Gridlines down from the x ticks as well as across.
    grid_x: bool,
}

/// Load and solar in kW and a charge in % on the end axis, hour by hour from midnight.
fn chart(s: &Energy, cx: &Cx) -> El<Energy> {
    let n = s.samples.max(2);
    let load = (0..n).map(|i| 100.0 + (i % 24) as f64 * 2.5);
    let solar = (0..n).map(|i| ((i % 24) as f64 - 6.0).max(0.0) * 10.0);
    let charge = (0..n).map(|i| 20.0 + (i % 24) as f64 * 3.0);
    let chart = LineChart::new(
        "ec",
        "Energy",
        [
            LineSeries::new("Load", load).color(colors()[0]).unit("kW"),
            LineSeries::new("Solar", solar)
                .color(colors()[1])
                .unit("kW")
                .bars(s.bars),
            LineSeries::new("Charge", charge)
                .color(colors()[2])
                .unit("%")
                .end_axis(true),
        ],
    )
    .time_axis(TimeAxis::new(20_454 * 86_400, 3600))
    .height(300.0)
    .stepped(s.stepped)
    .tooltip(s.card)
    .loading(s.loading, "Loading")
    .hidden(s.hidden.iter().copied())
    .on_toggle(|s: &mut Energy, _, i| weft_kit::toggle_hidden(&mut s.hidden, i))
    .emphasis(s.lit)
    .on_emphasis(|s: &mut Energy, _, i| s.lit = i)
    .zoom(&s.zoom, |s: &mut Energy| &mut s.zoom, "Hours shown")
    .active(s.hover)
    .on_hover(|s: &mut Energy, _, i| s.hover = i);
    let chart = if s.grid_x {
        chart.data_theme(weft_kit::DataTheme::new().grid(weft_kit::GridLines::Both))
    } else {
        chart
    };
    let chart = if s.hover_only {
        chart
    } else {
        chart.on_select(|s: &mut Energy, _, i| s.picked = Some(i))
    };
    col().size(900.0, 600.0).child(chart.build(cx))
}

fn runtime(samples: usize) -> Runtime<Energy> {
    runtime_with(Energy {
        samples,
        ..Energy::default()
    })
}

/// The chart with the readout card beside the crosshair.
fn with_card(samples: usize) -> Runtime<Energy> {
    runtime_with(Energy {
        samples,
        card: true,
        ..Energy::default()
    })
}

fn runtime_with(state: Energy) -> Runtime<Energy> {
    let mut rt = Runtime::new(state, chart, (900.0, 600.0), 1.0, false);
    rt.frame();
    rt
}

/// The node with `key` in the runtime's tree.
fn find(n: &Value, key: &str) -> Option<Value> {
    if n["key"] == key {
        return Some(n.clone());
    }
    n["children"].as_array()?.iter().find_map(|c| find(c, key))
}

/// Every key in the tree that starts with `prefix`.
fn keys(n: &Value, prefix: &str, out: &mut Vec<String>) {
    if let Some(k) = n["key"].as_str()
        && k.starts_with(prefix)
    {
        out.push(k.to_string());
    }
    for c in n["children"].as_array().into_iter().flatten() {
        keys(c, prefix, out);
    }
}

/// Every text under the node.
fn texts(n: &Value, out: &mut Vec<String>) {
    if let Some(t) = n["text"].as_str() {
        out.push(t.to_string());
    }
    for c in n["children"].as_array().into_iter().flatten() {
        texts(c, out);
    }
}

/// What tools hear the node with `key` called.
fn label_of(rt: &mut Runtime<Energy>, key: &str) -> Option<String> {
    find(&rt.tree(), key)?["label"].as_str().map(str::to_string)
}

fn text_of(rt: &mut Runtime<Energy>, key: &str) -> Option<String> {
    let mut out = Vec::new();
    texts(&find(&rt.tree(), key)?, &mut out);
    Some(out.concat())
}

/// The pointer rests on the middle of the element with `key`.
fn point_at(rt: &mut Runtime<Energy>, key: &str) {
    let r = rect(rt, key);
    rt.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.frame();
}

/// The pointer rests over sample `i` of the samples `from..=to` the plot shows, on the strip
/// the pointer is read on, mirrored right to left.
fn point_at_sample(rt: &mut Runtime<Energy>, i: usize, (from, to): (usize, usize), rtl: bool) {
    let r = rect(rt, "ec:hits");
    let f = (i - from) as f32 / (to - from) as f32;
    let f = if rtl { 1.0 - f } else { f };
    rt.pointer_move(r.x + r.w * f, r.y + r.h / 2.0);
    rt.frame();
}

/// The strokes drawn in `color`, solid (the navigator draws its lines lighter): how strongly
/// each shows (under every layer it is in) and how many pieces its path has.
fn strokes(rt: &mut Runtime<Energy>, color: Color) -> Vec<(f32, usize)> {
    let mut layers = vec![1.0f32];
    let mut out = Vec::new();
    for cmd in &rt.frame().cmds {
        match cmd {
            Cmd::PushLayer(l) => layers.push(layers.last().unwrap() * l.opacity),
            Cmd::PopLayer => {
                layers.pop();
            }
            Cmd::Path {
                path,
                stroke: Some(st),
                ..
            } => {
                if let Paint::Solid(c) = st.paint
                    && (c.r - color.r).abs() < 1e-3
                    && (c.g - color.g).abs() < 1e-3
                    && (c.b - color.b).abs() < 1e-3
                    && c.a > 0.99
                {
                    out.push((c.a * layers.last().unwrap(), path.segments().len()));
                }
            }
            _ => {}
        }
    }
    out
}

/// The paths filled in `color` at any strength, with that strength.
fn fills(rt: &mut Runtime<Energy>, color: Color) -> Vec<(f32, weft::Path)> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|cmd| match cmd {
            Cmd::Path {
                path,
                fill: Some(f),
                ..
            } => match f.paint {
                Paint::Solid(c) if c.with_alpha(1.0) == color.with_alpha(1.0) => {
                    Some((c.a, (**path).clone()))
                }
                // A fading fill counts by its strong end.
                Paint::Linear { ref stops, .. }
                    if stops[0].color.with_alpha(1.0) == color.with_alpha(1.0) =>
                {
                    Some((stops[0].color.a, (**path).clone()))
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The path of the solid line drawn in `color`.
fn line_path(rt: &mut Runtime<Energy>, color: Color) -> weft::Path {
    rt.frame()
        .cmds
        .iter()
        .find_map(|cmd| match cmd {
            Cmd::Path {
                path,
                stroke: Some(st),
                ..
            } => match st.paint {
                Paint::Solid(c) if c == color => Some((**path).clone()),
                _ => None,
            },
            _ => None,
        })
        .expect("the line is drawn")
}

#[test]
fn the_legend_reads_out_the_hovered_values_under_a_time_badge() {
    let mut rt = runtime(48);
    // Idle, the legend holds a dash in each value's place.
    assert_eq!(label_of(&mut rt, "ec:legend:0:value"), None);
    let idle = text_of(&mut rt, "ec:legend:0").unwrap();
    assert!(idle.contains('—'), "{idle}");
    assert!(rt.rect_of("ec:badge").is_none());
    point_at(&mut rt, "ec:hit:7");
    assert_eq!(rt.state().hover, Some(7));
    assert_eq!(
        label_of(&mut rt, "ec:legend:0:value").as_deref(),
        Some("117.5")
    );
    assert_eq!(
        label_of(&mut rt, "ec:legend:1:value").as_deref(),
        Some("10")
    );
    assert_eq!(
        label_of(&mut rt, "ec:legend:2:value").as_deref(),
        Some("41")
    );
    let badge = text_of(&mut rt, "ec:badge").unwrap();
    assert!(badge.ends_with("07:00"), "{badge}");
    // No card: the legend is the readout.
    assert!(rt.rect_of("ec:tip").is_none());
    // The badge sits under the plot.
    let (plot, badge) = (rect(&mut rt, "ec:plot"), rect(&mut rt, "ec:badge"));
    assert!(badge.y >= plot.y + plot.h, "{badge:?} under {plot:?}");
}

#[test]
fn a_focused_legend_entry_lights_its_series() {
    let mut rt = runtime(48);
    assert!(rt.focus("ec:legend:2"));
    rt.frame();
    assert_eq!(rt.state().lit, Some(2));
    assert!(rt.focus("ec:hits"));
    rt.frame();
    assert_eq!(rt.state().lit, None);
}

#[test]
fn a_line_morphs_to_new_values() {
    let mut rt = runtime(48);
    rt.advance(1.0);
    let before = line_path(&mut rt, colors()[0]);
    // Hiding the solar rescales the first axis, which moves the load line.
    assert!(rt.press_key("ec:legend:1"));
    rt.frame();
    rt.advance(0.08);
    let mid = line_path(&mut rt, colors()[0]);
    rt.advance(1.0);
    let after = line_path(&mut rt, colors()[0]);
    assert_ne!(before, after, "the axis moved the line");
    assert_eq!(mid.segments().len(), after.segments().len());
    assert!(
        mid != before && mid != after,
        "part way, it is between the two"
    );
}

#[test]
fn a_state_holds_the_chart_at_its_height() {
    let mut rt = runtime(48);
    let data = rect(&mut rt, "ec");
    rt.update(|s, _| s.loading = true);
    rt.frame();
    assert!(rt.rect_of("ec:status:skeleton").is_some());
    let loading = rect(&mut rt, "ec");
    assert!(
        (loading.h - data.h).abs() < 1.0,
        "{} vs {}",
        loading.h,
        data.h
    );
}

#[test]
fn the_readout_lists_each_shown_series_with_its_value_and_unit() {
    let mut rt = with_card(48);
    point_at(&mut rt, "ec:hit:7");
    assert_eq!(rt.state().hover, Some(7));
    let title = text_of(&mut rt, "ec:tip:title").unwrap();
    assert!(title.ends_with("07:00"), "{title}");
    assert_eq!(text_of(&mut rt, "ec:tip:0").as_deref(), Some("117.5"));
    assert_eq!(text_of(&mut rt, "ec:tip:1").as_deref(), Some("10"));
    assert_eq!(text_of(&mut rt, "ec:tip:2").as_deref(), Some("41"));
    let card = text_of(&mut rt, "ec:tip").unwrap();
    for words in ["Load", "Solar", "Charge", "kW", "%"] {
        assert!(card.contains(words), "{words} in {card}");
    }
    // A hidden series leaves the card.
    assert!(rt.press_key("ec:legend:1"));
    rt.frame();
    assert!(text_of(&mut rt, "ec:tip:1").is_none());
    assert!(text_of(&mut rt, "ec:tip:0").is_some());
    // The pointer leaves, and so does the card.
    rt.pointer_move(-10.0, -10.0);
    rt.frame();
    assert_eq!(rt.state().hover, None);
    rt.advance(1.0);
    assert!(text_of(&mut rt, "ec:tip").is_none());
}

#[test]
fn the_keyboard_steps_the_crosshair_like_the_pointer() {
    let mut rt = with_card(48);
    assert!(rt.focus("ec:hits"));
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().hover, Some(0));
    // Tools hear the sample's time, then each series' value and unit.
    let heard = node(&mut rt, "ec:hits")["value"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        heard.ends_with("Load 100 kW, Solar 0 kW, Charge 20 %"),
        "{heard}"
    );
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().hover, Some(2));
    key(&mut rt, "End");
    assert_eq!(rt.state().hover, Some(47));
    assert_eq!(text_of(&mut rt, "ec:tip:0").as_deref(), Some("157.5"));
    key(&mut rt, "Escape");
    assert_eq!(rt.state().hover, None);
}

#[test]
fn a_legend_entry_lights_its_series_and_fades_the_others() {
    let mut rt = runtime(48);
    let before: Vec<f32> = colors().iter().map(|c| strokes(&mut rt, *c)[0].0).collect();
    assert!(before.iter().all(|a| *a > 0.99), "{before:?}");
    point_at(&mut rt, "ec:legend:1");
    assert_eq!(rt.state().lit, Some(1));
    rt.advance(1.0);
    let lit: Vec<f32> = colors().iter().map(|c| strokes(&mut rt, *c)[0].0).collect();
    assert!(lit[1] > 0.99, "{lit:?}");
    assert!(lit[0] < 0.3 && lit[2] < 0.3, "the others fade: {lit:?}");
    // Off the legend, every series shows again.
    rt.pointer_move(-10.0, -10.0);
    rt.frame();
    assert_eq!(rt.state().lit, None);
    rt.advance(1.0);
    let after: Vec<f32> = colors().iter().map(|c| strokes(&mut rt, *c)[0].0).collect();
    assert!(after.iter().all(|a| *a > 0.99), "{after:?}");
}

#[test]
fn a_legend_entry_hides_its_series_and_its_axis() {
    let mut rt = runtime(48);
    let percents = |rt: &mut Runtime<Energy>| {
        let mut all = Vec::new();
        texts(&rt.tree(), &mut all);
        all.iter().filter(|t| t.as_str() == "%").count()
    };
    let shown = percents(&mut rt);
    assert!(rt.press_key("ec:legend:2"));
    rt.frame();
    assert_eq!(rt.state().hidden, BTreeSet::from([2]));
    assert!(strokes(&mut rt, colors()[2]).is_empty());
    assert_eq!(strokes(&mut rt, colors()[0]).len(), 1);
    // The end axis and its unit went with it.
    assert!(percents(&mut rt) < shown);
    assert!(rt.press_key("ec:legend:2"));
    rt.frame();
    assert!(rt.state().hidden.is_empty());
    assert_eq!(strokes(&mut rt, colors()[2]).len(), 1);
    assert_eq!(percents(&mut rt), shown);
}

#[test]
fn a_brush_across_the_plot_zooms_and_a_double_click_shows_everything() {
    let mut rt = runtime(100);
    let (a, b) = (rect(&mut rt, "ec:hit:20"), rect(&mut rt, "ec:hit:60"));
    let y = a.y + a.h / 2.0;
    rt.pointer_down(a.x + a.w / 2.0, y);
    for step in 1..=8 {
        let x = a.x + a.w / 2.0 + (b.x - a.x) * step as f32 / 8.0;
        rt.pointer_move(x, y);
        rt.frame();
    }
    assert!(
        rt.rect_of("ec:brush").is_some(),
        "the brush shows while dragging"
    );
    rt.pointer_up(b.x + b.w / 2.0, y);
    rt.frame();
    assert_eq!(rt.state().zoom.window(), Some((20, 60)));
    assert_eq!(rt.state().picked, None, "a brush is not a click");
    assert!(rt.rect_of("ec:hit:10").is_none() && rt.rect_of("ec:hit:30").is_some());
    // The axes fit the window: hour 20 is now at the plot's start.
    let plot = rect(&mut rt, "ec:plot");
    assert!((rect(&mut rt, "ec:hit:20").x - plot.x).abs() < 1.0);

    let c = rect(&mut rt, "ec:hit:40");
    rt.press_at_with(c.x + c.w / 2.0, c.y + c.h / 2.0, 2, Mods::default());
    rt.frame();
    assert_eq!(rt.state().zoom.window(), None);
}

#[test]
fn the_navigator_moves_the_window_from_the_keyboard() {
    let mut rt = runtime(101);
    rt.update(|s, _| s.zoom.show(40, 60));
    rt.frame();
    assert!(rt.focus("ec:zoom"));
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().zoom.window(), Some((42, 62)));
    key(&mut rt, "Home");
    assert_eq!(rt.state().zoom.window(), Some((0, 20)));
    key(&mut rt, "Escape");
    assert_eq!(rt.state().zoom.window(), None);
}

#[test]
fn a_year_of_hours_is_drawn_in_buckets_and_whole_when_zoomed() {
    let mut rt = runtime(8760);
    let line = strokes(&mut rt, colors()[0]);
    assert_eq!(line.len(), 1);
    // A day a bucket, through its low and its high: 730 points, not 8,760.
    assert!(line[0].1 <= 800, "{} pieces", line[0].1);
    // The pointer reads a day as its first hour: every day can be pointed at.
    point_at_sample(&mut rt, 2412, (0, 8759), false);
    assert_eq!(rt.state().hover, Some(2400));
    point_at_sample(&mut rt, 23, (0, 8759), false);
    assert_eq!(rt.state().hover, Some(0));

    rt.update(|s, _| s.zoom.show(0, 47));
    let zoomed = strokes(&mut rt, colors()[0]);
    assert!(
        (48..=60).contains(&zoomed[0].1),
        "every sample, one curve piece each: {}",
        zoomed[0].1
    );
}

#[test]
fn right_to_left_the_samples_run_from_the_right() {
    let mut rt = with_card(48);
    rt.set_direction(Direction::Rtl);
    rt.frame();
    let (first, last) = (rect(&mut rt, "ec:hit:0"), rect(&mut rt, "ec:hit:47"));
    assert!(first.x > last.x, "{first:?} {last:?}");
    point_at(&mut rt, "ec:hit:2");
    let plot = rect(&mut rt, "ec:plot");
    let ring = rect(&mut rt, "ec:dot:0:0");
    assert!(ring.x > plot.x + plot.w * 0.9, "{ring:?} in {plot:?}");
    // The card keeps to the side with room: towards the plot's middle.
    let card = rect(&mut rt, "ec:tip");
    assert!(card.x + card.w < ring.x, "{card:?} {ring:?}");
}

#[test]
fn a_hovered_bar_is_lit_where_it_stands() {
    let mut rt = runtime_with(Energy {
        samples: 24,
        bars: true,
        ..Energy::default()
    });
    rt.advance(1.0);
    let idle = fills(&mut rt, colors()[1]);
    assert_eq!(idle.len(), 1, "one path of bars");
    point_at(&mut rt, "ec:hit:7");
    let hovered = fills(&mut rt, colors()[1]);
    // Every bar stays in its path, in its place; the hovered one is drawn again on top, lit.
    assert_eq!(hovered.len(), 2);
    assert_eq!(hovered[0].1, idle[0].1, "the bars do not move");
    assert!(hovered[1].0 > hovered[0].0);
    assert_eq!(hovered[1].1.segments().len(), 5, "one bar");
}

#[test]
fn a_moving_window_redraws_the_line_at_once() {
    let mut rt = runtime(100);
    rt.update(|s, _| s.zoom.show(20, 40));
    rt.advance(1.0);
    rt.update(|s, _| s.zoom.show(22, 42));
    rt.frame();
    let now = line_path(&mut rt, colors()[0]);
    rt.advance(1.0);
    assert_eq!(now, line_path(&mut rt, colors()[0]), "it does not morph");
}

#[test]
fn right_to_left_steps_are_the_mirror_of_left_to_right() {
    let points = |rt: &mut Runtime<Energy>| {
        let mut pts: Vec<(i32, i32)> = line_path(rt, colors()[0])
            .segments()
            .iter()
            .filter_map(|seg| match *seg {
                Seg::Move(p) | Seg::Line(p) | Seg::Quad(_, p) | Seg::Cubic(_, _, p) => Some(p),
                _ => None,
            })
            .map(|p| ((p.x * 10.0).round() as i32, (p.y * 10.0).round() as i32))
            .collect();
        pts.sort_unstable();
        pts
    };
    let mut rt = runtime_with(Energy {
        samples: 12,
        stepped: true,
        ..Energy::default()
    });
    rt.advance(1.0);
    let ltr = points(&mut rt);
    rt.set_direction(Direction::Rtl);
    rt.advance(1.0);
    // The plot sits elsewhere right to left (the axes swap sides), so each is taken from its
    // own start.
    let rtl = points(&mut rt);
    let hi = rtl[rtl.len() - 1].0;
    let mut mirrored: Vec<(i32, i32)> = rtl
        .into_iter()
        .map(|(x, y)| (hi - x + ltr[0].0, y))
        .collect();
    mirrored.sort_unstable();
    assert_eq!(ltr.len(), mirrored.len());
    for (a, b) in ltr.iter().zip(&mirrored) {
        assert!((a.0 - b.0).abs() <= 2 && a.1 == b.1, "{a:?} vs {b:?}");
    }
}

#[test]
fn over_a_year_the_readout_is_the_mean_of_the_hovered_bucket() {
    let mut rt = runtime(8760);
    point_at_sample(&mut rt, 2412, (0, 8759), false);
    // The load runs 100 to 157.5 every day; a day's bucket averages 128.75.
    let load: f64 = label_of(&mut rt, "ec:legend:0:value")
        .unwrap()
        .parse()
        .unwrap();
    assert!((load - 128.75).abs() < 0.1, "{load}");
    // The arrows step a day at a time, to its first hour.
    assert!(rt.focus("ec:hits"));
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().hover, Some(2424));
    key(&mut rt, "ArrowLeft");
    key(&mut rt, "ArrowLeft");
    assert_eq!(rt.state().hover, Some(2376));
}

#[test]
fn with_only_end_axis_series_shown_the_end_axis_leads() {
    let mut rt = runtime(48);
    let units = |rt: &mut Runtime<Energy>, unit: &str| {
        let mut all = Vec::new();
        texts(&rt.tree(), &mut all);
        all.iter().filter(|t| t.as_str() == unit).count()
    };
    let (kw, percent) = (units(&mut rt, "kW"), units(&mut rt, "%"));
    assert!(rt.press_key("ec:legend:0"));
    rt.frame();
    assert!(rt.press_key("ec:legend:1"));
    rt.frame();
    // The first axis, with nothing on it, writes neither ticks nor a unit; the second still
    // does, and the charge is drawn.
    assert_eq!(units(&mut rt, "kW"), kw - 1);
    assert_eq!(units(&mut rt, "%"), percent);
    assert_eq!(strokes(&mut rt, colors()[2]).len(), 1);
}

#[test]
fn the_pointer_is_read_on_one_strip_however_many_samples_there_are() {
    let elements = |samples: usize| {
        let mut rt = runtime_with(Energy {
            samples,
            hover_only: true,
            ..Energy::default()
        });
        let mut hits = Vec::new();
        keys(&rt.tree(), "ec:hit:", &mut hits);
        assert!(hits.is_empty(), "no element a sample: {hits:?}");
        rt.memory().elements
    };
    // A plot of 1,000 samples is built of no more elements than one of 48 (its axis writes
    // other ticks, so not exactly as many).
    assert!(elements(1000) <= elements(48));

    // Every sample can be pointed at, not one in a few, and right to left from the right.
    let mut rt = runtime_with(Energy {
        samples: 1000,
        hover_only: true,
        ..Energy::default()
    });
    point_at_sample(&mut rt, 333, (0, 999), false);
    assert_eq!(rt.state().hover, Some(333));
    point_at_sample(&mut rt, 334, (0, 999), false);
    assert_eq!(rt.state().hover, Some(334));
    rt.set_direction(Direction::Rtl);
    rt.frame();
    point_at_sample(&mut rt, 333, (0, 999), true);
    assert_eq!(rt.state().hover, Some(333));
    // Moving within the sample keeps the view.
    let runs = rt.stats().views_run;
    let r = rect(&mut rt, "ec:hits");
    let p = r.x + r.w * (1.0 - 333.1 / 999.0);
    rt.pointer_move(p, r.y + r.h / 2.0);
    rt.frame();
    assert_eq!(rt.stats().views_run, runs);
}

#[test]
fn over_a_year_a_click_selects_its_day_and_a_brush_does_not() {
    let mut rt = runtime(8760);
    let r = rect(&mut rt, "ec:hits");
    let x = |i: f32| r.x + r.w * i / 8759.0;
    let y = r.y + r.h / 2.0;
    rt.pointer_move(x(2412.0), y);
    rt.frame();
    rt.press_at_with(x(2412.0), y, 1, Mods::default());
    rt.frame();
    assert_eq!(rt.state().picked, Some(2400));
    assert_eq!(rt.state().zoom.window(), None);

    rt.update(|s, _| s.picked = None);
    rt.pointer_down(x(1000.0), y);
    for step in 1..=8 {
        rt.pointer_move(x(1000.0 + 300.0 * step as f32), y);
        rt.frame();
    }
    rt.pointer_up(x(3400.0), y);
    rt.frame();
    assert_eq!(rt.state().picked, None, "a brush is not a click");
    assert!(rt.state().zoom.window().is_some());
    // The crosshair is on the sample under the pointer in the window it zoomed to.
    let read = rt.state().hover;
    assert!(read.is_some_and(|i| i > 1000 && i < 3400), "{read:?}");
    rt.pointer_move(x(3400.0) + 0.5, y);
    rt.frame();
    assert_eq!(rt.state().hover, read);
}

#[test]
fn a_brush_let_go_off_the_plot_lets_go_of_the_sample() {
    let mut rt = runtime(8760);
    let r = rect(&mut rt, "ec:hits");
    let x = |i: f32| r.x + r.w * i / 8759.0;
    let y = r.y + r.h / 2.0;
    rt.pointer_move(x(1000.0), y);
    rt.frame();
    rt.pointer_down(x(1000.0), y);
    for step in 1..=8 {
        rt.pointer_move(x(1000.0 + 300.0 * step as f32), y);
        rt.frame();
    }
    // Let go under the plot: the window zooms, and no crosshair stays behind.
    let below = r.y + r.h + 40.0;
    rt.pointer_move(x(3400.0), below);
    rt.frame();
    rt.pointer_up(x(3400.0), below);
    rt.frame();
    assert!(rt.state().zoom.window().is_some());
    assert_eq!(rt.state().hover, None);
}

#[test]
fn a_click_selects_only_when_it_is_let_go_on_the_plot() {
    let mut rt = runtime(8760);
    let r = rect(&mut rt, "ec:hits");
    let (x, y) = (r.x + r.w * 2412.0 / 8759.0, r.y + r.h / 2.0);
    rt.pointer_move(x, y);
    rt.frame();
    rt.pointer_down(x, y);
    // Straight down off the plot, on the same sample across.
    for step in 1..=4 {
        rt.pointer_move(x, y + r.h * step as f32 / 4.0);
        rt.frame();
    }
    rt.pointer_up(x, r.y + r.h + 20.0);
    rt.frame();
    assert_eq!(rt.state().picked, None);
}

#[test]
fn a_pointer_at_rest_reads_the_sample_that_comes_under_it() {
    let mut rt = runtime_with(Energy {
        samples: 1000,
        hover_only: true,
        ..Energy::default()
    });
    point_at_sample(&mut rt, 500, (0, 999), false);
    assert_eq!(rt.state().hover, Some(500));
    // A zoom from the code: half way across is now sample 250.
    rt.update(|s, _| s.zoom.show(0, 499));
    rt.frame();
    rt.frame();
    let read = rt.state().hover;
    assert!(read.is_some_and(|i| i.abs_diff(250) <= 1), "{read:?}");
    // Twice as many samples: half way across is around sample 1,000 of them.
    rt.update(|s, _| {
        s.zoom.reset();
        s.samples = 2000;
    });
    rt.frame();
    rt.frame();
    let read = rt.state().hover;
    assert!(read.is_some_and(|i| i.abs_diff(1000) <= 10), "{read:?}");
}

#[test]
fn the_end_dots_land_as_the_lines_finish_drawing_in() {
    let mut rt = runtime_with(Energy {
        samples: 48,
        loading: true,
        ..Energy::default()
    });
    rt.update(|s, _| s.loading = false);
    rt.frame();
    assert!(rt.rect_of("ec:end:2").is_some());
    // The last of three lines draws itself in over 0.24 s and 0.06 s more for each before
    // it; then nothing on the chart moves.
    let frame = 1.0 / 60.0;
    let mut frames = 0;
    while rt.is_animating() && frames < 600 {
        rt.advance(frame);
        rt.frame();
        frames += 1;
    }
    assert!(
        frames as f32 * frame <= 0.36 + 2.0 * frame,
        "still moving after {frames} frames"
    );
}

#[test]
fn hovering_a_year_does_not_draw_its_lines_again() {
    let mut rt = runtime_with(Energy {
        samples: 8760,
        hover_only: true,
        ..Energy::default()
    });
    let made = rt.stats().memos_run;
    for i in [100, 2000, 4000, 8000] {
        point_at_sample(&mut rt, i, (0, 8759), false);
    }
    assert!(rt.state().hover.is_some());
    assert_eq!(
        rt.stats().memos_run,
        made,
        "the lines are kept while hovering"
    );
    // A series hidden draws them again.
    rt.update(|s, _| {
        s.hidden.insert(1);
    });
    rt.frame();
    assert!(rt.stats().memos_run > made);
}

#[test]
fn marks_across_the_plot_are_one_element_each() {
    let elements = |grid_x: bool| {
        let rt = runtime_with(Energy {
            samples: 48,
            grid_x,
            ..Energy::default()
        });
        rt.memory().elements
    };
    // The gridlines down from every x tick are one path.
    assert_eq!(elements(true), elements(false) + 1);
    let mut rt = runtime(48);
    let plot = find(&rt.tree(), "ec:plot").unwrap();
    // The dot at each line's end stands on the plot itself.
    let ends: Vec<_> = plot["children"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["key"].as_str().is_some_and(|k| k.starts_with("ec:end:")))
        .collect();
    assert_eq!(ends.len(), 3);
    assert!(
        ends.iter()
            .all(|e| e["children"].as_array().is_none_or(Vec::is_empty))
    );
    // So does the crosshair, which glides from sample to sample.
    point_at_sample(&mut rt, 20, (0, 47), false);
    let plot = find(&rt.tree(), "ec:plot").unwrap();
    assert!(
        plot["children"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["key"] == "ec:xhair")
    );
}

#[test]
fn the_keys_step_the_crosshair_under_a_pointer_at_rest() {
    let mut rt = runtime_with(Energy {
        samples: 48,
        hover_only: true,
        ..Energy::default()
    });
    point_at_sample(&mut rt, 20, (0, 47), false);
    assert_eq!(rt.state().hover, Some(20));
    assert!(rt.focus("ec:hits"));
    key(&mut rt, "ArrowRight");
    rt.frame();
    rt.frame();
    assert_eq!(rt.state().hover, Some(21));
    key(&mut rt, "End");
    rt.frame();
    assert_eq!(rt.state().hover, Some(47));
    // A zoom from the code keeps what the keys chose: the pointer has not moved.
    rt.update(|s, _| s.zoom.show(10, 47));
    rt.frame();
    rt.frame();
    assert_eq!(rt.state().hover, Some(47));
    key(&mut rt, "Escape");
    rt.frame();
    rt.frame();
    assert_eq!(rt.state().hover, None);
    // The pointer moving reads it again.
    point_at_sample(&mut rt, 30, (10, 47), false);
    assert_eq!(rt.state().hover, Some(30));
}

/// The overview is drawn again when any sample changes, one out of the window too.
#[test]
fn the_overview_follows_a_change_of_one_sample() {
    fn view(s: &(f64, ChartZoom), cx: &Cx) -> El<(f64, ChartZoom)> {
        let values = (0..1_000).map(|i| if i == 777 { s.0 } else { f64::from(i % 24) });
        col().w_full().child(
            LineChart::new(
                "c",
                "Load",
                [LineSeries::new("Load", values).color(colors()[0])],
            )
            .zoom(&s.1, |s: &mut (f64, ChartZoom)| &mut s.1, "Samples shown")
            .build(cx),
        )
    }
    let mut zoom = ChartZoom::default();
    zoom.show(0, 100);
    let mut rt = Runtime::new((1.0, zoom), view, (800.0, 500.0), 1.0, false);
    let lines = |rt: &mut Runtime<(f64, ChartZoom)>| -> Vec<String> {
        rt.advance(2.0);
        let paths = rt
            .frame()
            .cmds
            .iter()
            .filter(|c| matches!(c, Cmd::Path { .. }));
        paths.map(|c| format!("{c:?}")).collect()
    };
    let before = lines(&mut rt);
    rt.update(|s, _| s.0 = 500.0);
    assert_ne!(lines(&mut rt), before);
}
