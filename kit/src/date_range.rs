//! Interactive Gregorian [`DateRangePicker`]: two-click start/end
//! selection with shaded span between endpoints, month navigation, and optional quick presets.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Family, Key, Role, col, icon, row, text};

use crate::card::{CardStyle, card_frame};
use crate::date_picker::{CalendarLabels, CalendarLevel, CalendarMonth, DateValue};
use crate::look::Handler;
use crate::tag::{Tag, TagSize};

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
    level: CalendarLevel,
    pending_start: Option<DateValue>,
}

impl DateRangeModel {
    /// Creates a range model viewing `year` / `month`.
    pub fn new(year: i32, month: u8) -> DateRangeModel {
        DateRangeModel {
            view_year: year,
            view_month: month.clamp(1, 12),
            level: CalendarLevel::Days,
            pending_start: None,
        }
    }

    /// What the calendar shows: the days, the months or the years.
    pub fn level(&self) -> CalendarLevel {
        self.level
    }

    /// Shows the days, the months or the years.
    pub fn set_level(&mut self, level: CalendarLevel) {
        self.level = level;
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

    /// Clears any half-selected anchor and moves the calendar view to the days of `range.start`.
    pub fn jump_to(&mut self, range: DateRange) {
        self.pending_start = None;
        self.view_year = range.start.year;
        self.view_month = range.start.month;
        self.level = CalendarLevel::Days;
    }
}

type RangeGetter<S> = fn(&mut S) -> &mut DateRangeModel;

/// Gregorian calendar range picker with continuous range shading and optional preset chips.
pub struct DateRangePicker<S> {
    key: Key,
    value: DateRange,
    today: Option<DateValue>,
    bounds: (Option<DateValue>, Option<DateValue>),
    labels: CalendarLabels,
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
            bounds: (None, None),
            labels: CalendarLabels::default(),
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

    /// The first and the last day that can be picked (`None`: no bound); see
    /// [`CalendarMonth::bounds`].
    pub fn bounds(mut self, min: Option<DateValue>, max: Option<DateValue>) -> Self {
        self.bounds = (min, max);
        self
    }

    /// The month and weekday names and button names of its calendar.
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.labels = labels.clone();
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
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted),
                    ),
            );

        let mut cal = CalendarMonth::new(format!("{key_str}:cal"), year, month)
            .embedded(true)
            .labels(&self.labels)
            .today(self.today)
            .bounds(self.bounds.0, self.bounds.1)
            .level(m.level);
        if let Some(anchor) = m.pending_start {
            cal = cal.selected(Some(anchor));
        } else {
            cal = cal.range(Some((self.value.start, self.value.end)));
        }
        if let Some(get) = get {
            let cb = self.on_change.clone();
            cal = cal
                .on_select(move |s, a, day| {
                    if let Some(completed) = get(s).pick_day(day)
                        && let Some(cb) = &cb
                    {
                        cb(s, a, completed);
                    }
                })
                .on_navigate(move |s, _, (next_y, next_m)| {
                    let model = get(s);
                    model.view_year = next_y;
                    model.view_month = next_m;
                })
                .on_level(move |s, _, level| get(s).set_level(level));
        }

        let mut card = card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Group)
            .label("Date range picker")
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .child(summary)
            .child(cal.build(cx));

        if !self.presets.is_empty() {
            let mut chips = row().w_full().gap(6.0).margin_xy(0.0, 2.0);
            for (i, (label, range)) in self.presets.into_iter().enumerate() {
                let active = self.value == range;
                let mut chip = Tag::new(label)
                    .key(format!("{key_str}:preset:{i}"))
                    .size(TagSize::Medium)
                    .selected(active);
                if let Some(cb) = &self.on_change {
                    let cb = Rc::clone(cb);
                    chip = chip.on_press(move |s, a| {
                        if let Some(g) = get {
                            g(s).jump_to(range);
                        }
                        cb(s, a, range);
                    });
                }
                chips = chips.child(chip.build(cx));
            }
            card = card.child(chips);
        }
        card
    }
}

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
