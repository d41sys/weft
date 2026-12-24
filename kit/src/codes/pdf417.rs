//! PDF417 (ISO/IEC 15438): rows of symbol characters, with error correction over GF(929).

use super::pdf417_table::PATTERNS;
use super::{Bits, CodeError, Matrix};

/// How a PDF417 symbol is laid out. Each part left `None` is chosen to suit the value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pdf417 {
    /// Data columns, 1 to 30.
    pub columns: Option<u8>,
    /// Rows, 3 to 90.
    pub rows: Option<u8>,
    /// Error correction level, 0 to 8: `2^(level + 1)` check codewords.
    pub level: Option<u8>,
}

/// Codewords a symbol holds at most.
const MOST: usize = 928;
/// The longest a value can be (all digits, level 0).
const LONGEST: usize = 2710;
const PAD: u16 = 900;

/// Values of the text compaction sub-modes: Alpha, Lower, Mixed and Punctuation.
fn text_value(mode: usize, b: u8) -> Option<u16> {
    let table: &[u8] = match mode {
        0 | 1 => {
            let first = if mode == 0 { b'A' } else { b'a' };
            return match b {
                b' ' => Some(26),
                _ => (b.wrapping_sub(first) < 26).then(|| u16::from(b - first)),
            };
        }
        // The byte 0 holds the places of the latches.
        2 => b"0123456789&\r\t,:#-.$/+%*=^\0 ",
        _ => b";<>@[\\]_`~!\r\t,:\n-.$/\"|*()?{}'",
    };
    table
        .iter()
        .position(|&c| c == b && c != 0)
        .map(|i| i as u16)
}

/// Text compaction: the sub-mode values, two to a codeword.
fn text(data: &[u8]) -> Vec<u16> {
    let mut v: Vec<u16> = Vec::new();
    let mut mode = 0;
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if let Some(x) = text_value(mode, b) {
            v.push(x);
            i += 1;
            continue;
        }
        let next = data.get(i + 1).copied();
        match mode {
            0 | 1 => {
                if mode == 0 && text_value(1, b).is_some() {
                    v.push(27);
                    mode = 1;
                } else if mode == 1
                    && text_value(0, b).is_some()
                    && next.is_none_or(|n| text_value(1, n).is_some())
                {
                    // One capital: shift.
                    v.extend([27, text_value(0, b).unwrap_or(0)]);
                    i += 1;
                } else if text_value(2, b).is_some() || text_value(0, b).is_some() {
                    // A run of capitals is latched to through Mixed.
                    v.push(28);
                    mode = 2;
                } else {
                    v.extend([29, text_value(3, b).unwrap_or(0)]);
                    i += 1;
                }
            }
            2 => {
                if text_value(0, b).is_some() {
                    v.push(28);
                    mode = 0;
                } else if text_value(1, b).is_some() {
                    v.push(27);
                    mode = 1;
                } else {
                    v.extend([29, text_value(3, b).unwrap_or(0)]);
                    i += 1;
                }
            }
            // Only Alpha can be latched to from Punctuation.
            _ => {
                v.push(29);
                mode = 0;
            }
        }
    }
    v.chunks(2)
        .map(|c| c[0] * 30 + c.get(1).copied().unwrap_or(29))
        .collect()
}

/// Numeric compaction: groups of up to 44 digits, each with a 1 before it, in base 900.
fn numeric(data: &[u8]) -> Vec<u16> {
    let mut out = vec![902];
    for group in data.chunks(44) {
        let mut digits: Vec<u32> = std::iter::once(1)
            .chain(group.iter().map(|&d| u32::from(d - b'0')))
            .collect();
        let mut words = Vec::new();
        while !digits.is_empty() {
            let mut rest = 0;
            for d in &mut digits {
                let v = rest * 10 + *d;
                *d = v / 900;
                rest = v % 900;
            }
            words.push(rest as u16);
            let zeros = digits.iter().take_while(|&&d| d == 0).count();
            digits.drain(..zeros);
        }
        out.extend(words.into_iter().rev());
    }
    out
}

/// Byte compaction: six bytes to five codewords, what is left one to one.
fn bytes(data: &[u8]) -> Vec<u16> {
    let mut out = Vec::new();
    // Extended channel 26, which says the bytes are UTF-8.
    if !data.is_ascii() {
        out.extend([927, 26]);
    }
    out.push(if data.len().is_multiple_of(6) {
        924
    } else {
        901
    });
    let mut six = data.chunks_exact(6);
    for c in &mut six {
        let mut v = c.iter().fold(0u64, |v, &b| (v << 8) | u64::from(b));
        let mut words = [0; 5];
        for w in words.iter_mut().rev() {
            *w = (v % 900) as u16;
            v /= 900;
        }
        out.extend(words);
    }
    out.extend(six.remainder().iter().map(|&b| u16::from(b)));
    out
}

fn compact(data: &[u8]) -> Vec<u16> {
    if data.len() >= 13 && data.iter().all(u8::is_ascii_digit) {
        numeric(data)
    } else if data
        .iter()
        .all(|&b| (0..4).any(|m| text_value(m, b).is_some()))
    {
        text(data)
    } else {
        bytes(data)
    }
}

/// The check codewords of `data`: the negated remainder by the polynomial whose roots are
/// `3^1 ..= 3^count`.
fn check_words(data: &[u16], count: usize) -> Vec<u16> {
    const P: u32 = 929;
    // The generator, highest power first.
    let mut generator = vec![1u32];
    let mut root = 1;
    for _ in 0..count {
        root = root * 3 % P;
        // Multiply by (x - root).
        generator.resize(generator.len() + 1, 0);
        for j in (1..generator.len()).rev() {
            generator[j] = (generator[j] + P - generator[j - 1] * root % P) % P;
        }
    }
    let mut rem = vec![0u32; count];
    for &d in data {
        let factor = (u32::from(d) + rem[0]) % P;
        rem.rotate_left(1);
        rem[count - 1] = 0;
        for (r, &g) in rem.iter_mut().zip(&generator[1..]) {
            *r = (*r + P - factor * g % P) % P;
        }
    }
    rem.into_iter().map(|r| ((P - r) % P) as u16).collect()
}

struct Layout {
    /// The data codewords, the length descriptor first and the pads last.
    words: Vec<u16>,
    columns: usize,
    rows: usize,
    level: usize,
}

fn layout(data: &str, how: Pdf417) -> Result<Layout, CodeError> {
    if data.is_empty() {
        return Err(CodeError::Length);
    }
    if data.len() > LONGEST {
        return Err(CodeError::TooLong);
    }
    let body = compact(data.as_bytes());
    let length = body.len() + 1;
    // The level the standard recommends for the amount of data.
    let level = match how.level {
        Some(l) => usize::from(l.min(8)),
        None => match length {
            0..=40 => 2,
            41..=160 => 3,
            161..=320 => 4,
            _ => 5,
        },
    };
    let check = 2 << level;
    let needed = length + check;
    if needed > MOST {
        return Err(CodeError::TooLong);
    }
    let fits = |columns: usize, rows: usize| {
        (3..=90).contains(&rows) && columns * rows >= needed && columns * rows <= MOST
    };
    let rows_for = |columns: usize| match how.rows {
        Some(r) => usize::from(r),
        None => needed.div_ceil(columns).max(3),
    };
    let columns = match how.columns {
        Some(c) => Some(usize::from(c.clamp(1, 30))),
        // The shape nearest three times as wide as high, rows three modules tall.
        None => (1..=30)
            .filter(|&c| fits(c, rows_for(c)))
            .min_by_key(|&c| (17 * c + 69).abs_diff(9 * rows_for(c))),
    };
    let columns = columns.ok_or(CodeError::TooLong)?;
    let rows = rows_for(columns);
    if !fits(columns, rows) {
        return Err(CodeError::TooLong);
    }
    let count = columns * rows - check;
    let mut words = Vec::with_capacity(count);
    words.push(count as u16);
    words.extend(body);
    words.resize(count, PAD);
    Ok(Layout {
        words,
        columns,
        rows,
        level,
    })
}

/// The data codewords (length and padding included) and the check codewords of `data`.
pub fn pdf417_codewords(data: &str, how: Pdf417) -> Result<(Vec<u16>, Vec<u16>), CodeError> {
    let l = layout(data, how)?;
    let check = check_words(&l.words, 2 << l.level);
    Ok((l.words, check))
}

/// `data` as a PDF417 symbol. The matrix is one module high for each row of the symbol; it is
/// drawn with each row three modules tall.
pub fn pdf417(data: &str, how: Pdf417) -> Result<Matrix, CodeError> {
    let Layout {
        mut words,
        columns,
        rows,
        level,
    } = layout(data, how)?;
    words.extend(check_words(&words, 2 << level));
    let wide = 17 * columns + 69;
    let mut m = Matrix::new(wide, rows);
    let counts = [(rows - 1) / 3, level * 3 + (rows - 1) % 3, columns - 1];
    for (y, row) in words.chunks(columns).enumerate() {
        let cluster = y % 3;
        let indicator = |k: usize| (30 * (y / 3) + counts[k]) as u16;
        let mut bits = Bits::default();
        bits.push(0b1_1111_1110_1010_1000, 17);
        let left = indicator(cluster);
        let right = indicator((cluster + 2) % 3);
        for &w in std::iter::once(&left)
            .chain(row)
            .chain(std::iter::once(&right))
        {
            bits.push(0x1_0000 | u32::from(PATTERNS[cluster][usize::from(w)]), 17);
        }
        bits.push(0b11_1111_1010_0010_1001, 18);
        for (x, &dark) in bits.0.iter().enumerate() {
            m.set(x, y, dark);
        }
    }
    Ok(m)
}
