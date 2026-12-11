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
        .replace("{y}", &date.year.saturating_add(d.year_offset).to_string());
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
    let rest = w.strip_prefix('h').unwrap_or(&w);
    if rest.starts_with('í') {
        return true;
    }
    let Some(after_i) = rest.strip_prefix('i') else {
        return false;
    };
    !after_i.starts_with(['a', 'e', 'o', 'u', 'á', 'é', 'ó', 'ú'])
}

/// Whether Spanish says `u` and not `o` before `word`: it starts with the sound of `o`.
fn spanish_o(word: &str) -> bool {
    let w = word.trim_start().to_lowercase();
    let rest = w.strip_prefix('h').unwrap_or(&w);
    rest.starts_with(['o', 'ó']) || w.starts_with('8')
}

/// Substitutes `{0}` with `a` and `{1}` with `b` in a single pass over `pattern` so literal
/// placeholders inside `a` or `b` are never re-scanned.
fn substitute_pair(pattern: &str, a: &str, b: &str) -> String {
    let mut out = String::with_capacity(pattern.len() + a.len() + b.len());
    let mut rest = pattern;
    while let Some(brace) = rest.find('{') {
        out.push_str(&rest[..brace]);
        rest = &rest[brace..];
        if let Some(after) = rest.strip_prefix("{0}") {
            out.push_str(a);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("{1}") {
            out.push_str(b);
            rest = after;
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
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
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [a, b] => substitute_pair(&last_join(p.two, b.as_ref()), a.as_ref(), b.as_ref()),
        [first, middle @ .., last] => {
            // From the end: the last two, then each before them, then the first.
            let (second_last, between) = middle.split_last().expect("three or more items");
            let mut tail = substitute_pair(
                &last_join(p.end, last.as_ref()),
                second_last.as_ref(),
                last.as_ref(),
            );
            for item in between.iter().rev() {
                tail = substitute_pair(p.middle, item.as_ref(), &tail);
            }
            substitute_pair(p.start, first.as_ref(), &tail)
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

    #[test]
    fn list_preserves_literal_placeholders_in_items() {
        let en = Formats::for_locale("en-US");
        assert_eq!(
            en.list(&["item {1}", "next"], ListKind::And),
            "item {1} and next"
        );
        assert_eq!(
            en.list(&["a {1}", "b {0}", "c {1}"], ListKind::And),
            "a {1}, b {0}, and c {1}"
        );
        assert_eq!(
            en.list(&["a {1}", "b {1}", "c {0}", "d {1}"], ListKind::Or),
            "a {1}, b {1}, c {0}, or d {1}"
        );
        let ja = Formats::for_locale("ja-JP");
        assert_eq!(
            ja.list(&["{1}あ", "{0}い", "{1}う"], ListKind::And),
            "{1}あ、{0}い、{1}う"
        );
    }

    #[test]
    fn join_handles_reversed_placeholders_without_rescanning() {
        let reversed = data::ListPattern {
            two: "{1} then {0}",
            start: "{1}; {0}",
            middle: "{1}; {0}",
            end: "{1} & {0}",
        };
        assert_eq!(
            join("en", ListKind::And, &reversed, &["first {1}", "second {0}"]),
            "second {0} then first {1}"
        );
        assert_eq!(
            join("en", ListKind::And, &reversed, &["a {1}", "b {0}", "c {1}"]),
            "c {1} & b {0}; a {1}"
        );
        assert_eq!(
            substitute_pair("{{0}} {2} {1} {", "A {1}", "B {0}"),
            "{A {1}} {2} B {0} {"
        );
    }

    #[test]
    fn locale_date_saturates_extreme_year_offset() {
        let th = Formats::for_locale("th-TH");
        assert_eq!(
            th.date(Date::new(i32::MAX, 1, 1)),
            format!("1/1/{}", i32::MAX)
        );
        assert_eq!(
            th.date_long(Date::new(i32::MAX, 1, 1)),
            format!("1 มกราคม {}", i32::MAX)
        );
        assert_eq!(th.date(Date::new(2026, 3, 9)), "9/3/2569");
    }

    #[test]
    fn spanish_euphony_handles_accented_i_and_o() {
        let es = Formats::for_locale("es-ES");
        // Accented í / hí start with /i/ and take "e".
        assert_eq!(es.list(&["oro", "ídolo"], ListKind::And), "oro e ídolo");
        assert_eq!(es.list(&["agua", "hígado"], ListKind::And), "agua e hígado");
        assert_eq!(
            es.list(&["uno", "dos", "Íñigo"], ListKind::And),
            "uno, dos e Íñigo"
        );
        assert_eq!(
            es.list(&["uno", "dos", "Híbrido"], ListKind::And),
            "uno, dos e Híbrido"
        );
        // Diphthongs keep "y".
        assert_eq!(es.list(&["agua", "hielo"], ListKind::And), "agua y hielo");
        assert_eq!(es.list(&["oro", "hierro"], ListKind::And), "oro y hierro");
        assert_eq!(
            es.list(&["átomos", "iones"], ListKind::And),
            "átomos y iones"
        );
        assert_eq!(es.list(&["átomos", "ión"], ListKind::And), "átomos y ión");
        assert_eq!(
            es.list(&["sílaba", "hiato"], ListKind::And),
            "sílaba y hiato"
        );
        // Accented ó / hó and 8 start with /o/ and take "u".
        assert_eq!(
            es.list(&["música", "ópera"], ListKind::Or),
            "música u ópera"
        );
        assert_eq!(
            es.list(&["teatro", "Ópera"], ListKind::Or),
            "teatro u Ópera"
        );
        assert_eq!(es.list(&["casa", "hórreo"], ListKind::Or), "casa u hórreo");
        assert_eq!(
            es.list(&["casa", "Hóspede"], ListKind::Or),
            "casa u Hóspede"
        );
        assert_eq!(
            es.list(&["abeja", "hormiga"], ListKind::Or),
            "abeja u hormiga"
        );
        assert_eq!(es.list(&["siete", "ocho"], ListKind::Or), "siete u ocho");
        assert_eq!(es.list(&["7", "8"], ListKind::Or), "7 u 8");
        assert_eq!(es.list(&["uno", "dos"], ListKind::Or), "uno o dos");
    }
}
