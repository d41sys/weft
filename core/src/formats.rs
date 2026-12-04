//! How numbers, dates and lists are written.
//!
//! The toolkit writes the numbers it shows (a stepper's value, the numbers of an ordered list,
//! what a slider tells assistive technology) with the window's `Formats`. They write what the
//! person's language does when the host has told the runtime which they prefer (`Formats::for_locale`
//! has a small set of languages: digits, separators, how a number is grouped, a date with the
//! month's name, a list joined with "and" or "or"). Until then they write plain digits with a
//! point, and a date as year-month-day, so a test that does not say a language gets the same text
//! on every machine. An app that wants other text gives a function for each
//! (`Runtime::set_formats`).
//!
//! ```
//! use weft_core::{Date, Formats, ListKind};
//!
//! let vi = Formats::for_locale("vi-VN");
//! assert_eq!(vi.number(1234567.5, 1), "1.234.567,5");
//! assert_eq!(vi.date_long(Date::new(2026, 3, 9)), "9 tháng 3, 2026");
//! assert_eq!(vi.list(&["táo", "lê", "cam"], ListKind::And), "táo, lê và cam");
//!
//! let own = Formats::new()
//!     .with_number(|v, decimals| format!("{v:.decimals$}").replace('.', ","))
//!     .with_date(|d| format!("{:02}/{:02}/{}", d.day, d.month, d.year));
//! assert_eq!(own.number(1.5, 2), "1,50");
//! assert_eq!(own.date(Date::new(2026, 3, 9)), "09/03/2026");
//! ```

use std::fmt;
use std::sync::Arc;

use crate::locale::Tag;
use crate::locale::data::{self, Data};

/// A day of the calendar (proleptic Gregorian).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    /// Calendar year.
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
}

impl Date {
    /// Creates a calendar date from year, month (1..=12), and day (1..=31).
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
type ListHook = Arc<dyn Fn(&[&str], ListKind) -> String + Send + Sync>;

/// How the items of a list are joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListKind {
    /// "a, b, and c": all of them.
    And,
    /// "a, b, or c": one of them.
    Or,
}

/// The functions that write numbers, dates and lists.
#[derive(Clone, Default)]
pub struct Formats {
    number: Option<NumberHook>,
    date: Option<DateHook>,
    list: Option<ListHook>,
    locale: Option<(Tag, Data)>,
}

impl fmt::Debug for Formats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Formats")
            .field("number", &self.number.is_some())
            .field("date", &self.date.is_some())
            .field("list", &self.list.is_some())
            .field("locale", &self.locale())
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
        same(&self.number, &other.number)
            && same(&self.date, &other.date)
            && same(&self.list, &other.list)
            && self.locale() == other.locale()
    }
}

impl Formats {
    /// Plain digits with a point, and dates as year-month-day.
    pub fn new() -> Formats {
        Formats::default()
    }

    /// What the language and region `tag` (`vi-VN`, `en_GB`, `ar`) write; plain digits for a
    /// language the toolkit has no data for (see `locale::data`), so `locale()` says `None` then.
    pub fn for_locale(tag: &str) -> Formats {
        let tag = Tag::parse(tag);
        match data::resolve(&tag) {
            Some(d) => Formats {
                locale: Some((tag, d)),
                ..Formats::default()
            },
            None => Formats::default(),
        }
    }

    /// What the first of `preferred` that the toolkit has data for writes.
    pub fn for_locales<S: AsRef<str>>(preferred: &[S]) -> Formats {
        preferred
            .iter()
            .map(|t| Formats::for_locale(t.as_ref()))
            .find(|f| f.locale.is_some())
            .unwrap_or_default()
    }

    /// The tag of the language and region the formats write, if they follow one.
    pub fn locale(&self) -> Option<String> {
        self.locale.as_ref().map(|(t, _)| t.to_tag())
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

    /// How the items of a list are joined.
    pub fn with_list(
        mut self,
        f: impl Fn(&[&str], ListKind) -> String + Send + Sync + 'static,
    ) -> Formats {
        self.list = Some(Arc::new(f));
        self
    }

    /// `value` with `decimals` places, written as the hook or the language says.
    pub fn number(&self, value: f64, decimals: usize) -> String {
        match (&self.number, &self.locale) {
            (Some(f), _) => f(value, decimals),
            (None, Some((_, d))) => locale_number(d, value, decimals),
            (None, None) => plain(value, decimals),
        }
    }

    /// `fraction` (0.25 is a quarter) as a percentage with `decimals` places: `25%`, `25 %`,
    /// `%25`, as the language puts it.
    pub fn percent(&self, fraction: f64, decimals: usize) -> String {
        let n = self.number(fraction * 100.0, decimals);
        let pattern = self.locale.as_ref().map_or("{n}%", |(_, d)| d.percent);
        pattern.replace("{n}", &n)
    }

    /// A date as it is written short: numbers only.
    pub fn date(&self, date: Date) -> String {
        match (&self.date, &self.locale) {
            (Some(f), _) => f(date),
            (None, Some((_, d))) => locale_date(d, d.short, date),
            (None, None) => date.to_string(),
        }
    }

    /// A date as it is written long, with the name of the month where the language writes one.
    pub fn date_long(&self, date: Date) -> String {
        match &self.locale {
            Some((_, d)) => locale_date(d, d.long, date),
            None => self.date(date),
        }
    }

    /// The items joined: "a, b, and c" or "a, b, or c" in English, as the language joins them.
    pub fn list<S: AsRef<str>>(&self, items: &[S], kind: ListKind) -> String {
        if let Some(f) = &self.list {
            let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
            return f(&items, kind);
        }
        let (lang, d) = match &self.locale {
            Some((t, d)) => (t.language.as_str(), *d),
            None => ("en", data::english()),
        };
        let pattern = match kind {
            ListKind::And => d.and,
            ListKind::Or => d.or,
        };
        join(lang, kind, &pattern, items)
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

/// Arabic-Indic digits for the ASCII ones of `s`.
fn arabic_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32(0x660 + (c as u32 - '0' as u32)).unwrap_or(c),
            c => c,
        })
        .collect()
}

fn locale_number(d: &Data, v: f64, decimals: usize) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return format!("{}\u{221e}", if v < 0.0 { d.minus } else { "" });
    }
    let s = plain(v, decimals);
    let (negative, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.as_str()),
    };
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (s, None),
    };
    let mut out = String::new();
    if negative {
        out.push_str(d.minus);
    }
    // Groups from the right: three, then three (or two, where the language counts so).
    let n = int.len();
    if n < 3 + d.min_group {
        out.push_str(int);
    } else {
        let mut parts = Vec::new();
        let (mut end, mut size) = (n, 3);
        while end > size {
            parts.push(&int[end - size..end]);
            end -= size;
            if d.indian {
                size = 2;
            }
        }
        parts.push(&int[..end]);
        parts.reverse();
        out.push_str(&parts.join(d.group));
    }
    if let Some(frac) = frac {
        out.push_str(d.decimal);
        out.push_str(frac);
    }
    if d.arabic_digits {
        arabic_digits(&out)
    } else {
        out
    }
}

fn locale_date(d: &Data, pattern: &str, date: Date) -> String {
    let month_name = d
        .months
        .get(usize::from(date.month).wrapping_sub(1))
        .copied()
        .unwrap_or("");
    let out = pattern
        .replace("{dd}", &format!("{:02}", date.day))
        .replace("{d}", &date.day.to_string())
        .replace("{mm}", &format!("{:02}", date.month))
        .replace("{m}", &date.month.to_string())
        .replace("{y}", &(date.year + d.year_offset).to_string());
    // The name goes in last: it has no digits to turn into Arabic ones.
    if d.arabic_digits {
        arabic_digits(&out).replace("{M}", month_name)
    } else {
        out.replace("{M}", month_name)
    }
}

/// Whether Spanish says `e` and not `y` before `word`: it starts with the sound of `i`.
fn spanish_i(word: &str) -> bool {
    let w = word.trim_start().to_lowercase();
    (w.starts_with('i')
        && !w.starts_with("ie")
        && !w.starts_with("ia")
        && !w.starts_with("io")
        && !w.starts_with("iu"))
        || (w.starts_with("hi")
            && !w.starts_with("hie")
            && !w.starts_with("hia")
            && !w.starts_with("hio")
            && !w.starts_with("hiu"))
}

/// Whether Spanish says `u` and not `o` before `word`: it starts with the sound of `o`.
fn spanish_o(word: &str) -> bool {
    let w = word.trim_start().to_lowercase();
    w.starts_with('o') || w.starts_with("ho") || w.starts_with('8')
}

fn join<S: AsRef<str>>(lang: &str, kind: ListKind, p: &data::ListPattern, items: &[S]) -> String {
    // The last join of Spanish changes its word before the sound that would be said twice.
    let last_join = |pattern: &str, last: &str| -> String {
        match (lang, kind) {
            ("es", ListKind::And) if spanish_i(last) => pattern.replace(" y ", " e "),
            ("es", ListKind::Or) if spanish_o(last) => pattern.replace(" o ", " u "),
            _ => pattern.to_string(),
        }
    };
    let put = |pattern: &str, a: &str, b: &str| pattern.replace("{0}", a).replace("{1}", b);
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [a, b] => put(&last_join(p.two, b.as_ref()), a.as_ref(), b.as_ref()),
        [first, middle @ .., last] => {
            // From the end: the last two, then each before them, then the first.
            let (second_last, between) = middle.split_last().expect("three or more items");
            let mut tail = put(
                &last_join(p.end, last.as_ref()),
                second_last.as_ref(),
                last.as_ref(),
            );
            for item in between.iter().rev() {
                tail = put(p.middle, item.as_ref(), &tail);
            }
            put(p.start, first.as_ref(), &tail)
        }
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
