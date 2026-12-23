//! Data Matrix ECC 200 (ISO/IEC 16022), square and rectangular.

use super::gf::Field;
use super::{CodeError, Matrix};

/// Which family of sizes a Data Matrix takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataMatrixShape {
    /// The 24 square sizes, 10 by 10 to 144 by 144.
    #[default]
    Square,
    /// The six rectangles, 8 by 18 to 16 by 48.
    Rectangle,
}

/// One size: rows, columns, data codewords, check codewords, data regions down and across, and
/// the blocks the codewords are interleaved over.
struct Size {
    rows: u16,
    cols: u16,
    data: u16,
    check: u16,
    down: u16,
    across: u16,
    blocks: u16,
}

const fn size(
    rows: u16,
    cols: u16,
    data: u16,
    check: u16,
    down: u16,
    across: u16,
    blocks: u16,
) -> Size {
    Size {
        rows,
        cols,
        data,
        check,
        down,
        across,
        blocks,
    }
}

#[rustfmt::skip]
const SQUARES: [Size; 24] = [
    size(10, 10, 3, 5, 1, 1, 1), size(12, 12, 5, 7, 1, 1, 1), size(14, 14, 8, 10, 1, 1, 1),
    size(16, 16, 12, 12, 1, 1, 1), size(18, 18, 18, 14, 1, 1, 1), size(20, 20, 22, 18, 1, 1, 1),
    size(22, 22, 30, 20, 1, 1, 1), size(24, 24, 36, 24, 1, 1, 1), size(26, 26, 44, 28, 1, 1, 1),
    size(32, 32, 62, 36, 2, 2, 1), size(36, 36, 86, 42, 2, 2, 1), size(40, 40, 114, 48, 2, 2, 1),
    size(44, 44, 144, 56, 2, 2, 1), size(48, 48, 174, 68, 2, 2, 1), size(52, 52, 204, 84, 2, 2, 2),
    size(64, 64, 280, 112, 4, 4, 2), size(72, 72, 368, 144, 4, 4, 4), size(80, 80, 456, 192, 4, 4, 4),
    size(88, 88, 576, 224, 4, 4, 4), size(96, 96, 696, 272, 4, 4, 4), size(104, 104, 816, 336, 4, 4, 6),
    size(120, 120, 1050, 408, 6, 6, 6), size(132, 132, 1304, 496, 6, 6, 8), size(144, 144, 1558, 620, 6, 6, 10),
];

#[rustfmt::skip]
const RECTANGLES: [Size; 6] = [
    size(8, 18, 5, 7, 1, 1, 1), size(8, 32, 10, 11, 1, 2, 1), size(12, 26, 16, 14, 1, 1, 1),
    size(12, 36, 22, 18, 1, 2, 1), size(16, 36, 32, 24, 1, 2, 1), size(16, 48, 49, 28, 1, 2, 1),
];

/// The longest a value can be in any size (all digits, 144 by 144).
const LONGEST: usize = 3116;

/// The codewords of `data`: ASCII, with two digits to a codeword; or, when it holds anything
/// beyond ASCII, the UTF-8 designator and the whole value as bytes.
fn encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if data.is_ascii() {
        let mut i = 0;
        while i < data.len() {
            let b = data[i];
            match data.get(i + 1) {
                Some(&n) if b.is_ascii_digit() && n.is_ascii_digit() => {
                    out.push(130 + (b - b'0') * 10 + (n - b'0'));
                    i += 2;
                }
                _ => {
                    out.push(b + 1);
                    i += 1;
                }
            }
        }
        return out;
    }
    // Extended channel 26 (UTF-8), then the latch to bytes.
    out.extend([241, 27, 231]);
    let len = data.len();
    let head = if len < 250 {
        vec![len as u8]
    } else {
        vec![(len / 250 + 249) as u8, (len % 250) as u8]
    };
    for &b in head.iter().chain(data) {
        let at = out.len() + 1;
        out.push(((usize::from(b) + 149 * at % 255 + 1) % 256) as u8);
    }
    out
}

fn fit(data: &str, shape: DataMatrixShape) -> Result<(Vec<u8>, &'static Size), CodeError> {
    if data.is_empty() {
        return Err(CodeError::Length);
    }
    if data.len() > LONGEST {
        return Err(CodeError::TooLong);
    }
    let mut words = encode(data.as_bytes());
    let sizes: &[Size] = match shape {
        DataMatrixShape::Square => &SQUARES,
        DataMatrixShape::Rectangle => &RECTANGLES,
    };
    let size = sizes
        .iter()
        .find(|s| usize::from(s.data) >= words.len())
        .ok_or(CodeError::TooLong)?;
    // One end marker, then pads scrambled by their position.
    if words.len() < usize::from(size.data) {
        words.push(129);
    }
    while words.len() < usize::from(size.data) {
        let at = words.len() + 1;
        let v = 129 + 149 * at % 253 + 1;
        words.push(if v > 254 { v - 254 } else { v } as u8);
    }
    Ok((words, size))
}

fn check_words(words: &[u8], size: &Size) -> Vec<u8> {
    let field = Field::new(256, 0x12d);
    let blocks = usize::from(size.blocks);
    let per = usize::from(size.check) / blocks;
    let mut out = vec![0; usize::from(size.check)];
    // In 144 by 144 the check words start with the ninth block, the first of the two shorter.
    let turn = if size.rows == 144 { 2 } else { 0 };
    for block in 0..blocks {
        let data: Vec<u16> = words
            .iter()
            .skip(block)
            .step_by(blocks)
            .map(|&w| u16::from(w))
            .collect();
        for (i, c) in field.check(&data, per, 1).into_iter().enumerate() {
            out[i * blocks + (block + turn) % blocks] = c as u8;
        }
    }
    out
}

/// The data codewords (padding included) and the check codewords of `data` in the smallest
/// size of `shape`: what the standard's worked example lists.
pub fn data_matrix_codewords(
    data: &str,
    shape: DataMatrixShape,
) -> Result<(Vec<u8>, Vec<u8>), CodeError> {
    let (words, size) = fit(data, shape)?;
    let check = check_words(&words, size);
    Ok((words, check))
}

/// The mapping matrix of the standard's placement: codewords laid on diagonals, eight modules
/// each, wrapped at the edges.
struct Placement {
    rows: isize,
    cols: isize,
    words: Vec<u8>,
    at: usize,
    m: Vec<Option<bool>>,
}

impl Placement {
    fn free(&self, r: isize, c: isize) -> bool {
        self.m[(r * self.cols + c) as usize].is_none()
    }

    /// Puts the next codeword on the modules `at`, most significant bit first.
    fn put(&mut self, at: [(isize, isize); 8]) {
        let word = self.words.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        for (bit, (mut r, mut c)) in at.into_iter().enumerate() {
            if r < 0 {
                r += self.rows;
                c += 4 - (self.rows + 4) % 8;
            }
            if c < 0 {
                c += self.cols;
                r += 4 - (self.cols + 4) % 8;
            }
            self.m[(r * self.cols + c) as usize] = Some(word & (0x80 >> bit) != 0);
        }
    }

    fn run(mut self) -> Vec<bool> {
        let (nr, nc) = (self.rows, self.cols);
        let (mut r, mut c) = (4, 0);
        loop {
            if r == nr && c == 0 {
                self.put([
                    (nr - 1, 0),
                    (nr - 1, 1),
                    (nr - 1, 2),
                    (0, nc - 2),
                    (0, nc - 1),
                    (1, nc - 1),
                    (2, nc - 1),
                    (3, nc - 1),
                ]);
            }
            if r == nr - 2 && c == 0 && nc % 4 != 0 {
                self.put([
                    (nr - 3, 0),
                    (nr - 2, 0),
                    (nr - 1, 0),
                    (0, nc - 4),
                    (0, nc - 3),
                    (0, nc - 2),
                    (0, nc - 1),
                    (1, nc - 1),
                ]);
            }
            if r == nr - 2 && c == 0 && nc % 8 == 4 {
                self.put([
                    (nr - 3, 0),
                    (nr - 2, 0),
                    (nr - 1, 0),
                    (0, nc - 2),
                    (0, nc - 1),
                    (1, nc - 1),
                    (2, nc - 1),
                    (3, nc - 1),
                ]);
            }
            if r == nr + 4 && c == 2 && nc % 8 == 0 {
                self.put([
                    (nr - 1, 0),
                    (nr - 1, nc - 1),
                    (0, nc - 3),
                    (0, nc - 2),
                    (0, nc - 1),
                    (1, nc - 3),
                    (1, nc - 2),
                    (1, nc - 1),
                ]);
            }
            // Up and to the right, then down and to the left.
            loop {
                if r < nr && c >= 0 && self.free(r, c) {
                    self.utah(r, c);
                }
                r -= 2;
                c += 2;
                if r < 0 || c >= nc {
                    break;
                }
            }
            r += 1;
            c += 3;
            loop {
                if r >= 0 && c < nc && self.free(r, c) {
                    self.utah(r, c);
                }
                r += 2;
                c -= 2;
                if r >= nr || c < 0 {
                    break;
                }
            }
            r += 3;
            c += 1;
            if r >= nr && c >= nc {
                break;
            }
        }
        // A corner no codeword reached takes a fixed pattern.
        if self.free(nr - 1, nc - 1) {
            for (r, c) in [(nr - 1, nc - 1), (nr - 2, nc - 2)] {
                self.m[(r * nc + c) as usize] = Some(true);
            }
        }
        self.m.into_iter().map(|v| v.unwrap_or(false)).collect()
    }

    fn utah(&mut self, r: isize, c: isize) {
        self.put([
            (r - 2, c - 2),
            (r - 2, c - 1),
            (r - 1, c - 2),
            (r - 1, c - 1),
            (r - 1, c),
            (r, c - 2),
            (r, c - 1),
            (r, c),
        ]);
    }
}

/// `data` as a Data Matrix symbol: the smallest size of `shape` that holds it.
pub fn data_matrix(data: &str, shape: DataMatrixShape) -> Result<Matrix, CodeError> {
    let (mut words, size) = fit(data, shape)?;
    words.extend(check_words(&words, size));
    let (rows, cols) = (usize::from(size.rows), usize::from(size.cols));
    // Each data region and the one module of finder on each of its sides.
    let tall = rows / usize::from(size.down) - 2;
    let wide = cols / usize::from(size.across) - 2;
    let (nr, nc) = (
        tall * usize::from(size.down),
        wide * usize::from(size.across),
    );
    let mapped = Placement {
        rows: nr as isize,
        cols: nc as isize,
        words,
        at: 0,
        m: vec![None; nr * nc],
    }
    .run();
    let mut m = Matrix::new(cols, rows);
    for y in 0..rows {
        for x in 0..cols {
            let (dx, dy) = (x % (wide + 2), y % (tall + 2));
            let dark = if dx == 0 || dy == tall + 1 {
                true
            } else if dy == 0 {
                dx % 2 == 0
            } else if dx == wide + 1 {
                dy % 2 == 1
            } else {
                let r = y / (tall + 2) * tall + dy - 1;
                let c = x / (wide + 2) * wide + dx - 1;
                mapped[r * nc + c]
            };
            m.set(x, y, dark);
        }
    }
    Ok(m)
}
