//! Pure-Rust RFC 4648 standard Base64 encoder and pre-allocation bounded decoder.

use std::fmt;

/// Maximum decoded size of a single TSP binary blob (16 MiB).
pub const MAX_BLOB_BYTES: usize = 16 * 1024 * 1024;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Error returned when decoding Base64 input fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Base64Error {
    /// Input length is not a multiple of 4 bytes.
    InvalidLength,
    /// Input contains a byte outside the standard Base64 alphabet.
    InvalidByte {
        /// Zero-based byte offset of the invalid byte.
        index: usize,
        /// The rejected byte value.
        byte: u8,
    },
    /// Padding (`=`) appeared in an invalid position or carried non-zero trailing bits.
    InvalidPadding,
    /// Decoded output would exceed the configured byte limit.
    TooLarge {
        /// Estimated decoded byte count before allocation.
        estimated_bytes: usize,
        /// Maximum allowed decoded byte count.
        max_bytes: usize,
    },
}

impl fmt::Display for Base64Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength => f.write_str("base64 length must be a multiple of 4"),
            Self::InvalidByte { index, byte } => {
                write!(f, "invalid base64 byte 0x{byte:02x} at offset {index}")
            }
            Self::InvalidPadding => f.write_str("invalid base64 padding"),
            Self::TooLarge {
                estimated_bytes,
                max_bytes,
            } => write!(
                f,
                "base64 decoded payload ({estimated_bytes} bytes) exceeds limit ({max_bytes} bytes)"
            ),
        }
    }
}

impl std::error::Error for Base64Error {}

/// Encodes `input` using standard RFC 4648 Base64 with `=` padding.
#[must_use]
pub fn encode(input: &[u8]) -> String {
    if input.is_empty() {
        return String::new();
    }
    let out_len = input.len().div_ceil(3).saturating_mul(4);
    let mut out = Vec::with_capacity(out_len);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        out.push(ALPHABET[(b0 >> 2) as usize]);
        out.push(ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize]);
        if chunk.len() > 1 {
            out.push(ALPHABET[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize]);
        } else {
            out.push(b'=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(b2 & 0x3f) as usize]);
        } else {
            out.push(b'=');
        }
    }
    String::from_utf8(out).expect("base64 alphabet is pure ASCII")
}

/// Decodes standard Base64 input bounded by [`MAX_BLOB_BYTES`].
pub fn decode(encoded: &[u8]) -> Result<Vec<u8>, Base64Error> {
    decode_bounded(encoded, MAX_BLOB_BYTES)
}

/// Decodes standard Base64 input, rejecting payloads larger than `max_bytes` before allocation.
pub fn decode_bounded(encoded: &[u8], max_bytes: usize) -> Result<Vec<u8>, Base64Error> {
    if encoded.is_empty() {
        return Ok(Vec::new());
    }

    let estimated_upper = (encoded.len() / 4).saturating_mul(3);
    if !encoded.len().is_multiple_of(4) {
        if estimated_upper > max_bytes {
            return Err(Base64Error::TooLarge {
                estimated_bytes: estimated_upper,
                max_bytes,
            });
        }
        return Err(Base64Error::InvalidLength);
    }

    let len = encoded.len();
    let pad = if encoded[len - 2] == b'=' && encoded[len - 1] == b'=' {
        2
    } else if encoded[len - 1] == b'=' {
        1
    } else {
        0
    };

    let exact_len = estimated_upper.saturating_sub(pad);
    if exact_len > max_bytes {
        return Err(Base64Error::TooLarge {
            estimated_bytes: exact_len,
            max_bytes,
        });
    }

    let mut out = Vec::with_capacity(exact_len);
    let quad_count = len / 4;

    for q in 0..quad_count {
        let base = q * 4;
        let is_last = q + 1 == quad_count;
        let c0 = encoded[base];
        let c1 = encoded[base + 1];
        let c2 = encoded[base + 2];
        let c3 = encoded[base + 3];

        if c0 == b'=' || c1 == b'=' {
            return Err(Base64Error::InvalidPadding);
        }
        let v0 = decode_sextet(c0, base)?;
        let v1 = decode_sextet(c1, base + 1)?;

        if !is_last {
            if c2 == b'=' || c3 == b'=' {
                return Err(Base64Error::InvalidPadding);
            }
            let v2 = decode_sextet(c2, base + 2)?;
            let v3 = decode_sextet(c3, base + 3)?;
            out.push((v0 << 2) | (v1 >> 4));
            out.push((v1 << 4) | (v2 >> 2));
            out.push((v2 << 6) | v3);
        } else {
            match (c2 == b'=', c3 == b'=') {
                (true, true) => {
                    if (v1 & 0x0f) != 0 {
                        return Err(Base64Error::InvalidPadding);
                    }
                    out.push((v0 << 2) | (v1 >> 4));
                }
                (false, true) => {
                    let v2 = decode_sextet(c2, base + 2)?;
                    if (v2 & 0x03) != 0 {
                        return Err(Base64Error::InvalidPadding);
                    }
                    out.push((v0 << 2) | (v1 >> 4));
                    out.push((v1 << 4) | (v2 >> 2));
                }
                (true, false) => {
                    return Err(Base64Error::InvalidPadding);
                }
                (false, false) => {
                    let v2 = decode_sextet(c2, base + 2)?;
                    let v3 = decode_sextet(c3, base + 3)?;
                    out.push((v0 << 2) | (v1 >> 4));
                    out.push((v1 << 4) | (v2 >> 2));
                    out.push((v2 << 6) | v3);
                }
            }
        }
    }

    Ok(out)
}

fn decode_sextet(byte: u8, index: usize) -> Result<u8, Base64Error> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(Base64Error::InvalidByte { index, byte }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_4648_vectors() {
        let cases: &[(&[u8], &str)] = &[
            (b"", ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
            (b"fooba", "Zm9vYmE="),
            (b"foobar", "Zm9vYmFy"),
        ];
        for &(plain, b64) in cases {
            assert_eq!(encode(plain), b64);
            assert_eq!(decode(b64.as_bytes()).unwrap(), plain);
        }
    }

    #[test]
    fn rejects_invalid_padding_and_bytes() {
        assert_eq!(decode(b"abc"), Err(Base64Error::InvalidLength));
        assert_eq!(decode(b"===="), Err(Base64Error::InvalidPadding));
        assert_eq!(decode(b"Zg=a"), Err(Base64Error::InvalidPadding));
        assert_eq!(decode(b"Zg==Zg=="), Err(Base64Error::InvalidPadding));
        // Non-zero trailing bits with padding
        assert_eq!(decode(b"Zh=="), Err(Base64Error::InvalidPadding));
        assert_eq!(decode(b"Zm9="), Err(Base64Error::InvalidPadding));
        assert_eq!(
            decode(b"Zm9!"),
            Err(Base64Error::InvalidByte {
                index: 3,
                byte: b'!'
            })
        );
    }

    #[test]
    fn enforces_max_bytes_before_allocation() {
        let encoded = encode(b"12345");
        assert_eq!(
            decode_bounded(encoded.as_bytes(), 4),
            Err(Base64Error::TooLarge {
                estimated_bytes: 5,
                max_bytes: 4
            })
        );
        assert_eq!(decode_bounded(encoded.as_bytes(), 5).unwrap(), b"12345");
    }
}
