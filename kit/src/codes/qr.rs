//! QR Code (ISO/IEC 18004), versions 1 to 40, and Micro QR, M1 to M4.

use super::gf::Field;
use super::{Bits, CodeError, Matrix, base36};

/// How much of a symbol can be lost and still read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ecc {
    /// About 7 %.
    L,
    /// About 15 %.
    #[default]
    M,
    /// About 25 %.
    Q,
    /// About 30 %.
    H,
}

impl Ecc {
    fn row(self) -> usize {
        self as usize
    }

    /// The two bits of the format information.
    fn format(self) -> u32 {
        [1, 0, 3, 2][self.row()]
    }
}

/// Check words in each block, by level and version.
#[rustfmt::skip]
const CHECK_PER_BLOCK: [[u8; 40]; 4] = [
    [7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28,
     28, 28, 30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
    [10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26,
     26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28],
    [13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30,
     28, 30, 30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
    [17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28,
     30, 24, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
];

/// Blocks the codewords are split into, by level and version.
#[rustfmt::skip]
const BLOCKS: [[u8; 40]; 4] = [
    [1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8,
     8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25],
    [1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16,
     17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49],
    [1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20,
     23, 23, 25, 27, 29, 34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68],
    [1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25,
     25, 34, 30, 32, 35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81],
];

/// The value of `b` in the alphanumeric set.
fn alnum(b: u8) -> Option<u32> {
    let marks = b" $%*+-./:";
    base36(b)
        .or_else(|| marks.iter().position(|&m| m == b).map(|i| 36 + i as u8))
        .map(u32::from)
}

/// The longest a value can be in any QR symbol (all digits, version 40, level L).
const LONGEST: usize = 7089;

/// Modules left for codewords once the patterns a symbol always has are taken out.
fn raw_modules(version: usize) -> usize {
    let mut n = (16 * version + 128) * version + 64;
    if version >= 2 {
        let align = version / 7 + 2;
        n -= (25 * align - 10) * align - 55;
        if version >= 7 {
            n -= 36;
        }
    }
    n
}

fn data_capacity(version: usize, level: Ecc) -> usize {
    raw_modules(version) / 8
        - usize::from(CHECK_PER_BLOCK[level.row()][version - 1])
            * usize::from(BLOCKS[level.row()][version - 1])
}

// ---------------------------------------------------------------------------------------------
// Segments

const NUMERIC: usize = 0;
const ALPHA: usize = 1;

fn fits(mode: usize, b: u8) -> bool {
    match mode {
        NUMERIC => b.is_ascii_digit(),
        ALPHA => alnum(b).is_some(),
        _ => true,
    }
}

/// The mode of each byte that makes the fewest bits, counting a header of `head[mode]` bits for
/// each run. Costs are in sixths of a bit, the unit in which a digit (10/3) and an alphanumeric
/// (11/2) are whole.
fn modes(data: &[u8], head: [Option<usize>; 3]) -> Option<Vec<u8>> {
    const CHAR: [usize; 3] = [20, 33, 48];
    const NONE: usize = usize::MAX / 2;
    let mut cost = [NONE; 3];
    let mut from = vec![[0u8; 3]; data.len()];
    for (i, &b) in data.iter().enumerate() {
        let mut next = [NONE; 3];
        for m in 0..3 {
            let Some(h) = head[m] else { continue };
            if !fits(m, b) {
                continue;
            }
            if i == 0 {
                next[m] = h * 6 + CHAR[m];
                from[i][m] = m as u8;
                continue;
            }
            for (p, &before) in cost.iter().enumerate() {
                // A run that ends is rounded up to whole bits.
                let c = if p == m {
                    before
                } else {
                    before.div_ceil(6) * 6 + h * 6
                } + CHAR[m];
                if c < next[m] {
                    next[m] = c;
                    from[i][m] = p as u8;
                }
            }
        }
        cost = next;
    }
    let mut mode = (0..3).min_by_key(|&m| cost[m])?;
    if cost[mode] >= NONE {
        return None;
    }
    let mut out = vec![0u8; data.len()];
    for i in (0..data.len()).rev() {
        out[i] = mode as u8;
        mode = usize::from(from[i][mode]);
    }
    Some(out)
}

/// The segments of `data` in `modes` as bits: `indicator` writes a mode, `count_bits` says how
/// wide its character count is.
fn segments(
    data: &[u8],
    modes: &[u8],
    indicator: impl Fn(&mut Bits, usize),
    count_bits: [usize; 3],
) -> Option<Bits> {
    let mut bits = Bits::default();
    let mut i = 0;
    while i < data.len() {
        let mode = usize::from(modes[i]);
        let len = modes[i..]
            .iter()
            .take_while(|&&m| usize::from(m) == mode)
            .count();
        if len >= 1 << count_bits[mode] {
            return None;
        }
        let run = &data[i..i + len];
        indicator(&mut bits, mode);
        bits.push(len as u32, count_bits[mode]);
        match mode {
            NUMERIC => {
                for c in run.chunks(3) {
                    let v = c.iter().fold(0, |v, &d| v * 10 + u32::from(d - b'0'));
                    bits.push(v, c.len() * 3 + 1);
                }
            }
            ALPHA => {
                for c in run.chunks(2) {
                    let v = c.iter().fold(0, |v, &b| v * 45 + alnum(b).unwrap_or(0));
                    bits.push(v, if c.len() == 2 { 11 } else { 6 });
                }
            }
            _ => {
                for &b in run {
                    bits.push(u32::from(b), 8);
                }
            }
        }
        i += len;
    }
    Some(bits)
}

/// The data codewords of `data` in the smallest version from `min_version` that holds them at
/// `level`, padded, and that version.
pub(crate) fn data_codewords(
    data: &[u8],
    level: Ecc,
    min_version: usize,
) -> Result<(Vec<u8>, usize), CodeError> {
    if data.len() > LONGEST {
        return Err(CodeError::TooLong);
    }
    let mut group = None;
    for version in min_version.clamp(1, 40)..=40 {
        let (g, counts) = match version {
            1..=9 => (0, [10, 9, 8]),
            10..=26 => (1, [12, 11, 16]),
            _ => (2, [14, 13, 16]),
        };
        if group.as_ref().is_none_or(|(h, _)| *h != g) {
            let head = counts.map(|c| Some(c + 4));
            let bits = modes(data, head)
                .and_then(|m| segments(data, &m, |b, mode| b.push(1 << mode, 4), counts));
            group = Some((g, bits));
        }
        let Some((_, Some(bits))) = &group else {
            continue;
        };
        let capacity = data_capacity(version, level);
        if bits.0.len() > capacity * 8 {
            continue;
        }
        let mut bits = Bits(bits.0.clone());
        bits.push(0, 4.min(capacity * 8 - bits.0.len()));
        let mut words = bits.bytes();
        for pad in [0xec, 0x11].iter().cycle() {
            if words.len() >= capacity {
                break;
            }
            words.push(*pad);
        }
        return Ok((words, version));
    }
    Err(CodeError::TooLong)
}

/// The data codewords split into blocks, each with its check words, and interleaved.
pub(crate) fn interleave(data: &[u8], version: usize, level: Ecc) -> Vec<u8> {
    let blocks = usize::from(BLOCKS[level.row()][version - 1]);
    let check = usize::from(CHECK_PER_BLOCK[level.row()][version - 1]);
    let field = Field::new(256, 0x11d);
    let total = raw_modules(version) / 8;
    let short = data.len() / blocks;
    let shorts = blocks - data.len() % blocks;
    let mut parts = Vec::with_capacity(blocks);
    let mut at = 0;
    for i in 0..blocks {
        let len = short + usize::from(i >= shorts);
        let block = &data[at..at + len];
        at += len;
        let wide: Vec<u16> = block.iter().map(|&b| u16::from(b)).collect();
        parts.push((block, field.check(&wide, check, 0)));
    }
    let mut out = Vec::with_capacity(total);
    for i in 0..=short {
        out.extend(parts.iter().filter_map(|(d, _)| d.get(i)));
    }
    for i in 0..check {
        out.extend(parts.iter().map(|(_, c)| c[i] as u8));
    }
    out
}

/// The data codewords (padding included) and the check codewords of `data` in the smallest
/// version that holds it at `level`: what the standard's worked examples list.
pub fn qr_codewords(data: &str, level: Ecc) -> Result<(Vec<u8>, Vec<u8>), CodeError> {
    let (words, version) = data_codewords(data.as_bytes(), level, 1)?;
    let all = interleave(&words, version, level);
    let check = all[words.len()..].to_vec();
    Ok((words, check))
}

// ---------------------------------------------------------------------------------------------
// The symbol

/// `value` followed by the remainder of its division by `poly` (a BCH code of `check` bits).
fn bch(value: u32, poly: u32, check: u32) -> u32 {
    let mut rem = value;
    for _ in 0..check {
        rem = (rem << 1) ^ ((rem >> (check - 1)) * poly);
    }
    (value << check) | (rem & ((1 << check) - 1))
}

/// The fifteen bits of format information of a QR symbol: its level and mask.
pub fn qr_format_bits(level: Ecc, mask: u8) -> u16 {
    (bch((level.format() << 3) | u32::from(mask & 7), 0x537, 10) ^ 0x5412) as u16
}

struct Canvas {
    m: Matrix,
    /// Modules of the patterns, which data and masks leave alone.
    fixed: Vec<bool>,
}

impl Canvas {
    fn new(size: usize) -> Canvas {
        Canvas {
            m: Matrix::new(size, size),
            fixed: vec![false; size * size],
        }
    }

    fn put(&mut self, x: usize, y: usize, dark: bool) {
        self.m.set(x, y, dark);
        self.fixed[y * self.m.width + x] = true;
    }

    /// A finder with its separator, its centre at `(cx, cy)`; what falls outside is left out.
    fn finder(&mut self, cx: isize, cy: isize) {
        let size = self.m.width as isize;
        for dy in -4..=4isize {
            for dx in -4..=4isize {
                let (x, y) = (cx + dx, cy + dy);
                if (0..size).contains(&x) && (0..size).contains(&y) {
                    let ring = dx.abs().max(dy.abs());
                    self.put(x as usize, y as usize, ring != 2 && ring != 4);
                }
            }
        }
    }

    /// Writes `bits` in two-module columns from the right, up and down in turn, skipping the
    /// column `skip` and every fixed module.
    fn fill(&mut self, bits: &[bool], skip: usize) {
        let size = self.m.width;
        let mut next = bits.iter();
        let mut right = size - 1;
        let mut up = true;
        while right >= 1 {
            if right == skip {
                right -= 1;
            }
            for i in 0..size {
                let y = if up { size - 1 - i } else { i };
                for x in [right, right - 1] {
                    if !self.fixed[y * size + x] {
                        self.m.set(x, y, next.next().copied().unwrap_or(false));
                    }
                }
            }
            up = !up;
            right = right.saturating_sub(2);
        }
    }

    fn mask(&mut self, mask: u8) {
        let size = self.m.width;
        for y in 0..size {
            for x in 0..size {
                let flip = match mask {
                    0 => (x + y) % 2 == 0,
                    1 => y % 2 == 0,
                    2 => x % 3 == 0,
                    3 => (x + y) % 3 == 0,
                    4 => (x / 3 + y / 2) % 2 == 0,
                    5 => x * y % 2 + x * y % 3 == 0,
                    6 => (x * y % 2 + x * y % 3) % 2 == 0,
                    _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
                };
                if flip && !self.fixed[y * size + x] {
                    let dark = self.m.get(x, y);
                    self.m.set(x, y, !dark);
                }
            }
        }
    }
}

/// Where the centres of the alignment patterns sit along each axis.
fn alignment(version: usize) -> Vec<usize> {
    if version == 1 {
        return Vec::new();
    }
    let count = version / 7 + 2;
    let step = if version == 32 {
        26
    } else {
        (version * 4 + count * 2 + 1) / (count * 2 - 2) * 2
    };
    let size = version * 4 + 17;
    let mut out = vec![6];
    out.extend((0..count - 1).rev().map(|i| size - 7 - i * step));
    out
}

fn format_info(c: &mut Canvas, bits: u16) {
    let size = c.m.width;
    let bit = |i: usize| (bits >> i) & 1 != 0;
    for i in 0..6 {
        c.put(8, i, bit(i));
    }
    c.put(8, 7, bit(6));
    c.put(8, 8, bit(7));
    c.put(7, 8, bit(8));
    for i in 9..15 {
        c.put(14 - i, 8, bit(i));
    }
    for i in 0..8 {
        c.put(size - 1 - i, 8, bit(i));
    }
    for i in 8..15 {
        c.put(8, size - 15 + i, bit(i));
    }
    c.put(8, size - 8, true);
}

fn blank(version: usize, level: Ecc) -> Canvas {
    let size = version * 4 + 17;
    let mut c = Canvas::new(size);
    for i in 0..size {
        c.put(6, i, i % 2 == 0);
        c.put(i, 6, i % 2 == 0);
    }
    let far = size as isize - 4;
    c.finder(3, 3);
    c.finder(far, 3);
    c.finder(3, far);
    let at = alignment(version);
    let last = at.len().saturating_sub(1);
    for (i, &x) in at.iter().enumerate() {
        for (j, &y) in at.iter().enumerate() {
            if (i == 0 && (j == 0 || j == last)) || (i == last && j == 0) {
                continue;
            }
            for dy in 0..5 {
                for dx in 0..5 {
                    let ring = (dx as isize - 2).abs().max((dy as isize - 2).abs());
                    c.put(x + dx - 2, y + dy - 2, ring != 1);
                }
            }
        }
    }
    format_info(&mut c, qr_format_bits(level, 0));
    if version >= 7 {
        let bits = bch(version as u32, 0x1f25, 12);
        for i in 0..18 {
            let dark = (bits >> i) & 1 != 0;
            let (a, b) = (size - 11 + i % 3, i / 3);
            c.put(a, b, dark);
            c.put(b, a, dark);
        }
    }
    c
}

/// The four penalties of the standard: the higher, the harder a symbol is to read.
fn penalty(m: &Matrix) -> usize {
    let size = m.width;
    let mut score = 0;
    for across in [true, false] {
        for a in 0..size {
            let at = |b: usize| if across { m.get(b, a) } else { m.get(a, b) };
            let mut run = 0;
            let mut last = false;
            // The last eleven modules, with the light quiet zone before the line.
            let mut window = 0u32;
            for b in 0..size + 4 {
                let dark = b < size && at(b);
                if b < size {
                    if b > 0 && dark == last {
                        run += 1;
                        if run == 5 {
                            score += 3;
                        } else if run > 5 {
                            score += 1;
                        }
                    } else {
                        run = 1;
                        last = dark;
                    }
                }
                window = ((window << 1) | u32::from(dark)) & 0x7ff;
                if b >= 6 && (window == 0b101_1101_0000 || window == 0b000_0101_1101) {
                    score += 40;
                }
            }
        }
    }
    let mut dark = 0;
    for y in 0..size {
        for x in 0..size {
            let v = m.get(x, y);
            dark += usize::from(v);
            if x + 1 < size
                && y + 1 < size
                && v == m.get(x + 1, y)
                && v == m.get(x, y + 1)
                && v == m.get(x + 1, y + 1)
            {
                score += 3;
            }
        }
    }
    let total = size * size;
    score + (dark * 20).abs_diff(total * 10) / total * 10
}

/// `data` as a QR symbol of at least `min_version`, with the mask that reads best.
pub(crate) fn symbol(data: &[u8], level: Ecc, min_version: usize) -> Result<Matrix, CodeError> {
    let (words, version) = data_codewords(data, level, min_version)?;
    let mut bits = Bits::default();
    for w in interleave(&words, version, level) {
        bits.push(u32::from(w), 8);
    }
    let mut canvas = blank(version, level);
    canvas.fill(&bits.0, 6);
    let mut best = (usize::MAX, 0);
    for mask in 0..8 {
        format_info(&mut canvas, qr_format_bits(level, mask));
        canvas.mask(mask);
        let score = penalty(&canvas.m);
        if score < best.0 {
            best = (score, mask);
        }
        canvas.mask(mask);
    }
    format_info(&mut canvas, qr_format_bits(level, best.1));
    canvas.mask(best.1);
    Ok(canvas.m)
}

/// `data` as a QR symbol: the smallest version that holds it at `level`, in numeric,
/// alphanumeric and byte segments (UTF-8), with the mask of the lowest penalty.
pub fn qr(data: &str, level: Ecc) -> Result<Matrix, CodeError> {
    symbol(data.as_bytes(), level, 1)
}

// ---------------------------------------------------------------------------------------------
// Micro QR

/// Version, level, data bits, check words and symbol number of each Micro QR symbol. M1 only
/// finds errors; it is offered for level L.
const MICRO: [(usize, Ecc, usize, usize, u32); 8] = [
    (1, Ecc::L, 20, 2, 0),
    (2, Ecc::L, 40, 5, 1),
    (2, Ecc::M, 32, 6, 2),
    (3, Ecc::L, 84, 6, 3),
    (3, Ecc::M, 68, 8, 4),
    (4, Ecc::L, 128, 8, 5),
    (4, Ecc::M, 112, 10, 6),
    (4, Ecc::Q, 80, 14, 7),
];

/// The longest a value can be in a Micro QR symbol (all digits, M4-L).
const MICRO_LONGEST: usize = 35;

fn micro_data(data: &[u8], level: Ecc) -> Result<(Bits, usize), CodeError> {
    if data.len() > MICRO_LONGEST {
        return Err(CodeError::TooLong);
    }
    for (row, &(version, l, capacity, _, _)) in MICRO.iter().enumerate() {
        if l != level {
            continue;
        }
        let counts = [version + 2, if version > 1 { version + 1 } else { 0 }, {
            if version > 2 { version + 1 } else { 0 }
        }];
        let head = counts.map(|c| (c > 0).then(|| c + version - 1));
        let Some(mut bits) = modes(data, head)
            .and_then(|m| segments(data, &m, |b, mode| b.push(mode as u32, version - 1), counts))
        else {
            continue;
        };
        if bits.0.len() > capacity {
            continue;
        }
        bits.push(0, (version * 2 + 1).min(capacity - bits.0.len()));
        // Up to a whole codeword, then pad codewords; a half codeword at the end stays zero.
        let fill = bits.0.len().next_multiple_of(8).min(capacity) - bits.0.len();
        bits.push(0, fill);
        for pad in [0xec, 0x11].iter().cycle() {
            if capacity - bits.0.len() < 8 {
                break;
            }
            bits.push(*pad, 8);
        }
        bits.push(0, capacity - bits.0.len());
        return Ok((bits, row));
    }
    Err(CodeError::TooLong)
}

fn micro_check(bits: &Bits, row: usize) -> Vec<u8> {
    let words: Vec<u16> = bits.bytes().into_iter().map(u16::from).collect();
    Field::new(256, 0x11d)
        .check(&words, MICRO[row].3, 0)
        .into_iter()
        .map(|c| c as u8)
        .collect()
}

/// The data and check codewords of `data` in the smallest Micro QR version of `level`: what
/// the standard's worked example lists.
pub fn micro_qr_codewords(data: &str, level: Ecc) -> Result<(Vec<u8>, Vec<u8>), CodeError> {
    let (bits, row) = micro_data(data.as_bytes(), level)?;
    Ok((bits.bytes(), micro_check(&bits, row)))
}

/// `data` as a Micro QR symbol, the smallest of M1 to M4 that holds it at `level`. There is no
/// level H, and M1 and M2 take no bytes beyond the alphanumeric set.
pub fn micro_qr(data: &str, level: Ecc) -> Result<Matrix, CodeError> {
    if data.is_empty() {
        return Err(CodeError::Length);
    }
    let (mut bits, row) = micro_data(data.as_bytes(), level)?;
    let (version, _, _, _, number) = MICRO[row];
    for w in micro_check(&bits, row) {
        bits.push(u32::from(w), 8);
    }
    let size = version * 2 + 9;
    let mut c = Canvas::new(size);
    for i in 0..size {
        c.put(i, 0, i % 2 == 0);
        c.put(0, i, i % 2 == 0);
    }
    c.finder(3, 3);
    for i in 1..9 {
        c.put(8, i, false);
        c.put(i, 8, false);
    }
    c.fill(&bits.0, usize::MAX);
    // Of the four masks, the one with the most dark modules along the far edges.
    let mut best = (0, 0);
    for (i, mask) in [1, 4, 6, 7].into_iter().enumerate() {
        c.mask(mask);
        let right = (1..size).filter(|&y| c.m.get(size - 1, y)).count();
        let below = (1..size).filter(|&x| c.m.get(x, size - 1)).count();
        let score = right.min(below) * 16 + right.max(below);
        if score > best.0 {
            best = (score, i);
        }
        c.mask(mask);
    }
    c.mask([1, 4, 6, 7][best.1]);
    let info = bch((number << 2) | best.1 as u32, 0x537, 10) ^ 0x4445;
    for i in 0..8 {
        c.put(8, i + 1, (info >> i) & 1 != 0);
    }
    for i in 8..15 {
        c.put(15 - i, 8, (info >> i) & 1 != 0);
    }
    Ok(c.m)
}
