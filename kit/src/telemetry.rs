//! Dashboard telemetry strips:
//! - [`Tracker`]: uptime / daily health bar strip (`99.98% uptime`)
//! - [`DeltaBar`]: bidirectional positive/negative change bar centered at `0`
//! - [`CategoryBar`]: proportional multi-segment breakdown bar with legend

use std::rc::Rc;

use weft::{
    Act, Align, Color, Cx, El, Family, Justify, Key, Role, TextAlign, col, el, row, text, wrap_row,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{
    Handler, Press, Pressing, gentle, held, hover, hover_selected, hover_surface, pressable, quick,
    selected_fill, tone_color,
};
use crate::tag::{Tag, TagSize};

/// One day / bucket inside a [`Tracker`] uptime strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackerSlice {
    /// Semantic health tone (`Success`, `Warning`, `Danger`, `Neutral`, `Accent`).
    pub tone: Tone,
    /// Accessible description for this bucket (e.g. `"Dec 5 — Operational"`).
    pub label: String,
}

impl TrackerSlice {
    /// Creates a tracker slice with `tone` and accessible `label`.
    pub fn new(tone: Tone, label: impl Into<String>) -> TrackerSlice {
        TrackerSlice {
            tone,
            label: label.into(),
        }
    }
}

/// Horizontal uptime / health status bar strip.
pub struct Tracker<S = ()> {
    key: Key,
    label: String,
    summary: Option<String>,
    slices: Vec<TrackerSlice>,
    height_ratios: Vec<f32>,
    height: f32,
    show_header: bool,
    selected: Option<usize>,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> Tracker<S> {
    /// Creates a tracker strip with `label` and ordered `slices`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        slices: impl IntoIterator<Item = TrackerSlice>,
    ) -> Tracker<S> {
        Tracker {
            key: key.into(),
            label: label.into(),
            summary: None,
            slices: slices.into_iter().collect(),
            height_ratios: Vec::new(),
            height: 26.0,
            show_header: true,
            selected: None,
            on_select: None,
        }
    }

    /// Optional right-aligned summary readout (e.g. `"99.98% uptime"`).
    pub fn summary(mut self, words: impl Into<String>) -> Self {
        self.summary = Some(words.into());
        self
    }

    /// Sets the vertical pill height in logical px (default `26.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(12.0, 80.0);
        self
    }

    /// Sets optional per-slice relative bar heights in `0.15..=1.0` (useful for latency strips).
    pub fn height_ratios(mut self, ratios: impl IntoIterator<Item = f32>) -> Self {
        self.height_ratios = ratios.into_iter().collect();
        self
    }

    /// Shows or hides the built-in title and summary header row (default `true`).
    pub fn show_header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    /// Highlights the slice at `index` as active/inspected.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Called when a slice bar is clicked.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the tracker element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let interactive =
            self.on_select.is_some() || self.selected.is_some() || !self.height_ratios.is_empty();

        let mut bars = row()
            .w_full()
            .h(self.height)
            .gap(3.0)
            .align(if interactive {
                Align::End
            } else {
                Align::Stretch
            });
        for (i, sl) in self.slices.into_iter().enumerate() {
            let base_col = if sl.tone == Tone::Neutral {
                c.line_strong
            } else {
                tone_color(t, sl.tone)
            };
            if interactive {
                let is_sel = self.selected == Some(i);
                let frac = self
                    .height_ratios
                    .get(i)
                    .copied()
                    .unwrap_or(1.0)
                    .clamp(0.15, 1.0);
                let bh = (frac * self.height).round();
                let fill_col = if is_sel {
                    base_col
                } else {
                    base_col.with_alpha(if t.scheme.is_dark() { 0.80 } else { 0.85 })
                };
                let mut slot = col()
                    .key(format!("{}:s{i}", self.key))
                    .role(Role::Button)
                    .press(t, Press::Standard)
                    .label(sl.label)
                    .grow(1.0)
                    .h(self.height)
                    .justify(Justify::End)
                    .child(
                        el().w_full()
                            .h(bh)
                            .radius(t.radii.small)
                            .fill(fill_col)
                            .hover_fill(if is_sel {
                                hover_surface(t, base_col)
                            } else {
                                base_col
                            })
                            .border(
                                if is_sel { 1.5 } else { 0.0 },
                                if is_sel {
                                    c.text_strong
                                } else {
                                    Color::TRANSPARENT
                                },
                            )
                            .animate(quick(t)),
                    );
                if let Some(cb) = self.on_select.clone() {
                    slot = slot.on_press_with(move |s, a| cb(s, a, i));
                }
                bars = bars.child(pressable(t, slot, false));
            } else {
                bars = bars.child(
                    el().key(format!("{}:s{i}", self.key))
                        .label(sl.label)
                        .w(0.0)
                        .grow(1.0)
                        .h_full()
                        .radius(t.radii.small)
                        .fill(base_col),
                );
            }
        }

        if !self.show_header {
            return bars.key(self.key).role(Role::Group).label(self.label);
        }

        let mut head = row().w_full().align(Align::Center).child(
            text(self.label.clone())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(c.text_strong)
                .grow(1.0),
        );
        if let Some(sum) = self.summary {
            head = head.child(
                text(sum)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(6.0)
            .child(head)
            .child(bars)
    }
}

/// Bidirectional positive/negative change bar centered at `0`.
pub struct DeltaBar {
    key: Key,
    label: String,
    value: f64,
    max_abs: f64,
    increase_is_positive: bool,
}

impl DeltaBar {
    /// Creates a delta bar for signed `value` (default scale `-100.0..=100.0`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: f64) -> DeltaBar {
        DeltaBar {
            key: key.into(),
            label: label.into(),
            value,
            max_abs: 100.0,
            increase_is_positive: true,
        }
    }

    /// Sets the maximum absolute scale value (default `100.0`).
    pub fn max_abs(mut self, max: f64) -> Self {
        self.max_abs = max.abs().max(1.0);
        self
    }

    /// When `false`, negative deltas are colored green (e.g. latency reduction).
    pub fn increase_is_positive(mut self, positive: bool) -> Self {
        self.increase_is_positive = positive;
        self
    }

    /// Normalized signed fraction in `[-1.0, 1.0]`.
    pub fn fraction(&self) -> f32 {
        (self.value / self.max_abs).clamp(-1.0, 1.0) as f32
    }

    /// Builds the delta bar element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let frac = self.fraction();
        let good = if self.increase_is_positive {
            frac >= 0.0
        } else {
            frac <= 0.0
        };
        let bar_col = if frac.abs() < 1e-4 {
            c.text_muted
        } else if good {
            c.success
        } else {
            c.danger
        };
        let mag = frac.abs();

        let left_half = row()
            .w(0.0)
            .grow(1.0)
            .h(8.0)
            .child(el().w(0.0).grow(1.0 - if frac < 0.0 { mag } else { 0.0 }))
            .child(
                el().w(0.0)
                    .grow(if frac < 0.0 { mag } else { 0.0 })
                    .h_full()
                    .radius(t.radii.pill)
                    .fill(bar_col),
            );
        let right_half = row()
            .w(0.0)
            .grow(1.0)
            .h(8.0)
            .child(
                el().w(0.0)
                    .grow(if frac > 0.0 { mag } else { 0.0 })
                    .h_full()
                    .radius(t.radii.pill)
                    .fill(bar_col),
            )
            .child(el().w(0.0).grow(1.0 - if frac > 0.0 { mag } else { 0.0 }));

        let track = row()
            .w_full()
            .h(12.0)
            .align(Align::Center)
            .pad_xy(2.0, 0.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.pill)
            .child(left_half)
            .child(el().w(1.5).h(12.0).fill(c.text_muted).shrink(0.0))
            .child(right_half);

        let sign = if self.value > 0.0 { "+" } else { "" };
        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label.clone())
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text(self.label)
                            .font_size(t.text.xs.size)
                            .color(c.text_body)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("{sign}{:.1}%", self.value))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(bar_col),
                    ),
            )
            .child(track)
    }
}

/// One proportional category in a [`CategoryBar`].
#[derive(Clone, Debug)]
pub struct CategorySlice {
    /// Legend label (e.g. `"Apps"`, `"System"`).
    pub label: String,
    /// Non-negative numeric value.
    pub value: f64,
    /// Optional explicit color (defaults to semantic tone or palette).
    pub color: Option<Color>,
    /// Optional semantic tone resolved through the active theme.
    pub tone: Option<Tone>,
    /// Optional formatted readout (e.g. `"48 GB"`).
    pub detail: Option<String>,
}

impl CategorySlice {
    /// Creates a category slice with `label` and `value`.
    pub fn new(label: impl Into<String>, value: f64) -> CategorySlice {
        CategorySlice {
            label: label.into(),
            value: value.max(0.0),
            color: None,
            tone: None,
            detail: None,
        }
    }

    /// Sets an explicit segment color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets a semantic [`Tone`] resolved from the active theme.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets a formatted readout shown in the legend.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }
}

/// Computes `(allocated, remaining, utilization_pct)` for `slices` against `cap`.
///
/// `remaining` is clamped to `0.0` when `allocated > cap`; `utilization_pct` may exceed `100.0`
/// when over cap.
pub fn category_cap_summary(slices: &[CategorySlice], cap: f32) -> (f64, f64, f64) {
    let cap = f64::from(cap.max(0.0));
    let allocated: f64 = slices.iter().map(|s| s.value.max(0.0)).sum();
    let remaining = (cap - allocated).max(0.0);
    let pct = if cap > 0.0 {
        (allocated / cap) * 100.0
    } else {
        0.0
    };
    (allocated, remaining, pct)
}

fn format_category_amount(value: f64, currency: Option<&str>, unit: Option<&str>) -> String {
    match (currency, unit) {
        (Some(sym), Some(u)) => format!("{sym}{value:.0} {u}"),
        (Some(sym), None) => format!("{sym}{value:.0}"),
        (None, Some(u)) => format!("{value:.0} {u}"),
        (None, None) => format!("{value:.0}"),
    }
}

/// Proportional multi-segment breakdown bar (for storage, capacity, and quota readouts).
///
/// Use [`CategoryBar::cap`], [`CategoryBar::currency`] / [`CategoryBar::unit`],
/// [`CategoryBar::selected`], and [`CategoryBar::on_select`] for interactive budget or quota
/// allocation telemetry.
pub struct CategoryBar<S = ()> {
    key: Key,
    label: String,
    slices: Vec<CategorySlice>,
    height: f32,
    custom_height: bool,
    cap: Option<f32>,
    total: Option<f64>,
    show_legend: bool,
    headline: Option<String>,
    free: Option<(String, String)>,
    currency: Option<String>,
    unit: Option<String>,
    selected: Option<usize>,
    on_select: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> CategoryBar<S> {
    /// Creates a category breakdown bar from `slices`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        slices: impl IntoIterator<Item = CategorySlice>,
    ) -> CategoryBar<S> {
        CategoryBar {
            key: key.into(),
            label: label.into(),
            slices: slices.into_iter().collect(),
            height: 10.0,
            custom_height: false,
            cap: None,
            total: None,
            show_legend: true,
            headline: None,
            free: None,
            currency: None,
            unit: None,
            selected: None,
            on_select: None,
        }
    }

    /// Sets the bar thickness in logical px (default `10.0`, or `14.0` when [`Self::cap`] is set).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(6.0, 24.0);
        self.custom_height = true;
        self
    }

    /// Sets an optional total quota or budget cap, enabling allocated / remaining / over-budget
    /// header telemetry and headroom track scaling.
    pub fn cap(mut self, cap: f32) -> Self {
        self.cap = Some(cap.max(1.0));
        self
    }

    /// Sets an explicit denominator for the compact strip so remaining headroom is rendered on a
    /// sunken track without wrapping the bar in the full [`Self::cap`] card.
    pub fn total(mut self, total: f64) -> Self {
        self.total = Some(total.max(1.0));
        self
    }

    /// Shows or hides the legend beneath the compact strip (default `true`).
    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    /// A line over the compact strip that says how much is used ("42 GB of 100 GB used"); in the
    /// danger colour once the slices are more than [`Self::total`].
    pub fn headline(mut self, words: impl Into<String>) -> Self {
        self.headline = Some(words.into());
        self
    }

    /// Ends the legend with what is left of [`Self::total`]: its word ("Free") and how much
    /// ("58 GB"). Not shown when nothing is.
    pub fn free(mut self, label: impl Into<String>, detail: impl Into<String>) -> Self {
        self.free = Some((label.into(), detail.into()));
        self
    }

    /// Sets a leading currency symbol (e.g. `"$"`, `"€"`) used when formatting slice and cap
    /// amounts.
    pub fn currency(mut self, symbol: impl Into<String>) -> Self {
        self.currency = Some(symbol.into());
        self
    }

    /// Sets a trailing unit suffix (e.g. `"GB"`, `"tok"`) used when formatting slice and cap
    /// amounts.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Highlights the slice at `idx` and dims unselected slices.
    pub fn selected(mut self, idx: Option<usize>) -> Self {
        self.selected = idx;
        self
    }

    /// Called when a slice row or legend chip is pressed to highlight or clear it.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the category bar with legend or interactive cap breakdown.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let palette = [
            c.accent,
            c.success,
            c.warning,
            c.danger,
            c.text_muted,
            c.line_strong,
        ];
        let resolve_color = |i: usize, sl: &CategorySlice| -> Color {
            sl.color
                .or_else(|| sl.tone.map(|tone| tone_color(t, tone)))
                .unwrap_or(palette[i % palette.len()])
        };

        if let Some(cap) = self.cap {
            let (allocated, remaining, pct) = category_cap_summary(&self.slices, cap);
            let cap_f64 = f64::from(cap);
            let denom = cap_f64.max(allocated).max(1.0);
            let track_h = if self.custom_height {
                self.height
            } else {
                14.0
            };

            let mut bar_track = row()
                .w_full()
                .h(track_h)
                .gap(2.0)
                .pad(2.0)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .border(1.0, c.line);

            for (i, sl) in self.slices.iter().enumerate() {
                if sl.value <= 0.0 {
                    continue;
                }
                let active = self.selected.is_none() || self.selected == Some(i);
                let col_s = resolve_color(i, sl);
                bar_track = bar_track.child(
                    el().grow((sl.value / denom) as f32)
                        .h_full()
                        .radius(t.radii.pill)
                        .fill(if active {
                            col_s
                        } else {
                            col_s.with_alpha(0.28)
                        })
                        .animate(gentle(t)),
                );
            }
            if remaining > 0.0 {
                bar_track = bar_track.child(el().grow((remaining / denom) as f32).h_full());
            }

            let cur = self.currency.as_deref();
            let unit = self.unit.as_deref();
            let mut rows = col().w_full().gap(4.0).hover_group();
            for (i, sl) in self.slices.iter().enumerate() {
                let is_sel = self.selected == Some(i);
                let next = if is_sel { None } else { Some(i) };
                let share = (sl.value / cap_f64) * 100.0;
                let col_s = resolve_color(i, sl);
                let amount_str = sl
                    .detail
                    .clone()
                    .unwrap_or_else(|| format_category_amount(sl.value, cur, unit));
                let mut item = pressable(
                    t,
                    row()
                        .key(format!("{}:cat:{i}", self.key))
                        .role(Role::Button)
                        .label(format!("Highlight {}", sl.label))
                        .w_full()
                        .pad_xy(8.0, 6.0)
                        .gap(8.0)
                        .align(Align::Center)
                        .radius(t.radii.medium)
                        .fill(if is_sel {
                            selected_fill(t)
                        } else {
                            Color::TRANSPARENT
                        })
                        .animate(crate::look::quick(t))
                        .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                        .pressed_fill(held(t))
                        .border(
                            1.0,
                            if is_sel {
                                c.line_strong
                            } else {
                                Color::TRANSPARENT
                            },
                        )
                        .child(el().size(8.0, 8.0).radius(t.radii.pill).fill(col_s))
                        .child(
                            text(sl.label.clone())
                                .font_size(t.text.sm.size)
                                .weight(if is_sel {
                                    t.text.weight.semibold
                                } else {
                                    t.text.weight.regular
                                })
                                .color(c.text_strong)
                                .grow(1.0),
                        )
                        .child(
                            text(format!("{share:.0}%"))
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted)
                                .w(36.0)
                                .text_align(TextAlign::Right),
                        )
                        .child(
                            text(amount_str)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong)
                                .w(60.0)
                                .text_align(TextAlign::Right),
                        ),
                    false,
                );
                if let Some(cb) = self.on_select.clone() {
                    item = item.on_press_with(move |s, a| cb(s, a, next));
                }
                rows = rows.child(item);
            }

            let over = (allocated - cap_f64).max(0.0);
            let status_copy = if over > 0.0 {
                format!(
                    "{} over {} cap",
                    format_category_amount(over, cur, unit),
                    format_category_amount(cap_f64, cur, unit),
                )
            } else {
                format!(
                    "{} remaining of {} cap",
                    format_category_amount(remaining, cur, unit),
                    format_category_amount(cap_f64, cur, unit),
                )
            };
            let pct_tone = if pct > 90.0 {
                Tone::Danger
            } else if pct > 75.0 {
                Tone::Warning
            } else {
                Tone::Success
            };

            return card_frame(
                t,
                CardStyle::Raised,
                col()
                    .key(self.key)
                    .role(Role::Region)
                    .label(self.label.clone())
                    .w_full()
                    .pad(t.spacing.s4)
                    .gap(12.0)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(2.0)
                                    .child(
                                        text(self.label)
                                            .font_size(t.text.sm.size)
                                            .weight(t.text.weight.semibold)
                                            .color(c.text_strong),
                                    )
                                    .child(
                                        text(status_copy).font_size(t.text.xs.size).color(
                                            if over > 0.0 { c.danger } else { c.text_muted },
                                        ),
                                    ),
                            )
                            .child(
                                text(format_category_amount(allocated, cur, unit))
                                    .family(Family::Mono)
                                    .font_size(t.text.md.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            )
                            .child(
                                Tag::new(format!("{pct:.0}%"))
                                    .tone(pct_tone)
                                    .size(TagSize::Small)
                                    .build(cx),
                            ),
                    )
                    .child(bar_track)
                    .child(rows),
            );
        }

        let sum: f64 = self.slices.iter().map(|s| s.value).sum();
        let total = self.total.map_or_else(|| sum.max(1e-9), |cap| cap.max(sum));
        let over = self.total.is_some_and(|cap| sum > cap);
        let interactive = self.on_select.is_some() || self.selected.is_some();
        let cur = self.currency.as_deref();
        let unit = self.unit.as_deref();

        let mut strip = row()
            .w_full()
            .h(self.height)
            .gap(2.0)
            .radius(t.radii.pill)
            .clip();
        if self.total.is_some() {
            strip = strip.fill(c.sunken).border(1.0, c.line);
        }
        let mut legend = wrap_row().w_full().gap(t.spacing.s3);
        let entry = |dot: Color, label: String, detail: String| {
            row()
                .align(Align::Center)
                .gap(5.0)
                .child(el().size(8.0, 8.0).radius(t.radii.pill).fill(dot))
                .child(text(label).font_size(t.text.xs.size).color(c.text_body))
                .child(
                    text(detail)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                )
        };

        for (i, sl) in self.slices.iter().enumerate() {
            let colr = resolve_color(i, sl);
            let active = self.selected.is_none() || self.selected == Some(i);
            let frac = (sl.value / total) as f32;
            if frac > 0.0 {
                let mut seg = el()
                    .w(0.0)
                    .grow(frac)
                    // A sliver is still seen.
                    .min_w(3.0)
                    .h_full()
                    .fill(if active { colr } else { colr.with_alpha(0.28) });
                if self.total.is_some() {
                    seg = seg.animate(gentle(t));
                }
                strip = strip.child(seg);
            }
            if !self.show_legend {
                continue;
            }
            let detail = sl.detail.clone().unwrap_or_else(|| {
                if cur.is_some() || unit.is_some() {
                    format_category_amount(sl.value, cur, unit)
                } else {
                    format!("{:.0}%", (sl.value / total) * 100.0)
                }
            });
            let chip = entry(colr, sl.label.clone(), detail);
            if interactive {
                let is_sel = self.selected == Some(i);
                let next = if is_sel { None } else { Some(i) };
                let mut btn = pressable(
                    t,
                    chip.key(format!("{}:cat:{i}", self.key))
                        .role(Role::Button)
                        .press(t, Press::Standard)
                        .label(format!("Highlight {}", sl.label))
                        .pad_xy(6.0, 2.0)
                        .radius(t.radii.small)
                        .fill(if is_sel {
                            selected_fill(t)
                        } else {
                            Color::TRANSPARENT
                        })
                        .animate(crate::look::quick(t))
                        .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                        .pressed_fill(held(t)),
                    false,
                );
                if let Some(cb) = self.on_select.clone() {
                    btn = btn.on_press_with(move |s, a| cb(s, a, next));
                }
                legend = legend.child(btn);
            } else {
                legend = legend.child(chip);
            }
        }
        if self.total.is_some() && sum < total {
            let rem = ((total - sum) / total) as f32;
            if rem > 0.001 {
                strip = strip.child(el().w(0.0).grow(rem).h_full());
            }
            if let Some((label, detail)) = self.free {
                legend = legend.child(entry(c.line_strong, label, detail));
            }
        }

        let key = self.key.clone();
        let mut root = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(8.0);
        if let Some(words) = self.headline {
            root = root.value_text(words.clone()).child(
                text(words)
                    .key(format!("{key}:headline"))
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(if over { c.danger } else { c.text_strong }),
            );
        }
        root = root.child(strip);
        if self.show_legend {
            root = root.child(legend);
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delta_bar_clamps_signed_fraction() {
        assert!((DeltaBar::new("d", "x", 50.0).fraction() - 0.5).abs() < 1e-6);
        assert!((DeltaBar::new("d", "x", -25.0).fraction() + 0.25).abs() < 1e-6);
        assert_eq!(DeltaBar::new("d", "x", 240.0).fraction(), 1.0);
        assert_eq!(DeltaBar::new("d", "x", -240.0).fraction(), -1.0);
    }

    #[test]
    fn category_cap_summary_handles_under_over_and_zero_cap() {
        let slices = [
            CategorySlice::new("Compute", 2000.0).tone(Tone::Accent),
            CategorySlice::new("Storage", 1000.0).tone(Tone::Success),
        ];
        let (spent, rem, pct) = category_cap_summary(&slices, 4000.0);
        assert!((spent - 3000.0).abs() < 1e-6);
        assert!((rem - 1000.0).abs() < 1e-6);
        assert!((pct - 75.0).abs() < 1e-6);

        let (spent_over, rem_over, pct_over) = category_cap_summary(&slices, 2500.0);
        assert!((spent_over - 3000.0).abs() < 1e-6);
        assert_eq!(rem_over, 0.0);
        assert!((pct_over - 120.0).abs() < 1e-6);

        let (_, rem_zero, pct_zero) = category_cap_summary(&slices, 0.0);
        assert_eq!(rem_zero, 0.0);
        assert_eq!(pct_zero, 0.0);
    }

    #[test]
    fn category_amount_formatting_supports_currency_and_unit() {
        assert_eq!(format_category_amount(1680.0, Some("$"), None), "$1680");
        assert_eq!(format_category_amount(48.0, None, Some("GB")), "48 GB");
        assert_eq!(format_category_amount(12.0, Some("$"), Some("k")), "$12 k");
        assert_eq!(format_category_amount(42.0, None, None), "42");
    }
}
