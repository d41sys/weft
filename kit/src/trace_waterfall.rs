//! Distributed trace span waterfall [`TraceWaterfall`]: indented span tree on the left,
//! time-axis ruler across the top, proportional
//! offset/duration bars with semantic tones, and clickable span selection.

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Family, Key, Role, col, el, row, text};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{Handler, held, hover, pressable, quick, selected_fill, tone_color};

/// One timed span in a [`TraceWaterfall`].
#[derive(Clone, Debug, PartialEq)]
pub struct TraceSpan {
    /// Stable span identifier.
    pub id: String,
    /// Operation or service label (e.g. `"db.query"`, `"metal.encode"`).
    pub name: String,
    /// Optional service / tag chip beside the name.
    pub service: Option<String>,
    /// Nesting depth (`0` = root span).
    pub depth: usize,
    /// Start offset in milliseconds from trace start (`>= 0.0`).
    pub start_ms: f64,
    /// Span duration in milliseconds (`>= 0.0`).
    pub duration_ms: f64,
    /// Semantic color tone for the timing bar.
    pub tone: Tone,
}

impl TraceSpan {
    /// Creates a trace span.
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
            tone: Tone::Accent,
        }
    }

    /// Sets the service badge (e.g. `"postgres"`, `"gpu"`).
    pub fn service(mut self, name: impl Into<String>) -> Self {
        self.service = Some(name.into());
        self
    }

    /// Sets the bar's semantic [`Tone`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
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

/// Distributed trace waterfall chart with selectable spans and time-axis ruler.
pub struct TraceWaterfall<S> {
    key: Key,
    spans: Vec<TraceSpan>,
    selected: Option<String>,
    label_width: f32,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> TraceWaterfall<S> {
    /// Creates a trace waterfall from `spans`.
    pub fn new(
        key: impl Into<Key>,
        spans: impl IntoIterator<Item = TraceSpan>,
    ) -> TraceWaterfall<S> {
        TraceWaterfall {
            key: key.into(),
            spans: spans.into_iter().collect(),
            selected: None,
            label_width: 210.0,
            on_select: None,
        }
    }

    /// Highlights the currently selected span ID.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Sets the left span-label column width in logical px (default `210.0`).
    pub fn label_width(mut self, px: f32) -> Self {
        self.label_width = px.clamp(120.0, 360.0);
        self
    }

    /// Called with the clicked span ID.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the waterfall element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let total = trace_total_ms(&self.spans);

        // Ruler header with 0%, 25%, 50%, 75%, 100% ticks
        let mut ruler = row().w(0.0).grow(1.0).h_full().align(Align::Center);
        for tick in 0..4 {
            let ms = total * (tick as f64 / 4.0);
            ruler = ruler.child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .h_full()
                    .align(Align::Center)
                    .child(el().w(1.0).h(12.0).fill(c.line))
                    .child(
                        text(format!("{ms:.1}ms"))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .margin_xy(4.0, 0.0),
                    ),
            );
        }

        let header = row()
            .w_full()
            .h(28.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .child(
                text("Span / Service")
                    .w(self.label_width)
                    .shrink(0.0)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            )
            .child(ruler)
            .child(
                text(format!("{total:.2}ms"))
                    .w(54.0)
                    .shrink(0.0)
                    .text_align(weft::TextAlign::End)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );

        let mut rows_col = col().w_full();
        for (i, sp) in self.spans.into_iter().enumerate() {
            if i > 0 {
                rows_col = rows_col.child(Divider::horizontal().build(cx));
            }
            let is_sel = self.selected.as_deref() == Some(sp.id.as_str());
            let start_frac = (sp.start_ms / total).clamp(0.0, 1.0) as f32;
            let dur_frac =
                ((sp.duration_ms / total) as f32).clamp(0.015, (1.0 - start_frac).max(0.015));
            let tail_frac = (1.0 - start_frac - dur_frac).max(0.0);
            let bar_col = tone_color(t, sp.tone);
            let indent = (sp.depth as f32 * 12.0).min(48.0);

            let mut name_cell = row()
                .w(self.label_width)
                .shrink(0.0)
                .align(Align::Center)
                .gap(6.0);
            if indent > 0.0 {
                name_cell = name_cell.child(el().w(indent).h(1.0).shrink(0.0));
            }
            name_cell = name_cell
                .child(
                    el().size(6.0, 6.0)
                        .radius(t.radii.pill)
                        .fill(bar_col)
                        .shrink(0.0),
                )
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
                        .wrap(false),
                );
            if let Some(svc) = &sp.service {
                name_cell = name_cell.child(
                    text(svc.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                );
            }

            let timeline = row()
                .w(0.0)
                .grow(1.0)
                .h(20.0)
                .align(Align::Center)
                .child(el().w(0.0).grow(start_frac))
                .child(
                    el().w(0.0)
                        .grow(dur_frac)
                        .min_w(4.0)
                        .h(12.0)
                        .radius(t.radii.small)
                        .fill(bar_col),
                )
                .child(el().w(0.0).grow(tail_frac));

            let mut item_row = row()
                .key(format!("{key_str}:span:{}", sp.id))
                .role(Role::ListItem)
                .label(format!("{} ({:.2}ms)", sp.name, sp.duration_ms))
                .selected(is_sel)
                .w_full()
                .h(30.0)
                .pad_xy(t.spacing.s3, 0.0)
                .gap(8.0)
                .align(Align::Center)
                .fill(if is_sel {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel {
                    crate::look::hover_selected(t)
                } else {
                    hover(t)
                })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(name_cell)
                .child(timeline)
                .child(
                    text(format!("{:.2}ms", sp.duration_ms))
                        .w(54.0)
                        .shrink(0.0)
                        .text_align(weft::TextAlign::End)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );

            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let id = sp.id;
                item_row = item_row.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            rows_col = rows_col.child(pressable(t, item_row, false));
        }

        card_frame(
            t,
            CardStyle::Panel,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Trace waterfall")
                .w_full()
                .clip()
                .child(header)
                .child(Divider::horizontal().build(cx))
                .child(rows_col),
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
}
