//! World-class GPU data visualization & scheduling components:
//! [`RadarChart`], [`FunnelChart`], [`CandlestickChart`], [`StackedBarChart`], and
//! [`CalendarSchedule`].

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cap, Color, Cursor, Cx, El, Family, Join, Justify, Key, Path, Point, Rect,
    Role, TextAlign, col, el, icon, path, row, text,
};

use crate::card::{CardStyle, card_frame};
use crate::chart_parts::{ChartBase, LegendEntry, chart_builders};
use crate::choice::Tone;
use crate::date_picker::{CalendarLabels, DateValue, days_in_month};
use crate::look::{
    Handler, gentle, held, held_surface, hover, hover_selected, hover_surface, pressable, quick,
    selected_fill, slip_spring, tone_color, tone_ink, tone_tint,
};

// ---------------------------------------------------------------------------
// 1. RadarChart (Spider / Polygon multi-series GPU chart)
// ---------------------------------------------------------------------------

/// One data series plotted on a [`RadarChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct RadarSeries {
    /// Legend label for this series.
    pub name: String,
    /// Normalized or scaled values per axis (0..=max_value).
    pub values: Vec<f64>,
    /// Semantic tone when `color` is not set.
    pub tone: Tone,
    /// Optional explicit polygon stroke/fill color.
    pub color: Option<Color>,
}

impl RadarSeries {
    /// Creates a radar series with `name`, `values`, and semantic `tone`.
    pub fn new(
        name: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
        tone: Tone,
    ) -> RadarSeries {
        RadarSeries {
            name: name.into(),
            values: values.into_iter().collect(),
            tone,
            color: None,
        }
    }

    /// Overrides the series color explicitly.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Computes polygon vertices for normalized `ratios` (each `0.0..=1.0`) around `(cx, cy)` with radius `r`.
pub fn radar_polygon(cx: f32, cy: f32, r: f32, ratios: &[f32]) -> Vec<Point> {
    let n = ratios.len();
    if n < 3 {
        return Vec::new();
    }
    ratios
        .iter()
        .enumerate()
        .map(|(i, &ratio)| {
            let angle = -FRAC_PI_2 + (i as f32 / n as f32) * TAU;
            let rad = r * ratio.clamp(0.0, 1.0);
            Point::new(cx + rad * angle.cos(), cy + rad * angle.sin())
        })
        .collect()
}

fn closed_polygon_path(pts: &[Point]) -> Path {
    let mut p = Path::new();
    if let Some(&first) = pts.first() {
        p.move_to(first);
        for &pt in &pts[1..] {
            p.line_to(pt);
        }
        p.close();
    }
    p
}

/// Multi-series GPU vector radar / spider chart with concentric web rings, radial spokes,
/// axis labels, legend, and interactive axis hover readout.
pub struct RadarChart<S> {
    key: Key,
    label: String,
    axes: Vec<String>,
    series: Vec<RadarSeries>,
    max_value: f64,
    size: f32,
    active_axis: Option<usize>,
    on_hover_axis: Option<Handler<S, Option<usize>>>,
    base: ChartBase<S>,
}

impl<S: 'static> RadarChart<S> {
    /// Creates a radar chart with `axes` labels and one or more [`RadarSeries`].
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        axes: impl IntoIterator<Item = impl Into<String>>,
        series: impl IntoIterator<Item = RadarSeries>,
    ) -> RadarChart<S> {
        RadarChart {
            key: key.into(),
            label: label.into(),
            axes: axes.into_iter().map(Into::into).collect(),
            series: series.into_iter().collect(),
            max_value: 100.0,
            size: 220.0,
            active_axis: None,
            on_hover_axis: None,
            base: ChartBase::framed(false),
        }
    }

    chart_builders!();

    /// Sets the outer ring scale maximum (default `100.0`).
    pub fn max_value(mut self, max: f64) -> Self {
        self.max_value = max.max(1e-6);
        self
    }

    /// Sets the square canvas diameter in logical px (default `220.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(140.0, 360.0);
        self
    }

    /// Highlights the hovered axis index.
    pub fn active_axis(mut self, idx: Option<usize>) -> Self {
        self.active_axis = idx;
        self
    }

    /// Called when hovering an axis label or vertex.
    pub fn on_hover_axis(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover_axis = Some(Rc::new(f));
        self
    }

    /// Builds the radar chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let n = self.axes.len().max(3);
        let sz = self.size;
        let canvas_w = sz + 64.0;
        let cx_c = canvas_w * 0.5;
        let cy_c = sz * 0.5;
        let radius = (sz * 0.5 - 36.0).max(36.0);
        let view = Rect::new(0.0, 0.0, canvas_w, sz);
        let active = self.active_axis.filter(|&i| i < self.axes.len());
        let theme = self.base.theme();
        let n_series = self.series.len();

        let mut canvas = el().size(canvas_w, sz).shrink(0.0);

        // Concentric polygonal web rings (4 levels)
        for ring in 1..=4 {
            let ratio = ring as f32 / 4.0;
            let ratios = vec![ratio; n];
            let pts = radar_polygon(cx_c, cy_c, radius, &ratios);
            canvas = canvas.child(
                path(closed_polygon_path(&pts))
                    .view_box(view)
                    .path_stroke(c.line.with_alpha(if ring == 4 { 0.9 } else { 0.55 }), 1.0)
                    .size(canvas_w, sz)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            );
        }

        // Radial spokes
        let mut spokes = Path::new();
        for i in 0..n {
            let angle = -FRAC_PI_2 + (i as f32 / n as f32) * TAU;
            spokes.move_to(Point::new(cx_c, cy_c)).line_to(Point::new(
                cx_c + radius * angle.cos(),
                cy_c + radius * angle.sin(),
            ));
        }
        canvas = canvas.child(
            path(spokes)
                .view_box(view)
                .path_stroke(c.line.with_alpha(0.5), 1.0)
                .size(canvas_w, sz)
                .absolute()
                .left(0.0)
                .top(0.0),
        );

        // Series polygons + vertices
        let mut entries = Vec::with_capacity(n_series);
        for (si, ser) in self.series.iter().enumerate() {
            let colr = ser.color.unwrap_or_else(|| tone_color(t, ser.tone));
            let mut entry = LegendEntry::new(ser.name.clone(), colr);
            if let Some(v) = active.and_then(|ai| ser.values.get(ai)) {
                entry = entry.value(theme.format_value(cx, *v));
            }
            entries.push(entry);
            if self.base.is_hidden(si) {
                continue;
            }
            let ratios: Vec<f32> = (0..n)
                .map(|i| {
                    let v = ser.values.get(i).copied().unwrap_or(0.0);
                    (v / self.max_value).clamp(0.0, 1.0) as f32
                })
                .collect();
            let pts = radar_polygon(cx_c, cy_c, radius, &ratios);
            let poly = closed_polygon_path(&pts);
            canvas = canvas
                .child(
                    path(poly.clone())
                        .view_box(view)
                        .path_fill(colr.with_alpha(if dark { 0.20 } else { 0.14 }))
                        .size(canvas_w, sz)
                        .absolute()
                        .left(0.0)
                        .top(0.0),
                )
                .child(
                    path(poly)
                        .view_box(view)
                        .path_stroke(colr, 1.75)
                        .stroke_join(Join::Round)
                        .size(canvas_w, sz)
                        .absolute()
                        .left(0.0)
                        .top(0.0),
                );
            for (ai, pt) in pts.iter().enumerate() {
                let is_hi = active == Some(ai);
                let d = if is_hi { 7.0 } else { 5.0 };
                canvas = canvas.child(
                    el().key(format!("{}:s{si}:v{ai}", self.key))
                        .absolute()
                        .left(pt.x - d * 0.5)
                        .top(pt.y - d * 0.5)
                        .size(d, d)
                        .radius(d * 0.5)
                        .fill(if is_hi { c.raised } else { colr })
                        .border(if is_hi { 1.75 } else { 0.0 }, colr)
                        .animate(quick(t)),
                );
            }
        }
        let legend = self
            .base
            .legend(format!("{}:legend", self.key), entries)
            .build(cx);

        // Interactive axis labels positioned with generous radial clearance around vertices
        for (i, ax) in self.axes.iter().enumerate() {
            let angle = -FRAC_PI_2 + (i as f32 / n as f32) * TAU;
            let cos_a = angle.cos();
            let sin_a = angle.sin();
            let vx = cx_c + radius * cos_a;
            let vy = cy_c + radius * sin_a;
            let lbl_w = 60.0;
            let (left, top, justify) = if cos_a.abs() < 0.15 {
                let ly = cy_c + (radius + 20.0) * sin_a;
                (vx - lbl_w * 0.5, ly - 9.0, Justify::Center)
            } else if cos_a < 0.0 {
                (vx - 12.0 - lbl_w, vy - 9.0, Justify::End)
            } else {
                (vx + 12.0, vy - 9.0, Justify::Start)
            };
            let is_hi = active == Some(i);
            let mut lbl = row()
                .key(format!("{}:ax{i}", self.key))
                .absolute()
                .left(left)
                .top(top)
                .w(lbl_w)
                .h(18.0)
                .align(Align::Center)
                .justify(justify)
                .pad_xy(4.0, 0.0)
                .radius(t.radii.small)
                .fill(if is_hi {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_hi { hover_selected(t) } else { hover(t) })
                .animate(quick(t))
                .child(
                    text(ax.clone())
                        .font_size(t.text.xs.size)
                        .weight(if is_hi {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if is_hi { c.text_strong } else { c.text_muted })
                        .wrap(false),
                );
            if let Some(ref on_h) = self.on_hover_axis {
                let f = Rc::clone(on_h);
                lbl = lbl
                    .cursor(Cursor::Pointer)
                    .on_hover_with(move |s, a, over| {
                        f(s, a, if over { Some(i) } else { None });
                    });
            }
            canvas = canvas.child(lbl);
        }

        let no_data = self.series.is_empty() || self.axes.is_empty();
        self.base.frame(
            cx,
            self.key,
            self.label,
            Role::Image,
            no_data,
            sz,
            move || {
                col()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(canvas)
                    .child(legend)
            },
        )
    }
}

// ---------------------------------------------------------------------------
// 2. FunnelChart (Conversion funnel with stage-to-stage % rates)
// ---------------------------------------------------------------------------

/// One stage in a [`FunnelChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct FunnelStage {
    /// Stage name (e.g. `"Visitors"`, `"Signups"`).
    pub label: String,
    /// Stage volume.
    pub value: f64,
    /// Semantic tone for this bar.
    pub tone: Tone,
}

impl FunnelStage {
    /// Creates a funnel stage with `label`, `value`, and `tone`.
    pub fn new(label: impl Into<String>, value: f64, tone: Tone) -> FunnelStage {
        FunnelStage {
            label: label.into(),
            value: value.max(0.0),
            tone,
        }
    }
}

/// Computes stage-to-stage conversion percentages (`0.0..=100.0`).
pub fn funnel_conversions(stages: &[FunnelStage]) -> Vec<f64> {
    let top = stages.first().map_or(1.0, |s| s.value.max(1e-6));
    stages
        .iter()
        .map(|s| (s.value / top * 100.0).clamp(0.0, 100.0))
        .collect()
}

/// Proportional conversion funnel with aligned labels, centered rounded stage bars,
/// formatted counts, and fixed-width right-aligned conversion `%` badges.
pub struct FunnelChart<S = ()> {
    key: Key,
    label: String,
    stages: Vec<FunnelStage>,
    base: ChartBase<S>,
}

impl<S: 'static> FunnelChart<S> {
    /// Creates a funnel chart from ordered `stages`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        stages: impl IntoIterator<Item = FunnelStage>,
    ) -> FunnelChart<S> {
        FunnelChart {
            key: key.into(),
            label: label.into(),
            stages: stages.into_iter().collect(),
            base: ChartBase::framed(false),
        }
    }

    chart_builders!();

    /// Builds the funnel chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.base.theme();
        let pcts = funnel_conversions(&self.stages);
        let no_data = self.stages.is_empty();
        let height = self.stages.len().max(3) as f32 * 32.0;
        let mut stack = col().w_full().gap(6.0);

        for (i, (st, pct)) in self.stages.into_iter().zip(pcts).enumerate() {
            let frac = (pct as f32 / 100.0).clamp(0.18, 1.0);
            let pad_frac = ((1.0 - frac) * 0.5).max(0.0);
            let fill = tone_color(t, st.tone);
            let count_txt = theme.format_value(cx, st.value);

            let bar_track = row()
                .grow(1.0)
                .h(26.0)
                .align(Align::Center)
                .child(el().w(0.0).grow(pad_frac))
                .child(
                    row()
                        .w(0.0)
                        .min_w(44.0)
                        .grow(frac)
                        .h(24.0)
                        .pad_xy(8.0, 0.0)
                        .radius(t.radii.small)
                        .fill(fill.with_alpha(if t.scheme.is_dark() { 0.24 } else { 0.16 }))
                        .border(1.0, fill.with_alpha(0.55))
                        .center()
                        .child(
                            text(count_txt)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong)
                                .wrap(false),
                        ),
                )
                .child(el().w(0.0).grow(pad_frac));

            let r = row()
                .key(format!("fn-{i}"))
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .child(
                    text(st.label)
                        .w(78.0)
                        .shrink(0.0)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_body)
                        .wrap(false),
                )
                .child(bar_track)
                .child(
                    text(format!("{pct:.0}%"))
                        .w(40.0)
                        .shrink(0.0)
                        .text_align(TextAlign::End)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(if i == 0 {
                            c.text_strong
                        } else {
                            tone_ink(t, st.tone)
                        }),
                );
            stack = stack.child(r);
        }
        self.base.frame(
            cx,
            self.key,
            self.label,
            Role::Image,
            no_data,
            height,
            move || stack,
        )
    }
}

// ---------------------------------------------------------------------------
// 3. CandlestickChart (OHLC financial chart + volume strip + hover readout)
// ---------------------------------------------------------------------------

/// One OHLC trading period in a [`CandlestickChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct Candle {
    /// Period label (e.g. `"Mon"`, `"10:00"`).
    pub label: String,
    /// Opening price.
    pub open: f64,
    /// Period high.
    pub high: f64,
    /// Period low.
    pub low: f64,
    /// Closing price.
    pub close: f64,
    /// Optional traded volume for the bottom histogram strip.
    pub volume: f64,
}

impl Candle {
    /// Creates an OHLC candle with `volume`.
    pub fn new(
        label: impl Into<String>,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
    ) -> Candle {
        Candle {
            label: label.into(),
            open,
            high: high.max(open).max(close),
            low: low.min(open).min(close),
            close,
            volume: volume.max(0.0),
        }
    }

    /// Returns `true` when `close >= open`.
    pub fn is_bullish(&self) -> bool {
        self.close >= self.open
    }
}

/// GPU OHLC financial candlestick chart with wicks, bodies, subtle volume bars,
/// horizontal price gridlines, and interactive OHLC readout on hover.
pub struct CandlestickChart<S> {
    key: Key,
    label: String,
    candles: Vec<Candle>,
    height: f32,
    active: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
    base: ChartBase<S>,
}

impl<S: 'static> CandlestickChart<S> {
    /// Creates a candlestick chart from `candles`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        candles: impl IntoIterator<Item = Candle>,
    ) -> CandlestickChart<S> {
        CandlestickChart {
            key: key.into(),
            label: label.into(),
            candles: candles.into_iter().collect(),
            height: 148.0,
            active: None,
            on_hover: None,
            base: ChartBase::framed(false),
        }
    }

    chart_builders!();

    /// Sets the price plot height in logical px (default `148.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(96.0, 280.0);
        self
    }

    /// Sets the active/hovered candle index.
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Called with `Some(index)` while hovering a candle and `None` on leave.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the candlestick chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let plot_h = self.height;
        let vol_h = 24.0f32;
        let active_idx = self.active.filter(|&i| i < self.candles.len());
        let shown = active_idx
            .and_then(|i| self.candles.get(i))
            .or_else(|| self.candles.last());
        let theme = self.base.theme();

        let mut min_p = f64::INFINITY;
        let mut max_p = f64::NEG_INFINITY;
        let mut max_v = 1e-6_f64;
        for cd in &self.candles {
            min_p = min_p.min(cd.low);
            max_p = max_p.max(cd.high);
            max_v = max_v.max(cd.volume);
        }
        if !min_p.is_finite() || (max_p - min_p).abs() < 1e-6 {
            min_p = 0.0;
            max_p = 100.0;
        }
        let span = max_p - min_p;
        let y_of = |price: f64| -> f32 {
            let norm = ((price - min_p) / span).clamp(0.0, 1.0) as f32;
            8.0 + (1.0 - norm) * (plot_h - 16.0)
        };

        // Top OHLC status strip (fixed height so hover never jumps layout)
        let mut ohlc_bar = row().w_full().h(20.0).align(Align::Center).gap(10.0);
        if let Some(cd) = shown {
            let colr = if cd.is_bullish() { c.success } else { c.danger };
            ohlc_bar = ohlc_bar
                .child(
                    text(cd.label.clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(format!(
                        "O {}  H {}  L {}  C {}",
                        theme.format_value(cx, cd.open),
                        theme.format_value(cx, cd.high),
                        theme.format_value(cx, cd.low),
                        theme.format_value(cx, cd.close)
                    ))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(colr)
                    .grow(1.0),
                );
        }

        // Price gridlines
        let mut grid = col().w_full().h(plot_h).absolute().left(0.0).top(0.0);
        for i in 0..4 {
            if !theme.grid.horizontal() {
                break;
            }
            let y = 8.0 + (i as f32 / 3.0) * (plot_h - 16.0);
            grid = grid.child(
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(y)
                    .h(1.0)
                    .fill(theme.grid_color(t)),
            );
        }

        let mut cols = row().w_full().h(plot_h).align(Align::Center).gap(4.0);
        let mut vol_row = row().w_full().h(vol_h).align(Align::End).gap(4.0);
        let mut x_row = row().w_full().gap(4.0);

        for (i, cd) in self.candles.iter().enumerate() {
            let colr = if cd.is_bullish() { c.success } else { c.danger };
            let is_hi = active_idx == Some(i);
            let y_high = y_of(cd.high);
            let y_low = y_of(cd.low);
            let y_top = y_of(cd.open.max(cd.close));
            let y_bot = y_of(cd.open.min(cd.close));
            let body_h = (y_bot - y_top).max(3.0);
            let wick_h = (y_low - y_high).max(2.0);

            let mut slot = el()
                .key(format!("{}:c{i}", self.key))
                .grow(1.0)
                .h(plot_h)
                .radius(t.radii.small)
                .fill(if is_hi { hover(t) } else { Color::TRANSPARENT })
                .animate(quick(t))
                .child(
                    // Centered wick
                    row()
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(y_high)
                        .h(wick_h)
                        .justify(Justify::Center)
                        .child(el().w(1.5).h_full().fill(colr)),
                )
                .child(
                    // Centered candle body
                    row()
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(y_top)
                        .h(body_h)
                        .justify(Justify::Center)
                        .child(el().w(10.0).h_full().radius(2.0).fill(colr)),
                );
            if let Some(ref on_h) = self.on_hover {
                let f = Rc::clone(on_h);
                slot = slot
                    .cursor(Cursor::Pointer)
                    .on_hover_with(move |s, a, over| {
                        if over {
                            f(s, a, Some(i));
                        }
                    });
            }
            cols = cols.child(slot);

            let vh = ((cd.volume / max_v) as f32 * (vol_h - 2.0)).max(2.0);
            vol_row = vol_row.child(
                row()
                    .grow(1.0)
                    .h_full()
                    .justify(Justify::Center)
                    .align(Align::End)
                    .child(
                        el().w(10.0)
                            .h(vh)
                            .radius(1.5)
                            .fill(colr.with_alpha(if is_hi { 0.88 } else { 0.55 })),
                    ),
            );
            x_row = x_row.child(
                row().grow(1.0).center().child(
                    text(cd.label.clone())
                        .font_size(t.text.xs.size)
                        .color(if is_hi { c.text_strong } else { c.text_muted })
                        .wrap(false),
                ),
            );
        }

        let mut plot_wrap = el().w_full().h(plot_h).child(grid).child(cols);
        if let Some(on_h) = self.on_hover {
            plot_wrap = plot_wrap.on_hover_with(move |s, a, over| {
                if !over {
                    on_h(s, a, None);
                }
            });
        }

        let no_data = self.candles.is_empty();
        self.base.frame(
            cx,
            self.key,
            self.label,
            Role::Image,
            no_data,
            plot_h,
            move || {
                col()
                    .w_full()
                    .gap(6.0)
                    .child(ohlc_bar)
                    .child(plot_wrap)
                    .child(vol_row)
                    .child(x_row)
            },
        )
    }
}

// ---------------------------------------------------------------------------
// 4. StackedBarChart (Multi-series stacked columns + legend + hover breakdown)
// ---------------------------------------------------------------------------

/// One category column in a [`StackedBarChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct StackedBar {
    /// X-axis category label (e.g. `"Q1"`, `"Jan"`).
    pub label: String,
    /// Values aligned with the chart's series list.
    pub values: Vec<f64>,
}

impl StackedBar {
    /// Creates a stacked column with `label` and per-series `values`.
    pub fn new(label: impl Into<String>, values: impl IntoIterator<Item = f64>) -> StackedBar {
        StackedBar {
            label: label.into(),
            values: values.into_iter().map(|v| v.max(0.0)).collect(),
        }
    }

    /// Sum of all segments in this column.
    pub fn total(&self) -> f64 {
        self.values.iter().sum()
    }
}

/// Series metadata for a [`StackedBarChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct StackedSeries {
    /// Display name shown in the legend.
    pub name: String,
    /// Semantic tone for this segment layer.
    pub tone: Tone,
}

impl StackedSeries {
    /// Creates a stacked series descriptor.
    pub fn new(name: impl Into<String>, tone: Tone) -> StackedSeries {
        StackedSeries {
            name: name.into(),
            tone,
        }
    }
}

/// Multi-series stacked column chart with legend, proportional stacked bars,
/// and interactive hover or click selection.
pub struct StackedBarChart<S> {
    key: Key,
    label: String,
    series: Vec<StackedSeries>,
    bars: Vec<StackedBar>,
    height: f32,
    active: Option<usize>,
    show_legend: bool,
    show_totals: bool,
    on_hover: Option<Handler<S, Option<usize>>>,
    on_select: Option<Handler<S, usize>>,
    base: ChartBase<S>,
}

impl<S: 'static> StackedBarChart<S> {
    /// Creates a stacked bar chart from `series` descriptors and category `bars`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        series: impl IntoIterator<Item = StackedSeries>,
        bars: impl IntoIterator<Item = StackedBar>,
    ) -> StackedBarChart<S> {
        StackedBarChart {
            key: key.into(),
            label: label.into(),
            series: series.into_iter().collect(),
            bars: bars.into_iter().collect(),
            height: 140.0,
            active: None,
            show_legend: true,
            show_totals: true,
            on_hover: None,
            on_select: None,
            base: ChartBase::framed(false),
        }
    }

    chart_builders!();

    /// Sets the plot height in logical px (default `140.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(80.0, 260.0);
        self
    }

    /// Sets the hovered or selected column index.
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Shows or hides the top series legend (default `true`).
    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    /// Shows or hides numeric total readouts above each stacked column (default `true`).
    pub fn show_totals(mut self, show: bool) -> Self {
        self.show_totals = show;
        self
    }

    /// Called with `Some(index)` while hovering a column and `None` on leave.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Called with the clicked column index when a column is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the stacked bar chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let plot_h = self.height;
        let theme = self.base.theme();
        let no_data = self.bars.is_empty();
        let active_idx = self.active.filter(|&i| i < self.bars.len());
        let shown: Vec<bool> = (0..self.series.len())
            .map(|i| !self.base.is_hidden(i))
            .collect();
        let shown_total = |b: &StackedBar| -> f64 {
            b.values
                .iter()
                .zip(&shown)
                .filter(|(_, on)| **on)
                .map(|(v, _)| *v)
                .sum()
        };
        let max_total = self
            .bars
            .iter()
            .map(shown_total)
            .fold(0.0_f64, f64::max)
            .max(1e-6);
        let colors: Vec<Color> = self.series.iter().map(|s| tone_color(t, s.tone)).collect();

        if self.on_select.is_some() {
            let mut chart_row = row()
                .key(format!("{}:columns", self.key))
                .role(Role::Group)
                .label(self.label.clone())
                .w_full()
                .gap(8.0)
                .align(Align::End);
            for (ci, bar) in self.bars.iter().enumerate() {
                let is_sel = active_idx == Some(ci);
                let mut stack = col().w_full().h(plot_h).justify(Justify::End).gap(2.0);
                for si in (0..self.series.len()).rev() {
                    let v = bar.values.get(si).copied().unwrap_or(0.0);
                    if v <= 0.0 || !shown[si] {
                        continue;
                    }
                    let seg_h = ((v / max_total) as f32 * (plot_h - 8.0)).max(4.0).round();
                    let seg_col = colors[si];
                    stack = stack.child(
                        el().w_full()
                            .h(seg_h)
                            .radius(3.0)
                            .fill(if is_sel {
                                seg_col
                            } else {
                                seg_col.with_alpha(0.75)
                            })
                            .animate(gentle(t)),
                    );
                }
                let mut col_btn = pressable(
                    t,
                    col()
                        .key(format!("{}:sb{ci}", self.key))
                        .role(Role::Button)
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .label(format!("Inspect {}", bar.label))
                        .grow(1.0)
                        .gap(6.0)
                        .pad_xy(4.0, 4.0)
                        .radius(t.radii.medium)
                        .fill(if is_sel { hover(t) } else { Color::TRANSPARENT })
                        .hover_fill(hover(t))
                        .align(Align::Center)
                        .child(stack)
                        .child(
                            text(bar.label.clone())
                                .font_size(t.text.xs.size)
                                .weight(if is_sel {
                                    t.text.weight.semibold
                                } else {
                                    t.text.weight.regular
                                })
                                .color(if is_sel { c.text_strong } else { c.text_muted }),
                        ),
                    false,
                );
                if let Some(cb) = self.on_select.clone() {
                    col_btn = col_btn.on_press_with(move |s, a| cb(s, a, ci));
                }
                chart_row = chart_row.child(col_btn);
            }
            return self.base.frame(
                cx,
                self.key,
                self.label,
                Role::Group,
                no_data,
                plot_h,
                move || chart_row,
            );
        }

        let mut entries = Vec::with_capacity(self.series.len());
        for (si, ser) in self.series.iter().enumerate() {
            let mut entry = LegendEntry::new(ser.name.clone(), colors[si]);
            if let Some(v) = active_idx
                .and_then(|ci| self.bars.get(ci))
                .and_then(|b| b.values.get(si))
                && shown[si]
            {
                entry = entry.value(theme.format_value(cx, *v));
            }
            entries.push(entry);
        }
        let legend = self.show_legend.then(|| {
            self.base
                .legend(format!("{}:legend", self.key), entries)
                .build(cx)
        });

        let mut grid = col().w_full().h(plot_h).absolute().left(0.0).top(0.0);
        for i in 0..4 {
            if !theme.grid.horizontal() {
                break;
            }
            let y = (i as f32 / 3.0) * (plot_h - 1.0);
            grid = grid.child(
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(y)
                    .h(1.0)
                    .fill(theme.grid_color(t)),
            );
        }

        let mut cols = row().w_full().h(plot_h).align(Align::End).gap(10.0);
        let mut x_labels = row().w_full().gap(10.0);
        for (ci, bar) in self.bars.iter().enumerate() {
            let is_hi = active_idx == Some(ci);
            let tot = shown_total(bar);
            let total_h = ((tot / max_total) as f32 * (plot_h - 22.0)).max(2.0);

            let mut stack_box = col()
                .w_full()
                .max_w(36.0)
                .h(total_h)
                .radius(t.radii.small)
                .clip()
                .gap(1.0)
                .animate(gentle(t));
            // Top-to-bottom stack (reverse series so index 0 sits at the base)
            for si in (0..self.series.len()).rev() {
                let v = bar.values.get(si).copied().unwrap_or(0.0);
                if v > 0.0 && shown[si] {
                    let frac = (v / tot.max(1e-6)) as f32;
                    let fill = theme.fill_of(t, colors[si]);
                    let mut seg = el().w_full().h(0.0).grow(frac).fill(fill.fill);
                    if let Some(edge) = fill.edge {
                        seg = seg.border(1.0, edge);
                    }
                    stack_box = stack_box.child(seg);
                }
            }

            let mut slot = col()
                .key(format!("{}:sb{ci}", self.key))
                .grow(1.0)
                .h(plot_h)
                .align(Align::Center)
                .gap(4.0)
                .child(el().grow(1.0));
            if self.show_totals {
                slot = slot.child(
                    text(theme.format_value(cx, tot))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(if is_hi {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(if is_hi { c.text_strong } else { c.text_muted }),
                );
            }
            slot = slot.child(stack_box);
            if let Some(ref on_h) = self.on_hover {
                let f = Rc::clone(on_h);
                slot = slot
                    .cursor(Cursor::Pointer)
                    .on_hover_with(move |s, a, over| {
                        if over {
                            f(s, a, Some(ci));
                        }
                    });
            }
            cols = cols.child(slot);

            x_labels = x_labels.child(
                row().grow(1.0).center().child(
                    text(bar.label.clone())
                        .font_size(t.text.xs.size)
                        .weight(if is_hi {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(if is_hi { c.text_strong } else { c.text_muted }),
                ),
            );
        }

        let mut plot_wrap = el().w_full().h(plot_h).child(grid).child(cols);
        if let Some(on_h) = self.on_hover {
            plot_wrap = plot_wrap.on_hover_with(move |s, a, over| {
                if !over {
                    on_h(s, a, None);
                }
            });
        }

        self.base.frame(
            cx,
            self.key,
            self.label,
            Role::Image,
            no_data,
            plot_h,
            move || {
                let mut body = col().w_full().gap(8.0);
                if let Some(legend) = legend {
                    body = body.child(legend);
                }
                body.child(plot_wrap).child(x_labels)
            },
        )
    }
}

// ---------------------------------------------------------------------------
// 5. CalendarSchedule (Monthly event calendar grid + day agenda)
// ---------------------------------------------------------------------------

/// One scheduled event placed on a [`CalendarSchedule`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarEvent {
    /// Day of month (`1..=31`).
    pub day: u8,
    /// Short event title.
    pub title: String,
    /// Time string (e.g. `"10:00"`).
    pub time: String,
    /// Semantic tone for the event indicator pill.
    pub tone: Tone,
}

impl CalendarEvent {
    /// Creates a scheduled event on `day` with `title`, `time`, and `tone`.
    pub fn new(
        day: u8,
        title: impl Into<String>,
        time: impl Into<String>,
        tone: Tone,
    ) -> CalendarEvent {
        CalendarEvent {
            day,
            title: title.into(),
            time: time.into(),
            tone,
        }
    }
}

/// Interactive monthly event calendar showing
/// color-coded event chips inside day cells and an agenda strip for the selected day.
pub struct CalendarSchedule<S> {
    key: Key,
    year: i32,
    month: u8,
    selected_day: u8,
    events: Vec<CalendarEvent>,
    labels: CalendarLabels,
    summary: Option<String>,
    on_select_day: Option<Handler<S, u8>>,
}

impl<S: 'static> CalendarSchedule<S> {
    /// Creates a monthly schedule grid for `(year, month)` with `selected_day` and `events`.
    pub fn new(
        key: impl Into<Key>,
        year: i32,
        month: u8,
        selected_day: u8,
        events: impl IntoIterator<Item = CalendarEvent>,
    ) -> CalendarSchedule<S> {
        CalendarSchedule {
            key: key.into(),
            year,
            month: month.clamp(1, 12),
            selected_day: selected_day.max(1),
            events: events.into_iter().collect(),
            labels: CalendarLabels::default(),
            summary: None,
            on_select_day: None,
        }
    }

    /// The month and weekday names.
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.labels = labels.clone();
        self
    }

    /// Words beside the month heading, such as how many events there are.
    pub fn summary(mut self, words: impl Into<String>) -> Self {
        self.summary = Some(words.into());
        self
    }

    /// Called when the user selects a day cell.
    pub fn on_select_day(mut self, f: impl Fn(&mut S, &mut Act, u8) + 'static) -> Self {
        self.on_select_day = Some(Rc::new(f));
        self
    }

    /// Builds the monthly schedule element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let days = days_in_month(self.year, self.month);
        let first_wd = DateValue::new(self.year, self.month, 1).weekday() as usize;
        let sel = self.selected_day.min(days);
        let month_name = self.labels.month(self.month).to_string();

        let mut header = row().w_full().align(Align::Center).child(
            text(format!("{month_name} {}", self.year))
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong)
                .grow(1.0),
        );
        if let Some(words) = self.summary.clone() {
            header = header.child(text(words).font_size(t.text.xs.size).color(c.text_muted));
        }

        let mut dow = row().w_full().gap(4.0);
        for wd in 0..7 {
            if !self.labels.has_weekdays() {
                break;
            }
            dow = dow.child(
                row().grow(1.0).center().child(
                    text(self.labels.weekday(wd).to_string())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                ),
            );
        }

        let total_cells = ((first_wd + usize::from(days)).div_ceil(7) * 7).min(35);
        let mut weeks = col().w_full().gap(4.0);
        for w in 0..(total_cells / 7) {
            let mut week_row = row().w_full().gap(4.0);
            for d_i in 0..7 {
                let idx = w * 7 + d_i;
                if idx < first_wd || idx >= first_wd + usize::from(days) {
                    week_row = week_row.child(el().w(0.0).grow(1.0).h(44.0));
                    continue;
                }
                let day = (idx - first_wd + 1) as u8;
                let is_sel = day == sel;
                let day_events: Vec<&CalendarEvent> =
                    self.events.iter().filter(|e| e.day == day).collect();

                let mut dots = row().gap(3.0).align(Align::Center);
                for ev in day_events.iter().take(3) {
                    dots = dots.child(el().size(5.0, 5.0).radius(2.5).fill(if is_sel {
                        c.on_accent
                    } else {
                        tone_color(t, ev.tone)
                    }));
                }

                let base_bg = if is_sel { c.accent } else { c.sunken };
                let mut cell = col()
                    .key(format!("{}:d{day}", self.key))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(format!("{month_name} {day}"))
                    .selected(is_sel)
                    .w(0.0)
                    .grow(1.0)
                    .h(44.0)
                    .pad(5.0)
                    .gap(4.0)
                    .radius(t.radii.small)
                    .fill(base_bg)
                    .border(1.0, if is_sel { c.accent } else { c.line })
                    .hover_fill(if is_sel {
                        c.accent_hover
                    } else {
                        hover_surface(t, c.sunken)
                    })
                    .pressed_fill(if is_sel {
                        c.accent_hover
                    } else {
                        held_surface(t, c.sunken)
                    })
                    .animate(quick(t))
                    .child(
                        text(day.to_string())
                            .font_size(t.text.xs.size)
                            .weight(if is_sel {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.medium
                            })
                            .color(if is_sel { c.on_accent } else { c.text_strong }),
                    )
                    .child(dots);
                if let Some(ref on_sel) = self.on_select_day {
                    let f = Rc::clone(on_sel);
                    cell = cell.on_press_with(move |s, a| f(s, a, day));
                }
                week_row = week_row.child(pressable(t, cell, false));
            }
            weeks = weeks.child(week_row);
        }

        // Agenda strip for the selected day
        let day_agenda: Vec<&CalendarEvent> = self.events.iter().filter(|e| e.day == sel).collect();
        let mut agenda = card_frame(t, CardStyle::Sunken, col())
            .w_full()
            .pad(10.0)
            .gap(6.0)
            .child(
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(icon(Builtin::Calendar).size(12.0).color(c.text_muted).el())
                    .child(
                        text(format!("{month_name} {sel}"))
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    ),
            );
        if day_agenda.is_empty() {
            agenda = agenda.child(
                text("No events scheduled.")
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        } else {
            for ev in day_agenda {
                let colr = tone_color(t, ev.tone);
                agenda = agenda.child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(8.0)
                        .pad_xy(8.0, 5.0)
                        .radius(t.radii.small)
                        .fill(tone_tint(t, ev.tone))
                        .child(el().size(6.0, 6.0).radius(3.0).fill(colr).shrink(0.0))
                        .child(
                            text(ev.title.clone())
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong)
                                .grow(1.0),
                        )
                        .child(
                            text(ev.time.clone())
                                .w(44.0)
                                .shrink(0.0)
                                .text_align(TextAlign::End)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(tone_ink(t, ev.tone)),
                        ),
                );
            }
        }

        // Keep helper imports used cleanly
        let _ = (Cap::Round, held(t), slip_spring());

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Monthly schedule")
            .w_full()
            .gap(8.0)
            .child(header)
            .child(dow)
            .child(weeks)
            .child(agenda)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radar_polygon_places_top_vertex_on_vertical_axis() {
        let pts = radar_polygon(100.0, 100.0, 50.0, &[1.0, 0.5, 0.5, 1.0]);
        assert_eq!(pts.len(), 4);
        assert!((pts[0].x - 100.0).abs() < 1e-3);
        assert!((pts[0].y - 50.0).abs() < 1e-3);
    }

    #[test]
    fn funnel_conversions_measure_relative_to_top_stage() {
        let stages = [
            FunnelStage::new("Visits", 1000.0, Tone::Accent),
            FunnelStage::new("Signups", 250.0, Tone::Success),
            FunnelStage::new("Paid", 50.0, Tone::Warning),
        ];
        let conv = funnel_conversions(&stages);
        assert_eq!(conv, vec![100.0, 25.0, 5.0]);
    }

    #[test]
    fn candle_normalizes_high_and_low_bounds() {
        let c = Candle::new("Mon", 10.0, 8.0, 15.0, 12.0, 100.0);
        assert!(c.is_bullish());
        assert_eq!(c.high, 12.0);
        assert_eq!(c.low, 10.0);
    }
}
