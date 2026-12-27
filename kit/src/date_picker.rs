//! Gregorian calendar math, [`DateValue`], inline [`CalendarMonth`], and popover [`DatePicker`].

use std::fmt;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cross, Cx, Direction, El, Family, Key, KeyEvent, Placement, Role,
    Side, Theme, col, el, overlay, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{
    Action, Handler, Press, Pressing, Travel, hover, overlay_surface, pressable, quick, switch_in,
    tone_tint,
};
use crate::segments::{
    Getter, Group, Parse, Seg, SegmentedModel, Segments, fit_between, getter, out_of,
    pasted_numbers,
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
    /// The buttons to the year before and after, over the months of a [`CalendarMonth`]
    /// (`previous` and `next` when empty).
    pub years: [String; 2],
    /// The buttons to the page of years before and after, over the years of a
    /// [`CalendarMonth`] (`previous` and `next` when empty).
    pub year_pages: [String; 2],
    /// The button back to today.
    pub today: String,
    /// What tools call the calendar.
    pub calendar: String,
    /// The month, week, day and agenda views.
    pub views: [String; 4],
    /// What an empty agenda says.
    pub no_events: String,
    /// The year, month and day segments of a typed date, as tools call them.
    pub segments: [String; 3],
    /// The start and the end of a [`DateRangePicker`](crate::DateRangePicker), as tools call
    /// them.
    pub range_ends: [String; 2],
}

impl Default for CalendarLabels {
    fn default() -> Self {
        CalendarLabels {
            months: std::array::from_fn(|i| format!("{:02}", i + 1)),
            weekdays: Default::default(),
            previous: String::new(),
            next: String::new(),
            years: Default::default(),
            year_pages: Default::default(),
            today: String::new(),
            calendar: String::new(),
            views: Default::default(),
            no_events: String::new(),
            segments: Default::default(),
            range_ends: Default::default(),
        }
    }
}

impl CalendarLabels {
    /// Names the year, month and day segments of a typed date, for tools.
    pub fn segment_names(
        mut self,
        year: impl Into<String>,
        month: impl Into<String>,
        day: impl Into<String>,
    ) -> Self {
        self.segments = [year.into(), month.into(), day.into()];
        self
    }

    /// Names the start and the end of a range, for tools.
    pub fn range_names(mut self, start: impl Into<String>, end: impl Into<String>) -> Self {
        self.range_ends = [start.into(), end.into()];
        self
    }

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

    /// Names the buttons to the year before and after, over the months.
    pub fn year_navigation(mut self, previous: impl Into<String>, next: impl Into<String>) -> Self {
        self.years = [previous.into(), next.into()];
        self
    }

    /// Names the buttons to the page of years before and after, over the years.
    pub fn year_page_navigation(
        mut self,
        previous: impl Into<String>,
        next: impl Into<String>,
    ) -> Self {
        self.year_pages = [previous.into(), next.into()];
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

/// How many years a page of the year grid of a [`CalendarMonth`] shows.
const YEARS_PER_PAGE: i32 = 12;

/// The first year of the page of years that holds `year`.
fn year_page(year: i32) -> i32 {
    year - year.rem_euclid(YEARS_PER_PAGE)
}

/// What a [`CalendarMonth`] shows. Its header title goes up a level, from the days to the
/// months to the years; picking a year or a month, or Escape, comes back down one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CalendarLevel {
    /// The days of the month, a week to a row.
    #[default]
    Days,
    /// The twelve months of the year, three to a row.
    Months,
    /// A page of twelve years, three to a row.
    Years,
}

impl CalendarLevel {
    /// The level the header title opens: the months from the days, the years from the months.
    pub fn up(self) -> CalendarLevel {
        match self {
            CalendarLevel::Days => CalendarLevel::Months,
            CalendarLevel::Months | CalendarLevel::Years => CalendarLevel::Years,
        }
    }

    /// The level a pick or Escape goes back to: the months from the years, the days from the
    /// months.
    pub fn down(self) -> CalendarLevel {
        match self {
            CalendarLevel::Years => CalendarLevel::Months,
            CalendarLevel::Months | CalendarLevel::Days => CalendarLevel::Days,
        }
    }

    /// The cells in a row of the level's grid.
    fn columns(self) -> i32 {
        match self {
            CalendarLevel::Days => 7,
            CalendarLevel::Months | CalendarLevel::Years => 3,
        }
    }

    /// The first and the last day of the page that shows `(year, month)`.
    fn page(self, year: i32, month: u8) -> (DateValue, DateValue) {
        match self {
            CalendarLevel::Days => Spot::Month(year, month).span(),
            CalendarLevel::Months => Spot::Year(year).span(),
            CalendarLevel::Years => {
                let first = year_page(year);
                (
                    Spot::Year(first).span().0,
                    Spot::Year(first + YEARS_PER_PAGE - 1).span().1,
                )
            }
        }
    }

    /// The `(year, month)` a page before (`dir` `-1`) or after (`1`) `(year, month)`.
    fn turn(self, year: i32, month: u8, dir: i32) -> (i32, u8) {
        match self {
            CalendarLevel::Days => Spot::Month(year, month).moved(dir).shown(month),
            CalendarLevel::Months => (year + dir, month),
            CalendarLevel::Years => (year + YEARS_PER_PAGE * dir, month),
        }
    }
}

/// One cell of a [`CalendarMonth`] at any level: a day, a month of a year, or a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Day(DateValue),
    Month(i32, u8),
    Year(i32),
}

impl Spot {
    /// The first and the last day the cell stands for.
    fn span(self) -> (DateValue, DateValue) {
        match self {
            Spot::Day(d) => (d, d),
            Spot::Month(y, m) => (
                DateValue::new(y, m, 1),
                DateValue::new(y, m, days_in_month(y, m)),
            ),
            Spot::Year(y) => (DateValue::new(y, 1, 1), DateValue::new(y, 12, 31)),
        }
    }

    /// The cell `by` cells on, in reading order.
    fn moved(self, by: i32) -> Spot {
        match self {
            Spot::Day(d) => Spot::Day(d.add_days(by)),
            Spot::Month(y, m) => {
                let i = y * 12 + i32::from(m) - 1 + by;
                Spot::Month(i.div_euclid(12), (i.rem_euclid(12) + 1) as u8)
            }
            Spot::Year(y) => Spot::Year(y + by),
        }
    }

    /// The same cell a page before (`dir` `-1`) or after (`1`): the same day of the month
    /// next to it (pulled back into it), the same month of the year next to it, the year a page
    /// of years on.
    fn paged(self, dir: i32) -> Spot {
        match self {
            Spot::Day(d) if dir < 0 => Spot::Day(d.prev_month()),
            Spot::Day(d) => Spot::Day(d.next_month()),
            Spot::Month(..) => self.moved(12 * dir),
            Spot::Year(y) => Spot::Year(y + YEARS_PER_PAGE * dir),
        }
    }

    /// The key of the cell in the calendar keyed `base`.
    fn key(self, base: &str) -> String {
        match self {
            Spot::Day(d) => format!("{base}:{}", d.to_iso()),
            Spot::Month(_, m) => format!("{base}:month:{m}"),
            Spot::Year(y) => format!("{base}:year:{y}"),
        }
    }

    /// The `(year, month)` the calendar shows to have the cell on its page; `month` stays
    /// where the cell names none.
    fn shown(self, month: u8) -> (i32, u8) {
        match self {
            Spot::Day(d) => (d.year, d.month),
            Spot::Month(y, m) => (y, m),
            Spot::Year(y) => (y, month),
        }
    }

    /// Whether the cell is on the page that shows `(year, month)`.
    fn on_page(self, (year, month): (i32, u8)) -> bool {
        match self {
            Spot::Day(d) => (d.year, d.month) == (year, month),
            Spot::Month(y, _) => y == year,
            Spot::Year(y) => year_page(y) == year_page(year),
        }
    }

    /// The cell nearest this one with a day between the bounds: the bound's own day, month or
    /// year when this one is past it.
    fn within(self, (min, max): (Option<DateValue>, Option<DateValue>)) -> Spot {
        match self {
            Spot::Day(d) => {
                let mut d = d;
                if let Some(lo) = min {
                    d = d.max(lo);
                }
                if let Some(hi) = max {
                    d = d.min(hi);
                }
                Spot::Day(d)
            }
            Spot::Month(y, m) => {
                let mut at = (y, m);
                if let Some(lo) = min {
                    at = at.max((lo.year, lo.month));
                }
                if let Some(hi) = max {
                    at = at.min((hi.year, hi.month));
                }
                Spot::Month(at.0, at.1)
            }
            Spot::Year(y) => {
                let mut y = y;
                if let Some(lo) = min {
                    y = y.max(lo.year);
                }
                if let Some(hi) = max {
                    y = y.min(hi.year);
                }
                Spot::Year(y)
            }
        }
    }
}

/// Whether a span of days has a day between `min` and `max`.
fn admits(
    (min, max): (Option<DateValue>, Option<DateValue>),
    (first, last): (DateValue, DateValue),
) -> bool {
    min.is_none_or(|lo| last >= lo) && max.is_none_or(|hi| first <= hi)
}

/// How a cell of a [`CalendarMonth`] is marked, the same at every level.
#[derive(Clone, Copy, Default)]
struct Mark {
    /// It holds the selected day or an end of the range: the accent.
    edge: bool,
    /// It is inside the range: the accent's tint.
    span: bool,
    /// It holds today: a ring in the accent.
    today: bool,
    /// It is past the bounds: dimmed, and it takes no press.
    out: bool,
    /// It is outside the page (a day of the month next to it): muted words.
    muted: bool,
}

/// What a [`CalendarMonth`] does on a press or a key: the page it shows, and the app's
/// handlers.
struct Wire<S> {
    key: String,
    shown: (i32, u8),
    selected: Option<DateValue>,
    bounds: (Option<DateValue>, Option<DateValue>),
    navigate: Option<Handler<S, (i32, u8)>>,
    view: Option<Handler<S, CalendarLevel>>,
}

impl<S> Wire<S> {
    /// Shows the page `(year, month)`; `false` when it is another and the app turns no pages.
    fn show(&self, s: &mut S, a: &mut Act, to: (i32, u8)) -> bool {
        if to == self.shown {
            return true;
        }
        let Some(nav) = &self.navigate else {
            return false;
        };
        nav(s, a, to);
        true
    }

    /// Goes to `level` on the page `(year, month)`, the focus on the cell that stands for it:
    /// its year, its month, or the selected day (the first of the month when it is elsewhere).
    /// A cell past the bounds gives way to the nearest one inside them, page and all, so the
    /// focus never lands on a cell that takes none.
    fn go(&self, s: &mut S, a: &mut Act, level: CalendarLevel, to: (i32, u8)) {
        let Some(view) = &self.view else {
            return;
        };
        let (year, month) = to;
        let land = match level {
            CalendarLevel::Days => Spot::Day(
                self.selected
                    .filter(|d| (d.year, d.month) == to)
                    .unwrap_or(DateValue::new(year, month, 1)),
            ),
            CalendarLevel::Months => Spot::Month(year, month),
            CalendarLevel::Years => Spot::Year(year),
        }
        .within(self.bounds);
        if !self.show(s, a, land.shown(month)) {
            return;
        }
        view(s, a, level);
        a.focus(land.key(&self.key));
    }

    /// Moves the focus to cell `to`, turning the page when it is on another; a cell past the
    /// bounds keeps the focus where it is.
    fn reach(&self, s: &mut S, a: &mut Act, to: Spot) {
        if admits(self.bounds, to.span())
            && (to.on_page(self.shown) || self.show(s, a, to.shown(self.shown.1)))
        {
            a.focus(to.key(&self.key));
        }
    }
}

/// The keys of a cell at `spot` in a grid `columns` wide: the arrows move a cell or a row (Left
/// and Right mirrored right to left), Page Up and Page Down move a page. Enter presses it.
fn cell_keys<S: 'static>(cell: El<S>, wire: &Rc<Wire<S>>, spot: Spot, columns: i32) -> El<S> {
    let wire = Rc::clone(wire);
    cell.on_key_with(move |s, a, ev: &KeyEvent| {
        let m = ev.mods;
        if m.ctrl || m.alt || m.cmd || m.shift {
            return false;
        }
        let ahead = if a.rtl() { -1 } else { 1 };
        let to = match ev.key.as_str() {
            "ArrowLeft" => spot.moved(-ahead),
            "ArrowRight" => spot.moved(ahead),
            "ArrowUp" => spot.moved(-columns),
            "ArrowDown" => spot.moved(columns),
            "PageUp" => spot.paged(-1),
            "PageDown" => spot.paged(1),
            _ => return false,
        };
        wire.reach(s, a, to);
        true
    })
}

/// A cell of a [`CalendarMonth`], drawn as its `mark` says at every level: its fill, its
/// words and its ring. The caller sizes and rounds it, and wires its press and keys.
fn mark_cell<S: 'static>(
    t: &Theme,
    key: String,
    label: String,
    words: String,
    size: f32,
    mark: Mark,
) -> El<S> {
    let c = &t.colors;
    let fill = if mark.edge {
        c.accent
    } else if mark.span {
        tone_tint(t, Tone::Accent)
    } else {
        Color::TRANSPARENT
    };
    let ink = if mark.edge {
        c.on_accent
    } else if mark.muted {
        c.text_muted
    } else {
        c.text_strong
    };
    let cell = el()
        .key(key)
        .role(Role::Button)
        .press(t, Press::Standard)
        .label(label)
        .selected(mark.edge)
        .fill(fill)
        .hover_fill(if mark.edge { c.accent_hover } else { hover(t) })
        .animate(quick(t))
        .center()
        .child(
            text(words)
                .font_size(size)
                .weight(if mark.edge || mark.today {
                    t.text.weight.semibold
                } else {
                    t.text.weight.regular
                })
                .color(ink),
        );
    if mark.today && !mark.edge {
        cell.border(1.0, c.accent)
    } else {
        cell
    }
}

/// Inline calendar: the days of a month, with month navigation, a today ring, a selected day
/// pill and an optional continuous range. Its header title opens the months of the year, then a
/// page of years ([`CalendarLevel`]), each marked like the days and dimmed past the bounds.
///
/// The arrow keys move the focus a cell or a row, Page Up and Page Down a page, Enter picks, and
/// Escape goes back down a level.
pub struct CalendarMonth<S> {
    key: Key,
    visible_year: i32,
    visible_month: u8,
    level: CalendarLevel,
    selected: Option<DateValue>,
    range: Option<(DateValue, DateValue)>,
    today: Option<DateValue>,
    min: Option<DateValue>,
    max: Option<DateValue>,
    embedded: bool,
    floating: bool,
    labels: CalendarLabels,
    on_select: Option<Handler<S, DateValue>>,
    on_navigate: Option<Handler<S, (i32, u8)>>,
    on_level: Option<Handler<S, CalendarLevel>>,
}

impl<S: 'static> CalendarMonth<S> {
    /// Creates a calendar grid showing `(year, month)`.
    pub fn new(key: impl Into<Key>, year: i32, month: u8) -> CalendarMonth<S> {
        CalendarMonth {
            key: key.into(),
            visible_year: year,
            visible_month: month.clamp(1, 12),
            level: CalendarLevel::Days,
            selected: None,
            range: None,
            today: None,
            min: None,
            max: None,
            embedded: false,
            floating: false,
            labels: CalendarLabels::default(),
            on_select: None,
            on_navigate: None,
            on_level: None,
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

    /// The first and the last day that can be picked (`None`: no bound). A day, a month or a
    /// year with none of its days between them is dimmed and takes no press, and the header
    /// arrows stop at the last page that has one.
    pub fn bounds(mut self, min: Option<DateValue>, max: Option<DateValue>) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// Shows the days, the months or the years ([`CalendarLevel::Days`] unless told).
    pub fn level(mut self, level: CalendarLevel) -> Self {
        self.level = level;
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

    /// Called with the `(year, month)` to show: from the header arrows, Page Up and Page Down,
    /// the arrow keys past the page, and a month or a year picked.
    pub fn on_navigate(mut self, f: impl Fn(&mut S, &mut weft::Act, (i32, u8)) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    /// Called with the level to show. Without it the header title is words, not a button, and
    /// the calendar stays at its level.
    pub fn on_level(mut self, f: impl Fn(&mut S, &mut weft::Act, CalendarLevel) + 'static) -> Self {
        self.on_level = Some(Rc::new(f));
        self
    }

    /// How the cell at `spot` is marked.
    fn mark(&self, spot: Spot) -> Mark {
        let (first, last) = spot.span();
        let holds = |d: DateValue| d >= first && d <= last;
        let ends = self.range.is_some_and(|(a, b)| holds(a) || holds(b));
        Mark {
            edge: self.selected.is_some_and(holds) || ends,
            span: self.range.is_some_and(|(a, b)| a <= last && b >= first),
            today: self.today.is_some_and(holds),
            out: !admits((self.min, self.max), (first, last)),
            muted: false,
        }
    }

    /// Builds the calendar month grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let (year, month) = (self.visible_year, self.visible_month);
        let level = self.level;
        let bounds = (self.min, self.max);
        let first = DateValue::new(year, month, 1);
        let leading = usize::from(first.weekday());
        let days = days_in_month(year, month);
        let total_rows = if self.embedded && leading + usize::from(days) <= 35 {
            5
        } else {
            6
        };
        let wire = Rc::new(Wire {
            key: key.clone(),
            shown: (year, month),
            selected: self.selected,
            bounds,
            navigate: self.on_navigate.clone(),
            view: self.on_level.clone(),
        });

        let [before, after] = match level {
            CalendarLevel::Days => [&self.labels.previous, &self.labels.next],
            CalendarLevel::Months => [&self.labels.years[0], &self.labels.years[1]],
            CalendarLevel::Years => [&self.labels.year_pages[0], &self.labels.year_pages[1]],
        };
        let nav_btn = |suffix: &str, glyph: Builtin, label: &str, fallback: &str, dir: i32| {
            let target = level.turn(year, month, dir);
            let mut btn = IconButton::new(
                format!("{key}:{suffix}"),
                if label.is_empty() { fallback } else { label },
                glyph,
            )
            .size(ButtonSize::Compact)
            .disabled(!admits(bounds, level.page(target.0, target.1)));
            if let Some(cb) = &self.on_navigate {
                let cb = Rc::clone(cb);
                btn = btn.on_press(move |s, a| cb(s, a, target));
            }
            // An arrow that turns to the last page disables itself under the focus: it keeps
            // the focus, so the keys go on from there.
            btn.build(cx).focus_when_disabled()
        };

        let title = match level {
            CalendarLevel::Days => format!("{} {year}", self.labels.month(month)),
            CalendarLevel::Months => year.to_string(),
            CalendarLevel::Years => {
                let from = year_page(year);
                format!("{from} – {}", from + YEARS_PER_PAGE - 1)
            }
        };
        // The title opens the level above while there is one and the app keeps the level.
        let title = if self.on_level.is_some() && level != CalendarLevel::Years {
            let wire = Rc::clone(&wire);
            Button::new(format!("{key}:title"), title)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact)
                .on_press(move |s, a| wire.go(s, a, level.up(), (year, month)))
                .build(cx)
        } else {
            text(title)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong)
        };
        let header = row()
            .w_full()
            .align(Align::Center)
            .child(nav_btn(
                "prev",
                Builtin::ChevronLeft,
                before,
                &self.labels.previous,
                -1,
            ))
            .child(row().grow(1.0).center().child(title))
            .child(nav_btn(
                "next",
                Builtin::ChevronRight,
                after,
                &self.labels.next,
                1,
            ));

        let cell_gap = if self.range.is_some() { 0.0 } else { 2.0 };
        let cell_h = if self.embedded { 30.0 } else { 32.0 };
        let week_h = if self.labels.has_weekdays() {
            24.0
        } else {
            0.0
        };
        // Every level is as high as the days of this month, so the calendar keeps its size.
        let body_h =
            week_h + t.spacing.s2 + total_rows as f32 * cell_h + (total_rows - 1) as f32 * 2.0;

        let body = match level {
            CalendarLevel::Days => {
                let mut weekdays = row().w_full().gap(cell_gap);
                for wd in 0..7 {
                    if !self.labels.has_weekdays() {
                        break;
                    }
                    let hdr_cell = el().min_h(week_h).center().child(
                        text(self.labels.weekday(wd).to_string())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    );
                    weekdays = weekdays.child(if self.embedded {
                        hdr_cell.w(0.0).grow(1.0)
                    } else {
                        hdr_cell.w(32.0)
                    });
                }

                let mut grid = col().w_full().gap(2.0);
                for week in 0..total_rows {
                    let mut line = row().w_full().gap(cell_gap);
                    for col_i in 0..7usize {
                        let date = first.add_days((week * 7 + col_i) as i32 - leading as i32);
                        let spot = Spot::Day(date);
                        let mark = Mark {
                            muted: (date.year, date.month) != (year, month),
                            ..self.mark(spot)
                        };
                        let (is_start, is_end) = match self.range {
                            Some((start, end)) => (date == start, date == end),
                            None => (false, false),
                        };
                        let mut cell = mark_cell(
                            t,
                            spot.key(&key),
                            date.to_iso(),
                            date.day.to_string(),
                            t.text.xs.size,
                            mark,
                        );
                        cell = if self.embedded {
                            cell.w(0.0).grow(1.0).min_h(cell_h)
                        } else {
                            cell.size(32.0, cell_h)
                        };
                        if self.range.is_some() {
                            let r = t.radii.small;
                            let is_sel = self.selected == Some(date);
                            let cell_radii = if is_sel || (is_start && is_end) || !mark.span {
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
                            let [tl, tr, br, bl] = cell_radii;
                            cell = cell.radius_corners(if cx.direction() == Some(Direction::Rtl) {
                                [tr, tl, bl, br]
                            } else {
                                cell_radii
                            });
                        } else {
                            cell = cell.radius(t.radii.small);
                        }
                        if let Some(cb) = self.on_select.as_ref().filter(|_| !mark.out) {
                            let cb = Rc::clone(cb);
                            cell = cell.on_press_with(move |s, a| cb(s, a, date));
                        }
                        cell = cell_keys(cell, &wire, spot, level.columns());
                        line = line.child(pressable(t, cell, mark.out));
                    }
                    grid = grid.child(line);
                }
                col().w_full().gap(t.spacing.s2).child(weekdays).child(grid)
            }
            CalendarLevel::Months | CalendarLevel::Years => {
                let columns = level.columns();
                let rows = 12 / columns;
                let tall = (body_h - (rows - 1) as f32 * 2.0) / rows as f32;
                let page_first = year_page(year);
                let mut grid = col().w_full().h(body_h).gap(2.0);
                for r in 0..rows {
                    let mut line = row().w_full().gap(2.0);
                    for i in r * columns..(r + 1) * columns {
                        let (spot, words, label, down) = if level == CalendarLevel::Months {
                            let m = i as u8 + 1;
                            let name = self.labels.month(m).to_string();
                            let label = format!("{name} {year}");
                            (Spot::Month(year, m), name, label, (year, m))
                        } else {
                            let y = page_first + i;
                            (Spot::Year(y), y.to_string(), y.to_string(), (y, month))
                        };
                        let mark = self.mark(spot);
                        let mut cell =
                            mark_cell(t, spot.key(&key), label, words, t.text.sm.size, mark)
                                .w(0.0)
                                .grow(1.0)
                                .h(tall)
                                .radius(t.radii.small);
                        if !mark.out {
                            let wire = Rc::clone(&wire);
                            cell =
                                cell.on_press_with(move |s, a| wire.go(s, a, level.down(), down));
                        }
                        cell = cell_keys(cell, &wire, spot, columns);
                        line = line.child(pressable(t, cell, mark.out));
                    }
                    grid = grid.child(line);
                }
                grid
            }
        };
        let name = match level {
            CalendarLevel::Days => "days",
            CalendarLevel::Months => "months",
            CalendarLevel::Years => "years",
        };
        // A new level grows in where the old one fades; a new page shows in place.
        let body = switch_in(format!("{key}:{name}"), Travel::Zoom, t, body);

        // Escape goes down a level; Page Up and Page Down turn the page from the header too.
        let keys = Rc::clone(&wire);
        let inner = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.calendar.clone())
            .gap(t.spacing.s2)
            .child(header)
            .child(body)
            .on_key_with(move |s, a, ev: &KeyEvent| {
                let m = ev.mods;
                if m.ctrl || m.alt || m.cmd || m.shift {
                    return false;
                }
                let dir = match ev.key.as_str() {
                    "Escape" if level != CalendarLevel::Days && keys.view.is_some() => {
                        keys.go(s, a, level.down(), keys.shown);
                        return true;
                    }
                    "PageUp" => -1,
                    "PageDown" => 1,
                    _ => return false,
                };
                let to = level.turn(year, month, dir);
                if admits(keys.bounds, level.page(to.0, to.1)) {
                    keys.show(s, a, to);
                }
                true
            });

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

/// A value that holds a calendar date: a [`DateValue`], or a
/// [`DateTimeValue`](crate::DateTimeValue) whose date a calendar picks and whose time stays.
pub trait Dated: Copy + Ord + 'static {
    /// The date.
    fn date(self) -> DateValue;
    /// This value with `date` in the place of its own.
    fn with_date(self, date: DateValue) -> Self;
}

impl Dated for DateValue {
    fn date(self) -> DateValue {
        self
    }

    fn with_date(self, date: DateValue) -> DateValue {
        date
    }
}

/// What a field with a calendar popover keeps ([`DatePicker`], and
/// [`DateTimeField`](crate::DateTimeField) with `V` a [`DateTimeValue`](crate::DateTimeValue)):
/// its value and what is being typed into it, and the popover's page, level and whether it is
/// open. The two stay in step: a typed date turns the calendar to it, and a day picked is the
/// field's new date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatePickerModel<V = DateValue> {
    field: SegmentedModel<V>,
    visible_year: i32,
    visible_month: u8,
    level: CalendarLevel,
    open: bool,
}

impl<V: Dated> DatePickerModel<V> {
    /// A closed picker holding `value`, its calendar on that month.
    pub fn new(value: V) -> DatePickerModel<V> {
        let d = value.date();
        DatePickerModel {
            field: SegmentedModel::new(value),
            visible_year: d.year,
            visible_month: d.month,
            level: CalendarLevel::Days,
            open: false,
        }
    }

    /// The value.
    pub fn value(&self) -> V {
        self.field.value()
    }

    /// Sets the value, drops what was being typed, and turns the calendar to its month.
    pub fn set(&mut self, value: V) {
        self.field.set(value);
        self.show(value.date());
    }

    /// Whether the calendar popover is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether a segment holds digits that are not the value yet.
    pub fn is_typing(&self) -> bool {
        self.field.is_typing()
    }

    /// What the calendar shows: the days, the months or the years.
    pub fn level(&self) -> CalendarLevel {
        self.level
    }

    /// The `(year, month)` the calendar shows.
    pub fn visible(&self) -> (i32, u8) {
        (self.visible_year, self.visible_month)
    }

    /// Puts `date` in the value (the time of a date and time stays) and closes the popover.
    pub fn select(&mut self, date: DateValue) {
        self.set(self.value().with_date(date));
        self.close();
    }

    /// Opens the popover on the days of the value's month, or closes it.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.level = CalendarLevel::Days;
        if self.open {
            self.show(self.value().date());
        }
    }

    /// Closes the popover.
    pub fn close(&mut self) {
        self.open = false;
        self.level = CalendarLevel::Days;
    }

    /// Navigates the visible month to `(year, month)`.
    pub fn navigate(&mut self, year: i32, month: u8) {
        self.visible_year = year;
        self.visible_month = month.clamp(1, 12);
    }

    /// Shows the days, the months or the years.
    pub fn set_level(&mut self, level: CalendarLevel) {
        self.level = level;
    }

    /// The value and what is being typed into it.
    pub(crate) fn field(&self) -> &SegmentedModel<V> {
        &self.field
    }

    /// The value and what is being typed into it, to change.
    pub(crate) fn field_mut(&mut self) -> &mut SegmentedModel<V> {
        &mut self.field
    }

    /// Turns the calendar to the month of `date`.
    fn show(&mut self, date: DateValue) {
        self.navigate(date.year, date.month);
    }
}

/// The button at the end of a dated field that opens its calendar, named `name` (the calendar's
/// name from the app, else the field's label) and keyed `key`.
pub(crate) fn calendar_button<S: 'static>(
    cx: &Cx,
    key: String,
    (calendar, label): (&str, &str),
    size: InputSize,
    (open, disabled): (bool, bool),
    on_press: Option<Action<S>>,
) -> El<S> {
    let name = if calendar.is_empty() { label } else { calendar };
    let mut button = IconButton::new(key, name, Builtin::Calendar)
        .size(size.action())
        .tone(Tone::Neutral)
        .expanded(open)
        .disabled(disabled);
    if let Some(f) = on_press {
        button = button.on_press(move |s, a| f(s, a));
    }
    button.build(cx)
}

/// What closes a popover dismissed from outside.
pub(crate) type Dismiss<S> = Rc<dyn Fn(&mut S)>;

/// The popover of a dated field, keyed `key`, under `anchor`, holding `calendar`. It carries
/// the surface and its enter and exit, so the calendar stays while it fades out.
pub(crate) fn calendar_overlay<S: 'static>(
    cx: &Cx,
    key: String,
    anchor: String,
    calendar: El<S>,
    on_dismiss: Option<Dismiss<S>>,
) -> El<S> {
    let mut ov = overlay_surface(cx.theme(), overlay())
        .key(key)
        .anchor(anchor)
        .placement(
            Placement::default()
                .side(Side::Bottom)
                .cross(Cross::Start)
                .gap(4.0),
        )
        .child(calendar);
    if let Some(f) = on_dismiss {
        ov = ov.on_dismiss(move |s| f(s));
    }
    ov
}

/// Puts the focus on `day` in the calendar keyed `cal`, held to `bounds`, and returns the day
/// focused, whose month the calendar is to show: a value typed past the bounds opens the
/// calendar on the nearest day it takes, which can take the focus.
pub(crate) fn focus_day(
    a: &mut Act,
    cal: &str,
    day: DateValue,
    (min, max): (Option<DateValue>, Option<DateValue>),
) -> DateValue {
    let d = min.map_or(day, |lo| day.max(lo));
    let d = max.map_or(d, |hi| d.min(hi));
    a.focus(Spot::Day(d).key(cal));
    d
}

/// Alt+Down on a dated `field` opens its calendar (`open`), or, when it is open, moves the
/// focus into it; `open` says where the focus goes.
pub(crate) fn open_keys<S: 'static>(field: El<S>, open: Action<S>) -> El<S> {
    field.on_key_with(move |s, a, ev: &KeyEvent| {
        let m = ev.mods;
        if !m.alt || m.cmd || m.ctrl || ev.key != "ArrowDown" {
            return false;
        }
        open(s, a);
        true
    })
}

/// The calendar a [`DatePickerModel`] field opens: its button at the end of the field and,
/// while open, the popover under `anchor`. Both [`DatePicker`] and
/// [`DateTimeField`](crate::DateTimeField) draw theirs with it.
pub(crate) struct CalendarPopover<'a, S, V> {
    pub key: &'a str,
    pub anchor: String,
    /// The field's label: the button's name when the app names no calendar.
    pub label: &'a str,
    pub model: &'a DatePickerModel<V>,
    pub get: Option<Getter<S, DatePickerModel<V>>>,
    pub labels: &'a CalendarLabels,
    pub today: Option<DateValue>,
    /// The bounds of the whole value: a day picked is held to them.
    pub bounds: (Option<V>, Option<V>),
    pub size: InputSize,
    pub disabled: bool,
    pub on_change: Option<Handler<S, V>>,
}

impl<S: 'static, V: Dated> CalendarPopover<'_, S, V> {
    /// The key of the calendar.
    fn calendar_key(&self) -> String {
        format!("{}:cal", self.key)
    }

    /// What the field gives its segments for `on_change`: the calendar turns to each new date,
    /// then the app hears it.
    pub fn follow(&self) -> Option<Handler<S, V>> {
        let get = self.get.clone()?;
        let app = self.on_change.clone();
        Some(Rc::new(move |s: &mut S, a: &mut Act, v: V| {
            get(s).show(v.date());
            if let Some(f) = &app {
                f(s, a, v);
            }
        }))
    }

    /// Opens the calendar if it is closed, and moves the focus to the field's day.
    fn opener(&self) -> Option<Action<S>> {
        let get = self.get.clone().filter(|_| !self.disabled)?;
        let cal = self.calendar_key();
        let bounds = self.date_bounds();
        Some(Rc::new(move |s: &mut S, a: &mut Act| {
            let model = get(s);
            if !model.open {
                model.toggle();
            }
            let d = focus_day(a, &cal, model.value().date(), bounds);
            model.show(d);
        }))
    }

    /// The first and the last day of the bounds.
    fn date_bounds(&self) -> (Option<DateValue>, Option<DateValue>) {
        (
            self.bounds.0.map(Dated::date),
            self.bounds.1.map(Dated::date),
        )
    }

    /// The keys of the field: Alt+Down opens the calendar, as on a select.
    pub fn field_keys(&self, field: El<S>) -> El<S> {
        match self.opener() {
            Some(open) => open_keys(field, open),
            None => field,
        }
    }

    /// The button and, while open, the popover.
    pub fn build(&self, cx: &Cx) -> (El<S>, Option<El<S>>) {
        let open = self.model.open && !self.disabled;
        let cal_key = self.calendar_key();
        let button_key = format!("{}:trigger", self.key);
        let toggle = self.get.clone().map(|get| {
            let cal = cal_key.clone();
            let bounds = self.date_bounds();
            let f: Action<S> = Rc::new(move |s: &mut S, a: &mut Act| {
                let model = get(s);
                model.toggle();
                // Opened, the keys go on in the calendar, on the field's day.
                if model.open {
                    let d = focus_day(a, &cal, model.value().date(), bounds);
                    model.show(d);
                }
            });
            f
        });
        let button = calendar_button(
            cx,
            button_key.clone(),
            (&self.labels.calendar, self.label),
            self.size,
            (open, self.disabled),
            toggle,
        );
        if !open {
            return (button, None);
        }

        let (year, month) = self.model.visible();
        let (lo, hi) = self.bounds;
        let mut cal = CalendarMonth::new(cal_key, year, month)
            .floating(true)
            .labels(self.labels)
            .selected(Some(self.model.value().date()))
            .today(self.today)
            .bounds(lo.map(Dated::date), hi.map(Dated::date))
            .level(self.model.level);
        if let Some(get) = self.get.clone() {
            let (pick, nav, lvl) = (get.clone(), get.clone(), get.clone());
            let on_change = self.on_change.clone();
            let fit = fit_between(self.bounds);
            cal = cal
                .on_select(move |s, a, d| {
                    let model = pick(s);
                    let was = model.value();
                    let next = was.with_date(d);
                    let next = fit.as_ref().map_or(next, |f| f(next));
                    model.set(next);
                    model.close();
                    // The popover closes; the focus goes back to the button that opened it.
                    a.focus(button_key.clone());
                    if next != was
                        && let Some(f) = &on_change
                    {
                        f(s, a, next);
                    }
                })
                .on_navigate(move |s, _, (y, m)| nav(s).navigate(y, m))
                .on_level(move |s, _, level| lvl(s).set_level(level));
        }
        let dismiss = self.get.clone().map(|get| {
            let f: Dismiss<S> = Rc::new(move |s: &mut S| get(s).close());
            f
        });
        let ov = calendar_overlay(
            cx,
            format!("{}:ov", self.key),
            self.anchor.clone(),
            cal.build(cx),
            dismiss,
        );
        (button, Some(ov))
    }
}

/// A date typed in segments, as a [`DateField`] is, with a button at its end that opens a
/// [`CalendarMonth`] in a popover (Alt+Down opens it from the keys too, or moves the focus
/// into it). The two stay in step: a typed date turns the calendar to its month, and a day
/// picked there is the field's date, the focus back on the button. The calendar's title goes
/// up to the months and the years ([`CalendarLevel`]). A whole date pasted into the field
/// (`2026-03-24`, or in the field's order) is taken. A date typed or pasted past the bounds
/// is kept and shown invalid; a step or a pick is held to them.
pub struct DatePicker<S> {
    key: Key,
    label: String,
    today: Option<DateValue>,
    bounds: (Option<DateValue>, Option<DateValue>),
    labels: CalendarLabels,
    order: DateOrder,
    disabled: bool,
    invalid: bool,
    model: DatePickerModel,
    get: Option<fn(&mut S) -> &mut DatePickerModel>,
    on_change: Option<Handler<S, DateValue>>,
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
            today: None,
            bounds: (None, None),
            labels: CalendarLabels::default(),
            order: DateOrder::Ymd,
            disabled: false,
            invalid: false,
            model: *model,
            get: Some(get),
            on_change: None,
        }
    }

    /// Marks `today` on the calendar grid.
    pub fn today(mut self, date: DateValue) -> Self {
        self.today = Some(date);
        self
    }

    /// The first and the last day the field and its calendar take (`None`: no bound). A date
    /// typed or pasted past one is kept and shown invalid; a step or a pick is held to it, and
    /// the calendar dims what is past them (see [`CalendarMonth::bounds`]).
    pub fn bounds(mut self, min: Option<DateValue>, max: Option<DateValue>) -> Self {
        self.bounds = (min, max);
        self
    }

    /// The month and weekday names and button names of its calendar, and the names of its
    /// segments; [`CalendarLabels::calendar`] names the button that opens it (the field's label
    /// when empty).
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.labels = labels.clone();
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

    /// The date is not one the app takes: the line is the danger colour. A date past the
    /// bounds is shown so by itself.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Called with each new date: typed, stepped, pasted or picked.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateValue) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the field and, while open, its calendar popover.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str();
        let field_key = format!("{key}:field");
        let get = self.get.map(getter);
        let popover = CalendarPopover {
            key,
            anchor: field_key.clone(),
            label: &self.label,
            model: &self.model,
            get: get.clone(),
            labels: &self.labels,
            today: self.today,
            bounds: self.bounds,
            size: InputSize::Medium,
            disabled: self.disabled,
            on_change: self.on_change.clone(),
        };
        let mut segments = Segments::new(self.model.value());
        if let Some(get) = &get {
            let get = Rc::clone(get);
            segments.bind(self.model.field(), getter(move |s| get(s).field_mut()));
        }
        segments.on_change = popover.follow().or(self.on_change.clone());
        segments.disabled = self.disabled;
        let (shell, group) = DateFrame {
            key: field_key,
            base: key,
            label: self.label.clone(),
            order: self.order,
            invalid: self.invalid,
            bounds: self.bounds,
            glyph: None,
            names: &self.labels.segments,
            open: self.model.open,
        }
        .build(cx, segments);
        let (button, ov) = popover.build(cx);
        let field = popover.field_keys(group.on(shell.trailing(button).build(cx).shrink(0.0)));
        let picker = row().key(self.key).align_self(Align::Start).child(field);
        match ov {
            Some(ov) => picker.child(ov),
            None => picker,
        }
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

/// The mark between the segments of a date, the same in every dated field.
pub(crate) const DATE_SEPARATOR: &str = "/";

/// The year, month and day segments of a field whose value `V` holds a date (`get`/`put`), in
/// `order`, keyed by `keys` and named by `names` (year, month, day).
pub(crate) fn date_segments<V: Copy + 'static>(
    v: DateValue,
    order: DateOrder,
    keys: [String; 3],
    names: &[String; 3],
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
                DateSeg::Year => (&names[0], 4, v.year.max(0) as u32),
                DateSeg::Month => (&names[1], 2, u32::from(v.month)),
                DateSeg::Day => (&names[2], 2, u32::from(v.day)),
            };
            let day = part == DateSeg::Day;
            Seg {
                key,
                name: name.clone(),
                width,
                shown: format!("{now:0w$}", w = width as usize),
                now,
                min: 1,
                max: part.max(v),
                // A day is typed before its month in some orders: take any day a month has,
                // and keep it while the month and the year are set.
                cap: if day { 31 } else { part.max(v) },
                held: day,
                set: Rc::new(move |x: V, n| put(x, part.set(get(x), n))),
                step: Rc::new(move |x: V, d| put(x, step_date_segment(get(x), part, d))),
                letter: None,
            }
        })
        .collect()
}

/// The date `nums` spell, in `order` unless the first is a whole year (`2026-03-24` in any
/// field); `None` for a date that does not exist, and for a year not written whole (`24/3/26`
/// is no date: its year could be any century's).
pub(crate) fn date_from_numbers(nums: &[u32], order: DateOrder) -> Option<DateValue> {
    let &[a, b, c] = nums else {
        return None;
    };
    let (y, m, d) = match order {
        _ if a > 31 => (a, b, c),
        DateOrder::Ymd => (a, b, c),
        DateOrder::Mdy => (c, a, b),
        DateOrder::Dmy => (c, b, a),
    };
    let (Ok(year), Ok(month), Ok(day)) = (i32::try_from(y), u8::try_from(m), u8::try_from(d))
    else {
        return None;
    };
    let ok = (1000..=9999).contains(&year)
        && (1..=12).contains(&month)
        && day >= 1
        && day <= days_in_month(year, month);
    ok.then_some(DateValue { year, month, day })
}

/// Reads a whole date pasted into a field of `order`.
fn paste_date(order: DateOrder) -> Parse<DateValue> {
    Rc::new(move |_, words| date_from_numbers(&pasted_numbers(words)?.nums, order))
}

/// The frame of a date typed in segments: what [`DateField`] and [`DatePicker`] both draw.
struct DateFrame<'a> {
    /// The key of the frame.
    key: String,
    /// The segments are keyed `{base}:seg:{i}`.
    base: &'a str,
    label: String,
    order: DateOrder,
    invalid: bool,
    bounds: (Option<DateValue>, Option<DateValue>),
    /// A picture before the segments.
    glyph: Option<Builtin>,
    names: &'a [String; 3],
    /// Its popover is open: the frame keeps the look of the focus.
    open: bool,
}

impl DateFrame<'_> {
    /// The frame and what its group takes ([`Group::on`] goes on the built frame).
    fn build<S: 'static>(
        self,
        cx: &Cx,
        mut segments: Segments<S, DateValue>,
    ) -> (InputShell<S>, Group<S>) {
        let t = cx.theme();
        let disabled = segments.disabled;
        let size = InputSize::Medium;
        segments.parse = Some(paste_date(self.order));
        segments.fit = fit_between(self.bounds);
        let invalid = self.invalid || out_of(segments.value, self.bounds);
        let keys = [0, 1, 2].map(|i| format!("{}:seg:{i}", self.base));
        let segs = date_segments(
            segments.value,
            self.order,
            keys,
            self.names,
            |v| v,
            |_, d| d,
        );
        let mut shell = InputShell::new()
            .focused(!disabled && (self.open || cx.focus_within(&self.key)))
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .inner_focus(true)
            .invalid(invalid)
            .disabled(disabled)
            .gap(2.0)
            .size(size)
            .segments();
        if let Some(glyph) = self.glyph {
            shell = shell.leading_icon(glyph);
        }
        let (pills, group) = segments.pills(cx, segs, size);
        for (i, pill) in pills.into_iter().enumerate() {
            if i > 0 {
                shell = shell.child(separator(t, DATE_SEPARATOR));
            }
            shell = shell.child(pill);
        }
        (shell, group)
    }
}

/// Inline segmented date input (`YYYY / MM / DD`, `MM / DD / YYYY`, or `DD / MM / YYYY`).
///
/// A segment takes the focus by a press or Tab. Bound to a [`SegmentedModel`], it is typed in:
/// the digits (of any script) fill the segment, and a complete segment, or a separator typed
/// after its digits, moves the focus to the next one; a digit that would make no date (`00`
/// for a day) is refused, a day typed before its month or year is kept for it (`31` then `03`
/// is the 31st of March), Backspace drops a digit (and goes back a segment from an empty one),
/// and leaving a segment keeps what its digits make. Arrow Up/Down step a segment; Arrow
/// Left/Right move between segments, mirrored right to left. A whole date pasted
/// (`2026-03-24`, or in the field's order) is taken at once. A date typed or pasted past
/// [`DateField::bounds`] is kept and shown invalid; a step is held to them. [`DatePicker`] is
/// the same field with a calendar.
pub struct DateField<S> {
    key: Key,
    label: String,
    segments: Segments<S, DateValue>,
    order: DateOrder,
    invalid: bool,
    bounds: (Option<DateValue>, Option<DateValue>),
    names: [String; 3],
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
            bounds: (None, None),
            names: Default::default(),
        }
    }

    /// Shows `model` and keeps it: what is typed, and the date once a segment is complete.
    /// [`DateField::on_change`] still hears every new date.
    pub fn bind(
        mut self,
        model: &SegmentedModel<DateValue>,
        get: fn(&mut S) -> &mut SegmentedModel<DateValue>,
    ) -> Self {
        self.segments.bind(model, getter(get));
        self
    }

    /// Sets the segment display order (`Ymd`, `Mdy`, or `Dmy`).
    pub fn order(mut self, order: DateOrder) -> Self {
        self.order = order;
        self
    }

    /// The names of the segments, for tools ([`CalendarLabels::segments`]).
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.names = labels.segments.clone();
        self
    }

    /// The first and the last date the field takes (`None`: no bound). A date typed or pasted
    /// past one is kept and shown invalid; a step is held to it.
    pub fn bounds(mut self, min: Option<DateValue>, max: Option<DateValue>) -> Self {
        self.bounds = (min, max);
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.segments.disabled = on;
        self
    }

    /// The date is not one the app takes: the line is the danger colour. A date past the
    /// bounds is shown so by itself.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Called with each new date: a step, an adjustment, a paste, or a segment typed in.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateValue) + 'static) -> Self {
        self.segments.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the inline segmented date field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str();
        let (shell, group) = DateFrame {
            key: key.to_string(),
            base: key,
            label: self.label,
            order: self.order,
            invalid: self.invalid,
            bounds: self.bounds,
            glyph: Some(Builtin::Calendar),
            names: &self.names,
            open: false,
        }
        .build(cx, self.segments);
        group
            .on(shell.build(cx))
            .shrink(0.0)
            .align_self(Align::Start)
    }
}

/// The muted mark between two segments (`/`, `:`).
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
    fn a_pasted_date_is_read_in_the_field_order_unless_a_year_leads() {
        let read = |text: &str, order| {
            date_from_numbers(&crate::segments::pasted_numbers(text)?.nums, order)
        };
        let d = Some(DateValue::new(2026, 3, 4));
        assert_eq!(read("2026-03-04", DateOrder::Dmy), d);
        assert_eq!(read("04/03/2026", DateOrder::Dmy), d);
        assert_eq!(read("03/04/2026", DateOrder::Mdy), d);
        assert_eq!(read(" 2026.3.4 ", DateOrder::Ymd), d);
        assert_eq!(read("2026-02-29", DateOrder::Ymd), None);
        assert_eq!(read("2026-03", DateOrder::Ymd), None);
        assert_eq!(read("99999999999-01-01", DateOrder::Ymd), None);
        assert_eq!(read("24/3/26", DateOrder::Dmy), None);
        assert_eq!(read("10:11:12", DateOrder::Ymd), None);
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
