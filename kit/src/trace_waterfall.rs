//! [`TraceWaterfall`]: the spans of a trace as a tree of rows, each with a bar placed on a time
//! axis by its start and its duration, coloured by its service.

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Family, Justify, Key, Role, TextAlign, col, el, row, text};

use crate::card::{CardStyle, card_frame};
use crate::chart_parts::{ChartLegend, LegendEntry};
use crate::data_theme::{DataTheme, ValueFormat};
use crate::divider::Divider;
use crate::look::{
    Handler, Travel, expand_body, hover, hover_selected, quick, row_chevron, scaled, selected_fill,
    switch_in,
};
use crate::tag::Tag;

/// One timed span of a [`TraceWaterfall`]. The spans are given in the order of the tree, a
/// span's children after it and one level deeper.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceSpan {
    /// What the app knows the span by.
    pub id: String,
    /// The operation (`"db.query"`).
    pub name: String,
    /// The service that ran it, which gives the bar its colour.
    pub service: Option<String>,
    /// How deep in the tree it is (`0` for the root).
    pub depth: usize,
    /// When it starts, ms from the start of the trace.
    pub start_ms: f64,
    /// How long it ran, ms.
    pub duration_ms: f64,
    /// Name and value pairs shown when the span is selected.
    pub attrs: Vec<(String, String)>,
}

impl TraceSpan {
    /// A span `id` named `name` at `depth`, from `start_ms` for `duration_ms`.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        depth: usize,
        start_ms: f64,
        duration_ms: f64,
    ) -> TraceSpan {
        TraceSpan {
            id: id.into(),
            name: name.into(),
            service: None,
            depth,
            start_ms: start_ms.max(0.0),
            duration_ms: duration_ms.max(0.0),
            attrs: Vec::new(),
        }
    }

    /// Sets the service that ran the span (`"postgres"`, `"gpu"`).
    pub fn service(mut self, name: impl Into<String>) -> Self {
        self.service = Some(name.into());
        self
    }

    /// Adds a name and value shown when the span is selected (`"db.rows"`, `"42"`).
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attrs.push((name.into(), value.into()));
        self
    }
}

/// Computes the total trace end time in milliseconds across `spans`.
pub fn trace_total_ms(spans: &[TraceSpan]) -> f64 {
    spans
        .iter()
        .map(|s| s.start_ms + s.duration_ms)
        .fold(0.0_f64, f64::max)
        .max(0.001)
}

/// The ticks of a time axis from 0 to `total`: a round step (1, 2 or 5 times a power of ten)
/// that gives about `count` of them, and the ticks it makes up to `total`.
pub fn trace_ticks(total: f64, count: usize) -> (f64, Vec<f64>) {
    let total = if total.is_finite() && total > 0.0 {
        total
    } else {
        1.0
    };
    let raw = total / count.max(1) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|m| m * mag)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * mag);
    let n = (total / step + 1e-9).floor() as usize;
    (step, (0..=n).map(|i| i as f64 * step).collect())
}

/// The words of a [`TraceWaterfall`], which the app gives (the kit has none of its own).
#[derive(Clone)]
pub struct TraceLabels {
    /// The heading of the column of span names.
    pub span: String,
    /// The heading of the column of durations, and the name of a span's duration.
    pub duration: String,
    /// The name of when a span starts.
    pub start: String,
    /// The name of how much of the trace a span takes.
    pub share: String,
    /// The name of the button that shows and hides a span's children.
    pub children: String,
    /// How a duration in ms is written; by default a number with two decimals, as the window
    /// writes numbers.
    pub ms: ValueFormat,
}

impl Default for TraceLabels {
    fn default() -> TraceLabels {
        TraceLabels {
            span: String::new(),
            duration: String::new(),
            start: String::new(),
            share: String::new(),
            children: String::new(),
            ms: ValueFormat::Number(2),
        }
    }
}

/// How wide the column of durations is at the default text size.
const DUR_W: f32 = 64.0;
/// How far a level of the tree is indented.
const INDENT: f32 = 14.0;
/// How wide the button that folds a span's children is.
const CHEVRON_W: f32 = 16.0;
/// How tall a row is at the default text size.
const ROW_H: f32 = 30.0;

/// The spans of a trace as a tree of rows: a span's name, indented under its parent, beside a
/// bar placed on a time axis by its start and its duration and coloured by its service. A span
/// with children folds them away under it, as every section of the kit opens and closes. The
/// pointer over a row reads out its duration and when it starts; the selected span is described
/// under the rows, with its attributes.
pub struct TraceWaterfall<S> {
    key: Key,
    label: String,
    spans: Vec<TraceSpan>,
    labels: TraceLabels,
    selected: Option<String>,
    hovered: Option<String>,
    collapsed: Vec<String>,
    label_width: f32,
    on_select: Option<Handler<S, String>>,
    on_toggle: Option<Handler<S, String>>,
    on_hover: Option<Handler<S, Option<String>>>,
}

/// What every row of one waterfall shares.
struct Ctx<'a> {
    key: &'a str,
    total: f64,
    services: &'a [String],
    colors: &'a [Color],
    /// Where the subtree of each span ends: the place of the first span after it.
    ends: &'a [usize],
}

/// Where the subtree of each span ends: the place of the first span after it, which is not
/// deeper than the span.
fn subtree_ends(spans: &[TraceSpan]) -> Vec<usize> {
    let mut ends = vec![spans.len(); spans.len()];
    let mut open: Vec<usize> = Vec::new();
    for (j, sp) in spans.iter().enumerate() {
        while let Some(&i) = open.last()
            && spans[i].depth >= sp.depth
        {
            ends[i] = j;
            open.pop();
        }
        open.push(j);
    }
    ends
}

impl<S: 'static> TraceWaterfall<S> {
    /// A waterfall named `label` (for tools) of `spans`, in the order of the tree.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        spans: impl IntoIterator<Item = TraceSpan>,
    ) -> TraceWaterfall<S> {
        TraceWaterfall {
            key: key.into(),
            label: label.into(),
            spans: spans.into_iter().collect(),
            labels: TraceLabels::default(),
            selected: None,
            hovered: None,
            collapsed: Vec::new(),
            label_width: 220.0,
            on_select: None,
            on_toggle: None,
            on_hover: None,
        }
    }

    /// Sets the words of the waterfall.
    pub fn labels(mut self, labels: TraceLabels) -> Self {
        self.labels = labels;
        self
    }

    /// The span shown as selected, and described under the rows.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// The span the pointer is over, whose duration and start are read out beside its bar.
    pub fn hovered(mut self, id: Option<impl Into<String>>) -> Self {
        self.hovered = id.map(Into::into);
        self
    }

    /// The spans whose children are folded away.
    pub fn collapsed(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.collapsed = ids.into_iter().map(Into::into).collect();
        self
    }

    /// How wide the column of span names is, px (220 unless told otherwise).
    pub fn label_width(mut self, px: f32) -> Self {
        self.label_width = px.clamp(120.0, 360.0);
        self
    }

    /// Runs with the id of a span when its row is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Runs with the id of a span when its children are folded or shown.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Runs with `Some(id)` when the pointer comes onto a span's row and `None` when it leaves
    /// the rows.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<String>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the waterfall element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let total = trace_total_ms(&self.spans);
        // Larger words get fewer ticks, so that their times stay apart.
        let count = (5.0 / scaled(t, 1.0)).round().clamp(2.0, 5.0) as usize;
        let (step, ticks) = trace_ticks(total, count);
        let mut services: Vec<String> = Vec::new();
        for sp in &self.spans {
            if let Some(svc) = &sp.service
                && !services.contains(svc)
            {
                services.push(svc.clone());
            }
        }
        let data = DataTheme::current();
        let colors: Vec<Color> = (0..services.len().max(1))
            .map(|i| data.series_color(t, i, services.len().max(1)))
            .collect();
        let ends = subtree_ends(&self.spans);
        let ctx = Ctx {
            key: &key,
            total,
            services: &services,
            colors: &colors,
            ends: &ends,
        };
        let pad = t.spacing.s3;
        let gap = t.spacing.s2;

        // The axis: a tick and its time at each step, along the room the bars have.
        let mut axis = row().w(0.0).grow(1.0).h_full().align(Align::End);
        for ms in &ticks {
            let span = (step.min(total - ms) / total) as f32;
            if span <= 0.0 {
                break;
            }
            let mut seg = row()
                .w(0.0)
                .grow(span)
                .min_w(0.0)
                .h_full()
                .align(Align::End)
                .child(el().w(1.0).h(6.0).shrink(0.0).fill(c.line_strong));
            seg = seg.child(
                text(self.labels.ms.format(cx, *ms))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .tabular_nums()
                    .wrap(false)
                    .pad_start(4.0)
                    .align_self(Align::Center),
            );
            axis = axis.child(seg);
        }
        let header = row()
            .w_full()
            .h(scaled(t, 34.0))
            .pad_xy(pad, 0.0)
            .gap(gap)
            .align(Align::Center)
            .fill(c.sunken)
            .child(
                text(self.labels.span.clone())
                    .w(scaled(t, self.label_width))
                    .shrink(0.0)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            )
            .child(axis)
            .child(
                text(self.labels.duration.clone())
                    .w(scaled(t, DUR_W))
                    .shrink(0.0)
                    .text_align(TextAlign::End)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            );

        // The lines of the ticks behind the rows, in the room the bars have.
        let mut grid = row()
            .absolute()
            .start(pad + scaled(t, self.label_width) + gap)
            .end(pad + scaled(t, DUR_W) + gap)
            .top(0.0)
            .bottom(0.0);
        for ms in &ticks {
            let span = (step.min(total - ms) / total) as f32;
            if span <= 0.0 {
                break;
            }
            grid = grid.child(
                row().w(0.0).grow(span).h_full().child(
                    el().w(1.0)
                        .h_full()
                        .shrink(0.0)
                        .fill(c.line.with_alpha(c.line.a * 0.6)),
                ),
            );
        }
        // The rows are a tree; the grid behind them is not a row of it.
        let mut rows = col()
            .key(format!("{key}:rows"))
            .role(Role::Tree)
            .label(self.label.clone())
            .w_full()
            .child(grid);
        let mut i = 0;
        while i < self.spans.len() {
            let (el, next) = self.subtree(cx, &ctx, i);
            rows = rows.child(el);
            i = next;
        }
        if let Some(f) = &self.on_hover {
            let f = Rc::clone(f);
            rows = rows.on_hover_with(move |s, a, over| {
                if !over {
                    f(s, a, None);
                }
            });
        }

        let mut legend_entries = Vec::new();
        for (svc, color) in services.iter().zip(&colors) {
            legend_entries.push(LegendEntry::new(svc.clone(), *color));
        }
        let active = self
            .hovered
            .as_deref()
            .or(self.selected.as_deref())
            .and_then(|id| self.spans.iter().find(|s| s.id == id))
            .and_then(|s| s.service.as_ref())
            .and_then(|svc| services.iter().position(|x| x == svc));
        let mut frame = col()
            .key(self.key.clone())
            .role(Role::Region)
            .label(self.label.clone())
            .w_full()
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(rows.pad_xy(0.0, 4.0));
        if !services.is_empty() {
            frame = frame.child(Divider::horizontal().build(cx)).child(
                row().w_full().pad_xy(pad, t.spacing.s2).child(
                    ChartLegend::new(format!("{key}:legend"), legend_entries)
                        .active(active)
                        .build(cx)
                        .w_full(),
                ),
            );
        }
        if let Some(sp) = self
            .selected
            .as_deref()
            .and_then(|id| self.spans.iter().find(|s| s.id == id))
        {
            frame = frame
                .child(Divider::horizontal().build(cx))
                .child(self.detail(cx, &ctx, sp));
        }
        card_frame(t, CardStyle::Panel, frame)
    }

    /// The row of span `i` and, under it, its children (built only while it is open: closing
    /// lets the ones shown leave); with the place of the span after them.
    fn subtree(&self, cx: &Cx, ctx: &Ctx, i: usize) -> (El<S>, usize) {
        let t = cx.theme();
        let sp = &self.spans[i];
        let end = ctx.ends[i];
        let has_kids = end > i + 1;
        let open = has_kids && !self.collapsed.contains(&sp.id);
        let line = self.row(cx, ctx, sp, has_kids.then_some(open));
        if !has_kids {
            return (line, end);
        }
        let kids = open.then(|| {
            let mut kids = col().w_full();
            let mut j = i + 1;
            while j < end {
                let (el, next) = self.subtree(cx, ctx, j);
                kids = kids.child(el);
                j = next;
            }
            // The line of the tree that runs down from the span's chevron along its children.
            let guide_x = t.spacing.s3 + sp.depth as f32 * INDENT + CHEVRON_W * 0.5;
            kids.child(
                el().absolute()
                    .start(guide_x)
                    .top(0.0)
                    .bottom(6.0)
                    .w(1.0)
                    .fill(t.colors.line_strong),
            )
        });
        let wrap = col().key(format!("{}:kids:{}", ctx.key, sp.id)).w_full();
        let body = expand_body(wrap, kids, t);
        (col().w_full().child(line).child(body), end)
    }

    /// The row of a span: its name and service, its bar, and its duration. `open` is `None`
    /// for a span with no children.
    fn row(&self, cx: &Cx, ctx: &Ctx, sp: &TraceSpan, open: Option<bool>) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let is_sel = self.selected.as_deref() == Some(sp.id.as_str());
        let is_hover = self.hovered.as_deref() == Some(sp.id.as_str());
        let color = sp
            .service
            .as_ref()
            .and_then(|svc| ctx.services.iter().position(|x| x == svc))
            .map_or(c.text_muted, |i| ctx.colors[i]);
        let ms = |v: f64| self.labels.ms.format(cx, v);

        let mut name = row()
            .w(scaled(t, self.label_width))
            .shrink(0.0)
            .h_full()
            .align(Align::Center)
            .gap(6.0)
            .pad_start(sp.depth as f32 * INDENT);
        name = match open {
            Some(open) => {
                let mut toggle = row()
                    .key(format!("{}:toggle:{}", ctx.key, sp.id))
                    .role(Role::Button)
                    .label(if self.labels.children.is_empty() {
                        sp.name.clone()
                    } else {
                        format!("{} {}", self.labels.children, sp.name)
                    })
                    .expanded(open)
                    .size(CHEVRON_W, CHEVRON_W)
                    .shrink(0.0)
                    .radius(t.radii.small)
                    .center();
                toggle = row_chevron(t, toggle, open);
                if let Some(f) = &self.on_toggle {
                    let f = Rc::clone(f);
                    let id = sp.id.clone();
                    toggle = toggle.on_press_with(move |s, a| f(s, a, id.clone()));
                }
                name.child(crate::look::pressable(t, toggle, false))
            }
            None => name.child(el().w(CHEVRON_W).shrink(0.0)),
        };
        name = name
            .child(el().size(8.0, 8.0).shrink(0.0).radius(2.0).fill(color))
            .child(
                text(sp.name.clone())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(if sp.depth == 0 {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.regular
                    })
                    .color(c.text_strong)
                    .max_lines(1)
                    .shrink(1.0)
                    .min_w(0.0),
            );
        if let Some(svc) = &sp.service {
            name = name.child(
                text(svc.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false)
                    .shrink(1.0)
                    .min_w(0.0),
            );
        }

        let start = (sp.start_ms / ctx.total).clamp(0.0, 1.0) as f32;
        let dur = ((sp.duration_ms / ctx.total) as f32).clamp(0.0, 1.0 - start);
        let tail = (1.0 - start - dur).max(0.0);
        let bar = el()
            .key(format!("{}:bar:{}", ctx.key, sp.id))
            .w(0.0)
            .grow(dur)
            .min_w(3.0)
            .h(if is_sel || is_hover { 14.0 } else { 10.0 })
            .radius(3.0)
            .fill(color)
            .border(
                1.0,
                if is_sel {
                    c.text_strong
                } else {
                    color.with_alpha(0.0)
                },
            )
            .animate(quick(t));
        let mut lead = row()
            .w(0.0)
            .grow(start)
            .h_full()
            .align(Align::Center)
            .justify(Justify::End);
        let mut rest = row().w(0.0).grow(tail).h_full().align(Align::Center);
        if is_hover {
            // The readout goes on the side with the more room.
            let chip = row()
                .key(format!("{}:readout", ctx.key))
                .h(scaled(t, 20.0))
                .pad_xy(6.0, 0.0)
                .gap(6.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(c.raised)
                .border(1.0, c.line)
                .shrink(0.0)
                .z_index(2)
                .child(
                    text(ms(sp.duration_ms))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .tabular_nums()
                        .wrap(false),
                )
                .child(
                    text(format!("+{}", ms(sp.start_ms)))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .tabular_nums()
                        .wrap(false),
                )
                .enter(weft::motion::Transition::fade(quick(t)).offset(0.0, 2.0));
            if tail >= start {
                rest = rest.child(chip.margin_start(6.0));
            } else {
                lead = lead.child(chip.margin_end(6.0));
            }
        }
        let timeline = row()
            .w(0.0)
            .grow(1.0)
            .h_full()
            .align(Align::Center)
            .child(lead)
            .child(bar)
            .child(rest);

        let mut line = row()
            .key(format!("{}:span:{}", ctx.key, sp.id))
            .role(Role::TreeItem)
            .label(format!("{} {}", sp.name, ms(sp.duration_ms)))
            .tree_level(u8::try_from(sp.depth + 1).unwrap_or(u8::MAX))
            .selected(is_sel)
            .w_full()
            .h(scaled(t, ROW_H))
            .pad_xy(t.spacing.s3, 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .fill(if is_sel {
                selected_fill(t)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
            .animate(quick(t))
            .child(name)
            .child(timeline)
            .child(
                text(ms(sp.duration_ms))
                    .w(scaled(t, DUR_W))
                    .shrink(0.0)
                    .text_align(TextAlign::End)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(if is_sel || is_hover {
                        c.text_strong
                    } else {
                        c.text_muted
                    })
                    .tabular_nums(),
            );
        if let Some(open) = open {
            line = line.expanded(open);
        }
        if let Some(f) = &self.on_hover {
            let f = Rc::clone(f);
            let id = sp.id.clone();
            line = line.on_hover_with(move |s, a, over| {
                if over {
                    f(s, a, Some(id.clone()));
                }
            });
        }
        if let Some(f) = &self.on_select {
            let f = Rc::clone(f);
            let id = sp.id.clone();
            line = line.on_press_with(move |s, a| f(s, a, id.clone()));
        }
        crate::look::pressable(t, line, false)
    }

    /// The selected span: its name and service, its duration, start and share of the trace,
    /// and its attributes; it slips in when another span is selected.
    fn detail(&self, cx: &Cx, ctx: &Ctx, sp: &TraceSpan) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let ms = |v: f64| self.labels.ms.format(cx, v);
        let fact = |name: &str, value: String| {
            col()
                .gap(2.0)
                .child(
                    text(name.to_string())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                )
                .child(
                    text(value)
                        .family(Family::Mono)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .tabular_nums(),
                )
        };
        let share = cx.percent(sp.duration_ms / ctx.total, 1);
        let mut head = row().w_full().gap(t.spacing.s2).align(Align::Center).child(
            text(sp.name.clone())
                .family(Family::Mono)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        if let Some(svc) = &sp.service {
            head = head.child(Tag::new(svc.clone()).build(cx));
        }
        let facts = row()
            .w_full()
            .gap(t.spacing.s6)
            .child(fact(&self.labels.duration, ms(sp.duration_ms)))
            .child(fact(&self.labels.start, format!("+{}", ms(sp.start_ms))))
            .child(fact(&self.labels.share, share));
        let mut body = col()
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s3)
            .child(head)
            .child(facts);
        if !sp.attrs.is_empty() {
            let mut attrs = col().w_full().gap(4.0);
            for (k, v) in &sp.attrs {
                attrs = attrs.child(
                    row()
                        .w_full()
                        .gap(t.spacing.s3)
                        .child(
                            text(k.clone())
                                .w(scaled(t, self.label_width * 0.6))
                                .shrink(0.0)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        )
                        .child(
                            text(v.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_body)
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                );
            }
            body = body.child(attrs);
        }
        let wrap = col().key(format!("{}:detail", ctx.key)).w_full();
        expand_body(
            wrap,
            Some(switch_in(
                format!("{}:detail:{}", ctx.key, sp.id),
                Travel::Fade,
                t,
                body.selectable(),
            )),
            t,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_total_ms_finds_max_span_end() {
        let spans = vec![
            TraceSpan::new("a", "root", 0, 0.0, 8.2),
            TraceSpan::new("b", "db", 1, 1.5, 4.1),
            TraceSpan::new("c", "tail", 1, 6.0, 3.5),
        ];
        assert!((trace_total_ms(&spans) - 9.5).abs() < 1e-6);
    }

    #[test]
    fn the_axis_steps_are_round_and_stop_at_the_end() {
        let (step, ticks) = trace_ticks(2.39, 5);
        assert!((step - 0.5).abs() < 1e-9, "{step}");
        assert_eq!(ticks.len(), 5);
        assert!((ticks[4] - 2.0).abs() < 1e-9);
        let (step, ticks) = trace_ticks(1000.0, 5);
        assert!((step - 200.0).abs() < 1e-9, "{step}");
        assert_eq!(ticks.len(), 6);
    }

    #[test]
    fn a_subtree_ends_at_the_first_span_not_deeper_than_it() {
        let spans: Vec<TraceSpan> = [0, 1, 2, 2, 1, 0, 1]
            .iter()
            .enumerate()
            .map(|(i, &d)| TraceSpan::new(i.to_string(), "s", d, 0.0, 1.0))
            .collect();
        assert_eq!(subtree_ends(&spans), [5, 4, 3, 4, 5, 7, 7]);
    }
}
