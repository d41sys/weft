//! Calendar arithmetic of months, quarters, years and weeks, and the ranges a day makes.

use crate::date_picker::{DateValue, days_in_month};
use crate::date_range::DateRange;

/// The years the pickers keep to, so that no arithmetic on them overflows.
const YEARS: (i32, i32) = (1, 9999);

fn year_held(year: i32) -> i32 {
    year.clamp(YEARS.0, YEARS.1)
}

/// How many years a page of the year grid shows.
pub(super) const YEAR_PAGE: i32 = 12;

/// The first day of the week that holds `date`, for weeks that start on `first_weekday`
/// (`0` = Sunday, `1` = Monday, `6` = Saturday; past 6 wraps).
pub fn week_start_of(date: DateValue, first_weekday: u8) -> DateValue {
    let back = (i32::from(date.weekday()) - i32::from(first_weekday % 7)).rem_euclid(7);
    date.add_days(-back)
}

/// The place of `date` in its year, `1` for the first of January.
pub fn day_of_year(date: DateValue) -> u16 {
    DateRange::new(DateValue::new(date.year, 1, 1), date).len_days() as u16
}

/// A span of whole calendar time the period pickers choose: a month, a quarter, a year or a
/// week.
pub trait Period: Copy + Ord + std::fmt::Debug + 'static {
    /// The period that holds `date`.
    fn of(date: DateValue) -> Self;
    /// Its first day.
    fn first_day(self) -> DateValue;
    /// Its last day.
    fn last_day(self) -> DateValue;
    /// The period `by` periods on (back when negative).
    fn step(self, by: i32) -> Self;
    /// The end of the key of its cell.
    fn id(self) -> String;
    /// The page of its picker's grid that shows it.
    fn page(self) -> i32;
    /// The periods of a page, in reading order.
    fn page_cells(page: i32) -> Vec<Self>;
    /// How many cells are in a row of the grid.
    const COLUMNS: usize;
}

/// A month of a year. Ordered by year, then month.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonthValue {
    /// The year.
    pub year: i32,
    /// `1..=12`.
    pub month: u8,
}

impl MonthValue {
    /// `month` of `year`, the month held to `1..=12`.
    pub fn new(year: i32, month: u8) -> MonthValue {
        MonthValue {
            year: year_held(year),
            month: month.clamp(1, 12),
        }
    }

    /// Months since January of year 0.
    pub(super) fn index(self) -> i32 {
        self.year * 12 + i32::from(self.month) - 1
    }

    pub(super) fn from_index(i: i32) -> MonthValue {
        let i = i.clamp(YEARS.0 * 12, YEARS.1 * 12 + 11);
        MonthValue::new(i.div_euclid(12), (i.rem_euclid(12) + 1) as u8)
    }
}

impl Period for MonthValue {
    fn of(date: DateValue) -> Self {
        MonthValue::new(date.year, date.month)
    }

    fn first_day(self) -> DateValue {
        DateValue::new(self.year, self.month, 1)
    }

    fn last_day(self) -> DateValue {
        DateValue::new(self.year, self.month, days_in_month(self.year, self.month))
    }

    fn step(self, by: i32) -> Self {
        MonthValue::from_index(self.index().saturating_add(by))
    }

    fn id(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    fn page(self) -> i32 {
        self.year
    }

    fn page_cells(page: i32) -> Vec<Self> {
        (1..=12).map(|m| MonthValue::new(page, m)).collect()
    }

    const COLUMNS: usize = 3;
}

/// A quarter of a year: three months. Ordered by year, then quarter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuarterValue {
    /// The year.
    pub year: i32,
    /// `1..=4`.
    pub quarter: u8,
}

impl QuarterValue {
    /// Quarter `quarter` of `year`, held to `1..=4`.
    pub fn new(year: i32, quarter: u8) -> QuarterValue {
        QuarterValue {
            year: year_held(year),
            quarter: quarter.clamp(1, 4),
        }
    }
}

impl Period for QuarterValue {
    fn of(date: DateValue) -> Self {
        QuarterValue::new(date.year, (date.month - 1) / 3 + 1)
    }

    fn first_day(self) -> DateValue {
        DateValue::new(self.year, self.quarter * 3 - 2, 1)
    }

    fn last_day(self) -> DateValue {
        MonthValue::new(self.year, self.quarter * 3).last_day()
    }

    fn step(self, by: i32) -> Self {
        let i = (self.year * 4 + i32::from(self.quarter) - 1)
            .saturating_add(by)
            .clamp(YEARS.0 * 4, YEARS.1 * 4 + 3);
        QuarterValue::new(i.div_euclid(4), (i.rem_euclid(4) + 1) as u8)
    }

    fn id(self) -> String {
        format!("{:04}-Q{}", self.year, self.quarter)
    }

    fn page(self) -> i32 {
        self.year
    }

    fn page_cells(page: i32) -> Vec<Self> {
        (1..=4).map(|q| QuarterValue::new(page, q)).collect()
    }

    const COLUMNS: usize = 2;
}

/// A year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct YearValue {
    /// The year.
    pub year: i32,
}

impl YearValue {
    /// The year `year`.
    pub fn new(year: i32) -> YearValue {
        YearValue {
            year: year_held(year),
        }
    }
}

impl Period for YearValue {
    fn of(date: DateValue) -> Self {
        YearValue::new(date.year)
    }

    fn first_day(self) -> DateValue {
        DateValue::new(self.year, 1, 1)
    }

    fn last_day(self) -> DateValue {
        DateValue::new(self.year, 12, 31)
    }

    fn step(self, by: i32) -> Self {
        YearValue::new(self.year.saturating_add(by))
    }

    fn id(self) -> String {
        format!("{:04}", self.year)
    }

    fn page(self) -> i32 {
        self.year.div_euclid(YEAR_PAGE)
    }

    fn page_cells(page: i32) -> Vec<Self> {
        let first = page.saturating_mul(YEAR_PAGE);
        (0..YEAR_PAGE)
            .map(|i| YearValue::new(first.saturating_add(i)))
            .collect()
    }

    const COLUMNS: usize = 3;
}

/// An ISO 8601 week: Monday to Sunday, in the year that holds its Thursday, so the last days
/// of December can be in week 1 and the first days of January in week 52 or 53.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WeekValue {
    /// The week's year (not always the year of all its days).
    pub year: i32,
    /// `1..=53`.
    pub week: u8,
}

impl WeekValue {
    /// Week `week` of `year`, the week held to the weeks that year has.
    pub fn new(year: i32, week: u8) -> WeekValue {
        let year = year_held(year);
        WeekValue {
            year,
            week: week.clamp(1, weeks_in_year(year)),
        }
    }
}

/// How many ISO weeks `year` has: 53 when it starts on a Thursday, or is a leap year that
/// starts on a Wednesday; else 52.
pub fn weeks_in_year(year: i32) -> u8 {
    // The 28th of December is always in the last week of its year.
    WeekValue::of(DateValue::new(year, 12, 28)).week
}

impl Period for WeekValue {
    fn of(date: DateValue) -> Self {
        let thursday = week_start_of(date, 1).add_days(3);
        WeekValue {
            year: thursday.year,
            week: ((day_of_year(thursday) - 1) / 7 + 1) as u8,
        }
    }

    fn first_day(self) -> DateValue {
        // The 4th of January is always in week 1.
        week_start_of(DateValue::new(self.year, 1, 4), 1).add_days((i32::from(self.week) - 1) * 7)
    }

    fn last_day(self) -> DateValue {
        self.first_day().add_days(6)
    }

    fn step(self, by: i32) -> Self {
        let days = by.clamp(-600_000, 600_000) * 7;
        let to = WeekValue::of(self.first_day().add_days(days));
        WeekValue::new(to.year, to.week)
    }

    fn id(self) -> String {
        format!("{:04}-W{:02}", self.year, self.week)
    }

    /// The month of its Thursday, counted from January of year 0.
    fn page(self) -> i32 {
        MonthValue::of(self.first_day().add_days(3)).index()
    }

    /// Six weeks from the week that holds the first of the month.
    fn page_cells(page: i32) -> Vec<Self> {
        let first = week_start_of(MonthValue::from_index(page).first_day(), 1);
        (0..6)
            .map(|i| WeekValue::of(first.add_days(i * 7)))
            .collect()
    }

    const COLUMNS: usize = 1;
}

/// A range of days a person names by how it sits against today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DatePreset {
    /// Today alone.
    Today,
    /// The day before today.
    Yesterday,
    /// This many days, ending today (`Last(7)` is today and the six before it).
    Last(u16),
    /// The week of today, whole.
    ThisWeek,
    /// The week before that.
    LastWeek,
    /// The month of today, whole.
    ThisMonth,
    /// The month before that.
    LastMonth,
    /// The quarter of today, whole.
    ThisQuarter,
    /// The quarter before that.
    LastQuarter,
    /// The year of today, whole.
    ThisYear,
    /// The year before that.
    LastYear,
}

impl DatePreset {
    /// The days it stands for on `today`, with weeks starting on `first_weekday`
    /// (`0` = Sunday).
    pub fn range(self, today: DateValue, first_weekday: u8) -> DateRange {
        fn whole(p: impl Period) -> DateRange {
            DateRange::new(p.first_day(), p.last_day())
        }
        let week = week_start_of(today, first_weekday);
        match self {
            DatePreset::Today => DateRange::new(today, today),
            DatePreset::Yesterday => {
                let d = today.add_days(-1);
                DateRange::new(d, d)
            }
            DatePreset::Last(n) => DateRange::new(today.add_days(1 - i32::from(n.max(1))), today),
            DatePreset::ThisWeek => DateRange::new(week, week.add_days(6)),
            DatePreset::LastWeek => DateRange::new(week.add_days(-7), week.add_days(-1)),
            DatePreset::ThisMonth => whole(MonthValue::of(today)),
            DatePreset::LastMonth => whole(MonthValue::of(today).step(-1)),
            DatePreset::ThisQuarter => whole(QuarterValue::of(today)),
            DatePreset::LastQuarter => whole(QuarterValue::of(today).step(-1)),
            DatePreset::ThisYear => whole(YearValue::of(today)),
            DatePreset::LastYear => whole(YearValue::of(today).step(-1)),
        }
    }
}
