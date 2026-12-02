//! What a few languages write numbers, dates and lists as: a small set of patterns, not a
//! database of the world's locales. A language that is not here is written as English is, with
//! plain digits (`Formats::for_locale` says `None` for it).
//!
//! Each language has the decimal and group separators, how it groups, the pattern of a percent,
//! the patterns of a short and a long date with the names of the months, and how it joins the
//! items of a list with "and" and with "or". The few regions that write one of these otherwise
//! than the rest of their language (`en-GB` puts the day first, `de-CH` groups with an
//! apostrophe, `es-MX` counts as English does) are patched over it in `resolve`.

use super::Tag;

/// How a list is joined: a pattern for two items, and for the first pair, the pairs between and
/// the last of three or more. `{0}` is what is before, `{1}` what is after.
#[derive(Clone, Copy)]
pub(crate) struct ListPattern {
    pub two: &'static str,
    pub start: &'static str,
    pub middle: &'static str,
    pub end: &'static str,
}

const fn pattern(
    two: &'static str,
    start: &'static str,
    middle: &'static str,
    end: &'static str,
) -> ListPattern {
    ListPattern {
        two,
        start,
        middle,
        end,
    }
}

/// What one locale writes.
#[derive(Clone, Copy)]
pub(crate) struct Data {
    pub decimal: &'static str,
    pub group: &'static str,
    pub minus: &'static str,
    /// Groups of three, then of two (`12,34,567`).
    pub indian: bool,
    /// The fewest digits before the first group's separator may be written: with 2, `1234` has
    /// none and `12 345` has one.
    pub min_group: usize,
    /// Digits are Arabic-Indic (`٠١٢٣`).
    pub arabic_digits: bool,
    /// `{n}` is the number.
    pub percent: &'static str,
    /// `{d}` and `{dd}` the day, `{m}` and `{mm}` the month as a number, `{M}` its name, `{y}`
    /// the year.
    pub short: &'static str,
    pub long: &'static str,
    pub months: &'static [&'static str; 12],
    /// Added to the year (543 for the Buddhist era, which Thai uses).
    pub year_offset: i32,
    pub and: ListPattern,
    pub or: ListPattern,
}

const NO_MONTHS: [&str; 12] = [""; 12];

static EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
static FR: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];
static DE: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];
static ES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
static IT: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];
static PT: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];
static NL: [&str; 12] = [
    "januari",
    "februari",
    "maart",
    "april",
    "mei",
    "juni",
    "juli",
    "augustus",
    "september",
    "oktober",
    "november",
    "december",
];
static RU: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];
static PL: [&str; 12] = [
    "stycznia",
    "lutego",
    "marca",
    "kwietnia",
    "maja",
    "czerwca",
    "lipca",
    "sierpnia",
    "września",
    "października",
    "listopada",
    "grudnia",
];
static TR: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
    "Kasım", "Aralık",
];
static AR: [&str; 12] = [
    "يناير",
    "فبراير",
    "مارس",
    "أبريل",
    "مايو",
    "يونيو",
    "يوليو",
    "أغسطس",
    "سبتمبر",
    "أكتوبر",
    "نوفمبر",
    "ديسمبر",
];
static HE: [&str; 12] = [
    "ינואר",
    "פברואר",
    "מרץ",
    "אפריל",
    "מאי",
    "יוני",
    "יולי",
    "אוגוסט",
    "ספטמבר",
    "אוקטובר",
    "נובמבר",
    "דצמבר",
];
static HI: [&str; 12] = [
    "जनवरी",
    "फ़रवरी",
    "मार्च",
    "अप्रैल",
    "मई",
    "जून",
    "जुलाई",
    "अगस्त",
    "सितंबर",
    "अक्तूबर",
    "नवंबर",
    "दिसंबर",
];
static ID: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];
static SV: [&str; 12] = [
    "januari",
    "februari",
    "mars",
    "april",
    "maj",
    "juni",
    "juli",
    "augusti",
    "september",
    "oktober",
    "november",
    "december",
];
static TH: [&str; 12] = [
    "มกราคม",
    "กุมภาพันธ์",
    "มีนาคม",
    "เมษายน",
    "พฤษภาคม",
    "มิถุนายน",
    "กรกฎาคม",
    "สิงหาคม",
    "กันยายน",
    "ตุลาคม",
    "พฤศจิกายน",
    "ธันวาคม",
];

/// English with the point and the comma, which a language not here is written as.
const BASE: Data = Data {
    decimal: ".",
    group: ",",
    minus: "-",
    indian: false,
    min_group: 1,
    arabic_digits: false,
    percent: "{n}%",
    short: "{m}/{d}/{y}",
    long: "{M} {d}, {y}",
    months: &EN,
    year_offset: 0,
    and: pattern("{0} and {1}", "{0}, {1}", "{0}, {1}", "{0}, and {1}"),
    or: pattern("{0} or {1}", "{0}, {1}", "{0}, {1}", "{0}, or {1}"),
};

/// What a language that has no data of its own is written as: English.
pub(crate) fn english() -> Data {
    BASE
}

const NBSP: &str = "\u{a0}";
const NNBSP: &str = "\u{202f}";

/// The data of the language and region `tag` names, `None` for a language that is not here.
pub(crate) fn resolve(tag: &Tag) -> Option<Data> {
    let region = tag.region.as_deref().unwrap_or("");
    let mut d = match tag.language.as_str() {
        "en" => {
            let mut d = BASE;
            match region {
                "GB" | "AU" | "NZ" | "IE" | "ZA" | "IN" | "SG" | "HK" => {
                    d.short = "{dd}/{mm}/{y}";
                    d.long = "{d} {M} {y}";
                    d.and = pattern("{0} and {1}", "{0}, {1}", "{0}, {1}", "{0} and {1}");
                    d.or = pattern("{0} or {1}", "{0}, {1}", "{0}, {1}", "{0} or {1}");
                }
                "CA" => {
                    d.short = "{y}-{mm}-{dd}";
                }
                _ => {}
            }
            if region == "IN" {
                d.indian = true;
            }
            d
        }
        "fr" => Data {
            decimal: ",",
            group: NNBSP,
            percent: "{n}\u{202f}%",
            short: "{dd}/{mm}/{y}",
            long: "{d} {M} {y}",
            months: &FR,
            and: pattern("{0} et {1}", "{0}, {1}", "{0}, {1}", "{0} et {1}"),
            or: pattern("{0} ou {1}", "{0}, {1}", "{0}, {1}", "{0} ou {1}"),
            ..BASE
        },
        "de" => Data {
            decimal: ",",
            group: ".",
            percent: "{n}\u{a0}%",
            short: "{d}.{m}.{y}",
            long: "{d}. {M} {y}",
            months: &DE,
            and: pattern("{0} und {1}", "{0}, {1}", "{0}, {1}", "{0} und {1}"),
            or: pattern("{0} oder {1}", "{0}, {1}", "{0}, {1}", "{0} oder {1}"),
            ..BASE
        },
        "es" => {
            let mut d = Data {
                decimal: ",",
                group: ".",
                min_group: 2,
                percent: "{n}\u{a0}%",
                short: "{d}/{m}/{y}",
                long: "{d} de {M} de {y}",
                months: &ES,
                and: pattern("{0} y {1}", "{0}, {1}", "{0}, {1}", "{0} y {1}"),
                or: pattern("{0} o {1}", "{0}, {1}", "{0}, {1}", "{0} o {1}"),
                ..BASE
            };
            // Spanish of the Americas counts as English does (and has the percent sign unspaced).
            if matches!(
                region,
                "MX" | "US" | "419" | "PR" | "GT" | "HN" | "NI" | "PA" | "SV" | "DO" | "PE"
            ) {
                d.decimal = ".";
                d.group = ",";
                d.min_group = 1;
                d.percent = "{n}%";
            }
            d
        }
        "it" => Data {
            decimal: ",",
            group: ".",
            min_group: 2,
            percent: "{n}%",
            short: "{d}/{m}/{y}",
            long: "{d} {M} {y}",
            months: &IT,
            and: pattern("{0} e {1}", "{0}, {1}", "{0}, {1}", "{0} e {1}"),
            or: pattern("{0} o {1}", "{0}, {1}", "{0}, {1}", "{0} o {1}"),
            ..BASE
        },
        "pt" => {
            let mut d = Data {
                decimal: ",",
                group: ".",
                percent: "{n}%",
                short: "{dd}/{mm}/{y}",
                long: "{d} de {M} de {y}",
                months: &PT,
                and: pattern("{0} e {1}", "{0}, {1}", "{0}, {1}", "{0} e {1}"),
                or: pattern("{0} ou {1}", "{0}, {1}", "{0}, {1}", "{0} ou {1}"),
                ..BASE
            };
            if region == "PT" {
                d.group = NBSP;
                d.min_group = 2;
            }
            d
        }
        "nl" => Data {
            decimal: ",",
            group: ".",
            percent: "{n}%",
            short: "{d}-{m}-{y}",
            long: "{d} {M} {y}",
            months: &NL,
            and: pattern("{0} en {1}", "{0}, {1}", "{0}, {1}", "{0} en {1}"),
            or: pattern("{0} of {1}", "{0}, {1}", "{0}, {1}", "{0} of {1}"),
            ..BASE
        },
        "ru" => Data {
            decimal: ",",
            group: NBSP,
            percent: "{n}\u{a0}%",
            short: "{dd}.{mm}.{y}",
            long: "{d} {M} {y} г.",
            months: &RU,
            and: pattern("{0} и {1}", "{0}, {1}", "{0}, {1}", "{0} и {1}"),
            or: pattern("{0} или {1}", "{0}, {1}", "{0}, {1}", "{0} или {1}"),
            ..BASE
        },
        "pl" => Data {
            decimal: ",",
            group: NBSP,
            min_group: 2,
            percent: "{n}%",
            short: "{d}.{mm}.{y}",
            long: "{d} {M} {y}",
            months: &PL,
            and: pattern("{0} i {1}", "{0}, {1}", "{0}, {1}", "{0} i {1}"),
            or: pattern("{0} lub {1}", "{0}, {1}", "{0}, {1}", "{0} lub {1}"),
            ..BASE
        },
        "tr" => Data {
            decimal: ",",
            group: ".",
            percent: "%{n}",
            short: "{dd}.{mm}.{y}",
            long: "{d} {M} {y}",
            months: &TR,
            and: pattern("{0} ve {1}", "{0}, {1}", "{0}, {1}", "{0} ve {1}"),
            or: pattern("{0} veya {1}", "{0}, {1}", "{0}, {1}", "{0} veya {1}"),
            ..BASE
        },
        "vi" => Data {
            decimal: ",",
            group: ".",
            percent: "{n}%",
            short: "{d}/{m}/{y}",
            long: "{d} tháng {m}, {y}",
            months: &NO_MONTHS,
            and: pattern("{0} và {1}", "{0}, {1}", "{0}, {1}", "{0} và {1}"),
            or: pattern("{0} hoặc {1}", "{0}, {1}", "{0}, {1}", "{0} hoặc {1}"),
            ..BASE
        },
        "ar" => Data {
            decimal: "\u{66b}",
            group: "\u{66c}",
            arabic_digits: !matches!(region, "AE" | "MA" | "DZ" | "TN" | "LY" | "EH"),
            percent: "{n}\u{66a}\u{61c}",
            short: "{d}/{m}/{y}",
            long: "{d} {M} {y}",
            months: &AR,
            and: pattern("{0} و{1}", "{0}، {1}", "{0}، {1}", "{0}، و{1}"),
            or: pattern("{0} أو {1}", "{0}، {1}", "{0}، {1}", "{0}، أو {1}"),
            ..BASE
        },
        "he" => Data {
            percent: "{n}%",
            short: "{d}.{m}.{y}",
            long: "{d} ב{M} {y}",
            months: &HE,
            and: pattern("{0} ו{1}", "{0}, {1}", "{0}, {1}", "{0} ו{1}"),
            or: pattern("{0} או {1}", "{0}, {1}", "{0}, {1}", "{0} או {1}"),
            ..BASE
        },
        "hi" => Data {
            indian: true,
            short: "{d}/{m}/{y}",
            long: "{d} {M} {y}",
            months: &HI,
            and: pattern("{0} और {1}", "{0}, {1}", "{0}, {1}", "{0}, और {1}"),
            or: pattern("{0} या {1}", "{0}, {1}", "{0}, {1}", "{0}, या {1}"),
            ..BASE
        },
        "id" => Data {
            decimal: ",",
            group: ".",
            percent: "{n}%",
            short: "{dd}/{mm}/{y}",
            long: "{d} {M} {y}",
            months: &ID,
            and: pattern("{0} dan {1}", "{0}, {1}", "{0}, {1}", "{0}, dan {1}"),
            or: pattern("{0} atau {1}", "{0}, {1}", "{0}, {1}", "{0}, atau {1}"),
            ..BASE
        },
        "sv" => Data {
            decimal: ",",
            group: NBSP,
            minus: "\u{2212}",
            percent: "{n}\u{a0}%",
            short: "{y}-{mm}-{dd}",
            long: "{d} {M} {y}",
            months: &SV,
            and: pattern("{0} och {1}", "{0}, {1}", "{0}, {1}", "{0} och {1}"),
            or: pattern("{0} eller {1}", "{0}, {1}", "{0}, {1}", "{0} eller {1}"),
            ..BASE
        },
        "th" => Data {
            short: "{d}/{m}/{y}",
            long: "{d} {M} {y}",
            months: &TH,
            year_offset: 543,
            and: pattern("{0}และ{1}", "{0} {1}", "{0} {1}", "{0} และ{1}"),
            or: pattern("{0}หรือ{1}", "{0} {1}", "{0} {1}", "{0} หรือ{1}"),
            ..BASE
        },
        "ja" => Data {
            short: "{y}/{m}/{d}",
            long: "{y}年{m}月{d}日",
            months: &NO_MONTHS,
            and: pattern("{0}、{1}", "{0}、{1}", "{0}、{1}", "{0}、{1}"),
            or: pattern("{0}または{1}", "{0}、{1}", "{0}、{1}", "{0}、または{1}"),
            ..BASE
        },
        "zh" => Data {
            short: "{y}/{m}/{d}",
            long: "{y}年{m}月{d}日",
            months: &NO_MONTHS,
            and: pattern("{0}和{1}", "{0}、{1}", "{0}、{1}", "{0}和{1}"),
            or: pattern("{0}或{1}", "{0}、{1}", "{0}、{1}", "{0}或{1}"),
            ..BASE
        },
        "ko" => Data {
            short: "{y}. {m}. {d}.",
            long: "{y}년 {m}월 {d}일",
            months: &NO_MONTHS,
            and: pattern("{0} 및 {1}", "{0}, {1}", "{0}, {1}", "{0} 및 {1}"),
            or: pattern("{0} 또는 {1}", "{0}, {1}", "{0}, {1}", "{0} 또는 {1}"),
            ..BASE
        },
        _ => return None,
    };
    // The regions that write what the rest of their language does not.
    match (tag.language.as_str(), region) {
        ("fr", "CA") => {
            d.group = NBSP;
            d.short = "{y}-{mm}-{dd}";
        }
        ("fr", "CH") | ("it", "CH") | ("de", "CH") => {
            d.group = "\u{2019}";
            d.decimal = if tag.language == "de" { "." } else { d.decimal };
            d.min_group = 1;
        }
        ("de", "AT") => d.group = NBSP,
        _ => {}
    }
    Some(d)
}
