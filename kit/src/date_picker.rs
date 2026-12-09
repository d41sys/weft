//! Gregorian calendar math, [`DateValue`], inline [`CalendarMonth`], and popover [`DatePicker`].

use std::fmt;
use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Builtin, Color, Cross, Cx, El, Family, Key, KeyEvent, Placement, Role,
    Side, col, el, icon, overlay, row, text,
};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::input_shell::InputShell;
use crate::look::{
    Handler, PRESS_SCALE, hover, overlay_surface, pressable, quick, selected_fill, tone_tint,
};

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
                    .pressed_scale(crate::look::PRESS_SCALE)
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
            .pressed_scale(PRESS_SCALE);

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
    /// How many digits the segment shows.
    fn width(self) -> u32 {
        match self {
            DateSeg::Year => 4,
            DateSeg::Month | DateSeg::Day => 2,
        }
    }

    /// The highest value the segment takes in `v`'s year and month.
    fn max(self, v: DateValue) -> u32 {
        match self {
            DateSeg::Year => 9999,
            DateSeg::Month => 12,
            DateSeg::Day => u32::from(days_in_month(v.year, v.month)),
        }
    }

    fn of(self, v: DateValue) -> u32 {
        match self {
            DateSeg::Year => v.year.max(0) as u32,
            DateSeg::Month => u32::from(v.month),
            DateSeg::Day => u32::from(v.day),
        }
    }

    /// `v` with this segment set to `n` (`1..=max`), the day pulled back into the month.
    fn set(self, v: DateValue, n: u32) -> DateValue {
        let n = n.clamp(1, self.max(v));
        match self {
            DateSeg::Year => DateValue::new(n as i32, v.month, v.day),
            DateSeg::Month => DateValue::new(v.year, n as u8, v.day),
            DateSeg::Day => DateValue::new(v.year, v.month, n as u8),
        }
    }
}

/// The digits typed so far into one segment of a [`DateField`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Typing {
    seg: DateSeg,
    digits: u32,
    count: u32,
}

/// What a digit typed into a segment does.
#[derive(Debug, PartialEq, Eq)]
enum Typed {
    /// Refused: the segment could not end as a date (`00` for a month).
    Refused,
    /// Kept: more digits could follow.
    Pending(Typing),
    /// The segment is complete: the date, and the focus moves on.
    Done(DateValue),
}

/// Types digit `d` into `seg` of `v`. The digits add up while they can still make a value of the
/// segment; one that would pass its highest starts the segment again. The segment is complete
/// when it has all its digits or no further digit could fit (`4` for a month).
fn type_digit(v: DateValue, typing: Option<Typing>, seg: DateSeg, d: u32) -> Typed {
    let (mut digits, mut count) = match typing {
        Some(t) if t.seg == seg => (t.digits * 10 + d, t.count + 1),
        _ => (d, 1),
    };
    let max = seg.max(v);
    if digits > max {
        (digits, count) = (d, 1);
    }
    if count >= seg.width() || digits * 10 > max {
        if digits == 0 {
            Typed::Refused
        } else {
            Typed::Done(seg.set(v, digits))
        }
    } else {
        Typed::Pending(Typing { seg, digits, count })
    }
}

/// Backspace in `seg`: drops the last digit typed, or the last digit shown.
fn erase_digit(v: DateValue, typing: Option<Typing>, seg: DateSeg) -> Typing {
    let (digits, count) = match typing {
        Some(t) if t.seg == seg => (t.digits, t.count),
        _ => {
            let n = seg.of(v);
            (n, n.checked_ilog10().map_or(1, |l| l + 1))
        }
    };
    let count = count.saturating_sub(1);
    Typing {
        seg,
        digits: if count == 0 { 0 } else { digits / 10 },
        count,
    }
}

/// What the typed digits leave when the segment loses the focus: the value they make, or `v`
/// when they make none.
fn finish_typing(v: DateValue, typing: Option<Typing>) -> DateValue {
    match typing {
        Some(t) if t.count > 0 && t.digits > 0 => t.seg.set(v, t.digits),
        _ => v,
    }
}

/// What a [`DateField`] keeps between keys: the date, and the digits typed so far into a
/// segment. Bind it with [`DateField::bind`] to make the field typeable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateFieldModel {
    value: DateValue,
    typing: Option<Typing>,
}

impl DateFieldModel {
    /// A model holding `value`, nothing typed.
    pub fn new(value: DateValue) -> DateFieldModel {
        DateFieldModel {
            value,
            typing: None,
        }
    }

    /// The date.
    pub fn value(&self) -> DateValue {
        self.value
    }

    /// Sets the date and drops what was being typed.
    pub fn set(&mut self, value: DateValue) {
        self.value = value;
        self.typing = None;
    }

    /// Whether a segment holds digits that are not the date yet.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }
}

/// Inline segmented date input (`YYYY / MM / DD`, `MM / DD / YYYY`, or `DD / MM / YYYY`).
///
/// A segment takes the focus by a press or Tab. Bound to a [`DateFieldModel`], it is typed in:
/// the digits fill the segment, and a complete segment moves the focus to the next one; a digit
/// that would make no date (`00` for a day) is refused, a day past the end of the month is
/// pulled back, Backspace drops a digit, and leaving a segment keeps what its digits make.
/// Arrow Up/Down step a segment; Arrow Left/Right move between segments.
pub struct DateField<S> {
    key: Key,
    label: String,
    value: DateValue,
    typing: Option<Typing>,
    get: Option<fn(&mut S) -> &mut DateFieldModel>,
    order: DateOrder,
    disabled: bool,
    invalid: bool,
    on_change: Option<Handler<S, DateValue>>,
}

impl<S: 'static> DateField<S> {
    /// Creates an inline segmented date field displaying `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: DateValue) -> DateField<S> {
        DateField {
            key: key.into(),
            label: label.into(),
            value,
            typing: None,
            get: None,
            order: DateOrder::Ymd,
            disabled: false,
            invalid: false,
            on_change: None,
        }
    }

    /// Shows `model` and keeps it: what is typed, and the date once a segment is complete.
    /// [`DateField::on_change`] still hears every new date.
    pub fn bind(mut self, model: &DateFieldModel, get: fn(&mut S) -> &mut DateFieldModel) -> Self {
        self.value = model.value;
        self.typing = model.typing;
        self.get = Some(get);
        self
    }

    /// Sets the segment display order (`Ymd`, `Mdy`, or `Dmy`).
    pub fn order(mut self, order: DateOrder) -> Self {
        self.order = order;
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// The date is not one the app takes (out of its range): the line is the danger colour.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Called with each new date: a step, an adjustment, or a segment typed in.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateValue) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the inline segmented date field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let focused = !self.disabled && cx.focus_within(self.key.as_str());
        let segs = match self.order {
            DateOrder::Ymd => [DateSeg::Year, DateSeg::Month, DateSeg::Day],
            DateOrder::Mdy => [DateSeg::Month, DateSeg::Day, DateSeg::Year],
            DateOrder::Dmy => [DateSeg::Day, DateSeg::Month, DateSeg::Year],
        };
        let seg_keys: Vec<String> = (0..3).map(|i| format!("{}:seg:{i}", self.key)).collect();
        let font = crate::look::input_font_size(t);

        let mut shell = InputShell::new()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .focused(focused)
            .inner_focus(true)
            .invalid(self.invalid)
            .disabled(self.disabled)
            .gap(2.0)
            .pad_x(10.0, 5.0)
            .leading_icon(Builtin::Calendar)
            .child(el().w(4.0).shrink(0.0));

        for (idx, seg) in segs.into_iter().enumerate() {
            if idx > 0 {
                shell = shell.child(
                    text("/")
                        .font_size(font)
                        .family(Family::Mono)
                        .color(c.text_muted),
                );
            }
            let k = seg_keys[idx].clone();
            let seg_focused = !self.disabled && cx.is_focused(&k);
            let width = seg.width() as usize;
            let now = seg.of(self.value);
            let digits = format!("{now:0width$}");
            // The digits typed so far stand in for the value, right-aligned in its width.
            let typed = self
                .typing
                .filter(|tp| seg_focused && tp.seg == seg)
                .map(|tp| {
                    let words = if tp.count == 0 {
                        String::new()
                    } else {
                        format!("{:0n$}", tp.digits, n = tp.count as usize)
                    };
                    format!("{words:>width$}")
                });
            let name = match seg {
                DateSeg::Year => "Year",
                DateSeg::Month => "Month",
                DateSeg::Day => "Day",
            };

            let mut pill = row()
                .key(k.clone())
                .role(Role::Slider)
                .label(name)
                .range(f64::from(now), 1.0, f64::from(seg.max(self.value)), 1.0)
                .value_text(digits.clone())
                .h(24.0)
                .pad_xy(6.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if seg_focused {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if self.disabled {
                    Color::TRANSPARENT
                } else if seg_focused {
                    crate::look::hover_selected(t)
                } else {
                    hover(t)
                })
                .focus_ring(Color::TRANSPARENT)
                .animate(quick(t))
                .child(
                    text(typed.clone().unwrap_or(digits))
                        .font_size(font)
                        .family(Family::Mono)
                        .weight(if seg_focused {
                            t.text.weight.medium
                        } else {
                            t.text.weight.regular
                        })
                        .color(if typed.is_some() {
                            c.accent
                        } else {
                            c.text_strong
                        }),
                );

            if !self.disabled {
                let prev_k = idx.checked_sub(1).map(|p| seg_keys[p].clone());
                let next_k = seg_keys.get(idx + 1).cloned();
                let val = self.value;
                let typing = self.typing;
                let get = self.get;
                let on_change = self.on_change.clone();
                // Keeps the new state in the model, and tells the app when the date changed.
                let commit = Rc::new(
                    move |s: &mut S, a: &mut Act, next: DateValue, typing: Option<Typing>| {
                        let was = get.map_or(val, |get| {
                            let m = get(s);
                            let was = m.value;
                            m.value = next;
                            m.typing = typing;
                            was
                        });
                        if next != was
                            && let Some(f) = &on_change
                        {
                            f(s, a, next);
                        }
                    },
                );
                let (on_key, on_blur, on_adjust) = (Rc::clone(&commit), Rc::clone(&commit), commit);
                let focus_self = k.clone();
                let mut interactive = pill
                    .on_press_with(move |_, a| a.focus(focus_self.clone()))
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        let m = ev.mods;
                        if m.cmd || m.ctrl || m.alt {
                            return false;
                        }
                        // Keys can come faster than the view is built: the model is the truth.
                        let (val, typing) = get.map_or((val, typing), |g| {
                            let m = g(s);
                            (m.value, m.typing)
                        });
                        let typed_digit = ev
                            .key
                            .chars()
                            .next()
                            .filter(|_| ev.key.chars().count() == 1)
                            .and_then(|ch| ch.to_digit(10));
                        match ev.key.as_str() {
                            _ if typed_digit.is_some() && get.is_some() => {
                                let d = typed_digit.unwrap_or(0);
                                match type_digit(val, typing, seg, d) {
                                    Typed::Refused => {}
                                    Typed::Pending(tp) => on_key(s, a, val, Some(tp)),
                                    Typed::Done(next) => {
                                        on_key(s, a, next, None);
                                        if let Some(nk) = &next_k {
                                            a.focus(nk.clone());
                                        }
                                    }
                                }
                                true
                            }
                            "Backspace" if get.is_some() => {
                                on_key(s, a, val, Some(erase_digit(val, typing, seg)));
                                true
                            }
                            "ArrowUp" | "ArrowDown" => {
                                let delta = if ev.key == "ArrowUp" { 1 } else { -1 };
                                let from = finish_typing(val, typing);
                                on_key(s, a, step_date_segment(from, seg, delta), None);
                                true
                            }
                            "ArrowLeft" => prev_k.as_ref().is_some_and(|pk| {
                                a.focus(pk.clone());
                                true
                            }),
                            "ArrowRight" => next_k.as_ref().is_some_and(|nk| {
                                a.focus(nk.clone());
                                true
                            }),
                            _ => false,
                        }
                    })
                    .on_focus_change_with(move |s, a, has| {
                        // Leaving a segment keeps what its digits make, or puts the date back.
                        let Some(get) = get.filter(|_| !has) else {
                            return;
                        };
                        let m = *get(s);
                        if m.typing.is_some_and(|tp| tp.seg == seg) {
                            on_blur(s, a, finish_typing(m.value, m.typing), None);
                        }
                    });
                if self.on_change.is_some() || get.is_some() {
                    interactive = interactive.on_adjust_with(move |s, a, adjust| {
                        if let Some(next) = adjust_date_segment(val, seg, adjust) {
                            on_adjust(s, a, next, None);
                        }
                    });
                }
                pill = pressable(t, interactive, false).focus_ring(Color::TRANSPARENT);
            }
            shell = shell.child(pill);
        }

        shell.build(cx).shrink(0.0)
    }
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

fn adjust_date_segment(v: DateValue, seg: DateSeg, adjust: Adjust) -> Option<DateValue> {
    match adjust {
        Adjust::Increment => Some(step_date_segment(v, seg, 1)),
        Adjust::Decrement => Some(step_date_segment(v, seg, -1)),
        Adjust::Set(raw) if raw.is_finite() => {
            let rounded = raw.round();
            Some(match seg {
                DateSeg::Year => DateValue::new(rounded.clamp(1.0, 9999.0) as i32, v.month, v.day),
                DateSeg::Month => DateValue::new(v.year, rounded.clamp(1.0, 12.0) as u8, v.day),
                DateSeg::Day => {
                    let max_d = f64::from(days_in_month(v.year, v.month));
                    DateValue::new(v.year, v.month, rounded.clamp(1.0, max_d) as u8)
                }
            })
        }
        Adjust::Set(_) => None,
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
    fn date_field_typing_completes_refuses_and_pulls_back() {
        let v = DateValue::new(2026, 4, 30);
        // A month of 4 cannot take a second digit: complete at once.
        assert_eq!(
            type_digit(v, None, DateSeg::Month, 4),
            Typed::Done(DateValue::new(2026, 4, 30))
        );
        // 1 waits; 2 makes 12.
        let Typed::Pending(one) = type_digit(v, None, DateSeg::Month, 1) else {
            panic!("1 waits for a second digit");
        };
        assert_eq!(
            type_digit(v, Some(one), DateSeg::Month, 2),
            Typed::Done(DateValue::new(2026, 12, 30))
        );
        // 00 makes no month.
        let Typed::Pending(zero) = type_digit(v, None, DateSeg::Month, 0) else {
            panic!("0 waits");
        };
        assert_eq!(type_digit(v, Some(zero), DateSeg::Month, 0), Typed::Refused);
        // April has 30 days: 3 then 1 starts the day again at 1.
        let Typed::Pending(three) = type_digit(v, None, DateSeg::Day, 3) else {
            panic!("3 waits");
        };
        assert!(matches!(
            type_digit(v, Some(three), DateSeg::Day, 1),
            Typed::Pending(Typing {
                digits: 1,
                count: 1,
                ..
            })
        ));
        // Leaving keeps what the digits make, or nothing.
        assert_eq!(finish_typing(v, Some(three)), DateValue::new(2026, 4, 3));
        assert_eq!(finish_typing(v, Some(zero)), v);
        // Backspace drops the last digit shown.
        let erased = erase_digit(v, None, DateSeg::Day);
        assert_eq!((erased.digits, erased.count), (3, 1));
        // A year is typed in full.
        let mut typing = None;
        for d in [2, 0, 2] {
            let Typed::Pending(t) = type_digit(v, typing, DateSeg::Year, d) else {
                panic!("a year waits for four digits");
            };
            typing = Some(t);
        }
        assert_eq!(
            type_digit(v, typing, DateSeg::Year, 8),
            Typed::Done(DateValue::new(2028, 4, 30))
        );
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
