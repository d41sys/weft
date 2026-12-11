//! [`DateRangePicker`]: a start and an end date typed in segments, or picked in one calendar
//! popover with two presses, with optional quick presets.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, Role, col, el, row};

use crate::date_picker::{
    CalendarLabels, CalendarLevel, CalendarMonth, DATE_SEPARATOR, DateOrder, DateValue,
    calendar_button, calendar_overlay, date_from_numbers, date_segments, open_keys, separator,
};
use crate::input_shell::{InputShell, InputSize};
use crate::look::{Action, Handler};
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
/// popover's page, level, whether it is open, and the start of a range being picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRangeModel {
    field: SegmentedModel<DateRange>,
    view_year: i32,
    view_month: u8,
    level: CalendarLevel,
    pending_start: Option<DateValue>,
    open: bool,
}

impl DateRangeModel {
    /// A closed picker holding `range`, its calendar on the start's month.
    pub fn new(range: DateRange) -> DateRangeModel {
        DateRangeModel {
            field: SegmentedModel::new(range),
            view_year: range.start.year,
            view_month: range.start.month,
            level: CalendarLevel::Days,
            pending_start: None,
            open: false,
        }
    }

    /// The range.
    pub fn value(&self) -> DateRange {
        self.field.value()
    }

    /// Sets the range, drops what was being typed or picked, and turns the calendar to its
    /// start.
    pub fn set(&mut self, range: DateRange) {
        self.field.set(range);
        self.pending_start = None;
        self.navigate(range.start.year, range.start.month);
    }

    /// Whether the calendar popover is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the popover on the days of the start's month, or closes it.
    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open = true;
            let start = self.value().start;
            self.navigate(start.year, start.month);
        }
    }

    /// Closes the popover and drops a half-picked range.
    pub fn close(&mut self) {
        self.open = false;
        self.level = CalendarLevel::Days;
        self.pending_start = None;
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
    /// it, closes the popover and returns it.
    pub fn pick_day(&mut self, day: DateValue) -> Option<DateRange> {
        self.navigate(day.year, day.month);
        match self.pending_start.take() {
            Some(first) => {
                let range = DateRange::new(first, day);
                self.set(range);
                self.close();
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

/// Reads a whole range pasted into the field: two dates in the field's order, or each with
/// its year first (`2026-03-02 – 2026-03-05`).
fn paste_range(order: DateOrder) -> Parse<DateRange> {
    Rc::new(move |_, words| {
        let (nums, _) = pasted_numbers(words)?;
        let (a, b) = nums.split_at_checked(3).filter(|(_, b)| b.len() == 3)?;
        Some(DateRange {
            start: date_from_numbers(a, order)?,
            end: date_from_numbers(b, order)?,
        })
    })
}

/// A start and an end date typed in segments, as two [`DateField`](crate::DateField)s are,
/// with a button at the end that opens one calendar in a popover: the first day pressed there
/// starts the range and the second ends it; a preset under the calendar sets one at once.
/// Alt+Down opens it from the keys. A whole range pasted (two dates) is taken. A range that
/// ends before it starts, or passes the bounds, is kept and shown invalid; a step is held to
/// the bounds.
pub struct DateRangePicker<S> {
    key: Key,
    label: String,
    value: DateRange,
    today: Option<DateValue>,
    bounds: (Option<DateValue>, Option<DateValue>),
    labels: CalendarLabels,
    order: DateOrder,
    disabled: bool,
    presets: Vec<(String, DateRange)>,
    model: Option<(DateRangeModel, RangeGetter<S>)>,
    on_change: Option<Handler<S, DateRange>>,
}

impl<S: 'static> DateRangePicker<S> {
    /// Creates a date range picker displaying `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: DateRange) -> Self {
        DateRangePicker {
            key: key.into(),
            label: label.into(),
            value,
            today: None,
            bounds: (None, None),
            labels: CalendarLabels::default(),
            order: DateOrder::Ymd,
            disabled: false,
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

    /// Adds preset ranges under the calendar, as chips with the app's names.
    pub fn presets(
        mut self,
        items: impl IntoIterator<Item = (impl Into<String>, DateRange)>,
    ) -> Self {
        self.presets = items.into_iter().map(|(l, r)| (l.into(), r)).collect();
        self
    }

    /// Shows `model` and keeps it: the range, what is typed, and the popover.
    pub fn bind(mut self, model: &DateRangeModel, get: RangeGetter<S>) -> Self {
        self.value = model.value();
        self.model = Some((*model, get));
        self
    }

    /// Called with each new range: typed, stepped, pasted, picked or a preset.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateRange) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the two frames, the button and, while open, the popover.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str();
        let size = InputSize::Medium;
        let disabled = self.disabled;
        let value = self.value;
        let get = self.model.map(|(_, g)| g);
        let open = !disabled && self.model.is_some_and(|(m, _)| m.open);
        let cal_key = format!("{key}:cal");
        let trigger = format!("{key}:trigger");
        let start_key = format!("{key}:start");
        let end_key = format!("{key}:end");

        let (lo, hi) = self.bounds;
        let mut segments = Segments::new(value);
        if let Some((m, g)) = &self.model {
            let g = *g;
            segments.bind(&m.field, getter(move |s| g(s).field_mut()));
            // A typed range turns the calendar to its start.
            let app = self.on_change.clone();
            segments.on_change = Some(Rc::new(move |s: &mut S, a: &mut Act, r: DateRange| {
                g(s).navigate(r.start.year, r.start.month);
                if let Some(f) = &app {
                    f(s, a, r);
                }
            }));
        } else {
            segments.on_change = self.on_change.clone();
        }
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

        let frame = |frame_key: &String, name: &String, pills: Vec<El<S>>| {
            let mut shell = InputShell::new()
                .key(frame_key.clone())
                .role(Role::Group)
                .label(name.clone())
                .focused(!disabled && cx.focus_within(frame_key))
                .inner_focus(true)
                .invalid(invalid)
                .disabled(disabled)
                .gap(2.0)
                .size(size)
                .pad_x(10.0, size.inset(t).pad(1.0));
            for (i, pill) in pills.into_iter().enumerate() {
                if i > 0 {
                    shell = shell.child(separator(t, DATE_SEPARATOR));
                }
                shell = shell.child(pill);
            }
            shell
        };
        let [start_name, end_name] = &self.labels.range_ends;
        let start = frame(&start_key, start_name, start_pills)
            .focused(!disabled && (open || cx.focus_within(&start_key)));

        // Opens the calendar and puts the focus on the range's start.
        let opener = get.filter(|_| !disabled).map(|g| {
            let cal = cal_key.clone();
            let f: Action<S> = Rc::new(move |s: &mut S, a: &mut Act| {
                let m = g(s);
                if !m.open {
                    m.toggle();
                }
                a.focus(format!("{cal}:{}", m.value().start.to_iso()));
            });
            f
        });
        let toggle = get.filter(|_| !disabled).map(|g| {
            let cal = cal_key.clone();
            let f: Action<S> = Rc::new(move |s: &mut S, a: &mut Act| {
                let m = g(s);
                m.toggle();
                if m.open {
                    a.focus(format!("{cal}:{}", m.value().start.to_iso()));
                }
            });
            f
        });
        let button = calendar_button(
            cx,
            trigger.clone(),
            (&self.labels.calendar, &self.label),
            size,
            (open, disabled),
            toggle,
        );
        let end = frame(&end_key, end_name, end_pills).trailing(button);

        let mut fields = row()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(start.build(cx).shrink(0.0))
            .child(el().w(8.0).h(1.0).fill(t.colors.line).shrink(0.0))
            .child(end.build(cx).shrink(0.0));
        if let Some(open) = opener {
            fields = open_keys(fields, open);
        }
        let mut picker = group.on(row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label.clone())
            .align_self(Align::Start)
            .shrink(0.0)
            .child(fields));
        let (Some((m, g)), true) = (self.model, open) else {
            return picker;
        };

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
        let pick_change = self.on_change.clone();
        let pick_trigger = trigger.clone();
        cal = cal
            .on_select(move |s, a, day| {
                let was = g(s).value();
                if let Some(range) = g(s).pick_day(day) {
                    a.focus(pick_trigger.clone());
                    if range != was
                        && let Some(f) = &pick_change
                    {
                        f(s, a, range);
                    }
                }
            })
            .on_navigate(move |s, _, (y, mo)| g(s).navigate(y, mo))
            .on_level(move |s, _, level| g(s).set_level(level));
        let mut body = col()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .child(cal.build(cx));
        if !self.presets.is_empty() {
            let mut chips = row().gap(6.0);
            for (i, (name, range)) in self.presets.into_iter().enumerate() {
                let (on_change, trigger) = (self.on_change.clone(), trigger.clone());
                let chip = Tag::new(name)
                    .key(format!("{key}:preset:{i}"))
                    .size(TagSize::Medium)
                    .selected(value == range)
                    .on_press(move |s, a| {
                        let m = g(s);
                        let was = m.value();
                        m.set(range);
                        m.close();
                        a.focus(trigger.clone());
                        if range != was
                            && let Some(f) = &on_change
                        {
                            f(s, a, range);
                        }
                    });
                chips = chips.child(chip.build(cx));
            }
            body = body.child(chips);
        }
        let ov = calendar_overlay(
            cx,
            format!("{key}:ov"),
            start_key,
            body,
            Some(Rc::new(move |s: &mut S| g(s).close())),
        );
        picker = picker.child(ov);
        picker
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
