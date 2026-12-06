//! Interactive Gregorian [`DateRangePicker`] (inspired by HeroUI & Mantine): two-click start/end
//! selection with shaded span between endpoints, month navigation, and optional quick presets.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, icon, row, text};

use crate::choice::Tone;
use crate::date_picker::{DateValue, days_in_month};
use crate::look::{Handler, held, hover, hover_surface, pressable, quick, tone_tint};

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

/// An inclusive calendar date range (`start <= end`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRange {
    /// Inclusive start date.
    pub start: DateValue,
    /// Inclusive end date.
    pub end: DateValue,
}

impl DateRange {
    /// Creates a normalized range where `start <= end`.
    pub fn new(a: DateValue, b: DateValue) -> DateRange {
        if a <= b {
            DateRange { start: a, end: b }
        } else {
            DateRange { start: b, end: a }
        }
    }

    /// Returns `true` when `day` lies inside `[start, end]` inclusive.
    pub fn contains(self, day: DateValue) -> bool {
        day >= self.start && day <= self.end
    }

    /// Inclusive count of calendar days in the range.
    pub fn len_days(self) -> u32 {
        let mut count = 1u32;
        let mut cur = self.start;
        while cur < self.end && count < 4000 {
            cur = cur.add_days(1);
            count += 1;
        }
        count
    }
}

/// Interactive calendar state for [`DateRangePicker`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateRangeModel {
    view_year: i32,
    view_month: u8,
    pending_start: Option<DateValue>,
}

impl DateRangeModel {
    /// Creates a range model viewing `year` / `month`.
    pub fn new(year: i32, month: u8) -> DateRangeModel {
        DateRangeModel {
            view_year: year,
            view_month: month.clamp(1, 12),
            pending_start: None,
        }
    }

    /// Handles clicking a calendar day: first click anchors a new range, second click completes
    /// and returns `Some(DateRange)`.
    pub fn pick_day(&mut self, day: DateValue) -> Option<DateRange> {
        self.view_year = day.year;
        self.view_month = day.month;
        if let Some(first) = self.pending_start.take() {
            Some(DateRange::new(first, day))
        } else {
            self.pending_start = Some(day);
            None
        }
    }

    /// Jumps to the previous month.
    pub fn prev_month(&mut self) {
        if self.view_month == 1 {
            self.view_year -= 1;
            self.view_month = 12;
        } else {
            self.view_month -= 1;
        }
    }

    /// Jumps to the next month.
    pub fn next_month(&mut self) {
        if self.view_month == 12 {
            self.view_year += 1;
            self.view_month = 1;
        } else {
            self.view_month += 1;
        }
    }

    /// Clears any half-selected anchor and moves the calendar view to `range.start`.
    pub fn jump_to(&mut self, range: DateRange) {
        self.pending_start = None;
        self.view_year = range.start.year;
        self.view_month = range.start.month;
    }
}

type RangeGetter<S> = fn(&mut S) -> &mut DateRangeModel;

/// Gregorian calendar range picker with continuous range shading and optional preset chips.
pub struct DateRangePicker<S> {
    key: Key,
    value: DateRange,
    today: Option<DateValue>,
    presets: Vec<(String, DateRange)>,
    model: Option<(DateRangeModel, RangeGetter<S>)>,
    on_change: Option<Handler<S, DateRange>>,
}

impl<S: 'static> DateRangePicker<S> {
    /// Creates a date range picker displaying `value`.
    pub fn new(key: impl Into<Key>, value: DateRange) -> DateRangePicker<S> {
        DateRangePicker {
            key: key.into(),
            value,
            today: None,
            presets: Vec::new(),
            model: None,
            on_change: None,
        }
    }

    /// Highlights `day` with a subtle today ring.
    pub fn today(mut self, day: DateValue) -> Self {
        self.today = Some(day);
        self
    }

    /// Adds clickable preset range buttons (e.g. `"Last 7d"`, `"Sprint"`).
    pub fn presets(
        mut self,
        items: impl IntoIterator<Item = (impl Into<String>, DateRange)>,
    ) -> Self {
        self.presets = items.into_iter().map(|(l, r)| (l.into(), r)).collect();
        self
    }

    /// Binds calendar view & two-click anchor state.
    pub fn bind(mut self, model: &DateRangeModel, get: RangeGetter<S>) -> Self {
        self.model = Some((model.clone(), get));
        self
    }

    /// Called whenever a new range is completed or a preset is selected.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateRange) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the date range picker element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let (m, get) = match self.model {
            Some((m, g)) => (m, Some(g)),
            None => (
                DateRangeModel::new(self.value.start.year, self.value.start.month),
                None,
            ),
        };
        let year = m.view_year;
        let month = m.view_month;
        let month_name = MONTH_NAMES[(month.saturating_sub(1) as usize).min(11)];

        // Summary header showing `YYYY-MM-DD → YYYY-MM-DD`, anchor prompt, and day count
        let summary_text = if let Some(anchor) = m.pending_start {
            format!("{}  →  pick end…", anchor.to_iso())
        } else {
            format!(
                "{}  →  {}",
                self.value.start.to_iso(),
                self.value.end.to_iso()
            )
        };
        let summary = row()
            .w_full()
            .min_h(34.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 6.0,
                bottom: 0.0,
                left: 10.0,
            })
            .gap(6.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(
                1.0,
                if m.pending_start.is_some() {
                    c.accent
                } else {
                    c.line
                },
            )
            .radius(t.radii.small)
            .child(icon(Builtin::Calendar).size(13.0).color(c.text_muted).el())
            .child(
                text(summary_text)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .grow(1.0),
            )
            .child(
                row()
                    .min_h(20.0)
                    .pad_xy(6.0, 0.0)
                    .radius(t.radii.pill)
                    .fill(c.raised)
                    .center()
                    .child(
                        text(if m.pending_start.is_some() {
                            "Start".to_string()
                        } else {
                            format!("{}d", self.value.len_days())
                        })
                        .family(Family::Mono)
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted),
                    ),
            );

        // Month navigation bar
        let mut prev_btn = row()
            .key(format!("{key_str}:prev"))
            .role(Role::Button)
            .label("Previous month")
            .size(26.0, 26.0)
            .radius(t.radii.small)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .center()
            .child(
                icon(Builtin::ChevronLeft)
                    .size(13.0)
                    .color(c.text_body)
                    .el(),
            );
        let mut next_btn = row()
            .key(format!("{key_str}:next"))
            .role(Role::Button)
            .label("Next month")
            .size(26.0, 26.0)
            .radius(t.radii.small)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .center()
            .child(
                icon(Builtin::ChevronRight)
                    .size(13.0)
                    .color(c.text_body)
                    .el(),
            );
        if let Some(get) = get {
            prev_btn = prev_btn.on_press_with(move |s, _| get(s).prev_month());
            next_btn = next_btn.on_press_with(move |s, _| get(s).next_month());
        }
        let nav = row()
            .w_full()
            .align(Align::Center)
            .child(pressable(t, prev_btn, false))
            .child(
                row().grow(1.0).center().child(
                    text(format!("{month_name} {year}"))
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                ),
            )
            .child(pressable(t, next_btn, false));

        // Weekday headers
        let mut dow = row().w_full();
        for w in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] {
            dow = dow.child(
                row().w(0.0).grow(1.0).min_h(24.0).center().child(
                    text(w)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                ),
            );
        }

        // 42-cell Gregorian grid (6 weeks)
        let first = DateValue::new(year, month, 1);
        let lead = i32::from(first.weekday());
        let start_cell = first.add_days(-lead);
        let days_in_cur = days_in_month(year, month);
        let total_rows = if (lead as u8) + days_in_cur > 35 {
            6
        } else {
            5
        };
        let span_tint = tone_tint(t, Tone::Accent);
        let mut grid = col().w_full().gap(2.0);
        for wk in 0..total_rows {
            let mut week_row = row().w_full();
            for col_i in 0..7 {
                let day = start_cell.add_days(wk * 7 + col_i);
                let in_month = day.month == month;
                let is_anchor = m.pending_start == Some(day);
                let is_start = m.pending_start.is_none() && day == self.value.start;
                let is_end = m.pending_start.is_none() && day == self.value.end;
                let is_single = is_start && is_end;
                let is_edge = is_anchor || is_start || is_end;
                let in_span = m.pending_start.is_none() && self.value.contains(day);
                let is_today = self.today == Some(day);

                let bg = if is_edge {
                    c.accent
                } else if in_span {
                    span_tint
                } else {
                    Color::TRANSPARENT
                };
                let ink = if is_edge {
                    c.on_accent
                } else if in_month {
                    c.text_strong
                } else {
                    c.text_muted
                };
                let r = t.radii.small;
                let cell_radii = if is_anchor || is_single || !in_span {
                    [r, r, r, r]
                } else if is_start {
                    [r, 0.0, 0.0, r]
                } else if is_end {
                    [0.0, r, r, 0.0]
                } else if col_i == 0 {
                    [r * 0.5, 0.0, 0.0, r * 0.5]
                } else if col_i == 6 {
                    [0.0, r * 0.5, r * 0.5, 0.0]
                } else {
                    [0.0, 0.0, 0.0, 0.0]
                };
                let mut cell = row()
                    .key(format!("{key_str}:d:{}", day.to_iso()))
                    .role(Role::Button)
                    .label(day.to_iso())
                    .w(0.0)
                    .grow(1.0)
                    .min_h(30.0)
                    .radius_corners(cell_radii)
                    .fill(bg)
                    .hover_fill(if is_edge { c.accent_hover } else { hover(t) })
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .center()
                    .child(
                        text(day.day.to_string())
                            .font_size(t.text.xs.size)
                            .weight(if is_edge || is_today {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.regular
                            })
                            .color(ink),
                    );
                if is_today && !is_edge {
                    cell = cell.border(1.0, c.accent.with_alpha(0.65));
                }
                if let Some(get) = get {
                    let cb = self.on_change.clone();
                    cell = cell.on_press_with(move |s, a| {
                        if let Some(completed) = get(s).pick_day(day)
                            && let Some(cb) = &cb
                        {
                            cb(s, a, completed);
                        }
                    });
                }
                week_row = week_row.child(pressable(t, cell, false));
            }
            grid = grid.child(week_row);
        }

        let mut card = col()
            .key(self.key)
            .role(Role::Group)
            .label("Date range picker")
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(summary)
            .child(nav)
            .child(dow)
            .child(grid);

        if !self.presets.is_empty() {
            let mut chips = row().w_full().gap(6.0).margin_xy(0.0, 2.0);
            for (i, (label, range)) in self.presets.into_iter().enumerate() {
                let active = self.value == range;
                let mut chip = row()
                    .key(format!("{key_str}:preset:{i}"))
                    .role(Role::Button)
                    .label(label.clone())
                    .min_h(24.0)
                    .pad_xy(8.0, 0.0)
                    .align(Align::Center)
                    .radius(t.radii.small)
                    .fill(if active { c.accent } else { c.sunken })
                    .border(1.0, if active { c.accent } else { c.line })
                    .hover_fill(if active {
                        c.accent_hover
                    } else {
                        hover_surface(t, c.sunken)
                    })
                    .animate(quick(t))
                    .child(
                        text(label)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(if active { c.on_accent } else { c.text_body })
                            .wrap(false),
                    );
                if let Some(cb) = &self.on_change {
                    let cb = Rc::clone(cb);
                    chip = chip.on_press_with(move |s, a| {
                        if let Some(g) = get {
                            g(s).jump_to(range);
                        }
                        cb(s, a, range);
                    });
                }
                chips = chips.child(pressable(t, chip, false));
            }
            card = card.child(chips);
        }
        card
    }
}

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_range_normalizes_and_counts_days() {
        let a = DateValue::new(2026, 12, 10);
        let b = DateValue::new(2026, 12, 4);
        let r = DateRange::new(a, b);
        assert_eq!(r.start, b);
        assert_eq!(r.end, a);
        assert_eq!(r.len_days(), 7);
        assert!(r.contains(DateValue::new(2026, 12, 7)));
        assert!(!r.contains(DateValue::new(2026, 12, 11)));

        let mut m = DateRangeModel::new(2026, 12);
        assert!(m.pick_day(b).is_none());
        assert_eq!(m.pick_day(a), Some(r));
    }
}
