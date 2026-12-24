//! [`DateRangePicker`]: a start and an end date typed in one field, or picked in the month under
//! it with two presses, with optional quick presets.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, el, icon, row};

use crate::card::{CardStyle, card_frame};
use crate::date_picker::{
    CalendarLabels, CalendarLevel, CalendarMonth, DATE_SEPARATOR, DateOrder, DateValue,
    date_from_numbers, date_segments, focus_day, open_keys, separator,
};
use crate::input_shell::{InputShell, InputSize};
use crate::look::{Action, Inset};
use crate::segments::{Fit, Parse, SegmentedModel, Segments, getter, out_of, pasted_numbers};
use crate::tag::{Tag, TagSize};

/// A calendar date range, inclusive. [`DateRange::new`] puts the earlier date first; a range
/// typed into a [`DateRangePicker`] may end before it starts, and is shown invalid then.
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

/// What a [`DateRangePicker`] keeps: its range and what is being typed into it, and its
/// calendar's page, level and the start of a range being picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRangeModel {
    field: SegmentedModel<DateRange>,
    view_year: i32,
    view_month: u8,
    level: CalendarLevel,
    pending_start: Option<DateValue>,
}

impl DateRangeModel {
    /// A picker holding `range`, its calendar on the start's month.
    pub fn new(range: DateRange) -> DateRangeModel {
        DateRangeModel {
            field: SegmentedModel::new(range),
            view_year: range.start.year,
            view_month: range.start.month,
            level: CalendarLevel::Days,
            pending_start: None,
        }
    }

    /// The range.
    pub fn value(&self) -> DateRange {
        self.field.value()
    }

    /// Sets the range, drops what was being typed or picked, and turns the calendar to the
    /// days of its start.
    pub fn set(&mut self, range: DateRange) {
        self.field.set(range);
        self.pending_start = None;
        self.level = CalendarLevel::Days;
        self.navigate(range.start.year, range.start.month);
    }

    /// What the calendar shows: the days, the months or the years.
    pub fn level(&self) -> CalendarLevel {
        self.level
    }

    /// Shows the days, the months or the years.
    pub fn set_level(&mut self, level: CalendarLevel) {
        self.level = level;
    }

    /// The `(year, month)` the calendar shows.
    pub fn visible(&self) -> (i32, u8) {
        (self.view_year, self.view_month)
    }

    /// Navigates the visible month to `(year, month)`.
    pub fn navigate(&mut self, year: i32, month: u8) {
        self.view_year = year;
        self.view_month = month.clamp(1, 12);
    }

    /// The day picked first, while the range waits for its other end.
    pub fn pending(&self) -> Option<DateValue> {
        self.pending_start
    }

    /// A day picked in the calendar: the first starts a range, the second completes it, sets
    /// it and returns it. The calendar stays on the month of the day picked.
    pub fn pick_day(&mut self, day: DateValue) -> Option<DateRange> {
        self.navigate(day.year, day.month);
        match self.pending_start.take() {
            Some(first) => {
                let range = DateRange::new(first, day);
                self.field.set(range);
                Some(range)
            }
            None => {
                self.pending_start = Some(day);
                None
            }
        }
    }

    /// The value and what is being typed into it, to change.
    fn field_mut(&mut self) -> &mut SegmentedModel<DateRange> {
        &mut self.field
    }
}

type RangeGetter<S> = fn(&mut S) -> &mut DateRangeModel;

/// Words for the length of a range, from its count of days.
type Length = Rc<dyn Fn(u32) -> String>;

/// Reads a whole range pasted into the field: two dates in the field's order, or each with
/// its year first (`2026-03-02 – 2026-03-05`).
fn paste_range(order: DateOrder) -> Parse<DateRange> {
    Rc::new(move |_, words| {
        let nums = pasted_numbers(words)?.nums;
        let (a, b) = nums.split_at_checked(3).filter(|(_, b)| b.len() == 3)?;
        Some(DateRange {
            start: date_from_numbers(a, order)?,
            end: date_from_numbers(b, order)?,
        })
    })
}

/// A panel holding one field with the start and the end typed in segments, as a
/// [`DateField`](crate::DateField) is, and under it a month where the first day pressed starts
/// the range and the second ends it; presets under the month set one at once. Alt+Down moves
/// the focus from the field into the month, on the range's start held to the bounds. A whole
/// range pasted (two dates) is taken. A range that ends before it starts, or passes the
/// bounds, is kept and shown invalid; a step is held to the bounds.
pub struct DateRangePicker<S> {
    key: Key,
    label: String,
    model: DateRangeModel,
    get: RangeGetter<S>,
    today: Option<DateValue>,
    bounds: (Option<DateValue>, Option<DateValue>),
    labels: CalendarLabels,
    order: DateOrder,
    disabled: bool,
    presets: Vec<(String, DateRange)>,
    length: Option<Length>,
    on_change: Option<crate::look::Handler<S, DateRange>>,
}

impl<S: 'static> DateRangePicker<S> {
    /// Creates a date range picker bound to `model`: the range, what is typed, and the month.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &DateRangeModel,
        get: RangeGetter<S>,
    ) -> Self {
        DateRangePicker {
            key: key.into(),
            label: label.into(),
            model: *model,
            get,
            today: None,
            bounds: (None, None),
            labels: CalendarLabels::default(),
            order: DateOrder::Ymd,
            disabled: false,
            presets: Vec::new(),
            length: None,
            on_change: None,
        }
    }

    /// Highlights `day` with a subtle today ring.
    pub fn today(mut self, day: DateValue) -> Self {
        self.today = Some(day);
        self
    }

    /// The first and the last day the range takes (`None`: no bound); see
    /// [`CalendarMonth::bounds`]. A date typed or pasted past one is kept and shown invalid.
    pub fn bounds(mut self, min: Option<DateValue>, max: Option<DateValue>) -> Self {
        self.bounds = (min, max);
        self
    }

    /// The month and weekday names and button names of its calendar, the names of the
    /// segments ([`CalendarLabels::segments`]) and of the two ends
    /// ([`CalendarLabels::range_ends`]).
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.labels = labels.clone();
        self
    }

    /// Sets the segment display order (`Ymd`, `Mdy`, or `Dmy`), which a pasted range is read
    /// in too.
    pub fn order(mut self, order: DateOrder) -> Self {
        self.order = order;
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Shows the length of the range at the end of the field, in the app's words for its count
    /// of days (`|n| format!("{n}d")`); none unless told.
    pub fn length(mut self, words: impl Fn(u32) -> String + 'static) -> Self {
        self.length = Some(Rc::new(words));
        self
    }

    /// Adds preset ranges under the calendar, as chips with the app's names.
    pub fn presets(
        mut self,
        items: impl IntoIterator<Item = (impl Into<String>, DateRange)>,
    ) -> Self {
        self.presets = items.into_iter().map(|(l, r)| (l.into(), r)).collect();
        self
    }

    /// Called with each new range: typed, stepped, pasted, picked or a preset.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateRange) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the panel: the field, the month and the presets.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str();
        let size = InputSize::Medium;
        let disabled = self.disabled;
        let (m, get) = (self.model, self.get);
        let value = m.value();
        let cal_key = format!("{key}:cal");
        let field_key = format!("{key}:field");
        let start_key = format!("{key}:start");
        let end_key = format!("{key}:end");

        let (lo, hi) = self.bounds;
        let mut segments = Segments::new(value);
        segments.bind(&m.field, getter(move |s| get(s).field_mut()));
        // A typed range drops a half-picked one and turns the calendar to its start.
        let app = self.on_change.clone();
        segments.on_change = Some(Rc::new(move |s: &mut S, a: &mut Act, r: DateRange| {
            let m = get(s);
            m.pending_start = None;
            m.navigate(r.start.year, r.start.month);
            if let Some(f) = &app {
                f(s, a, r);
            }
        }));
        segments.disabled = disabled;
        segments.parse = Some(paste_range(self.order));
        if lo.is_some() || hi.is_some() {
            let fit: Fit<DateRange> = Rc::new(move |r: DateRange| {
                let hold = |d: DateValue| {
                    let d = lo.map_or(d, |l| d.max(l));
                    hi.map_or(d, |h| d.min(h))
                };
                DateRange {
                    start: hold(r.start),
                    end: hold(r.end),
                }
            });
            segments.fit = Some(fit);
        }
        let invalid = value.start > value.end
            || out_of(value.start, self.bounds)
            || out_of(value.end, self.bounds);

        let names = &self.labels.segments;
        let mut segs = date_segments(
            value.start,
            self.order,
            [0, 1, 2].map(|i| format!("{start_key}:seg:{i}")),
            names,
            |r: DateRange| r.start,
            |r, start| DateRange { start, ..r },
        );
        segs.extend(date_segments(
            value.end,
            self.order,
            [0, 1, 2].map(|i| format!("{end_key}:seg:{i}")),
            names,
            |r: DateRange| r.end,
            |r, end| DateRange { end, ..r },
        ));
        let (mut start_pills, group) = segments.pills(cx, segs, size);
        let end_pills = start_pills.split_off(3);

        // Each end is a group of its own for tools, named by the app.
        let end_group = |group_key: String, name: &String, pills: Vec<El<S>>| {
            let mut date = row()
                .key(group_key)
                .role(Role::Group)
                .label(name.clone())
                .invalid(invalid)
                .align(Align::Center)
                .gap(2.0)
                .shrink(0.0);
            for (i, pill) in pills.into_iter().enumerate() {
                if i > 0 {
                    date = date.child(separator(t, DATE_SEPARATOR));
                }
                date = date.child(pill);
            }
            date
        };
        let [start_name, end_name] = &self.labels.range_ends;
        let pending = m.pending_start.is_some();
        let mut shell = InputShell::new()
            .key(field_key.clone())
            .role(Role::Group)
            .label(self.label.clone())
            // A range half picked keeps the field's focus look until its end is picked.
            .focused(!disabled && (pending || cx.focus_within(&field_key)))
            .inner_focus(true)
            .invalid(invalid)
            .disabled(disabled)
            .gap(t.spacing.s2)
            .size(size)
            .segments()
            .leading_icon(Builtin::Calendar)
            .child(end_group(start_key, start_name, start_pills))
            .child(
                icon(Builtin::ArrowRight)
                    .size(t.text.xs.size)
                    .color(c.text_muted)
                    .el()
                    .shrink(0.0),
            )
            .child(end_group(end_key, end_name, end_pills));
        // The length of a range that ends before it starts means nothing: none is shown.
        if let Some(words) = self.length.as_ref().filter(|_| value.start <= value.end) {
            shell = shell
                // At the end, where a picture in a box at the inset would be: as far in as
                // the calendar's picture at the start.
                .pad_x(0.0, Inset::of(t).pad(1.0) + size.picture_margin(t))
                .child(el().grow(1.0))
                .child(
                    Tag::new(words(value.len_days()))
                        .key(format!("{key}:length"))
                        .size(TagSize::Small)
                        .build(cx)
                        .shrink(0.0),
                );
        }
        let mut field = group.on(shell.build(cx).w_full());
        if !disabled {
            // Alt+Down puts the focus on the range's start in the month, held to the bounds.
            let cal = cal_key.clone();
            let bounds = self.bounds;
            let into_month: Action<S> = Rc::new(move |s: &mut S, a: &mut Act| {
                let m = get(s);
                m.set_level(CalendarLevel::Days);
                let d = focus_day(a, &cal, m.value().start, bounds);
                m.navigate(d.year, d.month);
            });
            field = open_keys(field, into_month);
        }

        let mut cal = CalendarMonth::new(cal_key, m.view_year, m.view_month)
            .embedded(true)
            .labels(&self.labels)
            .today(self.today)
            .bounds(lo, hi)
            .level(m.level);
        cal = match m.pending_start {
            Some(first) => cal.selected(Some(first)),
            None => cal.range(Some((value.start, value.end))),
        };
        if !disabled {
            let pick_change = self.on_change.clone();
            cal = cal
                .on_select(move |s, a, day| {
                    let was = get(s).value();
                    if let Some(range) = get(s).pick_day(day)
                        && range != was
                        && let Some(f) = &pick_change
                    {
                        f(s, a, range);
                    }
                })
                .on_navigate(move |s, _, (y, mo)| get(s).navigate(y, mo))
                .on_level(move |s, _, level| get(s).set_level(level));
        }

        let mut panel = card_frame(t, CardStyle::Panel, col())
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label.clone())
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .child(field)
            .child(cal.build(cx));
        if !self.presets.is_empty() {
            let mut chips = row().gap(6.0);
            for (i, (name, range)) in self.presets.into_iter().enumerate() {
                let mut chip = Tag::new(name)
                    .key(format!("{key}:preset:{i}"))
                    .size(TagSize::Medium)
                    .selected(value == range);
                if !disabled {
                    let on_change = self.on_change.clone();
                    chip = chip.on_press(move |s, a| {
                        let m = get(s);
                        let was = m.value();
                        m.set(range);
                        if range != was
                            && let Some(f) = &on_change
                        {
                            f(s, a, range);
                        }
                    });
                }
                chips = chips.child(chip.build(cx));
            }
            panel = panel.child(chips);
        }
        panel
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

        let mut m = DateRangeModel::new(DateRange::new(a, a));
        assert!(m.pick_day(b).is_none());
        assert_eq!(m.pick_day(a), Some(r));
        assert_eq!(m.value(), r);
    }
}
