//! Gregorian calendar math, [`DateValue`], inline [`CalendarMonth`], and popover [`DatePicker`].

use std::fmt;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cross, Cx, El, Family, Key, Placement, Role, Side, Theme, col, el,
    icon, overlay, row, text,
};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{Handler, Press, Pressing, hover, overlay_surface, pressable, quick, tone_tint};
use crate::segments::{Seg, SegmentedModel, Segments};

/// A calendar date (`year`, `month` in `1..=12`, `day` in `1..=31`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateValue {
    /// Four-digit Gregorian year.
    pub year: i32,
    /// Month (`1..=12`).
    pub month: u8,
    /// Day of month (`1..=days_in_month(year, month)`).
    pub day: u8,
}

impl DateValue {
    /// Creates a validated date, clamping `month` and `day` into range.
    pub fn new(year: i32, month: u8, day: u8) -> DateValue {
        let month = month.clamp(1, 12);
        let max_d = days_in_month(year, month);
        DateValue {
            year,
            month,
            day: day.clamp(1, max_d),
        }
    }

    /// Parses an ISO-8601 `YYYY-MM-DD` date string.
    pub fn parse_iso(s: &str) -> Option<DateValue> {
        let mut it = s.trim().split('-');
        let year: i32 = it.next()?.parse().ok()?;
        let month: u8 = it.next()?.parse().ok()?;
        let day: u8 = it.next()?.parse().ok()?;
        if it.next().is_some() || !(1..=12).contains(&month) {
            return None;
        }
        if day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(DateValue { year, month, day })
    }

    /// Formats as `YYYY-MM-DD`.
    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Day of week (`0` = Sunday .. `6` = Saturday) via Sakamoto's algorithm.
    pub fn weekday(self) -> u8 {
        const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let mut y = self.year;
        let m = self.month as usize;
        if m < 3 {
            y -= 1;
        }
        ((y + y / 4 - y / 100 + y / 400 + T[m - 1] + i32::from(self.day)).rem_euclid(7)) as u8
    }

    /// Returns the same day clamped in the previous month.
    pub fn prev_month(self) -> DateValue {
        let (y, m) = if self.month == 1 {
            (self.year - 1, 12)
        } else {
            (self.year, self.month - 1)
        };
        DateValue::new(y, m, self.day)
    }

    /// Returns the same day clamped in the next month.
    pub fn next_month(self) -> DateValue {
        let (y, m) = if self.month == 12 {
            (self.year + 1, 1)
        } else {
            (self.year, self.month + 1)
        };
        DateValue::new(y, m, self.day)
    }

    /// Adds signed `days` to this date.
    pub fn add_days(self, days: i32) -> DateValue {
        let mut y = self.year;
        let mut m = self.month;
        let mut d = i32::from(self.day) + days;
        while d > i32::from(days_in_month(y, m)) {
            d -= i32::from(days_in_month(y, m));
            if m == 12 {
                m = 1;
                y += 1;
            } else {
                m += 1;
            }
        }
        while d <= 0 {
            if m == 1 {
                m = 12;
                y -= 1;
            } else {
                m -= 1;
            }
            d += i32::from(days_in_month(y, m));
        }
        DateValue {
            year: y,
            month: m,
            day: d as u8,
        }
    }
}

impl fmt::Display for DateValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Returns whether `year` is a Gregorian leap year.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Number of days in `(year, month)` (`1..=12`).
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// The words a calendar shows, all from the app: month and weekday names, the names of its
/// buttons for tools, and those of [`crate::Calendar`]'s views. The kit has none of its own;
/// [`CalendarLabels::default`] numbers the months (`"01"` … `"12"`), hides the weekday row and
/// leaves the rest empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarLabels {
    /// January to December, as headings show them.
    pub months: [String; 12],
    /// Short weekday names, Sunday first; all empty hides the weekday row.
    pub weekdays: [String; 7],
    /// The button to the period before.
    pub previous: String,
    /// The button to the period after.
    pub next: String,
    /// The button back to today.
    pub today: String,
    /// What tools call the calendar.
    pub calendar: String,
    /// The month, week, day and agenda views.
    pub views: [String; 4],
    /// What an empty agenda says.
    pub no_events: String,
}

impl Default for CalendarLabels {
    fn default() -> Self {
        CalendarLabels {
            months: std::array::from_fn(|i| format!("{:02}", i + 1)),
            weekdays: Default::default(),
            previous: String::new(),
            next: String::new(),
            today: String::new(),
            calendar: String::new(),
            views: Default::default(),
            no_events: String::new(),
        }
    }
}

impl CalendarLabels {
    /// Labels with these month names (January first) and short weekday names (Sunday first).
    pub fn new<M: Into<String>, W: Into<String>>(months: [M; 12], weekdays: [W; 7]) -> Self {
        CalendarLabels {
            months: months.map(Into::into),
            weekdays: weekdays.map(Into::into),
            ..CalendarLabels::default()
        }
    }

    /// Names the buttons to the period before and after.
    pub fn navigation(mut self, previous: impl Into<String>, next: impl Into<String>) -> Self {
        self.previous = previous.into();
        self.next = next.into();
        self
    }

    /// Names the button back to today.
    pub fn today(mut self, words: impl Into<String>) -> Self {
        self.today = words.into();
        self
    }

    /// What tools call the calendar.
    pub fn calendar(mut self, words: impl Into<String>) -> Self {
        self.calendar = words.into();
        self
    }

    /// Names the month, week, day and agenda views.
    pub fn views<V: Into<String>>(mut self, views: [V; 4]) -> Self {
        self.views = views.map(Into::into);
        self
    }

    /// What an empty agenda says.
    pub fn no_events(mut self, words: impl Into<String>) -> Self {
        self.no_events = words.into();
        self
    }

    /// The name of `month` (`1..=12`, held to the range).
    pub fn month(&self, month: u8) -> &str {
        &self.months[usize::from(month.clamp(1, 12) - 1)]
    }

    /// The short name of `weekday` (`0` = Sunday; past 6 wraps).
    pub fn weekday(&self, weekday: u8) -> &str {
        &self.weekdays[usize::from(weekday % 7)]
    }

    /// Whether there are weekday names to show.
    pub fn has_weekdays(&self) -> bool {
        self.weekdays.iter().any(|w| !w.is_empty())
    }
}

/// Inline single-month calendar grid with month navigation, today ring, selected day pill,
/// and optional continuous date-range highlight.
pub struct CalendarMonth<S> {
    key: Key,
    visible_year: i32,
    visible_month: u8,
    selected: Option<DateValue>,
    range: Option<(DateValue, DateValue)>,
    today: Option<DateValue>,
    embedded: bool,
    floating: bool,
    labels: CalendarLabels,
    on_select: Option<Handler<S, DateValue>>,
    on_navigate: Option<Handler<S, (i32, u8)>>,
}

impl<S: 'static> CalendarMonth<S> {
    /// Creates a calendar grid showing `(year, month)`.
    pub fn new(key: impl Into<Key>, year: i32, month: u8) -> CalendarMonth<S> {
        CalendarMonth {
            key: key.into(),
            visible_year: year,
            visible_month: month.clamp(1, 12),
            selected: None,
            range: None,
            today: None,
            embedded: false,
            floating: false,
            labels: CalendarLabels::default(),
            on_select: None,
            on_navigate: None,
        }
    }

    /// The month and weekday names and the names of its buttons.
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.labels = labels.clone();
        self
    }

    /// Highlights `date` as the selected day.
    pub fn selected(mut self, date: Option<DateValue>) -> Self {
        self.selected = date;
        self
    }

    /// Highlights an inclusive `(start, end)` date range with shaded interior span and accented
    /// start/end endpoints.
    pub fn range(mut self, range: Option<(DateValue, DateValue)>) -> Self {
        self.range = range.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
        self
    }

    /// Marks `date` with a subtle today ring.
    pub fn today(mut self, date: Option<DateValue>) -> Self {
        self.today = date;
        self
    }

    /// Omits the outer card border/padding and stretches cells to fill parent width when `true`
    /// (for embedding inside composite cards like [`crate::DateRangePicker`]).
    pub fn embedded(mut self, embedded: bool) -> Self {
        self.embedded = embedded;
        self
    }

    /// Draws no frame: the overlay the calendar sits in is its surface.
    pub(crate) fn floating(mut self, floating: bool) -> Self {
        self.floating = floating;
        self
    }

    /// Called when the user selects a day.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, DateValue) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with `(next_year, next_month)` when prev/next month buttons are pressed.
    pub fn on_navigate(mut self, f: impl Fn(&mut S, &mut weft::Act, (i32, u8)) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    /// Builds the calendar month grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let first = DateValue::new(self.visible_year, self.visible_month, 1);
        let prev = first.prev_month();
        let next = first.next_month();
        let leading = usize::from(first.weekday());
        let days = days_in_month(self.visible_year, self.visible_month);
        let prev_days = days_in_month(prev.year, prev.month);
        let span_tint = tone_tint(t, Tone::Accent);
        let total_rows = if self.embedded && leading + usize::from(days) <= 35 {
            5
        } else {
            6
        };

        let nav_btn = |suffix: &str, glyph: Builtin, label: &str, target: (i32, u8)| -> El<S> {
            let mut btn = IconButton::new(format!("{}:{suffix}", self.key), label, glyph)
                .size(ButtonSize::Compact);
            if let Some(cb) = &self.on_navigate {
                let cb = Rc::clone(cb);
                btn = btn.on_press(move |s, a| cb(s, a, target));
            }
            btn.build(cx)
        };

        let header = row()
            .w_full()
            .align(Align::Center)
            .child(nav_btn(
                "prev",
                Builtin::ChevronLeft,
                &self.labels.previous,
                (prev.year, prev.month),
            ))
            .child(
                row().grow(1.0).center().child(
                    text(format!(
                        "{} {}",
                        self.labels.month(self.visible_month),
                        self.visible_year
                    ))
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
                ),
            )
            .child(nav_btn(
                "next",
                Builtin::ChevronRight,
                &self.labels.next,
                (next.year, next.month),
            ));

        let cell_gap = if self.range.is_some() { 0.0 } else { 2.0 };
        let mut weekdays = row().w_full().gap(cell_gap);
        for wd in 0..7 {
            if !self.labels.has_weekdays() {
                break;
            }
            let mut hdr_cell = el().min_h(24.0).center().child(
                text(self.labels.weekday(wd).to_string())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted),
            );
            hdr_cell = if self.embedded {
                hdr_cell.w(0.0).grow(1.0)
            } else {
                hdr_cell.w(32.0)
            };
            weekdays = weekdays.child(hdr_cell);
        }

        let mut grid = col().w_full().gap(2.0);
        for week in 0..total_rows {
            let mut line = row().w_full().gap(cell_gap);
            for col_i in 0..7usize {
                let cell_idx = week * 7 + col_i;
                let (date, in_month) = if cell_idx < leading {
                    let d = prev_days - (leading - cell_idx - 1) as u8;
                    (DateValue::new(prev.year, prev.month, d), false)
                } else if cell_idx < leading + usize::from(days) {
                    let d = (cell_idx - leading + 1) as u8;
                    (
                        DateValue::new(self.visible_year, self.visible_month, d),
                        true,
                    )
                } else {
                    let d = (cell_idx - leading - usize::from(days) + 1) as u8;
                    (DateValue::new(next.year, next.month, d), false)
                };

                let is_sel = self.selected == Some(date);
                let (is_start, is_end, in_span) = match self.range {
                    Some((start, end)) => {
                        (date == start, date == end, date >= start && date <= end)
                    }
                    None => (false, false, false),
                };
                let is_single = is_start && is_end;
                let is_edge = is_sel || is_start || is_end;
                let is_today = self.today == Some(date);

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

                let mut cell = el()
                    .key(format!("{}:{}", self.key, date.to_iso()))
                    .role(Role::Button)
                    .press(t, Press::Standard)
                    .label(date.to_iso())
                    .selected(is_edge)
                    .fill(bg)
                    .hover_fill(if is_edge { c.accent_hover } else { hover(t) })
                    .animate(quick(t))
                    .center()
                    .child(
                        text(date.day.to_string())
                            .font_size(t.text.xs.size)
                            .weight(if is_edge || is_today {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.regular
                            })
                            .color(ink),
                    );
                cell = if self.embedded {
                    cell.w(0.0).grow(1.0).min_h(30.0)
                } else {
                    cell.size(32.0, 32.0)
                };
                if self.range.is_some() {
                    let r = t.radii.small;
                    let cell_radii = if is_sel || is_single || !in_span {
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
                    cell = cell.radius_corners(cell_radii);
                } else {
                    cell = cell.radius(t.radii.small);
                }
                if is_today && !is_edge {
                    cell = cell.border(1.0, c.accent);
                }
                if let Some(cb) = &self.on_select {
                    let cb = Rc::clone(cb);
                    cell = cell.on_press_with(move |s, a| cb(s, a, date));
                }
                line = line.child(pressable(t, cell, false));
            }
            grid = grid.child(line);
        }

        let inner = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.calendar.clone())
            .gap(t.spacing.s2)
            .child(header)
            .child(weekdays)
            .child(grid);

        if self.embedded {
            inner.w_full()
        } else {
            let inner = inner.w(260.0).shrink(0.0).pad(t.spacing.s3);
            if self.floating {
                inner
            } else {
                card_frame(t, CardStyle::Panel, inner)
            }
        }
    }
}

/// Persistent state for a popover [`DatePicker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatePickerModel {
    selected: Option<DateValue>,
    visible_year: i32,
    visible_month: u8,
    open: bool,
}

impl DatePickerModel {
    /// Creates a date picker model initialized at `initial`.
    pub fn new(initial: DateValue) -> DatePickerModel {
        DatePickerModel {
            selected: Some(initial),
            visible_year: initial.year,
            visible_month: initial.month,
            open: false,
        }
    }

    /// Returns the currently selected date.
    pub fn selected(&self) -> Option<DateValue> {
        self.selected
    }

    /// Returns whether the calendar popover is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Sets the selected date and jumps the calendar month to it.
    pub fn select(&mut self, date: DateValue) {
        self.selected = Some(date);
        self.visible_year = date.year;
        self.visible_month = date.month;
        self.open = false;
    }

    /// Toggles the popover open/closed.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Closes the popover.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Navigates the visible month to `(year, month)`.
    pub fn navigate(&mut self, year: i32, month: u8) {
        self.visible_year = year;
        self.visible_month = month.clamp(1, 12);
    }
}

/// A clean button-triggered popover calendar date picker.
pub struct DatePicker<S> {
    key: Key,
    label: String,
    placeholder: String,
    today: Option<DateValue>,
    labels: CalendarLabels,
    model: DatePickerModel,
    get: Option<fn(&mut S) -> &mut DatePickerModel>,
}

impl<S: 'static> DatePicker<S> {
    /// Creates a date picker bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &DatePickerModel,
        get: fn(&mut S) -> &mut DatePickerModel,
    ) -> DatePicker<S> {
        DatePicker {
            key: key.into(),
            label: label.into(),
            placeholder: "Select date".to_string(),
            today: None,
            labels: CalendarLabels::default(),
            model: *model,
            get: Some(get),
        }
    }

    /// Sets placeholder text shown when no date is selected.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Marks `today` on the calendar grid.
    pub fn today(mut self, date: DateValue) -> Self {
        self.today = Some(date);
        self
    }

    /// The month and weekday names and button names of its calendar.
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.labels = labels.clone();
        self
    }

    /// Builds the date picker trigger and (when open) floating calendar popover.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let anchor = format!("{}:trigger", self.key);
        let display = self
            .model
            .selected
            .map_or_else(|| self.placeholder.clone(), DateValue::to_iso);
        let has_val = self.model.selected.is_some();

        let mut trig = InputShell::new()
            .key(anchor.clone())
            .role(Role::Button)
            .label(format!("{}: {display}", self.label))
            .focused(self.model.open)
            .gap(t.spacing.s2)
            .pad_x(t.spacing.s3, t.spacing.s3)
            .leading_icon(Builtin::Calendar)
            .child(
                text(display)
                    .font_size(crate::look::input_font_size(t))
                    .color(if has_val { c.text_strong } else { c.text_muted })
                    .grow(1.0),
            )
            .trailing(
                icon(Builtin::ChevronDown)
                    .size(12.0)
                    .color(c.text_muted)
                    .el(),
            )
            .build(cx)
            .expanded(self.model.open)
            .min_w(168.0)
            .press(t, Press::Standard);

        if let Some(get) = self.get {
            trig = trig.on_press_with(move |s, _| get(s).toggle());
        }
        let trig = pressable(t, trig, false);

        if !self.model.open {
            return trig;
        }

        let mut cal = CalendarMonth::new(
            format!("{}:cal", self.key),
            self.model.visible_year,
            self.model.visible_month,
        )
        .floating(true)
        .labels(&self.labels)
        .selected(self.model.selected)
        .today(self.today);
        if let Some(get) = self.get {
            cal = cal
                .on_select(move |s, _, d| get(s).select(d))
                .on_navigate(move |s, _, (y, m)| get(s).navigate(y, m));
        }

        // The overlay carries the surface and its enter and exit, so the calendar stays while
        // it fades out.
        let mut ov = overlay_surface(t, overlay())
            .key(format!("{}:ov", self.key))
            .anchor(anchor)
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
            .child(cal.build(cx));
        if let Some(get) = self.get {
            ov = ov.on_dismiss(move |s| get(s).close());
        }

        row().key(self.key).child(trig).child(ov)
    }
}

/// Segment ordering for an inline [`DateField`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateOrder {
    /// ISO order: `YYYY / MM / DD`.
    #[default]
    Ymd,
    /// US order: `MM / DD / YYYY`.
    Mdy,
    /// European order: `DD / MM / YYYY`.
    Dmy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DateSeg {
    Year,
    Month,
    Day,
}

impl DateSeg {
    /// The highest value the segment takes in `v`'s year and month.
    fn max(self, v: DateValue) -> u32 {
        match self {
            DateSeg::Year => 9999,
            DateSeg::Month => 12,
            DateSeg::Day => u32::from(days_in_month(v.year, v.month)),
        }
    }

    /// `v` with this segment set to `n`, the day pulled back into the month.
    fn set(self, v: DateValue, n: u32) -> DateValue {
        let n = n.clamp(1, self.max(v));
        match self {
            DateSeg::Year => DateValue::new(n as i32, v.month, v.day),
            DateSeg::Month => DateValue::new(v.year, n as u8, v.day),
            DateSeg::Day => DateValue::new(v.year, v.month, n as u8),
        }
    }
}

/// The year, month and day segments of a field whose value `V` holds a date (`get`/`put`), in
/// `order`, keyed by `keys`.
pub(crate) fn date_segments<V: Copy + 'static>(
    v: DateValue,
    order: DateOrder,
    keys: [String; 3],
    get: fn(V) -> DateValue,
    put: fn(V, DateValue) -> V,
) -> Vec<Seg<V>> {
    let parts = match order {
        DateOrder::Ymd => [DateSeg::Year, DateSeg::Month, DateSeg::Day],
        DateOrder::Mdy => [DateSeg::Month, DateSeg::Day, DateSeg::Year],
        DateOrder::Dmy => [DateSeg::Day, DateSeg::Month, DateSeg::Year],
    };
    parts
        .into_iter()
        .zip(keys)
        .map(|(part, key)| {
            let (name, width, now) = match part {
                DateSeg::Year => ("Year", 4, v.year.max(0) as u32),
                DateSeg::Month => ("Month", 2, u32::from(v.month)),
                DateSeg::Day => ("Day", 2, u32::from(v.day)),
            };
            Seg {
                key,
                name,
                width,
                shown: format!("{now:0w$}", w = width as usize),
                now,
                min: 1,
                max: part.max(v),
                // A day is typed before its month in some orders: take any day a month has.
                cap: if part == DateSeg::Day {
                    31
                } else {
                    part.max(v)
                },
                set: Rc::new(move |x: V, n| put(x, part.set(get(x), n))),
                step: Rc::new(move |x: V, d| put(x, step_date_segment(get(x), part, d))),
                letter: None,
            }
        })
        .collect()
}

/// Inline segmented date input (`YYYY / MM / DD`, `MM / DD / YYYY`, or `DD / MM / YYYY`).
///
/// A segment takes the focus by a press or Tab. Bound to a [`SegmentedModel`], it is typed in:
/// the digits fill the segment, and a complete segment moves the focus to the next one; a digit
/// that would make no date (`00` for a day) is refused, a day past the end of the month is
/// pulled back, Backspace drops a digit, and leaving a segment keeps what its digits make.
/// Arrow Up/Down step a segment; Arrow Left/Right move between segments.
pub struct DateField<S> {
    key: Key,
    label: String,
    segments: Segments<S, DateValue>,
    order: DateOrder,
    invalid: bool,
}

impl<S: 'static> DateField<S> {
    /// Creates an inline segmented date field displaying `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: DateValue) -> DateField<S> {
        DateField {
            key: key.into(),
            label: label.into(),
            segments: Segments::new(value),
            order: DateOrder::Ymd,
            invalid: false,
        }
    }

    /// Shows `model` and keeps it: what is typed, and the date once a segment is complete.
    /// [`DateField::on_change`] still hears every new date.
    pub fn bind(
        mut self,
        model: &SegmentedModel<DateValue>,
        get: fn(&mut S) -> &mut SegmentedModel<DateValue>,
    ) -> Self {
        self.segments.bind(model, get);
        self
    }

    /// Sets the segment display order (`Ymd`, `Mdy`, or `Dmy`).
    pub fn order(mut self, order: DateOrder) -> Self {
        self.order = order;
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.segments.disabled = on;
        self
    }

    /// The date is not one the app takes (out of its range): the line is the danger colour.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Called with each new date: a step, an adjustment, or a segment typed in.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateValue) + 'static) -> Self {
        self.segments.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the inline segmented date field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let disabled = self.segments.disabled;
        let size = InputSize::Medium;
        let keys = [0, 1, 2].map(|i| format!("{}:seg:{i}", self.key));
        let segs = date_segments(self.segments.value, self.order, keys, |v| v, |_, d| d);
        let mut shell = InputShell::new()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .focused(!disabled && cx.focus_within(self.key.as_str()))
            .inner_focus(true)
            .invalid(self.invalid)
            .disabled(disabled)
            .gap(2.0)
            .size(size)
            .pad_x(10.0, size.inset(t).pad(1.0))
            .leading_icon(Builtin::Calendar)
            .child(el().w(4.0).shrink(0.0));
        for (i, pill) in self.segments.pills(cx, segs, size).into_iter().enumerate() {
            if i > 0 {
                shell = shell.child(separator(t, "/"));
            }
            shell = shell.child(pill);
        }
        shell.build(cx).shrink(0.0)
    }
}

/// The muted mark between two segments (`/`, `-`, `:`).
pub(crate) fn separator<S: 'static>(t: &Theme, mark: &'static str) -> El<S> {
    text(mark)
        .font_size(crate::look::input_font_size(t))
        .family(Family::Mono)
        .color(t.colors.text_muted)
}

fn step_date_segment(v: DateValue, seg: DateSeg, delta: i32) -> DateValue {
    match seg {
        DateSeg::Year => DateValue::new((v.year + delta).clamp(1, 9999), v.month, v.day),
        DateSeg::Month => {
            let m = ((i32::from(v.month) - 1 + delta).rem_euclid(12) + 1) as u8;
            DateValue::new(v.year, m, v.day)
        }
        DateSeg::Day => {
            let max_d = i32::from(days_in_month(v.year, v.month));
            let d = ((i32::from(v.day) - 1 + delta).rem_euclid(max_d) + 1) as u8;
            DateValue::new(v.year, v.month, d)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_name_months_and_weekdays_and_default_to_numbers() {
        let d = CalendarLabels::default();
        assert_eq!((d.month(1), d.month(12), d.month(0)), ("01", "12", "01"));
        assert!(!d.has_weekdays());
        let l = CalendarLabels::new(
            ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"],
            ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
        );
        assert_eq!((l.month(2), l.weekday(0), l.weekday(8)), ("F", "Su", "Mo"));
        assert!(l.has_weekdays());
    }

    #[test]
    fn gregorian_calendar_math_handles_leap_years_and_navigation() {
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(1900));
        assert!(is_leap_year(2000));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        let d = DateValue::parse_iso("2026-12-04").unwrap();
        assert_eq!(d.to_iso(), "2026-12-04");
        assert_eq!(d.weekday(), 5); // Friday
        assert_eq!(d.next_month(), DateValue::new(2027, 1, 4));
        assert_eq!(d.add_days(30), DateValue::new(2027, 1, 3));
        assert_eq!(d.add_days(-4), DateValue::new(2026, 11, 30));
    }

    #[test]
    fn date_field_segment_stepping_wraps_and_clamps_leap_days() {
        let feb_leap = DateValue::new(2024, 2, 29);
        assert_eq!(
            step_date_segment(feb_leap, DateSeg::Year, 1),
            DateValue::new(2025, 2, 28)
        );
        assert_eq!(
            step_date_segment(DateValue::new(2026, 12, 31), DateSeg::Month, 1),
            DateValue::new(2026, 1, 31)
        );
        assert_eq!(
            step_date_segment(DateValue::new(2026, 4, 30), DateSeg::Day, 1),
            DateValue::new(2026, 4, 1)
        );
    }
}
