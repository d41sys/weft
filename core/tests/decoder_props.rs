//! Format-aware deterministic property and bounds tests for Weft's image (PNG, JPEG, GIF, WebP,
//! HEIC) and SVG (`Icon`) decoders.
//!
//! Uses only pure-Rust seeded generators (`+0` external crates) to validate 800+ valid,
//! adversarial, boundary, and mutated inputs against panic freedom, strict resource limits,
//! finite geometry bounds, and premultiplied-alpha pixel invariants.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use weft_core::{Cx, Icon, Picture, PictureState, Runtime, col};
use weft_gfx::{Cmd, ImageData};

// ---- Local mirrors of decoder safety bounds (private inside `weft-core`) ----

const MAX_SOURCE: usize = 128 * 1024;
const MAX_NESTING: usize = 48;
const MAX_USE_ELEMENTS: usize = 256;
const MAX_TREE_NODES: usize = 4_096;
const MIN_VIEWBOX_SIDE: f32 = 1e-3;
const MAX_VIEWBOX_SIDE: f32 = 16_384.0;
const MAX_RASTER: u32 = 1024;

const MAX_COMPRESSED_BYTES: usize = 64 * 1024 * 1024;
const MAX_DIMENSION: u32 = 32_768;
const MAX_PIXELS: u64 = 100_000_000;
const MAX_FRAMES: usize = 512;
const MAX_JPEG_SCANS: usize = 64;

// ---- Seeded deterministic PRNG & byte mutator ----

#[derive(Clone, Copy)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 16) as u32
    }

    fn next_u8(&mut self) -> u8 {
        (self.next_u64() & 0xFF) as u8
    }

    fn range_usize(&mut self, lo: usize, hi_inclusive: usize) -> usize {
        debug_assert!(lo <= hi_inclusive);
        let span = hi_inclusive - lo + 1;
        lo + (self.next_u64() as usize % span)
    }

    fn range_u32(&mut self, lo: u32, hi_inclusive: u32) -> u32 {
        debug_assert!(lo <= hi_inclusive);
        let span = u64::from(hi_inclusive - lo) + 1;
        lo + (self.next_u64() % span) as u32
    }

    fn bool(&mut self) -> bool {
        (self.next_u64() & 1) != 0
    }

    fn choose<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.range_usize(0, items.len() - 1)]
    }

    fn mutate_bytes(&mut self, seed: &[u8], max_len: usize) -> Vec<u8> {
        let mut buf = seed.to_vec();
        let ops = self.range_usize(1, 8);
        for _ in 0..ops {
            match self.next_u32() % 6 {
                0 if !buf.is_empty() => {
                    let i = self.range_usize(0, buf.len() - 1);
                    let mask = 1u8 << (self.next_u8() & 7);
                    buf[i] ^= mask;
                }
                1 if !buf.is_empty() => {
                    let i = self.range_usize(0, buf.len() - 1);
                    buf[i] = self.next_u8();
                }
                2 if buf.len() < max_len => {
                    let i = self.range_usize(0, buf.len());
                    buf.insert(i, self.next_u8());
                }
                3 if buf.len() > 2 => {
                    let i = self.range_usize(0, buf.len() - 1);
                    buf.remove(i);
                }
                4 if buf.len() > 8 => {
                    let keep = self.range_usize(1, buf.len() - 1);
                    buf.truncate(keep);
                }
                _ => {
                    let add = self
                        .range_usize(1, 24)
                        .min(max_len.saturating_sub(buf.len()));
                    let byte = self.next_u8();
                    buf.extend(std::iter::repeat_n(byte, add));
                }
            }
        }
        buf
    }
}

// ---- Shared bit-packing & checksum helpers ----

struct LsbBits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl LsbBits {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            acc: 0,
            n: 0,
        }
    }

    fn put(&mut self, value: u32, bits: u32) {
        debug_assert!(bits <= 32);
        let mask = if bits == 32 {
            u64::from(u32::MAX)
        } else {
            (1u64 << bits) - 1
        };
        self.acc |= (u64::from(value) & mask) << self.n;
        self.n += bits;
        while self.n >= 8 {
            self.out.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.acc & 0xFF) as u8);
        }
        self.out
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in bytes {
        s1 = (s1 + u32::from(b)) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    (s2 << 16) | s1
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 16);
    // CMF=0x78 (deflate, 32 KiB window), FLG=0x01 (check bits valid: 0x7801 % 31 == 0).
    out.extend_from_slice(&[0x78, 0x01]);
    if raw.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
    } else {
        let chunks: Vec<&[u8]> = raw.chunks(65_535).collect();
        let last = chunks.len() - 1;
        for (idx, chunk) in chunks.into_iter().enumerate() {
            out.push(u8::from(idx == last));
            let len = chunk.len() as u16;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(chunk);
        }
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

// ---- Format-aware PNG generator ----

#[derive(Clone, Copy)]
enum PngColor {
    Gray = 0,
    Rgb = 2,
    GrayAlpha = 4,
    Rgba = 6,
}

impl PngColor {
    fn bpp(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb => 3,
            Self::GrayAlpha => 2,
            Self::Rgba => 4,
        }
    }
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_in = Vec::with_capacity(4 + data.len());
    crc_in.extend_from_slice(kind);
    crc_in.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
    out
}

fn build_png(width: u32, height: u32, color: PngColor, pixels: &[u8], sub_filter: bool) -> Vec<u8> {
    let bpp = color.bpp();
    let row_bytes = (width as usize) * bpp;
    assert_eq!(pixels.len(), row_bytes * (height as usize));

    let mut raw = Vec::with_capacity((row_bytes + 1) * (height as usize));
    for y in 0..(height as usize) {
        let row = &pixels[y * row_bytes..(y + 1) * row_bytes];
        if sub_filter {
            raw.push(1); // PNG Sub filter
            for i in 0..row_bytes {
                let left = if i >= bpp { row[i - bpp] } else { 0 };
                raw.push(row[i].wrapping_sub(left));
            }
        } else {
            raw.push(0); // PNG None filter
            raw.extend_from_slice(row);
        }
    }

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, color as u8, 0, 0, 0]);

    let idat = zlib_stored(&raw);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"IDAT", &idat));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

fn build_png_header_only(width: u32, height: u32, color_type: u8) -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, color_type, 0, 0, 0]);

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"IDAT", &[0x78, 0x01, 0x01]));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

// ---- Format-aware JPEG generator ----

struct JpegBits {
    out: Vec<u8>,
    acc: u32,
    n: u8,
}

impl JpegBits {
    fn new(out: Vec<u8>) -> Self {
        Self { out, acc: 0, n: 0 }
    }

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
                self.out.push(0x00);
            }
            self.n -= 8;
        }
        self.acc &= (1 << self.n) - 1;
    }

    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            let pad = 8 - self.n;
            self.put((1 << pad) - 1, pad);
        }
        self.out
    }
}

fn jpeg_segment(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
}

fn build_exif_app1(orientation: u16, big_endian: bool) -> Vec<u8> {
    let mut body = b"Exif\0\0".to_vec();
    if big_endian {
        body.extend_from_slice(b"MM");
        body.extend_from_slice(&0x002Au16.to_be_bytes());
        body.extend_from_slice(&8u32.to_be_bytes());
        body.extend_from_slice(&1u16.to_be_bytes());
        body.extend_from_slice(&0x0112u16.to_be_bytes());
        body.extend_from_slice(&3u16.to_be_bytes());
        body.extend_from_slice(&1u32.to_be_bytes());
        body.extend_from_slice(&orientation.to_be_bytes());
        body.extend_from_slice(&[0, 0]);
        body.extend_from_slice(&0u32.to_be_bytes());
    } else {
        body.extend_from_slice(b"II");
        body.extend_from_slice(&0x002Au16.to_le_bytes());
        body.extend_from_slice(&8u32.to_le_bytes());
        body.extend_from_slice(&1u16.to_le_bytes());
        body.extend_from_slice(&0x0112u16.to_le_bytes());
        body.extend_from_slice(&3u16.to_le_bytes());
        body.extend_from_slice(&1u32.to_le_bytes());
        body.extend_from_slice(&orientation.to_le_bytes());
        body.extend_from_slice(&[0, 0]);
        body.extend_from_slice(&0u32.to_le_bytes());
    }
    body
}

fn build_jpeg(
    width: u16,
    height: u16,
    components: u8,
    exif: Option<(u16, bool)>,
    rng: &mut Rng,
) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    jpeg_segment(
        &mut out,
        0xE0,
        &[b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0],
    );
    if let Some((orientation, big_endian)) = exif {
        let app1 = build_exif_app1(orientation, big_endian);
        jpeg_segment(&mut out, 0xE1, &app1);
    }

    let mut dqt = Vec::with_capacity(65);
    dqt.push(0x00);
    dqt.extend_from_slice(&[16u8; 64]);
    jpeg_segment(&mut out, 0xDB, &dqt);

    let mut sof0 = Vec::with_capacity(6 + usize::from(components) * 3);
    sof0.push(8);
    sof0.extend_from_slice(&height.to_be_bytes());
    sof0.extend_from_slice(&width.to_be_bytes());
    sof0.push(components);
    for id in 1..=components {
        sof0.extend_from_slice(&[id, 0x11, 0x00]);
    }
    jpeg_segment(&mut out, 0xC0, &sof0);

    // Minimal valid DC table 0 and AC table 0:
    // code `0` (len 1) -> symbol 0x00 (DC diff 0 / AC EOB); code `10` (len 2) -> symbol 0x01.
    let mut dht = Vec::new();
    for class_id in [0x00u8, 0x10u8] {
        dht.push(class_id);
        dht.extend_from_slice(&[1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        dht.extend_from_slice(&[0x00, 0x01]);
    }
    jpeg_segment(&mut out, 0xC4, &dht);

    let mut sos = Vec::with_capacity(4 + usize::from(components) * 2);
    sos.push(components);
    for id in 1..=components {
        sos.extend_from_slice(&[id, 0x00]);
    }
    sos.extend_from_slice(&[0x00, 0x3F, 0x00]);
    jpeg_segment(&mut out, 0xDA, &sos);

    let mcus = usize::from(width).div_ceil(8) * usize::from(height).div_ceil(8);
    let mut bits = JpegBits::new(out);
    for _ in 0..mcus {
        for _ in 0..components {
            // Vary DC differential in {-1, 0, +1}, then AC EOB (`0`).
            match rng.next_u32() % 3 {
                0 => bits.put(0b0, 1),
                1 => {
                    bits.put(0b10, 2);
                    bits.put(0b1, 1);
                }
                _ => {
                    bits.put(0b10, 2);
                    bits.put(0b0, 1);
                }
            }
            bits.put(0b0, 1);
        }
    }
    let mut out = bits.finish();
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn build_jpeg_sof_bomb(width: u16, height: u16, progressive_scans: usize) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    let mut dqt = Vec::with_capacity(65);
    dqt.push(0x00);
    dqt.extend_from_slice(&[16u8; 64]);
    jpeg_segment(&mut out, 0xDB, &dqt);

    let marker = if progressive_scans > 0 { 0xC2 } else { 0xC0 };
    let mut sof = vec![8];
    sof.extend_from_slice(&height.to_be_bytes());
    sof.extend_from_slice(&width.to_be_bytes());
    sof.extend_from_slice(&[1, 1, 0x11, 0x00]);
    jpeg_segment(&mut out, marker, &sof);

    let mut dht = Vec::new();
    for class_id in [0x00u8, 0x10u8] {
        dht.push(class_id);
        dht.extend_from_slice(&[1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        dht.extend_from_slice(&[0x00, 0x01]);
    }
    jpeg_segment(&mut out, 0xC4, &dht);

    for _ in 0..progressive_scans {
        jpeg_segment(&mut out, 0xDA, &[1, 1, 0x00, 0x00, 0x00, 0x00]);
        out.push(0x00);
    }
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

// ---- Format-aware GIF89a generator ----

struct GifFrameSpec {
    left: u16,
    top: u16,
    width: u16,
    height: u16,
    delay: u16,
    disposal: u8,
    transparent: Option<u8>,
    pixels: Vec<u8>,
}

fn gif_lzw_4bit(pixels: &[u8]) -> Vec<u8> {
    // min_code_size = 4 -> clear = 16, eoi = 17, 5-bit codes.
    // Re-emitting clear every 12 pixels keeps code width fixed at 5 bits without a dictionary.
    let mut bits = LsbBits::new();
    bits.put(16, 5);
    let mut since_clear = 0usize;
    for &px in pixels {
        bits.put(u32::from(px & 0x0F), 5);
        since_clear += 1;
        if since_clear >= 12 {
            bits.put(16, 5);
            since_clear = 0;
        }
    }
    bits.put(17, 5);
    bits.finish()
}

fn build_gif(width: u16, height: u16, frames: &[GifFrameSpec], loop_count: Option<u16>) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    // Global Color Table present (0x80), 8-bit color resolution (0x70), 16 entries (exp = 3).
    out.extend_from_slice(&[0xF3, 0x00, 0x00]);
    for i in 0..16u8 {
        out.extend_from_slice(&[
            i.wrapping_mul(17),
            255u8.wrapping_sub(i.wrapping_mul(15)),
            i.wrapping_mul(31),
        ]);
    }

    if let Some(loops) = loop_count {
        out.extend_from_slice(&[0x21, 0xFF, 0x0B]);
        out.extend_from_slice(b"NETSCAPE2.0");
        out.extend_from_slice(&[0x03, 0x01]);
        out.extend_from_slice(&loops.to_le_bytes());
        out.push(0x00);
    }

    for f in frames {
        // Graphics Control Extension.
        let packed = ((f.disposal & 0x07) << 2) | u8::from(f.transparent.is_some());
        out.extend_from_slice(&[0x21, 0xF9, 0x04, packed]);
        out.extend_from_slice(&f.delay.to_le_bytes());
        out.push(f.transparent.unwrap_or(0));
        out.push(0x00);

        // Image Descriptor.
        out.push(0x2C);
        out.extend_from_slice(&f.left.to_le_bytes());
        out.extend_from_slice(&f.top.to_le_bytes());
        out.extend_from_slice(&f.width.to_le_bytes());
        out.extend_from_slice(&f.height.to_le_bytes());
        out.push(0x00);

        // LZW data sub-blocks.
        out.push(4); // min_code_size = 4
        let lzw = gif_lzw_4bit(&f.pixels);
        for chunk in lzw.chunks(255) {
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
        out.push(0x00);
    }

    out.push(0x3B);
    out
}

// ---- Format-aware WebP generator ----

fn build_webp_vp8l(width: u32, height: u32, rgba: [u8; 4], alpha_flag: bool) -> Vec<u8> {
    assert!((1..=16_384).contains(&width));
    assert!((1..=16_384).contains(&height));

    let mut bits = LsbBits::new();
    bits.put(0x2F, 8); // VP8L signature
    bits.put(width - 1, 14);
    bits.put(height - 1, 14);
    bits.put(u32::from(alpha_flag), 1);
    bits.put(0, 3); // version 0
    bits.put(0, 1); // no transforms
    bits.put(0, 1); // no color cache
    bits.put(0, 1); // single prefix code group
    // Five 1-symbol simple prefix codes (Green, Red, Blue, Alpha, Distance=0).
    for sym in [rgba[1], rgba[0], rgba[2], rgba[3], 0] {
        bits.put(1, 1); // simple code
        bits.put(0, 1); // 1 symbol
        bits.put(1, 1); // 8-bit symbol
        bits.put(u32::from(sym), 8);
    }
    let payload = bits.finish();
    let padded = payload.len() + (payload.len() & 1);
    let riff_size = (4 + 8 + padded) as u32;

    let mut out = Vec::with_capacity(8 + riff_size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(b"VP8L");
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    if !payload.len().is_multiple_of(2) {
        out.push(0x00);
    }
    out
}

fn build_webp_vp8x(width: u32, height: u32, flags: u8, extra_chunks: &[u8]) -> Vec<u8> {
    let w_minus_1 = width.saturating_sub(1);
    let h_minus_1 = height.saturating_sub(1);
    let mut vp8x = [0u8; 10];
    vp8x[0] = flags;
    vp8x[4] = (w_minus_1 & 0xFF) as u8;
    vp8x[5] = ((w_minus_1 >> 8) & 0xFF) as u8;
    vp8x[6] = ((w_minus_1 >> 16) & 0xFF) as u8;
    vp8x[7] = (h_minus_1 & 0xFF) as u8;
    vp8x[8] = ((h_minus_1 >> 8) & 0xFF) as u8;
    vp8x[9] = ((h_minus_1 >> 16) & 0xFF) as u8;

    let riff_size = (4 + 8 + vp8x.len() + extra_chunks.len()) as u32;
    let mut out = Vec::with_capacity(8 + riff_size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(b"VP8X");
    out.extend_from_slice(&(vp8x.len() as u32).to_le_bytes());
    out.extend_from_slice(&vp8x);
    out.extend_from_slice(extra_chunks);
    out
}

// ---- Grammar-based SVG generator ----

fn gen_svg(rng: &mut Rng) -> String {
    const COLORS: &[&str] = &[
        "#ff0000", "#00cc44", "#2266ff", "#ffaa00", "#8833cc", "#111111", "#ffffff",
    ];
    const OPACITIES: &[&str] = &["0.15", "0.35", "0.5", "0.75", "1.0"];

    let vw = rng.range_u32(8, 256);
    let vh = rng.range_u32(8, 256);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 {vw} {vh}">"#
    );

    let has_defs = rng.bool();
    if has_defs {
        let c0 = *rng.choose(COLORS);
        let c1 = *rng.choose(COLORS);
        let o0 = *rng.choose(OPACITIES);
        let o1 = *rng.choose(OPACITIES);
        let _ = write!(
            svg,
            r##"<defs>
                <linearGradient id="lg0" x1="0%" y1="0%" x2="100%" y2="100%">
                    <stop offset="0%" stop-color="{c0}" stop-opacity="{o0}"/>
                    <stop offset="100%" stop-color="{c1}" stop-opacity="{o1}"/>
                </linearGradient>
                <clipPath id="cp0"><rect x="1" y="1" width="{cw}" height="{ch}"/></clipPath>
                <filter id="fl0"><feGaussianBlur stdDeviation="1.0"/></filter>
                <g id="sym0"><circle cx="6" cy="6" r="4" fill="{c0}" fill-opacity="{o0}"/></g>
            </defs>"##,
            cw = vw.saturating_sub(2).max(1),
            ch = vh.saturating_sub(2).max(1),
        );
    }

    let depth = rng.range_usize(0, 6);
    for d in 0..depth {
        let op = *rng.choose(OPACITIES);
        let tx = rng.range_u32(0, 8);
        let ty = rng.range_u32(0, 8);
        let rot = rng.range_u32(0, 90);
        let extra = if has_defs && d == 0 {
            if rng.bool() {
                r#" clip-path="url(#cp0)""#
            } else {
                r#" filter="url(#fl0)""#
            }
        } else {
            ""
        };
        let _ = write!(
            svg,
            r#"<g opacity="{op}" transform="translate({tx},{ty}) rotate({rot})"{extra}>"#
        );
    }

    let shapes = rng.range_usize(1, 6);
    for _ in 0..shapes {
        let fill = if has_defs && rng.bool() {
            "url(#lg0)"
        } else {
            *rng.choose(COLORS)
        };
        let stroke = *rng.choose(COLORS);
        let op = *rng.choose(OPACITIES);
        match rng.next_u32() % 5 {
            0 => {
                let x = rng.range_u32(0, vw / 2);
                let y = rng.range_u32(0, vh / 2);
                let w = rng.range_u32(1, (vw / 2).max(1));
                let h = rng.range_u32(1, (vh / 2).max(1));
                let _ = write!(
                    svg,
                    r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2" fill="{fill}" opacity="{op}"/>"#
                );
            }
            1 => {
                let cx = rng.range_u32(1, vw);
                let cy = rng.range_u32(1, vh);
                let r = rng.range_u32(1, (vw.min(vh) / 2).max(1));
                let _ = write!(
                    svg,
                    r#"<circle cx="{cx}" cy="{cy}" r="{r}" fill="{fill}" fill-opacity="{op}" stroke="{stroke}" stroke-width="1.5"/>"#
                );
            }
            2 => {
                let x0 = rng.range_u32(0, vw);
                let y0 = rng.range_u32(0, vh);
                let x1 = rng.range_u32(0, vw);
                let y1 = rng.range_u32(0, vh);
                let x2 = rng.range_u32(0, vw);
                let y2 = rng.range_u32(0, vh);
                let _ = write!(
                    svg,
                    r#"<path d="M{x0} {y0} Q{x1} {y1} {x2} {y2} L{x0} {y2} Z" fill="{fill}" opacity="{op}" stroke="{stroke}" stroke-opacity="0.5"/>"#
                );
            }
            3 if has_defs => {
                let x = rng.range_u32(0, vw / 2);
                let y = rng.range_u32(0, vh / 2);
                if rng.bool() {
                    let _ = write!(
                        svg,
                        r##"<use href="#sym0" x="{x}" y="{y}" opacity="{op}"/>"##
                    );
                } else {
                    let _ = write!(
                        svg,
                        r##"<use xlink:href="#sym0" x="{x}" y="{y}" opacity="{op}"/>"##
                    );
                }
            }
            _ => {
                // External/data href must be safely ignored by Icon's href resolver.
                let href = if rng.bool() {
                    "file:///etc/passwd"
                } else {
                    "data:image/png;base64,iVBORw0KGgo="
                };
                let _ = write!(svg, r#"<image href="{href}" width="8" height="8"/>"#);
            }
        }
    }

    for _ in 0..depth {
        svg.push_str("</g>");
    }
    svg.push_str("</svg>");
    svg
}

// ---- Shared invariant assertions ----

fn assert_premultiplied_rgba(rgba: &[u8], width: u32, height: u32, context: &str) {
    assert_eq!(
        rgba.len(),
        (width as usize) * (height as usize) * 4,
        "{context}: RGBA length mismatch for {width}x{height}"
    );
    for (idx, px) in rgba.chunks_exact(4).enumerate() {
        let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
        assert!(
            r <= a && g <= a && b <= a,
            "{context}: non-premultiplied pixel #{idx}: rgba=({r}, {g}, {b}, {a})"
        );
    }
}

fn assert_valid_icon(icon: &Icon, raster_w: u32, raster_h: u32, context: &str) {
    let (vw, vh) = icon.view_size();
    assert!(
        vw.is_finite()
            && vh.is_finite()
            && (MIN_VIEWBOX_SIDE..=MAX_VIEWBOX_SIDE).contains(&vw)
            && (MIN_VIEWBOX_SIDE..=MAX_VIEWBOX_SIDE).contains(&vh),
        "{context}: view_size ({vw}, {vh}) out of bounds"
    );
    let bmp = icon
        .rasterize(raster_w, raster_h)
        .unwrap_or_else(|| panic!("{context}: rasterize({raster_w}, {raster_h}) returned None"));
    assert_eq!(bmp.width, raster_w, "{context}: raster width mismatch");
    assert_eq!(bmp.height, raster_h, "{context}: raster height mismatch");
    assert!(!bmp.bgra, "{context}: expected RGBA8 icon bitmap");
    assert_premultiplied_rgba(&bmp.rgba, bmp.width, bmp.height, context);
}

fn decode_via_runtime(
    bytes: Vec<u8>,
    box_size: Option<(f32, f32)>,
) -> (PictureState, Option<Arc<ImageData>>, bool) {
    struct App {
        pic: Picture,
        box_size: Option<(f32, f32)>,
    }

    let pic = Picture::from_bytes(bytes);
    let mut rt = Runtime::new(
        App {
            pic: pic.clone(),
            box_size,
        },
        |s: &App, _: &Cx| {
            let mut img = weft_core::image(&s.pic).key("prop-img");
            if let Some((w, h)) = s.box_size {
                img = img.size(w, h);
            }
            col().child(img)
        },
        (256.0, 256.0),
        1.0,
        false,
    );
    assert!(
        rt.wait_for_pictures(Duration::from_secs(10)),
        "picture decode did not settle within timeout"
    );
    let state = rt.picture_state(&pic);
    let animating = rt.is_animating();
    let drawn = rt.frame().cmds.iter().find_map(|cmd| match cmd {
        Cmd::Image { image, .. } => Some(Arc::clone(image)),
        _ => None,
    });
    (state, drawn, animating)
}

// ---- Tests ----

#[test]
fn compressed_size_cap_is_strictly_enforced() {
    // Allocate once outside any tight loop to keep debug test runtime well under 2 seconds.
    let mut oversized = vec![0u8; MAX_COMPRESSED_BYTES + 1];
    let magics: &[(&str, &[u8])] = &[
        ("png", b"\x89PNG\r\n\x1a\n"),
        ("jpeg", &[0xFF, 0xD8, 0xFF, 0xE0]),
        ("gif", b"GIF89a"),
        ("webp", b"RIFF\x00\x00\x00\x00WEBP"),
        ("heic", b"\x00\x00\x00\x18ftypheic"),
    ];
    for &(label, magic) in magics {
        oversized[..magic.len()].copy_from_slice(magic);
        let res = Picture::validate_bytes(&oversized);
        assert!(
            res.is_err(),
            "{label}: payload of MAX_COMPRESSED_BYTES + 1 must be rejected"
        );
    }
}

#[test]
fn png_property_valid_bounds_and_mutations() {
    let mut rng = Rng::new(0x504E_4750_524F_5001);
    let colors = [
        PngColor::Gray,
        PngColor::Rgb,
        PngColor::GrayAlpha,
        PngColor::Rgba,
    ];
    let mut seeds = Vec::new();

    // 60 valid generated PNGs across all 4 color types, filters, and 1..=32 dimensions.
    for i in 0..60usize {
        let w = rng.range_u32(1, 32);
        let h = rng.range_u32(1, 32);
        let color = colors[i % colors.len()];
        let len = (w as usize) * (h as usize) * color.bpp();
        let mut pixels = Vec::with_capacity(len);
        for _ in 0..len {
            pixels.push(rng.next_u8());
        }
        let png = build_png(w, h, color, &pixels, !i.is_multiple_of(2));
        let got = Picture::validate_bytes(&png)
            .unwrap_or_else(|e| panic!("valid generated PNG #{i} ({w}x{h}) failed: {e}"));
        assert_eq!(got, (w, h));
        if seeds.len() < 12 {
            seeds.push(png);
        }
    }

    // Strict dimension, pixel-count, and truncated-IDAT rejections.
    let bad_dims: &[(u32, u32)] = &[
        (0, 16),
        (16, 0),
        (MAX_DIMENSION + 1, 1),
        (1, MAX_DIMENSION + 1),
        (20_000, 20_000), // <= MAX_DIMENSION per side, 400M > MAX_PIXELS
        (10_001, 10_000), // 100,010,000 > MAX_PIXELS
        (u32::MAX, 1),
    ];
    for &(w, h) in bad_dims {
        let png = build_png_header_only(w, h, PngColor::Rgba as u8);
        assert!(
            Picture::validate_bytes(&png).is_err(),
            "PNG {w}x{h} (max_dim={MAX_DIMENSION}, max_px={MAX_PIXELS}) must be rejected"
        );
    }

    // Truncated IDAT at various prefix cuts must fail without panicking.
    let sample = &seeds[0];
    for cut in [8, 16, 33, 40, sample.len() - 16, sample.len() - 4] {
        let _ = Picture::validate_bytes(&sample[..cut.min(sample.len())]);
    }

    // 100 mutated PNG inputs: zero panics, valid returned dims strictly within bounds.
    for i in 0..100usize {
        let mutated = rng.mutate_bytes(&seeds[i % seeds.len()], 8192);
        if let Ok((w, h)) = Picture::validate_bytes(&mutated) {
            assert!((1..=MAX_DIMENSION).contains(&w));
            assert!((1..=MAX_DIMENSION).contains(&h));
            assert!(u64::from(w) * u64::from(h) <= MAX_PIXELS);
        }
    }
}

#[test]
fn jpeg_property_valid_exif_bounds_and_mutations() {
    let mut rng = Rng::new(0x4A50_4547_5052_4F02);
    let mut seeds = Vec::new();

    // 48 valid JPEGs covering all 8 EXIF orientations (both MM & II) and 1/3 components.
    for i in 0..48usize {
        let w = rng.range_u32(1, 32) as u16;
        let h = rng.range_u32(1, 32) as u16;
        let components = if i.is_multiple_of(4) { 1 } else { 3 };
        let orientation = ((i % 8) + 1) as u16;
        let big_endian = (i / 8).is_multiple_of(2);
        let exif = if i.is_multiple_of(9) {
            None
        } else {
            Some((orientation, big_endian))
        };
        let jpg = build_jpeg(w, h, components, exif, &mut rng);
        let expected = match exif {
            Some((o, _)) if o >= 5 => (u32::from(h), u32::from(w)),
            _ => (u32::from(w), u32::from(h)),
        };
        let got = Picture::validate_bytes(&jpg).unwrap_or_else(|e| {
            panic!("valid JPEG #{i} ({w}x{h}, c={components}, exif={exif:?}) failed: {e}")
        });
        assert_eq!(got, expected);
        if seeds.len() < 12 {
            seeds.push(jpg);
        }
    }

    // Strict SOF dimension, pixel-count, and progressive scan count rejections.
    let bad_cases: &[(u16, u16, usize)] = &[
        (0, 16, 0),
        (16, 0, 0),
        ((MAX_DIMENSION + 1) as u16, 1, 0),
        (1, (MAX_DIMENSION + 1) as u16, 0),
        (20_000, 20_000, 0),
        (16, 16, MAX_JPEG_SCANS + 6),
    ];
    for &(w, h, scans) in bad_cases {
        let jpg = build_jpeg_sof_bomb(w, h, scans);
        assert!(
            Picture::validate_bytes(&jpg).is_err(),
            "JPEG bomb ({w}x{h}, scans={scans}) must be rejected"
        );
    }

    // 100 mutated JPEG inputs: zero panics, valid returned dims strictly within bounds.
    for i in 0..100usize {
        let mutated = rng.mutate_bytes(&seeds[i % seeds.len()], 8192);
        if let Ok((w, h)) = Picture::validate_bytes(&mutated) {
            assert!((1..=MAX_DIMENSION).contains(&w));
            assert!((1..=MAX_DIMENSION).contains(&h));
            assert!(u64::from(w) * u64::from(h) <= MAX_PIXELS);
        }
    }
}

#[test]
fn gif_property_valid_bounds_frame_cap_and_mutations() {
    let mut rng = Rng::new(0x4749_4638_3961_0003);
    let mut seeds = Vec::new();

    // 40 valid GIF89a fixtures (single and multi-frame, transparency, disposal modes).
    for i in 0..40usize {
        let w = rng.range_u32(1, 24) as u16;
        let h = rng.range_u32(1, 24) as u16;
        let n_frames = rng.range_usize(1, 4);
        let mut frames = Vec::with_capacity(n_frames);
        for f in 0..n_frames {
            let mut pixels = Vec::with_capacity(usize::from(w) * usize::from(h));
            for _ in 0..(usize::from(w) * usize::from(h)) {
                pixels.push((rng.next_u8()) & 0x0F);
            }
            frames.push(GifFrameSpec {
                left: 0,
                top: 0,
                width: w,
                height: h,
                delay: 5 + (f as u16) * 2,
                disposal: (f % 4) as u8,
                transparent: if (i + f).is_multiple_of(2) {
                    Some(0)
                } else {
                    None
                },
                pixels,
            });
        }
        let loop_count = if n_frames > 1 { Some(0) } else { None };
        let gif = build_gif(w, h, &frames, loop_count);
        let got = Picture::validate_bytes(&gif)
            .unwrap_or_else(|e| panic!("valid GIF #{i} ({w}x{h}, {n_frames}f) failed: {e}"));
        assert_eq!(got, (u32::from(w), u32::from(h)));
        if seeds.len() < 12 {
            seeds.push(gif);
        }
    }

    // Strict logical-screen dimension & pixel-count rejections.
    for &(w, h) in &[
        (0u16, 16u16),
        (16, 0),
        ((MAX_DIMENSION + 1) as u16, 1),
        (1, (MAX_DIMENSION + 1) as u16),
        (20_000, 20_000),
    ] {
        let mut bad = b"GIF89a".to_vec();
        bad.extend_from_slice(&w.to_le_bytes());
        bad.extend_from_slice(&h.to_le_bytes());
        bad.extend_from_slice(&[0x00, 0x00, 0x00, 0x3B]);
        assert!(
            Picture::validate_bytes(&bad).is_err(),
            "GIF {w}x{h} must be rejected"
        );
    }

    // Frame count cap (> MAX_FRAMES = 512): decodes safely and degrades to a single still frame.
    let over_frames: Vec<GifFrameSpec> = (0..=MAX_FRAMES)
        .map(|idx| GifFrameSpec {
            left: 0,
            top: 0,
            width: 1,
            height: 1,
            delay: 4,
            disposal: 1,
            transparent: None,
            pixels: vec![(idx % 4) as u8],
        })
        .collect();
    let gif_over = build_gif(1, 1, &over_frames, Some(0));
    assert_eq!(Picture::validate_bytes(&gif_over), Ok((1, 1)));
    let (state, drawn, animating) = decode_via_runtime(gif_over, Some((16.0, 16.0)));
    assert_eq!(
        state,
        PictureState::Ready {
            width: 1,
            height: 1
        }
    );
    assert!(
        !animating,
        "GIF with {} (> {MAX_FRAMES}) frames must degrade to non-animated first frame",
        MAX_FRAMES + 1
    );
    let img = drawn.expect("degraded GIF still draws its first frame");
    assert_premultiplied_rgba(&img.rgba, img.width, img.height, "degraded-513-frame-gif");

    // 100 mutated GIF inputs: zero panics, valid returned dims strictly within bounds.
    for i in 0..100usize {
        let mutated = rng.mutate_bytes(&seeds[i % seeds.len()], 8192);
        if let Ok((w, h)) = Picture::validate_bytes(&mutated) {
            assert!((1..=MAX_DIMENSION).contains(&w));
            assert!((1..=MAX_DIMENSION).contains(&h));
            assert!(u64::from(w) * u64::from(h) <= MAX_PIXELS);
        }
    }
}

#[test]
fn webp_heic_and_unknown_property_valid_bounds_and_mutations() {
    let mut rng = Rng::new(0x5745_4250_5052_4F04);
    let mut seeds = Vec::new();

    // 40 valid VP8L lossless WebP images (opaque & semi-transparent, 1..=32).
    for i in 0..40usize {
        let w = rng.range_u32(1, 32);
        let h = rng.range_u32(1, 32);
        let alpha_flag = !i.is_multiple_of(3);
        let a = if alpha_flag { rng.next_u8() } else { 255 };
        let rgba = [rng.next_u8(), rng.next_u8(), rng.next_u8(), a];
        let webp = build_webp_vp8l(w, h, rgba, alpha_flag);
        let got = Picture::validate_bytes(&webp).unwrap_or_else(|e| {
            panic!("valid VP8L WebP #{i} ({w}x{h}, alpha={alpha_flag}) failed: {e}")
        });
        assert_eq!(got, (w, h));
        if seeds.len() < 12 {
            seeds.push(webp);
        }
    }

    // VP8X extreme dimensions and truncated ANIM chunks must be cleanly rejected.
    let anim_chunk = [
        b'A', b'N', b'I', b'M', 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, b'A', b'N', b'M', b'F', 16, 0, 0, 0,
    ];
    let bad_webps = [
        build_webp_vp8x(MAX_DIMENSION + 1, 1, 0, &[]),
        build_webp_vp8x(1, MAX_DIMENSION + 1, 0, &[]),
        build_webp_vp8x(20_000, 20_000, 0, &[]),
        build_webp_vp8x(100_000, 100_000, 0x02, &anim_chunk),
        build_webp_vp8x(16, 16, 0x02, &anim_chunk), // truncated ANMF
    ];
    for (idx, bad) in bad_webps.iter().enumerate() {
        assert!(
            Picture::validate_bytes(bad).is_err(),
            "malformed/oversized WebP #{idx} must be rejected"
        );
    }

    // 100 mutated WebP inputs: zero panics, valid dims strictly within bounds.
    for i in 0..100usize {
        let mutated = rng.mutate_bytes(&seeds[i % seeds.len()], 8192);
        if let Ok((w, h)) = Picture::validate_bytes(&mutated) {
            assert!((1..=MAX_DIMENSION).contains(&w));
            assert!((1..=MAX_DIMENSION).contains(&h));
            assert!(u64::from(w) * u64::from(h) <= MAX_PIXELS);
        }
    }

    // 32 mutated HEIC containers and 32 arbitrary random buffers: zero panics.
    let heic_seed = b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00mif1heic\x00\x00\x00\x08meta";
    for _ in 0..32 {
        let mutated = rng.mutate_bytes(heic_seed, 1024);
        let _ = Picture::validate_bytes(&mutated);
    }
    for _ in 0..32 {
        let len = rng.range_usize(0, 256);
        let raw: Vec<u8> = (0..len).map(|_| rng.next_u8()).collect();
        let _ = Picture::validate_bytes(&raw);
    }
}

#[test]
fn svg_property_grammar_bounds_bombs_and_mutations() {
    let mut rng = Rng::new(0x5356_4750_524F_5005);
    let mut seeds = Vec::new();

    // 100 valid grammar-generated SVGs: parse, finite view_size, rasterize with strict premult alpha.
    for i in 0..100usize {
        let svg = gen_svg(&mut rng);
        let icon = Icon::from_svg("gen", &svg)
            .unwrap_or_else(|e| panic!("grammar SVG #{i} failed to parse: {e}\n{svg}"));
        let rw = rng.range_u32(8, 32);
        let rh = rng.range_u32(8, 32);
        assert_valid_icon(&icon, rw, rh, &format!("grammar-svg-{i}"));
        if seeds.len() < 16 {
            seeds.push(svg);
        }
    }

    // Rasterize size bounds: 0 and > MAX_RASTER must return None cleanly.
    let ok_icon = Icon::from_svg("bounds", &seeds[0]).expect("seed icon valid");
    assert!(ok_icon.rasterize(0, 16).is_none());
    assert!(ok_icon.rasterize(16, 0).is_none());
    assert!(ok_icon.rasterize(MAX_RASTER + 1, 16).is_none());
    assert!(ok_icon.rasterize(16, MAX_RASTER + 1).is_none());

    // Source byte length boundary: MAX_SOURCE + 1 rejected.
    let prefix = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><!--"#;
    let suffix = r#"--><rect width="12" height="12" fill="black"/></svg>"#;
    let pad_over = MAX_SOURCE + 1 - prefix.len() - suffix.len();
    let over_svg = format!("{prefix}{}{suffix}", "a".repeat(pad_over));
    assert_eq!(over_svg.len(), MAX_SOURCE + 1);
    assert!(Icon::from_svg("over-source", &over_svg).is_err());

    // Exact MAX_SOURCE boundary still parses cleanly.
    let exact_svg = format!("{prefix}{}{suffix}", "a".repeat(pad_over - 1));
    assert_eq!(exact_svg.len(), MAX_SOURCE);
    let exact_icon = Icon::from_svg("exact-source", &exact_svg).expect("exact MAX_SOURCE allowed");
    assert_valid_icon(&exact_icon, 16, 16, "exact-max-source-svg");

    // Nesting depth > MAX_NESTING rejected (`<svg>` is level 1, so MAX_NESTING `<g>`s = 49 > 48).
    let deep_svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{}{}</svg>"#,
        "<g>".repeat(MAX_NESTING),
        "</g>".repeat(MAX_NESTING)
    );
    assert!(Icon::from_svg("too-deep", &deep_svg).is_err());

    // > MAX_USE_ELEMENTS (`257` `<use>` elements) rejected for both default and prefixed tags.
    let mut too_many_uses = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><rect id="r" width="1" height="1"/></defs>"##,
    );
    for _ in 0..=MAX_USE_ELEMENTS {
        too_many_uses.push_str(r##"<use href="#r"/>"##);
    }
    too_many_uses.push_str("</svg>");
    assert!(Icon::from_svg("too-many-uses", &too_many_uses).is_err());

    let mut too_many_prefixed_uses = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:s="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><rect id="r" width="1" height="1"/></defs>"##,
    );
    for _ in 0..=MAX_USE_ELEMENTS {
        too_many_prefixed_uses.push_str(r##"<s:use href="#r"/>"##);
    }
    too_many_prefixed_uses.push_str("</svg>");
    assert!(Icon::from_svg("too-many-prefixed-uses", &too_many_prefixed_uses).is_err());

    // Billion-laughs `<use>` expansion (> MAX_TREE_NODES = 4,096) rejected quickly.
    let mut bomb =
        String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs>"##);
    bomb.push_str(r##"<rect id="n0" width="1" height="1"/>"##);
    for level in 1..=13 {
        let _ = write!(
            bomb,
            r##"<g id="n{level}"><use href="#n{prev}"/><use href="#n{prev}"/></g>"##,
            prev = level - 1
        );
    }
    bomb.push_str(r##"</defs><use href="#n13"/></svg>"##);
    let t0 = Instant::now();
    assert!(
        Icon::from_svg("use-expansion", &bomb).is_err(),
        "2^13 = 8192 (> {MAX_TREE_NODES}) expanded nodes must be rejected"
    );
    assert!(
        t0.elapsed() < Duration::from_millis(200),
        "exponential <use> bomb must reject before tree expansion"
    );

    // Cyclic `<use>`, XML entity bombs, and invalid/extreme dimensions rejected.
    let bad_svgs = [
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g></defs><use href="#a"/></svg>"##,
        r#"<!DOCTYPE svg [<!ENTITY x "boom">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="1" height="1"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="24"><rect width="1" height="1"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="0"><rect width="1" height="1"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16385 24"><rect width="1" height="1"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1e-6 1e-6"><rect width="1" height="1"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="99999" height="99999"><rect width="1" height="1"/></svg>"#,
    ];
    for (idx, bad) in bad_svgs.iter().enumerate() {
        assert!(
            Icon::from_svg("bad", bad).is_err(),
            "adversarial SVG #{idx} must be rejected"
        );
    }

    // Zero-dimension viewBox without width/height either rejects or falls back to a safe finite size.
    if let Ok(fallback) = Icon::from_svg(
        "zero-vb",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 0 24"><rect width="1" height="1"/></svg>"#,
    ) {
        assert_valid_icon(&fallback, 16, 16, "zero-viewbox-fallback");
    }

    // 120 mutated SVGs: zero panics, and any surviving parse obeys view_size + premult alpha.
    for i in 0..120usize {
        let mutated = rng.mutate_bytes(seeds[i % seeds.len()].as_bytes(), 8192);
        let text = String::from_utf8_lossy(&mutated);
        if let Ok(icon) = Icon::from_svg("mut", &text) {
            assert_valid_icon(&icon, 16, 16, &format!("mutated-svg-{i}"));
        }
    }
}

#[test]
fn runtime_decoded_images_preserve_strict_premultiplied_alpha() {
    // 1. Semi-transparent RGBA PNGs (including extreme alpha 0, 1, 127, 128, 254, 255) at full
    //    size and downsampled mip size (32x32 drawn in an 8x8 box).
    let mut rgba_32 = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32u32 {
        for x in 0..32u32 {
            let a = match (x + y) % 6 {
                0 => 0,
                1 => 1,
                2 => 64,
                3 => 127,
                4 => 128,
                _ => 254,
            };
            rgba_32.extend_from_slice(&[255, ((x * 8) & 0xFF) as u8, ((y * 8) & 0xFF) as u8, a]);
        }
    }
    let png_rgba = build_png(32, 32, PngColor::Rgba, &rgba_32, false);
    for (label, box_size) in [
        ("png-rgba-full", Some((32.0, 32.0))),
        ("png-rgba-mip-8x8", Some((8.0, 8.0))),
    ] {
        let (state, drawn, _) = decode_via_runtime(png_rgba.clone(), box_size);
        assert_eq!(
            state,
            PictureState::Ready {
                width: 32,
                height: 32
            },
            "{label}: expected Ready"
        );
        let img = drawn.unwrap_or_else(|| panic!("{label}: expected Cmd::Image"));
        assert!(!img.bgra, "{label}: expected RGBA8");
        assert_premultiplied_rgba(&img.rgba, img.width, img.height, label);
    }

    // 2. Semi-transparent GrayscaleAlpha PNG (Sub filter).
    let mut ga_16 = Vec::with_capacity(16 * 16 * 2);
    for i in 0..(16 * 16) {
        ga_16.push(250);
        ga_16.push(((i * 13) % 256) as u8);
    }
    let png_ga = build_png(16, 16, PngColor::GrayAlpha, &ga_16, true);
    let (state, drawn, _) = decode_via_runtime(png_ga, Some((16.0, 16.0)));
    assert_eq!(
        state,
        PictureState::Ready {
            width: 16,
            height: 16
        }
    );
    let img = drawn.expect("png-ga: expected Cmd::Image");
    assert_premultiplied_rgba(&img.rgba, img.width, img.height, "png-gray-alpha");

    // 3. Multi-frame GIF with transparent index and Background disposal.
    let gif = build_gif(
        8,
        8,
        &[
            GifFrameSpec {
                left: 0,
                top: 0,
                width: 8,
                height: 8,
                delay: 10,
                disposal: 2,
                transparent: Some(0),
                pixels: (0..64).map(|i| (i % 4) as u8).collect(),
            },
            GifFrameSpec {
                left: 2,
                top: 2,
                width: 4,
                height: 4,
                delay: 10,
                disposal: 1,
                transparent: Some(0),
                pixels: vec![1, 0, 2, 0, 3, 0, 1, 2, 0, 3, 1, 0, 2, 2, 0, 1],
            },
        ],
        Some(0),
    );
    let (state, drawn, animating) = decode_via_runtime(gif, Some((8.0, 8.0)));
    assert_eq!(
        state,
        PictureState::Ready {
            width: 8,
            height: 8
        }
    );
    assert!(animating, "valid 2-frame looping GIF must animate");
    let img = drawn.expect("gif: expected Cmd::Image");
    assert_premultiplied_rgba(&img.rgba, img.width, img.height, "gif-transparent");

    // 4. Semi-transparent VP8L WebP decoded through Runtime.
    let webp = build_webp_vp8l(12, 10, [255, 180, 90, 100], true);
    let (state, drawn, _) = decode_via_runtime(webp, Some((12.0, 10.0)));
    assert_eq!(
        state,
        PictureState::Ready {
            width: 12,
            height: 10
        }
    );
    let img = drawn.expect("webp-vp8l: expected Cmd::Image");
    assert_premultiplied_rgba(&img.rgba, img.width, img.height, "webp-vp8l-alpha");
    // Confirm the RGB channels were actually premultiplied down from (255, 180, 90) at alpha=100.
    let px = &img.rgba[0..4];
    assert_eq!(px[3], 100);
    assert_eq!(px[0], 100);
}

/// A number in a path is as large as its author likes. What is drawn far outside the view is an
/// error when the icon is made; what is let through is drawn with no panic at any size.
#[test]
fn an_svg_with_huge_coordinates_is_refused_or_drawn() {
    let svg = |side: f32, body: &str| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}">{body}</svg>"#
        )
    };
    // Found by the fuzz target `svg`.
    let crash = r#"<path d="M16.5 4.37.018-1111111110-.19-507"/>"#;
    assert!(Icon::from_svg("far", &svg(24.0, crash)).is_err());
    let clipped = r##"<clipPath id="c"><path d="M0 0L9e8 9e8L0 5z"/></clipPath>
        <rect width="24" height="24" clip-path="url(#c)"/>"##;
    assert!(Icon::from_svg("far", &svg(24.0, clipped)).is_err());
    // A tile is a picture of its own, and is drawn at the scale of what it fills.
    let tiled = |side: &str, outer: &str| {
        svg(
            24.0,
            &format!(
                r##"<pattern id="p" width="{side}" height="{side}" patternUnits="userSpaceOnUse">
                <rect width="2" height="2"/></pattern>
                <g transform="scale({outer})"><path d="M0 0h1v1h-1z" fill="url(#p)"/></g>"##
            ),
        )
    };
    assert!(Icon::from_svg("tile", &tiled("1e8", "1")).is_err());
    assert!(Icon::from_svg("tile", &tiled("4", "1e3")).is_err());
    let plain = Icon::from_svg("tile", &tiled("4", "20")).expect("a tile of the size of the view");
    assert!(plain.rasterize(MAX_RASTER, MAX_RASTER).is_some());
    // The content of a pattern is fitted to the tile, a scale of 24,000 here.
    let fitted = r#"<pattern id="p" width="1" height="1" viewBox="0 0 .001 .001">
        <path d="M0 0L9e4 9e4 0 5z"/></pattern><rect width="24" height="24" fill="url(#p)"/>"#;
    assert!(Icon::from_svg("fitted", &svg(24.0, fitted)).is_err());
    let inner = r##"<pattern id="q" width="90" height="90" patternUnits="userSpaceOnUse">
        <path d="M0 0h1v1z"/></pattern><pattern id="p" width="1" height="1" viewBox="0 0 .001 .001">
        <path d="M0 0h.001v.001z" fill="url(#q)"/></pattern>
        <rect width="24" height="24" fill="url(#p)"/>"##;
    assert!(Icon::from_svg("fitted", &svg(24.0, inner)).is_err());
    let wide = r#"<pattern id="p" width="1" height="1" viewBox="0 0 200000 200000">
        <path d="M0 0h200000v200000z"/></pattern><rect width="24" height="24" fill="url(#p)"/>"#;
    let wide = Icon::from_svg("fitted", &svg(24.0, wide)).expect("its own units are its business");
    assert!(wide.rasterize(64, 64).is_some());

    // Every mask of a mask holds a picture of the size of the drawing while the next is drawn.
    let masks = |n: usize| {
        let links: String = (0..n)
            .map(|i| {
                let next = if i + 1 < n {
                    format!(r#"mask="url(#m{})""#, i + 1)
                } else {
                    String::new()
                };
                format!(r#"<mask id="m{i}" {next}><path d="M0 0h9v9z" fill="white"/></mask>"#)
            })
            .collect();
        let shape = r##"<rect x="-48" y="-48" width="120" height="120" mask="url(#m0)"/>"##;
        Icon::from_svg("masks", &svg(24.0, &format!("{links}{shape}")))
    };
    assert!(masks(3).is_ok());
    assert!(masks(20).is_err());
    let groups = |n: usize| {
        let body = r#"<path d="M0 0h9v9z"/><path d="M0 0h5v9z"/>"#;
        let (open, close) = (r#"<g opacity=".9">"#.repeat(n), "</g>".repeat(n));
        Icon::from_svg("groups", &svg(24.0, &format!("{open}{body}{close}")))
    };
    assert!(groups(8).is_ok());
    assert!(groups(40).is_err());

    // An arc is cut into pieces by its radius, before anything is known of where it is drawn.
    let began = Instant::now();
    for shape in [
        r#"<path d="M1 1a4.5 4.5 0 0 1-6-199999999999999999999999999999999999999969 1.5v3z"/>"#,
        r#"<path d="M1 1A2e&#51;6 1 0 0 1 9 9z"/>"#,
        r#"<circle r="1e+37" cx="4" cy="4"/>"#,
        r#"<rect width="3E36" height="3E36" rx="1E36"/>"#,
        r#"<svg viewBox="0 0 1e37 1e37"><ellipse rx="50%" ry="50%"/></svg>"#,
        r#"<g font-size="1e38"><circle r="1em"/></g>"#,
        r#"<g style="&#102;ont-size:1e9em"><g font-size="1e9em"><circle r="1em"/></g></g>"#,
    ] {
        assert!(Icon::from_svg("arc", &svg(24.0, shape)).is_err(), "{shape}");
    }
    assert!(began.elapsed() < Duration::from_secs(1));
    let whole = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"
        viewBox="0 0 1e37 1e37"><ellipse rx="50%" ry="50%"/></svg>"#;
    assert!(Icon::from_svg("arc", whole).is_err());
    let (open, close) = (
        r#"<svg width="1e9%" height="1e9%">"#.repeat(5),
        "</svg>".repeat(5),
    );
    let nested = format!(r#"{open}<ellipse rx="50%" ry="50%"/>{close}"#);
    assert!(Icon::from_svg("arc", &svg(24.0, &nested)).is_err());
    // Percentages go by the size of the `<svg>` they are in, and that by a font size: of one inside
    // another, and of the outermost when it has no view of its own.
    let sized = r#"font-size="1e9" width="1em" height="1em""#;
    let round = r#"<ellipse rx="50%" ry="50%"/>"#;
    let inside = svg(24.0, &format!("<svg {sized}>{round}</svg>"));
    let xmlns = r#"xmlns="http://www.w3.org/2000/svg""#;
    for source in [
        inside,
        format!("<svg {xmlns} {sized}>{round}</svg>"),
        format!(r#"<svg {xmlns} {sized} viewBox="0,,0 24 24">{round}</svg>"#),
        svg(
            24.0,
            &format!(
                r##"<symbol id="s" viewBox="0 0 1e9 1e9">{round}</symbol><use href="#s" width="200%"/>"##
            ),
        ),
    ] {
        let why = Icon::from_svg("arc", &source)
            .expect_err(&source)
            .to_string();
        assert!(why.contains("relative"), "{why}: {source}");
    }
    // A comment in the document type could hide all that follows from the checks.
    let hidden = format!(
        r#"<!DOCTYPE svg [<!-- ' -->]>{}"#,
        svg(24.0, r#"<ellipse rx="1e37" ry="1e37"/>"#)
    );
    assert!(Icon::from_svg("doctype", &hidden).is_err());
    let typed = format!(
        r#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">{}"#,
        svg(24.0, r#"<circle r="50%"/>"#)
    );
    assert!(Icon::from_svg("doctype", &typed).is_ok());
    // Radii too small to join the ends are made larger: to 5e22 in the first two.
    for d in [
        "M0 0a1e9 2e-5 0 0 1 0 1e9",
        "M0 0h5v5zm1 1A1e9 2e-5 0 01.5 9e8",
        "M9e8 0H-9e8V5a1 .1 0 0 0 1e9 1",
    ] {
        let clip = format!(
            r##"<defs><clipPath id="c" clipPathUnits="objectBoundingBox"><path d="{d}"/></clipPath>
            </defs><rect width="1" height="1" clip-path="url(#c)"/>"##
        );
        let why = Icon::from_svg("small", &svg(24.0, &clip)).expect_err(d);
        assert!(why.to_string().contains("radius"), "{why}: {d}");
    }
    for plain in [
        r#"<path d="M2 2a1 1 0 011 1a1 1 0 0 0 1-1a.1.1 0 0 1 9 0A0 0 0 0 1 9 9a8 8 0 01-8 8z"/>"#,
        r#"<symbol id="s" viewBox="0 0 9 9"/><radialGradient id="g" cx="50%" cy="50%" r="50%"><stop
            stop-color="red"/></radialGradient><path d="M0 0h24v24z&#xA;" fill="url(#g)"/>"#,
    ] {
        Icon::from_svg("plain", &svg(24.0, plain)).expect(plain);
    }
    let glow = r#"<filter id="f" x="-100%" y="-100%" width="300%" height="300%">
        <feGaussianBlur stdDeviation="2"/></filter><circle r="9" filter="url(#f)"/>"#;
    assert!(Icon::from_svg("glow", &svg(24.0, glow)).is_ok());
    let back = r#"<rect x="-50%" y="-50%" width="200%" height="200%" rx="50%"/>"#;
    assert!(Icon::from_svg("back", &svg(24.0, back)).is_ok());
    let em = r#"<rect width="2em" height="1.5em" rx=".1e1"/>"#;
    assert!(Icon::from_svg("em", &svg(24.0, em)).is_ok());
    let sized = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" font-size="16"
        viewBox="0 0 24 24"><rect width="9" height="9"/></svg>"#;
    assert!(Icon::from_svg("em", sized).is_ok());
    // A little outside is how icons are drawn.
    let bleeds = r#"<rect x="-240" y="-240" width="480" height="480"/>"#;
    assert!(Icon::from_svg("bleeds", &svg(24.0, bleeds)).is_ok());

    let mut rng = Rng::new(0x5356_4752_4541_4348);
    let mut drawn = 0;
    for i in 0..1_000usize {
        let side = *rng.choose(&[0.01f32, 1.0, 24.0, 512.0, MAX_VIEWBOX_SIDE]);
        let far = side * 2f32.powi(rng.range_u32(0, 40) as i32);
        let mut at = || {
            let unit = rng.range_u32(0, 2_000_000) as f32 / 1_000_000.0 - 1.0;
            unit * if rng.bool() { far } else { side }
        };
        let p: [f32; 8] = std::array::from_fn(|_| at());
        let d = format!(
            "M{} {}C{} {} {} {} {} {}z",
            p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]
        );
        let stroke = ["", r#" fill="none" stroke="red""#][i % 2];
        let source = svg(side, &format!(r#"<path d="{d}"{stroke}/>"#));
        if let Ok(icon) = Icon::from_svg("far", &source) {
            drawn += 1;
            for size in [16, MAX_RASTER] {
                let _ = icon.rasterize(size, size);
            }
        }
    }
    assert!(drawn > 100, "{drawn} of them were let through");
}

/// A few bytes can ask for hours of work, or for gigabytes: each of these held up the thread that
/// drew it, or the one that made it. What ordinary drawings do with the same elements is drawn.
#[test]
fn an_svg_that_takes_too_long_is_refused() {
    let svg = |body: &str| {
        Icon::from_svg(
            "slow",
            &format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>"#),
        )
    };
    let filtered = |region: &str, steps: &str| {
        svg(&format!(
            r##"<filter id="f" {region}>{steps}</filter><path d="M2 2h20v20z" filter="url(#f)"/>"##
        ))
    };
    let squares = |n: usize| r#"<rect width="1" height="1"/>"#.repeat(n);
    let line: String = (0..4_000)
        .map(|i| format!("L{} {}", i % 24, i % 23))
        .collect();
    let arcs = "a1 1 0 0 1 1 1a1 1 0 0 1-1-1".repeat(3_500);
    let dashes: String = (0..1_200)
        .map(|i| format!(r#"<path d="M{} 0L24 {}L0 24L3 3z"/>"#, i % 24, i % 23))
        .collect();
    let patterns: String = (0..12)
        .map(|i| {
            let fill = format!(r#"<rect width="2" height="2" fill="url(#p{})"/>"#, i + 1);
            format!(
                r#"<pattern id="p{i}" width="4" height="4">{}</pattern>"#,
                fill.repeat(20)
            )
        })
        .collect();
    let marker = format!(r#"<marker id="m">{}</marker>"#, squares(1_500));
    let twice = |by: &str| {
        // Every `<g>` has its two shapes filled by the next pattern, which they take from it.
        let links: String = (0..18)
            .map(|i| {
                format!(
                    r#"<g {}><pattern id="p{i}" width="4" height="4">{}</pattern></g>"#,
                    by.replace('#', &format!("#p{}", i + 1)),
                    squares(2)
                )
            })
            .collect();
        svg(&format!(r#"{links}<path d="M0 0h9v9z" fill="url(#p0)"/>"#))
    };
    for (what, made) in [
        (
            "morphology",
            filtered("", r#"<feMorphology radius="9999"/>"#),
        ),
        (
            "octaves",
            filtered(
                "",
                r#"<feTurbulence baseFrequency=".1" numOctaves="2000000000"/>"#,
            ),
        ),
        (
            "blurs",
            filtered("", &r#"<feGaussianBlur stdDeviation="1"/>"#.repeat(2_000)),
        ),
        (
            "large steps",
            filtered(
                r#"x="-200%" y="-200%" width="500%" height="500%""#,
                &"<feFlood/>".repeat(200),
            ),
        ),
        (
            "dashes",
            svg(&format!(
                r#"<g fill="none" stroke="red" stroke-dasharray=".01">{dashes}</g>"#
            )),
        ),
        (
            "patterns",
            svg(&format!(
                r#"{patterns}<path d="M0 0h9v9z" fill="url(#p0)"/>"#
            )),
        ),
        ("taken patterns", twice(r#"fill="url(#)""#)),
        ("styled patterns", twice(r#"style="fill:url( '#' ) red""#)),
        (
            "arcs in uses",
            svg(&format!(
                r##"<defs><path id="a" d="M0 0{arcs}"/></defs>{}"##,
                r##"<use href="#a"/>"##.repeat(255)
            )),
        ),
        (
            "markers",
            svg(&format!(
                r#"{marker}<path marker-mid="url(#m)" d="M0 0{line}"/>"#
            )),
        ),
        (
            "markers of a style sheet",
            svg(&format!(
                r#"<style>g > .a{{marker:url(#m)}}</style>{marker}<g><path class="b a" d="M0 0{line}"/></g>"#
            )),
        ),
        (
            "markers through a use",
            svg(&format!(
                r##"{marker}<defs><path id="a" d="M0 0{line}"/></defs>
                <g marker-mid="url(#m)"><use href="#a"/></g>"##
            )),
        ),
        (
            "clips",
            svg(&format!(
                r#"<clipPath id="c" clipPathUnits="objectBoundingBox">{}</clipPath>{}"#,
                squares(1_000),
                r#"<path d="M0 0h1v1z" clip-path="url(#c)"/>"#.repeat(1_000)
            )),
        ),
        (
            "groups",
            svg(
                &r#"<g opacity=".5"><path d="M0 0h24v24z"/><path d="M0 0h24v24z"/></g>"#
                    .repeat(1_500),
            ),
        ),
    ] {
        assert!(made.is_err(), "{what}");
    }

    let shadow = r#"<feFlood flood-opacity="0" result="b"/><feColorMatrix in="SourceAlpha"/>
        <feOffset dy="1"/><feGaussianBlur stdDeviation="1"/><feBlend in2="b" result="s"/>
        <feBlend in="SourceGraphic" in2="s"/>"#;
    let shadow = filtered("", shadow).expect("a shadow is ordinary");
    assert!(shadow.rasterize(MAX_RASTER, MAX_RASTER).is_some());
    // One that is slow only when it is large is drawn small.
    let thick =
        filtered("", r#"<feMorphology operator="dilate" radius="1"/>"#).expect("an outline");
    assert!(thick.rasterize(64, 64).is_some());
    assert!(thick.rasterize(MAX_RASTER, MAX_RASTER).is_none());
    svg(&format!(
        r##"<style>.l{{fill:none;stroke:#333;marker-end:url(#m)}}.g{{fill:url(#g)}}</style>
        <linearGradient id="g"><stop/><stop offset="1"/></linearGradient>
        <marker id="m"><path d="M0 0h2v2z"/></marker><path class="l" d="M0 0{line}"/>{}"##,
        r#"<path class="g" d="M0 0h9v9z"/>"#.repeat(500)
    ))
    .expect("a chart with an arrow and gradients");
}

/// What a review found to get past the guards: each of these took minutes or gigabytes, or ended in
/// a panic.
#[test]
fn an_svg_written_to_get_past_the_guards_is_refused() {
    let svg = |body: &str| {
        Icon::from_svg(
            "past",
            &format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>"#),
        )
    };
    let again = |n: usize, part: &dyn Fn(usize) -> String| (0..n).map(part).collect::<String>();
    let squares = |n: usize| r#"<rect width="1" height="1"/>"#.repeat(n);
    let steps = |n: usize| "h1v1".repeat(n);
    let sheet = |css: &str, body: &str| format!("<style>{css}</style>{body}");
    let uses = |of: &str, n: usize| {
        let all = format!(r##"<use href="#{of}"/>"##).repeat(n);
        format!(r#"<g id="{of}{n}">{all}</g>"#)
    };
    // `a` copied 1,728 times, which is no reason to refuse it.
    let many = |a: &str| {
        format!(
            "<defs>{a}{}{}</defs>{}",
            uses("a", 12),
            uses("a12", 12),
            uses("a1212", 12)
        )
    };
    svg(&many(r#"<path id="a" d="M0 0h1v1z"/>"#)).expect("copies of a small path");
    let named = |n: usize| again(n, &|i| format!(r#" x:a{i:x}="""#));
    let bodies = [
        (
            "a selector of many parts",
            sheet(
                &format!("q{}{{fill:red}}", " *".repeat(21)),
                &format!("{}{}", "<g>".repeat(45), "</g>".repeat(45)),
            ),
        ),
        (
            "a list of selectors",
            sheet(
                &format!("{}*{{{}}}", "*,".repeat(12_000), "a:b;".repeat(1_900)),
                "",
            ),
        ),
        // Nothing but a `:` is in every declaration.
        (
            "declarations with nothing between them",
            sheet(
                &format!("{}*{{{}}}", "*,".repeat(16_000), "a:b*".repeat(24_000)),
                "",
            ),
        ),
        (
            "declarations of one rule with nothing between them",
            sheet(&format!("*{{{}}}", "a:b*".repeat(32_000)), ""),
        ),
        (
            "rules that are only an `@`",
            sheet(&"@ ".repeat(60_000), ""),
        ),
        (
            "a value of nothing but `#`",
            sheet(&format!("z{{a:{}}}", "#".repeat(120_000)), ""),
        ),
        (
            "a value of numbers with nothing between them",
            sheet(&format!("z{{a:{}}}", "1-1-".repeat(30_000)), ""),
        ),
        (
            "a selector of comments",
            sheet(&format!("a{}{{b:c}}", "/**/".repeat(30_000)), ""),
        ),
        (
            "copies of a style with a mistake in every letter",
            format!(
                r##"<g id="a" style="a:{}/*"/>{}"##,
                "#".repeat(4_000),
                r##"<use href="#a"/>"##.repeat(120)
            ),
        ),
        (
            "a long name held against another",
            sheet(
                &format!("[{}b] * * * * * * *{{x:y}}", "n".repeat(50_000)),
                &format!(
                    r#"<g {}a="">{}{}{}</g>"#,
                    "n".repeat(50_000),
                    "<g>".repeat(19),
                    "<g/>".repeat(4),
                    "</g>".repeat(19)
                ),
            ),
        ),
        (
            "texts looked for in a long file",
            format!(
                r##"<text id="t">{}</text>{}{}"##,
                r##"<tref href="#z"/>"##.repeat(600),
                r##"<use href="#t"/>"##.repeat(29),
                "<?a?>".repeat(21_000)
            ),
        ),
        (
            "copies of attributes of another namespace",
            many(&format!(
                r#"<path id="a" xmlns:x="u"{} d="M0 0h1v1z"/>"#,
                named(8_000)
            )),
        ),
        (
            "copies of fonts past many attributes",
            sheet(
                &format!("g{{{}}}", "font:1px a;".repeat(4_500)),
                &many(&format!(
                    r#"<g id="a" xmlns:x="u"{}><path d="M0 0h1v1z"/></g>"#,
                    named(800)
                )),
            ),
        ),
        (
            "a selector as long as a row of elements",
            sheet(
                &format!("{}*{{fill:red}}", "*+".repeat(30_000)),
                &"<g/>".repeat(15_000),
            ),
        ),
        (
            "one id on many elements",
            format!(
                r#"<g mask="{}"/>{}"#,
                "url(#a)".repeat(100),
                r#"<g id="a"/>"#.repeat(5_000)
            ),
        ),
        (
            "long values for everything",
            sheet(
                &format!("{}*{{width:{}}}", "*,".repeat(9_000), "1 ".repeat(500)),
                &"<g/>".repeat(200),
            ),
        ),
        (
            "a long style attribute",
            format!(
                r#"<path d="M0 0h1v1z" style="{}"/>"#,
                "a:b;".repeat(31_000)
            ),
        ),
        (
            "a bracket in a quoted id",
            again(30, &|i| {
                let inside = format!(r#"<path d="M0 0h9v9z" mask="url('#m{})')"/>"#, i + 1);
                format!(r#"<mask id="m{i})">{}</mask>"#, inside.repeat(2))
            }) + r#"<mask id="m30)"/><path d="M0 0h9v9z" mask="url('#m0)')"/>"#,
        ),
        (
            "a comment in the style sheet",
            sheet(
                &format!(
                    "<!--/*-->{}",
                    again(30, &|i| format!(".a{i}{{mask:url(#m{})}}", i + 1))
                ),
                &(again(30, &|i| {
                    let inside = format!(r#"<path class="a{i}" d="M0 0h9v9z"/>"#);
                    format!(r#"<mask id="m{i}">{}</mask>"#, inside.repeat(2))
                }) + r#"<mask id="m30"/><path d="M0 0h9v9z" mask="url(#m0)"/>"#),
            ),
        ),
        (
            "a space before the bracket",
            again(30, &|i| {
                let inside = format!(r##"<feImage href="#e{}"/>"##, i + 1);
                format!(
                    r#"<filter id="f{i}">{}</filter><path id="e{i}" d="M0 0h9v9z" filter="url (#f{i})"/>"#,
                    inside.repeat(2)
                )
            }) + r#"<path id="e30" d="M0 0h9v9z"/>"#,
        ),
        (
            "a style sheet of another type",
            format!(
                r#"<style type="x">rect{{marker-mid:none}}</style><marker id="m">{}</marker><g marker-mid="url(#m)">{}</g>"#,
                squares(1_000),
                squares(1_000)
            ),
        ),
        (
            "a marker attribute that says none",
            format!(
                r#"<marker id="m">{}</marker><g marker-mid="url(#m)"><path marker="none" d="M0 0{}"/></g>"#,
                squares(3_000),
                steps(9_000)
            ),
        ),
        (
            "markers on rectangles",
            format!(
                r#"<marker id="m">{}</marker><g marker-mid="url(#m)">{}</g>"#,
                squares(1_000),
                squares(1_000)
            ),
        ),
        (
            "copies of many filters",
            many(&format!(
                r#"<path id="a" d="M0 0h1v1z" filter="{}"/>"#,
                "blur(1) ".repeat(120)
            )),
        ),
        (
            "copies of a long style",
            many(&format!(
                r#"<path id="a" d="M0 0h1v1z" style="{}"/>"#,
                "a:b;".repeat(1_000)
            )),
        ),
        (
            "copies of what is not drawn",
            sheet(
                &format!("{}*{{fill:red}}", "*,".repeat(15_000)),
                &(r#"<g id="g0"><path d="M0 0h1v1z"/></g>"#.to_string()
                    + &again(6, &|i| {
                        let inside = format!(r##"<use href="#g{i}"/>"##).repeat(10);
                        format!(r#"<g id="g{}"><defs>{inside}</defs></g>"#, i + 1)
                    })
                    + r##"<use href="#g6"/>"##),
            ),
        ),
        (
            "markers painted as their shape",
            format!(
                r#"<pattern id="p" width="9" height="9">{}</pattern>
                <marker id="m"><path d="M0 0h1v1z" fill="context-fill"/></marker>
                <path fill="url(#p)" marker-mid="url(#m)" d="M0 0{}"/>"#,
                squares(1_000),
                steps(2_700)
            ),
        ),
        (
            "a step of a filter as wide as the world",
            r#"<filter id="f"><feFlood width="1e9"/></filter><path d="M2 2h20v20z" filter="url(#f)"/>"#
                .into(),
        ),
        (
            "a slanted group with a filter",
            r#"<filter id="f"><feFlood/></filter><g transform="matrix(1 0 1 .001 0 0)" filter="url(#f)"><rect width="700" height="700"/></g>"#
                .into(),
        ),
        (
            "a thick outline on its side",
            format!(
                r#"<filter id="f">{}</filter><g transform="matrix(0 .001 -1 0 24 0)" filter="url(#f)"><path d="M0 0h24000v24h-24000z"/></g>"#,
                r#"<feMorphology radius=".001 24"/>"#.repeat(60)
            ),
        ),
        (
            "a filter that wraps",
            format!(
                r#"<filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width=".01" height="24"><feConvolveMatrix order="25000 1" targetX="24999" edgeMode="wrap" kernelMatrix="{}"/></filter><path d="M0 0h24v24h-24z" filter="url(#f)"/>"#,
                "1 ".repeat(25_000)
            ),
        ),
        (
            "a blur wider than can be counted",
            r#"<filter id="f"><feGaussianBlur stdDeviation="1e9"/></filter><path d="M2 2h20v20z" filter="url(#f)"/>"#
                .into(),
        ),
        (
            "a selector of many conditions past comments",
            sheet(
                &format!("*{}{{fill:red}}", ":first-child".repeat(2_700)),
                &many(&format!(
                    r#"<g id="a">{}<path d="M0 0h1v1z"/></g>"#,
                    "<!---->".repeat(11_500)
                )),
            ),
        ),
        (
            "a class of another namespace",
            sheet(
                &format!("*{}{{fill:red}}", ".b".repeat(16_000)),
                &many(&format!(
                    r#"<path id="a" xmlns:x="u" x:class="{}b" d="M0 0h1v1z"/>"#,
                    "a ".repeat(40_000)
                )),
            ),
        ),
        (
            "a style of another namespace",
            format!(
                r#"<path xmlns:x="u" x:style="{}{}" d="M0 0h1v1z"/>"#,
                " ".repeat(90_000),
                "a:b;".repeat(4_000)
            ),
        ),
        (
            "many namespaces",
            format!(
                "<g {}>{}</g>",
                again(6_200, &|i| format!(r#" xmlns:a{i}="u""#)),
                r#"<b xmlns:z="u"/>"#.repeat(1_000)
            ),
        ),
        (
            "noise too fine for a number",
            r#"<filter id="f"><feTurbulence baseFrequency="1e39"/></filter><path d="M0 0h9v9z" filter="url(#f)"/>"#
                .into(),
        ),
        (
            "an outline too thick for a number",
            r#"<filter id="f"><feMorphology radius="1e39"/></filter><path d="M0 0h9v9z" filter="url(#f)"/>"#
                .into(),
        ),
        (
            "a filter that moves it out of the world",
            r#"<filter id="f"><feOffset dx="1e9"/></filter><path d="M2 2h20v20z" filter="url(#f)"/>"#
                .into(),
        ),
        (
            "a shadow out of the world",
            r#"<path d="M2 2h20v20z" filter="drop-shadow(1e9px 0 0)"/>"#.into(),
        ),
        (
            "a mask too thin for where its shape is",
            r#"<mask id="m" x="0" y="0" width=".001" height="1"><path d="M0 0h9v9z"/></mask><path d="M100000 0h1v1h-1z" mask="url(#m)"/>"#
                .into(),
        ),
        (
            "an outline too thick by its scales",
            format!(
                r#"<filter id="f" primitiveUnits="objectBoundingBox"><feMorphology radius="1e9"/></filter><g filter="url(#f)"><path transform="{}" d="M0 0h9v9z"/></g>"#,
                "scale(1e9)".repeat(4)
            ),
        ),
        (
            "a long kind of picture",
            many(&format!(
                r#"<image id="a" href="data:a/b{},"/>"#,
                again(12_000, &|i| format!(";{i:x}=b"))
            )),
        ),
        (
            "a condition past many attributes",
            sheet(
                &format!("*{}{{fill:red}}", "[zz]".repeat(1_000)),
                &many(&format!(
                    r#"<path id="a" xmlns:x="u"{} zz="" d="M0 0h1v1z"/>"#,
                    named(8_000)
                )),
            ),
        ),
    ];
    for (what, body) in &bodies {
        let before = std::time::Instant::now();
        assert!(svg(body).is_err(), "{what}");
        let took = before.elapsed().as_secs();
        assert!(took < 10, "{what} took {took} s to refuse");
    }

    // A view one unit high is drawn in the middle of a square, and so is all that is outside it.
    let flat = Icon::from_svg(
        "flat",
        &format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1"><pattern id="p" width="4" height="4" patternUnits="userSpaceOnUse"><path d="M0 0h2v2z"/></pattern><g id="a" fill="url(#p)">{}</g>{}</svg>"##,
            r#"<path d="M-999-999h3e3v3e3h-3e3z"/>"#.repeat(130),
            r##"<use href="#a"/>"##.repeat(29)
        ),
    );
    assert!(flat.is_err());

    let base64 = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut rng = Rng::new(7);
    let font: String = (0..120_000).map(|_| *rng.choose(base64) as char).collect();
    // Ordinary drawings that are written in the same ways.
    for (what, body) in [
        (
            "a long style sheet without a space or a `;`",
            sheet(
                &again(1_200, &|i| format!(".cls-{i}{{fill:#fff}}")),
                &again(300, &|i| {
                    format!(r#"<path class="cls-{}" d="M0 0h9v9z"/>"#, i * 4)
                }),
            ),
        ),
        (
            "a map of many colours",
            sheet(
                &again(300, &|i| format!(".st{i}{{fill:#{i:03};}}")),
                &again(2_200, &|i| {
                    format!(r#"<path class="st{}" d="M0 0h9v9z"/>"#, i % 300)
                }),
            ),
        ),
        (
            "what a drawing program keeps for its corners",
            format!(
                r#"<defs xmlns:i="http://www.inkscape.org/namespaces/inkscape"><i:path-effect effect="fillet_chamfer" nodesatellites_param="{}"/></defs><path d="M0 0h9v9z"/>"#,
                "F,0,0,1,0,0,0,1 @ ".repeat(300)
            ),
        ),
        (
            "a label in HTML with a picture",
            format!(
                r#"<foreignObject><div xmlns="http://www.w3.org/1999/xhtml" style="{}"><img src="data:image/png;base64,{}"/></div></foreignObject><path d="M0 0h9v9z"/>"#,
                "color:red;".repeat(500),
                "A".repeat(5_000)
            ),
        ),
        (
            "an animation of a long outline",
            format!(
                r#"<path d="M0 0h9v9z"><animate attributeName="d" values="M0 0{};M0 0{}"/></path>"#,
                steps(400),
                steps(400)
            ),
        ),
        (
            "an arrow of a page on the web",
            r#"<path d="M0 0h9v9z" fill="none" marker-end="url(https://a.b/c?d=e#arrow)"/>"#.into(),
        ),
        (
            "a marker on all paths, its own as well",
            r#"<style>path{marker-end:url(#m)}</style><marker id="m"><path d="M0 0h2v2z"/></marker><path d="M0 0h9v9"/>"#
                .to_string(),
        ),
        (
            "an animation of its own shape",
            r##"<path id="p" d="M0 0h9v9z"><animate href="#p" attributeName="opacity" to="0" dur="1s"/></path>"##
                .into(),
        ),
        (
            "groups clipped to nothing",
            format!(
                r#"<clipPath id="c"><path d="M0 0"/></clipPath>{}"#,
                r#"<g clip-path="url(#c)"><path d="M0 0h24v24z"/></g>"#.repeat(100)
            ),
        ),
        (
            "styles as a drawing program writes them",
            sheet(
                &again(60, &|i| format!(".st{i},.cl{i}{{fill:#{i:03};stroke:none;opacity:.9;}}")),
                &again(400, &|i| {
                    format!(
                        r#"<path class="st{}" d="M0 0{}z" style="fill-opacity:1;stroke-width:0.26;stroke-linecap:round;font-family:'Curly Sans'"/>"#,
                        i % 60,
                        steps(20)
                    )
                }),
            ),
        ),
        (
            "parts shared by uses",
            format!(
                r##"<defs><linearGradient id="g"><stop/><stop offset="1"/></linearGradient><linearGradient id="h" href="#g"/><path id="a" d="M0 0{}z" fill="url( '#h' ) red"/></defs>{}"##,
                steps(40),
                r##"<use href="#a" x="2"/>"##.repeat(200)
            ),
        ),
        (
            "a shape filled with a picture",
            format!(
                r##"<defs><path id="a" d="M0 0h9v9z"/><pattern id="p" width="1" height="1"><use href="#i"/></pattern><image id="i" href="data:image/png;base64,{}"/></defs><use fill="url(#p)" href="#a"/><path fill="#12e456" d="M0 0h1v1z"/>"##,
                "A".repeat(60_000)
            ),
        ),
        (
            "a font put in whole",
            sheet(
                &format!(
                    "@font-face{{font-family:A;src:url(\"data:font/woff;base64,{}\")}}.a{{fill:red}}",
                    font
                ),
                r#"<path class="a" d="M0 0h9v9z"/>"#,
            ),
        ),
    ] {
        let made = svg(&body);
        assert!(made.is_ok(), "{what}: {:?}", made.err());
    }
}

/// What two common programs write: a flowchart, with the style sheet of its theme, and a drawing
/// that holds the program's own file in an attribute.
#[test]
fn an_svg_of_a_diagram_program_is_drawn() {
    let chart = include_str!("svg/flowchart.svg");
    let icon = Icon::from_svg("chart", chart).expect("a flowchart");
    assert!(icon.rasterize(256, 256).is_some());
    let kept = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" content="&lt;mxfile&gt;{}"><path d="M0 0h9v9z"/></svg>"#,
        "7Vpbc5s4FP41ftwM4mLDo2O7".repeat(500)
    );
    Icon::from_svg("kept", &kept).expect("a drawing with its own file");
}
