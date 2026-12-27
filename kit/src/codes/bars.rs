//! The linear codes: what bars a value makes and what is printed with them.

use super::{CodeError, base36, ean, only};

/// Which linear code a value is written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BarcodeKind {
    /// Code 128, any ASCII, changing between its sets A, B and C by itself.
    #[default]
    Code128,
    /// GS1-128: application identifiers in parentheses before their values.
    Gs1128,
    /// Code 39: digits, capitals and `-. $/+%`.
    Code39,
    /// Code 93: the characters of Code 39, with two check characters.
    Code93,
    /// Codabar: digits and `-$:/.+`, between start and stop letters A to D.
    Codabar,
    /// EAN-13: twelve digits and their check digit.
    Ean13,
    /// EAN-8: seven digits and their check digit.
    Ean8,
    /// UPC-A: eleven digits and their check digit.
    UpcA,
    /// UPC-E: a UPC-A with its zeros left out, six digits.
    UpcE,
    /// Interleaved 2 of 5: an even number of digits.
    Itf,
    /// ITF-14: a trade item number of thirteen digits and a check digit, in a bearer frame.
    Itf14,
    /// MSI: digits, with a modulo 10 check digit added.
    Msi,
    /// Pharmacode: one number from 3 to 131070.
    Pharmacode,
}

impl BarcodeKind {
    /// Whether a 2 or 5 digit add-on may stand beside it.
    pub fn takes_addon(self) -> bool {
        matches!(
            self,
            BarcodeKind::Ean13 | BarcodeKind::UpcA | BarcodeKind::UpcE
        )
    }
}

/// One dark bar, in modules from the start of the symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    /// Where it starts.
    pub x: u32,
    /// How wide it is.
    pub width: u32,
    /// Whether it runs on down past the others, as a guard bar does.
    pub tall: bool,
}

/// A group of the characters printed with a linear code, centred over its span of modules. The
/// span may reach into the quiet zone (a negative start).
#[derive(Clone, Debug, PartialEq)]
pub struct BarText {
    /// The characters.
    pub text: String,
    /// Where the span starts, in modules from the start of the symbol.
    pub from: i32,
    /// Where it ends.
    pub to: i32,
    /// Printed over its bars rather than under them (an add-on's digits).
    pub above: bool,
}

/// The bars of a linear code.
#[derive(Clone, Debug, PartialEq)]
pub struct Bars {
    /// The kind they were made as.
    pub kind: BarcodeKind,
    /// Modules from the first bar to the end of the last.
    pub width: u32,
    /// The dark bars, in order.
    pub bars: Vec<Bar>,
    /// What is printed with them.
    pub texts: Vec<BarText>,
    /// Modules of quiet zone before and after.
    pub quiet: (u32, u32),
}

/// Bars being laid down module by module.
#[derive(Default)]
pub(crate) struct Line {
    pub(crate) bars: Vec<Bar>,
    pub(crate) at: u32,
}

impl Line {
    pub(crate) fn space(&mut self, width: u32) {
        self.at += width;
    }

    pub(crate) fn bar(&mut self, width: u32, tall: bool) {
        match self.bars.last_mut() {
            Some(b) if b.x + b.width == self.at && b.tall == tall => b.width += width,
            _ => self.bars.push(Bar {
                x: self.at,
                width,
                tall,
            }),
        }
        self.at += width;
    }

    /// Modules given as `0` and `1`.
    pub(crate) fn modules(&mut self, pattern: &str, tall: bool) {
        for m in pattern.bytes() {
            if m == b'1' {
                self.bar(1, tall);
            } else {
                self.space(1);
            }
        }
    }

    /// Widths of bars and spaces in turn, a bar first.
    fn widths(&mut self, widths: impl IntoIterator<Item = u32>) {
        for (i, w) in widths.into_iter().enumerate() {
            if i % 2 == 0 {
                self.bar(w, false);
            } else {
                self.space(w);
            }
        }
    }

    /// The symbol, with one line of text centred under it.
    fn finish(self, kind: BarcodeKind, text: &str, quiet: u32) -> Bars {
        Bars {
            kind,
            width: self.at,
            texts: vec![BarText {
                text: text.to_string(),
                from: 0,
                to: self.at as i32,
                above: false,
            }],
            bars: self.bars,
            quiet: (quiet, quiet),
        }
    }
}

/// The longest a value of a code of no fixed length may be.
const LONGEST: usize = 80;

/// The bars of `data` as a code of `kind`, with `addon` (2 or 5 digits) beside it where the
/// kind takes one. Fixed-length digit codes are given with or without their check digit.
pub fn barcode(data: &str, kind: BarcodeKind, addon: Option<&str>) -> Result<Bars, CodeError> {
    if data.is_empty() {
        return Err(CodeError::Length);
    }
    if data.len() > LONGEST * 2 {
        return Err(CodeError::TooLong);
    }
    if addon.is_some() && !kind.takes_addon() {
        return Err(CodeError::Length);
    }
    let bounded = || {
        if data.len() > LONGEST {
            Err(CodeError::TooLong)
        } else {
            Ok(())
        }
    };
    let mut bars = match kind {
        BarcodeKind::Code128 => bounded().and_then(|()| code128(data))?,
        BarcodeKind::Gs1128 => gs1_128(data)?,
        BarcodeKind::Code39 => bounded().and_then(|()| code39(data))?,
        BarcodeKind::Code93 => bounded().and_then(|()| code93(data))?,
        BarcodeKind::Codabar => bounded().and_then(|()| codabar(data))?,
        BarcodeKind::Ean13 => ean::ean13(data)?,
        BarcodeKind::Ean8 => ean::ean8(data)?,
        BarcodeKind::UpcA => ean::upc_a(data)?,
        BarcodeKind::UpcE => ean::upc_e(data)?,
        BarcodeKind::Itf => bounded().and_then(|()| itf(data, kind))?,
        BarcodeKind::Itf14 => itf14(data)?,
        BarcodeKind::Msi => bounded().and_then(|()| msi(data))?,
        BarcodeKind::Pharmacode => pharmacode(data)?,
    };
    if let Some(addon) = addon {
        ean::add_on(&mut bars, addon)?;
    }
    Ok(bars)
}

pub(crate) fn digits(data: &str) -> Result<Vec<u8>, CodeError> {
    only(data, |c| c.is_ascii_digit())?;
    Ok(data.bytes().map(|b| b - b'0').collect())
}

// ---------------------------------------------------------------------------------------------
// Code 128

/// The bar and space widths of the symbol characters 0 to 105, and the stop.
#[rustfmt::skip]
const CODE128: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213",
    "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132",
    "221231", "213212", "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211",
    "212123", "212321", "232121", "111323", "131123", "131321", "112313", "132113", "132311", "211313",
    "231113", "231311", "112133", "112331", "132131", "113123", "113321", "133121", "313121", "211331",
    "231131", "213113", "213311", "213131", "311123", "311321", "331121", "312113", "312311", "332111",
    "314111", "221411", "431111", "111224", "111422", "121124", "121421", "141122", "141221", "112214",
    "112412", "122114", "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111",
    "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
    "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311", "113141",
    "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
];

const SET_A: usize = 0;
const SET_B: usize = 1;
const SET_C: usize = 2;

/// A character of the value, or the function character that marks GS1 data.
#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Fnc1,
    Byte(u8),
}

/// The symbol values that write the units at the start of `rest` in `set`, and how many units
/// they take.
fn in_set(rest: &[Unit], set: usize) -> Option<(u8, usize)> {
    match (rest.first()?, set) {
        (Unit::Fnc1, _) => Some((102, 1)),
        (&Unit::Byte(b), SET_A) => match b {
            0..=31 => Some((b + 64, 1)),
            32..=95 => Some((b - 32, 1)),
            _ => None,
        },
        (&Unit::Byte(b), SET_B) => (32..=127).contains(&b).then(|| (b - 32, 1)),
        (&Unit::Byte(a), _) => match rest.get(1) {
            Some(&Unit::Byte(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                Some(((a - b'0') * 10 + (b - b'0'), 2))
            }
            _ => None,
        },
    }
}

/// The symbol values from the start character to the last of the data, the fewest there are.
fn code128_of(units: &[Unit]) -> Vec<u8> {
    const NONE: usize = usize::MAX / 2;
    // The code that changes to set A, B or C.
    const CHANGE: [u8; 3] = [101, 100, 99];
    #[derive(Clone, Copy)]
    enum Step {
        Stay,
        Change(usize),
        Shift,
    }
    let n = units.len();
    // cost[i][s]: values to write units[i..] when in set s.
    let mut cost = vec![[0usize; 3]; n + 3];
    let mut step = vec![[Step::Stay; 3]; n];
    for i in (0..n).rev() {
        let direct: [usize; 3] = std::array::from_fn(|s| {
            in_set(&units[i..], s).map_or(NONE, |(_, used)| 1 + cost[i + used][s])
        });
        for s in 0..3 {
            let mut best = (direct[s], Step::Stay);
            for (to, &d) in direct.iter().enumerate() {
                if to != s && d + 1 < best.0 {
                    best = (d + 1, Step::Change(to));
                }
            }
            // One character of the other of A and B.
            if s != SET_C && in_set(&units[i..], s ^ 1).is_some() && cost[i + 1][s] + 2 < best.0 {
                best = (cost[i + 1][s] + 2, Step::Shift);
            }
            cost[i][s] = best.0;
            step[i][s] = best.1;
        }
    }
    // Start in the set the first unit is cheapest in.
    let mut set = [SET_B, SET_C, SET_A]
        .into_iter()
        .filter(|&s| in_set(units, s).is_some())
        .min_by_key(|&s| in_set(units, s).map(|(_, used)| cost[used][s]))
        .unwrap_or(SET_B);
    let mut out = vec![[103, 104, 105][set]];
    let mut i = 0;
    while i < n {
        match step[i][set] {
            Step::Change(to) => {
                out.push(CHANGE[to]);
                set = to;
            }
            Step::Shift => {
                out.push(98);
                if let Some((v, _)) = in_set(&units[i..], set ^ 1) {
                    out.push(v);
                }
                i += 1;
                continue;
            }
            Step::Stay => {}
        }
        let Some((v, used)) = in_set(&units[i..], set) else {
            break;
        };
        out.push(v);
        i += used;
    }
    out
}

/// The check value that follows `values` (start character first).
fn check128(values: &[u8]) -> u8 {
    let sum: usize = values
        .iter()
        .enumerate()
        .map(|(i, &v)| i.max(1) * usize::from(v))
        .sum();
    (sum % 103) as u8
}

/// The symbol characters of a Code 128 of `data`: the start, the data, the check character and
/// the stop.
pub fn code128_values(data: &str) -> Result<Vec<u8>, CodeError> {
    only(data, |c| c.is_ascii())?;
    let units: Vec<Unit> = data.bytes().map(Unit::Byte).collect();
    Ok(sealed(&units))
}

fn sealed(units: &[Unit]) -> Vec<u8> {
    let mut values = code128_of(units);
    values.push(check128(&values));
    values.push(106);
    values
}

fn bars128(values: &[u8]) -> Line {
    let mut line = Line::default();
    for &v in values {
        line.widths(CODE128[usize::from(v)].bytes().map(|w| u32::from(w - b'0')));
    }
    line
}

/// `data` without the control characters, which have nothing to print.
fn printable(data: &str) -> String {
    data.chars().filter(|c| !c.is_control()).collect()
}

fn code128(data: &str) -> Result<Bars, CodeError> {
    let values = code128_values(data)?;
    Ok(bars128(&values).finish(BarcodeKind::Code128, &printable(data), 10))
}

/// Digits a value of this application identifier always has, for those of predefined length.
fn predefined(ai: &str) -> Option<usize> {
    match &ai[..2] {
        "00" => Some(18),
        "01" | "02" | "03" => Some(14),
        "04" => Some(16),
        "11" | "12" | "13" | "14" | "15" | "16" | "17" | "18" | "19" => Some(6),
        "20" => Some(2),
        "31" | "32" | "33" | "34" | "35" | "36" => Some(6),
        "41" => Some(13),
        _ => None,
    }
}

fn gs1_128(data: &str) -> Result<Bars, CodeError> {
    if data.len() > LONGEST {
        return Err(CodeError::TooLong);
    }
    only(data, |c| c.is_ascii_graphic() || c == ' ')?;
    let mut units = vec![Unit::Fnc1];
    let mut rest = data;
    let mut open_value = false;
    while !rest.is_empty() {
        // `(ai)value`, the value up to the next identifier.
        let (ai, after) = rest
            .strip_prefix('(')
            .and_then(|r| r.split_once(')'))
            .filter(|(ai, _)| (2..=4).contains(&ai.len()) && ai.bytes().all(|b| b.is_ascii_digit()))
            .ok_or(CodeError::Character {
                at: data.len() - rest.len(),
                ch: rest.chars().next().unwrap_or('('),
            })?;
        let end = after
            .match_indices('(')
            .find(|&(i, _)| {
                after[i + 1..].split_once(')').is_some_and(|(ai, _)| {
                    (2..=4).contains(&ai.len()) && ai.bytes().all(|b| b.is_ascii_digit())
                })
            })
            .map_or(after.len(), |(i, _)| i);
        let (value, next) = after.split_at(end);
        if value.is_empty() {
            return Err(CodeError::Length);
        }
        let fixed = predefined(ai);
        if let Some(len) = fixed {
            let d = digits(value)?;
            if d.len() != len {
                return Err(CodeError::Length);
            }
            if matches!(&ai[..2], "00" | "01" | "02" | "41")
                && ean::check_digit(&d[..len - 1]) != d[len - 1]
            {
                return Err(CodeError::CheckDigit);
            }
        }
        if open_value {
            units.push(Unit::Fnc1);
        }
        open_value = fixed.is_none();
        units.extend(ai.bytes().chain(value.bytes()).map(Unit::Byte));
        rest = next;
    }
    Ok(bars128(&sealed(&units)).finish(BarcodeKind::Gs1128, data, 10))
}

// ---------------------------------------------------------------------------------------------
// The codes of narrow and wide elements

/// The values of `-. $/+%` in Code 93 follow the digits and capitals.
const MARKS: &[u8] = b"-. $/+%";

/// The value of a character of Code 93, which Code 39 shares but for its `*` before `$`.
fn value39(c: char) -> Option<usize> {
    let b = u8::try_from(c).ok()?;
    base36(b)
        .map(usize::from)
        .or_else(|| MARKS.iter().position(|&m| m == b).map(|i| 36 + i))
}

/// The start and stop character of Code 39, `*`, and its place in the table.
const STOP39: usize = 39;

/// The wide ones of the nine elements (bar, space, …, bar) of each character: digits,
/// capitals, `-. `, the start and stop, `$/+%`.
#[rustfmt::skip]
const CODE39: [u16; 44] = [
    0x034, 0x121, 0x061, 0x160, 0x031, 0x130, 0x070, 0x025, 0x124, 0x064,
    0x109, 0x049, 0x148, 0x019, 0x118, 0x058, 0x00d, 0x10c, 0x04c, 0x01c,
    0x103, 0x043, 0x142, 0x013, 0x112, 0x052, 0x007, 0x106, 0x046, 0x016,
    0x181, 0x0c1, 0x1c0, 0x091, 0x190, 0x0d0, 0x085, 0x184, 0x0c4, 0x094,
    0x0a8, 0x0a2, 0x08a, 0x02a,
];

/// Elements of `count`, `wide` flagging the wide ones from the highest bit down.
fn elements(line: &mut Line, wide: u16, count: u32, narrow: u32, broad: u32) {
    line.widths(
        (0..count)
            .rev()
            .map(|i| if wide >> i & 1 != 0 { broad } else { narrow }),
    );
}

fn code39(data: &str) -> Result<Bars, CodeError> {
    only(data, |c| value39(c).is_some())?;
    // From `$` on the start and stop character stands between.
    let at = |c| value39(c).map(|v| if v >= STOP39 { v + 1 } else { v });
    let mut line = Line::default();
    elements(&mut line, CODE39[STOP39], 9, 1, 3);
    for v in data.chars().filter_map(at).chain(Some(STOP39)) {
        line.space(1);
        elements(&mut line, CODE39[v], 9, 1, 3);
    }
    Ok(line.finish(BarcodeKind::Code39, data, 10))
}

/// The nine modules of each value 0 to 46, then the start and stop character.
#[rustfmt::skip]
const CODE93: [u16; 48] = [
    0x114, 0x148, 0x144, 0x142, 0x128, 0x124, 0x122, 0x150, 0x112, 0x10a,
    0x1a8, 0x1a4, 0x1a2, 0x194, 0x192, 0x18a, 0x168, 0x164, 0x162, 0x134,
    0x11a, 0x158, 0x14c, 0x146, 0x12c, 0x116, 0x1b4, 0x1b2, 0x1ac, 0x1a6,
    0x196, 0x19a, 0x16c, 0x166, 0x136, 0x13a, 0x12e, 0x1d4, 0x1d2, 0x1ca,
    0x16e, 0x176, 0x1ae, 0x126, 0x1da, 0x1d6, 0x132, 0x15e,
];

fn code93(data: &str) -> Result<Bars, CodeError> {
    only(data, |c| value39(c).is_some())?;
    let mut values: Vec<usize> = data.chars().filter_map(value39).collect();
    // Two check characters, weighted from the right in runs of 20 and of 15.
    for cycle in [20, 15] {
        let sum: usize = values
            .iter()
            .rev()
            .enumerate()
            .map(|(i, &v)| (i % cycle + 1) * v)
            .sum();
        values.push(sum % 47);
    }
    let mut line = Line::default();
    for v in std::iter::once(47).chain(values).chain(Some(47)) {
        line.widths(runs(CODE93[v], 9));
    }
    line.bar(1, false);
    Ok(line.finish(BarcodeKind::Code93, data, 10))
}

/// The lengths of the runs of equal bits in the low `count` bits of `pattern`.
fn runs(pattern: u16, count: u32) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    let mut last = None;
    for i in (0..count).rev() {
        let bit = pattern >> i & 1;
        match out.last_mut() {
            Some(n) if last == Some(bit) => *n += 1,
            _ => out.push(1),
        }
        last = Some(bit);
    }
    out
}

const CODABAR_SET: &str = "0123456789-$:/.+ABCD";

/// The wide ones of the seven elements of each character of `CODABAR_SET`.
#[rustfmt::skip]
const CODABAR: [u16; 20] = [
    0x03, 0x06, 0x09, 0x60, 0x12, 0x42, 0x21, 0x24, 0x30, 0x48,
    0x0c, 0x18, 0x45, 0x51, 0x54, 0x15, 0x1a, 0x29, 0x0b, 0x0e,
];

fn codabar(data: &str) -> Result<Bars, CodeError> {
    only(data, |c| CODABAR_SET.contains(c))?;
    let guard = |c: char| matches!(c, 'A'..='D');
    let mut inner = data.chars();
    let (first, last) = (inner.next(), inner.next_back());
    // With both guards given they are kept; with neither, A and A.
    let (body, ends) = match (first, last) {
        (Some(a), Some(b)) if guard(a) && guard(b) => (inner.as_str(), (a, b)),
        _ => (data, ('A', 'A')),
    };
    if let Some(at) = body.find(guard) {
        return Err(CodeError::Character {
            at: at + data.find(body).unwrap_or(0),
            ch: body[at..].chars().next().unwrap_or('A'),
        });
    }
    if body.is_empty() {
        return Err(CodeError::Length);
    }
    let mut line = Line::default();
    for (i, c) in std::iter::once(ends.0)
        .chain(body.chars())
        .chain(Some(ends.1))
        .enumerate()
    {
        if i > 0 {
            line.space(1);
        }
        let at = CODABAR_SET.find(c).unwrap_or(0);
        elements(&mut line, CODABAR[at], 7, 1, 3);
    }
    Ok(line.finish(BarcodeKind::Codabar, body, 10))
}

/// Which two of the five elements of each digit are wide.
const TWO_OF_FIVE: [u16; 10] = [
    0b00110, 0b10001, 0b01001, 0b11000, 0b00101, 0b10100, 0b01100, 0b00011, 0b10010, 0b01010,
];

/// Interleaved 2 of 5: one digit in the bars, the next in the spaces between them. Narrow is
/// two modules and wide five, the ratio of 2.5 the standard asks of printed trade units.
fn itf(data: &str, kind: BarcodeKind) -> Result<Bars, CodeError> {
    let d = digits(data)?;
    if d.len() % 2 != 0 {
        return Err(CodeError::Length);
    }
    let mut line = Line::default();
    line.widths([2, 2, 2, 2]);
    for pair in d.chunks(2) {
        let (a, b) = (
            TWO_OF_FIVE[usize::from(pair[0])],
            TWO_OF_FIVE[usize::from(pair[1])],
        );
        line.widths((0..10).map(|i| {
            let of = if i % 2 == 0 { a } else { b };
            if of >> (4 - i / 2) & 1 != 0 { 5 } else { 2 }
        }));
    }
    line.widths([5, 2, 2]);
    Ok(line.finish(kind, data, 20))
}

fn itf14(data: &str) -> Result<Bars, CodeError> {
    let mut d = digits(data)?;
    ean::complete(&mut d, 14)?;
    let all: String = d.iter().map(|&v| char::from(b'0' + v)).collect();
    itf(&all, BarcodeKind::Itf14)
}

/// The modulo 10 check digit MSI adds to its digits.
pub fn msi_check(data: &str) -> Result<u8, CodeError> {
    let d = digits(data)?;
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &v)| {
            let v = u32::from(v) * if i % 2 == 0 { 2 } else { 1 };
            v / 10 + v % 10
        })
        .sum();
    Ok(((10 - sum % 10) % 10) as u8)
}

fn msi(data: &str) -> Result<Bars, CodeError> {
    let check = msi_check(data)?;
    let mut line = Line::default();
    line.modules("110", false);
    for v in digits(data)?.into_iter().chain(Some(check)) {
        for i in (0..4).rev() {
            line.modules(if v >> i & 1 != 0 { "110" } else { "100" }, false);
        }
    }
    line.modules("1001", false);
    Ok(line.finish(BarcodeKind::Msi, data, 12))
}

fn pharmacode(data: &str) -> Result<Bars, CodeError> {
    let d = digits(data)?;
    if d.len() > 6 {
        return Err(CodeError::TooLong);
    }
    let mut n = d.iter().fold(0u32, |n, &v| n * 10 + u32::from(v));
    if !(3..=131_070).contains(&n) {
        return Err(CodeError::Length);
    }
    // From the right: an even rest takes a wide bar, an odd one a narrow bar.
    let mut wide = Vec::new();
    while n > 0 {
        let even = n % 2 == 0;
        wide.push(even);
        n = (n - if even { 2 } else { 1 }) / 2;
    }
    let mut line = Line::default();
    for (i, w) in wide.into_iter().rev().enumerate() {
        if i > 0 {
            line.space(2);
        }
        line.bar(if w { 3 } else { 1 }, false);
    }
    Ok(line.finish(BarcodeKind::Pharmacode, data, 6))
}
