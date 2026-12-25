//! EAN and UPC (ISO/IEC 15420), their add-ons, and the numbers of books and serials.

use super::CodeError;
use super::bars::{BarText, BarcodeKind, Bars, Line, digits};

/// The left-hand odd parity (set A) of each digit; set C is its complement, set B is set C
/// read backwards.
const ODD: [&str; 10] = [
    "0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011",
    "0110111", "0001011",
];

#[derive(Clone, Copy)]
enum Set {
    A,
    B,
    C,
}

fn digit(line: &mut Line, d: u8, set: Set, tall: bool) {
    let mut m: Vec<u8> = ODD[usize::from(d)].bytes().collect();
    if !matches!(set, Set::A) {
        for b in &mut m {
            *b = if *b == b'0' { b'1' } else { b'0' };
        }
        if matches!(set, Set::B) {
            m.reverse();
        }
    }
    for b in m {
        if b == b'1' {
            line.bar(1, tall);
        } else {
            line.space(1);
        }
    }
}

/// The check digit of a trade item number: the digits weighted 3 and 1 from the right.
pub(crate) fn check_digit(digits: &[u8]) -> u8 {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| u32::from(d) * if i % 2 == 0 { 3 } else { 1 })
        .sum();
    ((10 - sum % 10) % 10) as u8
}

/// Brings a number of `len` digits, or one short of it, to its full length with its check
/// digit, or says that the one given is wrong.
pub(crate) fn complete(d: &mut Vec<u8>, len: usize) -> Result<(), CodeError> {
    if d.len() + 1 == len {
        d.push(check_digit(d));
    } else if d.len() != len {
        return Err(CodeError::Length);
    } else if check_digit(&d[..len - 1]) != d[len - 1] {
        return Err(CodeError::CheckDigit);
    }
    Ok(())
}

fn text_of(d: &[u8]) -> String {
    d.iter().map(|&v| char::from(b'0' + v)).collect()
}

fn text(d: &[u8], from: i32, to: i32) -> BarText {
    BarText {
        text: text_of(d),
        from,
        to,
        above: false,
    }
}

/// Which of sets A and B each of the six left digits takes, set B where a bit is set: the
/// leading digit of an EAN-13.
const LEADING: [u8; 10] = [
    0b000000, 0b001011, 0b001101, 0b001110, 0b010011, 0b011001, 0b011100, 0b010101, 0b010110,
    0b011010,
];

/// Guard, the left half, centre guard, the right half, guard. `outer_tall` says how many
/// digits at each end run as long as the guards (UPC-A's first and last).
fn halves(left: &[u8], sets: u8, right: &[u8], outer_tall: usize) -> Line {
    let mut line = Line::default();
    line.modules("101", true);
    for (i, &d) in left.iter().enumerate() {
        let set = if sets >> (left.len() - 1 - i) & 1 != 0 {
            Set::B
        } else {
            Set::A
        };
        digit(&mut line, d, set, i < outer_tall);
    }
    line.modules("01010", true);
    for (i, &d) in right.iter().enumerate() {
        digit(&mut line, d, Set::C, i + outer_tall >= right.len());
    }
    line.modules("101", true);
    line
}

fn symbol(line: Line, kind: BarcodeKind, texts: Vec<BarText>, quiet: (u32, u32)) -> Bars {
    Bars {
        kind,
        width: line.at,
        bars: line.bars,
        texts,
        quiet,
    }
}

pub(crate) fn ean13(data: &str) -> Result<Bars, CodeError> {
    let mut d = digits(data)?;
    complete(&mut d, 13)?;
    let line = halves(&d[1..7], LEADING[usize::from(d[0])], &d[7..], 0);
    // The leading digit stands in the quiet zone before the first guard.
    let texts = vec![
        text(&d[..1], -10, -2),
        text(&d[1..7], 3, 45),
        text(&d[7..], 50, 92),
    ];
    Ok(symbol(line, BarcodeKind::Ean13, texts, (11, 7)))
}

pub(crate) fn ean8(data: &str) -> Result<Bars, CodeError> {
    let mut d = digits(data)?;
    complete(&mut d, 8)?;
    let line = halves(&d[..4], 0, &d[4..], 0);
    let texts = vec![text(&d[..4], 3, 31), text(&d[4..], 36, 64)];
    Ok(symbol(line, BarcodeKind::Ean8, texts, (7, 7)))
}

pub(crate) fn upc_a(data: &str) -> Result<Bars, CodeError> {
    let mut d = digits(data)?;
    complete(&mut d, 12)?;
    let line = halves(&d[..6], 0, &d[6..], 1);
    let texts = vec![
        text(&d[..1], -9, -1),
        text(&d[1..6], 10, 45),
        text(&d[6..11], 50, 85),
        text(&d[11..], 96, 104),
    ];
    Ok(symbol(line, BarcodeKind::UpcA, texts, (9, 9)))
}

/// The UPC-A number (without its check digit) a UPC-E of number system `ns` and six digits
/// stands for.
fn expand(ns: u8, d: &[u8]) -> Vec<u8> {
    let mut out = vec![ns];
    match d[5] {
        0..=2 => out.extend([d[0], d[1], d[5], 0, 0, 0, 0, d[2], d[3], d[4]]),
        3 => out.extend([d[0], d[1], d[2], 0, 0, 0, 0, 0, d[3], d[4]]),
        4 => out.extend([d[0], d[1], d[2], d[3], 0, 0, 0, 0, 0, d[4]]),
        _ => out.extend([d[0], d[1], d[2], d[3], d[4], 0, 0, 0, 0, d[5]]),
    }
    out
}

/// The parity of the six digits of a UPC-E of number system 0, by check digit.
const UPC_E: [u8; 10] = [
    0b111000, 0b110100, 0b110010, 0b110001, 0b101100, 0b100110, 0b100011, 0b101010, 0b101001,
    0b100101,
];

/// Six digits, or seven with the number system (0 or 1) first, or eight with the check digit.
pub(crate) fn upc_e(data: &str) -> Result<Bars, CodeError> {
    let mut d = digits(data)?;
    if d.len() == 6 {
        d.insert(0, 0);
    }
    if !(7..=8).contains(&d.len()) {
        return Err(CodeError::Length);
    }
    if d[0] > 1 {
        return Err(CodeError::Character {
            at: 0,
            ch: char::from(b'0' + d[0]),
        });
    }
    let check = check_digit(&expand(d[0], &d[1..7]));
    match d.get(7) {
        None => d.push(check),
        Some(&given) if given != check => return Err(CodeError::CheckDigit),
        Some(_) => {}
    }
    let parity = UPC_E[usize::from(check)] ^ if d[0] == 1 { 0b111111 } else { 0 };
    let mut line = Line::default();
    line.modules("101", true);
    for (i, &v) in d[1..7].iter().enumerate() {
        let set = if parity >> (5 - i) & 1 != 0 {
            Set::B
        } else {
            Set::A
        };
        digit(&mut line, v, set, false);
    }
    line.modules("010101", true);
    let texts = vec![
        text(&d[..1], -9, -1),
        text(&d[1..7], 3, 45),
        text(&d[7..], 52, 60),
    ];
    // The check digit stands in the quiet zone after the last bar, as wide as the one before.
    Ok(symbol(line, BarcodeKind::UpcE, texts, (9, 9)))
}

/// Puts a 2 or 5 digit add-on after the symbol, its digits over it.
pub(crate) fn add_on(bars: &mut Bars, addon: &str) -> Result<(), CodeError> {
    let d = digits(addon)?;
    let sets = match d.len() {
        2 => (d[0] * 10 + d[1]) % 4,
        5 => {
            let sum: u32 = d
                .iter()
                .enumerate()
                .map(|(i, &v)| u32::from(v) * if i % 2 == 0 { 3 } else { 9 })
                .sum();
            [
                0b11000, 0b10100, 0b10010, 0b10001, 0b01100, 0b00110, 0b00011, 0b01010, 0b01001,
                0b00101,
            ][(sum % 10) as usize]
        }
        _ => return Err(CodeError::Length),
    };
    // The guard of an add-on stands at least seven modules after the symbol.
    let gap = 9;
    let start = bars.width + gap;
    let mut line = Line {
        bars: std::mem::take(&mut bars.bars),
        at: start,
    };
    line.modules("1011", false);
    for (i, &v) in d.iter().enumerate() {
        if i > 0 {
            line.modules("01", false);
        }
        let set = if sets >> (d.len() - 1 - i) & 1 != 0 {
            Set::B
        } else {
            Set::A
        };
        digit(&mut line, v, set, false);
    }
    bars.texts.push(BarText {
        text: text_of(&d),
        from: start as i32,
        to: line.at as i32,
        above: true,
    });
    bars.width = line.at;
    bars.bars = line.bars;
    bars.quiet.1 = 5;
    Ok(())
}

/// The thirteen digits of the EAN-13 of a book: of an ISBN of ten or thirteen characters,
/// hyphens and spaces allowed, its check character verified.
pub fn isbn13(isbn: &str) -> Result<String, CodeError> {
    let plain = plain(isbn)?;
    let mut d: Vec<u8> = match plain.len() {
        10 => {
            if mod11(&plain)? % 11 != 0 {
                return Err(CodeError::CheckDigit);
            }
            [9, 7, 8]
                .into_iter()
                .chain(plain[..9].iter().copied())
                .collect()
        }
        13 => {
            if plain.contains(&10) {
                return Err(CodeError::Character { at: 0, ch: 'X' });
            }
            if !(plain.starts_with(&[9, 7, 8]) || plain.starts_with(&[9, 7, 9])) {
                return Err(CodeError::Character {
                    at: 0,
                    ch: isbn.chars().next().unwrap_or(' '),
                });
            }
            plain
        }
        _ => return Err(CodeError::Length),
    };
    complete(&mut d, 13)?;
    Ok(text_of(&d))
}

/// The thirteen digits of the EAN-13 of a serial: of an ISSN of eight characters and the two
/// digits that say which issue or price it is (`00` when unused).
pub fn issn13(issn: &str, variant: &str) -> Result<String, CodeError> {
    let plain = plain(issn)?;
    let variant = digits(variant)?;
    if plain.len() != 8 || variant.len() != 2 {
        return Err(CodeError::Length);
    }
    if mod11(&plain)? % 11 != 0 {
        return Err(CodeError::CheckDigit);
    }
    let mut d: Vec<u8> = [9, 7, 7]
        .into_iter()
        .chain(plain[..7].iter().copied())
        .chain(variant)
        .collect();
    complete(&mut d, 13)?;
    Ok(text_of(&d))
}

/// The values of the digits and `X` (10) of a book or serial number.
fn plain(number: &str) -> Result<Vec<u8>, CodeError> {
    if number.len() > 32 {
        return Err(CodeError::TooLong);
    }
    number
        .char_indices()
        .filter(|&(_, c)| c != '-' && c != ' ')
        .map(|(at, ch)| match ch {
            '0'..='9' => Ok(ch as u8 - b'0'),
            'X' | 'x' => Ok(10),
            _ => Err(CodeError::Character { at, ch }),
        })
        .collect()
}

/// The sum weighted from the number of characters down to 1; `X` only stands last.
fn mod11(values: &[u8]) -> Result<u32, CodeError> {
    let last = values.len() - 1;
    if let Some(at) = values[..last].iter().position(|&v| v == 10) {
        return Err(CodeError::Character { at, ch: 'X' });
    }
    Ok(values
        .iter()
        .enumerate()
        .map(|(i, &v)| u32::from(v) * (values.len() - i) as u32)
        .sum())
}
