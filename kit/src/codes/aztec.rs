//! Aztec Code (ISO/IEC 24778), compact and full range.

use super::gf::Field;
use super::{Bits, CodeError, Matrix};

/// The longest a value can be in the largest symbol (all digits).
const LONGEST: usize = 3832;

// The five character sets, in the order of their tables.
const UPPER: usize = 0;
const LOWER: usize = 1;
const MIXED: usize = 2;
const PUNCT: usize = 3;
const DIGIT: usize = 4;

fn width(mode: usize) -> usize {
    if mode == DIGIT { 4 } else { 5 }
}

/// The code of `b` in the set `mode`.
fn code(mode: usize, b: u8) -> Option<u32> {
    let v = match mode {
        UPPER => match b {
            b' ' => 1,
            b'A'..=b'Z' => b - b'A' + 2,
            _ => return None,
        },
        LOWER => match b {
            b' ' => 1,
            b'a'..=b'z' => b - b'a' + 2,
            _ => return None,
        },
        MIXED => match b {
            b' ' => 1,
            1..=13 => b + 1,
            27..=31 => b - 12,
            b'@' => 20,
            b'\\' => 21,
            b'^' => 22,
            b'_' => 23,
            b'`' => 24,
            b'|' => 25,
            b'~' => 26,
            127 => 27,
            _ => return None,
        },
        PUNCT => match b {
            b'\r' => 1,
            b'!'..=b'/' => b - b'!' + 6,
            b':'..=b'?' => b - b':' + 21,
            b'[' => 27,
            b']' => 28,
            b'{' => 29,
            b'}' => 30,
            _ => return None,
        },
        _ => match b {
            b' ' => 1,
            b'0'..=b'9' => b - b'0' + 2,
            b',' => 12,
            b'.' => 13,
            _ => return None,
        },
    };
    Some(u32::from(v))
}

/// The codes that latch from one set to another, each with its width. Punctuation is only ever
/// shifted to.
fn latch(from: usize, to: usize) -> &'static [(u32, usize)] {
    match (from, to) {
        (UPPER | MIXED, LOWER) => &[(28, 5)],
        (UPPER | LOWER, MIXED) => &[(29, 5)],
        (UPPER | LOWER, DIGIT) => &[(30, 5)],
        (LOWER, UPPER) => &[(30, 5), (14, 4)],
        (MIXED, UPPER) => &[(29, 5)],
        (MIXED, DIGIT) => &[(29, 5), (30, 5)],
        (DIGIT, UPPER) => &[(14, 4)],
        (DIGIT, LOWER) => &[(14, 4), (28, 5)],
        (DIGIT, MIXED) => &[(14, 4), (29, 5)],
        _ => &[],
    }
}

fn go(bits: &mut Bits, mode: &mut usize, to: usize) {
    for &(v, n) in latch(*mode, to) {
        bits.push(v, n);
    }
    *mode = to;
}

/// The high-level encoding of `data`.
fn encode(data: &[u8]) -> Bits {
    let mut bits = Bits::default();
    let mut mode = UPPER;
    if !data.is_ascii() {
        // FLG(2): extended channel 26, which says the bytes are UTF-8.
        bits.push(0, 5);
        bits.push(0, 5);
        bits.push(2, 3);
        bits.push(4, 4);
        bits.push(8, 4);
    }
    let in_any = |b: u8| (0..5).any(|m| code(m, b).is_some());
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if !in_any(b) {
            // A run of bytes, which only Upper, Lower and Mixed can open.
            if mode == DIGIT {
                go(&mut bits, &mut mode, UPPER);
            }
            let len = data[i..]
                .iter()
                .take_while(|&&b| !in_any(b))
                .count()
                .min(2078);
            bits.push(31, 5);
            if len < 32 {
                bits.push(len as u32, 5);
            } else {
                bits.push(0, 5);
                bits.push(len as u32 - 31, 11);
            }
            for &b in &data[i..i + len] {
                bits.push(u32::from(b), 8);
            }
            i += len;
            continue;
        }
        if let Some(v) = code(mode, b) {
            bits.push(v, width(mode));
        } else if let Some(v) = code(PUNCT, b) {
            // One mark: shift rather than latch.
            bits.push(0, width(mode));
            bits.push(v, 5);
        } else if let Some(v) = code(UPPER, b).filter(|_| {
            (mode == LOWER || mode == DIGIT)
                && data
                    .get(i + 1)
                    .is_none_or(|&n| code(UPPER, n).is_none() || code(mode, n).is_some())
        }) {
            // One capital: shift.
            bits.push(if mode == LOWER { 28 } else { 15 }, width(mode));
            bits.push(v, 5);
        } else {
            let next = [mode, UPPER, LOWER, DIGIT, MIXED]
                .into_iter()
                .find(|&m| code(m, b).is_some())
                .unwrap_or(UPPER);
            go(&mut bits, &mut mode, next);
            continue;
        }
        i += 1;
    }
    bits
}

/// Bits of one codeword in a symbol of `layers`.
fn word_bits(layers: usize) -> usize {
    match layers {
        1..=2 => 6,
        3..=8 => 8,
        9..=22 => 10,
        _ => 12,
    }
}

fn field(bits: usize) -> Field {
    Field::new(
        1 << bits,
        match bits {
            4 => 0x13,
            6 => 0x43,
            8 => 0x12d,
            10 => 0x409,
            _ => 0x1069,
        },
    )
}

/// Cuts the bits into codewords, none all zeros or all ones: where all but the last bit of one
/// are the same, the last is their opposite and that bit moves to the next word.
fn stuff(bits: &[bool], size: usize) -> Vec<u16> {
    let mask = (1u16 << size) - 2;
    let mut out = Vec::new();
    let mut i = 0;
    while i < bits.len() {
        let mut word = 0u16;
        for j in 0..size {
            if bits.get(i + j).copied().unwrap_or(true) {
                word |= 1 << (size - 1 - j);
            }
        }
        if word & mask == mask {
            out.push(word & mask);
            i += size - 1;
        } else if word & mask == 0 {
            out.push(word | 1);
            i += size - 1;
        } else {
            out.push(word);
            i += size;
        }
    }
    out
}

/// The data words followed by the check words that fill `total` words.
fn with_check(mut words: Vec<u16>, total: usize, bits: usize) -> Vec<u16> {
    let check = field(bits).check(&words, total - words.len(), 1);
    words.extend(check);
    words
}

/// `data` as an Aztec symbol: the smallest, compact or full, that holds it with at least 23 %
/// of its words for error correction.
pub fn aztec(data: &str) -> Result<Matrix, CodeError> {
    if data.is_empty() {
        return Err(CodeError::Length);
    }
    if data.len() > LONGEST {
        return Err(CodeError::TooLong);
    }
    let bits = encode(data.as_bytes());
    let check_bits = bits.0.len() * 23 / 100 + 11;
    let needed = bits.0.len() + check_bits;
    let mut stuffed = (0, Vec::new());
    let mut chosen = None;
    // Compact symbols of 1 to 4 layers, then full ones of 4 to 32.
    for i in 0..=32usize {
        let compact = i <= 3;
        let layers = if compact { i + 1 } else { i };
        let total = (if compact { 88 } else { 112 } + 16 * layers) * layers;
        if needed > total {
            continue;
        }
        let size = word_bits(layers);
        if stuffed.0 != size {
            stuffed = (size, stuff(&bits.0, size));
        }
        let used = stuffed.1.len() * size;
        if compact && used > size * 64 {
            continue;
        }
        if used + check_bits <= total - total % size {
            chosen = Some((compact, layers, total));
            break;
        }
    }
    let Some((compact, layers, total)) = chosen else {
        return Err(CodeError::TooLong);
    };
    let (size, words) = stuffed;
    let count = words.len();
    let mut message = Bits::default();
    message.push(0, total % size);
    for w in with_check(words, total / size, size) {
        message.push(u32::from(w), size);
    }

    let mode_words = if compact {
        let head = ((layers as u16 - 1) << 6) | (count as u16 - 1);
        with_check(vec![head >> 4, head & 15], 7, 4)
    } else {
        let head = ((layers as u32 - 1) << 11) | (count as u32 - 1);
        let split = (0..4).rev().map(|i| ((head >> (i * 4)) & 15) as u16);
        with_check(split.collect(), 10, 4)
    };
    let mut mode = Bits::default();
    for w in mode_words {
        mode.push(u32::from(w), 4);
    }
    Ok(draw(compact, layers, &message.0, &mode.0))
}

fn draw(compact: bool, layers: usize, message: &[bool], mode: &[bool]) -> Matrix {
    // The size without the reference grid, and where each of its columns lands with it.
    let base = if compact { 11 } else { 14 } + layers * 4;
    let size = if compact {
        base
    } else {
        base + 1 + 2 * ((base / 2 - 1) / 15)
    };
    let center = size / 2;
    let mut at = vec![0; base];
    if compact {
        for (i, a) in at.iter_mut().enumerate() {
            *a = i;
        }
    } else {
        for i in 0..base / 2 {
            let off = i + i / 15;
            at[base / 2 - i - 1] = center - off - 1;
            at[base / 2 + i] = center + off + 1;
        }
    }
    let mut m = Matrix::new(size, size);
    let mut on = |x: usize, y: usize| m.set(x, y, true);
    // The data spirals inward, each layer two modules thick.
    let mut start = 0;
    for i in 0..layers {
        let row = (layers - i) * 4 + if compact { 9 } else { 12 };
        let (near, far) = (i * 2, base - 1 - i * 2);
        for j in 0..row {
            for k in 0..2 {
                let bit = |side: usize| message[start + row * 2 * side + j * 2 + k];
                if bit(0) {
                    on(at[near + k], at[near + j]);
                }
                if bit(1) {
                    on(at[near + j], at[far - k]);
                }
                if bit(2) {
                    on(at[far - k], at[far - j]);
                }
                if bit(3) {
                    on(at[far - j], at[near + k]);
                }
            }
        }
        start += row * 8;
    }
    // The mode message, around the bull's eye.
    let (side, out) = if compact { (7, 5) } else { (10, 7) };
    for i in 0..side {
        let p = center - out + 2 + i + if compact { 0 } else { i / 5 };
        if mode[i] {
            on(p, center - out);
        }
        if mode[i + side] {
            on(center + out, p);
        }
        if mode[side * 3 - 1 - i] {
            on(p, center + out);
        }
        if mode[side * 4 - 1 - i] {
            on(center - out, p);
        }
    }
    // The bull's eye and the marks that say which way up it is.
    let ring = if compact { 5 } else { 7 };
    for i in (0..ring).step_by(2) {
        for j in center - i..=center + i {
            on(j, center - i);
            on(j, center + i);
            on(center - i, j);
            on(center + i, j);
        }
    }
    let (lo, hi) = (center - ring, center + ring);
    for (x, y) in [
        (lo, lo),
        (lo + 1, lo),
        (lo, lo + 1),
        (hi, lo),
        (hi, lo + 1),
        (hi, hi - 1),
    ] {
        on(x, y);
    }
    if !compact {
        for off in (0..base / 2 - 1).step_by(15).map(|i| i + i / 15) {
            for k in ((center & 1)..size).step_by(2) {
                on(center - off, k);
                on(center + off, k);
                on(k, center - off);
                on(k, center + off);
            }
        }
    }
    m
}
