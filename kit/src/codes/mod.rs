//! Codes a camera reads: QR, Data Matrix, Aztec, PDF417 and the linear barcodes.
//!
//! The encoders are pure functions that give a [`Matrix`] of modules or the [`Bars`] of a linear
//! code, or say with a [`CodeError`] why they cannot. They are written from the published
//! standards. [`QrCode`], [`MatrixCode`], [`Barcode`] and [`BarcodeLabel`] draw them.

mod aztec;
mod barcode;
mod bars;
mod data_matrix;
mod draw;
mod ean;
mod gf;
mod pdf417;
mod pdf417_table;
mod qr;
mod view;

pub use aztec::aztec;
pub use barcode::{Barcode, BarcodeLabel};
pub use bars::{Bar, BarText, BarcodeKind, Bars, barcode, code128_values, msi_check};
pub use data_matrix::{DataMatrixShape, data_matrix, data_matrix_codewords};
pub use ean::{isbn13, issn13};
pub use pdf417::{Pdf417, pdf417, pdf417_codewords};
pub use qr::{Ecc, micro_qr, micro_qr_codewords, qr, qr_codewords, qr_format_bits};
pub use view::{FinderStyle, MatrixCode, MatrixKind, ModuleStyle, QrCode};

/// Why a value cannot be written as a code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodeError {
    /// More than the symbol, or the size asked for, holds.
    TooLong,
    /// A character the code has no sign for.
    Character {
        /// The byte it starts at in the value.
        at: usize,
        /// The character.
        ch: char,
    },
    /// Not the number of characters the code takes (none at all included).
    Length,
    /// The check digit that was given is not the one the other digits make.
    CheckDigit,
}

/// The modules of a two-dimensional code, without its quiet zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matrix {
    width: usize,
    height: usize,
    dark: Vec<bool>,
}

impl Matrix {
    pub(crate) fn new(width: usize, height: usize) -> Matrix {
        Matrix {
            width,
            height,
            dark: vec![false; width * height],
        }
    }

    /// Modules across.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Modules down.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Whether the module at column `x`, row `y` is dark. Outside of the symbol nothing is.
    pub fn get(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.height && self.dark[y * self.width + x]
    }

    pub(crate) fn set(&mut self, x: usize, y: usize, dark: bool) {
        self.dark[y * self.width + x] = dark;
    }
}

/// Bits, most significant first, as the matrix codes lay their data out.
#[derive(Default)]
pub(crate) struct Bits(pub(crate) Vec<bool>);

impl Bits {
    /// Appends the low `count` bits of `value`.
    pub(crate) fn push(&mut self, value: u32, count: usize) {
        self.0
            .extend((0..count).rev().map(|i| (value >> i) & 1 != 0));
    }

    /// The bits packed into bytes, the last filled with zeros.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        self.0
            .chunks(8)
            .map(|c| {
                c.iter()
                    .enumerate()
                    .fold(0u8, |b, (i, &on)| b | (u8::from(on) << (7 - i)))
            })
            .collect()
    }
}

/// The value of a digit (0 to 9) or capital (10 to 35), the order the alphanumeric sets of QR,
/// Code 39 and Code 93 share.
pub(crate) fn base36(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'A'..=b'Z' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// The error for the first character of `data` that `ok` refuses.
pub(crate) fn only(data: &str, ok: impl Fn(char) -> bool) -> Result<(), CodeError> {
    match data.char_indices().find(|&(_, c)| !ok(c)) {
        Some((at, ch)) => Err(CodeError::Character { at, ch }),
        None => Ok(()),
    }
}
