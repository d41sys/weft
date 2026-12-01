//! How numbers and dates are written, which the app can set.
//!
//! The toolkit writes the numbers it shows (a stepper's value, the numbers of an ordered list,
//! what a slider tells assistive technology) with the hooks of the window's `Formats`
//! (`Runtime::set_formats`). Until the app supplies its own they write plain digits with a
//! point, and a date as year-month-day. An app that wants the digits, separators and order of
//! a locale gives a function for each.
//!
//! ```
//! use weft::{Date, Formats};
//!
//! let formats = Formats::new()
//!     .with_number(|v, decimals| format!("{v:.decimals$}").replace('.', ","))
//!     .with_date(|d| format!("{:02}/{:02}/{}", d.day, d.month, d.year));
//! assert_eq!(formats.number(1.5, 2), "1,50");
//! assert_eq!(formats.date(Date::new(2026, 3, 9)), "09/03/2026");
//! ```

use std::fmt;
use std::sync::Arc;

/// A day of the calendar (proleptic Gregorian).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
}

impl Date {
    pub fn new(year: i32, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

type NumberHook = Arc<dyn Fn(f64, usize) -> String + Send + Sync>;
type DateHook = Arc<dyn Fn(Date) -> String + Send + Sync>;

/// The functions that write numbers and dates.
#[derive(Clone, Default)]
pub struct Formats {
    number: Option<NumberHook>,
    date: Option<DateHook>,
}

impl fmt::Debug for Formats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Formats")
            .field("number", &self.number.is_some())
            .field("date", &self.date.is_some())
            .finish()
    }
}

impl PartialEq for Formats {
    fn eq(&self, other: &Formats) -> bool {
        fn same<T: ?Sized>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
            match (a, b) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
        }
        same(&self.number, &other.number) && same(&self.date, &other.date)
    }
}

impl Formats {
    /// Plain digits with a point, and dates as year-month-day.
    pub fn new() -> Formats {
        Formats::default()
    }

    /// How a number is written, given its value and the places it has after the point.
    pub fn with_number(
        mut self,
        f: impl Fn(f64, usize) -> String + Send + Sync + 'static,
    ) -> Formats {
        self.number = Some(Arc::new(f));
        self
    }

    /// How a date is written.
    pub fn with_date(mut self, f: impl Fn(Date) -> String + Send + Sync + 'static) -> Formats {
        self.date = Some(Arc::new(f));
        self
    }

    /// `value` with `decimals` places, written as the hook says.
    pub fn number(&self, value: f64, decimals: usize) -> String {
        match &self.number {
            Some(f) => f(value, decimals),
            None => plain(value, decimals),
        }
    }

    pub fn date(&self, date: Date) -> String {
        match &self.date {
            Some(f) => f(date),
            None => date.to_string(),
        }
    }
}

/// `v` with `decimals` places and no sign on a negative zero.
fn plain(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        s[1..].to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_numbers_have_no_negative_zero() {
        assert_eq!(Formats::new().number(-0.001, 1), "0.0");
        assert_eq!(Formats::new().number(-2.5, 1), "-2.5");
    }
}
