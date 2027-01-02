//! HEIC through the host's native decoder (`weft_platform::heic`).

use super::decode::MAX_PIXELS;
use super::decoded::Decoded;

/// Whether the bytes are a HEIF container of the kinds a phone writes for HEVC pictures.
pub(crate) fn is_heic(bytes: &[u8]) -> bool {
    bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && matches!(
            &bytes[8..12],
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"mif1" | b"msf1"
        )
}

/// The picture with its longest side at `want` px, or all it has, and no more than `most`.
pub(crate) fn decode(bytes: &[u8], want: u32, most: u32) -> Result<Decoded, String> {
    let decoded = weft_platform::heic::decode(bytes, want, most, MAX_PIXELS)?;
    Ok(Decoded::still(
        decoded.natural_size,
        decoded.bitmap_size,
        decoded.rgba,
    ))
}
