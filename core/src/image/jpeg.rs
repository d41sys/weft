//! A baseline JPEG writer: 8-bit, three components at full resolution (4:4:4), the example
//! quantization and Huffman tables of ITU-T T.81 Annex K scaled by a quality from 1 to 100.
//!
//! It is small on purpose: one pass, no progressive scans, no optimised tables, no restart
//! markers. What it writes every JPEG reader takes.

/// The example luminance quantization table of T.81 Annex K.1, in row order.
const LUMA_Q: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

/// The example chrominance quantization table of T.81 Annex K.2, in row order.
const CHROMA_Q: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

/// For each place in the zigzag order, the place in row order it reads.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// A Huffman table as a JPEG file names it: how many codes have each length from 1 to 16, then
/// the symbols in the order of their codes.
struct Spec {
    counts: [u8; 16],
    symbols: &'static [u8],
}

const DC_LUMA: Spec = Spec {
    counts: [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    symbols: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
};

const DC_CHROMA: Spec = Spec {
    counts: [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
    symbols: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
};

const AC_LUMA: Spec = Spec {
    counts: [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
    symbols: &[
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
        0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52,
        0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25,
        0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45,
        0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83,
        0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
        0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6,
        0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3,
        0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8,
        0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
};

const AC_CHROMA: Spec = Spec {
    counts: [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
    symbols: &[
        0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61,
        0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33,
        0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18,
        0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44,
        0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63,
        0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a,
        0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97,
        0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4,
        0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca,
        0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7,
        0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
};

/// The code and its length in bits for each symbol of a table.
struct Codes([(u16, u8); 256]);

impl Codes {
    fn of(spec: &Spec) -> Codes {
        let mut out = [(0u16, 0u8); 256];
        let mut code = 0u16;
        let mut at = 0;
        for (i, &n) in spec.counts.iter().enumerate() {
            for _ in 0..n {
                out[usize::from(spec.symbols[at])] = (code, i as u8 + 1);
                code += 1;
                at += 1;
            }
            code <<= 1;
        }
        Codes(out)
    }
}

/// Writes bits most significant first, with a zero after every 0xFF byte as the format asks.
struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u8,
}

impl Bits {
    fn put(&mut self, value: u16, len: u8) {
        if len == 0 {
            return;
        }
        self.acc = (self.acc << len) | (u32::from(value) & ((1 << len) - 1));
        self.n += len;
        while self.n >= 8 {
            let byte = (self.acc >> (self.n - 8)) as u8;
            self.out.push(byte);
            if byte == 0xFF {
                self.out.push(0);
            }
            self.n -= 8;
        }
        self.acc &= (1 << self.n) - 1;
    }

    /// Fills the last byte with ones.
    fn flush(&mut self) {
        if self.n > 0 {
            let pad = 8 - self.n;
            self.put((1 << pad) - 1, pad);
        }
    }
}

/// The table `base` scaled for `quality` (1 to 100) as most encoders do, in zigzag order.
fn scaled(base: &[u8; 64], quality: u8) -> [u8; 64] {
    let q = u32::from(quality.clamp(1, 100));
    let scale = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let mut out = [0u8; 64];
    for (k, &i) in ZIGZAG.iter().enumerate() {
        out[k] = ((u32::from(base[i]) * scale + 50) / 100).clamp(1, 255) as u8;
    }
    out
}

/// `cos((2x + 1) u π / 16)`, scaled by `C(u) / 2`, for `u` across and `x` down.
fn dct_table() -> [[f32; 8]; 8] {
    let mut t = [[0.0; 8]; 8];
    for (u, row) in t.iter_mut().enumerate() {
        let c = if u == 0 {
            std::f32::consts::FRAC_1_SQRT_2
        } else {
            1.0
        };
        for (x, v) in row.iter_mut().enumerate() {
            *v = 0.5 * c * (((2 * x + 1) * u) as f32 * std::f32::consts::PI / 16.0).cos();
        }
    }
    t
}

/// The forward DCT of a block of level-shifted samples, in row order.
fn dct(block: &[f32; 64], table: &[[f32; 8]; 8]) -> [f32; 64] {
    let mut rows = [0.0f32; 64];
    for y in 0..8 {
        for u in 0..8 {
            rows[y * 8 + u] = (0..8).map(|x| block[y * 8 + x] * table[u][x]).sum();
        }
    }
    let mut out = [0.0f32; 64];
    for u in 0..8 {
        for v in 0..8 {
            out[v * 8 + u] = (0..8).map(|y| rows[y * 8 + u] * table[v][y]).sum();
        }
    }
    out
}

/// How many bits a coefficient takes, and those bits (one's complement for a negative one).
fn magnitude(v: i32) -> (u8, u16) {
    let bits = (32 - v.unsigned_abs().leading_zeros()) as u8;
    let value = if v < 0 { v - 1 } else { v };
    (bits, (value & ((1 << bits) - 1)) as u16)
}

/// One component's tables and the DC coefficient of its last block.
struct Channel {
    q: [u8; 64],
    dc: Codes,
    ac: Codes,
    prev: i32,
}

impl Channel {
    fn block(&mut self, out: &mut Bits, samples: &[f32; 64], table: &[[f32; 8]; 8]) {
        let coef = dct(samples, table);
        let mut z = [0i32; 64];
        for (k, &i) in ZIGZAG.iter().enumerate() {
            z[k] = (coef[i] / f32::from(self.q[k])).round() as i32;
        }
        let diff = z[0] - self.prev;
        self.prev = z[0];
        let (len, bits) = magnitude(diff);
        let (code, clen) = self.dc.0[usize::from(len)];
        out.put(code, clen);
        out.put(bits, len);
        let mut run = 0u8;
        for &v in &z[1..] {
            if v == 0 {
                run += 1;
                continue;
            }
            while run >= 16 {
                let (code, clen) = self.ac.0[0xF0];
                out.put(code, clen);
                run -= 16;
            }
            let (len, bits) = magnitude(v);
            let (code, clen) = self.ac.0[usize::from((run << 4) | len)];
            out.put(code, clen);
            out.put(bits, len);
            run = 0;
        }
        if run > 0 {
            let (code, clen) = self.ac.0[0x00];
            out.put(code, clen);
        }
    }
}

fn segment(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
}

fn huffman(body: &mut Vec<u8>, class_id: u8, spec: &Spec) {
    body.push(class_id);
    body.extend_from_slice(&spec.counts);
    body.extend_from_slice(spec.symbols);
}

/// `rgb` pixels (three bytes each, rows packed) of `width` x `height` as the bytes of a JPEG of
/// `quality` from 1 (smallest) to 100 (best).
pub(crate) fn encode(width: u32, height: u32, rgb: &[u8], quality: u8) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || width > 0xFFFF || height > 0xFFFF {
        return Err(format!("a JPEG cannot be {width} x {height} px"));
    }
    let (w, h) = (width as usize, height as usize);
    if rgb.len() != w * h * 3 {
        return Err("the pixels are not width x height x 3 bytes".into());
    }
    let lq = scaled(&LUMA_Q, quality);
    let cq = scaled(&CHROMA_Q, quality);

    let mut out = Vec::with_capacity(w * h / 4 + 1024);
    out.extend_from_slice(&[0xFF, 0xD8]);
    segment(
        &mut out,
        0xE0,
        &[b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0],
    );
    let mut dqt = vec![0u8];
    dqt.extend_from_slice(&lq);
    dqt.push(1);
    dqt.extend_from_slice(&cq);
    segment(&mut out, 0xDB, &dqt);
    let [hh, hl] = (height as u16).to_be_bytes();
    let [wh, wl] = (width as u16).to_be_bytes();
    segment(
        &mut out,
        0xC0,
        &[8, hh, hl, wh, wl, 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1],
    );
    let mut dht = Vec::new();
    huffman(&mut dht, 0x00, &DC_LUMA);
    huffman(&mut dht, 0x10, &AC_LUMA);
    huffman(&mut dht, 0x01, &DC_CHROMA);
    huffman(&mut dht, 0x11, &AC_CHROMA);
    segment(&mut out, 0xC4, &dht);
    segment(&mut out, 0xDA, &[3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);

    let table = dct_table();
    let mut chans = [
        Channel {
            q: lq,
            dc: Codes::of(&DC_LUMA),
            ac: Codes::of(&AC_LUMA),
            prev: 0,
        },
        Channel {
            q: cq,
            dc: Codes::of(&DC_CHROMA),
            ac: Codes::of(&AC_CHROMA),
            prev: 0,
        },
        Channel {
            q: cq,
            dc: Codes::of(&DC_CHROMA),
            ac: Codes::of(&AC_CHROMA),
            prev: 0,
        },
    ];
    let mut bits = Bits { out, acc: 0, n: 0 };
    let mut blocks = [[0.0f32; 64]; 3];
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            for y in 0..8 {
                // Past the edge the last row and column repeat, which keeps the edge clean.
                let sy = (by + y).min(h - 1);
                for x in 0..8 {
                    let sx = (bx + x).min(w - 1);
                    let p = &rgb[(sy * w + sx) * 3..][..3];
                    let (r, g, b) = (f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
                    blocks[0][y * 8 + x] = 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
                    blocks[1][y * 8 + x] = -0.168_736 * r - 0.331_264 * g + 0.5 * b;
                    blocks[2][y * 8 + x] = 0.5 * r - 0.418_688 * g - 0.081_312 * b;
                }
            }
            for (chan, block) in chans.iter_mut().zip(&blocks) {
                chan.block(&mut bits, block, &table);
            }
        }
    }
    bits.flush();
    let mut out = bits.out;
    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_name_as_many_symbols_as_they_count() {
        for spec in [&DC_LUMA, &DC_CHROMA, &AC_LUMA, &AC_CHROMA] {
            let n: usize = spec.counts.iter().map(|&c| usize::from(c)).sum();
            assert_eq!(n, spec.symbols.len());
        }
    }

    #[test]
    fn coefficients_take_their_bits_in_ones_complement() {
        assert_eq!(magnitude(0), (0, 0));
        assert_eq!(magnitude(1), (1, 1));
        assert_eq!(magnitude(-1), (1, 0));
        assert_eq!(magnitude(5), (3, 5));
        assert_eq!(magnitude(-5), (3, 2));
    }

    #[test]
    fn a_byte_of_ones_is_followed_by_a_zero() {
        let mut b = Bits {
            out: Vec::new(),
            acc: 0,
            n: 0,
        };
        b.put(0xFF, 8);
        b.put(0b1, 1);
        b.flush();
        assert_eq!(b.out, [0xFF, 0x00, 0xFF, 0x00]);
    }
}
